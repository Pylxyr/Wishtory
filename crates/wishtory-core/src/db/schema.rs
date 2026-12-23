//! The tables, and the upgrades that bring an older history to them.

use super::{items::ItemTable, order_in_second};
use crate::{
    error::AppError,
    identity::Names,
    logging::Level,
    models::{Game, Pull, shared_wish_type},
    uigf::paimon_stable_id,
};
use rusqlite::{Connection, Transaction, params};
use std::collections::{HashMap, HashSet, hash_map::Entry};

/// `PRAGMA user_version` of the tables below.
pub const VERSION: u32 = 6;

// A pull is found by its place in time (the primary key, which is also how the table is laid out, so reading an
// account is one walk) or by its id (the index). Both name the account by a number: the game and UID are written once.
//
// `seq` orders the pulls of one second. `official` is 1 for a pull the game's own history server returned: it can
// never be another official pull, while a pull from a file, or one saved before version 6 (which did not record
// where a pull came from), may be the same pull as one that arrives later under another id.
//
// Nothing that can be worked out from the pulls is stored: pity, results and banners are computed when read.
const TABLES: &str = "
    CREATE TABLE accounts (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        game TEXT NOT NULL, uid TEXT NOT NULL,
        nickname TEXT NOT NULL DEFAULT '',
        timezone INTEGER NOT NULL DEFAULT 8,
        revision INTEGER NOT NULL DEFAULT 0,
        UNIQUE (game, uid)) STRICT;
    CREATE TABLE items (
        id INTEGER PRIMARY KEY,
        game TEXT NOT NULL, item_id TEXT NOT NULL, name TEXT NOT NULL, kind TEXT NOT NULL,
        rank INTEGER NOT NULL, lang TEXT NOT NULL,
        UNIQUE (game, item_id, name, kind, rank, lang)) STRICT;
    CREATE TABLE pulls (
        account_id INTEGER NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
        time TEXT NOT NULL, seq INTEGER NOT NULL, id TEXT NOT NULL,
        wish_type TEXT NOT NULL, gacha_id TEXT NOT NULL,
        item INTEGER NOT NULL REFERENCES items (id),
        official INTEGER NOT NULL, count INTEGER NOT NULL,
        PRIMARY KEY (account_id, time, seq, id)) STRICT, WITHOUT ROWID;
    CREATE UNIQUE INDEX pulls_by_id ON pulls (account_id, id);
    CREATE TABLE sync_marks (
        account_id INTEGER NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
        wish_type TEXT NOT NULL, complete_to TEXT NOT NULL,
        PRIMARY KEY (account_id, wish_type)) STRICT, WITHOUT ROWID;";

pub fn version(conn: &Connection) -> rusqlite::Result<u32> {
    conn.query_row("PRAGMA user_version", [], |row| row.get(0))
}

/// Whether the file holds a history from before version 6.
pub fn has_old_history(conn: &Connection) -> rusqlite::Result<bool> {
    let tables: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_schema WHERE type = 'table' AND name IN ('accounts', 'pulls')",
        [],
        |row| row.get(0),
    )?;
    Ok(version(conn)? < VERSION && tables > 0)
}

/// Refuses a file a newer Wishtory wrote. Nothing may be written before this has passed.
pub fn check_not_newer(conn: &Connection) -> Result<(), AppError> {
    let found = version(conn)?;
    if found > VERSION {
        return Err(AppError::Message(format!(
            "This history was saved by a newer version of Wishtory (data version {found}, this version reads up to {VERSION}). Nothing was changed. Install the latest version of Wishtory to open it."
        )));
    }
    Ok(())
}

/// Brings an empty or older file to [`VERSION`], in one transaction: a crash leaves the old file.
pub fn upgrade(conn: &mut Connection, names: &Names) -> Result<(), AppError> {
    if version(conn)? == VERSION {
        return Ok(());
    }
    let old = has_old_history(conn)?;
    let tx = conn.transaction()?;
    if old {
        carry_over(&tx, names)?;
    } else {
        tx.execute_batch(TABLES)?;
    }
    tx.execute_batch(&format!("PRAGMA user_version = {VERSION};"))?;
    tx.commit()?;
    if old {
        // Only gives the freed space back; the upgrade is complete without it.
        let _ = conn.execute_batch("VACUUM;");
    }
    Ok(())
}

fn columns(tx: &Transaction, table: &str) -> Result<HashSet<String>, AppError> {
    let mut query = tx.prepare("SELECT name FROM pragma_table_info(?1)")?;
    let names = query.query_map([table], |row| row.get(0))?;
    Ok(names.collect::<Result<_, _>>()?)
}

/// `column` when the old table has it, else a constant in its place.
fn or_default(columns: &HashSet<String>, column: &str, default: &str) -> String {
    if columns.contains(column) {
        format!("COALESCE({column}, {default})")
    } else {
        default.into()
    }
}

/// Copies every pull of an older history into the new tables, in its old order, and fills in the item ids the
/// catalog can tell. No pull is dropped: two rows that look like one pull stored twice are only counted here. The
/// next refresh settles them, because it reads the game's own list of the same second.
fn carry_over(tx: &Transaction, names: &Names) -> Result<(), AppError> {
    let account_columns = columns(tx, "accounts")?;
    let pull_columns = columns(tx, "pulls")?;
    for table in ["accounts", "pulls"] {
        if (table == "accounts" && !account_columns.is_empty())
            || (table == "pulls" && !pull_columns.is_empty())
        {
            tx.execute_batch(&format!("ALTER TABLE {table} RENAME TO old_{table};"))?;
        }
    }
    tx.execute_batch(
        "DROP TABLE IF EXISTS pull_banners; DROP TABLE IF EXISTS derived_state;
         DROP INDEX IF EXISTS idx_pulls_acc; DROP INDEX IF EXISTS idx_pulls_time;",
    )?;
    tx.execute_batch(TABLES)?;

    let mut accounts = HashMap::<(String, String), i64>::new();
    if !account_columns.is_empty() {
        let nickname = or_default(&account_columns, "nickname", "''");
        let timezone = or_default(&account_columns, "timezone", "8");
        tx.execute(
            &format!(
                "INSERT INTO accounts (game, uid, nickname, timezone)
                 SELECT game, uid, {nickname}, {timezone} FROM old_accounts ORDER BY game, uid"
            ),
            [],
        )?;
        let mut query = tx.prepare("SELECT game, uid, id FROM accounts")?;
        for row in query.query_map([], |r| Ok(((r.get(0)?, r.get(1)?), r.get(2)?)))? {
            let (key, id) = row?;
            accounts.insert(key, id);
        }
    }
    if !pull_columns.is_empty() {
        let twice = carry_pulls(tx, names, &pull_columns, &mut accounts)?;
        if twice > 0 {
            wlog!(
                Level::Warn,
                "{twice} saved pull(s) look like a second copy of another one, from a file and from the game. All were kept; a refresh compares them with the game's own list."
            );
        }
        tx.execute_batch("DROP TABLE old_pulls;")?;
    }
    if !account_columns.is_empty() {
        tx.execute_batch("DROP TABLE old_accounts;")?;
    }
    Ok(())
}

fn carry_pulls(
    tx: &Transaction,
    names: &Names,
    columns: &HashSet<String>,
    accounts: &mut HashMap<(String, String), i64>,
) -> Result<usize, AppError> {
    let optional = |column: &str| or_default(columns, column, "''");
    let mut query = tx.prepare(&format!(
        "SELECT id, game, uid, gacha_type, {}, {}, {}, {}, rank_type, time, {}, {}
         FROM old_pulls ORDER BY game, uid, time, CAST(id AS INTEGER), id",
        optional("gacha_id"),
        optional("item_id"),
        optional("name"),
        optional("item_type"),
        optional("lang"),
        or_default(columns, "count", "1"),
    ))?;
    let mut insert = tx.prepare(
        "INSERT INTO pulls (account_id, time, seq, id, wish_type, gacha_id, item, official, count)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8)",
    )?;
    let mut items = ItemTable::load(tx)?;
    let mut rows = query.query([])?;
    let mut place = (0i64, String::new(), 0u32);
    // The Paimon rows and the other rows of the second being read, by what they are.
    let mut second: HashMap<(String, i64), [u32; 2]> = HashMap::new();
    let mut twice = 0usize;
    let mut settle = |second: &mut HashMap<(String, i64), [u32; 2]>| {
        twice += second
            .drain()
            .map(|(_, [paimon, other])| paimon.min(other) as usize)
            .sum::<usize>();
    };
    while let Some(row) = rows.next()? {
        let mut pull = Pull {
            id: row.get(0)?,
            game: row.get(1)?,
            uid: row.get(2)?,
            gacha_type: row.get(3)?,
            gacha_id: row.get(4)?,
            item_id: row.get(5)?,
            name: row.get(6)?,
            item_type: row.get(7)?,
            rank_type: row.get(8)?,
            time: row.get(9)?,
            lang: row.get(10)?,
            count: row.get(11)?,
        };
        let account = match accounts.entry((pull.game.clone(), pull.uid.clone())) {
            Entry::Occupied(known) => *known.get(),
            Entry::Vacant(new) => {
                // A pull without its account row: give it one instead of leaving it behind.
                let zone = Game::parse(&pull.game).map_or(8, |g| g.server_zone(&pull.uid));
                tx.execute(
                    "INSERT INTO accounts (game, uid, timezone) VALUES (?1, ?2, ?3)",
                    params![pull.game, pull.uid, zone],
                )?;
                *new.insert(tx.last_insert_rowid())
            }
        };
        if place.0 != account || place.1 != pull.time {
            settle(&mut second);
            place = (account, pull.time.clone(), 0);
        }
        let item = match Game::parse(&pull.game) {
            Some(game) => {
                let known = names.find(game, &pull.item_id, &pull.name, pull.rank_type);
                pull.rank_type = old_rank(game, pull.rank_type, known.map(|i| i.rarity));
                items.save(tx, &pull.game, &names.describe(game, &pull, false))?
            }
            None => items.save_raw(tx, &pull)?,
        };
        let from_paimon = is_paimon_row(&pull);
        let shared = shared_wish_type(&pull.game, &pull.gacha_type).to_owned();
        second.entry((shared, item)).or_default()[usize::from(!from_paimon)] += 1;
        insert.execute(params![
            account,
            pull.time,
            order_in_second(&pull.id, place.2),
            pull.id,
            pull.gacha_type,
            pull.gacha_id,
            item,
            pull.count
        ])?;
        place.2 += 1;
    }
    settle(&mut second);
    Ok(twice)
}

/// The rank on the 3, 4, 5 scale. Zenless rows were stored as they came: 2, 3, 4 from the game and most files, but
/// 3, 4, 5 from others. The catalog's rarity settles it for a known item; a 5 can only be the second scale.
fn old_rank(game: Game, stored: u8, rarity: Option<u8>) -> u8 {
    match (game, rarity) {
        (_, Some(rarity)) => rarity,
        (Game::Nap, None) if (2..=4).contains(&stored) => stored + 1,
        _ => stored,
    }
}

/// Whether an older version imported this row from a Paimon.moe file: it gave such pulls an id of its own making.
fn is_paimon_row(pull: &Pull) -> bool {
    if pull.game != Game::Hk4e.as_str() {
        return false;
    }
    let banner = match pull.gacha_type.as_str() {
        "100" => "beginners",
        "200" => "standard",
        "301" | "400" => "character-event",
        "302" => "weapon-event",
        "500" => "chronicled",
        _ => return false,
    };
    pull.id.starts_with("pmoe-") || {
        let first = paimon_stable_id(&pull.uid, banner, &pull.time, 0);
        pull.id.len() == first.len() && pull.id[..first.len() - 3] == first[..first.len() - 3]
    }
}
