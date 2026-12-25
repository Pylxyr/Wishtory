//! For which stretches of time the saved pulls of a wish are complete.
//!
//! Every source adds the stretch it covers. A file is taken to have everything between its oldest and its newest
//! pull, and with pulls of two wishes in it, all the wishes every tool knows: one without a pull had none. The game's
//! list, read to its end, has everything from the day it reaches back to until now. Between two stretches pulls may be
//! missing, and a counter that runs across such a place proves nothing.
//!
//! Times are seconds on the account's server clock, like the times of its pulls.

use super::{FileAccount, merge::Download};
use crate::{
    clock,
    error::AppError,
    models::{Game, Pool},
};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use std::collections::{BTreeSet, HashSet};

/// How long the games keep pulls at the very least. No list says how far it goes back; only its oldest pull shows it.
const KEPT: i64 = 180 * 86_400;

/// A stretch without a gap, both ends included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stretch {
    /// The first wish type of the pool, as in the sync marks.
    pub wish_type: String,
    pub from: i64,
    pub to: i64,
}

/// The name a pool has in the tables: its first wish type.
fn key(game: Game, wish_type: &str) -> Option<&'static str> {
    Some(game.pool_of(wish_type)?.wish_types[0])
}

/// The stretch between the oldest and the newest of some times.
fn span<'a>(times: impl Iterator<Item = &'a str>) -> Option<(i64, i64)> {
    times.filter_map(clock::parse).fold(None, |span, at| {
        let (from, to) = span.unwrap_or((at, at));
        Some((from.min(at), to.max(at)))
    })
}

pub fn load(conn: &Connection, account: i64) -> Result<Vec<Stretch>, AppError> {
    let mut query = conn.prepare_cached(
        "SELECT wish_type, from_at, to_at FROM coverage WHERE account_id = ?1 ORDER BY wish_type, from_at",
    )?;
    let rows = query.query_map([account], |r| {
        Ok(Stretch {
            wish_type: r.get(0)?,
            from: r.get(1)?,
            to: r.get(2)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Joins a stretch with those it touches. Returns whether that says anything new about the pulls that are saved.
fn add(tx: &Transaction<'_>, account: i64, new: &Stretch) -> Result<bool, AppError> {
    let touched: Vec<Stretch> = load(tx, account)?
        .into_iter()
        .filter(|old| old.wish_type == new.wish_type && old.from <= new.to && new.from <= old.to)
        .collect();
    let (from, to) = touched.iter().fold((new.from, new.to), |(from, to), old| {
        (from.min(old.from), to.max(old.to))
    });
    if let [old] = touched.as_slice()
        && (old.from, old.to) == (from, to)
    {
        return Ok(false);
    }
    for old in &touched {
        tx.execute(
            "DELETE FROM coverage WHERE account_id = ?1 AND wish_type = ?2 AND from_at = ?3",
            params![account, old.wish_type, old.from],
        )?;
    }
    tx.execute(
        "INSERT INTO coverage (account_id, wish_type, from_at, to_at) VALUES (?1, ?2, ?3, ?4)",
        params![account, new.wish_type, from, to],
    )?;
    // A refresh that finds nothing new only moves the end of the last stretch, past every pull there is.
    let newest: Option<String> = tx
        .query_row(
            "SELECT time FROM pulls WHERE account_id = ?1 ORDER BY time DESC LIMIT 1",
            [account],
            |r| r.get(0),
        )
        .optional()?;
    let newest = newest.and_then(|time| clock::parse(&time));
    Ok(match touched.as_slice() {
        [old] => old.from != from || newest.is_some_and(|at| at > old.to),
        _ => true,
    })
}

/// Everything a download was read for. Where a record could not be read, one stretch ends and the next begins.
pub fn add_download(
    tx: &Transaction<'_>,
    account: i64,
    download: &Download,
) -> Result<bool, AppError> {
    let block = &download.account;
    let game = block.game;
    let all = span(block.pulls.iter().map(|p| p.time.as_str()));
    let here = download.read_at + i64::from(block.tz) * 3_600;
    // The clock of this PC may be slow.
    let now = all.map_or(here, |(_, newest)| newest.max(here));
    // The list of one wish goes back as far as the list of any other.
    let reaches = all.map_or(now - KEPT, |(oldest, _)| oldest.min(now - KEPT));
    let mut changed = false;
    let mut before =
        tx.prepare("SELECT complete_to FROM sync_marks WHERE account_id = ?1 AND wish_type = ?2")?;
    let with_gaps: BTreeSet<&String> = download.gaps.iter().map(|(wish, _)| wish).collect();
    let whole = download.marks.keys().chain(&download.empty);
    for wish_type in whole.chain(with_gaps) {
        let of_this = || {
            let pulls = block.pulls.iter();
            pulls.filter(|p| key(game, &p.gacha_type) == Some(wish_type.as_str()))
        };
        let mark: Option<i64> = before
            .query_row(params![account, wish_type], |r| r.get::<_, String>(0))
            .optional()?
            .and_then(|id| id.parse().ok());
        // Read only to where it was complete already: that stretch goes on.
        let goes_on = mark
            .is_some_and(|mark| of_this().any(|p| p.id.parse::<i64>().is_ok_and(|id| id <= mark)));
        let mut from = if goes_on {
            span(of_this().map(|p| p.time.as_str())).map_or(reaches, |(oldest, _)| oldest)
        } else {
            reaches
        };
        let mut gaps: Vec<i64> = download
            .gaps
            .iter()
            .filter(|(wish, _)| wish == wish_type)
            .map(|(_, at)| *at)
            .collect();
        gaps.sort_unstable();
        // The other pulls of that second are in neither stretch: the record may belong between any two of them.
        let ends = gaps.iter().map(|gap| gap.saturating_sub(1).min(now));
        for (to, next) in ends.zip(&gaps).chain([(now, &i64::MAX)]) {
            if from <= to {
                changed |= add(
                    tx,
                    account,
                    &Stretch {
                        wish_type: wish_type.clone(),
                        from,
                        to,
                    },
                )?;
            }
            from = next.saturating_add(1);
        }
    }
    Ok(changed)
}

/// The pools a file with pulls of `wish_types` has everything of. The ones that every tool reads are among them even
/// when they have no pull; of the others nobody can tell whether they were asked for, or are called by another name.
fn pools_in<'a>(game: Game, wish_types: impl Iterator<Item = &'a str>) -> Vec<&'static str> {
    let with_pulls: HashSet<&str> = wish_types.filter_map(|t| key(game, t)).collect();
    let every_tool_reads = |pool: Pool| {
        matches!(
            pool,
            Pool::Character | Pool::Weapon | Pool::Standard | Pool::Bangboo
        )
    };
    game.pools()
        .iter()
        .filter(|spec| {
            with_pulls.contains(spec.wish_types[0])
                || (with_pulls.len() > 1 && every_tool_reads(spec.pool))
        })
        .map(|spec| spec.wish_types[0])
        .collect()
}

/// Everything between the first and the last pull of a file, or what the file says itself.
pub fn add_file(tx: &Transaction<'_>, account: i64, from: &FileAccount) -> Result<bool, AppError> {
    let file = &from.account;
    let mut stretches = from.coverage.clone();
    if stretches.is_empty()
        && let Some((from, to)) = span(file.pulls.iter().map(|p| p.time.as_str()))
    {
        let wish_types = file.pulls.iter().map(|p| p.gacha_type.as_str());
        for wish_type in pools_in(file.game, wish_types) {
            stretches.push(Stretch {
                wish_type: wish_type.into(),
                from,
                to,
            });
        }
    }
    let mut changed = false;
    for stretch in &stretches {
        changed |= add(tx, account, stretch)?;
    }
    Ok(changed)
}

/// For accounts moved to another clock together with their pulls. When only some of these were on it, nobody knows
/// which ones a stretch begins and ends with, and it holds them on both.
pub fn shift(tx: &Transaction<'_>, account: i64, by: i64, all: bool) -> Result<(), AppError> {
    let stretches = load(tx, account)?;
    tx.execute("DELETE FROM coverage WHERE account_id = ?1", [account])?;
    for mut stretch in stretches {
        stretch.from += if all { by } else { by.min(0) };
        stretch.to += if all { by } else { by.max(0) };
        add(tx, account, &stretch)?;
    }
    Ok(())
}

/// For an account of an older version, which did not write down what its pulls cover: everything between the first and
/// the last of them.
pub fn add_upgraded(tx: &Transaction<'_>, account: i64, game: Game) -> Result<(), AppError> {
    let ends: (Option<String>, Option<String>) = tx.query_row(
        "SELECT MIN(time), MAX(time) FROM pulls WHERE account_id = ?1",
        [account],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let ends = [ends.0, ends.1];
    let Some((from, to)) = span(ends.iter().flatten().map(String::as_str)) else {
        return Ok(());
    };
    let mut query = tx.prepare("SELECT DISTINCT wish_type FROM pulls WHERE account_id = ?1")?;
    let wish_types: Vec<String> = query
        .query_map([account], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for wish_type in pools_in(game, wish_types.iter().map(String::as_str)) {
        add(
            tx,
            account,
            &Stretch {
                wish_type: wish_type.into(),
                from,
                to,
            },
        )?;
    }
    Ok(())
}
