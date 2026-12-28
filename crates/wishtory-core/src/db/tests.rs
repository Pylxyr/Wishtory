use super::*;
use crate::pull_id;
use std::{collections::HashSet, fmt::Write as _};

/// A folder of its own for one test, removed when the test is over.
struct Folder(PathBuf);

impl Folder {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!("wishtory-db-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn file(&self) -> PathBuf {
        self.0.join("wishtory.db")
    }

    fn open(&self) -> Db {
        Db::open(&self.file()).unwrap()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn pull(id: &str, name: &str) -> Pull {
    Pull {
        id: id.into(),
        game: "hk4e".into(),
        uid: "1".into(),
        gacha_type: "301".into(),
        gacha_id: String::new(),
        item_id: String::new(),
        name: name.into(),
        item_type: String::new(),
        rank_type: 4,
        time: "2024-01-01 00:00:00".into(),
        lang: String::new(),
        count: 1,
    }
}

fn stamped(id: &str, name: &str, time: &str) -> Pull {
    let mut p = pull(id, name);
    p.time = time.into();
    p
}

fn file(uid: &str, tz: i32, pulls: Vec<Pull>) -> [AccountPulls; 1] {
    [AccountPulls {
        game: Game::Hk4e,
        uid: uid.into(),
        tz,
        pulls,
    }]
}

fn ids(db: &Db, game: &str, uid: &str) -> Vec<String> {
    db.pulls_for(game, uid)
        .unwrap()
        .into_iter()
        .map(|p| p.id)
        .collect()
}

fn zone(db: &Db, uid: &str) -> i32 {
    db.timezone_of(Game::Hk4e, uid).unwrap().unwrap()
}

/// The lines that only one of two texts has.
fn what_differs(before: &str, now: &str) -> String {
    let only_in = |a: &str, b: &str| -> Vec<String> {
        let is_there = |line: &&str| b.lines().any(|other| other == *line);
        let lines = a.lines().filter(|line| !is_there(line));
        lines.map(str::to_owned).collect()
    };
    let (before, now) = (only_in(before, now), only_in(now, before));
    format!("was {before:#?}\nis {now:#?}")
}

/// Everything that is saved of an account: also the marks, the source and the place of each pull, the stretches without a
/// gap, and how often it was written.
fn saved_of(db: &Db, game: Game, uid: &str) -> Result<String, AppError> {
    let mut text = format!("{:?}\n", db.stamp(game, uid)?);
    let mut conn = db.conn();
    let tx = conn.transaction()?;
    if let Some((account, zone)) = stored::account_of(&tx, game, uid)? {
        for row in stored::since(&tx, account, "")? {
            writeln!(text, "{row:?}").unwrap();
        }
        let stretches = coverage::load(&tx, account)?;
        let answers = answers::load(&tx, account)?;
        writeln!(
            text,
            "UTC{zone:+}, complete: {stretches:?}, said: {answers:?}"
        )
        .unwrap();
    }
    Ok(text)
}

#[test]
fn nicknames_are_checked_survive_refreshes_and_are_never_overwritten() {
    let folder = Folder::new("nick");
    let db = folder.open();
    db.merge("hk4e", "1", 8, &[pull("10", "A")]).unwrap();
    let nick = |db: &Db| db.list_accounts().unwrap()[0].nickname.clone();
    assert_eq!(nick(&db), "");

    db.set_nickname(Game::Hk4e, "1", "  Lumine ✦  ").unwrap();
    assert_eq!(nick(&db), "Lumine ✦", "stored trimmed");
    // A refresh brings new pulls and a time zone; the nickname stays.
    db.merge("hk4e", "1", 9, &[pull("11", "B")]).unwrap();
    assert_eq!(nick(&db), "Lumine ✦");
    // Refused input changes nothing.
    assert!(db.set_nickname(Game::Hk4e, "1", "bad\u{202E}name").is_err());
    assert!(db.set_nickname(Game::Hk4e, "1", &"x".repeat(41)).is_err());
    assert_eq!(nick(&db), "Lumine ✦");
    // An account that is not saved is an error, not a silent no-op.
    assert!(db.set_nickname(Game::Hk4e, "999", "Nobody").is_err());
    assert!(db.set_nickname(Game::Hkrpg, "1", "Wrong game").is_err());
    // That of a backup never replaces a nickname, and one that is blank or refused is skipped. Nothing has changed then.
    let fill = |nickname: &str| {
        let nickname = Nickname {
            game: Game::Hk4e,
            uid: "1".into(),
            nickname: nickname.into(),
        };
        db.save_file(Vec::new(), &[nickname])
            .unwrap()
            .safety_copy_id
    };
    assert_eq!(fill("Other"), None);
    assert_eq!(nick(&db), "Lumine ✦");
    db.set_nickname(Game::Hk4e, "1", "   ").unwrap();
    assert_eq!(nick(&db), "", "a blank nickname clears it");
    assert_eq!(fill("bad\u{200B}"), None);
    assert_eq!(fill("  "), None);
    assert!(fill("Restored").is_some());
    assert_eq!(nick(&db), "Restored");
    // Text that looks like SQL is only text.
    db.set_nickname(Game::Hk4e, "1", "x'); DROP TABLE accounts;--")
        .unwrap();
    assert_eq!(db.list_accounts().unwrap().len(), 1);
}

#[test]
fn saving_twice_changes_nothing_and_keeps_accounts_apart() {
    let folder = Folder::new("idempotent");
    let db = folder.open();
    let two = [pull("10", "Jean"), pull("11", "Diluc")];
    assert_eq!(db.merge("hk4e", "1", 8, &two).unwrap(), 2);
    let before = db.stamp(Game::Hk4e, "1").unwrap();
    assert_eq!(db.merge("hk4e", "1", 8, &two).unwrap(), 0);
    assert_eq!(
        db.stamp(Game::Hk4e, "1").unwrap(),
        before,
        "nothing changed, so nothing has to be worked out again"
    );
    assert_eq!(db.merge("hk4e", "2", 8, &[pull("10", "Jean")]).unwrap(), 1);
    assert_eq!(db.list_accounts().unwrap().len(), 2);
    db.delete_account(Game::Hk4e, "1").unwrap();
    assert!(db.pulls_for("hk4e", "1").unwrap().is_empty());
    assert!(db.load(Game::Hk4e, "1").unwrap().is_none());
    assert_eq!(ids(&db, "hk4e", "2"), ["10"]);
}

#[test]
fn only_the_server_replaces_a_saved_time_zone() {
    let folder = Folder::new("zone");
    let db = folder.open();
    db.merge("hk4e", "2", 8, &[pull("10", "Jean")]).unwrap();
    db.merge_many(&file("2", -5, vec![pull("11", "Jean")]))
        .unwrap();
    assert_eq!(zone(&db, "2"), 8);
    db.merge("hk4e", "2", 1, &[]).unwrap();
    assert_eq!(zone(&db, "2"), 1);
}

#[test]
fn an_account_without_a_pull_is_not_created() {
    let folder = Folder::new("empty-account");
    let db = folder.open();
    assert_eq!(db.merge_many(&file("5", 8, vec![])).unwrap(), 0);
    assert_eq!(db.merge("hk4e", "6", 8, &[]).unwrap(), 0);
    assert!(db.list_accounts().unwrap().is_empty());
}

#[test]
fn clear_all_history_removes_pulls_and_accounts_across_games() {
    let folder = Folder::new("clear");
    let db = folder.open();
    for (game, uid) in [("hk4e", "1"), ("hkrpg", "2"), ("nap", "3")] {
        db.merge(game, uid, 8, &[pull(uid, "Jean")]).unwrap();
    }
    assert_eq!(db.clear_all_history().unwrap(), 3);
    assert!(db.list_accounts().unwrap().is_empty());
    for (game, uid) in [("hk4e", "1"), ("hkrpg", "2"), ("nap", "3")] {
        assert!(db.pulls_for(game, uid).unwrap().is_empty());
    }
}

#[test]
fn every_write_to_an_account_changes_its_stamp_and_no_other() {
    let folder = Folder::new("stamp");
    let db = folder.open();
    db.merge("hk4e", "1", 8, &[pull("1", "Jean")]).unwrap();
    db.merge("hk4e", "2", 8, &[pull("2", "Jean")]).unwrap();
    let (one, two) = (
        db.stamp(Game::Hk4e, "1").unwrap(),
        db.stamp(Game::Hk4e, "2").unwrap(),
    );
    db.merge("hk4e", "1", 8, &[pull("3", "Diluc")]).unwrap();
    assert_ne!(db.stamp(Game::Hk4e, "1").unwrap(), one);
    assert_eq!(db.stamp(Game::Hk4e, "2").unwrap(), two);
    // An account that is deleted and saved again never looks like the one from before.
    let before = db.stamp(Game::Hk4e, "2").unwrap();
    db.delete_account(Game::Hk4e, "2").unwrap();
    assert_eq!(db.stamp(Game::Hk4e, "2").unwrap(), None);
    db.merge("hk4e", "2", 8, &[pull("2", "Diluc")]).unwrap();
    assert_ne!(db.stamp(Game::Hk4e, "2").unwrap(), before);
}

#[test]
fn reads_are_not_blocked_by_a_write_in_progress() {
    let folder = Folder::new("readers");
    let db = folder.open();
    db.merge("hk4e", "1", 8, &[pull("a", "Jean")]).unwrap();
    // Hold the writer; every read must still go through on the read-only connections.
    let writer = db.conn();
    assert_eq!(db.pulls_for("hk4e", "1").unwrap().len(), 1);
    assert_eq!(db.list_accounts().unwrap().len(), 1);
    assert_eq!(db.load(Game::Hk4e, "1").unwrap().unwrap().pulls.len(), 1);
    drop(writer);
}

#[test]
fn the_one_file_has_the_whole_history_once_the_app_has_ended() {
    // Somebody who copies `wishtory.db` as a backup has to have everything in it.
    let folder = Folder::new("one-file");
    let copy = Folder::new("one-file-copy");
    let in_the_copy = || {
        for name in ["wishtory.db", "wishtory.db-wal", "wishtory.db-shm"] {
            let _ = std::fs::remove_file(copy.0.join(name));
        }
        std::fs::copy(folder.file(), copy.file()).unwrap();
        let conn = Connection::open(copy.file()).unwrap();
        let count = conn.query_row("SELECT COUNT(*) FROM pulls", [], |r| r.get::<_, i64>(0));
        count.unwrap_or(0)
    };
    let db = folder.open();
    let clone = db.clone();
    db.merge("hk4e", "1", 8, &[pull("1", "Jean")]).unwrap();
    // Every reader has looked at it.
    let open: Vec<_> = (0..READERS).map(|_| db.reader()).collect();
    for reader in &open {
        let mut count = reader.prepare("SELECT COUNT(*) FROM pulls").unwrap();
        count.query_row([], |r| r.get::<_, i64>(0)).unwrap();
    }
    drop(open);
    // The app stops without closing anything, so it writes it back before.
    db.write_back().unwrap();
    assert_eq!(in_the_copy(), 1);
    db.merge("hk4e", "1", 8, &[pull("2", "Diluc")]).unwrap();
    drop(db);
    clone.pulls_for("hk4e", "1").unwrap();
    drop(clone);
    assert_eq!(in_the_copy(), 2);
    assert!(!folder.0.join("wishtory.db-wal").exists());
}

#[test]
fn merge_many_is_all_or_nothing() {
    let folder = Folder::new("merge-many");
    let db = folder.open();
    let block = |game: Game, uid: &str, id: &str| AccountPulls {
        game,
        uid: uid.into(),
        tz: 8,
        pulls: vec![pull(id, "Jean")],
    };
    assert_eq!(
        db.merge_many(&[block(Game::Hk4e, "1", "1"), block(Game::Hkrpg, "2", "2")])
            .unwrap(),
        2
    );
    // A failure in a later block must leave earlier blocks of the batch unsaved.
    db.conn()
        .execute_batch("CREATE TEMP TRIGGER fail_4 BEFORE INSERT ON main.pulls WHEN NEW.id = '4' BEGIN SELECT RAISE(ABORT, 'nope'); END;")
        .unwrap();
    assert!(
        db.merge_many(&[block(Game::Nap, "3", "3"), block(Game::Nap, "4", "4")])
            .is_err()
    );
    assert_eq!(
        db.list_accounts().unwrap().len(),
        2,
        "nothing from the failed batch is kept"
    );
}

// ---- When two records are one pull ----

#[test]
fn a_new_pull_of_the_same_item_in_the_same_second_is_kept() {
    let folder = Folder::new("same-second");
    let db = folder.open();
    // Two real ids are two real pulls, whether they come in one download or in two.
    let first = stamped("1000", "Slingshot", "2025-01-01 10:00:00");
    let second = stamped("1001", "Slingshot", "2025-01-01 10:00:00");
    assert_eq!(
        db.merge("hk4e", "1", 8, std::slice::from_ref(&first))
            .unwrap(),
        1
    );
    assert_eq!(
        db.merge("hk4e", "1", 8, std::slice::from_ref(&second))
            .unwrap(),
        1
    );
    assert_eq!(db.merge("hk4e", "1", 8, &[second, first]).unwrap(), 0);
    assert_eq!(ids(&db, "hk4e", "1"), ["1000", "1001"]);
}

#[test]
fn a_file_copy_becomes_the_official_pull_and_keeps_its_real_id() {
    let folder = Folder::new("official-wins");
    let db = folder.open();
    // Saved from a file under a made-up id, then seen on the server.
    let t = "2024-03-01 10:00:00";
    db.merge_many(&file(
        "1",
        8,
        vec![
            stamped("1000000000000000001", "Slingshot", t),
            stamped("1000000000000000002", "Slingshot", t),
        ],
    ))
    .unwrap();
    assert_eq!(ids(&db, "hk4e", "1").len(), 2);
    let real = [
        stamped("1700000000000000003", "Slingshot", t),
        stamped("1700000000000000002", "Slingshot", t),
        stamped("1700000000000000001", "Slingshot", t),
    ];
    assert_eq!(
        db.merge("hk4e", "1", 8, &real[1..]).unwrap(),
        1,
        "both are saved already, but one of them could have been the other once more"
    );
    assert_eq!(
        ids(&db, "hk4e", "1"),
        ["1700000000000000001", "1700000000000000002"]
    );
    // A third identical wish is new, and repeating the merge changes nothing.
    assert_eq!(db.merge("hk4e", "1", 8, &real).unwrap(), 1);
    assert_eq!(db.merge("hk4e", "1", 8, &real).unwrap(), 0);
    assert_eq!(ids(&db, "hk4e", "1").len(), 3);
}

#[test]
fn copies_are_matched_by_what_the_item_is_in_whatever_language() {
    let folder = Folder::new("language");
    let db = folder.open();
    // English from a file, Japanese from the game.
    let t = "2024-01-05 03:04:05";
    let mut jean = stamped("1000000000000000001", "Jean", t);
    jean.rank_type = 5;
    let mut sword = stamped("1000000000000000002", "Cool Steel", t);
    sword.rank_type = 3;
    db.merge_many(&file("1", 8, vec![jean, sword])).unwrap();
    let mut jean = stamped("1704395045000000001", "ジン", t);
    (jean.rank_type, jean.lang) = (5, "ja-jp".into());
    let mut sword = stamped("1704395045000000002", "冷刃", t);
    (sword.rank_type, sword.lang) = (3, "ja-jp".into());
    assert_eq!(db.merge("hk4e", "1", 8, &[sword, jean]).unwrap(), 0);
    let rows = db.pulls_for("hk4e", "1").unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(
        (rows[0].item_id.as_str(), rows[0].name.as_str()),
        ("10000003", "Jean")
    );
}

#[test]
fn both_character_banners_of_genshin_are_one_pool_when_copies_are_matched() {
    let folder = Folder::new("second-banner");
    let db = folder.open();
    // A file that knows only the pool says 301, the game says 400.
    let t = "2024-01-05 03:04:05";
    db.merge_many(&file("1", 8, vec![stamped("pmoe-1", "Bennett", t)]))
        .unwrap();
    let mut real = stamped("1704395045000000001", "Bennett", t);
    real.gacha_type = "400".into();
    assert_eq!(db.merge("hk4e", "1", 8, &[real]).unwrap(), 0);
    let rows = db.pulls_for("hk4e", "1").unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].gacha_type, "400");
    // The weapon pool in the same second is another pull.
    let mut weapon = stamped("1704395045000000009", "Bennett", t);
    weapon.gacha_type = "302".into();
    assert_eq!(db.merge("hk4e", "1", 8, &[weapon]).unwrap(), 1);
}

#[test]
fn what_the_game_says_repairs_a_wrong_row_and_a_file_never_does_the_reverse() {
    let folder = Folder::new("repair");
    let db = folder.open();
    // The file had the wrong item, rank, wish and time for this id.
    let wrong = stamped("1704395045000000077", "Wrong", "2024-01-05 11:04:05");
    db.merge_many(&file("1", 8, vec![wrong.clone()])).unwrap();
    let mut right = stamped("1704395045000000077", "Jean", "2024-01-05 03:04:05");
    (right.rank_type, right.gacha_type) = (5, "400".into());
    assert_eq!(db.merge("hk4e", "1", 8, &[right]).unwrap(), 0);
    let check = |db: &Db| {
        let rows = db.pulls_for("hk4e", "1").unwrap();
        assert_eq!(rows.len(), 1);
        let p = &rows[0];
        assert_eq!(
            (
                p.rank_type,
                p.name.as_str(),
                p.time.as_str(),
                p.gacha_type.as_str()
            ),
            (5, "Jean", "2024-01-05 03:04:05", "400")
        );
    };
    check(&db);
    assert_eq!(db.merge_many(&file("1", 8, vec![wrong])).unwrap(), 0);
    check(&db);
}

#[test]
fn a_file_only_fills_gaps() {
    let folder = Folder::new("gaps");
    let db = folder.open();
    // An item no catalog knows, saved from the game without its id.
    db.merge("hk4e", "1", 8, &[pull("10", "Brand New")])
        .unwrap();
    let mut described = pull("10", "Brand New");
    (described.item_id, described.gacha_id) = ("10009999".into(), "501".into());
    db.merge_many(&file("1", 8, vec![described])).unwrap();
    let row = &db.pulls_for("hk4e", "1").unwrap()[0];
    assert_eq!(
        (row.item_id.as_str(), row.gacha_id.as_str()),
        ("10009999", "501")
    );
    // The game still sends no id; the one known by now stays.
    db.merge("hk4e", "1", 8, &[pull("10", "Brand New")])
        .unwrap();
    assert_eq!(db.pulls_for("hk4e", "1").unwrap()[0].item_id, "10009999");
}

#[test]
fn a_rerun_channel_read_reclassifies_a_pull_stored_as_the_ordinary_channel() {
    let folder = Folder::new("rerun");
    let db = folder.open();
    let stored = |id: &str, gacha_type: &str| {
        let mut p = pull(id, "Alice");
        p.gacha_type = gacha_type.into();
        p
    };
    let types = |db: &Db| -> Vec<(String, String)> {
        db.pulls_for("nap", "1")
            .unwrap()
            .into_iter()
            .map(|p| (p.id, p.gacha_type))
            .collect()
    };
    let expected = [("1".into(), "102".into()), ("2".into(), "2".into())];
    // Imported from a tool that only knows the types 2 / 3, so it is stored as Exclusive.
    let ordinary = [stored("1", "2"), stored("2", "2")];
    db.merge("nap", "1", 8, &ordinary).unwrap();
    // The live fetch reads "1" from the Rescreening channel (and "2" again as Exclusive).
    let read = [stored("1", "102"), stored("2", "2")];
    assert_eq!(db.merge("nap", "1", 8, &read).unwrap(), 0);
    assert_eq!(types(&db), expected);
    // The same history read as the ordinary channel does not undo it.
    db.merge("nap", "1", 8, &ordinary).unwrap();
    assert_eq!(types(&db), expected);
}

// ---- The place of a pull ----

#[test]
fn pulls_of_one_second_are_ordered_by_number_not_by_text() {
    let folder = Folder::new("order");
    let db = folder.open();
    db.merge(
        "hk4e",
        "1",
        8,
        &[
            pull("10", "Jean"),
            pull("9", "Diluc"),
            pull("100", "Keqing"),
        ],
    )
    .unwrap();
    assert_eq!(ids(&db, "hk4e", "1"), ["9", "10", "100"]);
    // Ids that are not numbers say nothing. Those pulls keep the order they came in, and what the game did not send of a
    // second is its beginning.
    db.merge_many(&file("1", 8, vec![pull("b", "Mona"), pull("a", "Qiqi")]))
        .unwrap();
    let names: Vec<String> = db.pulls_for("hk4e", "1").unwrap()[..2]
        .iter()
        .map(|p| p.name.clone())
        .collect();
    assert_eq!(names, ["Mona", "Qiqi"]);
    assert!(
        ids(&db, "hk4e", "1")
            .iter()
            .all(|id| pull_id::is_usable(id))
    );
}

// ---- Items ----

#[test]
fn an_item_the_catalog_learns_later_is_identified_then() {
    let folder = Folder::new("new-item");
    let db = folder.open();
    let mut new = pull("1", "Brand New");
    (new.rank_type, new.lang) = (5, "en-us".into());
    db.merge("hk4e", "1", 8, &[new]).unwrap();
    let before = db.stamp(Game::Hk4e, "1").unwrap();
    assert_eq!(db.pulls_for("hk4e", "1").unwrap()[0].item_id, "");

    let mut catalog = Catalog::bundled();
    let mut item = catalog
        .items
        .iter()
        .find(|i| i.id == "10000003")
        .unwrap()
        .clone();
    (item.id, item.name) = ("10009999".into(), "Brand New".into());
    (item.paimon_key, item.aliases) = (None, Vec::new());
    catalog.items.push(item);
    assert_eq!(db.use_catalog(Arc::new(catalog)).unwrap(), 1);
    assert_eq!(db.pulls_for("hk4e", "1").unwrap()[0].item_id, "10009999");
    assert_ne!(
        db.stamp(Game::Hk4e, "1").unwrap(),
        before,
        "the analysis in memory is out of date"
    );
    // A pull of it still counts as the same one.
    assert_eq!(
        db.merge("hk4e", "1", 8, &[pull("1", "Brand New")]).unwrap(),
        0
    );
}

/// The bundled catalog and a 5★ it does not know.
fn with_a_new_hero(names: &[&str]) -> Arc<Catalog> {
    let mut catalog = Catalog::bundled();
    let jean = catalog.items.iter().find(|i| i.id == "10000003").unwrap();
    let mut hero = jean.clone();
    (hero.id, hero.name) = ("10009999".into(), names[0].into());
    hero.aliases = names[1..].iter().map(ToString::to_string).collect();
    hero.paimon_key = None;
    catalog.items.push(hero);
    Arc::new(catalog)
}

#[test]
fn an_item_the_catalog_learned_between_two_starts_is_identified_at_the_next() {
    // A new version of the app brings a newer catalog with it.
    let folder = Folder::new("next-start");
    folder
        .open()
        .merge("hk4e", "1", 8, &[pull("1", "Brand New")])
        .unwrap();
    let db = Db::open_with(&folder.file(), with_a_new_hero(&["Brand New"])).unwrap();
    assert_eq!(db.pulls_for("hk4e", "1").unwrap()[0].item_id, "10009999");
}

#[test]
fn a_pull_saved_under_two_names_is_kept_once_when_the_catalog_learns_that_they_are_one_item() {
    // A Paimon.moe file calls the item by a key, the game in Japanese by its name there: two of it in one ten-pull.
    let folder = Folder::new("two-names");
    let db = folder.open();
    let named = |id: &str, item_id: &str, name: &str| {
        let mut pull = pull(id, name);
        (pull.item_id, pull.rank_type) = (item_id.into(), 5);
        pull
    };
    let key = named("", "brand_new", "Brand New");
    db.merge_many(&file("1", 8, vec![key.clone(), key]))
        .unwrap();
    let real: Vec<String> = (101..=110)
        .map(|n| format!("1704038400000000{n}"))
        .collect();
    let of_the_game = |count: usize| -> Vec<Pull> {
        let rows = real.iter().take(count).zip(1..);
        rows.map(|(id, n)| match n {
            1 | 2 => named(id, "", "新しい"),
            _ => pull(id, "Slingshot"),
        })
        .collect()
    };
    // While the server has told only a part of it, nobody can tell.
    let marks = SyncMarks::new();
    let block = AccountPulls {
        game: Game::Hk4e,
        uid: "1".into(),
        tz: 8,
        pulls: of_the_game(3),
    };
    db.save_download(&Download::of(&db, block, &marks)).unwrap();
    assert_eq!(ids(&db, "hk4e", "1").len(), 5);
    let copy = folder.0.join("part.db");
    db.conn()
        .execute("VACUUM INTO ?1", [copy.to_str().unwrap()])
        .unwrap();
    let knows_both = with_a_new_hero(&["Brand New", "新しい"]);
    // The key can still be another pull of the item. It stays, but as one that may be there twice.
    let part = Db::open(&copy).unwrap();
    part.use_catalog(knows_both.clone()).unwrap();
    let doubts = |db: &Db| {
        let notes = db.notes_for(Game::Hk4e, "1").unwrap();
        notes.values().filter(|note| note.maybe_twice).count()
    };
    assert_eq!((ids(&part, "hk4e", "1").len(), doubts(&part)), (5, 2));
    for db in [db, part] {
        // Ten pulls leave no room for more.
        db.merge("hk4e", "1", 8, &of_the_game(10)).unwrap();
        db.use_catalog(knows_both.clone()).unwrap();
        assert_eq!(ids(&db, "hk4e", "1"), real);
        assert_eq!(doubts(&db), 0);
    }
}

#[test]
fn a_refresh_that_names_an_item_in_another_language_finds_the_copy_a_file_has() {
    let named = |id: &str, item_id: &str, name: &str| {
        let mut pull = pull(id, name);
        (pull.item_id, pull.rank_type) = (item_id.into(), 5);
        pull
    };
    let real = "1704038400000000101";
    // A new item: once from a Paimon.moe file by its key, and from the game in Japanese. Then the game runs in English.
    // Nothing says that these lists are complete, so of two copies in the file one is a pull of its own.
    for (in_the_file, expected) in [(1, 1), (2, 2)] {
        let folder = Folder::new("language-changes");
        let db = folder.open();
        let key = named("", "brand_new", "Brand New");
        db.merge_many(&file("1", 8, vec![key; in_the_file]))
            .unwrap();
        db.merge("hk4e", "1", 8, &[named(real, "", "新しい")])
            .unwrap();
        assert_eq!(ids(&db, "hk4e", "1").len(), in_the_file + 1);
        for _ in 0..2 {
            db.merge("hk4e", "1", 8, &[named(real, "", "Brand New")])
                .unwrap();
            assert_eq!(ids(&db, "hk4e", "1").len(), expected);
        }
    }
}

#[test]
fn an_item_of_three_names_is_counted_once_in_whatever_order_they_are_compared() {
    // One tool names it in English and in Japanese, each time with the item's id. The game sends the English name
    // alone, so it is clear at once which row is its January pull, but not which is its February one.
    let named = |id: &str, item_id: &str, name: &str, day: &str| {
        let mut pull = stamped(id, name, day);
        (pull.item_id, pull.rank_type) = (item_id.into(), 5);
        pull
    };
    let (january, february) = ("2024-01-01 00:00:00", "2024-02-01 00:00:00");
    // The names are compared in an order nobody chooses.
    for round in 0..8 {
        let folder = Folder::new(&format!("three-names-{round}"));
        let db = folder.open();
        db.merge_many(&file(
            "1",
            8,
            vec![named("", "10009999", "Brand New", january)],
        ))
        .unwrap();
        db.merge_many(&file(
            "1",
            8,
            vec![named("", "10009999", "新しい", february)],
        ))
        .unwrap();
        let game = [
            named("1704038400000000101", "", "Brand New", january),
            named("1706716800000000101", "", "Brand New", february),
        ];
        db.merge("hk4e", "1", 8, &game).unwrap();
        db.use_catalog(with_a_new_hero(&["Brand New", "新しい"]))
            .unwrap();
        assert_eq!(
            ids(&db, "hk4e", "1"),
            ["1704038400000000101", "1706716800000000101"]
        );
    }
}

#[test]
fn a_rarity_only_a_file_said_is_corrected_and_the_one_the_game_said_stays() {
    let folder = Folder::new("guessed");
    let db = folder.open();
    // Read as a 4★ from the counters of a Paimon.moe file, long before the game said anything about another one.
    db.merge_many(&file("1", 8, vec![pull("", "Brand New")]))
        .unwrap();
    let real = stamped("1706716800000000101", "Brand New", "2024-02-01 00:00:00");
    db.merge("hk4e", "1", 8, &[real]).unwrap();
    db.use_catalog(with_a_new_hero(&["Brand New"])).unwrap();
    let pulls = db.pulls_for("hk4e", "1").unwrap();
    let ranks: Vec<u8> = pulls.iter().map(|p| p.rank_type).collect();
    assert_eq!(ranks, [5, 4]);
    assert!(pulls.iter().all(|p| p.item_id == "10009999"));
}

#[test]
fn an_account_that_loses_a_second_copy_to_a_new_name_is_worked_out_again() {
    let folder = Folder::new("stamp-of-copies");
    let db = folder.open();
    db.use_catalog(with_a_new_hero(&["Brand New"])).unwrap();
    // The game's name is known, that of a file is not yet.
    db.merge_many(&file("1", 8, vec![pull("", "新しい")]))
        .unwrap();
    db.merge("hk4e", "1", 8, &[pull("1704038400000000101", "Brand New")])
        .unwrap();
    assert_eq!(ids(&db, "hk4e", "1").len(), 2);
    let before = db.stamp(Game::Hk4e, "1").unwrap();
    db.use_catalog(with_a_new_hero(&["Brand New", "新しい"]))
        .unwrap();
    assert_eq!(ids(&db, "hk4e", "1"), ["1704038400000000101"]);
    assert_ne!(db.stamp(Game::Hk4e, "1").unwrap(), before);
}

// ---- Upgrades ----

/// The tables as versions 0 to 5 wrote them.
const OLD_TABLES: &str = "
    CREATE TABLE accounts (
        game TEXT NOT NULL, uid TEXT NOT NULL, nickname TEXT NOT NULL DEFAULT '',
        timezone INTEGER NOT NULL DEFAULT 8, PRIMARY KEY (game, uid));
    CREATE TABLE pulls (
        id TEXT NOT NULL, game TEXT NOT NULL, uid TEXT NOT NULL, gacha_type TEXT NOT NULL,
        gacha_id TEXT NOT NULL DEFAULT '', item_id TEXT NOT NULL DEFAULT '', name TEXT NOT NULL DEFAULT '',
        item_type TEXT NOT NULL DEFAULT '', rank_type INTEGER NOT NULL, time TEXT NOT NULL,
        lang TEXT NOT NULL DEFAULT '', count INTEGER NOT NULL DEFAULT 1,
        PRIMARY KEY (game, uid, id));
    CREATE INDEX idx_pulls_acc ON pulls (game, uid, gacha_type);
    CREATE INDEX idx_pulls_time ON pulls (game, uid, time);
    CREATE TABLE pull_banners (
        game TEXT NOT NULL, uid TEXT NOT NULL, pull_id TEXT NOT NULL, banner_id TEXT NOT NULL,
        PRIMARY KEY (game, uid, pull_id));
    CREATE TABLE derived_state (name TEXT NOT NULL PRIMARY KEY, value TEXT NOT NULL);";

fn old_file(folder: &Folder, version: u32, rows: &[Pull]) {
    let conn = Connection::open(folder.file()).unwrap();
    conn.execute_batch(OLD_TABLES).unwrap();
    conn.execute_batch("BEGIN").unwrap();
    for p in rows {
        conn.execute(
            "INSERT OR IGNORE INTO accounts (game, uid, nickname, timezone) VALUES (?1, ?2, 'Mine', -5)",
            params![p.game, p.uid],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO pulls (id, game, uid, gacha_type, gacha_id, item_id, name, item_type, rank_type, time, lang, count)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                p.id, p.game, p.uid, p.gacha_type, p.gacha_id, p.item_id, p.name, p.item_type,
                p.rank_type, p.time, p.lang, p.count
            ],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO pull_banners VALUES (?1, ?2, ?3, 'old')",
            params![p.game, p.uid, p.id],
        )
        .unwrap();
    }
    conn.execute_batch(&format!(
        "PRAGMA user_version = {version}; INSERT INTO derived_state VALUES ('banners', '4'); COMMIT;"
    ))
    .unwrap();
}

fn old_pull(game: &str, uid: &str, wish: &str, id: &str, rank: u8, name: &str, time: &str) -> Pull {
    let mut p = stamped(id, name, time);
    (p.game, p.uid) = (game.into(), uid.into());
    (p.gacha_type, p.rank_type) = (wish.into(), rank);
    p
}

/// One of everything an older version could have saved.
fn old_rows() -> Vec<Pull> {
    let g = |wish: &str, id: &str, rank: u8, name: &str, time: &str| {
        old_pull("hk4e", "600000001", wish, id, rank, name, time)
    };
    let mut rows = vec![
        // The same second: a Paimon row and its live copy in another language. Then a ten-pull with one weapon twice, of
        // which the rest is gone.
        g("301", "pmoe-3-1", 5, "Jean", "2024-01-05 03:04:05"),
        g(
            "301",
            "1704441600000000001",
            5,
            "ジン",
            "2024-01-05 03:04:05",
        ),
        g(
            "301",
            "1704441600000000010",
            3,
            "Slingshot",
            "2024-01-05 03:04:06",
        ),
        g(
            "301",
            "1704441600000000009",
            3,
            "Slingshot",
            "2024-01-05 03:04:06",
        ),
        // A game that ran in Japanese, saved without an item id.
        g(
            "400",
            "1704528000000000001",
            5,
            "ディルック",
            "2024-01-06 03:04:05",
        ),
        g(
            "302",
            "1704614400000000001",
            4,
            "Something Nobody Knows",
            "2024-01-07 03:04:05",
        ),
        g(
            "999",
            "1704700800000000001",
            3,
            "Slingshot",
            "2024-01-08 03:04:05",
        ),
    ];
    let mut warp = old_pull(
        "hkrpg",
        "800000001",
        "11",
        "7",
        5,
        "Seele",
        "2024-01-05 03:04:05",
    );
    warp.item_id = "1102".into();
    rows.push(warp);
    // Zenless ranks as the game sends them, and as some files had them.
    let mut anby = old_pull(
        "nap",
        "1000000001",
        "2",
        "8",
        3,
        "Anby",
        "2024-08-05 03:04:05",
    );
    anby.item_id = "1011".into();
    rows.push(anby);
    let mut soldier = old_pull(
        "nap",
        "1000000001",
        "2",
        "9",
        5,
        "Soldier 11",
        "2024-08-05 03:04:06",
    );
    soldier.item_id = "1041".into();
    rows.push(soldier);
    rows.push(old_pull(
        "nap",
        "1000000001",
        "2",
        "10",
        2,
        "Odd",
        "2024-08-05 03:04:07",
    ));
    // A game a later version might add.
    rows.push(old_pull(
        "nxx",
        "5",
        "1",
        "z",
        5,
        "Somebody",
        "2024-08-05 03:04:07",
    ));
    rows
}

#[test]
fn upgrade_from_every_older_schema_keeps_every_pull() {
    for version in 0..=5 {
        let folder = Folder::new(&format!("upgrade-{version}"));
        let rows = old_rows();
        old_file(&folder, version, &rows);
        let db = folder.open();

        let mut accounts: Vec<(&str, &str)> = rows
            .iter()
            .map(|p| (p.game.as_str(), p.uid.as_str()))
            .collect();
        accounts.dedup();
        for (game, uid) in accounts {
            // Every pull is there with its own id, time, wish type and count, in the old order. Only the Paimon copy
            // of a pull that is there from the game as well is gone.
            let mut expected: Vec<&Pull> = rows
                .iter()
                .filter(|p| p.game == game && p.uid == uid && !p.id.starts_with("pmoe-"))
                .collect();
            expected.sort_by_key(|p| {
                (
                    p.time.clone(),
                    p.id.parse::<i64>().unwrap_or(0),
                    p.id.clone(),
                )
            });
            let found = db.pulls_for(game, uid).unwrap();
            let key = |p: &Pull| (p.id.clone(), p.time.clone(), p.gacha_type.clone(), p.count);
            assert_eq!(
                found.iter().map(key).collect::<Vec<_>>(),
                expected.into_iter().map(key).collect::<Vec<_>>(),
                "{version} {game}"
            );
        }
        // Names and ids are filled in, whatever language the game ran in.
        let genshin = db.pulls_for("hk4e", "600000001").unwrap();
        let of = |id: &str| genshin.iter().find(|p| p.id == id).unwrap();
        assert_eq!(of("1704528000000000001").item_id, "10000016");
        assert_eq!(of("1704528000000000001").name, "Diluc");
        assert_eq!(of("1704614400000000001").name, "Something Nobody Knows");
        // One rank scale for every game.
        let zenless = db.pulls_for("nap", "1000000001").unwrap();
        assert_eq!(
            zenless.iter().map(|p| p.rank_type).collect::<Vec<_>>(),
            [4, 5, 3]
        );
        let account = &db.list_accounts().unwrap()[0];
        assert_eq!((account.nickname.as_str(), account.timezone), ("Mine", -5));
        // The old file is kept as it was, and an upgraded one is not upgraded again.
        let copies = db.list_safety_copies();
        assert_eq!(copies.len(), 1);
        assert_eq!(copies[0].reason, SafetyReason::Upgrade);
        assert!(copies[0].created.ends_with('Z') && copies[0].size > 0);
        let copy = folder.0.join(format!("backups/{}.db", copies[0].id));
        let kept = Connection::open(copy).unwrap();
        assert_eq!(schema::version(&kept).unwrap(), version);
        let pulls: i64 = kept
            .query_row("SELECT COUNT(*) FROM pulls", [], |r| r.get(0))
            .unwrap();
        assert_eq!(usize::try_from(pulls), Ok(rows.len()));
        drop(db);
        let again = folder.open();
        assert_eq!(again.pulls_for("hk4e", "600000001").unwrap().len(), 6);
        assert_eq!(again.list_safety_copies().len(), 1);
    }
}

#[test]
fn an_upgrade_keeps_a_pull_saved_from_paimon_and_from_the_game_once() {
    // Older versions matched copies by name. This also has to reach pulls too old for the game to send again.
    let (one, two) = ("2021-01-05 03:04:05", "2021-01-06 03:04:05");
    let unsure = |wish: &str, at| {
        let place = pull_id::Place { at, is_sure: false };
        pull_id::own_at(Game::Hk4e, "600000001", wish, one, place)
    };
    let paimon = |n: u32, time: &str, wish: &str, name: &str| {
        old_pull(
            "hk4e",
            "600000001",
            wish,
            &format!("pmoe-{n}"),
            5,
            name,
            time,
        )
    };
    let id = |n: u32, time: &str| {
        let hour = if time == one {
            1_609_833_600
        } else {
            1_609_920_000
        };
        format!("{hour}0000000{n:02}")
    };
    let game = |n: u32, time: &str, wish: &str, name: &str| {
        old_pull("hk4e", "600000001", wish, &id(n, time), 5, name, time)
    };
    // Of a ten-pull with one item twice, what the two are not.
    let eight = |wish: &str| -> Vec<Pull> {
        let names = [
            "Diluc", "Mona", "Keqing", "Qiqi", "Tighnari", "Dehya", "Klee", "Venti",
        ];
        let numbered = names.iter().zip(11..);
        numbered.map(|(name, n)| game(n, one, wish, name)).collect()
    };
    let with_eight = |ids: &[String]| -> Vec<String> {
        let all = (11..19).map(|n| id(n, one));
        all.chain(ids.iter().cloned()).collect()
    };
    for (rows, left) in [
        // A game that ran in Japanese, on the second banner of the pool, with one item twice in a ten-pull.
        (
            [
                vec![
                    paimon(1, one, "301", "Jean"),
                    paimon(2, one, "301", "Jean"),
                    game(21, one, "400", "ジン"),
                    game(22, one, "400", "ジン"),
                ],
                eight("400"),
            ]
            .concat(),
            with_eight(&[id(21, one), id(22, one)]),
        ),
        // One source knew one more than the other, either way round.
        (
            [
                vec![
                    paimon(1, one, "301", "Jean"),
                    paimon(2, one, "301", "Jean"),
                    game(21, one, "301", "ジン"),
                ],
                eight("301"),
            ]
            .concat(),
            // Its numbers follow each other, so none of the eight was between them.
            with_eight(&[id(21, one), unsure("301", 9)]),
        ),
        (
            [
                vec![
                    paimon(1, one, "301", "Jean"),
                    game(21, one, "301", "ジン"),
                    game(22, one, "301", "ジン"),
                ],
                eight("301"),
            ]
            .concat(),
            with_eight(&[id(21, one), id(22, one)]),
        ),
        // A single pull that both have.
        (
            vec![paimon(1, two, "301", "Jean"), game(1, two, "301", "ジン")],
            vec![id(1, two)],
        ),
        // Of these ten pulls nobody has more than three. So the second source may have had a third one.
        (
            vec![
                paimon(1, one, "301", "Jean"),
                game(1, one, "301", "ジン"),
                game(2, one, "301", "ジン"),
            ],
            vec![unsure("301", 2), id(1, one), id(2, one)],
        ),
        // Another item, second or pool is another pull, and so are two rows from the game.
        (
            vec![
                paimon(1, one, "301", "Jean"),
                game(1, one, "301", "Diluc"),
                game(2, two, "301", "Jean"),
                game(3, one, "302", "Jean"),
                game(4, one, "302", "Jean"),
            ],
            vec![
                // Nothing says whether it was made before the other one.
                unsure("301", 0),
                id(1, one),
                id(3, one),
                id(4, one),
                id(2, two),
            ],
        ),
    ] {
        let folder = Folder::new("upgrade-twice");
        old_file(&folder, 5, &rows);
        let mut found = ids(&folder.open(), "hk4e", "600000001");
        let mut left = left;
        found.sort();
        left.sort();
        assert_eq!(found, left);
    }
}

#[test]
fn an_upgrade_reads_tables_with_columns_missing_and_pulls_without_an_account() {
    let folder = Folder::new("upgrade-lean");
    let conn = Connection::open(folder.file()).unwrap();
    conn.execute_batch(
        "CREATE TABLE accounts (game TEXT, uid TEXT, PRIMARY KEY (game, uid));
         CREATE TABLE pulls (id TEXT, game TEXT, uid TEXT, gacha_type TEXT, name TEXT, rank_type INTEGER, time TEXT);
         INSERT INTO pulls VALUES ('1', 'hk4e', '600000001', '301', 'Jean', 5, '2024-01-05 03:04:05');",
    )
    .unwrap();
    drop(conn);
    let db = folder.open();
    assert_eq!(
        db.pulls_for("hk4e", "600000001").unwrap()[0].item_id,
        "10000003"
    );
    assert_eq!(zone(&db, "600000001"), -5, "the region of the UID");
}

#[test]
fn an_upgrade_takes_ids_of_any_letters() {
    let folder = Folder::new("upgrade-id");
    // As long as an id Wishtory gave a Paimon row, with a letter of two bytes where the counter would begin.
    let id = format!("{}é00", "1".repeat(15));
    let time = "2024-01-05 03:04:05";
    let made = pull_id::own(Game::Hk4e, "600000001", "301", time, 0);
    assert_eq!(id.len(), made.len());
    old_file(
        &folder,
        5,
        &[old_pull("hk4e", "600000001", "301", &id, 5, "Jean", time)],
    );
    // An id that cannot be sorted is replaced by one that can.
    assert_eq!(ids(&folder.open(), "hk4e", "600000001"), [made]);
}

#[test]
fn a_download_with_a_gap_never_takes_a_file_row_for_a_repeat() {
    let folder = Folder::new("gap");
    let db = folder.open();
    // Two of one sword in one second. The file has both; the server's record of the second could not be read.
    let t = "2024-03-01 10:00:00";
    let first = stamped("1700000000000000001", "Slingshot", t);
    let second = stamped("pmoe-2", "Slingshot", t);
    db.merge_many(&file("1", 8, vec![first.clone(), second]))
        .unwrap();
    let older = stamped("1700000000000000000", "Cool Steel", "2024-02-01 10:00:00");
    let [block] = file("1", 8, vec![older, first]);
    let saved = db
        .save_download(&Download::of(&db, block.clone(), &SyncMarks::new()))
        .unwrap();
    assert_eq!((saved.added.len(), saved.repeats_removed), (1, 0));
    assert_eq!(ids(&db, "hk4e", "1").len(), 3);
    // Read without a gap, the second row is known to be a repeat.
    let marks = SyncMarks::from([("301".into(), "1700000000000000001".into())]);
    assert_eq!(
        db.save_download(&Download::of(&db, block.clone(), &marks))
            .unwrap()
            .repeats_removed,
        1
    );
}

#[test]
fn the_first_refresh_after_an_upgrade_removes_the_second_copies() {
    // A row another tool gave an id of its own. Nothing in the old file tells it from a pull of the game.
    let folder = Folder::new("upgrade-refresh");
    let mut rows = old_rows();
    let mut copy = rows[2].clone();
    copy.id = "1000000000000000001".into();
    rows.push(copy);
    old_file(&folder, 5, &rows);
    let db = folder.open();
    assert_eq!(ids(&db, "hk4e", "600000001").len(), 7);
    assert!(db.sync_marks(Game::Hk4e, "600000001").unwrap().is_empty());
    let block = AccountPulls {
        game: Game::Hk4e,
        uid: "600000001".into(),
        tz: -5,
        // The list goes further back: where it ends, it may not have the whole second.
        pulls: [stamped(
            "1704096000000000001",
            "Slingshot",
            "2024-01-01 03:04:05",
        )]
        .into_iter()
        .chain(
            old_rows()
                .into_iter()
                .filter(|p| p.game == "hk4e" && !p.id.starts_with("pmoe-")),
        )
        .collect(),
    };
    let marks = SyncMarks::from([("301".into(), "1704528000000000001".into())]);
    let saved = db
        .save_download(&Download::of(&db, block.clone(), &marks))
        .unwrap();
    assert_eq!((saved.added.len(), saved.repeats_removed), (1, 1));
    let left = ids(&db, "hk4e", "600000001");
    assert_eq!(left.len(), 7);
    assert!(!left.iter().any(|id| id == "1000000000000000001"));
    assert_eq!(db.sync_marks(Game::Hk4e, "600000001").unwrap(), marks);
}

#[test]
fn a_file_that_is_damaged_or_from_a_newer_version_is_left_alone() {
    let folder = Folder::new("damaged");
    let bytes = vec![b'x'; 8192];
    std::fs::write(folder.file(), &bytes).unwrap();
    let text = Db::open(&folder.file()).err().unwrap().to_string();
    assert!(
        text.contains("damaged") && text.contains("Nothing was changed"),
        "{text}"
    );
    assert_eq!(std::fs::read(folder.file()).unwrap(), bytes);

    let folder = Folder::new("newer");
    let db = folder.open();
    db.merge("hk4e", "1", 8, &[pull("1", "Jean")]).unwrap();
    db.conn()
        .execute_batch("PRAGMA user_version = 99;")
        .unwrap();
    drop(db);
    let text = Db::open(&folder.file()).err().unwrap().to_string();
    assert!(
        text.contains("newer version") && text.contains("99"),
        "{text}"
    );
    let conn = Connection::open(folder.file()).unwrap();
    assert_eq!(schema::version(&conn).unwrap(), 99);
    let pulls: i64 = conn
        .query_row("SELECT COUNT(*) FROM pulls", [], |r| r.get(0))
        .unwrap();
    assert_eq!(pulls, 1);
}

#[test]
fn damage_in_the_middle_of_an_old_file_is_found_before_anything_is_written() {
    let folder = Folder::new("damaged-page");
    let rows: Vec<Pull> = (0..2000)
        .map(|n| {
            old_pull(
                "hk4e",
                "600000001",
                "301",
                &format!("{n}"),
                3,
                "Slingshot",
                "2024-01-05 03:04:05",
            )
        })
        .collect();
    old_file(&folder, 5, &rows);
    let mut bytes = std::fs::read(folder.file()).unwrap();
    let middle = bytes.len() / 2 / 4096 * 4096;
    bytes[middle..middle + 4096].fill(0xAA);
    std::fs::write(folder.file(), &bytes).unwrap();
    let text = Db::open(&folder.file()).err().unwrap().to_string();
    assert!(text.contains("damaged"), "{text}");
    assert_eq!(std::fs::read(folder.file()).unwrap(), bytes);
}

// ---- Safety copies ----

#[test]
fn what_cannot_be_undone_is_copied_first_and_can_be_brought_back() {
    let folder = Folder::new("safety");
    let db = folder.open();
    db.merge("hk4e", "1", 8, &[pull("1", "Jean")]).unwrap();
    db.merge("nap", "2", 8, &[pull("2", "Alice")]).unwrap();
    db.set_nickname(Game::Hk4e, "1", "Lumine").unwrap();
    let before = db.stamp(Game::Hk4e, "1").unwrap();
    db.delete_account(Game::Hk4e, "1").unwrap();
    db.clear_all_history().unwrap();
    let copies = db.list_safety_copies();
    assert_eq!(
        copies.iter().map(|c| c.reason).collect::<HashSet<_>>(),
        HashSet::from([SafetyReason::Clear, SafetyReason::DeleteAccount])
    );
    let of = |reason: SafetyReason| {
        copies
            .iter()
            .find(|c| c.reason == reason)
            .unwrap()
            .id
            .clone()
    };

    db.restore_safety_copy(&of(SafetyReason::DeleteAccount))
        .unwrap();
    let accounts = db.list_accounts().unwrap();
    assert_eq!(accounts.len(), 2);
    assert_eq!(accounts[0].nickname, "Lumine");
    assert_eq!(ids(&db, "hk4e", "1"), ["1"]);
    assert_ne!(
        db.stamp(Game::Hk4e, "1").unwrap(),
        before,
        "an account that came back is worked out again"
    );
    // There was nothing to copy before that. Going back from a history with pulls can be undone.
    let undo = |db: &Db| {
        let copies = db.list_safety_copies();
        let undo = copies
            .into_iter()
            .find(|c| c.reason == SafetyReason::Restore);
        undo.map(|copy| copy.id)
    };
    assert_eq!(undo(&db), None);
    db.merge("hk4e", "1", 8, &[pull("3", "Diluc")]).unwrap();
    db.restore_safety_copy(&of(SafetyReason::Clear)).unwrap();
    assert_eq!(db.list_accounts().unwrap().len(), 1);
    db.restore_safety_copy(&undo(&db).unwrap()).unwrap();
    assert_eq!(ids(&db, "hk4e", "1"), ["1", "3"]);

    for wrong in ["", "../wishtory", "wishtory-20260101T000000Z-clear"] {
        assert!(db.restore_safety_copy(wrong).is_err(), "{wrong}");
    }
}

#[test]
fn five_safety_copies_are_kept_and_the_one_being_restored_is_never_removed() {
    let folder = Folder::new("rotation");
    let db = folder.open();
    for n in 0..7 {
        db.merge("hk4e", "1", 8, &[pull(&n.to_string(), "Jean")])
            .unwrap();
        db.clear_all_history().unwrap();
    }
    let copies = db.list_safety_copies();
    assert_eq!(copies.len(), 5);
    let oldest = copies.last().unwrap().id.clone();
    db.restore_safety_copy(&oldest).unwrap();
    assert_eq!(db.list_accounts().unwrap().len(), 1);
    assert!(db.list_safety_copies().iter().any(|c| c.id == oldest));
    // A history with nothing in it needs no copy.
    let folder = Folder::new("rotation-empty");
    let db = folder.open();
    db.clear_all_history().unwrap();
    db.delete_account(Game::Hk4e, "1").unwrap();
    assert!(db.list_safety_copies().is_empty());
}

#[test]
fn a_safety_copy_from_an_older_version_is_brought_up_to_date() {
    let folder = Folder::new("old-copy");
    old_file(&folder, 3, &old_rows());
    let db = folder.open();
    let copy = db.list_safety_copies()[0].id.clone();
    db.clear_all_history().unwrap();
    db.restore_safety_copy(&copy).unwrap();
    assert_eq!(ids(&db, "hk4e", "600000001").len(), 6);
    assert_eq!(
        db.names().catalog().items.len(),
        Catalog::bundled().items.len()
    );
}

/// The ids and names in a database file of an older version, read without Wishtory.
fn rows_in_old_file(path: &Path) -> Vec<(String, String)> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let mut query = conn.prepare("SELECT id, name FROM pulls").unwrap();
    let mut rows: Vec<(String, String)> = query
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    rows.sort();
    rows
}

#[test]
fn an_upgrade_that_drops_second_copies_says_so_until_it_is_dismissed() {
    let folder = Folder::new("notice");
    old_file(&folder, 5, &old_rows());
    let everything = rows_in_old_file(&folder.file());
    let db = folder.open();
    let notice = db.upgrade_notice().unwrap().unwrap();
    assert_eq!(notice.pulls_saved_twice, 1);
    assert_eq!(notice.safety_copy_id, db.list_safety_copies()[0].id);

    // The copy it names has every row of both sources, as the older version left them.
    let copy = db
        .safety_folder()
        .unwrap()
        .join(format!("{}.db", notice.safety_copy_id));
    assert_eq!(rows_in_old_file(&copy), everything);
    assert_eq!(everything.len(), old_rows().len());
    assert!(everything.iter().any(|(id, _)| id == "pmoe-3-1"));

    drop(db);
    let db = folder.open();
    assert_eq!(db.upgrade_notice().unwrap(), Some(notice));
    db.dismiss_upgrade_notice().unwrap();
    assert_eq!(db.upgrade_notice().unwrap(), None);
    drop(db);
    assert_eq!(folder.open().upgrade_notice().unwrap(), None);

    // Nothing dropped, nothing to say.
    let folder = Folder::new("notice-none");
    let rows: Vec<Pull> = old_rows()
        .into_iter()
        .filter(|p| !p.id.starts_with("pmoe-"))
        .collect();
    old_file(&folder, 5, &rows);
    assert_eq!(folder.open().upgrade_notice().unwrap(), None);
    assert_eq!(
        Folder::new("notice-new").open().upgrade_notice().unwrap(),
        None
    );
}

#[test]
fn bringing_back_the_copy_of_an_upgrade_gives_the_same_history_once() {
    let folder = Folder::new("notice-restore");
    old_file(&folder, 5, &old_rows());
    let db = folder.open();
    let settled = db.pulls_for("hk4e", "600000001").unwrap();
    let notice = db.upgrade_notice().unwrap().unwrap();
    let copy = db
        .safety_folder()
        .unwrap()
        .join(format!("{}.db", notice.safety_copy_id));
    let original = std::fs::read(&copy).unwrap();
    let same = |db: &Db| {
        let now = db.pulls_for("hk4e", "600000001").unwrap();
        assert_eq!(format!("{now:?}"), format!("{settled:?}"));
        assert_eq!(std::fs::read(&copy).unwrap(), original);
    };

    // It is upgraded again and settles the same rows, so nothing is different, and nothing is said a second time.
    db.restore_safety_copy(&notice.safety_copy_id).unwrap();
    same(&db);
    assert_eq!(db.upgrade_notice().unwrap().as_ref(), Some(&notice));
    db.dismiss_upgrade_notice().unwrap();
    db.restore_safety_copy(&notice.safety_copy_id).unwrap();
    same(&db);
    assert_eq!(db.upgrade_notice().unwrap(), None);

    // The next start finds a history of this version: no upgrade, no copy, no notice.
    let copies = db.list_safety_copies().len();
    drop(db);
    let db = folder.open();
    same(&db);
    assert_eq!(db.list_safety_copies().len(), copies);
    assert_eq!(db.upgrade_notice().unwrap(), None);
}

#[test]
fn the_copy_made_before_an_upgrade_is_never_pushed_out() {
    let folder = Folder::new("notice-rotation");
    old_file(&folder, 5, &old_rows());
    let db = folder.open();
    let id = db.upgrade_notice().unwrap().unwrap().safety_copy_id;
    for n in 0..7 {
        db.merge("hk4e", "1", 8, &[pull(&n.to_string(), "Jean")])
            .unwrap();
        db.clear_all_history().unwrap();
    }
    let copies = db.list_safety_copies();
    // The first clear took the whole upgraded history away, so its copy stays beside the newest five.
    let clears = copies.iter().filter(|c| c.reason == SafetyReason::Clear);
    assert_eq!((clears.count(), copies.len()), (6, 7));
    assert!(copies.iter().any(|c| c.id == id));
    db.restore_safety_copy(&id).unwrap();
    assert_eq!(ids(&db, "hk4e", "600000001").len(), 6);
}

#[test]
fn an_upgrade_that_was_cut_short_does_not_fill_the_disk_with_copies() {
    let folder = Folder::new("notice-again");
    old_file(&folder, 5, &old_rows());
    let backups = safety::folder(&folder.file());
    // Two starts that ended right after the copy was made.
    let start = || {
        let conn = Connection::open(folder.file()).unwrap();
        safety::create(&conn, &backups, SafetyReason::Upgrade, None).unwrap()
    };
    let first = start();
    assert_eq!(start(), first);
    // The older version was used once more in between: this is another history.
    Connection::open(folder.file())
        .unwrap()
        .execute("DELETE FROM pulls WHERE id = '7'", [])
        .unwrap();
    let db = folder.open();
    let copies = db.list_safety_copies();
    assert_eq!(copies.len(), 2);
    let notice = db.upgrade_notice().unwrap().unwrap();
    assert_ne!(notice.safety_copy_id, first);
    assert!(copies.iter().any(|c| c.id == notice.safety_copy_id));
    let left = std::fs::read_dir(&backups).unwrap().count();
    assert_eq!(left, 2, "and no unfinished file");
}

#[test]
fn nothing_is_deleted_when_no_safety_copy_can_be_made() {
    let folder = Folder::new("no-copy");
    let db = folder.open();
    db.merge("hk4e", "1", 8, &[pull("1", "Jean")]).unwrap();
    // A file where the folder should be.
    std::fs::write(folder.0.join("backups"), "x").unwrap();
    assert!(db.clear_all_history().is_err());
    assert!(db.delete_account(Game::Hk4e, "1").is_err());
    assert_eq!(ids(&db, "hk4e", "1"), ["1"]);
}

pub(crate) use {foreign::everything, random::world::Random, safety_copies::save};

/// A nickname, download marks, coverage, a gap answer and an import that can still be undone.
pub(crate) fn earlier_history(db: &Db) {
    let day = gaps::day("2025-01-01");
    gaps::refresh(db, day + 600, gaps::pulls("301", day, 3, &[]), &gaps::ALL);
    db.set_nickname(Game::Hk4e, gaps::UID, "Traveler").unwrap();
    let stamp = db.stamp(Game::Hk4e, gaps::UID).unwrap().unwrap();
    let before = Between {
        from: None,
        to: day - 181 * 86_400,
    };
    db.answer(stamp, before, Missing::Nothing).unwrap();
    let [account] = file("700000009", 8, vec![pull("1", "Slingshot")]);
    db.save_file(vec![FileAccount::of(account)], &[]).unwrap();
}

mod at_once;
mod faults;
mod foreign;
mod gap_answers;
mod gaps;
mod random;
mod read_again;
mod safety_copies;
mod speed;
mod upgrade;
mod way_back;
