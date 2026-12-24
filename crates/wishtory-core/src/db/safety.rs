//! Copies of the whole history, made before anything that cannot be undone. They lie in `backups` beside the
//! database, and any of them can be brought back.
//!
//! What is kept:
//!
//! * every copy made before an upgrade: it is the only history nobody has converted yet, and the only file an older
//!   Wishtory can still read,
//! * the newest five made before something was deleted,
//! * the newest one made before another was brought back, so that looking through the copies pushes none of them out,
//! * and every copy that holds more pulls than each newer one, whatever its age: it may be the only one with
//!   everything in it.

use super::{items, schema};
use crate::{clock, error::AppError, identity::Names, logging::Level};
use rusqlite::{
    Connection, OpenFlags, OptionalExtension,
    backup::{Backup, StepResult},
    params,
};
use serde::Serialize;
use std::path::{Path, PathBuf};

const KEEP: usize = 5;
const PREFIX: &str = "wishtory-";
const EXTENSION: &str = "db";
/// The working copy of a restore.
const RESTORING: &str = "restoring.part";

/// What was about to happen when a copy was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum SafetyReason {
    Upgrade,
    Clear,
    DeleteAccount,
    Restore,
}

impl SafetyReason {
    const ALL: [SafetyReason; 4] = [
        SafetyReason::Upgrade,
        SafetyReason::Clear,
        SafetyReason::DeleteAccount,
        SafetyReason::Restore,
    ];

    fn as_str(self) -> &'static str {
        match self {
            SafetyReason::Upgrade => "upgrade",
            SafetyReason::Clear => "clear",
            SafetyReason::DeleteAccount => "delete_account",
            SafetyReason::Restore => "restore",
        }
    }
}

/// A copy of the database the app made on its own before something that cannot be undone.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SafetyCopy {
    pub id: String,
    /// UTC, like `2026-12-22T09:36:00Z`.
    pub created: String,
    pub size: u64,
    /// How many pulls are in it; null when the file cannot be read, which means it is damaged.
    pub pulls: Option<u32>,
    #[cfg_attr(test, ts(inline))]
    pub reason: SafetyReason,
}

/// What an upgrade did that the person should know. Kept until it is dismissed.
///
/// Bringing the copy back upgrades it again, with the same result. Only the file itself still holds the rows as they
/// were, for an older Wishtory or another tool to read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct UpgradeNotice {
    /// Pulls that were there twice, from a Paimon.moe file and from the game, and are now there once.
    pub pulls_saved_twice: u32,
    /// The history as it was before. Its file is this id with `.db`, in the folder of the safety copies.
    pub safety_copy_id: String,
}

/// The folder of the copies that belong to a database file.
pub fn folder(database: &Path) -> PathBuf {
    database.with_file_name("backups")
}

/// What the name of a copy says.
struct Name {
    /// As it is shown.
    created: String,
    reason: SafetyReason,
    /// The copies of one second are counted, so that they keep their order.
    number: u32,
}

/// Reads `wishtory-20261222T093600Z-clear`, or `…-clear-2` for a second one in the same second.
fn parse_id(id: &str) -> Option<Name> {
    let (stamp, rest) = id.strip_prefix(PREFIX)?.split_once('-')?;
    let b = stamp.as_bytes();
    let shaped = b.len() == 16
        && b.iter().enumerate().all(|(at, c)| match at {
            8 => *c == b'T',
            15 => *c == b'Z',
            _ => c.is_ascii_digit(),
        });
    if !shaped {
        return None;
    }
    let (word, number) = match rest.split_once('-') {
        Some((word, number)) if number.bytes().all(|c| c.is_ascii_digit()) => {
            (word, number.parse().ok()?)
        }
        Some(_) => return None,
        None => (rest, 1),
    };
    Some(Name {
        created: format!(
            "{}-{}-{}T{}:{}:{}Z",
            &stamp[..4],
            &stamp[4..6],
            &stamp[6..8],
            &stamp[9..11],
            &stamp[11..13],
            &stamp[13..15]
        ),
        reason: SafetyReason::ALL.into_iter().find(|r| r.as_str() == word)?,
        number,
    })
}

/// `None` for a file that is no history or cannot be read.
fn pulls_in(copy: &Path) -> Option<u32> {
    let conn = Connection::open_with_flags(copy, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    conn.query_row("SELECT COUNT(*) FROM pulls", [], |r| r.get(0))
        .ok()
}

/// Newest first.
pub fn list(folder: &Path) -> Vec<SafetyCopy> {
    let mut copies: Vec<(u32, SafetyCopy)> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension()? != EXTENSION {
                return None;
            }
            let id = path.file_stem()?.to_str()?.to_owned();
            let name = parse_id(&id)?;
            let size = entry
                .metadata()
                .ok()
                .filter(std::fs::Metadata::is_file)?
                .len();
            let copy = SafetyCopy {
                id,
                created: name.created,
                size,
                pulls: pulls_in(&path),
                reason: name.reason,
            };
            Some((name.number, copy))
        })
        .collect();
    copies.sort_by(|(a_number, a), (b_number, b)| {
        (&b.created, b_number, &b.id).cmp(&(&a.created, a_number, &a.id))
    });
    copies.into_iter().map(|(_, copy)| copy).collect()
}

/// Now, as it stands in the names: `20261222T093600Z`.
fn stamp() -> String {
    let digits: String = clock::format(clock::utc_now())
        .chars()
        .filter(|c| *c != '-' && *c != ':')
        .map(|c| if c == ' ' { 'T' } else { c })
        .collect();
    digits + "Z"
}

fn file(folder: &Path, id: &str) -> PathBuf {
    folder.join(format!("{id}.{EXTENSION}"))
}

/// Removes a working file and whatever SQLite put beside it. One of these left over from a run that was cut short
/// would be taken for part of the next file of that name.
fn remove_unfinished(file: &Path) {
    let name = file.file_name().unwrap_or_default();
    for beside in ["", "-journal", "-wal", "-shm"] {
        let mut name = name.to_os_string();
        name.push(beside);
        let _ = std::fs::remove_file(file.with_file_name(name));
    }
}

/// Removes what a run that was cut short left half-written. Only to be called while no copy is being made.
pub fn clean_up(folder: &Path) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if (name.starts_with(PREFIX) || name.starts_with(RESTORING)) && name.contains(".part") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Whether every page of a database can be read. `None` when that cannot be found out, because another program holds
/// the file, for example.
pub fn is_sound(conn: &Connection) -> Option<bool> {
    match conn.query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0)) {
        Ok(found) => Some(found == "ok"),
        Err(e) => is_damage(&e).then_some(false),
    }
}

/// The newest copy that can be brought back.
pub fn newest_sound(folder: &Path) -> Option<SafetyCopy> {
    list(folder).into_iter().find(|copy| {
        Connection::open_with_flags(file(folder, &copy.id), OpenFlags::SQLITE_OPEN_READ_ONLY)
            .is_ok_and(|conn| is_sound(&conn) == Some(true))
    })
}

/// A copy made before an upgrade that holds this very history. An upgrade that was cut short starts again from the
/// same one, and its copies are never removed: a second would only fill the disk.
fn already_copied(conn: &Connection, folder: &Path) -> Option<String> {
    let is_same = |copy: &SafetyCopy| -> rusqlite::Result<bool> {
        conn.execute(
            "ATTACH DATABASE ?1 AS copy",
            [file(folder, &copy.id).to_string_lossy()],
        )?;
        let same = ["accounts", "pulls"].into_iter().try_fold(true, |same, table| {
            Ok(same
                && conn.query_row(
                    &format!(
                        "SELECT (SELECT COUNT(*) FROM main.{table}) = (SELECT COUNT(*) FROM copy.{table})
                            AND NOT EXISTS (SELECT * FROM main.{table} EXCEPT SELECT * FROM copy.{table})"
                    ),
                    [],
                    |r| r.get::<_, bool>(0),
                )?)
        });
        conn.execute_batch("DETACH DATABASE copy;")?;
        same
    };
    list(folder)
        .into_iter()
        .filter(|copy| copy.reason == SafetyReason::Upgrade)
        // One that cannot be compared is not the same.
        .find(|copy| is_same(copy).unwrap_or(false))
        .map(|copy| copy.id)
}

/// Removes the copies nobody needs any more; see the top of this file. Those named in `spare` stay in any case.
fn thin_out(folder: &Path, spare: [Option<&str>; 2]) {
    let (mut restores, mut others, mut most) = (0, 0, 0);
    for copy in list(folder) {
        let of_its_kind = match copy.reason {
            SafetyReason::Upgrade => true,
            SafetyReason::Restore => {
                restores += 1;
                restores == 1
            }
            SafetyReason::Clear | SafetyReason::DeleteAccount => {
                others += 1;
                others <= KEEP
            }
        };
        // What is in a copy that cannot be read is unknown, so it stays as well.
        let holds_more = copy.pulls.is_none_or(|pulls| pulls > most);
        most = most.max(copy.pulls.unwrap_or(0));
        if !of_its_kind && !holds_more && !spare.contains(&Some(copy.id.as_str())) {
            let _ = std::fs::remove_file(file(folder, &copy.id));
        }
    }
}

/// Copies the database behind `conn`, removes the copies that are not needed any more and returns the id of the new
/// one. `spare` is a copy that must stay whatever its age (the one being restored).
///
/// # Errors
/// When the copy cannot be written; whatever was to follow must then not happen.
pub fn create(
    conn: &Connection,
    folder: &Path,
    reason: SafetyReason,
    spare: Option<&str>,
) -> Result<String, AppError> {
    let failed = |e: &dyn std::fmt::Display| {
        AppError::Io(format!(
            "Wishtory could not make a safety copy of your history first, so nothing was changed ({e}). Check that the disk has free space, then try again."
        ))
    };
    if reason == SafetyReason::Upgrade
        && let Some(same) = already_copied(conn, folder)
    {
        return Ok(same);
    }
    std::fs::create_dir_all(folder).map_err(|e| failed(&e))?;
    let stamp = stamp();
    let of_this_second = format!("{PREFIX}{stamp}-");
    let number = std::fs::read_dir(folder)
        .map_err(|e| failed(&e))?
        .flatten()
        .filter_map(|entry| {
            let name = entry.path().file_stem()?.to_str()?.to_owned();
            let is_of_this = name.starts_with(&of_this_second);
            is_of_this.then(|| parse_id(&name)).flatten()
        })
        .map(|name| name.number + 1)
        .max();
    let first = of_this_second + reason.as_str();
    let id = number.map_or_else(|| first.clone(), |number| format!("{first}-{number}"));
    let path = file(folder, &id);
    // Written under another name first, so a copy that was cut short is never listed as one.
    let unfinished = folder.join(format!("{id}.part"));
    remove_unfinished(&unfinished);
    conn.execute("VACUUM INTO ?1", [unfinished.to_string_lossy()])
        .map_err(|e| if is_damage(&e) { e.into() } else { failed(&e) })
        .and_then(|_| std::fs::rename(&unfinished, &path).map_err(|e| failed(&e)))
        .inspect_err(|_| remove_unfinished(&unfinished))?;
    thin_out(folder, [Some(&id), spare]);
    Ok(id)
}

pub fn is_damage(e: &rusqlite::Error) -> bool {
    matches!(
        e.sqlite_error_code(),
        Some(rusqlite::ErrorCode::NotADatabase | rusqlite::ErrorCode::DatabaseCorrupt)
    )
}

/// Puts a copy in the place of everything behind `conn`, in one step: whatever fails, or wherever the app is closed, the
/// history is either the one from before or the whole one of the copy. The one from before is copied first.
pub fn restore(
    conn: &mut Connection,
    folder: &Path,
    id: &str,
    names: &Names,
) -> Result<(), AppError> {
    // Only a name from the list is ever turned into a path.
    if !list(folder).iter().any(|copy| copy.id == id) {
        return Err(AppError::Message(
            "That safety copy is no longer there. Open the list again to see the ones that are."
                .into(),
        ));
    }
    let working = folder.join(RESTORING);
    remove_unfinished(&working);
    let result = bring_back(conn, folder, id, names, &working);
    remove_unfinished(&working);
    result
}

fn bring_back(
    conn: &mut Connection,
    folder: &Path,
    id: &str,
    names: &Names,
    working: &Path,
) -> Result<(), AppError> {
    std::fs::copy(file(folder, id), working)?;
    // A copy made before an upgrade is brought to the present tables first; the kept file stays as it was.
    let mut copy = Connection::open_with_flags(working, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    if is_sound(&copy) != Some(true) {
        return Err(AppError::Message(
            "This safety copy is damaged and cannot be brought back. Nothing was changed.".into(),
        ));
    }
    schema::check_not_newer(&copy)?;
    schema::upgrade(&mut copy, names, None)?;
    items::identify(&mut copy, names)?;
    keep_present(conn, folder, id)?;
    // Pulls that were there twice are settled again by the upgrade. The person was told when it happened first, so
    // the notice stays as it is: still there, or dismissed.
    let notice = conn
        .query_row(
            "SELECT pulls_saved_twice, safety_copy_id FROM upgrade_notice",
            [],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)),
        )
        .optional()
        .unwrap_or_default(); // the present history may be damaged
    copy.execute("DELETE FROM upgrade_notice", [])?;
    if let Some((twice, copy_id)) = notice {
        copy.execute(
            "INSERT INTO upgrade_notice (id, pulls_saved_twice, safety_copy_id) VALUES (1, ?1, ?2)",
            params![twice, copy_id],
        )?;
    }
    note_restored(&copy, id)?;
    // Page by page in one transaction, so it does not matter in which state the present file is.
    match Backup::new(&copy, conn)?.step(-1)? {
        StepResult::Done => Ok(()),
        _ => Err(AppError::Db(
            "Another program is using the file of your saved history, so nothing was changed. Close it, then try again."
                .into(),
        )),
    }
}

/// Makes sure that the history as it is now can be brought back too.
fn keep_present(conn: &Connection, folder: &Path, spare: &str) -> Result<(), AppError> {
    let is_empty = conn.query_row("SELECT NOT EXISTS (SELECT 1 FROM pulls)", [], |r| r.get(0));
    if matches!(is_empty, Ok(true)) {
        return Ok(());
    }
    // Somebody looking through the copies: the one shown now is among them, and the history from before must not make
    // room for it.
    if unchanged_since_restored(conn, folder) {
        return Ok(());
    }
    match create(conn, folder, SafetyReason::Restore, Some(spare)) {
        Err(_) if is_sound(conn) == Some(false) => keep_damaged(conn, folder),
        made => made.map(|_| ()),
    }
}

/// A history that cannot be read any more is kept as the plain files it consists of, for a repair tool. It is no
/// safety copy and not listed as one.
fn keep_damaged(conn: &Connection, folder: &Path) -> Result<(), AppError> {
    let Some(path) = conn.path().map(Path::new) else {
        return Ok(());
    };
    let kept = folder.join(format!("damaged-{}.{EXTENSION}", stamp()));
    std::fs::copy(path, &kept)?;
    let beside = |file: &Path| {
        let mut name = file.as_os_str().to_owned();
        name.push("-wal");
        PathBuf::from(name)
    };
    if beside(path).exists() {
        std::fs::copy(beside(path), beside(&kept))?;
    }
    wlog!(
        Level::Warn,
        "the damaged history was kept as {}",
        kept.display()
    );
    Ok(())
}

/// Everything that changes with the saved pulls and accounts.
fn state(conn: &Connection) -> rusqlite::Result<String> {
    conn.query_row(
        "SELECT IFNULL(GROUP_CONCAT(id || ' ' || revision || ' ' || timezone || ' ' || nickname, char(10)), '')
         FROM (SELECT * FROM accounts ORDER BY id)",
        [],
        |r| r.get(0),
    )
}

/// Writes down that a history is the one of a copy.
fn note_restored(conn: &Connection, id: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM restored", [])?;
    conn.execute(
        "INSERT INTO restored (id, safety_copy_id, state) VALUES (1, ?1, ?2)",
        params![id, state(conn)?],
    )?;
    Ok(())
}

/// Whether nothing changed since a copy was brought back that is still there.
fn unchanged_since_restored(conn: &Connection, folder: &Path) -> bool {
    let noted: rusqlite::Result<(String, String)> =
        conn.query_row("SELECT safety_copy_id, state FROM restored", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        });
    noted.is_ok_and(|(id, noted)| {
        state(conn).is_ok_and(|now| now == noted)
            && list(folder)
                .iter()
                .any(|copy| copy.id == id && copy.pulls.is_some())
    })
}
