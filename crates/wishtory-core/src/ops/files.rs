//! Reading a history from a file and writing one to it.

use crate::{
    catalog::{BannerStore, CatalogStore},
    db::Db,
    discover,
    error::AppError,
    logging::Level,
    models::Game,
    uigf::{self, ExportFormat, ExportSummary, ImportSummary},
};
use std::{
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

/// Import files above this size are refused (a full multi-game UIGF file is a few MB at most).
const MAX_IMPORT_BYTES: u64 = 64 * 1024 * 1024;
static EXPORT_SEQ: AtomicU64 = AtomicU64::new(0);

/// Decodes a user-selected file. Windows tools (PowerShell `Out-File`) often write UTF-16.
fn decode_text(bytes: &[u8]) -> Result<String, AppError> {
    let utf16 = |b: &[u8], le: bool| -> String {
        let units: Vec<u16> = b
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| {
                if le {
                    u16::from_le_bytes(*c)
                } else {
                    u16::from_be_bytes(*c)
                }
            })
            .collect();
        String::from_utf16_lossy(&units)
    };
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return Ok(utf16(&bytes[2..], true));
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        return Ok(utf16(&bytes[2..], false));
    }
    String::from_utf8(bytes.to_vec())
        .map_err(|_| AppError::Format("the file is not UTF-8 or UTF-16 text".into()))
}

/// Reads a user-selected import file, never more than `max` bytes. The limit is applied to the
/// bytes actually read, so a file that grows after the size check, or a device or pipe that
/// reports no size, cannot exhaust memory.
fn read_import_file(path: &str, max: u64) -> Result<Vec<u8>, AppError> {
    use std::io::Read;
    let file = std::fs::File::open(path)?;
    let size = file.metadata()?.len();
    wlog!(Level::Debug, "import: reading a {size}-byte file");
    let too_big =
        || AppError::Format("the file is larger than 64 MB; that cannot be a wish history".into());
    if size > max {
        return Err(too_big());
    }
    let mut bytes = Vec::new();
    file.take(max + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max {
        return Err(too_big());
    }
    Ok(bytes)
}

/// Reads a history file the person chose.
pub async fn import_file(db: &Db, path: String) -> Result<ImportSummary, AppError> {
    // File read, JSON parse and database merge can take a while: keep them off the async runtime.
    db.run(move |db| {
        let text = decode_text(&read_import_file(&path, MAX_IMPORT_BYTES)?)?;
        import(db, &text)
    })
    .await
}

/// Imports UIGF text that is already in memory (a backup restored from the cloud). Items are identified with the
/// catalog the history is saved with, so the two stores are no longer read; they only remain for the caller in `cloud`.
pub async fn import_text(
    db: &Db,
    _catalog: &CatalogStore,
    _banners: &BannerStore,
    text: String,
) -> Result<ImportSummary, AppError> {
    db.run(move |db| {
        let summary = import(db, &text)?;
        // A cloud backup also carries nicknames, which UIGF has no place for.
        match uigf::restore_backup_extras(db, &text) {
            Ok(0) => {}
            Ok(n) => wlog!(Level::Info, "restore: {n} nickname(s) filled in"),
            Err(e) => wlog!(Level::Warn, "restore: nicknames were not applied: {e}"),
        }
        Ok(summary)
    })
    .await
}

fn import(db: &Db, text: &str) -> Result<ImportSummary, AppError> {
    uigf::import(db, text)
        .inspect(|r| {
            wlog!(
                Level::Info,
                "import ({}): {} new, {} skipped, {} account(s)",
                r.format,
                r.added,
                r.skipped,
                r.accounts
            );
        })
        .inspect_err(|e| wlog!(Level::Warn, "import failed: {e}"))
}

/// Writes the chosen accounts to a file (all of them when `game` and `uid` are `None`), and says what it holds.
pub async fn export_file(
    db: &Db,
    path: String,
    format: ExportFormat,
    game: Option<Game>,
    uid: Option<String>,
) -> Result<ExportSummary, AppError> {
    // Discovery, the database read, serialization and the fsync'd write are all blocking.
    db.run(move |db| {
        let roots: Vec<String> = discover::known_game_roots()
            .into_iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        wlog!(
            Level::Debug,
            "export: format {format:?}, {}",
            if uid.is_some() {
                "selected account"
            } else {
                "all accounts"
            }
        );
        ensure_not_game_dir(&path, &roots)
            .inspect_err(|e| wlog!(Level::Warn, "export refused: {e}"))?;
        let (json, summary) = uigf::export(db, format, game, uid.as_deref())
            .inspect_err(|e| wlog!(Level::Warn, "export failed: {e}"))?;
        write_export(Path::new(&path), json.as_bytes())
            .inspect_err(|e| wlog!(Level::Error, "export could not be saved: {e}"))?;
        wlog!(
            Level::Info,
            "export written ({} bytes, {} pulls, {} left out)",
            json.len(),
            summary.pulls,
            summary.left_out
        );
        Ok(summary)
    })
    .await
}

fn write_export(target: &Path, contents: &[u8]) -> Result<(), AppError> {
    let parent = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let name = target
        .file_name()
        .ok_or_else(|| AppError::Io("Please choose a file name for the export.".into()))?;
    let mut temp = None;
    for _ in 0..16 {
        let n = EXPORT_SEQ.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(
            ".{}.wishtory-{}-{n}.tmp",
            name.to_string_lossy(),
            std::process::id()
        ));
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            // The export holds account numbers and a full wish history: private to its owner until
            // the owner shares it.
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        match options.open(&candidate) {
            Ok(mut file) => {
                let result = file.write_all(contents).and_then(|()| file.sync_all());
                if let Err(e) = result {
                    let _ = std::fs::remove_file(&candidate);
                    return Err(e.into());
                }
                temp = Some(candidate);
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.into()),
        }
    }
    let temp =
        temp.ok_or_else(|| AppError::Io("Could not create a temporary export file.".into()))?;
    let result = replace_file(&temp, target);
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

#[cfg(windows)]
fn replace_file(source: &Path, target: &Path) -> Result<(), AppError> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    };
    let source: Vec<u16> = source.as_os_str().encode_wide().chain(Some(0)).collect();
    let target: Vec<u16> = target.as_os_str().encode_wide().chain(Some(0)).collect();
    // Same-volume rename atomically replaces an existing Windows export.
    let ok = unsafe {
        MoveFileExW(
            source.as_ptr(),
            target.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if ok == 0 {
        Err(std::io::Error::last_os_error().into())
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
fn replace_file(source: &Path, target: &Path) -> Result<(), AppError> {
    std::fs::rename(source, target).map_err(Into::into)
}

/// Backslash-separated, lower-case and with `.` / `..` resolved, so the comparison behaves the same
/// on every platform (the paths come from a Windows app and from log files).
fn norm(p: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in p.split(['/', '\\']) {
        match part {
            "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("\\").trim_end_matches('\\').to_lowercase()
}

/// Resolves junctions and symlinks of the (existing) parent folder before comparing.
fn resolved_path(path: &Path) -> PathBuf {
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) => parent
            .canonicalize()
            .map_or_else(|_| path.to_path_buf(), |p| p.join(name)),
        _ => path.to_path_buf(),
    }
}

/// Extra guard: never write anything inside a game folder, even at the user's request.
/// Blocks (a) any path with a component named like a game data folder and (b) anything inside a
/// discovered install folder. Works on plain strings so it behaves the same everywhere.
fn ensure_not_game_dir(path: &str, game_roots: &[String]) -> Result<(), AppError> {
    let target = norm(&resolved_path(Path::new(path)).to_string_lossy());
    let by_name = target.split('\\').any(discover::is_game_data_dir_name);
    let by_root = game_roots
        .iter()
        .map(|r| norm(&resolved_path(Path::new(r)).to_string_lossy()))
        .any(|r| target == r || target.starts_with(&format!("{r}\\")));
    if by_name || by_root {
        return Err(AppError::Io(
            "Please choose a location outside the game's folders.".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_folders_are_refused_but_lookalikes_are_not() {
        let roots = vec!["D:\\Games\\Genshin Impact Game".to_string()];
        assert!(ensure_not_game_dir("D:\\Games\\Genshin Impact Game\\out.json", &roots).is_err());
        assert!(ensure_not_game_dir("d:/games/genshin impact game/sub/out.json", &roots).is_err());
        assert!(ensure_not_game_dir("E:\\x\\GenshinImpact_Data\\out.json", &[]).is_err());
        assert!(
            ensure_not_game_dir("C:\\Users\\me\\Documents\\wish_data\\out.json", &roots).is_ok()
        );
        assert!(ensure_not_game_dir("D:\\Games\\Genshin Impact Game 2\\out.json", &roots).is_ok());
        assert!(
            ensure_not_game_dir(
                "D:\\Games\\Other\\..\\Genshin Impact Game\\out.json",
                &roots
            )
            .is_err()
        );
    }

    #[test]
    fn import_reads_are_bounded_by_the_limit() {
        let path =
            std::env::temp_dir().join(format!("wishtory-import-{}.json", std::process::id()));
        std::fs::write(&path, b"0123456789").unwrap();
        let path_str = path.to_string_lossy();
        assert_eq!(read_import_file(&path_str, 10).unwrap(), b"0123456789");
        assert!(read_import_file(&path_str, 9).is_err());
        assert!(read_import_file("/definitely/not/here.json", 10).is_err());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn decodes_utf8_with_bom_and_utf16() {
        assert_eq!(decode_text(b"{\"a\":1}").unwrap(), "{\"a\":1}");
        let mut le = vec![0xFF, 0xFE];
        le.extend("{}".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(decode_text(&le).unwrap(), "{}");
        assert!(decode_text(&[0x80, 0x81]).is_err());
    }

    #[test]
    fn export_replaces_an_existing_file_without_leaving_temp_files() {
        let dir = std::env::temp_dir().join(format!("wishtory-export-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("existing.json");
        std::fs::write(&target, b"old content").unwrap();
        write_export(&target, b"new content").unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"new content");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn an_export_is_readable_by_its_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("wishtory-export-mode-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("history.json");
        write_export(&target, b"{}").unwrap();
        let mode = std::fs::metadata(&target).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
