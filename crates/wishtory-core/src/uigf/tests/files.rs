//! What becomes of the rows of a file: that no pull is lost, none is saved twice, and none changes its place.

use super::*;
use crate::pull_id;

const UID: &str = "800000009";
const SECOND: &str = "2024-01-05 03:04:05";

/// A file of another tool, or of Wishtory with `app` as its name.
fn file_of(app: &str, uid: &str, rows: &Value) -> String {
    json!({
        "info": {"export_timestamp": 1, "export_app": app, "export_app_version": "0.8.1", "version": "v4.2"},
        "hk4e": [{"uid": uid, "timezone": 8, "lang": "en-us", "list": rows}]
    })
    .to_string()
}

fn row(id: &str, name: &str, rank: u8, time: &str) -> Value {
    json!({
        "id": id, "gacha_type": "301", "uigf_gacha_type": "301", "name": name, "item_type": "Weapon",
        "rank_type": rank.to_string(), "time": time, "item_id": "", "count": "1"
    })
}

fn names(db: &Db, uid: &str) -> Vec<String> {
    let pulls = db.pulls_for("hk4e", uid).unwrap();
    pulls.into_iter().map(|p| p.name).collect()
}

/// An id Wishtory 0.8.1 gave a row of a Paimon.moe file; written down from that version.
fn made(place: u32) -> String {
    // For the UID, second and pool above.
    format!("7304874609111952{place:03}")
}

fn from_the_game(id: &str, name: &str, rank: u8) -> Pull {
    let mut pull = pull(id, "301", rank);
    (pull.uid, pull.time) = (UID.into(), SECOND.into());
    (pull.name, pull.item_id) = (name.into(), String::new());
    pull
}

#[test]
fn a_file_of_an_older_version_that_has_every_pull_twice_adds_each_once() {
    // Saved from a Paimon.moe file, and again from a game that ran in Japanese.
    let older = file_of(
        "Wishtory",
        UID,
        &json!([
            row(&made(0), "Cool Steel", 3, SECOND),
            row(&made(1), "Raven Bow", 3, SECOND),
            row("1704394800000000101", "冷刃", 3, SECOND),
            row("1704394800000000102", "鴉羽の弓", 3, SECOND),
            row("pmoe-weapon-event-1", "Raven Bow", 3, "2023-01-05 03:04:05"),
            row("1672858800000000103", "鴉羽の弓", 3, "2023-01-05 03:04:05"),
        ]),
    );
    let expected = ["Raven Bow", "Cool Steel", "Raven Bow"];

    // On a new PC, where nothing is saved yet.
    let empty = temp_db("twice-empty");
    let summary = import(&empty, &older).unwrap();
    assert_eq!((summary.added, summary.skipped), (3, 3));
    assert!(
        summary.warnings.iter().any(|w| w.contains("twice")),
        "{:?}",
        summary.warnings
    );
    assert_eq!(names(&empty, UID), expected);
    assert_eq!(import(&empty, &older).unwrap().added, 0);

    // Where the upgrade settled the same pulls already.
    let upgraded = temp_db("twice-upgraded");
    import(&upgraded, &older).unwrap();
    let before = format!("{:?}", upgraded.pulls_for("hk4e", UID).unwrap());
    assert_eq!(import(&upgraded, &older).unwrap().added, 0);
    assert_eq!(
        format!("{:?}", upgraded.pulls_for("hk4e", UID).unwrap()),
        before
    );

    // And where the game was asked first.
    let refreshed = temp_db("twice-refreshed");
    let real = [
        from_the_game("1704394800000000102", "Raven Bow", 3),
        from_the_game("1704394800000000101", "Cool Steel", 3),
    ];
    refreshed.merge("hk4e", UID, 8, &real).unwrap();
    assert_eq!(import(&refreshed, &older).unwrap().added, 1);
    assert_eq!(names(&refreshed, UID), expected);
}

fn paimon(keys: &[&str]) -> String {
    let rows: Vec<Value> = keys
        .iter()
        .map(|key| json!({"type": "weapon", "code": "301", "id": key, "time": SECOND, "pity": 1}))
        .collect();
    json!({"wish-uid": UID, "wish-counter-character-event": {"pulls": rows}}).to_string()
}

#[test]
fn a_paimon_file_read_again_brings_back_the_item_an_older_version_left_out() {
    // It skipped the item it did not know and did not count it, so every id after that place is one lower.
    let db = temp_db("left-out");
    let older = ["Cool Steel", "Slingshot", "Raven Bow", "Magic Guide"];
    let rows: Vec<Value> = older
        .iter()
        .zip(0..)
        .map(|(name, place)| row(&made(place), name, 3, SECOND))
        .collect();
    import(&db, &file_of("Wishtory", UID, &json!(rows))).unwrap();
    assert_eq!(names(&db, UID), older);

    let file = paimon(&[
        "cool_steel",
        "slingshot",
        "brand_new_hero",
        "raven_bow",
        "magic_guide",
    ]);
    let summary = import(&db, &file).unwrap();
    assert_eq!((summary.added, summary.skipped), (1, 0));
    let expected = [
        "Cool Steel",
        "Slingshot",
        "Brand New Hero",
        "Raven Bow",
        "Magic Guide",
    ];
    assert_eq!(names(&db, UID), expected);
    // And a third time.
    assert_eq!(import(&db, &file).unwrap().added, 0);
    assert_eq!(names(&db, UID), expected);
}

#[test]
fn a_number_of_our_own_that_begins_like_the_games_does_not_double_a_pull() {
    // Found by playing two thousand random histories: this happens to one second in twenty thousand.
    let db = temp_db("alike");
    let uid = (800_000_000..)
        .map(|uid: u32| uid.to_string())
        .find(|uid| pull_id::own(Game::Hk4e, uid, "301", SECOND, 0).starts_with("17043"))
        .unwrap();
    let file = paimon(&["cool_steel", "raven_bow"]).replace(UID, &uid);
    assert_eq!(import(&db, &file).unwrap().added, 2);
    let rows = json!([
        row("1704394800000000101", "Cool Steel", 3, SECOND),
        row("1704394800000000102", "Raven Bow", 3, SECOND),
    ]);
    assert_eq!(import(&db, &file_of("f", &uid, &rows)).unwrap().added, 0);
    assert_eq!(names(&db, &uid), ["Cool Steel", "Raven Bow"]);
}

#[test]
fn rows_that_share_an_id_or_have_none_are_all_saved_and_only_once() {
    let db = temp_db("shared-ids");
    let later = "2024-01-06 03:04:05";
    // A tool that counts from 1 for every wish.
    let file = file_of(
        "other",
        UID,
        &json!([
            row("1", "Cool Steel", 3, SECOND),
            row("2", "Raven Bow", 3, SECOND),
            row("1", "Slingshot", 3, later),
            row("2", "Magic Guide", 3, later),
            row("", "Harbinger of Dawn", 3, later),
            row("0", "Debate Club", 3, later),
        ]),
    );
    let expected = [
        "Cool Steel",
        "Raven Bow",
        "Slingshot",
        "Magic Guide",
        "Harbinger of Dawn",
        "Debate Club",
    ];
    let summary = import(&db, &file).unwrap();
    assert_eq!((summary.added, summary.skipped), (6, 0));
    assert_eq!(names(&db, UID), expected);
    let saved = format!("{:?}", db.pulls_for("hk4e", UID).unwrap());
    assert_eq!(import(&db, &file).unwrap().added, 0);
    assert_eq!(format!("{:?}", db.pulls_for("hk4e", UID).unwrap()), saved);
    // Another file that counts from 1 as well.
    let last = "2024-01-07 03:04:05";
    let another = file_of(
        "other",
        UID,
        &json!([
            row("1", "Slingshot", 3, last),
            row("2", "Cool Steel", 3, last)
        ]),
    );
    assert_eq!(import(&db, &another).unwrap().added, 2);
    assert_eq!(import(&db, &another).unwrap().added, 0);
    assert_eq!(import(&db, &file).unwrap().added, 0);
    assert_eq!(names(&db, UID)[6..], ["Slingshot", "Cool Steel"]);
    // On another PC the pulls get the same ids.
    let other = temp_db("shared-ids-2");
    import(&other, &file).unwrap();
    assert_eq!(
        format!("{:?}", other.pulls_for("hk4e", UID).unwrap()),
        saved
    );
}

#[test]
fn a_file_with_the_newest_pulls_first_keeps_the_order_they_were_made_in() {
    let db = temp_db("newest-first");
    let file = file_of(
        "other",
        UID,
        &json!([
            row("", "Magic Guide", 3, "2024-01-06 03:04:05"),
            row("", "Slingshot", 3, SECOND),
            row("", "Raven Bow", 3, SECOND),
            row("", "Cool Steel", 3, SECOND),
        ]),
    );
    import(&db, &file).unwrap();
    assert_eq!(
        names(&db, UID),
        ["Cool Steel", "Raven Bow", "Slingshot", "Magic Guide"]
    );
}

#[test]
fn ids_a_spreadsheet_rounded_do_not_lose_a_ten_pull() {
    // The last digits are gone, so all ten have one id. Each is still a pull.
    let items = ["Cool Steel", "Raven Bow", "Slingshot", "Magic Guide"];
    let rows: Vec<Value> = (0..10)
        .map(|at| row("1704394800000000000", items[at % 4], 3, SECOND))
        .collect();
    let db = temp_db("rounded");
    let file = file_of("other", UID, &json!(rows));
    let summary = import(&db, &file).unwrap();
    assert_eq!((summary.added, summary.skipped), (10, 0));
    assert_eq!(
        names(&db, UID)[..5],
        [
            "Cool Steel",
            "Raven Bow",
            "Slingshot",
            "Magic Guide",
            "Cool Steel"
        ]
    );
    assert_eq!(import(&db, &file).unwrap().added, 0);
    // The game knows them all, and nothing is there twice afterwards.
    let real: Vec<Pull> = (0..10)
        .map(|at| from_the_game(&format!("17043948000000001{at:02}"), items[at % 4], 3))
        .collect();
    assert_eq!(db.merge("hk4e", UID, 8, &real).unwrap(), 0);
    assert_eq!(names(&db, UID).len(), 10);
}

#[test]
fn a_pull_listed_twice_in_a_file_is_saved_once_and_counted() {
    let db = temp_db("listed-twice");
    let same = row("1704394800000000101", "Cool Steel", 3, SECOND);
    let file = file_of("other", UID, &json!([same, same]));
    let summary = import(&db, &file).unwrap();
    assert_eq!((summary.added, summary.skipped), (1, 1));
    assert!(summary.warnings[0].contains("more than once"));
}

#[test]
fn a_file_that_names_another_item_under_an_id_of_the_game_changes_nothing() {
    let db = temp_db("contradiction");
    let id = "1704394800000000101";
    import(
        &db,
        &file_of("one", UID, &json!([row(id, "Cool Steel", 3, SECOND)])),
    )
    .unwrap();
    let summary = import(
        &db,
        &file_of("two", UID, &json!([row(id, "Raven Bow", 3, SECOND)])),
    )
    .unwrap();
    assert_eq!((summary.added, summary.skipped), (0, 1));
    assert!(
        summary.warnings[0].contains("same id"),
        "{:?}",
        summary.warnings
    );
    assert_eq!(names(&db, UID), ["Cool Steel"]);
}

#[test]
fn a_file_cannot_add_a_copy_the_games_complete_list_does_not_have() {
    use crate::db::{AccountPulls, Download, SyncMarks};
    let db = temp_db("settled");
    let download = |db: &Db| {
        let account = AccountPulls {
            game: Game::Hk4e,
            uid: UID.into(),
            tz: 8,
            pulls: vec![from_the_game("1704394800000000101", "Cool Steel", 3)],
        };
        let marks = SyncMarks::from([("301".into(), "1704394800000000101".into())]);
        db.save_download(&Download::of(db, account, &marks))
            .unwrap()
    };
    let file = paimon(&["cool_steel", "cool_steel"]);
    // First the file, then the game: the second copy goes, and the refresh says so.
    assert_eq!(import(&db, &file).unwrap().added, 2);
    assert_eq!(download(&db).repeats_removed, 1);
    // From then on neither changes anything.
    for _ in 0..2 {
        let summary = import(&db, &file).unwrap();
        assert_eq!((summary.added, summary.skipped), (0, 1));
        assert!(
            summary.warnings[0].contains("game's own history"),
            "{:?}",
            summary.warnings
        );
        let saved = download(&db);
        assert_eq!((saved.added.len(), saved.repeats_removed), (0, 0));
    }
    assert_eq!(names(&db, UID), ["Cool Steel"]);
    // Nobody can say it of a second the game was never asked about.
    let earlier = paimon(&["cool_steel", "cool_steel"]).replace("2024-01-05", "2024-01-04");
    assert_eq!(import(&db, &earlier).unwrap().added, 2);
}

#[test]
fn our_own_file_is_the_same_history_again() {
    let a = temp_db("same-a");
    // An account an older version let through, items no catalog knows with a language and a key of their own, rows
    // without an id, and a second that two sources know differently.
    let rows = json!([
        row("1704394800000000101", "Cool Steel", 3, SECOND),
        row("", "Cool Steel", 3, SECOND),
        row("", "Raven Bow", 3, SECOND),
        {"id": "1704481200000000101", "gacha_type": "400", "name": "Ganz Neu", "item_type": "Figur",
         "rank_type": "5", "time": "2024-01-06 03:04:05", "item_id": "brand_new_hero", "lang": "de-de"},
    ]);
    for uid in ["12345", "0123456789"] {
        import(&a, &file_of("Wishtory", uid, &rows)).unwrap();
    }
    let text = export(&a, ExportFormat::Uigf4, None, None).unwrap().0;
    let b = temp_db("same-b");
    let summary = import(&b, &text).unwrap();
    assert_eq!((summary.added, summary.skipped), (8, 0), "{summary:?}");
    for uid in ["12345", "0123456789"] {
        let of = |db: &Db| format!("{:?}", db.pulls_for("hk4e", uid).unwrap());
        assert_eq!(of(&b), of(&a));
        assert!(of(&a).contains("brand_new_hero") && of(&a).contains("de-de"));
    }
    // A file of somebody else with such a UID stays out.
    let other = import(&b, &file_of("other", "54321", &rows)).unwrap();
    assert_eq!((other.added, other.skipped), (0, 4));
}
