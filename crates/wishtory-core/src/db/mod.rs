//! The saved history: one `SQLite` file in the app-data folder, with every account in it.
//!
//! What is stored is only what cannot be worked out: accounts, items, pulls and how far each download got. Every
//! write that changes an account raises its revision, which is how the analysis in memory knows it is out of date.

mod answers;
mod clocks;
mod connect;
mod coverage;
mod file_rows;
mod items;
mod meet;
mod merge;
mod merge_file;
mod older;
mod safety;
mod schema;
mod second;
mod stored;
#[cfg(test)]
pub(crate) mod tests;
mod way_back;

pub use answers::{Answer, BEGINNING, Between, Missing, OUT_OF_DATE};
pub use clocks::Said;
pub use coverage::Stretch;
pub use items::{Twice, copies_under_another_name};
pub use merge::{Download, Saved, SyncMarks, Ticket};
pub use older::{Checked, Copies, Joined, OldRow, Spelled, check_the_number, settle};
pub use safety::{LastImport, SafetyCopy, SafetyReason, UpgradeNotice};
pub use second::{TEN, are_all_pulls};

use crate::{
    catalog::Catalog,
    clock,
    error::AppError,
    identity::{Item, Names, RankFrom},
    import_progress::{Control, Progress},
    models::{Account, Game, Kind, Pull, has_a_rerun_channel, shared_wish_type},
    nickname::clean_nickname,
    pull_id::{self, Form, Origin, Owner},
};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError, RwLock, TryLockError,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
};
pub use stored::Source;
use stored::Written;

/// Read-only connections next to the writer. The database is in WAL mode, so a refresh's merge
/// does not block a read, and two reads do not wait for each other.
const READERS: usize = 2;

/// One account's worth of pulls to save.
#[derive(Debug, Clone)]
pub struct AccountPulls {
    pub game: Game,
    pub uid: String,
    /// The clock the times of the pulls are on, in hours from UTC. The game's list has the server's; a file only gets
    /// to say it for an account that is new.
    pub tz: i32,
    pub pulls: Vec<Pull>,
}

/// An account as a file has it.
#[derive(Debug, Clone)]
pub struct FileAccount {
    /// Oldest first. Rows the file gives no usable id have an empty one.
    pub account: AccountPulls,
    /// Written by Wishtory: every pull is there once, and the ids say where it goes in its second.
    pub is_ours: bool,
    /// Whether the pulls of one second are in the order they were made in. A list with everything in one second does not
    /// show whether it has its newest pull first.
    pub is_in_order: bool,
    /// The places in the list of the pulls whose rarity the file does not say. It was worked out from its counters.
    pub worked_out: HashSet<usize>,
    /// The places of the pulls whose id looks rounded, but was shown to be the one the game gave.
    pub whole_ids: HashSet<usize>,
    /// The places of the pulls that may be another one of the file once more; see [`stored::Stored::maybe_twice`].
    pub maybe_twice: HashSet<usize>,
    /// The places of the pulls that a list with every pull of their second has; see [`stored::Stored::is_proven`].
    pub proven: HashSet<usize>,
    /// The places of the pulls whose channel the game had named; see [`stored::Stored::channel_is_known`].
    pub known_channels: HashSet<usize>,
    /// What the file itself says about where no pull is missing; only Wishtory's own files do.
    pub coverage: Vec<Stretch>,
    /// What the person has said about the times between; only in Wishtory's own files too.
    pub answers: Vec<Answer>,
    /// Whether the file is on the clock of the server and has the times of the saved pulls as they are, although these
    /// are said to be on another clock. That one was stated by a file that was wrong about it.
    pub shows_the_servers_clock: bool,
}

impl FileAccount {
    /// An account of another tool that is in order and says everything about its pulls.
    pub fn of(account: AccountPulls) -> Self {
        Self {
            account,
            is_ours: false,
            is_in_order: true,
            worked_out: HashSet::new(),
            whole_ids: HashSet::new(),
            maybe_twice: HashSet::new(),
            proven: HashSet::new(),
            known_channels: HashSet::new(),
            coverage: Vec::new(),
            answers: Vec::new(),
            shows_the_servers_clock: false,
        }
    }

    /// The same on another clock.
    fn moved_to(mut self, zone: i32) -> Self {
        let account = &mut self.account;
        let by = i64::from(zone - account.tz) * 3_600;
        account.tz = zone;
        let owner = Owner {
            game: account.game,
            uid: &account.uid,
            zone,
        };
        for pull in &mut account.pulls {
            let was = (&*pull.id, &*pull.gacha_type, &*pull.time);
            if let Some((id, time)) = clocks::moved(owner, by, was) {
                (pull.id, pull.time) = (id, time);
            }
        }
        for stretch in &mut self.coverage {
            stretch.from += by;
            stretch.to += by;
        }
        for Answer { between, .. } in &mut self.answers {
            between.from = between.from.map(|from| from + by);
            between.to += by;
        }
        self
    }
}

/// The nickname a cloud backup has for an account.
#[derive(Debug, Clone)]
pub struct Nickname {
    pub game: Game,
    pub uid: String,
    pub nickname: String,
}

/// What became of a file.
#[derive(Debug, Default)]
pub struct SavedFile {
    /// For each of its accounts.
    pub accounts: Vec<Saved>,
    /// The copy of the history from before, when the file changed anything; see [`Db::undo_import`].
    pub safety_copy_id: Option<String>,
}

/// The single write transaction of an import. Each account can be released before reading
/// the next one. Lookups through this handle include the changes made by the current import.
pub(crate) struct FileWriter<'a> {
    control: &'a Control,
    tx: &'a rusqlite::Transaction<'a>,
    names: &'a Names,
    generation: u64,
    added: usize,
}

impl FileWriter<'_> {
    pub fn save(&mut self, account: FileAccount) -> Result<Saved, AppError> {
        self.control.check()?;
        let saved = merge_file::save_file(self.tx, self.names, account, self.control)?;
        self.added += saved.added.len();
        Ok(saved)
    }

    pub fn load(&self, game: Game, uid: &str) -> Result<Option<SavedAccount>, AppError> {
        Db::load_in(self.tx, self.generation, game, uid)
    }

    pub fn items_without_rarity(
        &self,
        game: Game,
        uid: &str,
    ) -> Result<Vec<(Item, usize)>, AppError> {
        Db::without_rarity_in(self.tx, game, uid)
    }
}

/// What our own files say about a pull in fields of their own.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a field of its own in the file"
)]
pub struct Note {
    /// No source has stated the rarity of the item; it follows from the counters of a file.
    pub rank_is_worked_out: bool,
    /// The id looks rounded, but is the one the game gave.
    pub id_is_whole: bool,
    /// It may be another pull of the same item in its second once more; see [`stored::Stored::maybe_twice`].
    pub maybe_twice: bool,
    /// A list with every pull of its second has it; see [`stored::Stored::is_proven`].
    pub is_proven: bool,
    /// The game has named its channel, and that one shares its number in the files with a rerun channel; see
    /// [`stored::Stored::channel_is_known`].
    pub channel_is_known: bool,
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
    pub source: Source,
    /// The game itself has said that it is of this channel, and not of the rerun channel beside it.
    pub channel_is_known: bool,
    /// The ids of its second show in which order the pulls of it were made.
    pub is_in_place: bool,
    /// It may be another pull of the same item in its second once more; see [`stored::Stored::maybe_twice`].
    pub maybe_twice: bool,
}

/// Says of the pulls of every second whether their ids show the order. A single one is in its place anyway.
fn find_the_places(owner: Owner<'_>, pulls: &mut [SavedPull]) {
    let records = pulls.iter().filter(|pull| pull.source.is_official());
    let form =
        Form::of(owner).as_seen_in(records.map(|pull| (pull.id.as_str(), pull.time.as_str())));
    let mut from = 0;
    while from < pulls.len() {
        let is_of_it = |pull: &&SavedPull| pull.time == pulls[from].time;
        let count = pulls[from..].iter().take_while(is_of_it).count();
        // Two pools hardly ever have pulls in one second.
        let mut left: Vec<usize> = if count > 1 {
            (from..from + count).collect()
        } else {
            Vec::new()
        };
        while let Some(first) = left.first() {
            let pool = |at: usize| shared_wish_type(owner.game.as_str(), &pulls[at].wish_type);
            let (rows, others): (Vec<usize>, Vec<usize>) =
                left.iter().partition(|at| pool(**at) == pool(*first));
            let ids: Vec<(&str, Origin)> = rows
                .iter()
                .filter(|at| !pulls[**at].maybe_twice)
                .map(|at| {
                    let pull = &pulls[*at];
                    let origin = if pull.source.is_official() {
                        Origin::Record
                    } else {
                        form.origin(&pull.id, &pull.wish_type, &pull.time)
                    };
                    (pull.id.as_str(), origin)
                })
                .collect();
            let (_, is_sure) = second::order_by_ids(&ids);
            for at in rows {
                pulls[at].is_in_place = is_sure;
            }
            left = others;
        }
        from += count;
    }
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
    /// The stretches of time in which no pull of a pool is missing, oldest first in each pool.
    pub coverage: Vec<Stretch>,
    /// What the person says about the times between them, for every pool.
    pub answers: Vec<Answer>,
}

#[cfg(test)]
impl SavedAccount {
    /// What [`Db::load`] would return after saving `pulls` (oldest first) from the game, with nothing missing.
    pub fn of(names: &Names, game: Game, timezone: i32, pulls: &[Pull]) -> Self {
        let mut items: Vec<Item> = Vec::new();
        let at = |pull: Option<&Pull>| clock::parse(&pull?.time);
        let ends = at(pulls.first()).zip(at(pulls.last()));
        let coverage = game.pools().iter().filter_map(|pool| {
            Some(Stretch {
                wish_type: pool.wish_types[0].into(),
                from: ends?.0,
                to: ends?.1,
            })
        });
        let coverage = coverage.collect();
        let pulls = pulls
            .iter()
            .map(|pull| {
                let item = names.describe(game, pull, crate::identity::RankFrom::Game);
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
                    source: Source::CompleteList,
                    channel_is_known: true,
                    is_in_place: true,
                    maybe_twice: false,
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
            coverage,
            answers: Vec::new(),
        }
    }
}

/// Cheap to clone; every clone shares the same connections.
#[derive(Clone)]
pub struct Db {
    path: PathBuf,
    /// Before the writer, because they are closed in this order: the last connection to go writes the log back into the
    /// file, and one that only reads may not.
    readers: Arc<[Mutex<Connection>]>,
    writer: Arc<Mutex<Connection>>,
    next_reader: Arc<AtomicUsize>,
    names: Arc<RwLock<Arc<Names>>>,
    generation: Arc<AtomicU64>,
    /// Everything that was removed while this is open. It only changes while the writer is held.
    removed: Arc<Mutex<Vec<Removed>>>,
}

/// All data for one export comes from this read transaction, even across an Undo.
pub(crate) struct ExportSnapshot<'a> {
    conn: &'a Connection,
    pub names: Arc<Names>,
    pub newest: Option<i64>,
}

impl ExportSnapshot<'_> {
    pub fn knows_the_servers_clock(&self, game: Game, uid: &str) -> Result<bool, AppError> {
        Db::knows_the_servers_clock_in(self.conn, game, uid)
    }

    pub fn coverage(&self, game: Game, uid: &str) -> Result<Vec<Stretch>, AppError> {
        Db::coverage_in(self.conn, game, uid)
    }

    pub fn answers(&self, game: Game, uid: &str) -> Result<Vec<Answer>, AppError> {
        Db::answers_in(self.conn, game, uid)
    }

    pub fn pulls_for(&self, game: &str, uid: &str) -> Result<Vec<Pull>, AppError> {
        Db::pulls_for_in(self.conn, game, uid)
    }

    pub fn notes_for(&self, game: Game, uid: &str) -> Result<HashMap<String, Note>, AppError> {
        Db::notes_for_in(self.conn, game, uid)
    }
}

/// An account that was removed, or with `None` the whole history.
type Removed = Option<(Game, String)>;

/// What a person can do about a file `SQLite` cannot read.
fn damaged(path: &Path) -> AppError {
    let folder = safety::folder(path);
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let advice = match safety::newest_sound(&folder) {
        Some(copy) => format!(
            "To go back to the newest safety copy that is in order, close Wishtory and move that file somewhere else, together with \"{name}-wal\" and \"{name}-shm\" if they are beside it. Then copy \"{}.db\" from {} to its place and give it the name \"{name}\".",
            copy.id,
            folder.display(),
        ),
        None => "Move the file somewhere else to start with an empty history, and keep it: a repair tool may still read it. A file you exported or a cloud backup brings your pulls back.".into(),
    };
    AppError::Db(format!(
        "Your saved history cannot be read because its file is damaged: {}. Nothing was changed. {advice}",
        path.display()
    ))
}

impl Db {
    /// Opens the history with the catalog this version came with; see [`Db::open_with`].
    pub fn open(path: &Path) -> Result<Db, AppError> {
        Self::open_with(path, Arc::new(Catalog::bundled()))
    }

    /// Opens the history, creating it when there is none, and brings one from an older version up to date after
    /// copying it. `catalog` tells which item each record means.
    pub fn open_with(path: &Path, catalog: Arc<Catalog>) -> Result<Db, AppError> {
        Self::prepare(path, catalog).map_err(|e| {
            // Whatever failed: when the file is damaged, that is what the person has to know.
            if matches!(e, AppError::Db(_)) && way_back::is_damaged(path) {
                damaged(path)
            } else {
                e
            }
        })
    }

    /// For a history that does not open because its file is damaged: the newest safety copy that can take its place.
    /// `None` when there is none, and for a history that can be read.
    pub fn newest_copy_for(path: &Path) -> Option<SafetyCopy> {
        way_back::newest_copy(path)
    }

    /// Puts this safety copy in the place of a damaged history, in one step, and keeps the damaged file beside the copies.
    /// To be called while the history is not open.
    pub fn go_back(path: &Path, id: &str) -> Result<(), AppError> {
        way_back::go_back(path, id)
    }

    fn prepare(path: &Path, catalog: Arc<Catalog>) -> Result<Db, AppError> {
        way_back::finish(path)?;
        let names = Arc::new(Names::new(catalog));
        safety::clean_up(&safety::folder(path));
        let mut conn = connect::open(path, OpenFlags::default())?;
        conn.execute_batch("PRAGMA busy_timeout = 5000;")?;
        // The first reads find out whether the file is a database at all. Nothing is written before it is known that
        // it is sound and that this version understands it.
        let old = schema::has_old_history(&conn)?;
        schema::check_not_newer(&conn)?;
        let mut safety_copy = None;
        if old {
            if safety::is_sound(&conn) == Some(false) {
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
        items::identify(&mut conn, &names, || {
            // The one made before the upgrade holds the same history.
            if safety_copy.is_none() {
                safety::create_before_commit(path, SafetyReason::Catalog)?;
            }
            Ok(())
        })?;
        let mut readers = Vec::with_capacity(READERS);
        for _ in 0..READERS {
            let read_only = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
            let reader = connect::open(path, read_only)?;
            reader.execute_batch("PRAGMA busy_timeout = 5000;")?;
            readers.push(Mutex::new(reader));
        }
        Ok(Db {
            path: path.to_owned(),
            readers: readers.into(),
            writer: Arc::new(Mutex::new(conn)),
            next_reader: Arc::new(AtomicUsize::new(0)),
            names: Arc::new(RwLock::new(names)),
            generation: Arc::default(),
            removed: Arc::default(),
        })
    }

    /// Writes what is in the log into the file itself, so that `wishtory.db` alone is the whole history. For the end of
    /// the app, which stops without closing anything. A read that goes on keeps its part in the log; nothing is lost by
    /// that, because the log is read at the next start.
    pub fn write_back(&self) -> Result<(), AppError> {
        self.conn()
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        Ok(())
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
            .map_err(|_| AppError::Fault(""))?
    }

    /// The same for work that changes the history in one step or not at all: an import, a restore, an export. A fault in
    /// the code ends the transaction it was in, and the message can say that the history is as it was.
    pub async fn run_whole<T, F>(&self, work: F) -> Result<T, AppError>
    where
        T: Send + 'static,
        F: FnOnce(&Db) -> Result<T, AppError> + Send + 'static,
    {
        self.run(work).await.map_err(|e| match e {
            AppError::Fault(_) => AppError::Fault(AppError::HISTORY_IS_WHOLE),
            other => other,
        })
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
        // Changed while nothing can be saved, so that no pull is saved with the old one after this has looked.
        let mut conn = self.conn();
        *self.names.write().unwrap_or_else(PoisonError::into_inner) = names.clone();
        items::identify(&mut conn, &names, || {
            safety::create_before_commit(&self.path, SafetyReason::Catalog).map(|_| ())
        })
    }

    // ---- Saving ----

    fn removed(&self) -> MutexGuard<'_, Vec<Removed>> {
        self.removed.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// To be called before a download looks at what is saved. Its pulls are only saved as long as nothing was taken
    /// away from the account since: it stopped where the history was complete, and that may be gone.
    pub fn begin_download(&self) -> Ticket {
        Ticket(self.removed().len())
    }

    /// Saves pulls the game's own history server returned. Returns how many were not saved before.
    pub fn merge(&self, game: &str, uid: &str, tz: i32, pulls: &[Pull]) -> Result<usize, AppError> {
        let game = Game::parse(game)
            .ok_or_else(|| AppError::Format(format!("unknown game \"{game}\"")))?;
        let download = Download {
            account: AccountPulls {
                game,
                uid: uid.into(),
                tz,
                pulls: pulls.to_vec(),
            },
            marks: SyncMarks::new(),
            empty: Vec::new(),
            gaps: Vec::new(),
            parts: Vec::new(),
            read_at: clock::utc_now(),
            began: self.begin_download(),
        };
        Ok(self.save_download(&download)?.added.len())
    }

    /// Saves a download and, in the same transaction, how far each finished wish type is now complete. When that changes
    /// or removes a pull that was saved before, the history is copied first.
    ///
    /// # Errors
    /// [`AppError::Cancelled`] when the account or the history was removed or replaced while it ran.
    pub fn save_download(&self, download: &Download) -> Result<Saved, AppError> {
        let mut conn = self.conn();
        let account = &download.account;
        let taken_away = self.removed()[download.began.0..].iter().any(|removed| {
            removed
                .as_ref()
                .is_none_or(|(game, uid)| *game == account.game && *uid == account.uid)
        });
        if taken_away {
            return Err(AppError::Cancelled);
        }
        let names = self.names();
        let tx = conn.transaction()?;
        let (mut saved, written) = merge::save_download(&tx, &names, download)?;
        if written == Written::Overwritten {
            let copy = safety::create_before_commit(&self.path, SafetyReason::Refresh)?;
            saved.safety_copy_id = Some(copy);
        }
        tx.commit()?;
        Ok(saved)
    }

    /// Saves the accounts of a file in one transaction: either everything is stored or nothing is. An account without
    /// a pull is not created. A nickname goes to a saved account that has none, so that it never replaces what the
    /// person chose here; one that is not allowed is left out. When this changes anything, the history is copied first.
    ///
    /// Takes the accounts, because the pulls of a large file must not stay in memory while the history is put together.
    pub fn save_file(
        &self,
        accounts: Vec<FileAccount>,
        nicknames: &[Nickname],
    ) -> Result<SavedFile, AppError> {
        self.save_with_progress(accounts, nicknames, &Progress::default())
    }

    pub(crate) fn save_with_progress(
        &self,
        accounts: Vec<FileAccount>,
        nicknames: &[Nickname],
        progress: &Progress,
    ) -> Result<SavedFile, AppError> {
        let (accounts, safety_copy_id) = self.write_file(nicknames, progress, |writer| {
            accounts
                .into_iter()
                .map(|account| writer.save(account))
                .collect::<Result<Vec<_>, _>>()
        })?;
        Ok(SavedFile {
            accounts,
            safety_copy_id,
        })
    }

    /// A late error while reading an account rolls back every earlier one. Only the successful
    /// transaction creates a single undo point, irrespective of the number of accounts.
    pub(crate) fn write_file<T>(
        &self,
        nicknames: &[Nickname],
        progress: &Progress,
        read: impl FnOnce(&mut FileWriter<'_>) -> Result<T, AppError>,
    ) -> Result<(T, Option<String>), AppError> {
        progress.control.check()?;
        let mut conn = self.conn();
        progress.control.check()?;
        let names = self.names();
        let tx = conn.transaction()?;
        let before = safety::state(&tx)?;
        let mut writer = FileWriter {
            control: &progress.control,
            tx: &tx,
            names: &names,
            generation: self.generation(),
            added: 0,
        };
        let result = read(&mut writer)?;
        for Nickname {
            game,
            uid,
            nickname,
        } in nicknames
        {
            progress.control.check()?;
            let Ok(nickname) = clean_nickname(nickname) else {
                continue;
            };
            tx.execute(
                "UPDATE accounts SET nickname = ?1 WHERE game = ?2 AND uid = ?3 AND nickname = ''",
                params![nickname, game.as_str(), uid],
            )?;
        }
        let mut safety_copy_id = None;
        let changed = safety::state(&tx)? != before;
        progress.saving()?;
        if changed {
            let copy = safety::create_before_commit(&self.path, SafetyReason::Import)?;
            safety::note_import(&tx, &copy, writer.added)?;
            safety_copy_id = Some(copy);
        }
        tx.commit()?;
        Ok((result, safety_copy_id))
    }

    /// The same for pulls that come with nothing else. Returns the number that was not saved before.
    pub fn merge_many(&self, blocks: &[AccountPulls]) -> Result<usize, AppError> {
        let accounts: Vec<FileAccount> = blocks
            .iter()
            .map(|account| FileAccount::of(account.clone()))
            .collect();
        let saved = self.save_file(accounts, &[])?;
        Ok(saved.accounts.iter().map(|saved| saved.added.len()).sum())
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

    /// The oldest id of each wish type that came from the server and that it must still have, at a moment in seconds of
    /// UTC.
    pub fn still_kept(&self, game: Game, uid: &str, now: i64) -> Result<SyncMarks, AppError> {
        let conn = self.reader();
        let Some((account, zone)) = stored::account_of(&conn, game, uid)? else {
            return Ok(SyncMarks::new());
        };
        coverage::still_kept(&conn, (account, game), now + i64::from(zone) * 3_600)
    }

    pub(crate) fn with_export<T>(
        &self,
        read: impl FnOnce(&ExportSnapshot<'_>, Vec<Account>) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        // Take the catalog and start a read on the same revision. Once SQLite
        // has pinned the snapshot, even a full restore can proceed alongside it.
        let writer = self.conn();
        let mut conn = self.reader();
        let tx = conn.transaction()?;
        let accounts = Self::list_accounts_in(&tx)?;
        let names = self.names();
        drop(writer);
        let snapshot = ExportSnapshot {
            conn: &tx,
            names,
            newest: Self::newest_moment_in(&tx)?,
        };
        read(&snapshot, accounts)
    }

    // ---- Accounts ----

    pub fn list_accounts(&self) -> Result<Vec<Account>, AppError> {
        Self::list_accounts_in(&self.reader())
    }

    fn list_accounts_in(conn: &Connection) -> Result<Vec<Account>, AppError> {
        let mut query = conn.prepare_cached(
            "SELECT game, uid, nickname, timezone,
                    (SELECT COUNT(*) FROM pulls WHERE account_id = accounts.id AND NOT maybe_twice)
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

    /// Whether the game has told us the clock of an account. A file may have said another one.
    pub fn knows_the_servers_clock(&self, game: Game, uid: &str) -> Result<bool, AppError> {
        Self::knows_the_servers_clock_in(&self.reader(), game, uid)
    }

    fn knows_the_servers_clock_in(
        conn: &Connection,
        game: Game,
        uid: &str,
    ) -> Result<bool, AppError> {
        let mut query = conn.prepare_cached(
            "SELECT EXISTS (SELECT * FROM pulls p JOIN accounts a ON a.id = p.account_id
             WHERE a.game = ?1 AND a.uid = ?2 AND p.source > 1)",
        )?;
        Ok(query.query_row(params![game.as_str(), uid], |r| r.get(0))?)
    }

    /// Only records supplied by the game can show that the PC clock is slow.
    /// Coverage stretches can also come from a file.
    pub fn newest_moment(&self) -> Result<Option<i64>, AppError> {
        Self::newest_moment_in(&self.reader())
    }

    fn newest_moment_in(conn: &Connection) -> Result<Option<i64>, AppError> {
        let mut query =
            conn.prepare_cached("SELECT MAX(time) FROM pulls WHERE source IN (?1, ?2)")?;
        let time: Option<String> = query.query_row(
            params![Source::Game as i64, Source::CompleteList as i64],
            |r| r.get(0),
        )?;
        Ok(time.as_deref().and_then(clock::parse))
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
        self.removed().push(Some((game, uid.to_owned())));
        Ok(())
    }

    /// Removes every account and pull, after copying the history. Returns how many pulls there were.
    pub fn clear_all_history(&self) -> Result<usize, AppError> {
        let mut conn = self.conn();
        let pulls: i64 = conn.query_row(
            "SELECT COUNT(*) FROM pulls WHERE NOT maybe_twice",
            [],
            |r| r.get(0),
        )?;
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
        self.removed().push(None);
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

    // ---- Reading ----

    /// Read before the rows it belongs to: when a safety copy is brought back in between, what was read is then out of
    /// date and not mistaken for the new history.
    fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    /// The present state of an account, or `None` when it is not saved.
    pub fn stamp(&self, game: Game, uid: &str) -> Result<Option<Stamp>, AppError> {
        let generation = self.generation();
        let conn = self.reader();
        let mut query =
            conn.prepare_cached("SELECT id, revision FROM accounts WHERE game = ?1 AND uid = ?2")?;
        Ok(query
            .query_row(params![game.as_str(), uid], |r| {
                Ok(Stamp {
                    account: r.get(0)?,
                    revision: r.get(1)?,
                    generation,
                })
            })
            .optional()?)
    }

    /// The state of every account, in the order of [`Db::list_accounts`]. Anything worked out from all of them (what
    /// a catalog release would change) is out of date as soon as this differs.
    pub fn stamps(&self) -> Result<Vec<Stamp>, AppError> {
        let generation = self.generation();
        let conn = self.reader();
        let mut query =
            conn.prepare_cached("SELECT id, revision FROM accounts ORDER BY game, uid")?;
        let rows = query.query_map([], |r| {
            Ok(Stamp {
                account: r.get(0)?,
                revision: r.get(1)?,
                generation,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Reads a whole account.
    pub fn load(&self, game: Game, uid: &str) -> Result<Option<SavedAccount>, AppError> {
        let generation = self.generation();
        let mut conn = self.reader();
        // One transaction, so the revision is the one the pulls belong to.
        let tx = conn.transaction()?;
        Self::load_in(&tx, generation, game, uid)
    }

    fn load_in(
        tx: &Connection,
        generation: u64,
        game: Game,
        uid: &str,
    ) -> Result<Option<SavedAccount>, AppError> {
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
                "SELECT id, item_id, name, kind, rank, rank_from, lang FROM items WHERE game = ?1",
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
                "SELECT id, time, wish_type, gacha_id, item, source, maybe_twice, channel_is_known FROM pulls
                 WHERE account_id = ?1 ORDER BY time, seq, id",
            )?;
            let mut rows = query.query([account])?;
            while let Some(row) = rows.next()? {
                let Some(item) = places.get(&row.get(4)?) else {
                    continue; // cannot happen: the item is a foreign key
                };
                let source = Source::read(row.get(5)?);
                pulls.push(SavedPull {
                    id: row.get(0)?,
                    time: row.get(1)?,
                    wish_type: row.get(2)?,
                    gacha_id: row.get(3)?,
                    item: *item,
                    source,
                    channel_is_known: source.is_official() || row.get(7)?,
                    is_in_place: true,
                    maybe_twice: row.get(6)?,
                });
            }
        }
        let owner = Owner {
            game,
            uid,
            zone: timezone,
        };
        find_the_places(owner, &mut pulls);
        Ok(Some(SavedAccount {
            stamp: Stamp {
                account,
                revision,
                generation,
            },
            game,
            timezone,
            items: known,
            pulls,
            coverage: coverage::load(tx, account)?,
            answers: answers::load(tx, account)?,
        }))
    }

    /// The stretches of time in which no pull of an account is missing.
    pub fn coverage(&self, game: Game, uid: &str) -> Result<Vec<Stretch>, AppError> {
        Self::coverage_in(&self.reader(), game, uid)
    }

    fn coverage_in(conn: &Connection, game: Game, uid: &str) -> Result<Vec<Stretch>, AppError> {
        let account: Option<i64> = conn
            .query_row(
                "SELECT id FROM accounts WHERE game = ?1 AND uid = ?2",
                params![game.as_str(), uid],
                |r| r.get(0),
            )
            .optional()?;
        account.map_or(Ok(Vec::new()), |account| coverage::load(conn, account))
    }

    /// What the person has said about the times between those stretches.
    pub fn answers(&self, game: Game, uid: &str) -> Result<Vec<Answer>, AppError> {
        Self::answers_in(&self.reader(), game, uid)
    }

    fn answers_in(conn: &Connection, game: Game, uid: &str) -> Result<Vec<Answer>, AppError> {
        let account = stored::account_of(conn, game, uid)?;
        account.map_or(Ok(Vec::new()), |(account, _)| answers::load(conn, account))
    }

    /// Takes the word of the person about what is missing in a time, for every wish. `seen` is the state of the account they
    /// were asked about. No pull changes.
    ///
    /// # Errors
    /// When something was saved since.
    pub fn answer(&self, seen: Stamp, between: Between, missing: Missing) -> Result<(), AppError> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let mut query = tx.prepare("SELECT revision FROM accounts WHERE id = ?1")?;
        let revision: Option<i64> = query.query_row([seen.account], |r| r.get(0)).optional()?;
        drop(query);
        if revision != Some(seen.revision) || self.generation() != seen.generation {
            return Err(AppError::Message(OUT_OF_DATE.into()));
        }
        let before = safety::state(&tx)?;
        if answers::give(&tx, seen.account, between, missing)? {
            stored::raise_revision(&tx, seen.account)?;
            safety::keep_the_last_import(&tx, &before)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Takes such a word back. Nothing happens when there is none.
    pub fn take_back_answer(
        &self,
        game: Game,
        uid: &str,
        between: Between,
    ) -> Result<(), AppError> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let Some((account, _)) = stored::account_of(&tx, game, uid)? else {
            return Ok(());
        };
        let before = safety::state(&tx)?;
        if answers::take_back(&tx, account, between)? {
            stored::raise_revision(&tx, account)?;
            safety::keep_the_last_import(&tx, &before)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// The pulls of an account as whole records, oldest first, for files and backups.
    pub fn pulls_for(&self, game: &str, uid: &str) -> Result<Vec<Pull>, AppError> {
        Self::pulls_for_in(&self.reader(), game, uid)
    }

    fn pulls_for_in(conn: &Connection, game: &str, uid: &str) -> Result<Vec<Pull>, AppError> {
        let kind_of = |stored: &str| match (Kind::parse(stored), Game::parse(game)) {
            (Some(kind), Some(game)) => kind.game_word(game).to_owned(),
            _ => stored.to_owned(),
        };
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

    /// The items of an account of which nobody has said yet how rare they are, with the number of their pulls.
    pub fn items_without_rarity(
        &self,
        game: Game,
        uid: &str,
    ) -> Result<Vec<(Item, usize)>, AppError> {
        Self::without_rarity_in(&self.reader(), game, uid)
    }

    fn without_rarity_in(
        conn: &Connection,
        game: Game,
        uid: &str,
    ) -> Result<Vec<(Item, usize)>, AppError> {
        let account = conn
            .query_row(
                "SELECT id FROM accounts WHERE game = ?1 AND uid = ?2",
                params![game.as_str(), uid],
                |r| r.get(0),
            )
            .optional()?;
        account.map_or(Ok(Vec::new()), |id| items::without_rarity(conn, Some(id)))
    }

    /// What is known about some pulls that no format of other tools has a place for, by the ids of the pulls.
    pub fn notes_for(&self, game: Game, uid: &str) -> Result<HashMap<String, Note>, AppError> {
        Self::notes_for_in(&self.reader(), game, uid)
    }

    fn notes_for_in(
        conn: &Connection,
        game: Game,
        uid: &str,
    ) -> Result<HashMap<String, Note>, AppError> {
        let mut query = conn.prepare_cached(
            "SELECT p.id, i.rank_from = ?3, p.source >= ?4, p.maybe_twice, p.is_proven, p.wish_type,
                    p.source, p.channel_is_known
             FROM accounts a JOIN pulls p ON p.account_id = a.id JOIN items i ON i.id = p.item
             WHERE a.game = ?1 AND a.uid = ?2 AND (i.rank_from = ?3 OR p.source >= ?4 OR p.maybe_twice OR p.is_proven
                 OR p.channel_is_known)",
        )?;
        let (counters, whole) = (RankFrom::Counters as i64, Source::WholeId as i64);
        let rows = query.query_map(params![game.as_str(), uid, counters, whole], |r| {
            let id: String = r.get(0)?;
            let wish_type: String = r.get(5)?;
            let is_named = Source::read(r.get(6)?).is_official() || r.get(7)?;
            let note = Note {
                rank_is_worked_out: r.get(1)?,
                id_is_whole: r.get::<_, bool>(2)? && pull_id::looks_rounded(&id),
                maybe_twice: r.get(3)?,
                is_proven: r.get(4)?,
                channel_is_known: is_named && has_a_rerun_channel(game, &wish_type),
            };
            Ok((id, note))
        })?;
        let mut notes = HashMap::new();
        for row in rows {
            let (id, note) = row?;
            if note != Note::default() {
                notes.insert(id, note);
            }
        }
        Ok(notes)
    }

    // ---- Safety copies ----

    /// Keeps the current history without changing it or the last import. Share the writer
    /// with automatic copies and restores so the snapshot and its name belong together.
    pub fn create_safety_copy(&self) -> Result<SafetyCopy, AppError> {
        safety::create_manual(&self.conn(), &safety::folder(&self.path))
    }

    /// Newest first. The copy made before the very first import has nothing in it and is not among them.
    pub fn list_safety_copies(&self) -> Vec<SafetyCopy> {
        let mut copies = safety::list(&safety::folder(&self.path));
        copies.retain(|copy| copy.reason == SafetyReason::Manual || copy.pulls != Some(0));
        copies
    }

    /// The folder the safety copies lie in, once there is one.
    pub fn safety_folder(&self) -> Option<PathBuf> {
        let folder = safety::folder(&self.path);
        folder.is_dir().then_some(folder)
    }

    /// What the upgrade of this history did that the person has not dismissed yet.
    pub fn upgrade_notice(&self) -> Result<Option<UpgradeNotice>, AppError> {
        UpgradeNotice::read(&self.reader())
    }

    pub fn dismiss_upgrade_notice(&self) -> Result<(), AppError> {
        self.conn().execute("DELETE FROM upgrade_notice", [])?;
        Ok(())
    }

    /// The last import, as long as it can be undone: nothing has been saved since, and the copy made before it is there.
    /// After it was undone this is the one before it, if nothing was saved between the two.
    pub fn last_import(&self) -> Option<LastImport> {
        safety::last_import(&self.reader(), &safety::folder(&self.path))
    }

    /// Takes back the last import, which has to be the one whose copy has this id. The history with the import in it is
    /// copied first, so this can be undone too.
    pub fn undo_import(&self, id: &str) -> Result<(), AppError> {
        let conn = self.conn();
        let last = safety::last_import(&conn, &safety::folder(&self.path));
        if last.is_none_or(|last| last.safety_copy_id != id) {
            return Err(AppError::Message(
                "Something else has been saved since this import, so it cannot be undone on its own any more. The history from before it is among the safety copies in Settings.".into(),
            ));
        }
        self.bring_back(conn, id)
    }

    /// Replaces the whole history with a safety copy. The present one is copied first, so this can be undone too.
    pub fn restore_safety_copy(&self, id: &str) -> Result<(), AppError> {
        self.bring_back(self.conn(), id)
    }

    fn bring_back(&self, mut conn: MutexGuard<'_, Connection>, id: &str) -> Result<(), AppError> {
        let names = self.names();
        let restored = safety::restore(&mut conn, &safety::folder(&self.path), id, &names);
        self.generation.fetch_add(1, Ordering::AcqRel);
        restored?;
        self.removed().push(None);
        Ok(())
    }
}
