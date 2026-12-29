//! The rows of the history as they are in the database, and writing them.

use super::{
    AccountPulls,
    items::{self, ItemTable},
    second,
};
use crate::{
    error::AppError,
    identity::Item,
    models::Game,
    pull_id::{self, Form, Origin, Owner},
};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};
use std::collections::HashSet;

/// Who said that a pull was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    File = 0,
    /// A file, and the pulls around it there showed that the id is the one the game gave, although it looks rounded.
    WholeId = 1,
    /// The game's own server.
    Game = 2,
    /// The game's own server, in a list with every pull it has of that second.
    CompleteList = 3,
}

impl Source {
    pub fn is_official(self) -> bool {
        self >= Self::Game
    }

    /// For a pull of a file.
    pub fn of_file(id: &str, origin: Origin) -> Self {
        if origin == Origin::Game && pull_id::looks_rounded(id) {
            Self::WholeId
        } else {
            Self::File
        }
    }
}

impl rusqlite::types::FromSql for Source {
    fn column_result(value: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Self> {
        match value.as_i64()? {
            0 => Ok(Self::File),
            1 => Ok(Self::WholeId),
            2 => Ok(Self::Game),
            3 => Ok(Self::CompleteList),
            other => Err(rusqlite::types::FromSqlError::OutOfRange(other)),
        }
    }
}

/// One pull as it is in the database.
#[derive(Debug, Clone)]
pub struct Stored {
    pub id: String,
    pub time: String,
    /// Its place among the pulls of the same second and pool, from 0. It follows from the ids; see
    /// [`second::order_by_ids`].
    pub seq: i64,
    pub wish_type: String,
    pub gacha_id: String,
    pub source: Source,
    pub count: u32,
    /// Whether it may be another pull of the same item in its second once more. That second lacks pulls, and nothing
    /// shows whether this is one of them. It stays behind the others until a source tells.
    pub maybe_twice: bool,
    /// Whether one list has shown every pull of its second, this one among them: ten, or one with others around it. Then no
    /// row there is another one once more, and whatever else a source has of these items is not a pull more.
    pub is_proven: bool,
    /// For a pull from one of our own files: whether the game had named its channel in the history the file is from. Other
    /// tools write a pull of a Zenless rerun channel under the number of the ordinary one. It proves nothing else about the
    /// pull, because a file can be edited.
    pub channel_is_known: bool,
    pub item_row: i64,
    pub item: Item,
}

impl Stored {
    pub fn origin(&self, form: &Form<'_>) -> Origin {
        match self.source {
            Source::File => form.origin(&self.id, &self.wish_type, &self.time),
            Source::WholeId => Origin::Game,
            Source::Game | Source::CompleteList => Origin::Record,
        }
    }

    fn is_the_same_as(&self, other: &Self) -> bool {
        self.id == other.id
            && self.time == other.time
            && self.seq == other.seq
            && self.wish_type == other.wish_type
            && self.gacha_id == other.gacha_id
            && self.count == other.count
            && self.source == other.source
            && self.maybe_twice == other.maybe_twice
            && self.is_proven == other.is_proven
            && self.channel_is_known == other.channel_is_known
            && self.item_row == other.item_row
    }

    /// Whether this row still says everything the other did, and perhaps more.
    fn says_all_of(&self, other: &Self) -> bool {
        let still_says = |now: &str, before: &str| before.is_empty() || now == before;
        self.id == other.id
            && self.time == other.time
            && self.wish_type == other.wish_type
            && self.count == other.count
            && still_says(&self.gacha_id, &other.gacha_id)
            && still_says(&self.item.item_id, &other.item.item_id)
            && still_says(&self.item.name, &other.item.name)
            && self.item.rank == other.item.rank
    }
}

/// A row with where its id is from.
#[derive(Debug, Clone)]
pub struct Placed {
    pub row: Stored,
    pub origin: Origin,
}

const STORED: &str =
    "SELECT p.id, p.time, p.seq, p.wish_type, p.gacha_id, p.source, p.count, p.maybe_twice,
        p.is_proven, p.channel_is_known, p.item, i.item_id, i.name, i.kind, i.rank, i.rank_from, i.lang
     FROM pulls p JOIN items i ON i.id = p.item";

fn read(row: &Row<'_>) -> rusqlite::Result<Stored> {
    Ok(Stored {
        id: row.get(0)?,
        time: row.get(1)?,
        seq: row.get(2)?,
        wish_type: row.get(3)?,
        gacha_id: row.get(4)?,
        source: row.get(5)?,
        count: row.get(6)?,
        maybe_twice: row.get(7)?,
        is_proven: row.get(8)?,
        channel_is_known: row.get(9)?,
        item_row: row.get(10)?,
        item: items::read(row, 11)?,
    })
}

/// The pulls of an account from a time on, oldest first.
pub fn since(tx: &Transaction<'_>, account: i64, from: &str) -> Result<Vec<Stored>, AppError> {
    let mut query = tx.prepare_cached(&format!(
        "{STORED} WHERE p.account_id = ?1 AND p.time >= ?2 ORDER BY p.time, p.seq, p.id"
    ))?;
    let rows = query.query_map(params![account, from], read)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Visit each time in storage order, including all pools of the same second.
/// The caller can move out just the rows needed to merge this file.
pub fn visit_times(
    tx: &Transaction<'_>,
    account: i64,
    mut visit: impl FnMut(&mut Vec<Stored>) -> Result<(), AppError>,
) -> Result<(), AppError> {
    let mut query = tx.prepare_cached(&format!(
        "{STORED} WHERE p.account_id = ?1 ORDER BY p.time, p.seq, p.id"
    ))?;
    let mut group: Vec<Stored> = Vec::new();
    for row in query.query_map([account], read)? {
        let row = row?;
        if group.last().is_some_and(|old| old.time != row.time) {
            visit(&mut group)?;
            group.clear();
        }
        group.push(row);
    }
    if !group.is_empty() {
        visit(&mut group)?;
    }
    Ok(())
}

/// The pulls of an account in one second.
pub fn of_second(tx: &Transaction<'_>, account: i64, time: &str) -> Result<Vec<Stored>, AppError> {
    let mut query = tx.prepare_cached(&format!(
        "{STORED} WHERE p.account_id = ?1 AND p.time = ?2 ORDER BY p.seq, p.id"
    ))?;
    let rows = query.query_map(params![account, time], read)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

// The statements for single pulls hold the number of the account as text and are never given it as a value. SQLite
// plans a statement again on every run when a value in its condition is 0 or 1, and the first account is number 1:
// planning took five times as long as looking the pull up.
pub fn with_id(tx: &Transaction<'_>, account: i64, id: &str) -> Result<Option<Stored>, AppError> {
    let mut query = tx.prepare_cached(&format!(
        "{STORED} WHERE p.account_id = {account} AND p.id = ?1"
    ))?;
    Ok(query.query_row([id], read).optional()?)
}

pub fn delete(tx: &Transaction<'_>, account: i64, id: &str) -> Result<(), AppError> {
    tx.prepare_cached(&format!(
        "DELETE FROM pulls WHERE account_id = {account} AND id = ?1"
    ))?
    .execute([id])?;
    Ok(())
}

pub fn insert(tx: &Transaction<'_>, account: i64, row: &Stored) -> Result<(), AppError> {
    tx.prepare_cached(
        "INSERT INTO pulls (account_id, time, seq, id, wish_type, gacha_id, item, source, count, maybe_twice, is_proven,
            channel_is_known)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
    )?
    .execute(params![
        account,
        row.time,
        row.seq,
        row.id,
        row.wish_type,
        row.gacha_id,
        row.item_row,
        row.source as u8,
        row.count,
        row.maybe_twice,
        row.is_proven,
        row.channel_is_known
    ])?;
    Ok(())
}

/// What a write did to the saved pulls. More than one did the most any of them did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Written {
    #[default]
    Nothing,
    /// Pulls are new, or more is known about them.
    Added,
    /// A pull that was there is gone, or says something else than before.
    Overwritten,
}

/// The rows of a second as they are saved, and as they will be.
pub struct Change {
    pub before: Vec<Stored>,
    pub after: Vec<Stored>,
}

/// Puts the rows of one second in the place of those that are there, and touches no row that stays as it is.
pub fn replace(
    tx: &Transaction<'_>,
    account: i64,
    change: &mut Change,
    items: (&mut ItemTable, Game),
) -> Result<Written, AppError> {
    replace_all(tx, account, std::slice::from_mut(change), items, None)
}

/// The same for several seconds at once. A pull of one can take the id that one of another had.
pub fn replace_all(
    tx: &Transaction<'_>,
    account: i64,
    changes: &mut [Change],
    (items, game): (&mut ItemTable, Game),
    control: Option<&crate::import_progress::Control>,
) -> Result<Written, AppError> {
    let mut written = Written::Nothing;
    let mut new = Vec::new();
    // All that change are out of the way before anything takes one of their ids.
    for Change { before, after } in changes {
        if let Some(control) = control {
            control.check()?;
        }
        for row in after.iter_mut() {
            row.item_row = items.save(tx, game.as_str(), &row.item)?;
        }
        let stays: HashSet<&str> = before
            .iter()
            .filter(|old| after.iter().any(|new| new.is_the_same_as(old)))
            .map(|old| old.id.as_str())
            .collect();
        for old in before.iter().filter(|old| !stays.contains(old.id.as_str())) {
            delete(tx, account, &old.id)?;
            let is_there = after.iter().any(|new| new.says_all_of(old));
            written = written.max(if is_there {
                Written::Added
            } else {
                Written::Overwritten
            });
        }
        new.extend(after.iter().filter(|new| !stays.contains(new.id.as_str())));
    }
    for row in new {
        if let Some(control) = control {
            control.check()?;
        }
        insert(tx, account, row)?;
        written = written.max(Written::Added);
    }
    Ok(written)
}

/// The order that the ids of a second give its rows, and whether they are sure of it. Rows that may be another one once
/// more come last and say nothing.
pub fn order_of(rows: &[Placed]) -> (Vec<usize>, bool) {
    let (doubts, pulls): (Vec<usize>, Vec<usize>) =
        (0..rows.len()).partition(|at| rows[*at].row.maybe_twice);
    let (order, is_sure) = second::order_by_ids(&ids_of(rows));
    let order = order.into_iter().map(|at| pulls[at]).chain(doubts);
    (order.collect(), is_sure)
}

/// See [`second::are_all_pulls`].
pub fn are_all_pulls(rows: &[Placed]) -> bool {
    second::are_all_pulls(&ids_of(rows))
}

/// The ids of the rows that are certain to be pulls.
fn ids_of(rows: &[Placed]) -> Vec<(&str, Origin)> {
    rows.iter()
        .filter(|placed| !placed.row.maybe_twice)
        .map(|placed| (placed.row.id.as_str(), placed.origin))
        .collect()
}

/// The pulls of a second as they are saved: with ids that keep their order, and with their places. The ones given are
/// in that order; what comes with each stays with it. Those that may be another one once more go behind the others.
pub fn numbered<T>(
    owner: Owner<'_>,
    second: (&str, &str),
    rows: Vec<(Placed, T)>,
    is_sure: bool,
) -> Vec<(Stored, T)> {
    let with_id = |(Placed { mut row, origin }, more): (Placed, T)| {
        let id = std::mem::take(&mut row.id);
        if row.source == Source::WholeId && origin > Origin::Game {
            row.source = Source::File;
        }
        ((row, more), id, origin)
    };
    let (doubts, pulls): (Vec<_>, Vec<_>) = rows
        .into_iter()
        .partition(|(placed, _)| placed.row.maybe_twice);
    let pulls = pulls.into_iter().map(with_id).collect();
    let mut all = second::with_ids(owner, second, pulls, is_sure);
    second::add_doubts(owner, second, &mut all, doubts.into_iter().map(with_id));
    all.into_iter()
        .zip(0..)
        .map(|(((row, more), id), seq)| (Stored { id, seq, ..row }, more))
        .collect()
}

/// The number and clock of an account that is saved.
pub fn account_of(
    conn: &Connection,
    game: Game,
    uid: &str,
) -> Result<Option<(i64, i32)>, AppError> {
    Ok(conn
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
