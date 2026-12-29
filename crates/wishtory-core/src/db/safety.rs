//! Copies of the whole history, made on request or before a change. They lie in `backups` beside the
//! database, and any of them can be brought back.
//!
//! What is kept:
//!
//! * every copy the person asked for,
//! * every copy made before an upgrade: it is the only history nobody has converted yet, and the only file an older
//!   Wishtory can still read,
//! * the newest five made before something was deleted, the newest five made before an import, and the newest five made
//!   before a refresh or a catalog changed saved pulls. Each kind has places of its own, so that many imports do not push
//!   out the history somebody deleted,
//! * the newest one made before another was brought back, so that looking through the copies pushes none of them out,
//! * and every other one until a newer copy has each of its pulls. However many that leaves: nothing else has those pulls.

mod values;

use super::{
    connect, items,
    schema::{self, MadeBy},
};
use crate::{catalog::Catalog, clock, error::AppError, identity::Names, logging::Level};
use rusqlite::{
    Connection, OpenFlags, OptionalExtension,
    backup::{Backup, StepResult},
    params,
};
use serde::Serialize;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock},
};

const KEEP: usize = 5;
const PREFIX: &str = "wishtory-";
const EXTENSION: &str = "db";
/// The working copy of a restore.
const RESTORING: &str = "restoring.part";
/// What the name of a damaged history that is kept begins with.
const DAMAGED: &str = "damaged-";

/// Why a copy was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum SafetyReason {
    Manual,
    Upgrade,
    Clear,
    DeleteAccount,
    Restore,
    /// Also a backup from the cloud.
    Import,
    /// A refresh was about to change or remove a saved pull.
    Refresh,
    /// A new game catalog showed that two saved pulls are one.
    Catalog,
}

impl SafetyReason {
    const ALL: [SafetyReason; 8] = [
        SafetyReason::Manual,
        SafetyReason::Upgrade,
        SafetyReason::Clear,
        SafetyReason::DeleteAccount,
        SafetyReason::Restore,
        SafetyReason::Import,
        SafetyReason::Refresh,
        SafetyReason::Catalog,
    ];

    fn as_str(self) -> &'static str {
        match self {
            SafetyReason::Manual => "manual",
            SafetyReason::Upgrade => "upgrade",
            SafetyReason::Clear => "clear",
            SafetyReason::DeleteAccount => "delete_account",
            SafetyReason::Restore => "restore",
            SafetyReason::Import => "import",
            SafetyReason::Refresh => "refresh",
            SafetyReason::Catalog => "catalog",
        }
    }
}

/// A local copy of the whole history, including account nicknames.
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
    /// Pulls that were there twice, as two sources had them, and are now there once.
    pub pulls_saved_twice: u32,
    /// Pulls that may still be there twice: two sources had them, but nothing proves that they are the same. All were kept.
    /// A refresh or a file that has every pull puts it right.
    pub pulls_maybe_twice: u32,
    /// Pulls that the older version had left out of a ten-pull, because the row of another one had their id. That row
    /// still said which item they were.
    pub pulls_brought_back: u32,
    /// Pulls of items that neither the old history nor the game catalog says the rarity of. They are saved, and a catalog
    /// that knows them, a refresh or a file puts it right. Until then no counter runs across them.
    pub pulls_without_rarity: u32,
    /// The history as it was before. Its file is this id with `.db`, in the folder of the safety copies.
    pub safety_copy_id: String,
}

impl UpgradeNotice {
    pub fn read(conn: &Connection) -> Result<Option<Self>, AppError> {
        let count = |count: i64| u32::try_from(count).unwrap_or(u32::MAX);
        let notice = read_notice(conn)?;
        Ok(notice.map(|(counts, safety_copy_id)| {
            let [twice, maybe, back, without_rarity] = counts.map(count);
            Self {
                pulls_saved_twice: twice,
                pulls_maybe_twice: maybe,
                pulls_brought_back: back,
                pulls_without_rarity: without_rarity,
                safety_copy_id,
            }
        }))
    }
}

/// The counts of a notice in the order of its fields, and the safety copy.
type Notice = ([i64; 4], String);

fn read_notice(conn: &Connection) -> Result<Option<Notice>, AppError> {
    Ok(conn
        .query_row(
            "SELECT pulls_saved_twice, pulls_maybe_twice, pulls_brought_back, pulls_without_rarity, safety_copy_id
             FROM upgrade_notice",
            [],
            |r| Ok(([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?], r.get(4)?)),
        )
        .optional()?)
}

pub fn write_notice(
    conn: &Connection,
    [twice, maybe, back, without_rarity]: [i64; 4],
    safety_copy: &str,
) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO upgrade_notice
            (id, pulls_saved_twice, pulls_maybe_twice, pulls_brought_back, pulls_without_rarity, safety_copy_id)
         VALUES (1, ?1, ?2, ?3, ?4, ?5)",
        params![twice, maybe, back, without_rarity, safety_copy],
    )?;
    Ok(())
}

/// An import that can be undone: nothing has been saved since.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct LastImport {
    /// The history as it was before; what `undo_import` takes.
    pub safety_copy_id: String,
    /// When it was imported, in UTC, like `2026-12-22T09:36:00Z`.
    pub created: String,
    /// How many pulls came with it.
    pub added: u32,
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

const COUNT_PULLS: &str = "SELECT COUNT(*) FROM pulls WHERE NOT maybe_twice";

/// `None` for a file that cannot be read, that is no history, or that has a part Wishtory never made.
fn pulls_in(copy: &Path) -> Option<u32> {
    let conn = connect::open_to_read(copy).ok()?;
    if schema::made_by(&conn).ok()? == MadeBy::Other {
        return None;
    }
    let count = |sql: &str| conn.query_row(sql, [], |r| r.get(0)).ok();
    // The history of an older version does not say which pulls may be there twice.
    count(COUNT_PULLS).or_else(|| count("SELECT COUNT(*) FROM pulls"))
}

/// Check the rows before displaying a count. Internal searches by id need
/// not read the complete history of every unrelated copy.
pub fn verified_list(folder: &Path) -> Vec<SafetyCopy> {
    let mut copies = list(folder);
    for copy in &mut copies {
        if !usable(folder, copy) {
            copy.pulls = None;
        }
    }
    copies
}

/// Never rely on the count alone to decide that a copy still protects a history.
fn usable(folder: &Path, copy: &SafetyCopy) -> bool {
    if copy.pulls.is_none() {
        return false;
    }
    let path = file(folder, &copy.id);
    connect::open_to_read(&path).is_ok_and(|conn| {
        if schema::version(&conn).is_ok_and(|v| v < schema::VERSION) {
            try_recovery(&path, &copy.id).is_some()
        } else {
            check(&conn).is_ok()
        }
    })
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

pub fn file(folder: &Path, id: &str) -> PathBuf {
    folder.join(format!("{id}.{EXTENSION}"))
}

/// Removes a working file and whatever SQLite put beside it. One of these left over from a run that was cut short
/// would be taken for part of the next file of that name.
pub fn remove_unfinished(file: &Path) {
    for more in ["", "-journal", "-wal", "-shm"] {
        let _ = std::fs::remove_file(beside(file, more));
    }
}

/// The path of a file with more at the end of its name.
pub fn beside(file: &Path, more: &str) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(more);
    PathBuf::from(name)
}

/// Copies a file and waits until the disk has it, so that a power cut leaves either all of it or a file that nobody has
/// given its name yet.
pub fn copy_to_the_disk(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::copy(from, to)?;
    std::fs::OpenOptions::new().write(true).open(to)?.sync_all()
}

/// Waits until the disk has the new name of a file. NTFS writes names down in their order by itself.
pub fn sync_folder(file: &Path) {
    #[cfg(unix)]
    if let Some(Ok(folder)) = file.parent().map(std::fs::File::open) {
        let _ = folder.sync_all();
    }
    #[cfg(not(unix))]
    let _ = file;
}

/// Removes what a run that was cut short left half-written. Only to be called while no copy is being made.
pub fn clean_up(folder: &Path) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let is_ours = [PREFIX, RESTORING, DAMAGED]
            .iter()
            .any(|word| name.starts_with(word));
        if is_ours && name.contains(".part") {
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

/// Refuses a copy that cannot take the place of the history. To be called before anything else reads it.
pub fn check(copy: &Connection) -> Result<(), AppError> {
    let damaged = || {
        AppError::Message(
            "This safety copy is damaged and cannot be brought back. Nothing was changed. Choose another one."
                .into(),
        )
    };
    match schema::made_by(copy) {
        Ok(MadeBy::Wishtory) => {}
        Ok(MadeBy::Newer) => return schema::check_not_newer(copy),
        Ok(MadeBy::Other) => {
            return Err(AppError::Message(
                "Another program has changed this safety copy, or it is not one of Wishtory's: it holds something Wishtory never writes, or lacks something it always does. Nothing was changed. Choose another one."
                    .into(),
            ));
        }
        Err(e) if is_damage(&e) => return Err(damaged()),
        Err(e) => return Err(e.into()),
    }
    if !intact(copy).unwrap_or(false) {
        return Err(damaged());
    }
    Ok(())
}

/// A damaged index can hide an entire account from lookup even when every
/// page passes `quick_check`. Check indexes as well before replacing a history.
fn intact(copy: &Connection) -> rusqlite::Result<bool> {
    let result: String = copy.query_row("PRAGMA integrity_check(1)", [], |r| r.get(0))?;
    if result != "ok" {
        return Ok(false);
    }
    if schema::version(copy)? < schema::VERSION {
        // The upgrade reconstructs accounts for old pulls and creates these links.
        return Ok(true);
    }
    // SQLite checks neither foreign keys nor the game of the referenced
    // item above. A pull without its account or its game's item is invisible.
    if copy.prepare("PRAGMA foreign_key_check")?.exists([])? {
        return Ok(false);
    }
    let mut wrong_game = copy.prepare(
        "SELECT 1 FROM pulls p JOIN accounts a ON a.id = p.account_id
         JOIN items i ON i.id = p.item WHERE i.game <> a.game",
    )?;
    Ok(!wrong_game.exists([])? && values::readable(copy)?)
}

/// Do all work that may fail on a private database before replacing the history.
/// During recovery the original copy serves as the pre-upgrade safety copy.
fn prepare(copy: &mut Connection, names: &Names, original: Option<&str>) -> Result<(), AppError> {
    check(copy)?;
    if schema::version(copy)? < schema::VERSION {
        schema::upgrade(copy, names, original).map_err(|_| AppError::Message(
            "Wishtory could not upgrade this safety copy. Nothing was changed. Choose another one.".into(),
        ))?;
        check(copy)?;
    }
    items::identify(copy, names, || Ok(()))?;
    Ok(())
}

pub fn prepare_recovery(copy: &mut Connection, original: Option<&str>) -> Result<u32, AppError> {
    static NAMES: LazyLock<Names> = LazyLock::new(|| Names::new(Arc::new(Catalog::bundled())));
    prepare(copy, &NAMES, original)?;
    let count = copy.query_row(COUNT_PULLS, [], |row| row.get(0))?;
    if count == 0 {
        return Err(AppError::Message(
            "This safety copy has no counted pulls. Nothing was changed. Choose another one."
                .into(),
        ));
    }
    Ok(count)
}

/// Try the actual upgrade in a private temporary database. An apparently
/// complete old schema may still fail while its tables are converted.
fn try_recovery(path: &Path, id: &str) -> Option<u32> {
    let source = connect::open_to_read(path).ok()?;
    let mut trial = connect::open(Path::new(""), OpenFlags::default()).ok()?;
    let result = Backup::new(&source, &mut trial).ok()?.step(-1).ok()?;
    if !matches!(result, StepResult::Done) {
        return None;
    }
    prepare_recovery(&mut trial, Some(id)).ok()
}

/// The newest usable copy, with its counted pulls after the upgrade.
pub fn newest_sound(folder: &Path) -> Option<SafetyCopy> {
    list(folder).into_iter().find_map(|mut copy| {
        copy.pulls.filter(|count| *count > 0)?;
        copy.pulls = Some(try_recovery(&file(folder, &copy.id), &copy.id)?);
        Some(copy)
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
        // One without a number of pulls has something in it that must not be read.
        .filter(|copy| copy.reason == SafetyReason::Upgrade && copy.pulls.is_some())
        // One that cannot be compared is not the same.
        .find(|copy| is_same(copy).unwrap_or(false))
        .map(|copy| copy.id)
}

/// Which copies share their places, and how many places they have. `None` for those that always stay.
fn places(reason: SafetyReason) -> Option<(SafetyReason, usize)> {
    use SafetyReason::{Catalog, Clear, DeleteAccount, Import, Manual, Refresh, Restore, Upgrade};
    match reason {
        Manual | Upgrade => None,
        Restore => Some((Restore, 1)),
        Clear | DeleteAccount => Some((Clear, KEEP)),
        Import => Some((Import, KEEP)),
        Refresh | Catalog => Some((Refresh, KEEP)),
    }
}

/// Whether one copy has every pull of another. Two that cannot be compared are not taken for that.
fn holds_all_of(folder: &Path, newer: &SafetyCopy, older: &SafetyCopy) -> bool {
    let (Some(has), Some(needs)) = (newer.pulls, older.pulls) else {
        return false;
    };
    if has < needs {
        return false;
    }
    let compare = || -> rusqlite::Result<bool> {
        let conn = connect::open_to_read(&file(folder, &newer.id))?;
        conn.execute(
            "ATTACH DATABASE ?1 AS older",
            [file(folder, &older.id).to_string_lossy()],
        )?;
        let pulls = |copy: &str, counts: i32| {
            format!(
                "SELECT a.game, a.uid, p.time, p.wish_type,
                        CASE i.item_id WHEN '' THEN i.name ELSE i.item_id END AS item, {counts} AS n
                 FROM {copy}.pulls p JOIN {copy}.accounts a ON a.id = p.account_id
                 JOIN {copy}.items i ON i.id = p.item"
            )
        };
        conn.query_row(
            &format!(
                "SELECT NOT EXISTS (SELECT 1 FROM ({} UNION ALL {})
                 GROUP BY game, uid, time, wish_type, item HAVING SUM(n) > 0)",
                pulls("older", 1),
                pulls("main", -1),
            ),
            [],
            |r| r.get(0),
        )
    };
    compare().unwrap_or(false)
}

/// Removes the copies nobody needs any more; see the top of this file. The one that was just `made` stays, and `spare`.
fn thin_out(folder: &Path, made: &str, spare: Option<&str>) {
    let copies = list(folder);
    let mut taken: HashMap<SafetyReason, usize> = HashMap::new();
    // Only check a database once it could actually replace another copy.
    // A zero count can mean that every row is a possible duplicate.
    let mut verified = HashMap::new();
    let mut can_restore = |copy: &SafetyCopy| {
        *verified
            .entry(copy.id.clone())
            .or_insert_with(|| usable(folder, copy))
    };
    for (at, copy) in copies.iter().enumerate() {
        let Some((kind, places)) = places(copy.reason) else {
            continue;
        };
        let count = taken.entry(kind).or_default();
        *count += 1;
        if *count <= places || copy.id == made || spare == Some(&copy.id) {
            continue;
        }
        // One that had no place before was compared with all the others then.
        let has_lost_its_place = *count == places + 1;
        let is_in_another = copies[..at]
            .iter()
            // A manual copy may leave the folder at any time. Never rely on it to retire another.
            .filter(|newer| newer.reason != SafetyReason::Manual)
            .filter(|newer| has_lost_its_place || newer.id == made)
            .any(|newer| holds_all_of(folder, newer, copy) && can_restore(newer));
        if is_in_another && can_restore(copy) {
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
    if reason == SafetyReason::Upgrade
        && let Some(same) = already_copied(conn, folder)
    {
        return Ok(same);
    }
    let id = write_copy(conn, folder, reason, |_, id| Ok(id))?;
    thin_out(folder, &id, spare);
    Ok(id)
}

/// A request to keep this history never retires another copy, even if it holds the same pulls.
pub fn create_manual(conn: &Connection, folder: &Path) -> Result<SafetyCopy, AppError> {
    let empty: bool = conn.query_row("SELECT NOT EXISTS(SELECT 1 FROM accounts)", [], |r| {
        r.get(0)
    })?;
    if empty {
        return Err(AppError::Message(
            "There is no history to copy yet. Refresh a game or import a file first.".into(),
        ));
    }
    write_copy(conn, folder, SafetyReason::Manual, |path, id| {
        verified_copy(path, id).ok_or_else(|| {
            AppError::Io(
                "Wishtory could not verify that the new safety copy can be restored. Your history and earlier copies are unchanged. Keep them and try again.".into(),
            )
        })
    })
}

fn verified_copy(path: &Path, id: String) -> Option<SafetyCopy> {
    let name = parse_id(&id)?;
    let copy = connect::open_to_read(path).ok()?;
    check(&copy).ok()?;
    let pulls = copy.query_row(COUNT_PULLS, [], |r| r.get(0)).ok()?;
    Some(SafetyCopy {
        id,
        created: name.created,
        size: path.metadata().ok()?.len(),
        pulls: Some(pulls),
        reason: name.reason,
    })
}

/// Called with the writer held. Inspect the finished database under its temporary name so
/// a failure never leaves a copy in the list, even briefly.
fn write_copy<T>(
    conn: &Connection,
    folder: &Path,
    reason: SafetyReason,
    inspect: impl FnOnce(&Path, String) -> Result<T, AppError>,
) -> Result<T, AppError> {
    let failed = |e: &dyn std::fmt::Display| {
        AppError::Io(format!(
            "Wishtory could not make a safety copy of your history, so nothing was changed ({e}). Check that the disk has free space, then try again."
        ))
    };
    std::fs::create_dir_all(folder).map_err(|e| failed(&e))?;
    let stamp = stamp();
    let of_this_second = format!("{PREFIX}{stamp}-");
    let mut number = std::fs::read_dir(folder)
        .map_err(|e| failed(&e))?
        .flatten()
        .filter_map(|entry| {
            let name = entry.path().file_stem()?.to_str()?.to_owned();
            let is_of_this = name.starts_with(&of_this_second);
            is_of_this.then(|| parse_id(&name)).flatten()
        })
        .map(|name| name.number)
        .max()
        .unwrap_or(0);
    let first = of_this_second + reason.as_str();
    // A spelling the list ignores can still open the same file on Windows. Never clean
    // up an occupied name. VACUUM INTO accepts the empty file we reserve here.
    let (id, path, unfinished) = 'next: loop {
        number = number.checked_add(1).ok_or_else(|| {
            AppError::Io(
                "The safety copy name is already in use. Wait a second and try again.".into(),
            )
        })?;
        let id = if number == 1 {
            first.clone()
        } else {
            format!("{first}-{number}")
        };
        let path = file(folder, &id);
        let unfinished = folder.join(format!("{id}.part"));
        for name in [&path, &unfinished] {
            for more in ["", "-journal", "-wal", "-shm"] {
                if beside(name, more).try_exists().map_err(|e| failed(&e))? {
                    continue 'next;
                }
            }
        }
        let mut reserve = std::fs::OpenOptions::new();
        reserve.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut reserve, 0o600);
        match reserve.open(&unfinished) {
            Ok(_) => break (id, path, unfinished),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(failed(&e)),
        }
    };
    conn.execute("VACUUM INTO ?1", [unfinished.to_string_lossy()])
        .map_err(|e| if is_damage(&e) { e.into() } else { failed(&e) })
        .and_then(|_| inspect(&unfinished, id))
        .and_then(|result| {
            std::fs::rename(&unfinished, &path).map_err(|e| failed(&e))?;
            sync_folder(&path);
            Ok(result)
        })
        .inspect_err(|_| remove_unfinished(&unfinished))
}

/// The same for a change that is being made in a transaction: another connection still sees what was there before it.
/// Only what really changes something needs a copy, and that is not known earlier.
pub fn create_before_commit(database: &Path, reason: SafetyReason) -> Result<String, AppError> {
    let before = connect::open_to_read(database)?;
    before.execute_batch("PRAGMA busy_timeout = 5000;")?;
    create(&before, &folder(database), reason, None)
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
    let mut copy = connect::open(working, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    prepare(&mut copy, names, None)?;
    keep_present(conn, folder, id)?;
    // Pulls that were there twice are settled again by the upgrade. The person was told when it happened first, so
    // the notice stays as it is: still there, or dismissed.
    let notice = read_notice(conn).unwrap_or_default(); // the present history may be damaged
    copy.execute("DELETE FROM upgrade_notice", [])?;
    if let Some((counts, copy_id)) = notice {
        write_notice(&copy, counts, &copy_id)?;
    }
    note(&copy, RESTORED, id, 0)?;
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
    if unchanged_since(conn, folder, RESTORED).is_some() {
        return Ok(());
    }
    match create(conn, folder, SafetyReason::Restore, Some(spare)) {
        Err(_) if is_sound(conn) == Some(false) => match conn.path() {
            Some(path) => keep_damaged(Path::new(path), folder),
            None => Ok(()),
        },
        made => made.map(|_| ()),
    }
}

/// A history that cannot be read any more is kept as the plain files it consists of, for a repair tool. It is no
/// safety copy and not listed as one. Its log comes first, so where the file is, everything is.
pub fn keep_damaged(history: &Path, folder: &Path) -> Result<(), AppError> {
    let kept = folder.join(format!("{DAMAGED}{}.{EXTENSION}", stamp()));
    let logs = ["-journal", "-wal"].map(|log| (beside(history, log), beside(&kept, log)));
    let files = logs.into_iter().chain([(history.to_owned(), kept.clone())]);
    for (from, to) in files.filter(|(from, _)| from.exists()) {
        let unfinished = beside(&to, ".part");
        copy_to_the_disk(&from, &unfinished)?;
        std::fs::rename(&unfinished, &to)?;
    }
    sync_folder(&kept);
    wlog!(
        Level::Warn,
        "the damaged history was kept as {}",
        kept.display()
    );
    Ok(())
}

/// Everything that changes with the saved pulls and accounts.
pub fn state(conn: &Connection) -> rusqlite::Result<String> {
    conn.query_row(
        "SELECT IFNULL(GROUP_CONCAT(id || ' ' || revision || ' ' || timezone || ' ' || nickname, char(10)), '')
         FROM (SELECT * FROM accounts ORDER BY id)",
        [],
        |r| r.get(0),
    )
}

/// The words of the table `last_steps`.
const RESTORED: &str = "restored";
const IMPORTED: &str = "imported";

/// Writes down that a copy was brought back, or was made before an import, and what the accounts look like after it.
fn note(conn: &Connection, step: &str, id: &str, added: usize) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO last_steps (step, safety_copy_id, state, added) VALUES (?1, ?2, ?3, ?4)",
        params![step, id, state(conn)?, i64::try_from(added).unwrap_or(i64::MAX)],
    )?;
    Ok(())
}

/// The copy that goes with the last step of this kind, with the pulls the step added, when nothing changed since and the
/// copy is still there and can be read.
fn unchanged_since(conn: &Connection, folder: &Path, step: &str) -> Option<(SafetyCopy, u32)> {
    let noted: rusqlite::Result<(String, String, u32)> = conn.query_row(
        "SELECT safety_copy_id, state, added FROM last_steps WHERE step = ?1",
        [step],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    );
    let (id, noted, added) = noted.ok()?;
    if state(conn).ok()? != noted {
        return None;
    }
    let copy = list(folder).into_iter().find(|copy| copy.id == id)?;
    usable(folder, &copy).then_some((copy, added))
}

/// To be called in the transaction of an import that changed something, with the copy made before it.
pub fn note_import(conn: &Connection, id: &str, added: usize) -> rusqlite::Result<()> {
    note(conn, IMPORTED, id, added)
}

/// To be called after a change that takes no pull away and brings none, with the state from before it: the last import can
/// still be undone.
pub fn keep_the_last_import(conn: &Connection, before: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE last_steps SET state = ?1 WHERE step = ?2 AND state = ?3",
        params![state(conn)?, IMPORTED, before],
    )?;
    Ok(())
}

pub fn last_import(conn: &Connection, folder: &Path) -> Option<LastImport> {
    let (copy, added) = unchanged_since(conn, folder, IMPORTED)?;
    Some(LastImport {
        safety_copy_id: copy.id,
        created: copy.created,
        added,
    })
}
