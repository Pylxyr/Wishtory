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
struct Renamed {
    account: i64,
    time: String,
    /// Its pool, by the wish type all sources use.
    pool: String,
    id: String,
    /// 0 for the game's own record, 1 for a row with an id of the game, 2 for one with an id of another tool, 3 for
    /// one Wishtory gave its id. An id that came with the row sorts it among the others of its second.
    trust: u8,
    /// Under which of its names the item was saved with this pull, and with the rows dropped in its favour. Empty for
    /// a dropped row.
    names: Vec<usize>,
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
        // Rows whose names were matched before were compared when they were saved, and say nothing new.
        let mut names: Vec<(&Item, Vec<i64>)> = Vec::new();
        for row in rows {
            match names
                .iter_mut()
                .find(|(name, _)| same_item(name, &row.item))
            {
                Some((_, known)) => known.push(row.row),
                None => names.push((&row.item, vec![row.row])),
            }
        }
        if names.len() < 2 {
            continue;
        }
        let mut pulls = Vec::new();
        for (name, (_, rows)) in names.iter().enumerate() {
            for row in rows {
                pulls.extend(pulls_of(tx, game, *row, name)?);
            }
        }
        let place = |p: &Renamed| (p.account, p.time.clone(), p.pool.clone());
        pulls.sort_by_key(|p| (place(p), p.trust, Reverse(p.id.len()), p.id.clone()));
        for second in pulls.chunk_by_mut(|a, b| place(a) == place(b)) {
            for at in 1..second.len() {
                let (before, rest) = second.split_at_mut(at);
                let row = &mut rest[0];
                let kept = before.iter_mut().find(|kept| {
                    !kept.names.is_empty()
                        && !kept.names.contains(&row.names[0])
                        // Two records or two ids of the game are two pulls.
                        && (kept.trust > 1 || row.trust > 1)
                });
                if let Some(kept) = kept {
                    kept.names.append(&mut row.names);
                    merge::delete(tx, row.account, &row.id)?;
                    copies += 1;
                }
            }
        }
    }
    Ok(copies)
}

/// Every pull of a saved item, with `name` as the number of the item's name.
fn pulls_of(
    tx: &Transaction<'_>,
    game: Game,
    item: i64,
    name: usize,
) -> Result<Vec<Renamed>, AppError> {
    let mut query = tx.prepare_cached(
        "SELECT p.account_id, p.time, p.wish_type, p.id, p.official, a.timezone, a.uid
         FROM pulls p JOIN accounts a ON a.id = p.account_id WHERE p.item = ?1",
    )?;
    let rows = query.query_map([item], |row| {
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
                0
            } else if owner.got_from_the_game(&id, &wish_type, &time) {
                1
            } else if pull_id::is_own(&id, game, &uid, &wish_type, &time) {
                3
            } else {
                2
            },
            time,
            id,
            names: vec![name],
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}
