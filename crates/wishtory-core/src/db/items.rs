//! The `items` table: what each saved item is, once.

use crate::{
    error::AppError,
    identity::{Item, Names},
    models::{Game, Pull},
};
use rusqlite::{Connection, Row, params};
use std::collections::HashMap;

pub fn read(row: &Row<'_>, from: usize) -> rusqlite::Result<Item> {
    Ok(Item {
        item_id: row.get(from)?,
        name: row.get(from + 1)?,
        kind: row.get(from + 2)?,
        rank: row.get(from + 3)?,
        lang: row.get(from + 4)?,
    })
}

/// The row number of every item, so saving a thousand pulls looks each item up in memory.
pub struct ItemTable(HashMap<(String, Item), i64>);

impl ItemTable {
    pub fn load(conn: &Connection) -> Result<Self, AppError> {
        let mut query =
            conn.prepare_cached("SELECT game, id, item_id, name, kind, rank, lang FROM items")?;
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
            "INSERT INTO items (game, item_id, name, kind, rank, lang) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?
        .execute(params![game, item.item_id, item.name, item.kind, item.rank, item.lang])?;
        let id = conn.last_insert_rowid();
        self.0.insert(key, id);
        Ok(id)
    }

    /// For a record of a game this version does not know: exactly what it said.
    pub fn save_raw(&mut self, conn: &Connection, pull: &Pull) -> Result<i64, AppError> {
        let item = Item {
            item_id: pull.item_id.clone(),
            name: pull.name.clone(),
            kind: pull.item_type.clone(),
            rank: pull.rank_type,
            lang: pull.lang.clone(),
        };
        self.save(conn, &pull.game, &item)
    }
}

/// Looks again at every saved item the catalog did not know, and points its pulls to the item it turned out to be.
/// Returns how many items were identified.
pub fn identify(conn: &mut Connection, names: &Names) -> Result<usize, AppError> {
    let mut table = ItemTable::load(conn)?;
    let found: Vec<(i64, String, Item)> = table
        .0
        .iter()
        .filter_map(|((code, item), row)| {
            let better = names.identify(Game::parse(code)?, item)?;
            Some((*row, code.clone(), better))
        })
        .collect();
    if found.is_empty() {
        return Ok(0);
    }
    let tx = conn.transaction()?;
    for (row, game, better) in &found {
        let known = table.save(&tx, game, better)?;
        tx.execute(
            "UPDATE accounts SET revision = revision + 1
             WHERE id IN (SELECT DISTINCT account_id FROM pulls WHERE item = ?1)",
            [row],
        )?;
        tx.execute("UPDATE pulls SET item = ?2 WHERE item = ?1", [row, &known])?;
        tx.execute("DELETE FROM items WHERE id = ?1", [row])?;
    }
    tx.commit()?;
    Ok(found.len())
}
