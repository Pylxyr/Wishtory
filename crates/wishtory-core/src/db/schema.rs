//! The tables, and the upgrades that bring an older history to them.

use super::{
    coverage,
    items::{ItemTable, Trust},
    merge, older,
};
use crate::{
    clock,
    error::AppError,
    identity::{Item, Names, same_item},
    logging::Level,
    models::{Game, Pull, shared_wish_type},
    pull_id::{self, Owner},
};
use rusqlite::{
    Connection, Row, Statement, Transaction, params,
    types::{Value, ValueRef},
};
use std::collections::{HashMap, HashSet, hash_map::Entry};

/// `PRAGMA user_version` of the tables below.
pub const VERSION: u32 = 6;

// A pull is found by its place in time (the primary key, which is also how the table is laid out, so reading an
// account is one walk) or by its id (the index). Both name the account by a number: the game and UID are written once.
//
// `seq` orders the pulls of one second. `official` is 1 for a pull the game's own history server returned, and 2 when
// that list had every pull of the wish: such a pull can never be another official one, while a pull from a file, or one
// saved before version 6 (which did not record where a pull came from), may be the same pull as one that arrives later
// under another id.
//
// `guessed` is 1 for an item whose rank is only what a file said, until the catalog knows the item. `coverage` holds the
// stretches of time in which no pull is missing, in seconds on the server's clock.
//
// Nothing that can be worked out from the pulls is stored: pity, results and banners are computed when read.
//
// `upgrade_notice` holds at most one row, written with the upgrade that dropped second copies of pulls and removed
// when the person has read about it. `restored` holds at most one row too: the safety copy that was brought back last,
// and what the accounts looked like right after.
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
        rank INTEGER NOT NULL, guessed INTEGER NOT NULL, lang TEXT NOT NULL,
        UNIQUE (game, item_id, name, kind, rank, guessed, lang)) STRICT;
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
        PRIMARY KEY (account_id, wish_type)) STRICT, WITHOUT ROWID;
    CREATE TABLE coverage (
        account_id INTEGER NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
        wish_type TEXT NOT NULL, from_at INTEGER NOT NULL, to_at INTEGER NOT NULL,
        PRIMARY KEY (account_id, wish_type, from_at)) STRICT, WITHOUT ROWID;
    CREATE TABLE upgrade_notice (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        pulls_saved_twice INTEGER NOT NULL, safety_copy_id TEXT NOT NULL) STRICT;
    CREATE TABLE restored (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        safety_copy_id TEXT NOT NULL, state TEXT NOT NULL) STRICT;";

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
///
/// `safety_copy` is the copy made just before. When the upgrade drops second copies of pulls, a notice that names it
/// is saved with the result, so nobody finds pulls gone without being told.
pub fn upgrade(
    conn: &mut Connection,
    names: &Names,
    safety_copy: Option<&str>,
) -> Result<(), AppError> {
    if version(conn)? == VERSION {
        return Ok(());
    }
    let old = has_old_history(conn)?;
    let tx = conn.transaction()?;
    if old {
        let saved_twice = carry_over(&tx, names)?;
        if saved_twice > 0
            && let Some(safety_copy) = safety_copy
        {
            tx.execute(
                "INSERT INTO upgrade_notice (id, pulls_saved_twice, safety_copy_id) VALUES (1, ?1, ?2)",
                params![i64::try_from(saved_twice).unwrap_or(i64::MAX), safety_copy],
            )?;
        }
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

/// `column` when the old table has it, else nothing in its place.
fn or_null<'a>(columns: &HashSet<String>, column: &'a str) -> &'a str {
    if columns.contains(column) {
        column
    } else {
        "NULL"
    }
}

/// A text of an old row. Its columns could hold a value of any type, and one odd row must not keep the whole history
/// from opening.
fn text(row: &Row<'_>, at: usize) -> rusqlite::Result<String> {
    Ok(match row.get_ref(at)? {
        ValueRef::Null => String::new(),
        ValueRef::Text(text) | ValueRef::Blob(text) => String::from_utf8_lossy(text).into_owned(),
        ValueRef::Integer(number) => number.to_string(),
        ValueRef::Real(number) => number.to_string(),
    })
}

/// A whole number of an old row, when it is one and fits.
fn number<T: TryFrom<i64>>(row: &Row<'_>, at: usize) -> rusqlite::Result<Option<T>> {
    let number = match row.get(at)? {
        Value::Integer(number) => Some(number),
        Value::Text(text) => text.trim().parse().ok(),
        Value::Real(_) | Value::Null | Value::Blob(_) => None,
    };
    Ok(number.and_then(|number| T::try_from(number).ok()))
}

type Accounts = HashMap<(String, String), i64>;

/// Copies every pull of an older history into the new tables, in its old order, and fills in the item ids the
/// catalog can tell.
///
/// Older versions compared names, so a Paimon.moe file in English and a game in any other language stored every pull
/// twice. `older.rs` tells which rows those are, and they are settled here: a refresh could only do it for the year the
/// game still keeps. Returns how many rows were such second copies.
fn carry_over(tx: &Transaction, names: &Names) -> Result<usize, AppError> {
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

    let mut accounts = Accounts::new();
    if !account_columns.is_empty() {
        let mut query = tx.prepare(&format!(
            "SELECT game, uid, {}, {} FROM old_accounts ORDER BY game, uid",
            or_null(&account_columns, "timezone"),
            or_null(&account_columns, "nickname"),
        ))?;
        let mut rows = query.query([])?;
        while let Some(row) = rows.next()? {
            let account = add_account(
                tx,
                &mut accounts,
                (text(row, 0)?, text(row, 1)?),
                number(row, 2)?,
            )?;
            tx.execute(
                "UPDATE accounts SET nickname = ?2 WHERE id = ?1",
                params![account, text(row, 3)?],
            )?;
        }
    }
    let mut copies = 0;
    if !pull_columns.is_empty() {
        copies = carry_pulls(tx, names, &pull_columns, &mut accounts)?;
        if copies > 0 {
            wlog!(
                Level::Info,
                "{copies} pull(s) were saved twice, as two sources had them. Each is kept once; the history as it was is in the safety copy."
            );
        }
        tx.execute_batch("DROP TABLE old_pulls;")?;
    }
    if !account_columns.is_empty() {
        tx.execute_batch("DROP TABLE old_accounts;")?;
    }
    for ((game, _), account) in accounts {
        if let Some(game) = Game::parse(&game) {
            coverage::add_upgraded(tx, account, game)?;
        }
    }
    Ok(copies)
}

/// The number of an account, which is added when it is new.
fn add_account(
    tx: &Transaction,
    accounts: &mut Accounts,
    account: (String, String),
    zone: Option<i32>,
) -> Result<i64, AppError> {
    Ok(match accounts.entry(account) {
        Entry::Occupied(known) => *known.get(),
        Entry::Vacant(new) => {
            let (game, uid) = new.key();
            let zone = zone
                .filter(|zone| clock::ZONES.contains(zone))
                .unwrap_or_else(|| Game::parse(game).map_or(8, |g| g.server_zone(uid)));
            tx.execute(
                "INSERT INTO accounts (game, uid, timezone) VALUES (?1, ?2, ?3)",
                params![game, uid, zone],
            )?;
            *new.insert(tx.last_insert_rowid())
        }
    })
}

fn carry_pulls(
    tx: &Transaction,
    names: &Names,
    columns: &HashSet<String>,
    accounts: &mut Accounts,
) -> Result<usize, AppError> {
    let optional = |column| or_null(columns, column);
    let mut query = tx.prepare(&format!(
        "SELECT id, game, uid, gacha_type, {}, {}, {}, {}, rank_type, time, {}, {}
         FROM old_pulls ORDER BY game, uid, time",
        optional("gacha_id"),
        optional("item_id"),
        optional("name"),
        optional("item_type"),
        optional("lang"),
        optional("count"),
    ))?;
    let mut items = ItemTable::load(tx)?;
    let mut rows = query.query([])?;
    let mut of_account: Vec<OldRow> = Vec::new();
    let mut copies = 0usize;
    while let Some(row) = rows.next()? {
        let mut pull = Pull {
            id: text(row, 0)?,
            game: text(row, 1)?,
            uid: text(row, 2)?,
            gacha_type: text(row, 3)?,
            gacha_id: text(row, 4)?,
            item_id: text(row, 5)?,
            name: text(row, 6)?,
            item_type: text(row, 7)?,
            rank_type: number(row, 8)?.unwrap_or(0),
            time: text(row, 9)?,
            lang: text(row, 10)?,
            count: number(row, 11)?.unwrap_or(1),
        };
        if of_account
            .first()
            .is_some_and(|first| (&first.pull.game, &first.pull.uid) != (&pull.game, &pull.uid))
        {
            copies += save_account(tx, accounts, std::mem::take(&mut of_account))?;
        }
        let spelled = older::Spelled::of(&pull, pull.rank_type);
        let mut is_certain = true;
        let (item, row) = if let Some(game) = Game::parse(&pull.game) {
            pull.rank_type = old_rank(game, pull.rank_type);
            is_certain = older::check_the_number(names, game, &mut pull);
            let item = names.describe(game, &pull, false);
            let row = items.save(tx, &pull.game, &item)?;
            (item, row)
        } else {
            items.save_raw(tx, &pull)?
        };
        of_account.push(OldRow {
            pull,
            spelled,
            item,
            is_certain,
            row,
        });
    }
    Ok(copies + save_account(tx, accounts, of_account)?)
}

struct OldRow {
    pull: Pull,
    spelled: older::Spelled,
    item: Item,
    is_certain: bool,
    /// The number of the item.
    row: i64,
}

/// Saves the old rows of one account, which are in the order of their times. Returns how many were second copies.
fn save_account(
    tx: &Transaction,
    accounts: &mut Accounts,
    mut rows: Vec<OldRow>,
) -> Result<usize, AppError> {
    let Some(first) = rows.first() else {
        return Ok(0);
    };
    let (code, uid) = (first.pull.game.clone(), first.pull.uid.clone());
    // Pulls without their account row get one instead of being left behind.
    let account = add_account(tx, accounts, (code.clone(), uid.clone()), None)?;
    let mut insert = tx.prepare(
        "INSERT INTO pulls (account_id, time, seq, id, wish_type, gacha_id, item, official, count)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8)
         ON CONFLICT DO NOTHING",
    )?;
    let Some(game) = Game::parse(&code) else {
        for (at, row) in rows.iter().enumerate() {
            let place = row.pull.id.parse();
            let place = place.unwrap_or_else(|_| i64::try_from(at).unwrap_or(0) - 1_000_000);
            write(&mut insert, account, place, &row.pull.id, row)?;
        }
        return Ok(0);
    };
    let owner = Owner {
        game,
        uid: &uid,
        zone: settle_the_clock(tx, account, game, &uid, &mut rows)?,
    };
    rows.sort_by(|a, b| {
        let in_second = || pull_id::order(&a.pull.id).cmp(&pull_id::order(&b.pull.id));
        a.pull.time.cmp(&b.pull.time).then_with(in_second)
    });
    let were_joined = version(tx)? >= FIRST_THAT_JOINED;
    let mut left_out = 0;
    for second in rows.chunk_by(|a, b| a.pull.time == b.pull.time) {
        left_out += save_second(&mut insert, account, owner, second, were_joined)?;
    }
    Ok(left_out)
}

/// The data version from which on rows were compared when they were saved; see `older.rs`.
const FIRST_THAT_JOINED: u32 = 2;

/// Older versions took over the clock the newest file stated and left every time as its source had it. The ids of the
/// game know the hour of their pull: the account is on the server's clock when more of them are right there, and a pull
/// that is right on another one is moved. Returns the clock.
fn settle_the_clock(
    tx: &Transaction,
    account: i64,
    game: Game,
    uid: &str,
    rows: &mut [OldRow],
) -> Result<i32, AppError> {
    let stated: i32 = tx.query_row(
        "SELECT timezone FROM accounts WHERE id = ?1",
        [account],
        |r| r.get(0),
    )?;
    let of_the_server = game.server_zone(uid);
    let clocks = [stated, of_the_server, OF_MANY_TOOLS];
    if clocks.iter().all(|clock| *clock == stated) {
        return Ok(stated);
    }
    let right_on = |zone| {
        let owner = Owner { game, uid, zone };
        let is_right = |row: &&OldRow| owner.is_of_the_hour(&row.pull.id, &row.pull.time);
        rows.iter().filter(is_right).count()
    };
    let zone = if right_on(of_the_server) > right_on(stated) {
        tx.execute(
            "UPDATE accounts SET timezone = ?2 WHERE id = ?1",
            params![account, of_the_server],
        )?;
        of_the_server
    } else {
        stated
    };
    // Without one that is right here, nothing shows how the ids of this account begin.
    if right_on(zone) == 0 {
        return Ok(zone);
    }
    let owner = Owner { game, uid, zone };
    for other in clocks.into_iter().filter(|other| *other != zone) {
        let pulls: Vec<_> = rows
            .iter()
            .map(|row| {
                (
                    row.pull.id.as_str(),
                    row.pull.gacha_type.as_str(),
                    row.pull.time.as_str(),
                )
            })
            .collect();
        let on_the_other = merge::are_on_the_other_clock(owner, other, &pulls);
        let by = i64::from(zone - other) * 3_600;
        for (row, moves) in rows.iter_mut().zip(on_the_other) {
            if moves == Some(true)
                && let Some(at) = clock::parse(&row.pull.time)
            {
                let pull = &mut row.pull;
                let time = clock::format(at + by);
                pull.id = pull_id::moved(&pull.id, owner, &pull.gacha_type, &pull.time, &time);
                pull.time = time;
            }
        }
        rows.sort_by(|a, b| a.pull.time.cmp(&b.pull.time));
    }
    Ok(zone)
}

/// The clock of the servers in China. Some tools write every time on it, whatever server the account is on.
const OF_MANY_TOOLS: i32 = 8;

/// Writes the rows of one second, which are in the order of their ids, and leaves out those that are the pull of
/// another row once more. Returns how many.
///
/// Ids that are no numbers, such as the `pmoe-` ones of the first versions, become the ones Wishtory makes now.
fn save_second(
    insert: &mut Statement<'_>,
    account: i64,
    owner: Owner<'_>,
    rows: &[OldRow],
    were_joined: bool,
) -> Result<usize, AppError> {
    let game = owner.game;
    let is_own = |p: &Pull| pull_id::is_own(&p.id, game, owner.uid, &p.gacha_type, &p.time);
    let is_copy: Vec<bool> = if were_joined {
        let rows: Vec<_> = rows
            .iter()
            .map(|row| older::OldRow {
                id: &row.pull.id,
                wish_type: &row.pull.gacha_type,
                spelled: &row.spelled,
                item: &row.item,
                is_certain: row.is_certain,
                trust: Trust::of(&row.pull.id, &row.pull.gacha_type, &row.pull.time, owner),
            })
            .collect();
        let copies = older::second_copies(game, &rows);
        copies.iter().map(Option::is_some).collect()
    } else {
        let own: Vec<bool> = rows.iter().map(|row| is_own(&row.pull)).collect();
        copies_of_the_first_versions(game, rows, &own)
    };
    let mut next: HashMap<&str, usize> = HashMap::new();
    for (row, _) in rows.iter().zip(&is_copy).filter(|(_, is_copy)| !**is_copy) {
        let pull = &row.pull;
        if pull_id::is_usable(&pull.id)
            && !is_own(pull)
            && write(insert, account, pull_id::place(&pull.id), &pull.id, row)?
        {
            continue;
        }
        // Counted per pool, because the ids are. A number that is taken belongs to a row that was read with
        // another type of value in its time, and the next one is free.
        let next = next
            .entry(shared_wish_type(game.as_str(), &pull.gacha_type))
            .or_default();
        let written = (*next..pull_id::MOST_IN_A_SECOND).find_map(|place| {
            let id = pull_id::own(game, owner.uid, &pull.gacha_type, &pull.time, place);
            match write(insert, account, pull_id::place(&id), &id, row) {
                Ok(true) => Some(Ok(place)),
                Ok(false) => None,
                Err(e) => Some(Err(e)),
            }
        });
        match written {
            Some(place) => *next = place? + 1,
            // More than a thousand in one second: the old id is as good as any.
            None => {
                write(insert, account, i64::MAX, &pull.id, row)?;
            }
        }
    }
    Ok(is_copy.iter().filter(|is_copy| **is_copy).count())
}

/// The first versions compared nothing: they saved a Paimon.moe file beside the game's list, and every pull of both is
/// there twice. One row of the file goes for every other row that is the same item of the same wish and second. `own`
/// tells which rows are from such a file.
fn copies_of_the_first_versions(game: Game, rows: &[OldRow], own: &[bool]) -> Vec<bool> {
    let wish = |row: &OldRow| shared_wish_type(game.as_str(), &row.pull.gacha_type).to_owned();
    let mut used = vec![false; rows.len()];
    rows.iter()
        .zip(own)
        .map(|(row, is_own)| {
            let other = rows.iter().enumerate().position(|(at, other)| {
                *is_own
                    && !own[at]
                    && !used[at]
                    && wish(other) == wish(row)
                    && same_item(&other.item, &row.item)
            });
            if let Some(at) = other {
                used[at] = true;
            }
            other.is_some()
        })
        .collect()
}

/// Returns whether the row was written; it is not when its id is taken.
fn write(
    insert: &mut Statement<'_>,
    account: i64,
    place: i64,
    id: &str,
    row: &OldRow,
) -> Result<bool, AppError> {
    let pull = &row.pull;
    Ok(insert.execute(params![
        account,
        pull.time,
        place,
        id,
        pull.gacha_type,
        pull.gacha_id,
        row.row,
        pull.count
    ])? > 0)
}

/// The rank on the 3, 4, 5 scale, for an item the catalog does not know; it settles the others. Zenless rows were
/// stored as they came: 2, 3, 4 from the game and most files, but 3, 4, 5 from others, and a 5 can only be the second
/// scale. A rank that is none counts as the lowest until the catalog knows the item.
fn old_rank(game: Game, stored: u8) -> u8 {
    match game {
        Game::Nap if (2..=4).contains(&stored) => stored + 1,
        _ if (3..=5).contains(&stored) => stored,
        _ => 3,
    }
}
