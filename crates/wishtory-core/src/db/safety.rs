//! Copies of the whole history, made before anything that cannot be undone. They lie in `backups` beside the
//! database, and any of them can be brought back.
//!
//! The newest five are kept, and besides them every copy made before an upgrade: that one is the only history nobody
//! has converted yet, and it is the only file an older Wishtory can still read.

use super::schema;
use crate::{clock, error::AppError, identity::Names};
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use std::path::{Path, PathBuf};

const KEEP: usize = 5;
const PREFIX: &str = "wishtory-";
const EXTENSION: &str = "db";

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

/// Reads `wishtory-20261222T093600Z-clear`, or `…-clear-2` for a second one in the same second.
fn parse_id(id: &str) -> Option<(String, SafetyReason)> {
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
    let (word, again) = rest.split_once('-').unwrap_or((rest, "0"));
    if !again.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let reason = SafetyReason::ALL.into_iter().find(|r| r.as_str() == word)?;
    let created = format!(
        "{}-{}-{}T{}:{}:{}Z",
        &stamp[..4],
        &stamp[4..6],
        &stamp[6..8],
        &stamp[9..11],
        &stamp[11..13],
        &stamp[13..15]
    );
    Some((created, reason))
}

/// `None` for a file that is no history or cannot be read.
fn pulls_in(copy: &Path) -> Option<u32> {
    let conn = Connection::open_with_flags(copy, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    conn.query_row("SELECT COUNT(*) FROM pulls", [], |r| r.get(0))
        .ok()
}

/// Newest first.
pub fn list(folder: &Path) -> Vec<SafetyCopy> {
    let mut copies: Vec<SafetyCopy> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension()? != EXTENSION {
                return None;
            }
            let id = path.file_stem()?.to_str()?.to_owned();
            let (created, reason) = parse_id(&id)?;
            let size = entry
                .metadata()
                .ok()
                .filter(std::fs::Metadata::is_file)?
                .len();
            Some(SafetyCopy {
                id,
                created,
                size,
                pulls: pulls_in(&path),
                reason,
            })
        })
        .collect();
    copies.sort_by(|a, b| (&b.created, &b.id).cmp(&(&a.created, &a.id)));
    copies
}

fn file(folder: &Path, id: &str) -> PathBuf {
    folder.join(format!("{id}.{EXTENSION}"))
}

/// Whether two files hold the same. A file that cannot be read is like no other.
fn same_content(a: &Path, b: &Path) -> bool {
    let size = |path| std::fs::metadata(path).map(|m| m.len()).ok();
    size(a).is_some()
        && size(a) == size(b)
        && matches!((std::fs::read(a), std::fs::read(b)), (Ok(a), Ok(b)) if a == b)
}

/// Copies the database behind `conn`, removes the oldest copies beyond the ones kept and returns the id of the new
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
    std::fs::create_dir_all(folder).map_err(|e| failed(&e))?;
    let stamp: String = clock::format(clock::utc_now())
        .chars()
        .filter(|c| *c != '-' && *c != ':')
        .map(|c| if c == ' ' { 'T' } else { c })
        .collect();
    let base = format!("{PREFIX}{stamp}Z-{}", reason.as_str());
    let (id, path) = (1..100)
        .map(|n| {
            if n == 1 {
                base.clone()
            } else {
                format!("{base}-{n}")
            }
        })
        .map(|id| (id.clone(), file(folder, &id)))
        .find(|(_, path)| !path.exists())
        .ok_or_else(|| failed(&"no free name"))?;
    // Written under another name first, so a copy that was cut short is never listed as one.
    let unfinished = folder.join(format!("{id}.part"));
    let _ = std::fs::remove_file(&unfinished);
    let written = conn
        .execute("VACUUM INTO ?1", [unfinished.to_string_lossy()])
        .map_err(|e| failed(&e));
    // An upgrade that was cut short starts again from the same history. Its copies are never removed, so a second one
    // of the same content would only fill the disk.
    if written.is_ok()
        && reason == SafetyReason::Upgrade
        && let Some(same) = list(folder).into_iter().find(|copy| {
            copy.reason == reason && same_content(&file(folder, &copy.id), &unfinished)
        })
    {
        let _ = std::fs::remove_file(&unfinished);
        return Ok(same.id);
    }
    written
        .and_then(|_| std::fs::rename(&unfinished, &path).map_err(|e| failed(&e)))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&unfinished);
        })?;
    for old in list(folder)
        .iter()
        .filter(|copy| copy.reason != SafetyReason::Upgrade)
        .skip(KEEP)
        .filter(|copy| Some(copy.id.as_str()) != spare)
    {
        let _ = std::fs::remove_file(file(folder, &old.id));
    }
    Ok(id)
}

/// Replaces everything behind `conn` with a copy, in one transaction. The history as it is now is copied first.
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
    let source = folder.join("restoring.part");
    let result = (|| {
        std::fs::copy(file(folder, id), &source)?;
        // A copy made before an upgrade is brought to the present tables first; the kept file stays as it was.
        let mut copy = Connection::open_with_flags(&source, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        let sound: String = copy.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
        if sound != "ok" {
            return Err(AppError::Message(
                "This safety copy is damaged and cannot be brought back. Nothing was changed."
                    .into(),
            ));
        }
        schema::check_not_newer(&copy)?;
        // Pulls that were there twice are settled again. The person was told when it happened first, so this leaves
        // the notice as it is: still there, or dismissed.
        schema::upgrade(&mut copy, names, None)?;
        copy.close().map_err(|(_, e)| e)?;
        create(conn, folder, SafetyReason::Restore, Some(id))?;
        conn.execute("ATTACH DATABASE ?1 AS copy", [source.to_string_lossy()])?;
        let replaced = replace(conn);
        let detached = conn.execute_batch("DETACH DATABASE copy;");
        replaced?;
        Ok(detached?)
    })();
    let _ = std::fs::remove_file(&source);
    result
}

fn replace(conn: &mut Connection) -> Result<(), AppError> {
    let tx = conn.transaction()?;
    tx.execute_batch(
        "DELETE FROM sync_marks; DELETE FROM pulls; DELETE FROM items; DELETE FROM accounts;
         INSERT INTO accounts SELECT * FROM copy.accounts;
         INSERT INTO items SELECT * FROM copy.items;
         INSERT INTO pulls SELECT * FROM copy.pulls;
         INSERT INTO sync_marks SELECT * FROM copy.sync_marks;",
    )?;
    tx.commit()?;
    Ok(())
}
