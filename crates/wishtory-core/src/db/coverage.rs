//! For which stretches of time the saved pulls of a wish are complete.
//!
//! Every source adds the stretch it covers. A file is taken to have everything between its oldest and its newest pull,
//! unless it is silent for longer than the games keep pulls, and with pulls of two wishes in it, all the wishes every tool
//! knows: one without a pull had none. The game's list, read to its end, has everything from the day it reaches back to
//! until now. Between two stretches pulls may be missing, and a counter that runs across such a place proves nothing.
//!
//! A pull that is still on the server shows that everything newer is, too, in its own wish and in those that are kept as
//! long or longer. It shows nothing about a wish that is forgotten sooner.
//!
//! Times are seconds on the account's server clock, like the times of its pulls.

use super::{FileAccount, answers, merge::Download, stored::Source};
use crate::{
    clock,
    error::AppError,
    models::{Game, Pool},
};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use std::collections::{BTreeSet, HashMap, HashSet};

const DAY: i64 = 86_400;

/// How long the games keep pulls at the very least. No list says how far it goes back; only its oldest pull shows it.
const KEPT: i64 = 180 * DAY;

/// Since the post that says so, on 26 August 2026, Star Rail keeps the collaboration for 24 months and every other warp for
/// 12: <https://www.hoyolab.com/article/46452547>. Genshin and Zenless have said nothing of the kind.
const STAR_RAIL_SAID_SO: i64 = 1_787_702_400;

/// A pull can take an hour or two before the list has it.
const LATE: i64 = 2 * 3_600;

/// How long the server has kept the pulls of a wish at some moment.
fn kept(game: Game, wish_type: &str, at: i64) -> i64 {
    if game != Game::Hkrpg || at < STAR_RAIL_SAID_SO {
        return KEPT;
    }
    match game.pool(wish_type) {
        Some(Pool::Collab | Pool::CollabWeapon) => 2 * 365 * DAY,
        _ => 365 * DAY,
    }
}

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

/// The oldest pull of each wish type that the server once sent and must still have.
pub fn still_kept(
    conn: &Connection,
    account: (i64, Game),
    now: i64,
) -> Result<HashMap<String, String>, AppError> {
    let (account, game) = account;
    let mut query = conn.prepare_cached(
        "SELECT wish_type, id, time FROM pulls WHERE account_id = ?1 AND source >= ?2 ORDER BY time, seq",
    )?;
    let mut rows = query.query(params![account, Source::Game as i64])?;
    let mut oldest = HashMap::new();
    while let Some(row) = rows.next()? {
        let (wish_type, id, time): (String, String, String) =
            (row.get(0)?, row.get(1)?, row.get(2)?);
        let Some(wish_type) = key(game, &wish_type) else {
            continue;
        };
        // Nobody knows at which hour of the day the server forgets.
        let is_there = |at| at > now - kept(game, wish_type, now) + 2 * DAY;
        if clock::parse(&time).is_some_and(is_there) {
            oldest.entry(wish_type.to_owned()).or_insert(id);
        }
    }
    Ok(oldest)
}

/// Everything a download was read for. Where a record could not be read, one stretch ends and the next begins.
pub fn add_download(
    tx: &Transaction<'_>,
    account: i64,
    download: &Download,
) -> Result<bool, AppError> {
    let block = &download.account;
    let game = block.game;
    let here = download.read_at + i64::from(block.tz) * 3_600;
    let mut changed = false;
    let mut before =
        tx.prepare("SELECT complete_to FROM sync_marks WHERE account_id = ?1 AND wish_type = ?2")?;
    let parts: HashMap<&str, i64> = download
        .parts
        .iter()
        .map(|(wish, at)| (wish.as_str(), *at))
        .collect();
    let mut wish_types: BTreeSet<&str> = parts.keys().copied().collect();
    wish_types.extend(download.marks.keys().map(String::as_str));
    wish_types.extend(download.empty.iter().map(String::as_str));
    wish_types.extend(download.gaps.iter().map(|(wish, _)| wish.as_str()));
    for wish_type in wish_types {
        let of_this = || {
            let pulls = block.pulls.iter();
            pulls.filter(|p| key(game, &p.gacha_type) == Some(wish_type))
        };
        let own = span(of_this().map(|p| p.time.as_str()));
        // The clock of this PC may be slow, when the server did not tell the time.
        let now = own.map_or(here - LATE, |(_, newest)| newest.max(here - LATE));
        let is_kept_for = kept(game, wish_type, here);
        let shown = block
            .pulls
            .iter()
            .filter(|p| kept(game, &p.gacha_type, here) <= is_kept_for);
        let reaches = here - is_kept_for;
        let reaches =
            span(shown.map(|p| p.time.as_str())).map_or(reaches, |(oldest, _)| oldest.min(reaches));
        let mark: Option<i64> = before
            .query_row(params![account, wish_type], |r| r.get::<_, String>(0))
            .optional()?
            .and_then(|id| id.parse().ok());
        // Read only to where it was complete already: that stretch goes on.
        let goes_on = mark
            .is_some_and(|mark| of_this().any(|p| p.id.parse::<i64>().is_ok_and(|id| id <= mark)));
        let mut from = match parts.get(wish_type) {
            // More of that second may have come after it.
            Some(at) => at + 1,
            None if goes_on => own.map_or(reaches, |(oldest, _)| oldest),
            None => reaches,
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
                        wish_type: wish_type.to_owned(),
                        from,
                        to,
                    },
                )?;
            }
            from = from.max(next.saturating_add(1));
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

/// The stretches of a source that does not say what it covers, from its pulls: wish type and moment. A tool only has what
/// the server still had when somebody refreshed, so a silence of all wishes that is longer than pulls are kept can be a
/// time without pulls or one without a refresh.
fn between_pulls(game: Game, pulls: &[(&str, i64)]) -> Vec<Stretch> {
    let mut found = Vec::new();
    let long = |wish_type: &str| kept(game, wish_type, STAR_RAIL_SAID_SO);
    for wish_type in pools_in(game, pulls.iter().map(|(wish_type, _)| *wish_type)) {
        let mut shown: Vec<i64> = pulls
            .iter()
            .filter(|(other, _)| long(other) <= long(wish_type))
            .map(|(_, at)| *at)
            .collect();
        shown.sort_unstable();
        for part in shown.chunk_by(|before, after| after - before <= KEPT) {
            if let [from, ..] = part
                && let Some(to) = part.last()
            {
                found.push(Stretch {
                    wish_type: wish_type.into(),
                    from: *from,
                    to: *to,
                });
            }
        }
    }
    found
}

/// Everything between the first and the last pull of a file, or what the file says itself.
pub fn of_a_file(from: &FileAccount) -> Vec<Stretch> {
    if !from.coverage.is_empty() {
        return from.coverage.clone();
    }
    let pulls = from.account.pulls.iter();
    let pulls: Vec<(&str, i64)> = pulls
        .filter_map(|p| Some((p.gacha_type.as_str(), clock::parse(&p.time)?)))
        .collect();
    between_pulls(from.account.game, &pulls)
}

/// A file cannot close a gap the person has answered for, even by listing
/// the pulls on either side again. Keep the rest of each stretch. Answers
/// disproved by a new pull have already been taken back.
pub fn add_file(
    tx: &Transaction<'_>,
    account: i64,
    stretches: &[Stretch],
) -> Result<bool, AppError> {
    // A refresh can move the end past the newest pull without changing any
    // counter. For a file even that write needs a revision and an undo.
    let mut answered = answers::load(tx, account)?;
    answered.sort_unstable_by_key(|a| a.between.begin());
    let before = tx.total_changes();
    for stretch in stretches {
        let mut part = stretch.clone();
        for answer in &answered {
            let gap = answer.between;
            if gap.begin() > stretch.to {
                break;
            }
            if part.from < gap.begin() {
                part.to = gap.begin() - 1;
                add(tx, account, &part)?;
            }
            part.from = part.from.max(gap.to.saturating_add(1));
        }
        if part.from <= stretch.to {
            part.to = stretch.to;
            add(tx, account, &part)?;
        }
    }
    Ok(tx.total_changes() != before)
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

/// For an account of an older version, which did not write down what its pulls cover.
pub fn add_upgraded(tx: &Transaction<'_>, account: i64, game: Game) -> Result<(), AppError> {
    let mut query = tx.prepare("SELECT wish_type, time FROM pulls WHERE account_id = ?1")?;
    let pulls: Vec<(String, String)> = query
        .query_map([account], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let pulls: Vec<(&str, i64)> = pulls
        .iter()
        .filter_map(|(wish_type, time)| Some((wish_type.as_str(), clock::parse(time)?)))
        .collect();
    for stretch in between_pulls(game, &pulls) {
        add(tx, account, &stretch)?;
    }
    Ok(())
}
