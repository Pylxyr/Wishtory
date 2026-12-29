//! What the person says about a time that no source covers: whether pulls are missing there. Only they can know it, and it
//! holds for every wish.
//!
//! It has a table of its own beside the stretches of `coverage.rs`. Those are joined when they touch, and an answer has to
//! be taken back whole. It changes no saved pull, only what is counted and claimed, and it falls as soon as a pull from that
//! time turns up that was not there when it was given.

use crate::{clock, error::AppError};
use rusqlite::{Connection, Transaction, params};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// For an answer to a question about what was saved before.
pub const OUT_OF_DATE: &str = "Something has been saved meanwhile, and what is known about this time may have changed. Look at the counters again.";

/// Before the first pull that anybody can have made.
pub const BEGINNING: i64 = i64::MIN;

/// A time between two sources, both ends included, in seconds on the account's server clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Between {
    /// `None` for the time before the oldest source.
    pub from: Option<i64>,
    pub to: i64,
}

impl Between {
    pub fn begin(self) -> i64 {
        self.from.unwrap_or(BEGINNING)
    }

    pub fn overlaps(self, from: i64, to: i64) -> bool {
        self.begin() <= to && from <= self.to
    }
}

/// What is missing in a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum Missing {
    /// Every pull made in it is saved. As a rule there was none.
    Nothing,
    /// There were others, or the person does not know. It changes no number, and nobody has to be asked again.
    Something,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Answer {
    pub between: Between,
    pub missing: Missing,
    /// In how many different seconds of that time pulls were saved when it was given: those of a wish that a source knew
    /// more of than of the others.
    pub moments: i64,
}

pub fn load(conn: &Connection, account: i64) -> Result<Vec<Answer>, AppError> {
    let mut query = conn.prepare_cached(
        "SELECT from_at, to_at, missing, moments FROM answers WHERE account_id = ?1 ORDER BY to_at, from_at",
    )?;
    let rows = query.query_map([account], |r| {
        Ok(Answer {
            between: Between {
                from: r.get(0)?,
                to: r.get(1)?,
            },
            missing: match r.get(2)? {
                0 => Missing::Nothing,
                _ => Missing::Something,
            },
            moments: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The ids of the pulls that are saved in a time, and in how many different seconds they were made.
fn saved_in(
    conn: &Connection,
    account: i64,
    between: Between,
) -> Result<(HashSet<String>, i64), AppError> {
    let mut query = conn.prepare_cached(
        "SELECT id, time FROM pulls WHERE account_id = ?1 AND time >= ?2 AND time <= ?3",
    )?;
    let from = between.from.map_or_default(clock::format);
    let (mut ids, mut times) = (HashSet::new(), HashSet::<String>::new());
    let mut rows = query.query(params![account, from, clock::format(between.to)])?;
    while let Some(row) = rows.next()? {
        ids.insert(row.get(0)?);
        times.insert(row.get(1)?);
    }
    Ok((ids, i64::try_from(times.len()).unwrap_or(i64::MAX)))
}

fn insert(tx: &Transaction<'_>, account: i64, answer: Answer) -> Result<(), AppError> {
    let (Between { from, to }, missing) = (answer.between, answer.missing as u8);
    tx.execute(
        "INSERT INTO answers (account_id, from_at, to_at, missing, moments) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![account, from, to, missing, answer.moments],
    )?;
    Ok(())
}

/// Takes an answer of the person, in the place of an earlier one about the same time. Returns whether it is a new one.
pub fn give(
    tx: &Transaction<'_>,
    account: i64,
    between: Between,
    missing: Missing,
) -> Result<bool, AppError> {
    let (_, moments) = saved_in(tx, account, between)?;
    let answer = Answer {
        between,
        missing,
        moments,
    };
    if load(tx, account)?.contains(&answer) {
        return Ok(false);
    }
    take_back(tx, account, between)?;
    insert(tx, account, answer)?;
    Ok(true)
}

/// Returns whether there was one to take back.
pub fn take_back(tx: &Transaction<'_>, account: i64, between: Between) -> Result<bool, AppError> {
    let removed = tx.execute(
        "DELETE FROM answers WHERE account_id = ?1 AND from_at IS ?2 AND to_at = ?3",
        params![account, between.from, between.to],
    )?;
    Ok(removed > 0)
}

/// To be called when pulls were saved, with the ids of those that were not there before: an answer that one of them speaks
/// against falls, and the app asks again. Returns whether one did.
pub fn drop_the_wrong(
    tx: &Transaction<'_>,
    account: i64,
    added: &[String],
) -> Result<bool, AppError> {
    let mut fell = false;
    for answer in load(tx, account)? {
        let (ids, moments) = saved_in(tx, account, answer.between)?;
        // One that was saved already can have been brought to its right time, too.
        if moments != answer.moments || added.iter().any(|id| ids.contains(id)) {
            fell |= take_back(tx, account, answer.between)?;
        }
    }
    Ok(fell)
}

/// Those that one of our own files has. One is only believed where the same pulls are saved now that were there when it was
/// given, and where there is no other answer. Returns whether any is new.
pub fn add_file(tx: &Transaction<'_>, account: i64, said: &[Answer]) -> Result<bool, AppError> {
    let mut changed = false;
    for Answer {
        between,
        missing,
        moments,
    } in said
    {
        let there = load(tx, account)?;
        let is_answered = there.iter().any(|answer| answer.between == *between);
        if !is_answered && saved_in(tx, account, *between)?.1 == *moments {
            changed |= give(tx, account, *between, *missing)?;
        }
    }
    Ok(changed)
}

/// For accounts moved to another clock together with their pulls. When only some of these were on it, the pulls around a
/// time can be on either clock, and an answer holds for what is between them on both.
pub fn shift(tx: &Transaction<'_>, account: i64, by: i64, all: bool) -> Result<(), AppError> {
    let answers = load(tx, account)?;
    tx.execute("DELETE FROM answers WHERE account_id = ?1", [account])?;
    let (later, earlier) = if all {
        (by, by)
    } else {
        (by.max(0), by.min(0))
    };
    for mut answer in answers {
        answer.between = Between {
            from: answer.between.from.map(|from| from + later),
            to: answer.between.to + earlier,
        };
        if answer.between.begin() <= answer.between.to {
            insert(tx, account, answer)?;
        }
    }
    Ok(())
}
