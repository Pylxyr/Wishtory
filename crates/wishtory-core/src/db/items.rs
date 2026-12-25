//! The `items` table: what each saved item is, once.

use super::merge;
use crate::{
    error::AppError,
    identity::{Item, Names, same_item},
    logging::Level,
    models::{Game, Pull, shared_wish_type},
    pull_id::{self, Owner},
};
use rusqlite::{Connection, Row, Transaction, params};
use std::{cmp::Reverse, collections::HashMap};

pub fn read(row: &Row<'_>, from: usize) -> rusqlite::Result<Item> {
    Ok(Item {
        item_id: row.get(from)?,
        name: row.get(from + 1)?,
        kind: row.get(from + 2)?,
        rank: row.get(from + 3)?,
        guessed: row.get(from + 4)?,
        lang: row.get(from + 5)?,
    })
}

/// The row number of every item, so saving a thousand pulls looks each item up in memory.
pub struct ItemTable(HashMap<(String, Item), i64>);

impl ItemTable {
    pub fn load(conn: &Connection) -> Result<Self, AppError> {
        let mut query = conn.prepare_cached(
            "SELECT game, id, item_id, name, kind, rank, guessed, lang FROM items",
        )?;
        let rows = query.query_map([], |r| {
            Ok(((r.get::<_, String>(0)?, read(r, 2)?), r.get::<_, i64>(1)?))
        })?;
        Ok(Self(rows.collect::<Result<_, _>>()?))
    }

    /// The row number of an item, added when it is new.
    pub fn save(&mut self, conn: &Connection, game: &str, item: &Item) -> Result<i64, AppError> {
        let key = (game.to_owned(), item.clone());
        if let Some(id) = self.0.get(&key) {
            return Ok(*id);
        }
        conn.prepare_cached(
            "INSERT INTO items (game, item_id, name, kind, rank, guessed, lang) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?
        .execute(params![
            game,
            item.item_id,
            item.name,
            item.kind,
            item.rank,
            item.guessed,
            item.lang
        ])?;
        let id = conn.last_insert_rowid();
        self.0.insert(key, id);
        Ok(id)
    }

    /// For a record of a game this version does not know: exactly what it said.
    pub fn save_raw(&mut self, conn: &Connection, pull: &Pull) -> Result<(Item, i64), AppError> {
        let item = Item {
            item_id: pull.item_id.clone(),
            name: pull.name.clone(),
            kind: pull.item_type.clone(),
            rank: pull.rank_type,
            guessed: false,
            lang: pull.lang.clone(),
        };
        let row = self.save(conn, &pull.game, &item)?;
        Ok((item, row))
    }
}

/// Looks again at every saved item the catalog may know better by now, and points its pulls to the item it turned out
/// to be. Returns how many items were named.
pub fn identify(conn: &mut Connection, names: &Names) -> Result<usize, AppError> {
    let mut table = ItemTable::load(conn)?;
    let saved: Vec<SavedItem> = table
        .0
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
    let copies = settle(&tx, &saved)?;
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

/// A pull of an item that turned out to be another item too.
struct Renamed<'a> {
    account: i64,
    time: String,
    /// Its pool, by the wish type all sources use.
    pool: String,
    id: String,
    trust: Trust,
    item: &'a Item,
}

/// How much the id of a row is worth. One that came with the row sorts it among the others of its second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Trust {
    /// The game's own record.
    Official,
    /// A row of a file with an id of the game.
    OfTheGame,
    /// With an id of another tool.
    OfATool,
    /// With one that Wishtory gave it.
    Own,
}

impl Trust {
    /// For a row that did not come from the game.
    pub fn of(id: &str, wish_type: &str, time: &str, owner: Owner<'_>) -> Self {
        if owner.got_from_the_game(id, wish_type, time) {
            Self::OfTheGame
        } else if pull_id::is_own(id, owner.game, owner.uid, wish_type, time) {
            Self::Own
        } else {
            Self::OfATool
        }
    }
}

/// Of the rows of one second and pool that all turned out to be the same item, those that are another row under
/// another name: `true` for each of them. Every row stands for one copy of each name at most, so as many stay as the
/// name with the most of them has.
///
/// The items are the ones the rows had while nobody knew that. Rows whose items were matched even then are two pulls.
pub fn copies_under_another_name(rows: &[(Trust, &str, &Item)]) -> Vec<bool> {
    let copies = copies_among(rows, |a, b| !same_item(a, b));
    copies.iter().map(Option::is_some).collect()
}

/// Of the rows of one second, pool and item, with the id of each and what its source called it, those that are the pull
/// of another row once more: which row that is. `are_two_sources` says whether two rows can come from two sources that
/// had the same pull. The row with the id that is worth more stays.
pub fn copies_among<T>(
    rows: &[(Trust, &str, T)],
    are_two_sources: impl Fn(&T, &T) -> bool,
) -> Vec<Option<usize>> {
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order.sort_by_key(|at| {
        let (trust, id, _) = &rows[*at];
        (*trust, Reverse(id.len()), *id)
    });
    let mut copy_of = vec![None; rows.len()];
    // The rows that stay, each with those it stands for.
    let mut kept: Vec<Vec<usize>> = Vec::new();
    for at in order {
        let (trust, _, said) = &rows[at];
        let same = kept.iter_mut().find(|stands_for| {
            // Two records or two ids of the game are two pulls.
            (rows[stands_for[0]].0 > Trust::OfTheGame || *trust > Trust::OfTheGame)
                && stands_for
                    .iter()
                    .all(|other| are_two_sources(&rows[*other].2, said))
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

/// Two sources that had different names for an item saved every pull of it twice, because nobody could tell that it was
/// one. Now it is known, each pull stays as often as the source with more of them has it. Returns how many rows went.
fn settle(tx: &Transaction<'_>, saved: &[SavedItem]) -> Result<usize, AppError> {
    let mut of_item: HashMap<(Game, &str), Vec<&SavedItem>> = HashMap::new();
    for item in saved {
        let now = item.better.as_ref().unwrap_or(&item.item);
        of_item
            .entry((item.game, now.item_id.as_str()))
            .or_default()
            .push(item);
    }
    let mut copies = 0;
    for ((game, _), rows) in of_item {
        if rows.len() < 2 {
            continue;
        }
        let mut pulls = Vec::new();
        for row in rows {
            pulls.extend(pulls_of(tx, game, row)?);
        }
        let place = |p: &Renamed<'_>| (p.account, p.time.clone(), p.pool.clone());
        pulls.sort_by_key(place);
        for second in pulls.chunk_by(|a, b| place(a) == place(b)) {
            let rows: Vec<_> = second
                .iter()
                .map(|p| (p.trust, p.id.as_str(), p.item))
                .collect();
            for (row, is_copy) in second.iter().zip(copies_under_another_name(&rows)) {
                if is_copy {
                    merge::delete(tx, row.account, &row.id)?;
                    merge::raise_revision(tx, row.account)?;
                    copies += 1;
                }
            }
        }
    }
    Ok(copies)
}

/// Every pull of a saved item.
fn pulls_of<'a>(
    tx: &Transaction<'_>,
    game: Game,
    saved: &'a SavedItem,
) -> Result<Vec<Renamed<'a>>, AppError> {
    let mut query = tx.prepare_cached(
        "SELECT p.account_id, p.time, p.wish_type, p.id, p.official, a.timezone, a.uid
         FROM pulls p JOIN accounts a ON a.id = p.account_id WHERE p.item = ?1",
    )?;
    let rows = query.query_map([saved.row], |row| {
        let (time, wish_type, id): (String, String, String) =
            (row.get(1)?, row.get(2)?, row.get(3)?);
        let uid: String = row.get(6)?;
        let owner = Owner {
            game,
            uid: &uid,
            zone: row.get(5)?,
        };
        Ok(Renamed {
            account: row.get(0)?,
            pool: shared_wish_type(game.as_str(), &wish_type).to_owned(),
            trust: if row.get(4)? {
                Trust::Official
            } else {
                Trust::of(&id, &wish_type, &time, owner)
            },
            time,
            id,
            item: &saved.item,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}
