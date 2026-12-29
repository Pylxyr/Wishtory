//! The tables, and the upgrades that bring an older history to them.

use super::{
    coverage,
    items::{self, ItemTable},
    older::{self, Copies, Joined, OldRow},
    safety,
    stored::Source,
};
use crate::{
    banners::in_their_time,
    catalog::BannerSet,
    clock,
    error::AppError,
    identity::{Names, RankFrom},
    logging::Level,
    models::{Game, Pull, shared_wish_type},
    pull_id::{self, OF_MANY_TOOLS, Owner, Place},
};
use rusqlite::{
    Connection, Row, Statement, Transaction, params,
    types::{Value, ValueRef},
};
use std::{
    collections::{BTreeSet, HashMap, HashSet, hash_map::Entry},
    sync::LazyLock,
};

/// To see on which clock an account is. A newer banner shows nothing here; a refresh or the next file can show it later.
static BANNERS: LazyLock<BannerSet> = LazyLock::new(BannerSet::bundled);

/// `PRAGMA user_version` of the tables below.
///
/// [`made_by`] knows a file by the words of its tables. Whoever changes a word of [`TABLES`] after a release raises this
/// number and lets `made_by` know the tables of the one before, or its safety copies are refused.
pub const VERSION: u32 = 6;

// A pull is found by its place in time (the primary key, which is also how the table is laid out, so reading an
// account is one walk) or by its id (the index). Both name the account by a number: the game and UID are written once.
//
// `seq` is the place of a pull among those of its second and pool, from 0. `source` says who knows the pull, see `Source`.
// What the game's own server returned can never be another record of the game, while a pull from a file, or one saved
// before version 6 (which did not keep where a pull came from), may be the same pull as one that arrives later under
// another id.
//
// `rank_from` says who knew the rarity of an item, see `RankFrom`; the catalog replaces the word of any other than the
// game. `coverage` holds the stretches of time in which no pull is missing, in seconds on the server's clock. `answers`
// holds what the person says about the times between them, see `Missing`; no `from_at` means everything before.
//
// Nothing that can be worked out from the pulls is stored: pity, results and banners are computed when read.
//
// `upgrade_notice` holds at most one row, written with the upgrade that dropped second copies of pulls, or found some it
// could not be sure of, and removed when the person has read about it. `last_steps` holds the safety copy that was brought
// back last and the one made before the last import, each with what the accounts looked like right after: as long as they
// still do, nothing has been saved since.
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
        rank INTEGER NOT NULL, rank_from INTEGER NOT NULL, lang TEXT NOT NULL,
        UNIQUE (game, item_id, name, kind, rank, rank_from, lang)) STRICT;
    CREATE TABLE pulls (
        account_id INTEGER NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
        time TEXT NOT NULL, seq INTEGER NOT NULL, id TEXT NOT NULL,
        wish_type TEXT NOT NULL, gacha_id TEXT NOT NULL,
        item INTEGER NOT NULL REFERENCES items (id),
        source INTEGER NOT NULL, count INTEGER NOT NULL, maybe_twice INTEGER NOT NULL,
        is_proven INTEGER NOT NULL DEFAULT 0, channel_is_known INTEGER NOT NULL DEFAULT 0,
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
    CREATE TABLE answers (
        account_id INTEGER NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
        from_at INTEGER, to_at INTEGER NOT NULL, missing INTEGER NOT NULL, moments INTEGER NOT NULL) STRICT;
    CREATE TABLE upgrade_notice (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        pulls_saved_twice INTEGER NOT NULL, pulls_maybe_twice INTEGER NOT NULL,
        pulls_brought_back INTEGER NOT NULL, pulls_without_rarity INTEGER NOT NULL,
        safety_copy_id TEXT NOT NULL) STRICT;
    CREATE TABLE last_steps (
        step TEXT PRIMARY KEY,
        safety_copy_id TEXT NOT NULL, state TEXT NOT NULL, added INTEGER NOT NULL) STRICT, WITHOUT ROWID;";

pub fn version(conn: &Connection) -> rusqlite::Result<u32> {
    conn.query_row("PRAGMA user_version", [], |row| row.get(0))
}

/// The tables of versions 0 to 5. The first of them had only two.
const OLD_TABLES: [&str; 4] = ["accounts", "pulls", "pull_banners", "derived_state"];

/// Who made the tables of a file, and everything else in it that is not a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MadeBy {
    /// A version up to this one.
    Wishtory,
    /// A version after this one, which does not know what belongs to it.
    Newer,
    /// Somebody else, at least one part of it. Or it is no history at all.
    Other,
}

/// One part of a file that is not a row: its type, its name, the table it belongs to and the SQL that makes it.
type Part = (String, String, String, String);

/// Every part but the counts that `ANALYZE` leaves, which any program may add and `SQLite` only plans with.
fn parts(conn: &Connection) -> rusqlite::Result<BTreeSet<Part>> {
    let mut query =
        conn.prepare("SELECT type, name, tbl_name, IFNULL(sql, '') FROM sqlite_schema")?;
    let parts = query.query_map([], |row| {
        let sql: String = row.get(3)?;
        // Only how it is written may differ.
        let sql = sql.split_whitespace().collect::<Vec<_>>().join(" ");
        Ok((row.get(0)?, row.get(1)?, row.get(2)?, sql))
    })?;
    parts
        .filter(|part| {
            let is_count = |(_, _, _, sql): &Part| sql.starts_with("CREATE TABLE sqlite_stat");
            !part.as_ref().is_ok_and(is_count)
        })
        .collect()
}

/// Whether versions 0 to 5 made this part. `SQLite` goes by the SQL of a part and not by its type, so both must fit. The
/// tables are only read and then stay behind, and with them their indexes, so an index too many does not matter.
fn is_old((kind, name, table, sql): &Part) -> bool {
    let is_known = |name: &String| OLD_TABLES.contains(&name.as_str());
    match kind.as_str() {
        "table" => is_known(name) && sql.starts_with("CREATE TABLE "),
        // The one of a primary key has no SQL.
        "index" => {
            is_known(table)
                && (sql.is_empty()
                    || sql.starts_with("CREATE INDEX ")
                    || sql.starts_with("CREATE UNIQUE INDEX "))
        }
        _ => false,
    }
}

/// Tells who made a file. This reads the list of its parts and none of them, so it comes before any other read of a
/// file from outside. One of this version takes the place of the history as it is and must have the very same parts.
pub fn made_by(conn: &Connection) -> rusqlite::Result<MadeBy> {
    let parts = parts(conn)?;
    let is_ours = match version(conn)? {
        VERSION => {
            let present = Connection::open_in_memory()?;
            present.execute_batch(TABLES)?;
            parts == self::parts(&present)?
        }
        newer if newer > VERSION => return Ok(MadeBy::Newer),
        _ => {
            // The upgrade can supply a missing account, but needs the key of
            // each account that is present and these six fields of every pull.
            if !parts.iter().all(is_old) {
                return Ok(MadeBy::Other);
            }
            let pulls = columns(conn, "pulls")?;
            let accounts = columns(conn, "accounts")?;
            ["id", "game", "uid", "gacha_type", "rank_type", "time"]
                .iter()
                .all(|field| pulls.contains(*field))
                && (!parts.iter().any(|(_, name, ..)| name == "accounts")
                    || (accounts.contains("game") && accounts.contains("uid")))
        }
    };
    Ok(if is_ours {
        MadeBy::Wishtory
    } else {
        MadeBy::Other
    })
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
/// `safety_copy` is the copy made just before. When the upgrade drops second copies of pulls, or keeps some that it is not
/// sure of, a notice that names it is saved with the result, so nobody finds pulls gone or doubled without being told.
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
        let found = carry_over(&tx, names)?;
        let without_rarity = items::without_rarity(&tx, None)?;
        let without_rarity: usize = without_rarity.iter().map(|(_, pulls)| pulls).sum();
        if (found != Copies::default() || without_rarity > 0)
            && let Some(safety_copy) = safety_copy
        {
            let counts = [
                found.dropped,
                found.kept,
                found.brought_back,
                without_rarity,
            ]
            .map(|count| i64::try_from(count).unwrap_or(i64::MAX));
            safety::write_notice(&tx, counts, safety_copy)?;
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

fn columns(tx: &Connection, table: &str) -> rusqlite::Result<HashSet<String>> {
    let mut query = tx.prepare("SELECT name FROM pragma_table_info(?1)")?;
    let names = query.query_map([table], |row| row.get(0))?;
    names.collect()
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
/// game still keeps.
fn carry_over(tx: &Transaction, names: &Names) -> Result<Copies, AppError> {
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
    let mut copies = Copies::default();
    if !pull_columns.is_empty() {
        copies = carry_pulls(tx, names, &pull_columns, &mut accounts)?;
        if copies != Copies::default() {
            wlog!(
                Level::Info,
                "{} pull(s) were saved twice, as two sources had them. Each is kept once; the history as it was is in the safety copy. {} more may be there twice. {} that an older version had left out are there again.",
                copies.dropped,
                copies.kept,
                copies.brought_back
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
) -> Result<Copies, AppError> {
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
    let mut copies = Copies::default();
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
            let rows = std::mem::take(&mut of_account);
            copies += save_account(tx, accounts, &mut items, rows)?;
        }
        let spelled = older::Spelled::of(&pull, pull.rank_type);
        let mut checked = older::Checked::certain();
        // A game this version does not know keeps what it has; see `save_account`.
        let game = Game::parse(&pull.game).unwrap_or(Game::Hk4e);
        if Game::parse(&pull.game).is_some() {
            pull.rank_type = old_rank(game, pull.rank_type).unwrap_or(0);
            checked = older::check_the_number(names, game, &mut pull);
        }
        of_account.push(OldRow {
            item: names.describe(game, &pull, RankFrom::File),
            pull,
            spelled,
            checked,
            has_its_id: false,
            maybe_twice: false,
        });
    }
    copies += save_account(tx, accounts, &mut items, of_account)?;
    Ok(copies)
}

/// Saves the pulls of one account, each once as far as that can be told.
fn save_account(
    tx: &Transaction,
    accounts: &mut Accounts,
    items: &mut ItemTable,
    rows: Vec<OldRow>,
) -> Result<Copies, AppError> {
    let Some(first) = rows.first() else {
        return Ok(Copies::default());
    };
    let (code, uid) = (first.pull.game.clone(), first.pull.uid.clone());
    // Pulls without their account row get one instead of being left behind.
    let account = add_account(tx, accounts, (code.clone(), uid.clone()), None)?;
    let mut insert = tx.prepare(
        "INSERT INTO pulls (account_id, time, seq, id, wish_type, gacha_id, item, source, count, maybe_twice)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
         ON CONFLICT DO NOTHING",
    )?;
    let Some(game) = Game::parse(&code) else {
        for (at, row) in rows.iter().enumerate() {
            let place = row.pull.id.parse();
            let place = place.unwrap_or_else(|_| i64::try_from(at).unwrap_or(0) - 1_000_000);
            let (_, item) = items.save_raw(tx, &row.pull)?;
            write(&mut insert, (account, item), place, &row.pull.id, row)?;
        }
        return Ok(Copies::default());
    };
    let stated: i32 = tx.query_row(
        "SELECT timezone FROM accounts WHERE id = ?1",
        [account],
        |r| r.get(0),
    )?;
    let owner = Owner {
        game,
        uid: &uid,
        zone: the_clock_of(game, &uid, stated, &rows),
    };
    if owner.zone != stated {
        tx.execute(
            "UPDATE accounts SET timezone = ?2 WHERE id = ?1",
            params![account, owner.zone],
        )?;
    }
    let joined = if version(tx)? >= FIRST_THAT_JOINED {
        Joined::WhatIsSpelledAlike
    } else {
        Joined::Nothing
    };
    let clocks = [stated, game.server_zone(&uid), OF_MANY_TOOLS];
    let (rows, copies) = older::settle(owner, &clocks, rows, joined);
    let is_one_second = |a: &OldRow, b: &OldRow| {
        let pool = |row: &OldRow| shared_wish_type(&code, &row.pull.gacha_type).to_owned();
        a.pull.time == b.pull.time && pool(a) == pool(b)
    };
    for second in rows.chunk_by(is_one_second) {
        for (place, row) in second.iter().enumerate() {
            let item = items.save(tx, &code, &row.item)?;
            let seq = i64::try_from(place).unwrap_or(i64::MAX);
            if write(&mut insert, (account, item), seq, &row.pull.id, row)? {
                continue;
            }
            // The id belongs to a pull of another second. A number of Wishtory that is free says where this one goes.
            for at in place.. {
                let place = Place { at, is_sure: false };
                let pull = &row.pull;
                let id = pull_id::own_at(game, &uid, &pull.gacha_type, &pull.time, place);
                if write(&mut insert, (account, item), seq, &id, row)? {
                    break;
                }
            }
        }
    }
    Ok(copies)
}

/// The data version from which on rows were compared when they were saved; see `older.rs`.
const FIRST_THAT_JOINED: u32 = 2;

/// Older versions took over the clock the newest file stated and left every time as its source had it. The ids of the
/// game know the hour of their pull: the account is on the server's clock when more of them are right there. Where they
/// say nothing, the banners do: a limited 5★ was made while its banner was open.
fn the_clock_of(game: Game, uid: &str, stated: i32, rows: &[OldRow]) -> i32 {
    let of_the_server = game.server_zone(uid);
    let right_on = |zone| {
        let owner = Owner { game, uid, zone };
        let is_right = |row: &&OldRow| owner.is_of_the_hour(&row.pull.id, &row.pull.time);
        let with_ids = rows.iter().filter(is_right).count();
        let pulls = rows.iter().map(|row| (&row.pull, &row.item));
        (
            with_ids,
            in_their_time(&BANNERS, owner, of_the_server, pulls),
        )
    };
    if of_the_server != stated && right_on(of_the_server) > right_on(stated) {
        of_the_server
    } else {
        stated
    }
}

/// Returns whether the row was written; it is not when its id is taken.
fn write(
    insert: &mut Statement<'_>,
    (account, item): (i64, i64),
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
        item,
        if row.has_its_id && row.pull.id == id {
            Source::WholeId
        } else {
            Source::File
        } as i64,
        pull.count,
        row.maybe_twice
    ])? > 0)
}

/// The rank on the 3, 4, 5 scale, for an item the catalog does not know; it settles the others. Zenless rows were
/// stored as they came: 2, 3, 4 from the game and most files, but 3, 4, 5 from others, and a 5 can only be the second
/// scale. `None` when it is no rank.
fn old_rank(game: Game, stored: u8) -> Option<u8> {
    match game {
        Game::Nap if (2..=4).contains(&stored) => Some(stored + 1),
        _ => (3..=5).contains(&stored).then_some(stored),
    }
}
