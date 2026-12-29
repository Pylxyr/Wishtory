//! What becomes of the rows of a file: that no pull is lost, none is saved twice, and none changes its place.

use super::*;
use crate::{pull_id, uigf::import::after_saving};
use std::panic::{AssertUnwindSafe, catch_unwind};

pub(super) const UID: &str = "800000009";
pub(super) const SECOND: &str = "2024-01-05 03:04:05";

/// A file of another tool, or of Wishtory with `app` as its name.
pub(super) fn file_of(app: &str, uid: &str, rows: &Value) -> String {
    json!({
        "info": {"export_timestamp": 1, "export_app": app, "export_app_version": "0.8.1", "version": "v4.2"},
        "hk4e": [{"uid": uid, "timezone": 8, "lang": "en-us", "list": rows}]
    })
    .to_string()
}

pub(super) fn row(id: &str, name: &str, rank: u8, time: &str) -> Value {
    json!({
        "id": id, "gacha_type": "301", "uigf_gacha_type": "301", "name": name, "item_type": "Weapon",
        "rank_type": rank.to_string(), "time": time, "item_id": "", "count": "1"
    })
}

pub(super) fn names(db: &Db, uid: &str) -> Vec<String> {
    let pulls = db.pulls_for("hk4e", uid).unwrap();
    pulls.into_iter().map(|p| p.name).collect()
}

/// An id Wishtory 0.8.1 gave a row of a Paimon.moe file; written down from that version.
pub(super) fn made(place: u32) -> String {
    // For the UID, second and pool above.
    format!("7304874609111952{place:03}")
}

pub(super) fn from_the_game(id: &str, name: &str, rank: u8) -> Pull {
    let mut pull = pull(id, "301", rank);
    (pull.uid, pull.time) = (UID.into(), SECOND.into());
    (pull.name, pull.item_id) = (name.into(), String::new());
    pull
}

#[test]
fn a_file_of_an_older_version_that_has_every_pull_twice_adds_each_once() {
    // Saved from a Paimon.moe file, and again from a game that ran in Japanese.
    let others = [
        "Harbinger of Dawn",
        "Slingshot",
        "Magic Guide",
        "Debate Club",
        "Skyrider Sword",
        "Emerald Orb",
        "Black Tassel",
        "Sharpshooter's Oath",
    ];
    let id = |at: usize| format!("17043948000000001{:02}", at + 3);
    let mut on_the_second_banner =
        row("1672945200000000104", "Slingshot", 3, "2023-01-06 03:04:05");
    on_the_second_banner["gacha_type"] = "400".into();
    let of_the_ten = others.iter().enumerate();
    let mut rows: Vec<Value> = of_the_ten
        .map(|(at, name)| row(&id(at), name, 3, SECOND))
        .collect();
    let saved_twice = json!([
        row(&made(0), "Cool Steel", 3, SECOND),
        row(&made(1), "Raven Bow", 3, SECOND),
        row("1704394800000000101", "冷刃", 3, SECOND),
        row("1704394800000000102", "鴉羽の弓", 3, SECOND),
        row("pmoe-weapon-event-1", "Raven Bow", 3, "2023-01-05 03:04:05"),
        row("1672858800000000103", "鴉羽の弓", 3, "2023-01-05 03:04:05"),
        // The second character banner, which it did not know to be the same wish.
        row(
            "pmoe-character-event-2",
            "Slingshot",
            3,
            "2023-01-06 03:04:05"
        ),
        on_the_second_banner,
    ]);
    rows.extend(saved_twice.as_array().unwrap().iter().cloned());
    let older = file_of("Wishtory", UID, &json!(rows));
    let mut expected = vec!["Raven Bow", "Slingshot", "Cool Steel", "Raven Bow"];
    expected.extend(others);

    // On a new PC, where nothing is saved yet.
    let empty = temp_db("twice-empty");
    let summary = import(&empty, &older).unwrap();
    assert_eq!((summary.added, summary.skipped), (12, 4));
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
    let of_the_ten = others.iter().enumerate();
    let mut real: Vec<Pull> = of_the_ten
        .map(|(at, name)| from_the_game(&id(at), name, 3))
        .collect();
    real.push(from_the_game("1704394800000000102", "Raven Bow", 3));
    real.push(from_the_game("1704394800000000101", "Cool Steel", 3));
    refreshed.merge("hk4e", UID, 8, &real).unwrap();
    assert_eq!(import(&refreshed, &older).unwrap().added, 2);
    assert_eq!(names(&refreshed, UID), expected);
}

#[test]
fn a_file_of_an_older_version_keeps_two_rows_under_one_name() {
    // One rounded id for a bow of a ten-pull, and one of Wishtory for the other bow, which Paimon.moe had too.
    let older = json!([
        row("1704394800000000512", "Raven Bow", 3, SECOND),
        row(&made(1), "Raven Bow", 3, SECOND),
    ]);
    let db = temp_db("one-name");
    let summary = import(&db, &file_of("Wishtory", UID, &older)).unwrap();
    assert_eq!((summary.added, summary.skipped), (2, 0));
    assert!(summary.warnings.is_empty(), "{:?}", summary.warnings);
    assert_eq!(names(&db, UID), ["Raven Bow", "Raven Bow"]);

    // Two of one sword in a ten-pull from Paimon.moe, and one of them once more under its French name.
    let mut older = vec![
        row("5", "Épée de Favonius", 4, SECOND),
        row(&made(0), "Favonius Sword", 4, SECOND),
        row(&made(1), "Favonius Sword", 4, SECOND),
    ];
    let of_the_two = temp_db("one-name-of-two");
    let summary = import(&of_the_two, &file_of("Wishtory", UID, &json!(older))).unwrap();
    // Seven of the ten are in no source. So the one with the French name can be a third.
    assert_eq!((summary.added, summary.skipped), (2, 0));
    let warning = &summary.warnings[0];
    assert!(warning.contains("1 pull of UID"), "{warning}");
    assert!(
        warning.contains("no source has the whole ten-pull"),
        "{warning}"
    );
    assert_eq!(names(&of_the_two, UID).len(), 3);
    assert_eq!(doubts(&of_the_two), 1);
    // With all ten there, it is one of the two.
    older.extend((2..10).map(|place| row(&made(place), "Raven Bow", 3, SECOND)));
    let db = temp_db("one-name-of-two-in-ten");
    let summary = import(&db, &file_of("Wishtory", UID, &json!(older))).unwrap();
    assert_eq!((summary.added, summary.skipped), (10, 1));
}

#[test]
fn a_file_of_an_older_version_counts_a_pull_of_two_tools_once() {
    // As the upgrade of the same history does.
    let older = json!([
        row("1", "Lance-pierres", 3, SECOND),
        row("1704394800000000101", "Slingshot", 3, SECOND),
    ]);
    let db = temp_db("two-tools");
    let summary = import(&db, &file_of("Wishtory", UID, &older)).unwrap();
    assert_eq!((summary.added, summary.skipped), (1, 1));
    assert!(
        summary.warnings[0].contains("two sources"),
        "{:?}",
        summary.warnings
    );
    let pulls = db.pulls_for("hk4e", UID).unwrap();
    assert_eq!(pulls[0].id, "1704394800000000101");
    // Another tool may have two pulls there for all we know.
    let db = temp_db("two-tools-of-another");
    import(&db, &file_of("other", UID, &older)).unwrap();
    assert_eq!((names(&db, UID).len(), doubts(&db)), (2, 1));
}

#[test]
fn the_name_counts_in_a_file_of_an_older_version_when_the_number_is_another_items() {
    let mut mixed = row("1", "Slingshot", 3, SECOND);
    mixed["item_id"] = "10000003".into();
    let rows = json!([mixed]);
    let db = temp_db("wrong-number");
    import(&db, &file_of("Wishtory", UID, &rows)).unwrap();
    assert_eq!(names(&db, UID), ["Slingshot"]);
    // In a file of another tool the number counts.
    let db = temp_db("wrong-number-of-another");
    import(&db, &file_of("other", UID, &rows)).unwrap();
    assert_eq!(names(&db, UID), ["Jean"]);
}

pub(super) fn paimon(keys: &[&str]) -> String {
    let rows: Vec<Value> = keys
        .iter()
        .map(|key| json!({"type": "weapon", "code": "301", "id": key, "time": SECOND, "pity": 1}))
        .collect();
    json!({"wish-uid": UID, "wish-counter-character-event": {"pulls": rows}}).to_string()
}

/// How many saved pulls may be another one once more.
pub(super) fn doubts(db: &Db) -> usize {
    let notes = db.notes_for(Game::Hk4e, UID).unwrap();
    notes.values().filter(|note| note.maybe_twice).count()
}

#[test]
fn a_paimon_file_read_again_brings_back_the_item_an_older_version_left_out() {
    // It skipped the item it did not know and did not count it, so every id after that place is one lower.
    let db = temp_db("left-out");
    let expected = [
        "Cool Steel",
        "Slingshot",
        "Brand New Hero",
        "Raven Bow",
        "Magic Guide",
        "Black Tassel",
        "Emerald Orb",
        "Debate Club",
        "Skyrider Sword",
        "Harbinger of Dawn",
    ];
    let older: Vec<&str> = expected
        .iter()
        .copied()
        .filter(|name| *name != "Brand New Hero")
        .collect();
    let rows: Vec<Value> = older
        .iter()
        .zip(0..)
        .map(|(name, place)| row(&made(place), name, 3, SECOND))
        .collect();
    import(&db, &file_of("Wishtory", UID, &json!(rows))).unwrap();
    assert_eq!(names(&db, UID), older);

    let keys = expected.map(|name| name.to_lowercase().replace(' ', "_"));
    let file = paimon(&keys.each_ref().map(String::as_str));
    let summary = import(&db, &file).unwrap();
    assert_eq!((summary.added, summary.skipped), (1, 0));
    assert_eq!(names(&db, UID), expected);
    // And a third time.
    assert_eq!(import(&db, &file).unwrap().added, 0);
    assert_eq!(names(&db, UID), expected);
}

#[test]
fn a_number_of_our_own_that_begins_like_the_games_does_not_double_a_pull() {
    // Found by playing two thousand random histories: this happens to one second in twenty thousand.
    let db = temp_db("alike");
    let uid = (800_000_000..900_000_000)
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
fn two_wishes_of_one_pool_show_together_that_a_file_has_the_newest_pulls_first() {
    let mut second_banner = row("", "Slingshot", 3, "2024-01-04 03:04:05");
    second_banner["gacha_type"] = "400".into();
    let rows = json!([
        row("", "Raven Bow", 3, SECOND),
        row("", "Cool Steel", 3, SECOND),
        second_banner,
    ]);
    let db = temp_db("newest-first-in-a-pool");
    import(&db, &file_of("other", UID, &rows)).unwrap();
    assert_eq!(names(&db, UID), ["Slingshot", "Cool Steel", "Raven Bow"]);
}

#[test]
fn a_file_with_one_wish_after_the_other_and_the_newest_first_keeps_the_order_too() {
    // The first list ends before the last one begins, so the ends of the file say the opposite of what is true.
    let of = |wish: &str, name: &str, time: &str| {
        let mut row = row("", name, 3, time);
        (row["gacha_type"], row["uigf_gacha_type"]) = (wish.into(), wish.into());
        row
    };
    let rows = json!([
        of("200", "Slingshot", SECOND),
        of("200", "Raven Bow", SECOND),
        of("200", "Cool Steel", "2024-01-04 03:04:05"),
        of("301", "Magic Guide", "2024-02-06 03:04:05"),
        of("301", "Debate Club", "2024-02-05 03:04:05"),
        of("301", "Cool Steel", "2024-02-05 03:04:05"),
    ]);
    let expected = [
        "Cool Steel",
        "Raven Bow",
        "Slingshot",
        "Cool Steel",
        "Debate Club",
        "Magic Guide",
    ];
    let db = temp_db("wish-after-wish");
    import(&db, &file_of("other", UID, &rows)).unwrap();
    assert_eq!(names(&db, UID), expected);

    // The same in a Paimon.moe file, where a wish may have been made only once.
    let list = |rows: &[(&str, &str)]| {
        let of = |(key, time): &(&str, &str)| json!({"type": "weapon", "id": key, "time": time, "pity": 1});
        json!({"pulls": rows.iter().map(of).collect::<Vec<_>>()})
    };
    let file = json!({
        "wish-uid": UID,
        "wish-counter-standard": list(&[("slingshot", SECOND), ("raven_bow", SECOND)]),
        "wish-counter-character-event": list(&[
            ("magic_guide", "2024-02-06 03:04:05"),
            ("debate_club", "2024-02-05 03:04:05"),
            ("cool_steel", "2024-02-05 03:04:05"),
        ]),
    });
    let db = temp_db("paimon-newest-first");
    import(&db, &file.to_string()).unwrap();
    assert_eq!(names(&db, UID), expected[1..]);
}

#[test]
fn ids_that_fall_while_time_goes_on_do_not_turn_a_ten_pull_around() {
    // A tool that numbers its list from the newest pull on.
    let rows = json!([
        row("4", "Magic Guide", 3, "2024-01-04 03:04:05"),
        row("3", "Cool Steel", 3, SECOND),
        row("2", "Raven Bow", 3, SECOND),
        row("1", "Slingshot", 3, "2024-01-06 03:04:05"),
    ]);
    let expected = ["Magic Guide", "Cool Steel", "Raven Bow", "Slingshot"];
    let db = temp_db("falling-ids");
    let file = file_of("other", UID, &rows);
    assert_eq!(import(&db, &file).unwrap().added, 4);
    assert_eq!(names(&db, UID), expected);
    assert_eq!(import(&db, &file).unwrap().added, 0);
    // With the newest first as well, and after a file without ids.
    let mut turned = rows.as_array().unwrap().clone();
    turned.reverse();
    let db = temp_db("falling-ids-2");
    import(&db, &paimon(&["cool_steel", "raven_bow"])).unwrap();
    let file = file_of("other", UID, &json!(turned));
    assert_eq!(import(&db, &file).unwrap().added, 2);
    assert_eq!(names(&db, UID), expected);
    // The numbers of a shorter wish are all in the longer one too, except those of its first pulls.
    let mut two_wishes = vec![
        row("5", "Magic Guide", 3, "2024-01-03 03:04:05"),
        row("4", "Slingshot", 3, "2024-01-03 03:04:05"),
    ];
    two_wishes.extend((1..=3).rev().map(|id| {
        let day = format!("2024-01-{:02} 03:04:05", 10 - id);
        row(&id.to_string(), "Cool Steel", 3, &day)
    }));
    two_wishes.extend((1..=3).rev().map(|id| {
        let day = format!("2024-01-{:02} 03:04:05", 20 - id);
        let mut row = row(&id.to_string(), "Raven Bow", 3, &day);
        (row["gacha_type"], row["uigf_gacha_type"]) = ("302".into(), "302".into());
        row
    }));
    let db = temp_db("falling-ids-3");
    import(&db, &file_of("other", UID, &json!(two_wishes))).unwrap();
    assert_eq!(names(&db, UID)[..2], ["Magic Guide", "Slingshot"]);
}

#[test]
fn an_item_number_of_zero_is_none_and_the_name_counts() {
    let db = temp_db("zero-item");
    let mut jean = row("", "Jean", 5, SECOND);
    jean["item_id"] = "0".into();
    import(&db, &file_of("other", UID, &json!([jean]))).unwrap();
    assert_eq!(db.pulls_for("hk4e", UID).unwrap()[0].item_id, "10000003");
    // So the game's record of the same pull is not taken for another one.
    let real = "1704394800000000101";
    let of_the_game = from_the_game(real, "Jean", 5);
    db.merge("hk4e", UID, 8, &[of_the_game]).unwrap();
    let pulls = db.pulls_for("hk4e", UID).unwrap();
    assert_eq!(pulls.iter().map(|p| &p.id).collect::<Vec<_>>(), [real]);
}

#[test]
fn a_time_that_cannot_be_right_is_left_out_and_an_id_that_cannot_is_replaced() {
    let db = temp_db("impossible");
    let long = "7".repeat(100_000);
    let rows = json!([
        row("1", "Cool Steel", 3, SECOND),
        row("2", "Cool Steel", 3, "0024-01-05 03:04:05"),
        row("3", "Cool Steel", 3, "2124-01-05 03:04:05"),
        // One that would have five digits in its year on the clock of the account.
        row("4", "Cool Steel", 3, "9999-12-31T23:59:59Z"),
        row(&long, "Raven Bow", 3, SECOND),
    ]);
    let summary = import(&db, &file_of("other", UID, &rows)).unwrap();
    assert_eq!((summary.added, summary.skipped), (2, 3));
    assert!(
        summary.warnings[0].contains("cannot be right"),
        "{:?}",
        summary.warnings
    );
    assert_eq!(names(&db, UID), ["Cool Steel", "Raven Bow"]);
    let pulls = db.pulls_for("hk4e", UID).unwrap();
    assert!(pulls.iter().all(|p| p.id.len() <= 19 && p.time == SECOND));
    // The same in a Paimon.moe file.
    let paimon = paimon(&["cool_steel"]).replace("2024-", "2124-");
    assert_eq!(import(&db, &paimon).unwrap().added, 0);
}

#[test]
fn a_file_that_does_not_name_its_clock_is_on_the_servers() {
    // Saved from a tool that writes the times of an American account on Asia's clock, and says so.
    let uid = "600000009";
    let on_asias = |rows: &Value| file_of("other", uid, rows);
    let (first, later) = ("2024-01-06 03:04:05", "2024-01-08 03:04:05");
    let times = |db: &Db| -> Vec<String> {
        let pulls = db.pulls_for("hk4e", uid).unwrap();
        pulls.into_iter().map(|p| p.time).collect()
    };
    // Two pulls on the server's own clock, thirteen hours behind: the saved one or another, and a new one.
    for (tag, known) in [
        ("known", "2024-01-05 14:04:05"),
        ("other", "2024-01-05 13:00:00"),
    ] {
        let new = "2024-01-07 14:04:05";
        let list = json!([
            row("", "Cool Steel", 3, known),
            row("", "Raven Bow", 3, new)
        ]);
        let mut unstated: Value = serde_json::from_str(&file_of("third", uid, &list)).unwrap();
        unstated["hk4e"][0]
            .as_object_mut()
            .unwrap()
            .remove("timezone");
        let paimon = json!({"wish-uid": uid, "wish-counter-character-event": {"pulls": [
            {"type": "weapon", "code": "301", "id": "cool_steel", "time": known, "pity": 1},
            {"type": "weapon", "code": "301", "id": "raven_bow", "time": new, "pity": 1},
        ]}});
        for (kind, file) in [("uigf", unstated), ("paimon", paimon)] {
            let db = temp_db(&format!("unnamed-clock-{tag}-{kind}"));
            import(&db, &on_asias(&json!([row("", "Cool Steel", 3, first)]))).unwrap();
            let added = import(&db, &file.to_string()).unwrap().added;
            let expected = if tag == "known" {
                vec![first, later]
            } else {
                vec!["2024-01-06 02:00:00", first, later]
            };
            assert_eq!(
                (added, times(&db)),
                (
                    expected.len() - 1,
                    expected.iter().map(ToString::to_string).collect()
                ),
                "{tag} {kind}"
            );
        }
    }
}

#[test]
fn the_times_of_a_file_are_on_the_clock_its_pulls_show_else_on_the_one_it_states() {
    // Two pulls of a European account. The tool states Asia's clock, seven hours ahead: rightly, or because it always
    // does.
    let uid = "700000009";
    let january = ("1704420000000000101", "2024-01-05 03:04:05");
    let march = ("1709604000000000102", "2024-03-05 03:04:05");
    let (on_asias, on_the_servers) = ("2024-01-05 10:04:05", january.1);
    let of_the_game = |(id, time): (&str, &str)| {
        let mut pull = from_the_game(id, "Cool Steel", 3);
        (pull.uid, pull.time) = (uid.into(), time.into());
        pull
    };
    let both = [january.1, march.1];
    for (case, id, written, game, expected) in [
        ("the game has the pull", "", on_asias, january, &both[..1]),
        (
            "the game has it on its own clock",
            "",
            on_the_servers,
            january,
            &both[..1],
        ),
        (
            "the id begins with the hour",
            january.0,
            on_asias,
            march,
            &both[..],
        ),
        (
            "the id begins with another hour",
            january.0,
            on_the_servers,
            march,
            &both[..],
        ),
        ("nothing shows it", "", on_asias, march, &both[..]),
    ] {
        for file_first in [true, false] {
            let db = temp_db("clock-of-a-file");
            let file = file_of("other", uid, &json!([row(id, "Cool Steel", 3, written)]));
            if file_first {
                import(&db, &file).unwrap();
            }
            db.merge("hk4e", uid, 1, &[of_the_game(game)]).unwrap();
            import(&db, &file).unwrap();
            let pulls = db.pulls_for("hk4e", uid).unwrap();
            let times: Vec<&str> = pulls.iter().map(|p| p.time.as_str()).collect();
            assert_eq!(times, expected, "{case}, the file first: {file_first}");
        }
    }
    // Neither the stated clock nor the one the account is saved with, but the server's.
    let db = temp_db("clock-of-a-third");
    let honest = file_of("other", uid, &json!([row("", "Raven Bow", 3, on_asias)]));
    import(&db, &honest).unwrap();
    let mistaken = json!([row(march.0, "Cool Steel", 3, march.1)]);
    import(&db, &file_of("other", uid, &mistaken)).unwrap();
    db.merge("hk4e", uid, 1, &[of_the_game(march)]).unwrap();
    let pulls = db.pulls_for("hk4e", uid).unwrap();
    let times: Vec<&str> = pulls.iter().map(|p| p.time.as_str()).collect();
    assert_eq!(times, both);
    // The first file of an account already tells on which clock the account is.
    let db = temp_db("clock-of-the-first-file");
    let file = file_of(
        "other",
        uid,
        &json!([row(january.0, "Cool Steel", 3, on_the_servers)]),
    );
    let summary = import(&db, &file).unwrap();
    assert_eq!(db.timezone_of(Game::Hk4e, uid).unwrap(), Some(1));
    assert_eq!(summary.warnings.len(), 1, "{:?}", summary.warnings);
}

#[test]
fn a_file_that_knows_both_names_of_an_item_shows_that_two_rows_are_one_pull() {
    let db = temp_db("both-names");
    // A ten-pull with two of a new hero. One tool has only the Japanese name, the next the number with the English one,
    // and the third the number with the Japanese one. Only the third has all ten.
    let part = |count: usize, name: &str, number: &str| -> Value {
        let row = |place: usize| match place {
            1 | 2 => {
                let mut row = row("", name, 5, SECOND);
                row["item_id"] = number.into();
                row
            }
            _ => row("", "Cool Steel", 3, SECOND),
        };
        (0..count).map(row).collect()
    };
    let number = "10009998";
    let files = [
        part(7, "新しい英雄", ""),
        part(7, "Brand New Hero", number),
        part(10, "新しい英雄", number),
    ];
    let heroes = |db: &Db| {
        let names = names(db, UID);
        names.iter().filter(|name| *name != "Cool Steel").count()
    };
    import(&db, &file_of("one", UID, &files[0])).unwrap();
    import(&db, &file_of("two", UID, &files[1])).unwrap();
    assert_eq!(heroes(&db), 4, "nobody can tell yet");
    import(&db, &file_of("three", UID, &files[2])).unwrap();
    assert_eq!((names(&db, UID).len(), heroes(&db)), (10, 2));
    for file in &files {
        assert_eq!(import(&db, &file_of("again", UID, file)).unwrap().added, 0);
    }
    assert_eq!(names(&db, UID).len(), 10);
    // The same when both names are saved beside a third one, which the game gave with its own ids.
    let db = temp_db("three-names");
    let real: Vec<String> = (101..=110)
        .map(|n| format!("1704394800000000{n}"))
        .collect();
    let of_the_game = real.iter().take(7).zip(0..);
    let of_the_game = of_the_game.map(|(id, place)| match place {
        1 | 2 => from_the_game(id, "새로운 영웅", 5),
        _ => from_the_game(id, "Cool Steel", 3),
    });
    db.merge("hk4e", UID, 8, &of_the_game.collect::<Vec<_>>())
        .unwrap();
    for file in [part(7, "Brand New Hero", ""), part(7, "新しい英雄", number)] {
        import(&db, &file_of("one", UID, &file)).unwrap();
    }
    assert_eq!(heroes(&db), 6, "nobody can tell yet");
    let mut all = part(10, "Brand New Hero", number);
    for (row, id) in all.as_array_mut().unwrap().iter_mut().zip(&real) {
        row["id"] = id.as_str().into();
    }
    import(&db, &file_of("three", UID, &all)).unwrap();
    assert_eq!((names(&db, UID).len(), heroes(&db)), (10, 2));
}

/// The bundled catalog with a new hero and a new sword, by all the names the tests below call them.
pub(super) fn that_knows_the_hero() -> Arc<Catalog> {
    let mut catalog = Catalog::bundled();
    let jean = catalog.items.iter().find(|i| i.id == "10000003").unwrap();
    let mut hero = jean.clone();
    (hero.id, hero.name) = ("10009998".into(), "Brand New Hero".into());
    hero.aliases = vec!["新しい英雄".into(), "새로운 영웅".into()];
    hero.paimon_key = Some("brand_new_hero".into());
    catalog.items.push(hero);
    let steel = catalog.items.iter().find(|i| i.name == "Cool Steel");
    let mut sword = steel.unwrap().clone();
    (sword.id, sword.name) = ("19998".into(), "Brand New Sword".into());
    sword.aliases = vec!["新しい剣".into()];
    catalog.items.push(sword);
    Arc::new(catalog)
}

#[test]
fn a_ten_pull_two_tools_have_numbered_keeps_its_order() {
    // Each tool counts from its own beginning, and neither knows the new items by the names the other one has.
    let ten = |first: usize, hero: &str, sword: &str| {
        let mut items = ["Slingshot"; 10];
        (items[0], items[1], items[2]) = ("Raven Bow", hero, sword);
        let rows: Vec<Value> = (first..)
            .zip(items)
            .map(|(id, name)| row(&id.to_string(), name, 3, SECOND))
            .collect();
        file_of("other", UID, &json!(rows))
    };
    let japanese = ("新しい英雄", "新しい剣");
    let english = ("Brand New Hero", "Brand New Sword");
    // The second time the numbers get longer in the middle, the third time they begin lower than the saved ones.
    for (one, two) in [(72, 72), (72, 98), (98, 72)] {
        let files = [
            ten(one, japanese.0, japanese.1),
            ten(two, english.0, english.1),
        ];
        for again in [0, 1] {
            let db = temp_db("two-numberings");
            for file in files.iter().chain(&files[..again]) {
                import(&db, file).unwrap();
                let saved = names(&db, UID);
                assert_eq!(import(&db, file).unwrap().added, 0);
                assert_eq!(names(&db, UID), saved);
            }
            assert_eq!(names(&db, UID).len(), 12, "nobody can tell yet");
            db.use_catalog(that_knows_the_hero()).unwrap();
            let mut expected = ["Slingshot"; 10];
            expected[..3].copy_from_slice(&["Raven Bow", "Brand New Hero", "Brand New Sword"]);
            assert_eq!(names(&db, UID), expected, "{one} {two} {again}");
            for file in &files {
                assert_eq!(import(&db, file).unwrap().added, 0);
                assert_eq!(names(&db, UID), expected, "{one} {two} {again}");
            }
        }
    }
}

#[test]
fn a_ten_pull_keeps_two_of_a_new_item_in_their_places_whatever_every_source_calls_it() {
    let hero = |id: &str, item_id: &str, name: &str| {
        let mut row = row(id, name, 5, SECOND);
        row["item_id"] = item_id.into();
        row
    };
    let ten = |ids: &[String], item_id: &str, name: &str| {
        let rows = ids.iter().zip(1..).map(|(id, place)| match place {
            1 | 3 => hero(id, item_id, name),
            _ => row(id, "Raven Bow", 3, SECOND),
        });
        file_of("other", UID, &rows.collect())
    };
    let (none, number) = (&vec![String::new(); 10], "10009998");
    let real: &Vec<String> = &(101..=110)
        .map(|n| format!("1704394800000000{n}"))
        .collect();
    let mut keys = ["raven_bow"; 10];
    (keys[0], keys[2]) = ("brand_new_hero", "brand_new_hero");
    let key = paimon(&keys);
    let english = ten(none, number, "Brand New Hero");
    let japanese = ten(none, number, "新しい英雄");
    let without_a_number = ten(none, "", "新しい英雄");
    let from_the_game = ten(real, "", "새로운 영웅");
    for (case, files) in [
        (
            "a key, a number, and a file with both names",
            vec![&key, &japanese, &english],
        ),
        (
            "two names, and a file that has one and the number",
            vec![&english, &without_a_number, &japanese],
        ),
        (
            "the ids of the game last",
            vec![&key, &japanese, &from_the_game],
        ),
        (
            "the ids of the game first",
            vec![&from_the_game, &english, &without_a_number, &japanese],
        ),
    ] {
        let db = temp_db("ten-of-a-new-item");
        for file in &files {
            import(&db, file).unwrap();
        }
        db.use_catalog(that_knows_the_hero()).unwrap();
        let mut expected = ["Raven Bow"; 10];
        (expected[0], expected[2]) = ("Brand New Hero", "Brand New Hero");
        assert_eq!(names(&db, UID), expected, "{case}");
        for file in files {
            assert_eq!(import(&db, file).unwrap().added, 0, "{case}");
        }
        assert_eq!(names(&db, UID), expected, "{case}");
    }
}

#[test]
fn two_pulls_two_sources_have_one_of_each_stay_two_when_a_file_has_both() {
    // The first source has a hero by its key, the second one by its number in Japanese. A third has two of them in that
    // second, so these were not the same pull under two names.
    let db = temp_db("one-of-each");
    let hero = |name: &str| {
        let mut row = row("", name, 5, SECOND);
        row["item_id"] = "10009998".into();
        row
    };
    import(&db, &paimon(&["brand_new_hero"])).unwrap();
    import(&db, &file_of("other", UID, &json!([hero("新しい英雄")]))).unwrap();
    let both = json!([hero("Brand New Hero"), hero("Brand New Hero")]);
    import(&db, &file_of("other", UID, &both)).unwrap();
    db.use_catalog(that_knows_the_hero()).unwrap();
    assert_eq!(names(&db, UID), ["Brand New Hero"; 2]);
}

#[test]
fn an_id_of_the_game_that_happens_to_look_rounded_is_still_the_games() {
    // One in a hundred ends in zeros. The other ids of the file show that nothing was rounded.
    let db = temp_db("looks-rounded");
    let file = |hero: &str, item_id: &str| {
        let mut new = row("1704394800000000300", hero, 5, SECOND);
        new["item_id"] = item_id.into();
        let bow = |id: &str| row(id, "Raven Bow", 3, SECOND);
        let bows = [bow("1704394800000000291"), bow("1704394800000000298")];
        file_of("one", UID, &json!([bows[0], bows[1], new]))
    };
    import(&db, &file("Brand New Hero", "")).unwrap();
    let in_another_language = import(&db, &file("新しい英雄", "10009998")).unwrap();
    assert_eq!(in_another_language.added, 0);
    assert_eq!(
        names(&db, UID),
        ["Raven Bow", "Raven Bow", "Brand New Hero"]
    );
}

#[test]
fn an_id_of_the_game_that_looks_rounded_is_not_replaced_by_one_of_a_tool() {
    let db = temp_db("looks-rounded-and-stays");
    let ids = |db: &Db| {
        let ids = db.pulls_for("hk4e", UID).unwrap().into_iter().map(|p| p.id);
        ids.collect::<Vec<_>>()
    };
    let real: Vec<String> = (291..=300)
        .map(|n| format!("1704394800000000{n}"))
        .collect();
    let file = |ids: &[String], hero: &str| {
        let rows = ids.iter().zip(1..).map(|(id, place)| match place {
            9 => row(id, hero, 5, SECOND),
            _ => row(id, "Slingshot", 3, SECOND),
        });
        file_of("one", UID, &rows.collect())
    };
    import(&db, &file(&real, "Brand New Hero")).unwrap();
    let counted: Vec<String> = (1..=10).map(|n| n.to_string()).collect();
    import(&db, &file(&counted, "新しい英雄")).unwrap();
    db.use_catalog(that_knows_the_hero()).unwrap();
    assert_eq!(ids(&db), real);
}

#[test]
fn a_rounded_id_among_whole_ones_of_other_days_is_no_pull_of_its_own() {
    // Our own file has the ids of every tool the pulls came from.
    let db = temp_db("rounded-among-whole");
    let first = "2024-01-04 14:04:05";
    let of_a_tool = row("1704348000000000512", "Raven Bow", 3, first);
    let of_the_game = |id: &str| row(id, "Slingshot", 3, SECOND);
    let later = [
        of_the_game("1704394800000000101"),
        of_the_game("1704394800000000102"),
    ];
    import(&db, &file_of("one", UID, &json!([of_a_tool]))).unwrap();
    import(&db, &file_of("two", UID, &json!(later))).unwrap();
    let (ours, _) = export(&db, ExportFormat::Uigf4, None, None).unwrap();
    let whole = row("1704348000000000415", "Raven Bow", 3, first);
    assert_eq!(
        import(&db, &file_of("two", UID, &json!([whole])))
            .unwrap()
            .added,
        0
    );
    assert_eq!(import(&db, &ours).unwrap().added, 0);
    assert_eq!(names(&db, UID).len(), 3);
}

#[test]
fn a_file_with_two_names_for_one_saved_pull_adds_nothing() {
    // Our own file, from before anybody could tell that these are one pull.
    let db = temp_db("two-names-for-one");
    let row_with = |id: &str, item_id: &str, name: &str| {
        let mut row = row(id, name, 5, SECOND);
        row["item_id"] = item_id.into();
        row
    };
    let real = "1704394800000000101";
    let of_the_game = row_with(real, "", "Brand New Hero");
    let of_a_tool = row_with("", "10009998", "新しい英雄");
    import(&db, &file_of("one", UID, &json!([of_the_game]))).unwrap();
    import(&db, &file_of("two", UID, &json!([of_a_tool]))).unwrap();
    let (ours, _) = export(&db, ExportFormat::Uigf4, None, None).unwrap();
    assert_eq!(names(&db, UID).len(), 2, "nobody can tell yet");
    let with_both = row_with(real, "10009998", "Brand New Hero");
    import(&db, &file_of("three", UID, &json!([with_both]))).unwrap();
    assert_eq!(names(&db, UID).len(), 1);
    assert_eq!(import(&db, &ours).unwrap().added, 0);
    assert_eq!(names(&db, UID).len(), 1);
}

#[test]
fn a_pull_our_own_file_has_under_two_names_is_saved_once() {
    // Saved while nobody knew the item: once as another tool calls it, and once as the game does.
    let a = temp_db("two-names-a");
    let of_a_tool = (1..=10).map(|place| match place {
        2 | 3 => row("", "新しい英雄", 5, SECOND),
        _ => row("", "Cool Steel", 3, SECOND),
    });
    import(&a, &file_of("other", UID, &of_a_tool.collect())).unwrap();
    let game = (1..=10).map(|place| {
        let id = format!("17043948000000001{place:02}");
        match place {
            2 | 3 => from_the_game(&id, "Brand New Hero", 5),
            _ => from_the_game(&id, "Cool Steel", 3),
        }
    });
    a.merge("hk4e", UID, 8, &game.collect::<Vec<_>>()).unwrap();
    assert_eq!(names(&a, UID).len(), 12);
    let (file, _) = export(&a, ExportFormat::Uigf4, None, None).unwrap();

    // The catalog knows it by now.
    let mut catalog = Catalog::bundled();
    let jean = catalog.items.iter().find(|i| i.name == "Jean").unwrap();
    let mut hero = jean.clone();
    (hero.id, hero.name) = ("10009998".into(), "Brand New Hero".into());
    (hero.aliases, hero.paimon_key) = (vec!["新しい英雄".into()], None);
    catalog.items.push(hero);
    let b = temp_db_with("two-names-b", Arc::new(catalog.clone()));
    let summary = import(&b, &file).unwrap();
    assert_eq!((summary.added, summary.skipped), (10, 2));
    let mut expected = ["Cool Steel"; 10];
    (expected[1], expected[2]) = ("Brand New Hero", "Brand New Hero");
    assert_eq!(names(&b, UID), expected);
    // And where it was saved is no other history.
    a.use_catalog(Arc::new(catalog)).unwrap();
    let all = |db: &Db| format!("{:?}", db.pulls_for("hk4e", UID).unwrap());
    assert_eq!(all(&a), all(&b));
    assert_eq!(import(&a, &file).unwrap().added, 0);
    assert_eq!(all(&a), all(&b));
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
fn two_of_one_weapon_under_one_rounded_id_both_stay() {
    // Kept as floating-point numbers, ids a few steps apart are one. Nothing else in the file has it.
    for rounded in ["1704394800000000256", "1704394800000000000"] {
        let db = temp_db(&format!("rounded-{rounded}"));
        let rows = json!([
            row(rounded, "Cool Steel", 3, SECOND),
            row(rounded, "Cool Steel", 3, SECOND),
        ]);
        let summary = import(&db, &file_of("other", UID, &rows)).unwrap();
        assert_eq!((summary.added, summary.skipped), (1, 0), "{rounded}");
        // Two of a ten-pull, or one that is listed twice.
        assert_eq!((names(&db, UID).len(), doubts(&db)), (2, 1), "{rounded}");
        // Among whole ids one that looks like this is only one in a hundred, and a pull really is listed twice.
        let db = temp_db(&format!("whole-{rounded}"));
        let rows = json!([
            row(rounded, "Cool Steel", 3, SECOND),
            row("1704394800000000301", "Raven Bow", 3, SECOND),
            row("1704394800000000302", "Slingshot", 3, SECOND),
            row(rounded, "Cool Steel", 3, SECOND),
            row("1704394800000000301", "Raven Bow", 3, SECOND),
            row("1704394800000000302", "Slingshot", 3, SECOND),
        ]);
        let summary = import(&db, &file_of("other", UID, &rows)).unwrap();
        assert_eq!((summary.added, summary.skipped), (3, 3), "{rounded}");
    }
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
            pulls: vec![
                Pull {
                    time: "2024-01-04 03:04:05".into(),
                    ..from_the_game("1704308400000000100", "Slingshot", 3)
                },
                from_the_game("1704394800000000101", "Cool Steel", 3),
            ],
        };
        let marks = SyncMarks::from([("301".into(), "1704394800000000101".into())]);
        db.save_download(&Download::of(db, account, &marks))
            .unwrap()
    };
    let file = paimon(&["cool_steel", "cool_steel"]);
    // First the file, then the game: the second copy goes, and the refresh says so.
    assert_eq!(import(&db, &file).unwrap().added, 1);
    assert_eq!((names(&db, UID).len(), doubts(&db)), (2, 1));
    assert_eq!(download(&db).repeats_removed, 1);
    // From then on neither changes anything.
    for _ in 0..2 {
        let summary = import(&db, &file).unwrap();
        assert_eq!((summary.added, summary.skipped), (0, 1));
        assert!(
            summary.warnings[0].contains("the game has told all pulls of the same moment"),
            "{:?}",
            summary.warnings
        );
        let saved = download(&db);
        assert_eq!((saved.added.len(), saved.repeats_removed), (0, 0));
    }
    assert_eq!(names(&db, UID), ["Slingshot", "Cool Steel"]);
    // Nobody can say it of a second the game was never asked about.
    let earlier = paimon(&["cool_steel", "cool_steel"]).replace("2024-01-05", "2024-01-04");
    assert_eq!(import(&db, &earlier).unwrap().added, 1);
    assert_eq!((names(&db, UID).len(), doubts(&db)), (4, 1));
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

#[test]
fn a_clock_one_file_was_wrong_about_is_put_right_by_one_that_is_on_the_servers() {
    // Many tools write 8 for every account. This one is in America, and its times are those of the server.
    const UID: &str = "600000009";
    let of_paimon = paimon(&["cool_steel", "raven_bow"]).replace(super::files::UID, UID);
    let of_a_tool = |ids: [&str; 2], zone: i32| {
        let rows = json!([
            row(ids[0], "Cool Steel", 3, SECOND),
            row(ids[1], "Raven Bow", 3, SECOND)
        ]);
        file_of("other", UID, &rows).replace("\"timezone\":8", &format!("\"timezone\":{zone}"))
    };
    let real = ["1704441600000000101", "1704441600000000102"];
    let without = of_a_tool(["", ""], 8);
    for (tag, right) in [
        ("by-paimon", &of_paimon),
        ("by-a-tool", &of_a_tool(["", ""], -5)),
    ] {
        let db = temp_db(tag);
        assert_eq!(import(&db, &without).unwrap().added, 2);
        assert_eq!(db.timezone_of(Game::Hk4e, UID).unwrap(), Some(8));
        let summary = import(&db, right).unwrap();
        assert_eq!((summary.added, summary.warnings.len()), (0, 0), "{tag}");
        assert_eq!(db.timezone_of(Game::Hk4e, UID).unwrap(), Some(-5), "{tag}");
        // So the ids of the game, which know the hour, find their pulls.
        assert_eq!(import(&db, &of_a_tool(real, -5)).unwrap().added, 0, "{tag}");
        let pulls = db.pulls_for("hk4e", UID).unwrap();
        let saved: Vec<_> = pulls
            .iter()
            .map(|p| (p.id.as_str(), p.time.as_str()))
            .collect();
        assert_eq!(saved, real.map(|id| (id, SECOND)), "{tag}");
        // The file that was wrong is still about these pulls.
        assert_eq!(import(&db, &without).unwrap().added, 0, "{tag}");
    }
}

#[test]
fn a_pull_from_a_day_that_has_not_come_is_left_out_and_that_is_said() {
    let now = clock::utc_now();
    let of = |days: i64| clock::format(now + days * 86_400);
    let file = |made: Value| {
        let rows = json!([
            row("1", "Cool Steel", 3, SECOND),
            // The clocks of the servers are up to 13 hours ahead of the shortest day, and those of two PCs differ.
            row("2", "Raven Bow", 3, &of(1)),
            // Somebody wrote the day where the month belongs.
            row("3", "Slingshot", 3, &of(300)),
            row("4", "Magic Guide", 3, &of(5)),
        ]);
        let mut file: Value = serde_json::from_str(&file_of("other", UID, &rows)).unwrap();
        file["info"]["export_timestamp"] = made;
        file.to_string()
    };
    let db = temp_db("not-yet");
    let summary = import(&db, &file(json!(1))).unwrap();
    assert_eq!((summary.added, summary.skipped), (2, 2));
    let day = &of(5)[..10];
    let says_it =
        |w: &String| w.starts_with("2 pulls") && w.contains(day) && w.contains("clock of this PC");
    assert!(
        summary.warnings.iter().any(says_it),
        "{:?}",
        summary.warnings
    );
    // A file cannot move the clock forward by saying it was written later.
    let summary = import(&db, &file(json!((now + 6 * 86_400).to_string()))).unwrap();
    assert_eq!((summary.added, summary.skipped), (0, 2));
    assert_eq!(names(&db, UID), ["Cool Steel", "Raven Bow"]);
}

#[test]
fn forged_clocks_leave_good_pulls_exportable() {
    let rows = json!([
        row("1", "Cool Steel", 3, SECOND),
        row("2", "Jean", 5, "2099-12-30 10:00:00")
    ]);
    let mut file: Value = serde_json::from_str(&file_of("Wishtory", UID, &rows)).unwrap();
    file["info"]["export_timestamp"] = json!(4_102_444_800_i64);
    for indexed in [false, true] {
        let db = temp_db("forged-clock");
        let text = file.to_string();
        let summary = if indexed {
            import_large(&db, &BannerSet::bundled(), std::io::Cursor::new(text))
        } else {
            import(&db, &text)
        }
        .unwrap();
        assert_eq!((summary.added, summary.skipped), (1, 1));
        assert!(summary.warnings.iter().any(|w| w.contains("2099-12-30")));
        for copy in [
            export(&db, ExportFormat::Uigf4, None, None).unwrap().0,
            export_backup(&db, &Catalog::bundled()).unwrap(),
        ] {
            let fresh = temp_db("restored-forged-clock");
            assert_eq!(import(&fresh, &copy).unwrap().added, 1);
            assert_eq!(names(&fresh, UID), ["Cool Steel"]);
        }
    }
}

#[test]
fn file_coverage_is_not_a_clock() {
    let db = temp_db("advancing-time");
    let now = clock::utc_now();
    let after = |hours: i64| clock::format(now + hours * 3600);
    let mut file: Value = serde_json::from_str(&file_of(
        "Wishtory",
        UID,
        &json!([row("1", "Cool Steel", 3, SECOND)]),
    ))
    .unwrap();
    file["hk4e"][0]["wishtory_coverage"] = json!({"301":[[SECOND, after(42)]]});
    assert_eq!(import(&db, &file.to_string()).unwrap().added, 1);
    let later = file_of("other", UID, &json!([row("2", "Jean", 5, &after(72))]));
    let result = import(&db, &later).unwrap();
    assert_eq!((result.added, result.skipped), (0, 1));
    assert_eq!(
        export(&db, ExportFormat::Uigf4, None, None)
            .unwrap()
            .1
            .pulls,
        1
    );
}

#[test]
fn trusted_game_clock_keeps_pulls_on_a_slow_pc() {
    let db = temp_db("trusted-clock");
    let mut live = from_the_game("1704394800000000101", "Cool Steel", 3);
    let at = clock::utc_now() + 6 * 86_400;
    live.time = clock::format(at);
    db.merge("hk4e", UID, 8, &[live.clone()]).unwrap();
    let recent = file_of(
        "other",
        UID,
        &json!([row("2", "Raven Bow", 3, &clock::format(at - 60))]),
    );
    assert_eq!(import(&db, &recent).unwrap().added, 1);
    for copy in [
        export(&db, ExportFormat::Uigf4, None, None).unwrap().0,
        export_backup(&db, &Catalog::bundled()).unwrap(),
    ] {
        let other = temp_db("slow-restored");
        other
            .merge("hk4e", UID, 8, std::slice::from_ref(&live))
            .unwrap();
        assert_eq!(import(&other, &copy).unwrap().added, 1);
        assert_eq!(names(&other, UID), ["Raven Bow", "Cool Steel"]);
    }
}

#[test]
fn a_paimon_file_has_the_times_of_the_server() {
    // The account is on the clock of China, because the first file with it was. Paimon.moe has no field for that, and
    // takes every time for one of the server, which is in America here.
    let uid = "600000009";
    let mut file: Value = serde_json::from_str(&file_of(
        "other",
        uid,
        &json!([row("", "Cool Steel", 3, SECOND)]),
    ))
    .unwrap();
    file["hk4e"][0]["timezone"] = json!(8);
    let db = temp_db("paimon-clock");
    import(&db, &file.to_string()).unwrap();
    assert_eq!(db.timezone_of(Game::Hk4e, uid).unwrap(), Some(8));
    let (text, _) = export(&db, ExportFormat::Paimon, None, Some(uid)).unwrap();
    let written: Value = serde_json::from_str(&text).unwrap();
    let time = &written["wish-counter-character-event"]["pulls"][0]["time"];
    assert_eq!(time, "2024-01-04 14:04:05");
    // Reading it here changes nothing.
    assert_eq!(import(&db, &text).unwrap().added, 0);
    assert_eq!(db.pulls_for("hk4e", uid).unwrap()[0].time, SECOND);
}

#[test]
fn a_paimon_file_has_no_pull_that_may_be_there_twice() {
    // Its fields cannot say that nobody knows whether there were two, and its counters would count both.
    let db = temp_db("paimon-doubt");
    let twice = row("", "Jean", 5, SECOND);
    import(&db, &file_of("other", UID, &json!([twice, twice]))).unwrap();
    assert_eq!((names(&db, UID).len(), doubts(&db)), (2, 1));
    let (text, summary) = export(&db, ExportFormat::Paimon, None, Some(UID)).unwrap();
    assert_eq!((summary.pulls, summary.left_out), (1, 1));
    assert_eq!(import(&db, &text).unwrap().added, 0);
    assert_eq!((names(&db, UID).len(), doubts(&db)), (2, 1));
}

#[test]
fn a_pull_without_a_rarity_is_saved_and_counts_once_somebody_knows_it() {
    // UIGF does not ask for the rarity, and the newest hero is in files before he is in the catalog.
    let mut hero = row("7", "Brand New Hero", 5, SECOND);
    hero["item_id"] = "10009999".into();
    hero.as_object_mut().unwrap().remove("rank_type");
    let list = json!([row("6", "Cool Steel", 3, "2024-01-04 03:04:05"), hero]);
    let db = temp_db("no-rarity");
    let summary = import(&db, &file_of("other", UID, &list)).unwrap();
    assert_eq!((summary.added, summary.skipped), (2, 0));
    let says_it = |w: &String| w.contains("Brand New Hero") && w.contains("1 pull of UID");
    assert!(
        summary.warnings.iter().any(says_it),
        "{:?}",
        summary.warnings
    );
    let ranks = |db: &Db| -> Vec<u8> {
        let pulls = db.pulls_for("hk4e", UID).unwrap();
        pulls.iter().map(|pull| pull.rank_type).collect()
    };
    assert_eq!(ranks(&db), [3, 0]);
    // Our own file does not make a 3★ of it either.
    let (text, _) = export(&db, ExportFormat::Uigf4, None, Some(UID)).unwrap();
    let written: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(written["hk4e"][0]["list"][1].get("rank_type"), None);
    let other = temp_db("no-rarity-2");
    import(&other, &text).unwrap();
    assert_eq!(ranks(&other), [3, 0]);
    // A file that says it is believed.
    let mut hero = row("7", "Brand New Hero", 5, SECOND);
    hero["item_id"] = "10009999".into();
    import(&db, &file_of("other", UID, &json!([hero]))).unwrap();
    assert_eq!(ranks(&db), [3, 5]);
    // And the game takes nothing back when it does not say it.
    let hero = Pull {
        uid: UID.into(),
        name: "Brand New Hero".into(),
        item_id: "10009999".into(),
        item_type: "Weapon".into(),
        time: SECOND.into(),
        ..pull("1704394800000071068", "301", 0)
    };
    db.merge("hk4e", UID, 8, &[hero]).unwrap();
    assert_eq!(ranks(&db), [3, 5]);
}

#[test]
fn what_goes_wrong_after_saving_leaves_all_of_the_import_or_nothing() {
    let file = |id: u32| {
        format!(
            r#"{{"info":{{"version":"v4.0"}},"hk4e":[{{"uid":"800000002","timezone":8,"list":[
            {{"uigf_gacha_type":"301","gacha_type":"301","item_id":"10000003","time":"2024-01-01 00:00:0{id}","id":"{id}"}}]}}]}}"#
        )
    };
    let db = temp_db("after");
    let count = || db.pulls_for("hk4e", "800000002").unwrap().len();
    import(&db, &file(1)).unwrap();
    let undo = import(&db, &file(2)).unwrap().safety_copy_id;

    // The pulls are saved, and an answer that they were not would be wrong.
    after_saving(&db, undo.as_deref(), || {
        Err(AppError::Io("a problem".into()))
    });
    assert_eq!(count(), 2);
    // A history the app cannot work with would stop every page.
    let look = || after_saving(&db, undo.as_deref(), || panic!("on purpose"));
    catch_unwind(AssertUnwindSafe(look)).unwrap_err();
    assert_eq!(count(), 1);
    // And one that brought nothing changes nothing.
    let look = || after_saving(&db, None, || panic!("on purpose"));
    catch_unwind(AssertUnwindSafe(look)).unwrap_err();
    assert_eq!(count(), 1);
}

#[test]
fn a_file_with_more_than_anybody_has_is_refused_and_changes_nothing() {
    let db = temp_db("too-many");
    db.merge(
        "hk4e",
        UID,
        8,
        &[from_the_game("1704452645000000001", "Jean", 5)],
    )
    .unwrap();
    let nothing = |count: usize| vec!["{}"; count].join(",");
    let in_v4 = |entries: &str| format!(r#"{{"info":{{"version":"v4.0"}},"nap":[{entries}]}}"#);
    let pulls = |uid: &str, count| format!(r#"{{"uid":"{uid}","list":[{}]}}"#, nothing(count));
    let pieces = [pulls(UID, 100_000), pulls("1000000012", 100_001)].join(",");
    let wishes = format!(
        r#"{{"wish-uid":"{UID}","wish-counter-standard":{{"pulls":[{}]}}}}"#,
        nothing(200_001)
    );
    for (file, why) in [
        (in_v4(&pieces), "it lists more than 200,000 pulls"),
        (wishes, "it lists more than 200,000 pulls"),
        (in_v4(&nothing(1_001)), "it lists more than 1,000 accounts"),
    ] {
        let said = import(&db, &file).unwrap_err().to_string();
        assert!(said.contains(why), "{said}");
        assert_eq!(names(&db, UID), ["Jean"]);
        assert_eq!(db.list_accounts().unwrap().len(), 1);
    }
    // As many as may be are read, also when nothing in them is a pull.
    let read = import(&db, &in_v4(&pulls(UID, 200_000))).unwrap();
    assert_eq!((read.added, read.skipped), (0, 200_000));
}

#[test]
fn one_account_in_pieces_keeps_the_clock_language_and_notes_of_each_piece() {
    let db = temp_db("uigf-pieces");
    let mut first = row("1", "New Sword", 3, SECOND);
    first["wishtory_pull"] = "proven".into();
    let later = "2024-01-05 04:04:05";
    let file = json!({"info":{"version":"v4.2","export_app":"Wishtory"}, "hk4e":[
        {"uid":UID, "timezone":8, "lang":"ja-jp", "list":[first],
         "wishtory_coverage":{"301":[[SECOND,SECOND]]}},
        {"uid":UID, "timezone":7, "lang":"fr-fr", "list":[row("2", "Other Sword", 3, SECOND)],
         "wishtory_coverage":{"301":[[SECOND,SECOND]]},
         "wishtory_answers":[[null,"2024-01-01 00:00:00","nothing",0]]}
    ]})
    .to_string();
    let summary = import(&db, &file).unwrap();
    assert_eq!((summary.accounts, summary.added), (1, 2));
    let rows = db.pulls_for("hk4e", UID).unwrap();
    assert_eq!((&*rows[0].time, &*rows[0].lang), (SECOND, "ja-jp"));
    assert_eq!((&*rows[1].time, &*rows[1].lang), (later, "fr-fr"));
    let notes = db.notes_for(Game::Hk4e, UID).unwrap();
    assert!(notes[&rows[0].id].is_proven);
    assert!(!notes.get(&rows[1].id).is_some_and(|n| n.is_proven));
    let saved = db.load(Game::Hk4e, UID).unwrap().unwrap();
    assert_eq!(saved.coverage.len(), 2);
    assert_eq!(saved.answers.len(), 1);
    assert_eq!(import(&db, &file).unwrap().added, 0);
}

#[test]
fn account_aliases_are_read_once_and_keep_every_pull_in_a_ten_pull() {
    let db = temp_db("paimon-aliases");
    let file = json!({
        "accounts":"main,a,b,a,b", "wish-uid":UID,
        "a-wish-uid":UID, "b-wish-uid":UID,
        "a-wish-counter-standard":{"pulls":[
            {"id":"cool_steel","time":SECOND}, {"id":"cool_steel","time":SECOND}
        ]},
        "b-wish-counter-standard":{"pulls":[
            {"id":"raven_bow","time":SECOND}
        ]}
    })
    .to_string();
    let summary = import(&db, &file).unwrap();
    assert_eq!(
        (summary.accounts, summary.added, summary.skipped),
        (1, 3, 0)
    );
    assert_eq!(names(&db, UID), ["Cool Steel", "Cool Steel", "Raven Bow"]);
    assert_eq!(import(&db, &file).unwrap().added, 0);
}

#[test]
fn a_zero_counter_does_not_point_back_to_the_same_pull() {
    let db = temp_db("zero-pity");
    let file = paimon(&["jean"]).replace("\"pity\":1", "\"pity\":0");
    assert_eq!(import(&db, &file).unwrap().added, 1);
}

#[test]
fn a_list_repeated_in_full_does_not_double_its_identical_weapons() {
    let db = temp_db("repeated-lists");
    let weapon = row("", "Cool Steel", 3, SECOND);
    let account = json!({"uid":UID, "list":[weapon, weapon, row("", "Raven Bow",3, SECOND)]});
    let extra = json!({"uid":UID, "list":[row("", "Slingshot",3,SECOND)]});
    let uigf = json!({"info":{"version":"v4.2"}, "hk4e":[account, account,extra]}).to_string();
    assert_eq!(import(&db, &uigf).unwrap().added, 4);
    let db = temp_db("repeated-collections");
    let weapon = json!({"id":"cool_steel","time":SECOND});
    let wish = json!({"pulls":[weapon, weapon, {"id":"raven_bow","time":SECOND}]});
    let paimon = json!({"accounts":"main,a,b","wish-uid":UID,"a-wish-uid":UID,"b-wish-uid":UID,
        "b-wish-counter-standard":{"pulls":[{"id":"slingshot","time":SECOND}]},
        "wish-counter-standard":wish,"a-wish-counter-standard":wish})
    .to_string();
    assert_eq!(import(&db, &paimon).unwrap().added, 4);
}

#[test]
fn a_late_refusal_preserves_the_previous_import_and_its_undo() {
    let db = temp_db("late-refusal");
    let good = row("1", "Jean", 5, SECOND);
    let previous = import(&db, &file_of("other", UID, &json!([good]))).unwrap();
    let before = db.list_safety_copies().len();
    let bad = json!({
        "info":{"version":"v4.2","export_app":"Wishtory"},
        "hk4e":[{"uid":"800000002","list":[good]}],
        "nap":[{"uid":"800000003","list":[row("2",&"x".repeat(1024*1024),3,SECOND)]}]
    })
    .to_string();
    assert!(import(&db, &bad).is_err());
    assert_eq!(db.list_accounts().unwrap().len(), 1);
    assert_eq!(names(&db, UID), ["Jean"]);
    assert_eq!(db.list_safety_copies().len(), before);
    db.undo_import(previous.safety_copy_id.as_deref().unwrap())
        .unwrap();
    assert!(db.list_accounts().unwrap().is_empty());
}

#[test]
fn indexed_entries_can_precede_the_header_and_recur_on_another_clock() {
    let db = temp_db("indexed-groups");
    let banners = BannerSet::bundled();
    let read = |file: &str| {
        super::super::import_large(&db, &banners, std::io::Cursor::new(file.as_bytes()))
    };
    let file = r#"{"hk4e": [
        {"uid":"800000009", "list":[{"name":"Jean", "gacha_type":"301", "time":"2024-01-01 13:00:00"}]},
        {"uid":"800000008", "list":[{"name":"Amber","gacha_type":"301","time":"2024-01-01 13:00:00"}]},
        {"uid":800000009, "timezone":7, "list":[{"name":"Cool Steel","gacha_type":"301","time":"2024-01-01 13:00:00"}]}
    ],"info":{"version":"v4.2","export_app":"Another tool"}}"#;
    let saved = read(file).unwrap();
    assert_eq!((saved.accounts, saved.added), (2, 3));
    assert_eq!(names(&db, UID), ["Jean", "Cool Steel"]);
    assert_eq!(
        db.pulls_for("hk4e", UID).unwrap()[1].time,
        "2024-01-01 14:00:00"
    );
    assert_eq!(read(file).unwrap().added, 0);
    db.undo_import(saved.safety_copy_id.as_deref().unwrap())
        .unwrap();
    for bad in [
        format!("{file}[]"),
        file.replace("Another tool", r"\ud800"),
        file.replace("],\"info\"", "],\"hk4e\":[],\"info\""),
    ] {
        assert!(read(&bad).is_err());
        assert!(db.list_accounts().unwrap().is_empty());
    }
}

#[test]
fn an_indexing_error_does_not_quote_the_value_where_it_expected_accounts() {
    let db = temp_db("indexed-error");
    let banners = BannerSet::bundled();
    let file = r#"{"hk4e":"private description"}"#;
    let error = super::super::import_large(&db, &banners, std::io::Cursor::new(file.as_bytes()))
        .unwrap_err();
    assert!(!error.to_string().contains("private description"));
}
