//! Files somebody else had a hand in. A safety copy is a database, and one can hold more than tables: what no version
//! of Wishtory made is refused with nothing changed, and what every version made comes back.

use super::{
    safety_copies::{copy_file, save},
    *,
};
use crate::db::way_back;
use rusqlite::config::DbConfig;

const ID: &str = "wishtory-20990101T000000Z-upgrade";

/// The tables of the first version, and what the next ones added. `OLD_TABLES` are those of 0.7 and 0.8.
const FIRST_TABLES: &str = "
    CREATE TABLE IF NOT EXISTS accounts (
        game TEXT NOT NULL, uid TEXT NOT NULL, nickname TEXT NOT NULL DEFAULT '',
        timezone INTEGER NOT NULL DEFAULT 8, PRIMARY KEY (game, uid));
    CREATE TABLE IF NOT EXISTS pulls (
        id TEXT NOT NULL, game TEXT NOT NULL, uid TEXT NOT NULL, gacha_type TEXT NOT NULL,
        gacha_id TEXT NOT NULL DEFAULT '', item_id TEXT NOT NULL DEFAULT '', name TEXT NOT NULL DEFAULT '',
        item_type TEXT NOT NULL DEFAULT '', rank_type INTEGER NOT NULL, time TEXT NOT NULL,
        lang TEXT NOT NULL DEFAULT '', count INTEGER NOT NULL DEFAULT 1,
        PRIMARY KEY (game, uid, id));
    CREATE INDEX IF NOT EXISTS idx_pulls_acc ON pulls (game, uid, gacha_type);";
const BANNERS: &str = "
    CREATE TABLE IF NOT EXISTS pull_banners (
        game TEXT NOT NULL, uid TEXT NOT NULL, pull_id TEXT NOT NULL, banner_id TEXT NOT NULL,
        PRIMARY KEY (game, uid, pull_id));";
const BY_TIME: &str = "CREATE INDEX IF NOT EXISTS idx_pulls_time ON pulls (game, uid, time);";

const TWO_PULLS: &str = "
    INSERT INTO accounts VALUES ('hk4e', '600000001', 'Mine', 1);
    INSERT INTO pulls (id, game, uid, gacha_type, name, item_type, rank_type, time, lang) VALUES
        ('1700000000000000001', 'hk4e', '600000001', '301', 'Jean', 'Character', 5, '2023-11-14 22:13:20', 'en-us'),
        ('1700000000000000002', 'hk4e', '600000001', '301', 'Slingshot', 'Weapon', 3, '2023-11-14 22:13:21', 'en-us');";

/// A history with three pulls, and a copy under [`ID`] that this SQL made.
fn beside_a_history(name: &str, sql: &str) -> (Folder, Db) {
    let folder = Folder::new(name);
    let db = folder.open();
    save(&db, 0, 3);
    let backups = folder.0.join("backups");
    std::fs::create_dir_all(&backups).unwrap();
    let copy = Connection::open(backups.join(format!("{ID}.db"))).unwrap();
    copy.execute_batch(sql).unwrap();
    (folder, db)
}

/// Every row of every table.
pub fn everything(db: &Db) -> Vec<String> {
    let conn = db.conn();
    let mut tables = conn
        .prepare("SELECT name FROM sqlite_schema WHERE type = 'table' ORDER BY name")
        .unwrap();
    let tables: Vec<String> = tables
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let mut all = Vec::new();
    for table in tables {
        let mut rows = conn.prepare(&format!("SELECT * FROM {table}")).unwrap();
        let columns = rows.column_count();
        let mut rows = rows.query([]).unwrap();
        while let Some(row) = rows.next().unwrap() {
            let row: Vec<_> = (0..columns).map(|at| row.get_ref(at).unwrap()).collect();
            all.push(format!("{table} {row:?}"));
        }
    }
    all
}

#[test]
fn a_copy_with_a_part_wishtory_never_made_is_refused() {
    // The present tables, as SQL.
    let present: String = {
        let conn = Folder::new("foreign-tables").open();
        let conn = conn.conn();
        let mut made = conn
            .prepare("SELECT sql || ';' FROM sqlite_schema WHERE sql NOT NULL AND name NOT LIKE 'sqlite%'")
            .unwrap();
        made.query_map([], |r| r.get::<_, String>(0))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    };
    let present = present + "PRAGMA user_version = 6;";
    let old = format!("{OLD_TABLES}{TWO_PULLS}PRAGMA user_version = 5;");
    let endless =
        "WITH RECURSIVE n (x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM n) SELECT x AS id FROM n";
    let hidden = |sql: &str| {
        // A row of the list of tables that says it is an index, and is something else.
        format!(
            "PRAGMA writable_schema = ON; INSERT INTO sqlite_schema VALUES ('index', 'idx_pulls_acc_2', 'pulls', 0, '{sql}');"
        )
    };
    let both = [
        "CREATE TRIGGER t AFTER INSERT ON accounts BEGIN DELETE FROM pulls; END;".to_owned(),
        "CREATE VIEW v AS SELECT 1;".to_owned(),
        "CREATE TABLE more (a);".to_owned(),
        "CREATE VIRTUAL TABLE words USING fts5 (a);".to_owned(),
        format!("DROP TABLE pulls; CREATE VIEW pulls AS {endless};"),
        "DROP TABLE pulls; CREATE VIRTUAL TABLE pulls USING fts5 (id);".to_owned(),
        "DROP TABLE pulls;".to_owned(),
        hidden("CREATE VIEW v AS SELECT 1"),
    ];
    // The present tables take the place of the history as they are, so nothing about them may differ.
    let only_present = [
        "CREATE UNIQUE INDEX one ON pulls (wish_type);",
        "CREATE INDEX slow ON pulls (hex(time));",
        "ALTER TABLE accounts ADD COLUMN more TEXT;",
        "DROP TABLE answers;",
        "DROP TABLE sync_marks; CREATE TABLE sync_marks (account_id, wish_type, complete_to CHECK (0));",
    ];
    let changed = both
        .iter()
        .flat_map(|change| [format!("{old}{change}"), format!("{present}{change}")])
        .chain(only_present.map(|change| format!("{present}{change}")))
        .chain([String::new()]);
    for sql in changed {
        let what = sql.chars().rev().take(90).collect::<Vec<_>>();
        let what: String = what.into_iter().rev().collect();
        let (folder, db) = beside_a_history("foreign", &sql);
        let before = everything(&db);
        let copies = db.list_safety_copies();
        assert_eq!(
            (copies[0].id.as_str(), copies[0].pulls),
            (ID, None),
            "{what}"
        );
        let error = db.restore_safety_copy(ID).unwrap_err().to_string();
        assert!(error.contains("Nothing was changed"), "{what}: {error}");
        assert_eq!(everything(&db), before, "{what}");
        way_back::write_new(&folder.file(), ID).unwrap_err();
        save(&db, 3, 1);
    }
}

#[test]
fn the_copies_of_all_versions_come_back() {
    let made = [
        ("0.0.1", FIRST_TABLES.to_owned(), 0),
        ("0.0.2", format!("{FIRST_TABLES}{BANNERS}"), 5),
        ("0.1.0", format!("{FIRST_TABLES}{BY_TIME}{BANNERS}"), 5),
        ("0.8.1", OLD_TABLES.to_owned(), 5),
        // Looked at with another program, which counted the rows for itself.
        ("counted", format!("{OLD_TABLES}ANALYZE;"), 5),
    ];
    for (name, tables, version) in made {
        let sql = format!("{tables}{TWO_PULLS}ANALYZE; PRAGMA user_version = {version};");
        for journal in ["DELETE", "WAL"] {
            let sql = format!("PRAGMA journal_mode = {journal};{sql}");
            let (_folder, db) = beside_a_history("versions", &sql);
            assert_eq!(db.list_safety_copies()[0].pulls, Some(2), "{name}");
            db.restore_safety_copy(ID).unwrap();
            assert_eq!(ids(&db, "hk4e", "600000001").len(), 2, "{name} {journal}");
            save(&db, 0, 1);
        }
    }
    // And one of this version, with the same counts beside its tables.
    let folder = Folder::new("versions-now");
    let db = folder.open();
    save(&db, 0, 3);
    db.clear_all_history().unwrap();
    let copy = db.list_safety_copies().remove(0);
    let conn = Connection::open(copy_file(&folder, &copy)).unwrap();
    conn.execute_batch("ANALYZE;").unwrap();
    drop(conn);
    db.restore_safety_copy(&copy.id).unwrap();
    assert_eq!(ids(&db, "hk4e", "1").len(), 3);
}

#[test]
fn nothing_in_the_history_itself_runs() {
    let folder = Folder::new("runs");
    save(&folder.open(), 0, 3);
    Connection::open(folder.file())
        .unwrap()
        .execute_batch("CREATE TRIGGER t AFTER INSERT ON pulls BEGIN DELETE FROM pulls; END;")
        .unwrap();
    let db = folder.open();
    save(&db, 3, 1);
    assert_eq!(ids(&db, "hk4e", "1").len(), 4);
    // What the app itself needs of the same machinery still works.
    db.delete_account(Game::Hk4e, "1").unwrap();
    let left: i64 = db
        .conn()
        .query_row("SELECT COUNT(*) FROM pulls", [], |r| r.get(0))
        .unwrap();
    assert_eq!(left, 0);

    let readers = db.readers.iter().map(|reader| reader.lock().unwrap());
    for conn in readers.chain([db.conn()]) {
        for (config, on) in [
            (DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false),
            (DbConfig::SQLITE_DBCONFIG_ENABLE_TRIGGER, false),
            (DbConfig::SQLITE_DBCONFIG_ENABLE_VIEW, false),
            (DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true),
        ] {
            assert_eq!(conn.db_config(config).unwrap(), on, "{config:?}");
        }
        let checked = conn.query_row("PRAGMA cell_size_check", [], |r| r.get::<_, bool>(0));
        assert!(checked.unwrap());
    }
}
