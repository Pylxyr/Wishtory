//! The saved history: one `SQLite` file in the app-data folder, with every account in it.
//!
//! What is stored is only what cannot be worked out: accounts, items, pulls and how far each download got. Every
//! write that changes an account raises its revision, which is how the analysis in memory knows it is out of date.

mod items;
mod merge;
mod safety;
mod schema;
#[cfg(test)]
mod tests;

pub use merge::{Saved, SyncMarks};
pub use safety::{SafetyCopy, SafetyReason, UpgradeNotice};

use crate::{
    catalog::Catalog,
    error::AppError,
    identity::{Item, Names},
    models::{Account, Game, Kind, Pull},
    nickname::clean_nickname,
};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError, RwLock, TryLockError,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
};

/// Read-only connections next to the writer. The database is in WAL mode, so a refresh's merge
/// does not block a read, and two reads do not wait for each other.
const READERS: usize = 2;

/// One account's worth of pulls to save.
#[derive(Debug, Clone)]
pub struct AccountPulls {
    pub game: Game,
    pub uid: String,
    /// The server's clock, in hours from UTC. A file only gets to say it for an account that is new.
    pub tz: i32,
    pub pulls: Vec<Pull>,
}

/// Which state of an account something was worked out from. It changes with every write to the account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Stamp {
    account: i64,
    revision: i64,
    /// Raised when a safety copy is brought back, because account numbers and revisions then start over.
    generation: u64,
}

/// One saved pull, oldest first in [`SavedAccount::pulls`].
#[derive(Debug, Clone)]
pub struct SavedPull {
    pub id: String,
    pub time: String,
    pub wish_type: String,
    pub gacha_id: String,
    /// Position in [`SavedAccount::items`].
    pub item: usize,
}

/// Everything saved about one account, read in one go.
#[derive(Debug, Clone)]
pub struct SavedAccount {
    pub stamp: Stamp,
    pub game: Game,
    pub timezone: i32,
    pub items: Vec<Item>,
    /// Oldest first.
    pub pulls: Vec<SavedPull>,
}

#[cfg(test)]
impl SavedAccount {
    /// What [`Db::load`] would return after saving `pulls` (oldest first) from the game.
    pub fn of(names: &Names, game: Game, timezone: i32, pulls: &[Pull]) -> Self {
        let mut items: Vec<Item> = Vec::new();
        let pulls = pulls
            .iter()
            .map(|pull| {
                let item = names.describe(game, pull, true);
                let at = items.iter().position(|i| *i == item).unwrap_or_else(|| {
                    items.push(item);
                    items.len() - 1
                });
                SavedPull {
                    id: pull.id.clone(),
                    time: pull.time.clone(),
                    wish_type: pull.gacha_type.clone(),
                    gacha_id: pull.gacha_id.clone(),
                    item: at,
                }
            })
            .collect();
        Self {
            stamp: Stamp {
                account: 1,
                revision: 0,
                generation: 0,
            },
            game,
            timezone,
            items,
            pulls,
        }
    }
}

/// Where a pull goes among those of the same second: by its number for the ids the games (and other tools) use, and
/// before all of those, in the order they came, for ids that are not numbers.
fn order_in_second(id: &str, position: u32) -> i64 {
    match id.parse::<i64>() {
        Ok(number) if number >= 0 => number,
        _ => i64::from(position) - 1_000_000,
    }
}

/// Cheap to clone; every clone shares the same connections.
#[derive(Clone)]
pub struct Db {
    path: PathBuf,
    writer: Arc<Mutex<Connection>>,
    readers: Arc<[Mutex<Connection>]>,
    next_reader: Arc<AtomicUsize>,
    names: Arc<RwLock<Arc<Names>>>,
    generation: Arc<AtomicU64>,
}

/// What a person can do about a file `SQLite` cannot read.
fn damaged(path: &Path) -> AppError {
    let folder = safety::folder(path);
    let advice = match safety::list(&folder).first() {
        Some(copy) => format!(
            "To go back to the newest safety copy, move that file somewhere else, copy \"{}.db\" from {} to its place and give it the name \"{}\".",
            copy.id,
            folder.display(),
            path.file_name().unwrap_or_default().to_string_lossy()
        ),
        None => "Move the file somewhere else to start with an empty history, and keep it: a repair tool may still read it. A file you exported or a cloud backup brings your pulls back.".into(),
    };
    AppError::Db(format!(
        "Your saved history cannot be read because its file is damaged: {}. Nothing was changed. {advice}",
        path.display()
    ))
}

fn is_damage(e: &rusqlite::Error) -> bool {
    matches!(
        e.sqlite_error_code(),
        Some(rusqlite::ErrorCode::NotADatabase | rusqlite::ErrorCode::DatabaseCorrupt)
    )
}

impl Db {
    /// Opens the history with the catalog this version came with; see [`Db::open_with`].
    pub fn open(path: &Path) -> Result<Db, AppError> {
        Self::open_with(path, Arc::new(Catalog::bundled()))
    }

    /// Opens the history, creating it when there is none, and brings one from an older version up to date after
    /// copying it. `catalog` tells which item each record means.
    pub fn open_with(path: &Path, catalog: Arc<Catalog>) -> Result<Db, AppError> {
        let names = Arc::new(Names::new(catalog));
        let mut conn = Connection::open(path)?;
        conn.execute_batch("PRAGMA busy_timeout = 5000;")?;
        // The first reads find out whether the file is a database at all. Nothing is written before it is known that
        // it is sound and that this version understands it.
        let readable = |e: rusqlite::Error| {
            if is_damage(&e) {
                damaged(path)
            } else {
                e.into()
            }
        };
        let old = schema::has_old_history(&conn).map_err(readable)?;
        schema::check_not_newer(&conn)?;
        let mut safety_copy = None;
        if old {
            let sound: String = conn
                .query_row("PRAGMA quick_check(1)", [], |row| row.get(0))
                .map_err(readable)?;
            if sound != "ok" {
                return Err(damaged(path));
            }
            let id = safety::create(&conn, &safety::folder(path), SafetyReason::Upgrade, None)?;
            safety_copy = Some(id);
        }
        // WAL with `synchronous = NORMAL` cannot corrupt the file on a crash; at worst a power cut loses the last few
        // commits, which the next refresh downloads again. It makes every merge noticeably cheaper.
        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;")?;
        schema::upgrade(&mut conn, &names, safety_copy.as_deref())?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        items::identify(&mut conn, &names)?;
        let mut readers = Vec::with_capacity(READERS);
        for _ in 0..READERS {
            let reader = Connection::open_with_flags(
                path,
                OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
            )?;
            reader.execute_batch("PRAGMA busy_timeout = 5000;")?;
            readers.push(Mutex::new(reader));
        }
        Ok(Db {
            path: path.to_owned(),
            writer: Arc::new(Mutex::new(conn)),
            readers: readers.into(),
            next_reader: Arc::new(AtomicUsize::new(0)),
            names: Arc::new(RwLock::new(names)),
            generation: Arc::new(AtomicU64::new(0)),
        })
    }

    fn conn(&self) -> MutexGuard<'_, Connection> {
        self.writer.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A read-only connection: the first one that is free, or the next in turn when all are busy.
    fn reader(&self) -> MutexGuard<'_, Connection> {
        for reader in self.readers.iter() {
            match reader.try_lock() {
                Ok(guard) => return guard,
                Err(TryLockError::Poisoned(e)) => return e.into_inner(),
                Err(TryLockError::WouldBlock) => {}
            }
        }
        let turn = self.next_reader.fetch_add(1, Ordering::Relaxed) % self.readers.len();
        self.readers[turn]
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs blocking database (and file) work off the async runtime's worker threads.
    pub async fn run<T, F>(&self, work: F) -> Result<T, AppError>
    where
        T: Send + 'static,
        F: FnOnce(&Db) -> Result<T, AppError> + Send + 'static,
    {
        let db = self.clone();
        tokio::task::spawn_blocking(move || work(&db))
            .await
            .map_err(|e| AppError::Io(format!("A background task failed: {e}")))?
    }

    /// The catalog records are identified with.
    pub fn names(&self) -> Arc<Names> {
        self.names
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Uses another catalog from now on, and looks again at every item the last one did not know. Returns how many
    /// it knows now.
    pub fn use_catalog(&self, catalog: Arc<Catalog>) -> Result<usize, AppError> {
        let names = Arc::new(Names::new(catalog));
        *self.names.write().unwrap_or_else(PoisonError::into_inner) = names.clone();
        items::identify(&mut self.conn(), &names)
    }

    // ---- Saving ----

    /// Saves pulls the game's own history server returned. Returns how many were not saved before.
    pub fn merge(&self, game: &str, uid: &str, tz: i32, pulls: &[Pull]) -> Result<usize, AppError> {
        let game = Game::parse(game)
            .ok_or_else(|| AppError::Format(format!("unknown game \"{game}\"")))?;
        let block = AccountPulls {
            game,
            uid: uid.into(),
            tz,
            pulls: pulls.to_vec(),
        };
        Ok(self.save_download(&block, &SyncMarks::new())?.added.len())
    }

    /// Saves a download and, in the same transaction, how far each finished wish type is now complete.
    pub fn save_download(
        &self,
        block: &AccountPulls,
        marks: &SyncMarks,
    ) -> Result<Saved, AppError> {
        let names = self.names();
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let saved = merge::save(&tx, &names, block, true, marks)?;
        tx.commit()?;
        Ok(saved)
    }

    /// Saves the accounts of a file in one transaction: either everything is stored or nothing is. An account without
    /// a pull is not created. Returns the number of pulls that were not saved before.
    pub fn merge_many(&self, blocks: &[AccountPulls]) -> Result<usize, AppError> {
        let names = self.names();
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let mut added = 0;
        for block in blocks {
            added += merge::save(&tx, &names, block, false, &SyncMarks::new())?
                .added
                .len();
        }
        tx.commit()?;
        Ok(added)
    }

    /// Up to which id each wish type of an account is completely saved.
    pub fn sync_marks(&self, game: Game, uid: &str) -> Result<SyncMarks, AppError> {
        let conn = self.reader();
        let mut query = conn.prepare_cached(
            "SELECT m.wish_type, m.complete_to FROM sync_marks m
             JOIN accounts a ON a.id = m.account_id WHERE a.game = ?1 AND a.uid = ?2",
        )?;
        let rows = query.query_map(params![game.as_str(), uid], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    // ---- Accounts ----

    pub fn list_accounts(&self) -> Result<Vec<Account>, AppError> {
        let conn = self.reader();
        let mut query = conn.prepare_cached(
            "SELECT game, uid, nickname, timezone,
                    (SELECT COUNT(*) FROM pulls WHERE account_id = accounts.id)
             FROM accounts ORDER BY game, uid",
        )?;
        let mut rows = query.query([])?;
        let mut accounts = Vec::new();
        while let Some(row) = rows.next()? {
            // A game this version does not know stays in the file, untouched, until one that does opens it.
            let Some(game) = Game::parse(&row.get::<_, String>(0)?) else {
                continue;
            };
            accounts.push(Account {
                game,
                uid: row.get(1)?,
                nickname: row.get(2)?,
                timezone: row.get(3)?,
                pull_count: row.get(4)?,
            });
        }
        Ok(accounts)
    }

    pub fn timezone_of(&self, game: Game, uid: &str) -> Result<Option<i32>, AppError> {
        let conn = self.reader();
        let mut query =
            conn.prepare_cached("SELECT timezone FROM accounts WHERE game = ?1 AND uid = ?2")?;
        Ok(query
            .query_row(params![game.as_str(), uid], |r| r.get(0))
            .optional()?)
    }

    /// Deletes an account and its pulls, after copying the history.
    pub fn delete_account(&self, game: Game, uid: &str) -> Result<(), AppError> {
        let conn = self.conn();
        let pulls: Option<i64> = conn
            .query_row(
                "SELECT (SELECT COUNT(*) FROM pulls WHERE account_id = accounts.id)
                 FROM accounts WHERE game = ?1 AND uid = ?2",
                params![game.as_str(), uid],
                |r| r.get(0),
            )
            .optional()?;
        if pulls.is_some_and(|n| n > 0) {
            safety::create(
                &conn,
                &safety::folder(&self.path),
                SafetyReason::DeleteAccount,
                None,
            )?;
        }
        conn.execute(
            "DELETE FROM accounts WHERE game = ?1 AND uid = ?2",
            params![game.as_str(), uid],
        )?;
        Ok(())
    }

    /// Removes every account and pull, after copying the history. Returns how many pulls there were.
    pub fn clear_all_history(&self) -> Result<usize, AppError> {
        let mut conn = self.conn();
        let pulls: i64 = conn.query_row("SELECT COUNT(*) FROM pulls", [], |r| r.get(0))?;
        if pulls > 0 {
            safety::create(
                &conn,
                &safety::folder(&self.path),
                SafetyReason::Clear,
                None,
            )?;
        }
        let tx = conn.transaction()?;
        let deleted = tx.execute("DELETE FROM pulls", [])?;
        tx.execute("DELETE FROM accounts", [])?;
        tx.execute("DELETE FROM items", [])?;
        tx.commit()?;
        Ok(deleted)
    }

    /// Sets an account's nickname, or clears it when `nickname` is blank. The text is checked here, so nothing
    /// invalid is ever stored. Refreshes and imports never touch the column, so it survives them.
    ///
    /// # Errors
    /// When the nickname is refused, or no such account is saved.
    pub fn set_nickname(&self, game: Game, uid: &str, nickname: &str) -> Result<(), AppError> {
        let name = clean_nickname(nickname)?;
        let changed = self.conn().execute(
            "UPDATE accounts SET nickname = ?1 WHERE game = ?2 AND uid = ?3",
            params![name, game.as_str(), uid],
        )?;
        if changed == 0 {
            return Err(AppError::Message(
                "That account is no longer saved in Wishtory.".into(),
            ));
        }
        Ok(())
    }

    /// Gives an account a nickname only when it has none (used when a cloud backup is restored, which must
    /// never replace what was chosen here). Something refused or blank is skipped. Returns whether it did.
    pub fn fill_nickname(&self, game: Game, uid: &str, nickname: &str) -> Result<bool, AppError> {
        let Ok(name) = clean_nickname(nickname) else {
            return Ok(false);
        };
        if name.is_empty() {
            return Ok(false);
        }
        let changed = self.conn().execute(
            "UPDATE accounts SET nickname = ?1 WHERE game = ?2 AND uid = ?3 AND nickname = ''",
            params![name, game.as_str(), uid],
        )?;
        Ok(changed > 0)
    }

    // ---- Reading ----

    fn stamp_from(&self, account: i64, revision: i64) -> Stamp {
        Stamp {
            account,
            revision,
            generation: self.generation.load(Ordering::Acquire),
        }
    }

    /// The present state of an account, or `None` when it is not saved.
    pub fn stamp(&self, game: Game, uid: &str) -> Result<Option<Stamp>, AppError> {
        let conn = self.reader();
        let mut query =
            conn.prepare_cached("SELECT id, revision FROM accounts WHERE game = ?1 AND uid = ?2")?;
        Ok(query
            .query_row(params![game.as_str(), uid], |r| {
                Ok(self.stamp_from(r.get(0)?, r.get(1)?))
            })
            .optional()?)
    }

    /// The state of every account, in the order of [`Db::list_accounts`]. Anything worked out from all of them (what
    /// a catalog release would change) is out of date as soon as this differs.
    pub fn stamps(&self) -> Result<Vec<Stamp>, AppError> {
        let conn = self.reader();
        let mut query =
            conn.prepare_cached("SELECT id, revision FROM accounts ORDER BY game, uid")?;
        let rows = query.query_map([], |r| Ok(self.stamp_from(r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Reads a whole account.
    pub fn load(&self, game: Game, uid: &str) -> Result<Option<SavedAccount>, AppError> {
        let mut conn = self.reader();
        // One transaction, so the revision is the one the pulls belong to.
        let tx = conn.transaction()?;
        let head: Option<(i64, i64, i32)> = tx
            .query_row(
                "SELECT id, revision, timezone FROM accounts WHERE game = ?1 AND uid = ?2",
                params![game.as_str(), uid],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let Some((account, revision, timezone)) = head else {
            return Ok(None);
        };
        let mut places = std::collections::HashMap::<i64, usize>::new();
        let mut known = Vec::new();
        {
            let mut query = tx.prepare_cached(
                "SELECT id, item_id, name, kind, rank, lang FROM items WHERE game = ?1",
            )?;
            for row in query.query_map([game.as_str()], |r| Ok((r.get(0)?, items::read(r, 1)?)))? {
                let (id, item) = row?;
                places.insert(id, known.len());
                known.push(item);
            }
        }
        let mut pulls = Vec::new();
        {
            let mut query = tx.prepare_cached(
                "SELECT id, time, wish_type, gacha_id, item FROM pulls
                 WHERE account_id = ?1 ORDER BY time, seq, id",
            )?;
            let mut rows = query.query([account])?;
            while let Some(row) = rows.next()? {
                let Some(item) = places.get(&row.get(4)?) else {
                    continue; // cannot happen: the item is a foreign key
                };
                pulls.push(SavedPull {
                    id: row.get(0)?,
                    time: row.get(1)?,
                    wish_type: row.get(2)?,
                    gacha_id: row.get(3)?,
                    item: *item,
                });
            }
        }
        Ok(Some(SavedAccount {
            stamp: self.stamp_from(account, revision),
            game,
            timezone,
            items: known,
            pulls,
        }))
    }

    /// The pulls of an account as whole records, oldest first, for files and backups.
    pub fn pulls_for(&self, game: &str, uid: &str) -> Result<Vec<Pull>, AppError> {
        let kind_of = |stored: &str| match (Kind::parse(stored), Game::parse(game)) {
            (Some(kind), Some(game)) => kind.game_word(game).to_owned(),
            _ => stored.to_owned(),
        };
        let conn = self.reader();
        let mut query = conn.prepare_cached(
            "SELECT p.id, p.wish_type, p.gacha_id, i.item_id, i.name, i.kind, i.rank, p.time, i.lang, p.count
             FROM accounts a JOIN pulls p ON p.account_id = a.id JOIN items i ON i.id = p.item
             WHERE a.game = ?1 AND a.uid = ?2 ORDER BY p.time, p.seq, p.id",
        )?;
        let rows = query.query_map(params![game, uid], |r| {
            Ok(Pull {
                id: r.get(0)?,
                game: game.into(),
                uid: uid.into(),
                gacha_type: r.get(1)?,
                gacha_id: r.get(2)?,
                item_id: r.get(3)?,
                name: r.get(4)?,
                item_type: kind_of(&r.get::<_, String>(5)?),
                rank_type: r.get(6)?,
                time: r.get(7)?,
                lang: r.get(8)?,
                count: r.get(9)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    // ---- Safety copies ----

    /// Newest first.
    pub fn list_safety_copies(&self) -> Vec<SafetyCopy> {
        safety::list(&safety::folder(&self.path))
    }

    /// The folder the safety copies lie in, once there is one.
    pub fn safety_folder(&self) -> Option<PathBuf> {
        let folder = safety::folder(&self.path);
        folder.is_dir().then_some(folder)
    }

    /// What the upgrade of this history did that the person has not dismissed yet.
    pub fn upgrade_notice(&self) -> Result<Option<UpgradeNotice>, AppError> {
        Ok(self
            .reader()
            .query_row(
                "SELECT pulls_saved_twice, safety_copy_id FROM upgrade_notice",
                [],
                |r| {
                    Ok(UpgradeNotice {
                        pulls_saved_twice: r.get(0)?,
                        safety_copy_id: r.get(1)?,
                    })
                },
            )
            .optional()?)
    }

    pub fn dismiss_upgrade_notice(&self) -> Result<(), AppError> {
        self.conn().execute("DELETE FROM upgrade_notice", [])?;
        Ok(())
    }

    /// Replaces the whole history with a safety copy. The present one is copied first, so this can be undone too.
    pub fn restore_safety_copy(&self, id: &str) -> Result<(), AppError> {
        let names = self.names();
        let mut conn = self.conn();
        let restored = safety::restore(&mut conn, &safety::folder(&self.path), id, &names);
        self.generation.fetch_add(1, Ordering::AcqRel);
        restored?;
        items::identify(&mut conn, &names)?;
        Ok(())
    }
}
