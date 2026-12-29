//! Reading a history from a file and writing one to it.

use crate::{
    catalog::{BannerStore, CatalogStore},
    db::Db,
    discover,
    error::AppError,
    fsutil,
    import_progress::{Control, Progress},
    logging::Level,
    models::Game,
    uigf::{self, ExportFormat, ExportSummary, ImportSummary, MAX_IMPORT_BYTES},
};
use std::{
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

/// Decodes a user-selected file. Windows tools (PowerShell `Out-File`) often write UTF-16. Takes the bytes, because a large
/// file must not be in memory twice.
fn decode_text(bytes: Vec<u8>, control: &Control) -> Result<String, AppError> {
    let unit = match bytes.get(..2) {
        Some([0xFF, 0xFE]) => u16::from_le_bytes,
        Some([0xFE, 0xFF]) => u16::from_be_bytes,
        _ => {
            return String::from_utf8(bytes).map_err(|_| AppError::DAMAGED_HISTORY);
        }
    };
    let units = bytes[2..].as_chunks::<2>().0.iter().map(|pair| unit(*pair));
    let letters =
        char::decode_utf16(units).map(|letter| letter.unwrap_or(char::REPLACEMENT_CHARACTER));
    // A UTF-16 file can grow by half in UTF-8. Reserve exactly what it needs, with the same
    // budget as an import that was UTF-8 already.
    let mut size = 0;
    for (at, letter) in letters.clone().enumerate() {
        if at.is_multiple_of(65_536) {
            control.check()?;
        }
        size += letter.len_utf8();
    }
    if size as u64 > MAX_IMPORT_BYTES {
        return Err(AppError::Format(
            "the decoded file is larger than 128 MB. Nothing was changed. Export again as UTF-8 UIGF v4.".into(),
        ));
    }
    let mut text = String::with_capacity(size);
    for (at, letter) in letters.enumerate() {
        if at.is_multiple_of(65_536) {
            control.check()?;
        }
        text.push(letter);
    }
    Ok(text)
}

/// Reads a user-selected import file, never more than `max` bytes. The limit is applied to the
/// bytes actually read, so a file that grows after the size check, or a device or pipe that
/// reports no size, cannot exhaust memory.
fn read_import_file(file: impl Read, size: u64, max: u64) -> Result<Vec<u8>, AppError> {
    wlog!(Level::Debug, "import: reading a {size}-byte file");
    let too_big = || {
        AppError::Format(
            "the file is larger than 128 MB. Nothing was changed. Export again as UTF-8 UIGF v4."
                .into(),
        )
    };
    if size > max {
        return Err(too_big());
    }
    // Room for all of it at once: a list that grows is in memory twice while it does.
    let mut bytes = Vec::with_capacity(usize::try_from(size).unwrap_or(0) + 1);
    file.take(max + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max {
        return Err(too_big());
    }
    Ok(bytes)
}

/// The indexed reader seeks back after its first pass. Keep checking for
/// cancellation then, but only include bytes from the first pass in the count.
struct Source<'a> {
    file: std::fs::File,
    progress: &'a Progress,
    first: bool,
}

impl Read for Source<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.progress.control.check().map_err(io::Error::other)?;
        let size = buf.len().min(256 * 1024);
        let n = self.file.read(&mut buf[..size])?;
        if self.first {
            self.progress.bytes(n).map_err(io::Error::other)?;
        }
        Ok(n)
    }
}

impl Seek for Source<'_> {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.first = false;
        self.file.seek(pos)
    }
}

/// Reads a history file the person chose.
pub async fn import_file(
    db: &Db,
    banners: &BannerStore,
    path: String,
) -> Result<ImportSummary, AppError> {
    read_file(db, banners, path, Progress::default(), None).await
}

pub(crate) async fn read_file(
    db: &Db,
    banners: &BannerStore,
    path: String,
    progress: Progress,
    permit: Option<tokio::sync::OwnedMutexGuard<()>>,
) -> Result<ImportSummary, AppError> {
    let banners = banners.current();
    // File read, JSON parse and database merge can take a while: keep them off the async runtime.
    db.run_whole(move |db| {
        let _permit = permit;
        progress.control.check()?;
        let file = std::fs::File::open(path)?;
        let meta = file.metadata()?;
        let file = Source {
            file,
            progress: &progress,
            first: true,
        };
        let result = if meta.is_file() && meta.len() > MAX_IMPORT_BYTES {
            uigf::read_large(db, &banners, file, &progress)
        } else {
            let bytes = read_import_file(file, meta.len(), MAX_IMPORT_BYTES)?;
            progress.report()?;
            let text = decode_text(bytes, &progress.control)?;
            uigf::read_text(db, &banners, text, &progress)
        };
        progress.control.check()?;
        report(result)
    })
    .await
}

/// Imports UIGF text that is already in memory (a backup restored from the cloud). Items are identified with the
/// catalog the history is saved with, so that store is no longer read; it only remains for the caller in `cloud`.
pub async fn import_text(
    db: &Db,
    _catalog: &CatalogStore,
    banners: &BannerStore,
    text: String,
) -> Result<ImportSummary, AppError> {
    let banners = banners.current();
    db.run_whole(move |db| report(uigf::import(db, &banners, text)))
        .await
}

fn report(result: Result<ImportSummary, AppError>) -> Result<ImportSummary, AppError> {
    result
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
    db.run_whole(move |db| {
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
        save_export(db, Path::new(&path), format, game, uid.as_deref())
    })
    .await
}

fn save_export(
    db: &Db,
    path: &Path,
    format: ExportFormat,
    game: Option<Game>,
    uid: Option<&str>,
) -> Result<ExportSummary, AppError> {
    let (json, summary) = uigf::export(db, format, game, uid)
        .inspect_err(|e| wlog!(Level::Warn, "export failed: {e}"))?;
    fsutil::write_atomic(path, json.as_bytes()).map_err(|e| save_error(path, &e))?;
    wlog!(
        Level::Info,
        "export written ({} bytes, {} pulls, {} left out)",
        json.len(),
        summary.pulls,
        summary.left_out
    );
    Ok(summary)
}

fn save_error(path: &Path, error: &io::Error) -> AppError {
    use io::ErrorKind;
    wlog!(Level::Error, "export could not be saved: {error}");
    let advice = match error.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => {
            "There is not enough space for the export. Free up space or choose another drive."
        }
        ErrorKind::NotFound | ErrorKind::NotADirectory => {
            "The folder is no longer available. Reconnect the drive or choose another folder."
        }
        ErrorKind::ReadOnlyFilesystem => {
            "The drive is read-only. Choose a folder on another drive."
        }
        ErrorKind::PermissionDenied
            if path.metadata().is_ok_and(|m| m.permissions().readonly()) =>
        {
            "The file is read-only. Save the export under a different name."
        }
        // Windows can report access denied as well as a sharing violation on rename.
        #[cfg(windows)]
        _ if matches!(error.raw_os_error(), Some(32 | 33)) => {
            "Another program is using this file. Close it or save the export under a different name."
        }
        ErrorKind::PermissionDenied => {
            "The file may be open or you may not have permission to save here. Close the file or choose another folder."
        }
        _ => {
            return AppError::Io(format!(
                "The export could not be saved ({error}). Choose another name or folder and try again."
            ));
        }
    };
    AppError::Io(advice.into())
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
        let read = |path: &str, max| {
            let file = std::fs::File::open(path)?;
            let size = file.metadata()?.len();
            read_import_file(file, size, max)
        };
        assert_eq!(read(&path_str, 10).unwrap(), b"0123456789");
        assert!(read(&path_str, 9).is_err());
        assert!(read("/definitely/not/here.json", 10).is_err());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn decodes_utf8_with_bom_and_utf16() {
        let decode_text = |bytes| super::decode_text(bytes, &Control::default());
        assert_eq!(decode_text(b"{\"a\":1}".to_vec()).unwrap(), "{\"a\":1}");
        let mut le = vec![0xFF, 0xFE];
        le.extend("{}".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(decode_text(le).unwrap(), "{}");
        let be = vec![0xFE, 0xFF, 0xD8, 0x3C, 0xDF, 0x1F, 0xD8, 0x00, 0x00];
        assert_eq!(decode_text(be).unwrap(), "\u{1F31F}\u{FFFD}");
        assert!(
            decode_text(vec![0x80, 0x81])
                .unwrap_err()
                .to_string()
                .contains("Nothing was changed")
        );
    }

    fn expect_failed_save(path: &Path, why: &str) {
        let error = fsutil::write_atomic(path, b"new").unwrap_err();
        let message = save_error(path, &error).to_string();
        assert!(message.contains(why), "{message}");
    }

    #[test]
    fn export_explains_a_missing_folder_and_a_full_drive() {
        let dir = fsutil::testkit::Scratch::new("missing-folder");
        expect_failed_save(&dir.join("gone/copy.json"), "folder is no longer available");
        assert!(dir.names().is_empty());
        let message = save_error(&dir, &io::ErrorKind::StorageFull.into()).to_string();
        assert!(message.contains("Free up space"), "{message}");
    }

    #[test]
    fn export_respects_read_only_copies() {
        let dir = fsutil::testkit::Scratch::new("readonly");
        let path = dir.file("copy.json", "old");
        let original = path.metadata().unwrap().permissions();
        let mut protected = original.clone();
        protected.set_readonly(true);
        std::fs::set_permissions(&path, protected).unwrap();
        let error = fsutil::write_atomic(&path, b"new").unwrap_err();
        let message = save_error(&path, &error).to_string();
        std::fs::set_permissions(&path, original).unwrap();
        assert_eq!(std::fs::read(path).unwrap(), b"old");
        assert_eq!(dir.names(), ["copy.json"]);
        assert!(message.contains("read-only"), "{message}");
    }

    #[cfg(windows)]
    #[test]
    fn export_explains_how_to_release_a_locked_file() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = fsutil::testkit::Scratch::new("locked");
        let path = dir.file("copy.json", "old");
        let lock = std::fs::File::options()
            .read(true)
            .share_mode(1)
            .open(&path)
            .unwrap();
        expect_failed_save(&path, "Close");
        drop(lock);
        assert_eq!(std::fs::read(path).unwrap(), b"old");
        assert_eq!(dir.names(), ["copy.json"]);
    }

    #[test]
    fn an_unsafe_legacy_uid_cannot_replace_a_working_copy() {
        let dir = fsutil::testkit::Scratch::new("unsafe-legacy");
        let db = Db::open(&dir.join("history.db")).unwrap();
        let path = dir.file("history.json", "old");
        let uid = "x".repeat(65);
        let pull = crate::models::Pull {
            game: "hk4e".into(),
            uid: uid.clone(),
            id: "1".into(),
            gacha_type: "301".into(),
            item_id: "10000003".into(),
            gacha_id: String::new(),
            name: "Jean".into(),
            time: "2024-01-05 03:04:05".into(),
            rank_type: 5,
            count: 1,
            item_type: "Character".into(),
            lang: "en-us".into(),
        };
        db.merge("hk4e", &uid, 8, &[pull]).unwrap();
        let result = save_export(&db, &path, ExportFormat::Uigf4, None, None);
        assert_eq!(std::fs::read(&path).unwrap(), b"old");
        assert!(result.unwrap_err().to_string().contains("UID"));
    }
}
