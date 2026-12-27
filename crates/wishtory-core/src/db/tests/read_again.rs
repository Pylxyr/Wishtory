//! The same file once more changes nothing: no pull, no id, no mark and no place. What a second reading could find out,
//! the first one finds out already, or nobody can.

use super::*;
use crate::uigf;
use serde_json::{Value, json};
use std::ops::Range;

const UID: &str = "800000009";

/// A moment on the clock of the server, a minute or more after 03:00 on 5 January 2024.
type Row = (&'static str, i64, &'static str);

/// The id the game gave, by what it adds to those of that hour.
fn real(end: i64) -> i64 {
    1_704_394_800_000_000_000 + end
}

/// As a program with JavaScript numbers writes an id.
#[expect(clippy::cast_precision_loss, reason = "that is what those tools do")]
fn js(end: i64) -> String {
    (real(end) as f64).to_string()
}

/// As a spreadsheet does, which only knows 15 digits.
fn digits15(end: i64) -> String {
    (real(end) / 10_000 * 10_000).to_string()
}

fn without(_: i64) -> String {
    String::new()
}

/// A file with these pulls, oldest first, and one of another day, which shows that they are. `id` says what the tool
/// did to the ids of the game.
fn file(rows: &[Row], id: fn(i64) -> String) -> String {
    let row = |time: &str, id: String, name: &str| {
        let rank = match name {
            "Jean" | "Dandelion Knight" | "Brand New Hero" | "新しい英雄" => "5",
            "Diona" | "Favonius Sword" | "Brand New Blade" | "新しい刃" => "4",
            _ => "3",
        };
        let kind = if rank == "5" { "Character" } else { "Weapon" };
        json!({
            "id": id, "gacha_type": "301", "uigf_gacha_type": "301", "name": name, "item_type": kind,
            "rank_type": rank, "time": time, "item_id": "", "count": "1"
        })
    };
    let pulls = rows.iter().map(|(time, end, name)| {
        let time = format!("2024-01-05 03:{time}");
        row(&time, id(*end), name)
    });
    let later = row("2024-01-06 03:04:05", String::new(), "Jean");
    let list: Vec<Value> = pulls.chain([later]).collect();
    json!({
        "info": {"export_timestamp": 1, "export_app": "another", "export_app_version": "1", "version": "v4.2"},
        "hk4e": [{"uid": UID, "timezone": 8, "lang": "en-us", "list": list}]
    })
    .to_string()
}

/// Reads each file and at once again, and in the end all of them once more. Returns the ends of the ids after each file:
/// what follows 17043948000000, or nothing for one the game did not give. The pull of another day is left out, and so
/// are rows that may be another one once more.
fn read_each_twice(tag: &str, files: &[String]) -> Vec<Vec<String>> {
    let folder = Folder::new(tag);
    let db = folder.open();
    let saved = || saved_of(&db, Game::Hk4e, UID).unwrap();
    let read = |file: &str, which: &str| {
        let before = saved();
        uigf::tests::import(&db, file).unwrap();
        let now = saved();
        assert!(before == now, "{which}: {}", what_differs(&before, &now));
    };
    let mut after = Vec::new();
    for (at, file) in files.iter().enumerate() {
        uigf::tests::import(&db, file).unwrap();
        read(file, &format!("file {at} once more"));
        let end = |id: String| id.strip_prefix("17043948000000").unwrap_or("").to_owned();
        let notes = db.notes_for(Game::Hk4e, UID).unwrap();
        let mut ids = ids(&db, "hk4e", UID);
        ids.pop();
        ids.retain(|id| !notes.get(id).is_some_and(|note| note.maybe_twice));
        let ends = ids.into_iter().map(end).collect();
        after.push(ends);
    }
    for (at, file) in files.iter().enumerate() {
        read(file, &format!("file {at} in the end"));
    }
    after
}

#[test]
fn a_rounded_id_of_one_of_two_equal_pulls_goes_to_neither_however_often_it_is_read() {
    // Two lists that lack different pulls of one ten-pull. The second one has the first of three equal swords and one of
    // the other two. That it has two rows of the sword does not mean that it has those two.
    let sword = "Bloodtainted Greatsword";
    let first = [
        ("04:05", 60_100, sword),
        ("04:05", 60_300, "Slingshot"),
        ("04:05", 60_600, sword),
        ("04:05", 60_700, sword),
        ("04:05", 60_800, "Raven Bow"),
    ];
    let second = [
        ("04:05", 60_100, sword),
        ("04:05", 60_200, "Diona"),
        ("04:05", 60_700, sword),
    ];
    let after = read_each_twice("one-of-two", &[file(&first, without), file(&second, js)]);
    assert_eq!(after[1], ["60200", "", "", "", "", ""]);
}

#[test]
fn ids_a_tool_made_up_to_look_like_the_games_add_no_pull_the_second_time() {
    // Neither file rounds, and no pull has the same id in both: one of the two made them up. The second one has a pull
    // more, whose id is then the only one that both the file and the saved pulls have.
    let real_ones = [
        ("04:05", 60_111, "Raven Bow"),
        ("14:25", 70_111, "Cool Steel"),
        ("24:25", 80_111, "Slingshot"),
        ("34:25", 90_111, "Magic Guide"),
    ];
    let as_the_game = |end: i64| real(end).to_string();
    let made_up = [
        ("04:05", 61_333, "Raven Bow"),
        ("14:25", 71_333, "Cool Steel"),
        ("24:25", 81_333, "Slingshot"),
        ("34:25", 91_333, "Magic Guide"),
        ("44:25", 95_333, "Debate Club"),
    ];
    let files = [file(&real_ones, as_the_game), file(&made_up, as_the_game)];
    let after = read_each_twice("made-up", &files);
    assert_eq!(after[1].len(), 5);
}

#[test]
fn an_id_that_was_filled_in_by_counting_back_is_not_taken_for_one_of_the_game_later() {
    // UIGF asks a tool to count back from the next pull where an id is missing. The second file has the ids of the game.
    let as_the_game = |end: i64| real(end).to_string();
    let filled_in = [
        ("04:05", 70_109, "Raven Bow"),
        ("14:25", 70_110, "Cool Steel"),
        ("24:25", 70_111, "Slingshot"),
    ];
    let real_ones = [
        ("04:05", 50_333, "Raven Bow"),
        ("14:25", 60_777, "Cool Steel"),
        ("24:25", 70_111, "Slingshot"),
    ];
    let files = [file(&filled_in, as_the_game), file(&real_ones, as_the_game)];
    let after = read_each_twice("filled-in", &files);
    assert_eq!(after, [["", "", "70111"], ["50333", "60777", "70111"]]);
}

#[test]
fn a_rounded_id_that_a_pull_gives_up_for_a_better_one_goes_to_its_neighbour_at_once() {
    // Two tools have rounded the ids of a whole ten-pull in two ways. The first one made the same of the first two, so
    // only the first pull has it. The second tool has another one for that pull, and the same for the next.
    let ten = [
        ("04:05", 59_900, "Raven Bow"),
        ("04:05", 60_000, "Cool Steel"),
        ("04:05", 60_100, "Slingshot"),
        ("04:05", 60_200, "Diona"),
        ("04:05", 60_300, "Raven Bow"),
        ("04:05", 60_400, "Magic Guide"),
        ("04:05", 60_500, "Debate Club"),
        ("04:05", 60_600, "Slingshot"),
        ("04:05", 60_700, "Cool Steel"),
        ("04:05", 60_800, "Magic Guide"),
    ];
    let after = read_each_twice("given-up", &[file(&ten, js), file(&ten, digits15)]);
    assert_eq!(after[0][..3], ["60000", "", "60200"]);
    assert_eq!(after[1][..3], ["50000", "60000", "60200"]);
}

#[test]
fn a_rounded_id_that_a_pull_of_another_second_gives_up_goes_to_the_other_pull_at_once() {
    // Two pulls of one hour. A spreadsheet cut the id of the later one, and a better tool has that number for the earlier
    // one and another for the later.
    let both = [
        ("04:05", 60_000, "Raven Bow"),
        ("14:25", 60_900, "Cool Steel"),
    ];
    let files = [file(&both[1..], digits15), file(&both, js)];
    let after = read_each_twice("another-second", &files);
    assert_eq!(after, [vec!["60000"], vec!["60000", "61000"]]);
}

#[test]
fn a_file_with_one_rounded_id_for_two_ten_pulls_can_be_read() {
    // What is left of two ten-pulls of one hour. Each has a pull that is listed twice or is two, and the 15 digits of a
    // spreadsheet are the same for all four. An id is there once in the database, whether a row counts or not.
    let four = [
        ("05:05", 60_100, "Cool Steel"),
        ("05:05", 60_200, "Cool Steel"),
        ("06:05", 60_300, "Slingshot"),
        ("06:05", 60_400, "Slingshot"),
    ];
    let after = read_each_twice("one-rounded-id", &[file(&four, digits15)]);
    assert_eq!(after, [["60000", ""]]);
}

#[test]
fn pulls_with_two_ids_of_the_game_are_two_when_every_item_of_the_file_is_there_twice() {
    // What is left of three ten-pulls. A file that is made of two lists has everything twice as well, but not with two
    // ids of the game.
    let rows = [
        ("04:05", 60_101, "Cool Steel"),
        ("04:05", 60_202, "Cool Steel"),
        ("05:05", 60_303, "Slingshot"),
        ("05:05", 60_404, "Slingshot"),
        ("06:05", 60_505, "Raven Bow"),
        ("06:05", 60_606, "Raven Bow"),
    ];
    let mut only_these: Value =
        serde_json::from_str(&file(&rows, |end| real(end).to_string())).unwrap();
    only_these["hk4e"][0]["list"].as_array_mut().unwrap().pop();
    let folder = Folder::new("all-twice");
    let db = folder.open();
    uigf::tests::import(&db, &only_these.to_string()).unwrap();
    let all = rows.map(|(_, end, _)| real(end).to_string());
    assert_eq!(ids(&db, "hk4e", UID), all);
}

#[test]
fn an_id_of_the_game_stays_when_a_new_item_makes_a_ten_pull_look_too_long() {
    // A whole ten-pull in three lists. One calls a hero that nobody knows yet by another name, so that there seem to be
    // eleven. The ids of the game are right all the same.
    let first = [
        ("06:05", 61_338, "Cool Steel"),
        ("06:05", 61_380, "Cool Steel"),
    ];
    let second = [
        ("06:05", 61_340, "Raven Bow"),
        ("06:05", 61_349, "Cool Steel"),
        ("06:05", 61_350, "Raven Bow"),
        ("06:05", 61_356, "Brand New Hero"),
        ("06:05", 61_365, "Raven Bow"),
        ("06:05", 61_370, "Raven Bow"),
    ];
    let third = [
        ("06:05", 61_349, "Cool Steel"),
        ("06:05", 61_356, "新しい英雄"),
        ("06:05", 61_359, "Cool Steel"),
        ("06:05", 61_374, "Cool Steel"),
    ];
    let whole = |end: i64| real(end).to_string();
    let files = [
        file(&first, whole),
        file(&second, without),
        file(&third, whole),
    ];
    let after = read_each_twice("one-too-many", &files);
    let games: Vec<&String> = after[2].iter().filter(|end| !end.is_empty()).collect();
    assert_eq!(
        games,
        ["61338", "61349", "61356", "61359", "61374", "61380"]
    );
}

#[test]
fn a_ten_pull_that_a_list_had_whole_keeps_both_of_two_new_items_when_their_other_name_comes() {
    // Nobody knows the hero yet. One list has two of the ten pulls and calls it by another name than the one with all
    // ten, which has the hero twice. The third has the id of the first list and the name of the second.
    let ten = [
        ("05:05", 52_045, "Raven Bow"),
        ("05:05", 52_052, "Raven Bow"),
        ("05:05", 52_058, "Raven Bow"),
        ("05:05", 52_061, "Cool Steel"),
        ("05:05", 52_069, "Cool Steel"),
        ("05:05", 52_073, "新しい英雄"),
        ("05:05", 52_074, "Cool Steel"),
        ("05:05", 52_076, "新しい英雄"),
        ("05:05", 52_077, "Cool Steel"),
        ("05:05", 52_080, "Cool Steel"),
    ];
    let whole = |end: i64| real(end).to_string();
    let of_another_name = [("05:05", 52_076, "Brand New Hero"), ten[9]];
    let files = [
        file(&of_another_name, whole),
        file(&ten, js),
        file(&[ten[7], ten[9]], whole),
    ];
    let after = read_each_twice("both-heroes", &files);
    assert_eq!(after[1].len(), 10);
    assert_eq!(after[2].len(), 10);
}

#[test]
fn two_pulls_with_two_ids_of_the_game_stay_two_when_a_new_item_has_two_names() {
    // Eight rows are saved, and two of them are one hero that nobody knows yet. With the three pulls of the last file it
    // looks like eleven. Every id is one of the game, so no two of these pulls are one.
    let first = [
        ("04:05", 69_503, "Brand New Hero"),
        ("04:05", 69_525, "Slingshot"),
        ("04:05", 69_542, "Cool Steel"),
    ];
    let second = [
        ("04:05", 0, "新しい英雄"),
        ("04:05", 0, "Raven Bow"),
        ("04:05", 0, "Raven Bow"),
        ("04:05", 0, "Raven Bow"),
        ("04:05", 0, "Raven Bow"),
    ];
    let third = [
        ("04:05", 69_495, "Slingshot"),
        ("04:05", 69_524, "Cool Steel"),
        ("04:05", 69_555, "Cool Steel"),
    ];
    let whole = |end: i64| real(end).to_string();
    let files = [
        file(&first, whole),
        file(&second, without),
        file(&third, whole),
    ];
    let after = read_each_twice("two-names-eleven", &files);
    let games: Vec<&String> = after[2].iter().filter(|end| !end.is_empty()).collect();
    assert_eq!(
        games,
        ["69495", "69503", "69524", "69525", "69542", "69555"]
    );
}

#[test]
fn an_id_of_the_game_is_not_given_up_for_a_list_without_ids_that_was_read_before() {
    // The list in the middle has eight pulls of the ten and no ids. The last one calls the new hero by another name, and
    // that makes one row too many.
    let first = [
        ("06:05", 61_338, "Cool Steel"),
        ("06:05", 61_380, "Cool Steel"),
    ];
    let second = [
        ("06:05", 0, "Raven Bow"),
        ("06:05", 0, "Raven Bow"),
        ("06:05", 0, "Brand New Hero"),
        ("06:05", 0, "Cool Steel"),
        ("06:05", 0, "Raven Bow"),
        ("06:05", 0, "Cool Steel"),
        ("06:05", 0, "Cool Steel"),
        ("06:05", 0, "Raven Bow"),
    ];
    let third = [
        ("06:05", 61_349, "Cool Steel"),
        ("06:05", 61_356, "新しい英雄"),
        ("06:05", 61_359, "Cool Steel"),
        ("06:05", 61_374, "Cool Steel"),
        ("06:05", 61_380, "Cool Steel"),
    ];
    let whole = |end: i64| real(end).to_string();
    let files = [
        file(&first, whole),
        file(&second, without),
        file(&third, whole),
    ];
    let after = read_each_twice("no-ids-between", &files);
    let games: Vec<&String> = after[2].iter().filter(|end| !end.is_empty()).collect();
    assert_eq!(
        games,
        ["61338", "61349", "61356", "61359", "61374", "61380"]
    );
}

#[test]
fn in_genshin_every_id_the_game_gave_stays_whatever_the_first_ten_end_with() {
    // A refresh with a single ten-pull whose ids happen to end like the UID, 800000009. In this game that says nothing about
    // the ids that two files have for a ten-pull before it, six pulls and four.
    let names = ["Raven Bow", "Cool Steel", "Slingshot"];
    let name = |at: i64| names[usize::try_from(at).unwrap() % names.len()];
    let as_listed = |at: i64| {
        let id = real(70_009 + 100 * at).to_string();
        stamped(&id, name(at), "2024-01-05 03:09:05")
    };
    let folder = Folder::new("ten-like-the-uid");
    let db = folder.open();
    let ten: Vec<Pull> = (0..10).map(as_listed).collect();
    let marks = SyncMarks::from([("301".to_owned(), ten[9].id.clone())]);
    let [account] = super::file(UID, 8, ten);
    db.save_download(&Download::of(&db, account, &marks))
        .unwrap();
    let before: Vec<Row> = (0..10)
        .map(|at| ("04:05", 60_111 + 10 * at, name(at)))
        .collect();
    for part in [&before[..6], &before[6..]] {
        uigf::tests::import(&db, &file(part, |end| real(end).to_string())).unwrap();
    }
    let whole: Vec<String> = before
        .iter()
        .map(|(_, end, _)| real(*end).to_string())
        .collect();
    assert_eq!(ids(&db, "hk4e", UID)[..10], whole);
    let notes = db.notes_for(Game::Hk4e, UID).unwrap();
    assert!(!notes.values().any(|note| note.maybe_twice));
}

/// The items of the pulls that count, in their order, with what follows 17043948000000 in their ids.
fn items_and_ends(db: &Db) -> Vec<(String, String)> {
    let account = db.load(Game::Hk4e, UID).unwrap().unwrap();
    let mut kept = Vec::new();
    for pull in account.pulls.iter().filter(|pull| !pull.maybe_twice) {
        let end = pull.id.strip_prefix("17043948000000").unwrap_or("");
        kept.push((account.items[pull.item].name.clone(), end.to_owned()));
    }
    kept
}

#[test]
fn a_new_item_the_game_has_listed_keeps_its_name_beside_a_known_one_with_its_rounded_id() {
    // Nobody knows the blade yet. A tool that rounds has made the id of the blade of the one of the sword, and lacks the
    // blade. The app knows the names of the sword in every language, so the blade is another weapon.
    let ten = [
        ("04:05", 60_209, "Cool Steel"),
        ("04:05", 60_400, "Brand New Blade"),
        ("04:05", 60_450, "Favonius Sword"),
        ("04:05", 60_909, "Slingshot"),
    ];
    let folder = Folder::new("blade-beside-sword");
    let db = folder.open();
    let records: Vec<Pull> = ten
        .iter()
        .map(|(_, end, name)| Pull {
            rank_type: if *end == 60_209 || *end == 60_909 {
                3
            } else {
                4
            },
            item_type: "Weapon".into(),
            ..stamped(&real(*end).to_string(), name, "2024-01-05 03:04:05")
        })
        .collect();
    let marks = SyncMarks::from([("301".to_owned(), records[3].id.clone())]);
    let [account] = super::file(UID, 8, records);
    db.save_download(&Download::of(&db, account, &marks))
        .unwrap();
    let before = items_and_ends(&db);
    let others = [ten[0], ten[2], ten[3]];
    uigf::tests::import(&db, &file(&others, js)).unwrap();
    assert_eq!(items_and_ends(&db)[..4], before);
}

#[test]
fn an_id_of_the_game_stays_with_its_new_item_when_a_known_one_has_none() {
    // Three lists of one ten-pull. The first one calls the new blade by another name than the others, so it is saved under
    // both. Only the last one has the sword, and all its ids are rounded to the same.
    let first = [
        ("04:05", 60_099, "Diona"),
        ("04:05", 60_103, "新しい刃"),
        ("04:05", 60_122, "Cool Steel"),
        ("04:05", 60_123, "Slingshot"),
        ("04:05", 60_126, "Slingshot"),
        ("04:05", 60_142, "Jean"),
    ];
    let second = [
        ("04:05", 0, "Diona"),
        ("04:05", 0, "Brand New Blade"),
        ("04:05", 0, "Slingshot"),
        ("04:05", 0, "Slingshot"),
        ("04:05", 0, "Bloodtainted Greatsword"),
        ("04:05", 0, "Jean"),
    ];
    let ten = [
        ("04:05", 60_099, "Diona"),
        ("04:05", 60_103, "Brand New Blade"),
        ("04:05", 60_110, "Bloodtainted Greatsword"),
        ("04:05", 60_118, "Slingshot"),
        ("04:05", 60_120, "Favonius Sword"),
        ("04:05", 60_122, "Cool Steel"),
        ("04:05", 60_123, "Slingshot"),
        ("04:05", 60_126, "Slingshot"),
        ("04:05", 60_135, "Bloodtainted Greatsword"),
        ("04:05", 60_142, "Jean"),
    ];
    let folder = Folder::new("blade-keeps-its-id");
    let db = folder.open();
    for file in [
        file(&first, |end| real(end).to_string()),
        file(&second, without),
        file(&ten, js),
    ] {
        uigf::tests::import(&db, &file).unwrap();
    }
    let saved = items_and_ends(&db);
    let has = |name: &str, end: &str| saved.contains(&(name.to_owned(), end.to_owned()));
    assert!(has("新しい刃", "60103"), "{saved:?}");
    assert!(!has("Favonius Sword", "60103"), "{saved:?}");
}

#[test]
fn an_item_that_only_its_english_name_is_known_of_can_be_the_one_another_language_has() {
    // A later catalog brings a hero, and with him his English name alone. A list of all ten calls him by it, and one that
    // was read before by another. Eleven are more than there can be, so they are one.
    let ten = |hero: &'static str| {
        let names = ["Raven Bow", "Cool Steel", "Slingshot", "Diona", hero];
        let row = |at: usize| ("04:05", 0, names[at % names.len()]);
        (0..10).map(row).collect::<Vec<Row>>()
    };
    let folder = Folder::new("known-in-english");
    let catalog = with_a_new_hero(&["Brand New Hero"]);
    let db = Db::open_with(&folder.file(), catalog).unwrap();
    for hero in ["新しい英雄", "Brand New Hero"] {
        uigf::tests::import(&db, &file(&ten(hero), without)).unwrap();
    }
    let saved = items_and_ends(&db);
    let heroes = saved.iter().filter(|(name, _)| name == "Brand New Hero");
    assert_eq!((saved.len(), heroes.count()), (11, 2), "{saved:?}");
}

#[test]
fn an_old_name_of_a_known_item_adds_no_pull_where_its_second_is_full() {
    // The app knows what Jean is called today in every language, and this is none of it.
    const OLD: &str = "Dandelion Knight";
    let folder = Folder::new("old-name-alone");
    let db = folder.open();
    uigf::tests::import(&db, &file(&[("04:05", 0, OLD)], without)).unwrap();
    // The game says that she was the only one in this second. Its list goes on behind her, so it has all of it.
    let earlier = stamped("1704308400000060100", "Slingshot", "2024-01-04 03:04:05");
    let jean = Pull {
        rank_type: 5,
        item_type: "Character".into(),
        ..stamped(&real(60_100).to_string(), "Jean", "2024-01-05 03:04:05")
    };
    let marks = SyncMarks::from([("301".to_owned(), jean.id.clone())]);
    let [account] = super::file(UID, 8, vec![earlier, jean]);
    db.save_download(&Download::of(&db, account, &marks))
        .unwrap();
    let saved = items_and_ends(&db);
    assert_eq!(saved.len(), 3, "{saved:?}");
    assert_eq!(saved[1], ("Jean".into(), "60100".into()));

    // Two lists of ten that differ in this name, whichever comes first.
    let ten = |hero: &'static str| {
        let names = [
            "Raven Bow",
            "Raven Bow",
            "Cool Steel",
            "Cool Steel",
            "Slingshot",
            "Raven Bow",
            hero,
            "Cool Steel",
            "Slingshot",
            "Diona",
        ];
        file(&names.map(|name| ("04:05", 0, name)), without)
    };
    for names in [[OLD, "Jean"], ["Jean", OLD]] {
        let rows = names_and_marks("old-name-of-ten", &names.map(ten));
        assert_eq!(rows.len(), 10, "{rows:?}");
        assert_eq!(rows[6], ("Jean".into(), false), "{rows:?}");
    }
}

/// The names of the rows of that ten-pull after these files, and whether each is marked. Each file is read twice.
fn names_and_marks(tag: &str, files: &[String]) -> Vec<(String, bool)> {
    let folder = Folder::new(tag);
    let db = folder.open();
    for file in files.iter().flat_map(|file| [file, file]) {
        uigf::tests::import(&db, file).unwrap();
    }
    let account = db.load(Game::Hk4e, UID).unwrap().unwrap();
    let of_the_ten = |pull: &&SavedPull| !pull.time.starts_with("2024-01-06");
    let name = |pull: &SavedPull| account.items[pull.item].name.clone();
    let pulls = account.pulls.iter().filter(of_the_ten);
    pulls.map(|pull| (name(pull), pull.maybe_twice)).collect()
}

/// How many pulls of an item count after these files, and how many more rows of it are marked.
fn how_many(tag: &str, files: &[String], item: &str) -> (usize, usize) {
    let rows = names_and_marks(tag, files).into_iter();
    let (marked, counted): (Vec<_>, Vec<_>) = rows
        .filter(|(name, _)| name == item)
        .partition(|(_, is_marked)| *is_marked);
    (counted.len(), marked.len())
}

#[test]
fn a_pull_that_two_lists_with_gaps_have_in_another_place_counts_once() {
    // Each list lacks pulls of the ten. Where most pulls are the same in both, one item is there twice: before the others
    // and behind them. With one of the others there once more it is a single pull, and that makes no more than ten either.
    const SWORD: &str = "Cool Steel";
    const BOW: &str = "Raven Bow";
    const SLING: &str = "Slingshot";
    let count = |tag: &str, lists: [&[&'static str]; 2], item: &str| {
        let files = lists.map(|names| {
            let rows: Vec<Row> = names.iter().map(|name| ("04:05", 0, *name)).collect();
            file(&rows, without)
        });
        how_many(tag, &files, item)
    };
    let bow = count(
        "place-of-a-bow",
        [&[SWORD, SWORD, BOW, SLING], &[BOW, SWORD, SWORD, SLING]],
        BOW,
    );
    let before = count(
        "place-before-bows",
        [
            &["Diona", BOW, BOW, BOW],
            &[SLING, BOW, BOW, "Diona", SLING, BOW],
        ],
        "Diona",
    );
    let behind = count(
        "place-behind-swords",
        [
            &[SWORD, SWORD, BOW, "Diona", SLING],
            &[SWORD, "Diona", SLING, SWORD, BOW, SLING, BOW],
        ],
        "Diona",
    );
    // One that counts, and one that is marked.
    assert_eq!([bow, before, behind], [(1, 1); 3]);
}

#[test]
fn a_pull_that_two_lists_with_one_rounded_id_leave_open_is_marked_and_not_dropped() {
    const SWORD: &str = "Cool Steel";
    const BOW: &str = "Raven Bow";
    const SLING: &str = "Slingshot";
    // Two lists that each lack pulls of a ten-pull: the names of its first ones, and which of them they have.
    let after = |pulls: &[&'static str], lists: [Range<usize>; 2], id: fn(i64) -> String| {
        let files = lists.map(|list| {
            let end = |at: usize| 60_100 + 100 * i64::try_from(at).unwrap();
            let rows: Vec<Row> = list.map(|at| ("04:05", end(at), pulls[at])).collect();
            file(&rows, id)
        });
        names_and_marks("rounded-open", &files)
    };
    // What a spreadsheet leaves of the ids is the same for all ten. Only the places say that there were four.
    let mut rows = after(&[SWORD, BOW, SLING, SWORD], [0..3, 1..4], digits15);
    rows.sort();
    let marks = rows
        .iter()
        .map(|(name, is_marked)| (name.as_str(), *is_marked));
    let four = [(SWORD, false), (SWORD, true), (BOW, false), (SLING, false)];
    assert_eq!(marks.collect::<Vec<_>>(), four);

    // There are never fewer rows than the two lists prove: all but those that can be in both. No list here has each of its
    // items twice or more often, or it could be one that has its pulls more than once.
    let ten = [SWORD, BOW, SWORD, SLING, SWORD, SLING, BOW, BOW, BOW, SLING];
    for (end, begin) in (3..7).flat_map(|end| (1..6).map(move |begin| (end, begin))) {
        let (first, last) = (&ten[..end], &ten[begin..]);
        let mut in_both = vec![vec![0; last.len() + 1]; first.len() + 1];
        for (x, a) in first.iter().enumerate() {
            for (y, b) in last.iter().enumerate() {
                let one_more = in_both[x][y] + usize::from(a == b);
                in_both[x + 1][y + 1] = one_more.max(in_both[x][y + 1]).max(in_both[x + 1][y]);
            }
        }
        let proven = first.len() + last.len() - in_both[first.len()][last.len()];
        let rows = after(&ten, [begin..10, 0..end], js).len();
        assert!(rows >= proven, "{rows} of {proven}: {last:?}, {first:?}");
    }
}

#[test]
fn an_id_at_the_wrong_one_of_two_equal_pulls_makes_no_third_one() {
    // The first list has no ids. The second one has the game's id of one of two equal pulls, and nothing shows of which.
    // The third one shows it: the other one has another id. No list has more than two.
    let whole = |end: i64| real(end).to_string();
    let all_digits: fn(i64) -> String = |end| (real(end) / 256 * 256).to_string();
    let slingshots = [
        file(
            &[
                ("04:05", 0, "Slingshot"),
                ("04:05", 0, "Cool Steel"),
                ("04:05", 0, "Slingshot"),
                ("04:05", 0, "Raven Bow"),
            ],
            without,
        ),
        file(
            &[
                ("04:05", 52_490, "Slingshot"),
                ("04:05", 52_595, "Raven Bow"),
            ],
            whole,
        ),
        file(
            &[
                ("04:05", 52_252, "Slingshot"),
                ("04:05", 52_484, "Cool Steel"),
                ("04:05", 52_490, "Slingshot"),
            ],
            all_digits,
        ),
    ];
    let swords = [
        file(
            &[
                ("04:05", 0, "Cool Steel"),
                ("04:05", 0, "Raven Bow"),
                ("04:05", 0, "Cool Steel"),
            ],
            without,
        ),
        file(
            &[
                ("04:05", 62_024, "Cool Steel"),
                ("04:05", 62_032, "Raven Bow"),
            ],
            whole,
        ),
        file(
            &[
                ("04:05", 62_006, "Cool Steel"),
                ("04:05", 62_032, "Raven Bow"),
            ],
            whole,
        ),
    ];
    let count = [
        how_many("wrong-slingshot", &slingshots, "Slingshot"),
        how_many("wrong-sword", &swords, "Cool Steel"),
    ];
    assert_eq!(count, [(2, 1), (2, 1)]);
}

#[test]
fn a_list_that_contradicts_the_ids_of_the_game_moves_nothing_the_second_time() {
    // The game has Diona before Jean. The list has two of Jean, and Diona behind both. A sword has taken the rounded id
    // that all of them have.
    let first = [("05:05", 68_938, "Diona"), ("05:05", 69_208, "Jean")];
    let second = [
        ("04:05", 66_000, "Cool Steel"),
        ("04:05", 66_100, "Cool Steel"),
        ("05:05", 68_700, "Jean"),
        ("05:05", 68_800, "Jean"),
        ("05:05", 68_938, "Diona"),
    ];
    let whole = |end: i64| real(end).to_string();
    let files = [file(&first, whole), file(&second, digits15)];
    let after = read_each_twice("against-the-ids", &files);
    assert_eq!(after[1], ["60000", "", "68938", "69208"]);
}
