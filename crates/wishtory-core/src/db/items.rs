//! The `items` table: what each saved item is, once.

use super::{
    second::{self, TEN},
    stored::{self, Placed, Source, Written},
};
use crate::{
    error::AppError,
    identity::{self, Item, Names, RankFrom, same_item},
    logging::Level,
    models::{Game, Pull, shared_wish_type},
    pull_id::{self, Form, Origin, Owner},
};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet, HashMap},
};

pub fn read(row: &Row<'_>, from: usize) -> rusqlite::Result<Item> {
    Ok(Item {
        item_id: row.get(from)?,
        name: row.get(from + 1)?,
        kind: row.get(from + 2)?,
        rank: row.get(from + 3)?,
        rank_from: RankFrom::read(row.get(from + 4)?),
        lang: row.get(from + 5)?,
    })
}

/// The items of which neither a source nor the catalog has said yet how rare they are, with the number of their pulls, of
/// one account or of all.
pub fn without_rarity(
    conn: &Connection,
    account: Option<i64>,
) -> Result<Vec<(Item, usize)>, AppError> {
    let mut query = conn.prepare_cached(
        "SELECT p.account_id, i.item_id, i.name, i.kind, i.rank, i.rank_from, i.lang, COUNT(*)
         FROM pulls p JOIN items i ON i.id = p.item
         WHERE ?1 IS NULL OR p.account_id = ?1 GROUP BY p.account_id, i.id",
    )?;
    let rows = query.query_map([account], |r| {
        Ok((r.get::<_, i64>(0)?, read(r, 1)?, r.get::<_, i64>(7)?))
    })?;
    let mut of_account: BTreeMap<i64, Vec<(Item, usize)>> = BTreeMap::new();
    for row in rows {
        let (account, item, pulls) = row?;
        let pulls = usize::try_from(pulls).unwrap_or_default();
        of_account.entry(account).or_default().push((item, pulls));
    }
    let mut found = Vec::new();
    for items in of_account.into_values() {
        let ranks = identity::ranks_of(items.iter().map(|(item, _)| item));
        found.extend(
            items
                .into_iter()
                .zip(ranks)
                .filter_map(|(entry, rank)| rank.is_none().then_some(entry)),
        );
    }
    Ok(found)
}

/// The row number of every item, so saving a thousand pulls looks each item up in memory.
pub struct ItemTable {
    known: HashMap<(String, Item), i64>,
    complete: bool,
}

impl ItemTable {
    pub fn load(conn: &Connection) -> Result<Self, AppError> {
        let mut query = conn.prepare_cached(
            "SELECT game, id, item_id, name, kind, rank, rank_from, lang FROM items",
        )?;
        let rows = query.query_map([], |r| {
            Ok(((r.get::<_, String>(0)?, read(r, 2)?), r.get::<_, i64>(1)?))
        })?;
        Ok(Self {
            known: rows.collect::<Result<_, _>>()?,
            complete: true,
        })
    }

    /// A file can bring hundreds of thousands of different names, on top of
    /// all the items of unrelated accounts. Use the unique index for misses.
    pub fn for_file() -> Self {
        Self {
            known: HashMap::new(),
            complete: false,
        }
    }

    /// The row number of an item, added when it is new.
    pub fn save(&mut self, conn: &Connection, game: &str, item: &Item) -> Result<i64, AppError> {
        let key = (game.to_owned(), item.clone());
        if let Some(id) = self.known.get(&key) {
            return Ok(*id);
        }
        if !self.complete {
            if self.known.len() >= 4096 {
                self.known.clear();
            }
            let found = conn.prepare_cached(
                "SELECT id FROM items WHERE game = ?1 AND item_id = ?2 AND name = ?3 AND kind = ?4
                    AND rank = ?5 AND rank_from = ?6 AND lang = ?7"
            )?.query_row(params![game, item.item_id, item.name, item.kind, item.rank, item.rank_from as u8, item.lang], |row| row.get(0)).optional()?;
            if let Some(id) = found {
                self.known.insert(key, id);
                return Ok(id);
            }
        }
        conn.prepare_cached(
            "INSERT INTO items (game, item_id, name, kind, rank, rank_from, lang) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?
        .execute(params![
            game,
            item.item_id,
            item.name,
            item.kind,
            item.rank,
            item.rank_from as u8,
            item.lang
        ])?;
        let id = conn.last_insert_rowid();
        self.known.insert(key, id);
        Ok(id)
    }

    /// For a record of a game this version does not know: exactly what it said.
    pub fn save_raw(&mut self, conn: &Connection, pull: &Pull) -> Result<(Item, i64), AppError> {
        let item = Item {
            item_id: pull.item_id.clone(),
            name: pull.name.clone(),
            kind: pull.item_type.clone(),
            rank: pull.rank_type,
            rank_from: RankFrom::Game,
            lang: pull.lang.clone(),
        };
        let row = self.save(conn, &pull.game, &item)?;
        Ok((item, row))
    }
}

/// Looks again at every saved item the catalog may know better by now, and points its pulls to the item it turned out
/// to be. Returns how many items were named. `before_dropping` runs before anything is saved when pulls turned out to be
/// there twice and one row of each goes; an error of it leaves everything as it was.
pub fn identify(
    conn: &mut Connection,
    names: &Names,
    before_dropping: impl FnOnce() -> Result<(), AppError>,
) -> Result<usize, AppError> {
    let mut table = ItemTable::load(conn)?;
    let saved: Vec<SavedItem> = table
        .known
        .iter()
        .filter_map(|((code, item), row)| {
            let game = Game::parse(code)?;
            let better = names.identify(game, item);
            Some(SavedItem {
                row: *row,
                game,
                item: item.clone(),
                better,
            })
        })
        .collect();
    let count = saved.iter().filter(|s| s.better.is_some()).count();
    if count == 0 {
        return Ok(0);
    }
    let tx = conn.transaction()?;
    let copies = settle(&tx, &saved, &mut table)?;
    for old in &saved {
        let Some(better) = &old.better else { continue };
        let known = table.save(&tx, old.game.as_str(), better)?;
        tx.execute(
            "UPDATE accounts SET revision = revision + 1
             WHERE id IN (SELECT DISTINCT account_id FROM pulls WHERE item = ?1)",
            [old.row],
        )?;
        tx.execute(
            "UPDATE pulls SET item = ?2 WHERE item = ?1",
            [old.row, known],
        )?;
        tx.execute("DELETE FROM items WHERE id = ?1", [old.row])?;
    }
    if copies > 0 {
        before_dropping()?;
    }
    tx.commit()?;
    if copies > 0 {
        wlog!(
            Level::Info,
            "{copies} pull(s) were saved twice, because two sources had different names for a new item. Each is kept once now."
        );
    }
    Ok(count)
}

struct SavedItem {
    row: i64,
    game: Game,
    item: Item,
    /// What the catalog says about it, when that is something new.
    better: Option<Item>,
}

/// Whether a row is another one of its second once more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Twice {
    No,
    /// See [`Stored::maybe_twice`].
    Maybe,
    Yes,
}

/// Of the rows of one second and pool that all turned out to be the same item, which are another row under another
/// name. Every row stands for one copy of each name at most, so as many stay as the name with the most of them has.
///
/// The items are the ones the rows had while nobody knew that. Rows whose items were matched even then are two pulls.
///
/// `others` is how many pulls of other items the second has. It holds one pull or ten. So when fewer than ten would stay,
/// each source can have lost another one of the item, and only what is beyond ten is a copy for certain.
///
/// `are_all_pulls` says that the ids show it, see [`second::are_all_pulls`], or a list with every pull did. Sources with one pull under two names have
/// both in one place, and then nobody knows which comes first.
pub fn copies_under_another_name(
    rows: &[(Origin, &str, &Item)],
    others: usize,
    are_all_pulls: bool,
) -> Vec<Twice> {
    let all = rows.len() + others;
    if are_all_pulls && all <= TEN {
        return vec![Twice::No; rows.len()];
    }
    let copies = copies_among(rows, |a, b| !same_item(a, b));
    let mut certain = copies.iter().flatten().count();
    if second::missing(all - certain) > 0 {
        certain = all.saturating_sub(TEN);
    }
    let of = |copy: Option<usize>| match copy {
        None => Twice::No,
        Some(_) if certain > 0 => {
            certain -= 1;
            Twice::Yes
        }
        Some(_) => Twice::Maybe,
    };
    copies.into_iter().map(of).collect()
}

/// Of the rows of one second, pool and item, with the id of each and what its source called it, those that are the pull
/// of another row once more: which row that is. `are_two_sources` says whether two rows can come from two sources that
/// had the same pull. The row with the id that is worth more stays.
pub fn copies_among<T>(
    rows: &[(Origin, &str, T)],
    are_two_sources: impl Fn(&T, &T) -> bool,
) -> Vec<Option<usize>> {
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order.sort_by_key(|at| {
        let (origin, id, _) = &rows[*at];
        (*origin, Reverse(id.len()), *id)
    });
    let mut copy_of = vec![None; rows.len()];
    // The rows that stay, each with those it stands for.
    let mut kept: Vec<Vec<usize>> = Vec::new();
    for at in order {
        let (origin, id, said) = &rows[at];
        let same = kept.iter_mut().find(|stands_for| {
            stands_for.iter().all(|other| {
                let (other, other_id, other_said) = &rows[*other];
                pull_id::can_be_one_pull((*other, *other_id), (*origin, *id))
                    && are_two_sources(other_said, said)
            })
        });
        if let Some(stands_for) = same {
            stands_for.push(at);
            copy_of[at] = Some(stands_for[0]);
        } else {
            kept.push(vec![at]);
        }
    }
    copy_of
}

/// A second of one pool: the account, the time, and the wish type all sources use for the pool.
type Second = (i64, String, String);

/// Two sources that had different names for an item saved every pull of it twice, because nobody could tell that it was
/// one. Now it is known, each pull stays as often as the source with more of them has it. Returns how many rows went.
fn settle(
    tx: &Transaction<'_>,
    saved: &[SavedItem],
    table: &mut ItemTable,
) -> Result<usize, AppError> {
    let mut of_item: HashMap<(Game, &str), Vec<&SavedItem>> = HashMap::new();
    for item in saved {
        let now = item.better.as_ref().unwrap_or(&item.item);
        of_item
            .entry((item.game, now.item_id.as_str()))
            .or_default()
            .push(item);
    }
    let mut copies = 0;
    let mut changed = BTreeSet::new();
    for ((game, _), names) in of_item {
        if names.len() < 2 {
            continue;
        }
        let mut seconds: BTreeMap<Second, usize> = BTreeMap::new();
        for name in &names {
            for second in seconds_with(tx, game, name)? {
                *seconds.entry(second).or_default() += 1;
            }
        }
        for (second, _) in seconds.into_iter().filter(|(_, count)| *count > 1) {
            let (gone, has_changed) = keep_once(tx, (game, &second), &names, table)?;
            if has_changed {
                changed.insert(second.0);
            }
            copies += gone;
        }
    }
    for account in changed {
        stored::raise_revision(tx, account)?;
    }
    Ok(copies)
}

/// The second of every pull of a saved item.
fn seconds_with(
    tx: &Transaction<'_>,
    game: Game,
    saved: &SavedItem,
) -> Result<Vec<Second>, AppError> {
    let mut query =
        tx.prepare_cached("SELECT account_id, time, wish_type FROM pulls WHERE item = ?1")?;
    let rows = query.query_map([saved.row], |row| {
        let wish_type: String = row.get(2)?;
        let pool = shared_wish_type(game.as_str(), &wish_type).to_owned();
        Ok((row.get(0)?, row.get(1)?, pool))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Removes the second copies of an item from one second; `names` are the saved items that turned out to be this one.
/// Returns how many went, and whether anything changed.
fn keep_once(
    tx: &Transaction<'_>,
    (game, (account, time, pool)): (Game, &Second),
    names: &[&SavedItem],
    table: &mut ItemTable,
) -> Result<(usize, bool), AppError> {
    let (uid, zone): (String, i32) = tx.query_row(
        "SELECT uid, timezone FROM accounts WHERE id = ?1",
        [account],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let owner = Owner {
        game,
        uid: &uid,
        zone,
    };
    let form = Form::of(owner);
    let mut before = stored::of_second(tx, *account, time)?;
    before.retain(|row| shared_wish_type(game.as_str(), &row.wish_type) == pool);
    let origins: Vec<Origin> = before.iter().map(|row| row.origin(&form)).collect();
    let mut rows: Vec<Placed> = before
        .iter()
        .cloned()
        .zip(&origins)
        .map(|(row, origin)| Placed {
            row,
            origin: *origin,
        })
        .collect();
    let (_, is_sure) = stored::order_of(&rows);
    let are_proven = |placed: &Placed| placed.row.is_proven || placed.row.maybe_twice;
    let are_all_pulls = stored::are_all_pulls(&rows) || rows.iter().all(are_proven);
    let pulls = rows.iter().filter(|placed| !placed.row.maybe_twice).count();
    let of_the_item: Vec<usize> = (0..rows.len())
        .filter(|at| names.iter().any(|name| name.row == before[*at].item_row))
        .filter(|at| !before[*at].maybe_twice)
        .collect();
    let compared: Vec<_> = of_the_item
        .iter()
        .map(|at| (origins[*at], before[*at].id.as_str(), &before[*at].item))
        .collect();
    // Where the game has told everything there are no others.
    let is_complete = before.iter().any(|row| row.source == Source::CompleteList);
    let others = if is_complete {
        TEN
    } else {
        pulls - of_the_item.len()
    };
    let twice = copies_under_another_name(&compared, others, are_all_pulls);
    let mut gone = Vec::new();
    for (at, twice) in of_the_item.iter().zip(twice) {
        match twice {
            Twice::No => {}
            Twice::Maybe => rows[*at].row.maybe_twice = true,
            Twice::Yes => gone.push(*at),
        }
    }
    let rows = rows
        .into_iter()
        .enumerate()
        .filter(|(at, _)| !gone.contains(at))
        .map(|(_, placed)| (placed, ()));
    let after = stored::numbered(owner, (time, pool), rows.collect(), is_sure)
        .into_iter()
        .map(|(row, ())| row)
        .collect();
    let mut change = stored::Change { before, after };
    let written = stored::replace(tx, *account, &mut change, (table, game))?;
    Ok((gone.len(), written != Written::Nothing))
}
