//! Saving pulls. A pull can arrive from the game's own history server and from any number of files, and each source
//! may give it another id, another name and another idea of its rarity. The rules:
//!
//! * Two pulls from the game are the same pull only when their ids are equal: the server's ids are unique, and a
//!   ten-pull really can hold the same weapon twice.
//! * A pull from the game and one from a file, or two from files, are the same pull when their ids are equal, or when
//!   the same item came out of the same pool in the same second. When that second holds the item more than once, the
//!   first one here is the first one there.
//! * What the game says wins: its row replaces the file's and keeps the real id. What a file says only fills gaps.

use super::{AccountPulls, items, items::ItemTable, order_in_second};
use crate::{
    error::AppError,
    identity::{Item, Names, same_item},
    models::{Game, Pull, is_rerun_gacha_type, shared_wish_type},
};
use rusqlite::{OptionalExtension, Row, Transaction, params};
use std::collections::{HashMap, HashSet};

/// Newest id of each wish type up to which a finished download saved everything the server still had.
pub type SyncMarks = HashMap<String, String>;

#[derive(Debug, Default)]
pub struct Saved {
    /// Ids of the pulls that were not saved before, in the order they came.
    pub added: Vec<String>,
    /// Second copies of a pull that the game's own list exposed: rows an older version saved twice, once from a file
    /// and once from the game.
    pub repeats_removed: usize,
}

/// One row as it is in the database.
#[derive(Debug, Clone)]
struct Stored {
    id: String,
    time: String,
    wish_type: String,
    gacha_id: String,
    official: bool,
    item_row: i64,
    item: Item,
}

const STORED: &str = "SELECT p.id, p.time, p.wish_type, p.gacha_id, p.official, p.item,
        i.item_id, i.name, i.kind, i.rank, i.lang
     FROM pulls p JOIN items i ON i.id = p.item";

fn stored(row: &Row<'_>) -> rusqlite::Result<Stored> {
    Ok(Stored {
        id: row.get(0)?,
        time: row.get(1)?,
        wish_type: row.get(2)?,
        gacha_id: row.get(3)?,
        official: row.get(4)?,
        item_row: row.get(5)?,
        item: items::read(row, 6)?,
    })
}

struct Merge<'a> {
    tx: &'a Transaction<'a>,
    game: Game,
    account: i64,
    official: bool,
    /// Ids of the batch: a saved row with one of them is that pull, and must not be taken for another.
    ids: HashSet<&'a str>,
    items: ItemTable,
    /// The saved rows of a second that could be a pull of the batch under another id.
    seconds: HashMap<String, Vec<Stored>>,
    /// False for a new account, which has nothing to compare with.
    look_for_copies: bool,
    /// Where this download was read without a gap, see [`Merge::is_complete`].
    marks: &'a SyncMarks,
    changed: bool,
}

/// Saves the pulls of one account and raises its revision when anything changed.
pub fn save(
    tx: &Transaction<'_>,
    names: &Names,
    block: &AccountPulls,
    official: bool,
    marks: &SyncMarks,
) -> Result<Saved, AppError> {
    let code = block.game.as_str();
    let known: Option<(i64, i32)> = tx
        .query_row(
            "SELECT id, timezone FROM accounts WHERE game = ?1 AND uid = ?2",
            params![code, block.uid],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    if known.is_none() && block.pulls.is_empty() {
        return Ok(Saved::default()); // nothing to remember an account for
    }
    let account = if let Some((id, zone)) = known {
        // Only the server knows its own clock for sure.
        if official && zone != block.tz {
            tx.execute(
                "UPDATE accounts SET timezone = ?2, revision = revision + 1 WHERE id = ?1",
                params![id, block.tz],
            )?;
        }
        id
    } else {
        tx.execute(
            "INSERT INTO accounts (game, uid, timezone) VALUES (?1, ?2, ?3)",
            params![code, block.uid, block.tz],
        )?;
        tx.last_insert_rowid()
    };
    let mut merge = Merge {
        tx,
        game: block.game,
        account,
        official,
        ids: block.pulls.iter().map(|p| p.id.as_str()).collect(),
        items: ItemTable::load(tx)?,
        seconds: HashMap::new(),
        look_for_copies: known.is_some(),
        marks,
        changed: false,
    };
    let mut saved = Saved::default();
    let mut seen = HashSet::new();
    let mut place = ("", 0u32);
    for pull in &block.pulls {
        if !seen.insert(pull.id.as_str()) {
            continue;
        }
        place = if place.0 == pull.time {
            (place.0, place.1 + 1)
        } else {
            (pull.time.as_str(), 0)
        };
        let item = names.describe(block.game, pull, official);
        merge.one(pull, &item, place.1, &mut saved)?;
    }
    for (wish_type, id) in marks {
        tx.execute(
            "INSERT INTO sync_marks (account_id, wish_type, complete_to) VALUES (?1, ?2, ?3)
             ON CONFLICT (account_id, wish_type) DO UPDATE SET complete_to = excluded.complete_to",
            params![account, wish_type, id],
        )?;
    }
    if merge.changed {
        tx.execute(
            "UPDATE accounts SET revision = revision + 1 WHERE id = ?1",
            [account],
        )?;
    }
    Ok(saved)
}

// The statements below hold the number of the account as text and are never given it as a value. SQLite plans a
// statement again on every run when a value in its condition is 0 or 1, and the first account is number 1: planning
// took five times as long as looking the pull up.
impl Merge<'_> {
    fn one(
        &mut self,
        pull: &Pull,
        item: &Item,
        position: u32,
        saved: &mut Saved,
    ) -> Result<(), AppError> {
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
            // Where the game's list of this second is complete, a file row that says the same is this same pull again.
            if self.official
                && self.is_complete(&pull.gacha_type)
                && let Some(repeat) = self.take_copy(pull, item)?
            {
                self.delete(&repeat)?;
                saved.repeats_removed += 1;
            }
            return self.update(&row, pull, item, position);
        }
        if self.look_for_copies
            && let Some(row) = self.take_copy(pull, item)?
        {
            return self.update(&row, pull, item, position);
        }
        let item = self.items.save(self.tx, self.game.as_str(), item)?;
        self.insert(pull, &pull.gacha_type, &pull.gacha_id, item, position)?;
        saved.added.push(pull.id.clone());
        Ok(())
    }

    /// Whether the download holds everything the server has of this wish. A record it could not read may be the very
    /// pull a file row stands for, so without this nothing is taken for a repeat.
    fn is_complete(&self, wish_type: &str) -> bool {
        self.game
            .pools()
            .iter()
            .find(|pool| pool.wish_types.contains(&wish_type))
            .is_some_and(|pool| self.marks.contains_key(pool.wish_types[0]))
    }

    /// Takes the first saved row of the same second that is the same pull under another id.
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
                .filter(|row| !self.ids.contains(row.id.as_str()))
                .filter(|row| !(self.official && row.official))
                .collect();
            self.seconds.insert(pull.time.clone(), open);
        }
        let Some(rows) = self.seconds.get_mut(&pull.time) else {
            return Ok(None);
        };
        let game = self.game.as_str();
        let wish = shared_wish_type(game, &pull.gacha_type);
        Ok(rows
            .iter()
            .position(|row| {
                shared_wish_type(game, &row.wish_type) == wish && same_item(&row.item, item)
            })
            .map(|at| rows.remove(at)))
    }

    /// Brings a saved row in line with another record of the same pull.
    fn update(
        &mut self,
        row: &Stored,
        pull: &Pull,
        item: &Item,
        position: u32,
    ) -> Result<(), AppError> {
        let game = self.game.as_str();
        let rerun = is_rerun_gacha_type(game, &pull.gacha_type);
        let same_wish =
            shared_wish_type(game, &row.wish_type) == shared_wish_type(game, &pull.gacha_type);
        let gacha_id = if pull.gacha_id.is_empty() || (!self.official && !row.gacha_id.is_empty()) {
            &row.gacha_id
        } else {
            &pull.gacha_id
        };
        // The ordinary channel's number never replaces a rerun channel's: other tools, and the server's own records,
        // call both by the ordinary one.
        let wish_type = if rerun
            || (self.official && !(same_wish && is_rerun_gacha_type(game, &row.wish_type)))
        {
            &pull.gacha_type
        } else {
            &row.wish_type
        };
        if !self.official {
            // A file fills gaps: an item nobody could name, a banner id, a rerun channel.
            let item = if row.item.item_id.is_empty()
                && same_item(&row.item, item)
                && !item.item_id.is_empty()
            {
                self.items.save(self.tx, game, item)?
            } else {
                row.item_row
            };
            if item != row.item_row || *gacha_id != row.gacha_id || *wish_type != row.wish_type {
                self.tx
                    .prepare_cached(&format!(
                        "UPDATE pulls SET item = ?2, gacha_id = ?3, wish_type = ?4 WHERE account_id = {} AND id = ?1",
                        self.account
                    ))?
                    .execute(params![row.id, item, gacha_id, wish_type])?;
                self.changed = true;
            }
            return Ok(());
        }
        // The server may not send an item id. An id known from elsewhere is kept when it is the same item.
        let item = if item.item_id.is_empty()
            && !row.item.item_id.is_empty()
            && same_item(&row.item, item)
        {
            row.item_row
        } else {
            self.items.save(self.tx, game, item)?
        };
        let unchanged = row.official
            && row.id == pull.id
            && row.time == pull.time
            && row.item_row == item
            && *wish_type == row.wish_type
            && *gacha_id == row.gacha_id;
        if !unchanged {
            self.delete(row)?;
            self.insert(pull, wish_type, gacha_id, item, position)?;
        }
        Ok(())
    }

    fn delete(&mut self, row: &Stored) -> Result<(), AppError> {
        self.changed = true;
        self.tx
            .prepare_cached(&format!(
                "DELETE FROM pulls WHERE account_id = {} AND id = ?1",
                self.account
            ))?
            .execute([&row.id])?;
        Ok(())
    }

    fn insert(
        &mut self,
        pull: &Pull,
        wish_type: &str,
        gacha_id: &str,
        item: i64,
        position: u32,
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
                order_in_second(&pull.id, position),
                pull.id,
                wish_type,
                gacha_id,
                item,
                self.official,
                pull.count
            ])?;
        Ok(())
    }
}
