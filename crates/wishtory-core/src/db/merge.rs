//! Saving pulls. A pull can arrive from the game's own history server and from any number of files, and each source
//! may give it another id, another name and another idea of its rarity. The rules:
//!
//! * An id of the game names one pull, and two such ids are two pulls: a ten-pull really can hold the same weapon
//!   twice.
//! * Any other id says something only together with the rest of the row. A pull from the game and one from a file, or
//!   two from files, are the same pull when the same item came out of the same pool in the same second. When that
//!   second holds the item more than once, the first one here is the first one there.
//! * What the game says wins: its row replaces the file's and keeps the real id. What a file says only fills gaps.
//!
//! This module saves what the game says; `merge_file.rs` saves files.

use super::{AccountPulls, coverage, items, items::ItemTable};
use crate::{
    clock,
    error::AppError,
    identity::{Item, Names, same_item},
    logging::Level,
    models::{Game, Pull, is_rerun_gacha_type, shared_wish_type},
    pull_id::{self, Owner},
};
use rusqlite::{OptionalExtension, Row, Transaction, params};
use std::collections::{HashMap, HashSet};

/// Newest id of each wish type up to which a finished download saved everything the server still had.
pub type SyncMarks = HashMap<String, String>;

/// A finished download.
#[derive(Debug, Clone)]
pub struct Download {
    pub account: AccountPulls,
    /// The newest id of every wish type that was read without a gap, to its end or to where it was complete already.
    pub marks: SyncMarks,
    /// The wish types the server has nothing of.
    pub empty: Vec<String>,
    /// The wish types that were read except for single records, and the moment of each, in seconds on the server's clock.
    pub gaps: Vec<(String, i64)>,
    /// When it was read, in seconds of UTC.
    pub read_at: i64,
    /// From before the first look at what is saved; see [`super::Db::begin_download`].
    pub began: Ticket,
}

#[cfg(test)]
impl Download {
    /// A download that begins and ends now.
    pub fn of(db: &super::Db, account: AccountPulls, marks: &SyncMarks) -> Self {
        Self {
            account,
            marks: marks.clone(),
            empty: Vec::new(),
            gaps: Vec::new(),
            read_at: clock::utc_now(),
            began: db.begin_download(),
        }
    }
}

/// How many times pulls had been removed from the history at some moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ticket(pub(super) usize);

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Saved {
    /// Ids of the pulls that were not saved before, in the order they came.
    pub added: Vec<String>,
    /// Second copies of a pull that the game's own list exposed: rows saved twice, once from a file and once from the
    /// game.
    pub repeats_removed: usize,
    /// Rows of a file that were not saved because the game's complete list of that second does not have them.
    pub not_in_the_games_list: usize,
    /// Rows that were in a file twice.
    pub listed_twice: usize,
    /// Rows of a file with the id of a saved pull that is another item. The saved one stays.
    pub contradicting: usize,
    /// Rows of a file without an id beyond the thousandth of one second and pool.
    pub too_many_in_a_second: usize,
}

/// Who said that a pull was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    File = 0,
    /// The game's own server.
    Game = 1,
    /// The game's own server, in a list with every pull it has of that wish.
    CompleteList = 2,
}

impl Source {
    pub fn is_official(self) -> bool {
        self != Self::File
    }

    fn read(stored: u8) -> Self {
        match stored {
            0 => Self::File,
            1 => Self::Game,
            _ => Self::CompleteList,
        }
    }
}

/// One row as it is in the database.
#[derive(Debug, Clone)]
pub struct Stored {
    pub id: String,
    pub time: String,
    pub wish_type: String,
    pub gacha_id: String,
    pub source: Source,
    pub count: u32,
    pub item_row: i64,
    pub item: Item,
}

pub const STORED: &str =
    "SELECT p.id, p.time, p.wish_type, p.gacha_id, p.official, p.count, p.item,
        i.item_id, i.name, i.kind, i.rank, i.guessed, i.lang
     FROM pulls p JOIN items i ON i.id = p.item";

pub fn stored(row: &Row<'_>) -> rusqlite::Result<Stored> {
    Ok(Stored {
        id: row.get(0)?,
        time: row.get(1)?,
        wish_type: row.get(2)?,
        gacha_id: row.get(3)?,
        source: Source::read(row.get(4)?),
        count: row.get(5)?,
        item_row: row.get(6)?,
        item: items::read(row, 7)?,
    })
}

/// Every pull of an account, oldest first.
pub fn all_stored(tx: &Transaction<'_>, account: i64) -> Result<Vec<Stored>, AppError> {
    let mut query = tx.prepare_cached(&format!(
        "{STORED} WHERE p.account_id = ?1 ORDER BY p.time, p.seq, p.id"
    ))?;
    let rows = query.query_map([account], stored)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn insert(tx: &Transaction<'_>, account: i64, row: &Stored) -> Result<(), AppError> {
    tx.prepare_cached(
        "INSERT INTO pulls (account_id, time, seq, id, wish_type, gacha_id, item, official, count)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
    )?
    .execute(params![
        account,
        row.time,
        pull_id::place(&row.id),
        row.id,
        row.wish_type,
        row.gacha_id,
        row.item_row,
        row.source as u8,
        row.count
    ])?;
    Ok(())
}

// The statements for single pulls hold the number of the account as text and are never given it as a value. SQLite
// plans a statement again on every run when a value in its condition is 0 or 1, and the first account is number 1:
// planning took five times as long as looking the pull up.
pub fn delete(tx: &Transaction<'_>, account: i64, id: &str) -> Result<(), AppError> {
    tx.prepare_cached(&format!(
        "DELETE FROM pulls WHERE account_id = {account} AND id = ?1"
    ))?
    .execute([id])?;
    Ok(())
}

/// The number and clock of an account that is saved.
pub fn account_of(
    tx: &Transaction<'_>,
    game: Game,
    uid: &str,
) -> Result<Option<(i64, i32)>, AppError> {
    Ok(tx
        .query_row(
            "SELECT id, timezone FROM accounts WHERE game = ?1 AND uid = ?2",
            params![game.as_str(), uid],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

pub fn add_account(tx: &Transaction<'_>, account: &AccountPulls) -> Result<i64, AppError> {
    tx.execute(
        "INSERT INTO accounts (game, uid, timezone) VALUES (?1, ?2, ?3)",
        params![account.game.as_str(), account.uid, account.tz],
    )?;
    Ok(tx.last_insert_rowid())
}

/// Tells everything worked out from an account that it is out of date.
pub fn raise_revision(tx: &Transaction<'_>, account: i64) -> Result<(), AppError> {
    tx.execute(
        "UPDATE accounts SET revision = revision + 1 WHERE id = ?1",
        [account],
    )?;
    Ok(())
}

struct Merge<'a> {
    tx: &'a Transaction<'a>,
    game: Game,
    account: i64,
    owner: Owner<'a>,
    /// Ids of the download: a saved row with one of them is that pull, and must not be taken for another.
    ids: HashSet<&'a str>,
    items: ItemTable,
    /// The rows of a second that came from files and could be a pull of the download under another id.
    seconds: HashMap<String, Vec<Stored>>,
    /// False for a new account, which has nothing to compare with.
    look_for_copies: bool,
    marks: &'a SyncMarks,
    changed: bool,
}

/// Saves a download and raises the revision of its account when anything changed.
pub fn save_download(
    tx: &Transaction<'_>,
    names: &Names,
    download: &Download,
) -> Result<Saved, AppError> {
    let block = &download.account;
    let known = account_of(tx, block.game, &block.uid)?;
    if known.is_none() && block.pulls.is_empty() {
        return Ok(Saved::default()); // nothing to remember an account for
    }
    let mut changed = false;
    let account = if let Some((account, zone)) = known {
        // Only the server knows its own clock for sure.
        if zone != block.tz {
            move_to_the_servers_clock(tx, names, account, zone, block)?;
            tx.execute(
                "UPDATE accounts SET timezone = ?2 WHERE id = ?1",
                params![account, block.tz],
            )?;
            changed = true;
        }
        account
    } else {
        add_account(tx, block)?
    };
    let mut merge = Merge {
        tx,
        game: block.game,
        account,
        owner: Owner {
            game: block.game,
            uid: &block.uid,
            zone: block.tz,
        },
        ids: block.pulls.iter().map(|p| p.id.as_str()).collect(),
        items: ItemTable::load(tx)?,
        seconds: HashMap::new(),
        look_for_copies: known.is_some(),
        marks: &download.marks,
        changed,
    };
    let mut saved = Saved::default();
    let mut seen = HashSet::new();
    let pulls: Vec<(&Pull, Item)> = block
        .pulls
        .iter()
        .filter(|pull| seen.insert(pull.id.as_str()))
        .map(|pull| (pull, names.describe(block.game, pull, true)))
        .collect();
    for (pull, item) in &pulls {
        merge.one(pull, item, &mut saved)?;
    }
    // Every pull of the game has its row now. Where its list is complete, a file row that is left and says the same as
    // one of them is a copy too many.
    if merge.look_for_copies {
        for (pull, item) in &pulls {
            while merge.is_complete(&pull.gacha_type)
                && let Some(repeat) = merge.take_copy(pull, item)?
            {
                merge.delete(&repeat)?;
                saved.repeats_removed += 1;
            }
        }
    }
    merge.changed |= coverage::add_download(tx, account, download)?;
    for (wish_type, id) in &download.marks {
        tx.execute(
            "INSERT INTO sync_marks (account_id, wish_type, complete_to) VALUES (?1, ?2, ?3)
             ON CONFLICT (account_id, wish_type) DO UPDATE SET complete_to = excluded.complete_to",
            params![account, wish_type, id],
        )?;
    }
    if merge.changed {
        raise_revision(tx, account)?;
    }
    Ok(saved)
}

impl Merge<'_> {
    fn one(&mut self, pull: &Pull, item: &Item, saved: &mut Saved) -> Result<(), AppError> {
        let by_id = if self.look_for_copies {
            self.tx
                .prepare_cached(&format!(
                    "{STORED} WHERE p.account_id = {} AND p.id = ?1",
                    self.account
                ))?
                .query_row([&pull.id], stored)
                .optional()?
        } else {
            None
        };
        if let Some(row) = by_id {
            self.update(&row, pull, item)?;
            // By the name the game used before, a file's copy of this pull could not be found.
            if !same_item(&row.item, item)
                && let Some(repeat) = self.take_copy(pull, item)?
            {
                self.delete(&repeat)?;
                saved.repeats_removed += 1;
            }
            return Ok(());
        }
        if self.look_for_copies
            && let Some(row) = self.take_copy(pull, item)?
        {
            return self.update(&row, pull, item);
        }
        let item = self.items.save(self.tx, self.game.as_str(), item)?;
        let source = self.source_of(pull);
        self.insert(pull, (&pull.gacha_type, &pull.gacha_id), item, source)?;
        saved.added.push(pull.id.clone());
        Ok(())
    }

    /// Whether the download holds everything the server has of this wish. A record it could not read may be the very
    /// pull a file row stands for, so without this nothing is taken for a repeat.
    fn is_complete(&self, wish_type: &str) -> bool {
        self.game
            .pool_of(wish_type)
            .is_some_and(|pool| self.marks.contains_key(pool.wish_types[0]))
    }

    fn source_of(&self, pull: &Pull) -> Source {
        if self.is_complete(&pull.gacha_type) {
            Source::CompleteList
        } else {
            Source::Game
        }
    }

    /// Takes the first row from a file that is the same pull of the same second under another id.
    fn take_copy(&mut self, pull: &Pull, item: &Item) -> Result<Option<Stored>, AppError> {
        if !self.seconds.contains_key(&pull.time) {
            let rows = self
                .tx
                .prepare_cached(&format!(
                    "{STORED} WHERE p.account_id = {} AND p.time = ?1 ORDER BY p.seq, p.id",
                    self.account
                ))?
                .query_map([&pull.time], stored)?
                .collect::<Result<Vec<_>, _>>()?;
            let open = rows
                .into_iter()
                .filter(|row| !row.source.is_official() && !self.ids.contains(row.id.as_str()))
                .collect();
            self.seconds.insert(pull.time.clone(), open);
        }
        // An id of the game in the file is another pull, unless the game's complete list does not know it.
        let another = !self.is_complete(&pull.gacha_type);
        let Some(rows) = self.seconds.get_mut(&pull.time) else {
            return Ok(None);
        };
        let game = self.game.as_str();
        let wish = shared_wish_type(game, &pull.gacha_type);
        Ok(rows
            .iter()
            .position(|row| {
                shared_wish_type(game, &row.wish_type) == wish
                    && same_item(&row.item, item)
                    && !(another
                        && self
                            .owner
                            .got_from_the_game(&row.id, &row.wish_type, &row.time))
            })
            .map(|at| rows.remove(at)))
    }

    /// Brings a saved row in line with what the game says about the same pull.
    fn update(&mut self, row: &Stored, pull: &Pull, item: &Item) -> Result<(), AppError> {
        let game = self.game.as_str();
        let same_wish =
            shared_wish_type(game, &row.wish_type) == shared_wish_type(game, &pull.gacha_type);
        let gacha_id = if pull.gacha_id.is_empty() {
            &row.gacha_id
        } else {
            &pull.gacha_id
        };
        // The ordinary channel's number never replaces a rerun channel's: other tools, and the server's own records,
        // call both by the ordinary one.
        let wish_type = if same_wish
            && is_rerun_gacha_type(game, &row.wish_type)
            && !is_rerun_gacha_type(game, &pull.gacha_type)
        {
            &row.wish_type
        } else {
            &pull.gacha_type
        };
        // The server may not send an item id. An id known from elsewhere is kept when it is the same item.
        let item = if item.item_id.is_empty()
            && !row.item.item_id.is_empty()
            && same_item(&row.item, item)
        {
            &Item {
                rank: item.rank,
                guessed: item.guessed,
                ..row.item.clone()
            }
        } else {
            item
        };
        let item = self.items.save(self.tx, game, item)?;
        let source = row.source.max(self.source_of(pull));
        let unchanged = row.source == source
            && row.id == pull.id
            && row.time == pull.time
            && row.item_row == item
            && *wish_type == row.wish_type
            && *gacha_id == row.gacha_id;
        if !unchanged {
            self.delete(row)?;
            self.insert(pull, (wish_type, gacha_id), item, source)?;
        }
        Ok(())
    }

    fn delete(&mut self, row: &Stored) -> Result<(), AppError> {
        self.changed = true;
        delete(self.tx, self.account, &row.id)
    }

    fn insert(
        &mut self,
        pull: &Pull,
        (wish_type, gacha_id): (&str, &str),
        item: i64,
        source: Source,
    ) -> Result<(), AppError> {
        self.changed = true;
        self.tx
            .prepare_cached(
                "INSERT INTO pulls (account_id, time, seq, id, wish_type, gacha_id, item, official, count)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            )?
            .execute(params![
                self.account,
                pull.time,
                pull_id::place(&pull.id),
                pull.id,
                wish_type,
                gacha_id,
                item,
                source as u8,
                pull.count
            ])?;
        Ok(())
    }
}

/// For the first download of an account known from files, whose times may be on another clock. A pull with an id of the
/// game tells whether it is, for its whole second. The others are moved to the server's when more pulls are right after
/// that: by those ids, and by the pulls the game has now. When nothing tells, a clock other than that of the UID's
/// region is one a file has stated, and that counts.
fn move_to_the_servers_clock(
    tx: &Transaction<'_>,
    names: &Names,
    account: i64,
    zone: i32,
    download: &AccountPulls,
) -> Result<(), AppError> {
    let rows = all_stored(tx, account)?;
    if rows.iter().any(|row| row.source.is_official()) {
        return Ok(());
    }
    let moved = i64::from(download.tz - zone) * 3_600;
    let said = Said::new(
        download.game,
        rows.iter().map(|r| {
            (
                r.time.as_str(),
                r.wish_type.as_str(),
                r.id.as_str(),
                &r.item,
            )
        }),
    );
    let owner = Owner {
        game: download.game,
        uid: &download.uid,
        zone: download.tz,
    };
    // The server's own list shows whether the ids of this account begin with the hour. Nobody has seen that for every
    // server.
    let ids_tell = download
        .pulls
        .iter()
        .any(|pull| owner.is_of_the_hour(&pull.id, &pull.time));
    let (mut as_saved, mut if_moved) = (0, 0);
    for row in rows.iter().filter(|_| ids_tell) {
        as_saved += usize::from(owner.is_of_the_hour(&row.id, &row.time));
        let there = clock::parse(&row.time).map(|at| clock::format(at + moved));
        if_moved += usize::from(there.is_some_and(|time| owner.is_of_the_hour(&row.id, &time)));
    }
    for pull in &download.pulls {
        let item = names.describe(download.game, pull, true);
        as_saved += usize::from(said.agrees(&pull.time, pull, &item));
        // The pull as a file on the other clock would have it.
        let there = clock::parse(&pull.time).map(|at| clock::format(at - moved));
        if_moved += usize::from(there.is_some_and(|time| said.agrees(&time, pull, &item)));
    }
    let was_stated = zone != download.game.server_zone(&download.uid);
    let the_others_move = if_moved > as_saved || (if_moved == as_saved && was_stated);
    let pulls: Vec<_> = rows
        .iter()
        .map(|row| (row.id.as_str(), row.wish_type.as_str(), row.time.as_str()))
        .collect();
    let told = if ids_tell {
        are_on_the_other_clock(owner, zone, &pulls)
    } else {
        vec![None; pulls.len()]
    };
    let to_move: Vec<(&Stored, i64)> = rows
        .iter()
        .zip(told)
        .filter(|(_, told)| told.unwrap_or(the_others_move))
        .filter_map(|(row, _)| Some((row, clock::parse(&row.time)?)))
        .collect();
    if to_move.is_empty() {
        return Ok(());
    }
    // All are out of the way before anything takes one of their places.
    for (row, _) in &to_move {
        delete(tx, account, &row.id)?;
    }
    for (row, at) in &to_move {
        let time = clock::format(at + moved);
        let id = pull_id::moved(&row.id, owner, &row.wish_type, &row.time, &time);
        insert(
            tx,
            account,
            &Stored {
                id,
                time,
                ..(*row).clone()
            },
        )?;
    }
    coverage::shift(tx, account, moved, to_move.len() == rows.len())?;
    wlog!(
        Level::Info,
        "{}: {} of {} pulls saved from files were moved from UTC{zone:+} to the server's clock, UTC{:+}",
        download.game.as_str(),
        to_move.len(),
        rows.len(),
        download.tz
    );
    Ok(())
}

/// For pulls in the order of their times, each with its id, wish type and time: whether it is on the clock `other`
/// instead of that of the owner. The ids of the game begin with the hour of their pull and tell it for the whole second,
/// which is one ten-pull; `None` where no id does.
pub fn are_on_the_other_clock(
    owner: Owner<'_>,
    other: i32,
    pulls: &[(&str, &str, &str)],
) -> Vec<Option<bool>> {
    let told = |(id, wish_type, time): &(&str, &str, &str)| {
        let is_right_on = |zone| Owner { zone, ..owner }.is_of_the_hour(id, time);
        if pull_id::is_own(id, owner.game, owner.uid, wish_type, time) {
            None
        } else if is_right_on(owner.zone) {
            Some(false)
        } else {
            is_right_on(other).then_some(true)
        }
    };
    pulls
        .chunk_by(|a, b| a.2 == b.2)
        .flat_map(|second| {
            let each: Vec<Option<bool>> = second.iter().map(told).collect();
            let mut answers = each.iter().flatten();
            let first = answers.next().copied();
            // Pulls of two clocks can have the same time by chance. Then each only speaks for itself.
            let all = first.filter(|first| answers.all(|answer| answer == first));
            each.into_iter().map(move |answer| answer.or(all))
        })
        .collect()
}

/// What one side says happened in each second, to count how often another side agrees.
pub struct Said<'a> {
    game: Game,
    seconds: HashMap<(&'a str, &'a str), Vec<&'a Item>>,
    ids: HashSet<(&'a str, &'a str)>,
}

impl<'a> Said<'a> {
    /// Takes the time, wish type, id and item of every pull.
    pub fn new(
        game: Game,
        pulls: impl Iterator<Item = (&'a str, &'a str, &'a str, &'a Item)>,
    ) -> Self {
        let mut said = Self {
            game,
            seconds: HashMap::new(),
            ids: HashSet::new(),
        };
        for (time, wish_type, id, item) in pulls {
            let wish = shared_wish_type(game.as_str(), wish_type);
            said.seconds.entry((time, wish)).or_default().push(item);
            said.ids.insert((time, id));
        }
        said
    }

    /// Whether the pull is there at this time, by its id or by its item and pool.
    pub fn agrees(&self, time: &str, pull: &Pull, item: &Item) -> bool {
        let wish = shared_wish_type(self.game.as_str(), &pull.gacha_type);
        (!pull.id.is_empty() && self.ids.contains(&(time, pull.id.as_str())))
            || self
                .seconds
                .get(&(time, wish))
                .is_some_and(|there| there.iter().any(|other| same_item(other, item)))
    }
}
