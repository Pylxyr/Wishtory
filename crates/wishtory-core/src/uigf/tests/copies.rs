//! Which rows of two sources, or of one, are the same pull. A row is only given up when something proves that it is a
//! copy: a pull that is there twice can be put right later, a lost one cannot.

use super::{
    files::{SECOND, UID, doubts, file_of, from_the_game, names, paimon, row, that_knows_the_hero},
    *,
};
use crate::db::{AccountPulls, Download, SyncMarks};

const TEN: [&str; 10] = [
    "Raven Bow",
    "Raven Bow",
    "Cool Steel",
    "Slingshot",
    "Diona",
    "Raven Bow",
    "Cool Steel",
    "Jean",
    "Slingshot",
    "Magic Guide",
];

fn rank_of(name: &str) -> u8 {
    match name {
        "Jean" => 5,
        "Diona" => 4,
        _ => 3,
    }
}

/// The ten-pull above in one second, with these ids.
fn ten(ids: impl Iterator<Item = String>) -> Vec<Value> {
    let rows = ids.zip(TEN);
    rows.map(|(id, name)| row(&id, name, rank_of(name), SECOND))
        .collect()
}

/// Ids as the game gives them, `step` apart. The hour of the pull began at 1704394800.
fn of_the_game(first: i64, step: i64) -> impl Iterator<Item = String> {
    (0..).map(move |n| (1_704_394_800_000_000_000 + first + n * step).to_string())
}

fn without_ids() -> impl Iterator<Item = String> {
    std::iter::repeat_with(String::new)
}

/// As a program with JavaScript numbers writes an id.
#[expect(clippy::cast_precision_loss, reason = "that is what those tools do")]
fn rounded(id: &str) -> String {
    (id.parse::<i64>().unwrap() as f64).to_string()
}

fn ids(db: &Db) -> Vec<String> {
    let pulls = db.pulls_for("hk4e", UID).unwrap();
    pulls.into_iter().map(|p| p.id).collect()
}

fn give(db: &Db, rows: &[Value]) -> ImportSummary {
    import(db, &file_of("other", UID, &json!(rows))).unwrap()
}

fn says_that_some_may_be_there_twice(summary: &ImportSummary) -> bool {
    let warnings = &mut summary.warnings.iter();
    warnings.any(|w| w.contains("may be saved twice"))
}

/// What the game's server lists, of one pool.
fn from_the_server(db: &Db, pulls: &[(&str, &str, &str)]) -> Saved {
    let list = pulls.iter().map(|(id, name, time)| Pull {
        time: (*time).into(),
        ..from_the_game(id, name, rank_of(name))
    });
    let account = AccountPulls {
        game: Game::Hk4e,
        uid: UID.into(),
        tz: 8,
        pulls: list.collect(),
    };
    let newest = account.pulls.last().unwrap().id.clone();
    let marks = SyncMarks::from([("301".into(), newest)]);
    db.save_download(&Download::of(db, account, &marks))
        .unwrap()
}

#[test]
fn two_equal_weapons_under_one_rounded_id_stay_two_among_ids_that_are_whole() {
    let db = temp_db("rounded-among-whole-ones");
    // Somebody put a rounded file and a whole one together: this ten-pull is from the first, the others are not.
    let mut rows = Vec::new();
    for hour in 0..12 {
        let id = 1_704_348_000_000_000_301_i64 + hour * 3_600_000_000_000;
        let time = format!("2024-01-04 {:02}:04:05", 14 + hour);
        rows.push(row(&id.to_string(), "Slingshot", 3, &time));
    }
    rows.truncate(10);
    let ten: Vec<Value> = ten(of_the_game(400, 9).map(|id| rounded(&id)));
    assert_eq!(ten[0]["id"], ten[1]["id"], "two bows under one id");
    rows.extend(ten);
    let summary = give(&db, &rows);
    assert_eq!((summary.added, summary.skipped), (20, 0));
    assert_eq!(names(&db, UID)[10..], TEN);
}

#[test]
fn an_id_made_of_the_time_and_the_item_does_not_lose_the_second_weapon() {
    let db = temp_db("ids-from-content");
    // The same for every Raven Bow of this second.
    let made = TEN.map(|name| {
        let letters = name.bytes().map(u64::from).sum::<u64>();
        (77_000_000_000_000 + letters).to_string()
    });
    let summary = give(&db, &ten(made.into_iter()));
    assert_eq!((summary.added, summary.skipped), (10, 0));
    assert_eq!(names(&db, UID), TEN);
}

#[test]
fn a_file_with_every_row_twice_adds_each_pull_once() {
    // Whole ids, rounded ones and none; one list behind the other, and every row beside its copy.
    let lists: [(&str, Vec<Value>); 3] = [
        ("whole", ten(of_the_game(301, 9))),
        ("rounded", ten(of_the_game(301, 9).map(|id| rounded(&id)))),
        ("none", ten(without_ids())),
    ];
    for (tag, list) in lists {
        let behind = [list.clone(), list.clone()].concat();
        let beside: Vec<Value> = list.iter().flat_map(|row| [row, row]).cloned().collect();
        for (way, rows) in [("behind", behind), ("beside", beside)] {
            let db = temp_db(&format!("twice-{tag}-{way}"));
            let summary = give(&db, &rows);
            assert_eq!((summary.added, summary.skipped), (10, 10), "{tag} {way}");
            assert_eq!(names(&db, UID), TEN, "{tag} {way}");
            assert!(!says_that_some_may_be_there_twice(&summary));
        }
    }
}

#[test]
fn more_rows_than_a_ten_pull_has_all_stay_when_nothing_shows_the_copies() {
    let list = ten(without_ids());
    let without = |a: usize, b: usize| -> Vec<Value> {
        let rows = list.iter().enumerate();
        rows.filter(|(at, _)| *at != a && *at != b)
            .map(|(_, row)| row.clone())
            .collect()
    };
    // Each list lacks one of two bows that were made one after the other, and another pull. Together they have nine
    // pulls, and nobody can know from them what the tenth was.
    let db = temp_db("maybe-twice");
    let summary = give(&db, &[without(0, 9), without(1, 8)].concat());
    assert_eq!((summary.added, summary.skipped), (16, 0));
    assert!(
        says_that_some_may_be_there_twice(&summary),
        "{:?}",
        summary.warnings
    );
    // These two lists only fit one ten-pull. In the second case one of them is whole, and in the third both have two
    // bows, but not the same two.
    for (tag, rows) in [
        ("two-parts", [&list[..8], &list[2..]].concat()),
        ("one-part", [&list[3..9], &list[..]].concat()),
        ("two-bows", [without(1, 1), without(5, 5)].concat()),
    ] {
        let db = temp_db(tag);
        let summary = give(&db, &rows);
        assert_eq!(summary.added, 10, "{tag}");
        assert_eq!(summary.skipped, rows.len() - 10, "{tag}");
        assert!(!says_that_some_may_be_there_twice(&summary));
        assert_eq!(names(&db, UID), TEN, "{tag}");
    }
}

#[test]
fn an_id_an_app_made_of_the_time_is_none_of_the_games() {
    let days = ["2024-01-03 03:04:05", "2024-01-04 03:04:05", SECOND];
    let real = [
        "1704222000000000301",
        "1704308400000000415",
        "1704394800000000527",
    ];
    // It begins with the second of its pull; or it counts back from the next pull that has one, as UIGF 2 and 3 ask.
    let of_the_second = [
        "1704222245000000001",
        "1704308645000000001",
        "1704395045000000001",
    ];
    let filled_in = [
        "1704394800000000525",
        "1704394800000000526",
        "1704394800000000527",
    ];
    let file = |ids: [&str; 3]| -> Vec<Value> {
        let rows = ids.iter().zip(days);
        rows.map(|(id, day)| row(id, "Raven Bow", 3, day)).collect()
    };
    for made_up in [of_the_second, filled_in] {
        for order in [[made_up, real], [real, made_up]] {
            let db = temp_db("made-of-the-time");
            assert_eq!(give(&db, &file(order[0])).added, 3);
            assert_eq!(give(&db, &file(order[1])).added, 0, "{order:?}");
            assert_eq!(ids(&db), real, "{order:?}");
        }
    }
}

#[test]
fn ids_of_a_uid_that_ends_in_zeros_are_believed() {
    const UID: &str = "800000100";
    let db = temp_db("uid-00");
    let same = row("1704394800000000300", "Cool Steel", 3, SECOND);
    let others = [
        row("1704394800000000400", "Raven Bow", 3, SECOND),
        row("1704394800000000500", "Slingshot", 3, SECOND),
    ];
    let of_the_game = |rows: &Value| import(&db, &file_of("other", UID, rows)).unwrap();
    // One pull is listed twice.
    let summary = of_the_game(&json!([same, same, others[0], others[1]]));
    assert_eq!((summary.added, summary.skipped), (3, 1));
    // What nobody knows yet has one id in two languages.
    let hero = |name| json!([row("1704481200000000300", name, 5, "2024-01-06 03:04:05")]);
    assert_eq!(of_the_game(&hero("Brand New Hero")).added, 1);
    assert_eq!(of_the_game(&hero("新しい英雄")).added, 0);
    // The ids of the game take the place of those Wishtory made for a Paimon.moe file.
    let earlier = "2024-01-04 03:04:05";
    let of_paimon = paimon(&["cool_steel", "raven_bow"]);
    let of_paimon = of_paimon.replace(SECOND, earlier).replace(files::UID, UID);
    assert_eq!(import(&db, &of_paimon).unwrap().added, 2);
    let real = ["1704308400000000100", "1704308400000000200"];
    let rows = [
        row(real[0], "Cool Steel", 3, earlier),
        row(real[1], "Raven Bow", 3, earlier),
    ];
    assert_eq!(of_the_game(&json!(rows)).added, 0);
    let saved = db.pulls_for("hk4e", UID).unwrap();
    let saved: Vec<&str> = saved.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(saved[..2], real);
}

#[test]
fn a_file_that_knows_the_place_of_a_pull_puts_it_there() {
    let items = [
        "Raven Bow",
        "Jean",
        "Cool Steel",
        "Slingshot",
        "Magic Guide",
        "Black Tassel",
        "Emerald Orb",
        "Debate Club",
        "Skyrider Sword",
        "Harbinger of Dawn",
    ];
    let keys = items.map(|name| name.to_lowercase().replace(' ', "_"));
    let of_paimon = paimon(&keys.each_ref().map(String::as_str));
    let mut with_a_hole: Vec<Value> = (301..)
        .zip(items)
        .map(|(n, name)| row(&format!("1704394800000000{n}"), name, 3, SECOND))
        .collect();
    with_a_hole.remove(1);
    // Whichever comes first.
    let db = temp_db("place-first");
    import(&db, &of_paimon).unwrap();
    assert_eq!(give(&db, &with_a_hole).added, 0);
    assert_eq!(names(&db, UID), items);
    let db = temp_db("place-last");
    give(&db, &with_a_hole);
    assert_eq!(import(&db, &of_paimon).unwrap().added, 1);
    assert_eq!(names(&db, UID), items);
    // A file of which nobody can say where its pull goes, and then one that shows it. A tool's file with a single second
    // may have the newest first; the saved pulls show which way it goes.
    let of_a_tool = |names: &[&str]| {
        let rows = names.iter().map(|name| match *name {
            "Jean" => row("", name, 5, SECOND),
            _ => row("", name, 3, SECOND),
        });
        file_of("other", UID, &rows.collect())
    };
    let oldest_first = of_a_tool(&items);
    let mut backwards = items;
    backwards.reverse();
    let newest_first = of_a_tool(&backwards);
    for whole in [&of_paimon, &oldest_first, &newest_first] {
        let db = temp_db("place-later");
        give(&db, &with_a_hole);
        give(&db, &[row("", "Jean", 5, SECOND)]);
        assert_eq!(names(&db, UID).len(), 10);
        assert_eq!(import(&db, whole).unwrap().added, 0);
        assert_eq!(names(&db, UID), items);
    }
}

#[test]
fn ids_that_go_up_and_down_say_nothing_about_the_order() {
    let db = temp_db("unordered-ids");
    let hashes = ["91", "12", "77", "35", "60", "18", "83", "42", "29", "55"];
    give(&db, &ten(hashes.iter().map(ToString::to_string)));
    assert_eq!(names(&db, UID), TEN);
}

#[test]
fn a_rarity_that_was_worked_out_never_replaces_one_a_source_stated() {
    // In a Paimon.moe file the last of three can be a 4★ or a 5★, and it is taken for the more likely one.
    let of_paimon = paimon(&["raven_bow", "cool_steel", "brand_new_hero"]).replace(
        r#""id":"brand_new_hero","pity":1"#,
        r#""id":"brand_new_hero","pity":3"#,
    );
    let stated = [
        row("1704394800000000301", "Raven Bow", 3, SECOND),
        row("1704394800000000302", "Cool Steel", 3, SECOND),
        row("1704394800000000303", "Brand New Hero", 5, SECOND),
    ];
    let rank = |db: &Db| db.pulls_for("hk4e", UID).unwrap()[2].rank_type;
    let db = temp_db("stated-first");
    give(&db, &stated);
    import(&db, &of_paimon).unwrap();
    assert_eq!((names(&db, UID).len(), rank(&db)), (3, 5));

    let db = temp_db("worked-out-first");
    import(&db, &of_paimon).unwrap();
    assert_eq!(rank(&db), 4, "the test needs one that is wrong");
    // On another PC our own file still says that nobody has stated it.
    let (ours, _) = export(&db, ExportFormat::Uigf4, None, None).unwrap();
    let there = temp_db("worked-out-elsewhere");
    import(&there, &ours).unwrap();
    for db in [&db, &there] {
        assert_eq!(rank(db), 4);
        give(db, &stated);
        assert_eq!((names(db, UID).len(), rank(db)), (3, 5));
    }
    give(&there, &stated);
    import(&there, &ours).unwrap();
    assert_eq!(rank(&there), 5);
}

#[test]
fn a_list_that_ends_inside_a_ten_pull_removes_none_of_it() {
    let db = temp_db("list-ends");
    let two = [
        row("1704394800000000121", "Raven Bow", 3, SECOND),
        row("1704394800000000122", "Raven Bow", 3, SECOND),
    ];
    give(&db, &two);
    let later = ("1704481200000000300", "Jean", "2024-01-06 03:04:05");
    let saved = from_the_server(&db, &[("1704394800000000122", "Raven Bow", SECOND), later]);
    assert_eq!((saved.added.len(), saved.repeats_removed), (1, 0));
    assert_eq!(names(&db, UID), ["Raven Bow", "Raven Bow", "Jean"]);
}

#[test]
fn two_tools_that_count_from_one_keep_a_new_item_in_its_place() {
    let file = |hero: &str| -> Vec<Value> {
        let mut items = ["Slingshot"; 10];
        items[2] = hero;
        (items.into_iter().zip(1..))
            .map(|(name, n)| row(&n.to_string(), name, 3, SECOND))
            .collect()
    };
    let db = temp_db("two-counters");
    give(&db, &file("Brand New Hero"));
    give(&db, &file("新しい英雄"));
    // A third one has other numbers, and one that names both.
    give(&db, &file("새로운 영웅"));
    db.use_catalog(that_knows_the_hero()).unwrap();
    let mut expected = ["Slingshot"; 10];
    expected[2] = "Brand New Hero";
    assert_eq!(names(&db, UID), expected);
}

#[test]
fn a_file_read_again_changes_no_id() {
    // Two tools that count from 1 in every wish: the numbers of one pull are free again once it has a better id.
    let db = temp_db("read-again");
    let earlier = "2024-01-04 03:04:05";
    let one = [
        row("1", "Raven Bow", 3, earlier),
        row("2", "Slingshot", 3, SECOND),
    ];
    let two = [
        row("1", "Slingshot", 3, SECOND),
        row("2", "Cool Steel", 3, "2024-01-06 03:04:05"),
    ];
    for file in [&one[..], &two, &one, &two] {
        give(&db, file);
    }
    let (after, items) = (ids(&db), names(&db, UID));
    assert_eq!(items, ["Raven Bow", "Slingshot", "Cool Steel"]);
    for file in [&one[..], &two, &two, &one] {
        assert_eq!(give(&db, file).added, 0);
        assert_eq!(ids(&db), after);
    }
}

#[test]
fn an_id_that_only_looks_rounded_stays_when_a_tool_that_rounds_comes_later() {
    let real: Vec<String> = of_the_game(12, 4).take(10).collect();
    assert_eq!(real[7], "1704394800000000040");
    let looks_rounded: Vec<String> = of_the_game(256 - 27, 3).take(10).collect();
    assert_eq!(looks_rounded[9], "1704394800000000256");
    let whole = ten(looks_rounded.iter().cloned());
    let db = temp_db("whole-and-looks-rounded");
    give(&db, &whole);
    let (ours, _) = export(&db, ExportFormat::Uigf4, None, None).unwrap();
    let there = temp_db("whole-elsewhere");
    import(&there, &ours).unwrap();
    // The other program has it from a neighbour, and says something else about this one.
    let of_the_tool = ten(looks_rounded.iter().map(|id| rounded(id)));
    for db in [&db, &there] {
        assert_eq!(give(db, &of_the_tool).added, 0);
        assert_eq!(ids(db), looks_rounded);
    }
}

#[test]
fn a_file_is_only_read_as_so_many_lists_as_its_ten_pulls_allow() {
    // Every weapon is in this ten-pull twice or four times, so in two lists of it four times or eight.
    let items = [
        "Raven Bow",
        "Cool Steel",
        "Slingshot",
        "Raven Bow",
        "Magic Guide",
        "Magic Guide",
        "Slingshot",
        "Cool Steel",
        "Raven Bow",
        "Raven Bow",
    ];
    let list: Vec<Value> = items.map(|name| row("", name, 3, SECOND)).into();
    let db = temp_db("two-lists-of-pairs");
    let summary = give(&db, &[&list[..], &list].concat());
    assert_eq!((summary.added, summary.skipped), (10, 10));
    assert_eq!(names(&db, UID), items);
    // The same ten-pull three times on three days is no file with everything twice.
    let db = temp_db("ten-pulls-of-pairs");
    let days = ["2024-01-03 03:04:05", "2024-01-04 03:04:05", SECOND];
    let rows = days.map(|day| items.map(|name| row("", name, 3, day)));
    let summary = give(&db, &rows.concat());
    assert_eq!((summary.added, summary.skipped), (30, 0));
}

#[test]
fn our_own_file_says_which_ids_only_look_rounded() {
    let db = temp_db("looks-rounded");
    // As a tool with JavaScript numbers would write it, but the game said it.
    let real = "1704394800000064500";
    from_the_server(&db, &[(real, "Cool Steel", SECOND)]);
    let (text, _) = export(&db, ExportFormat::Uigf4, None, None).unwrap();
    let there = temp_db("looks-rounded-there");
    assert_eq!(import(&there, &text).unwrap().added, 1);
    // The same number from a tool that rounds in another way.
    give(
        &there,
        &[row("1704394800000064512", "Cool Steel", 3, SECOND)],
    );
    assert_eq!(ids(&there), [real]);
}

/// The ten-pull above with the places that a source has of it.
fn part_of_ten(places: &[usize], ids: impl Iterator<Item = String>) -> Vec<Value> {
    let rows = ten(ids).into_iter().enumerate();
    rows.filter_map(|(at, row)| places.contains(&at).then_some(row))
        .collect()
}

/// Two sources that both lack pulls of the ten above: the first has the first bow and the first sword, the second
/// another bow and another sword. Five pulls are saved for certain, and two rows that can be another one or not.
fn with_two_holes(name: &str) -> (TempDb, [Vec<Value>; 2]) {
    let db = temp_db(name);
    let one = part_of_ten(&[0, 2, 3, 7], of_the_game(101, 1));
    let two = part_of_ten(&[1, 4, 6], without_ids());
    give(&db, &one);
    let summary = give(&db, &two);
    assert_eq!((summary.added, summary.skipped), (1, 0));
    let said = &summary.warnings[0];
    assert!(said.starts_with("2 pulls of UID"), "{said}");
    assert!(said.contains("no source has the whole ten-pull"), "{said}");
    (db, [one, two])
}

#[test]
fn two_sources_with_a_hole_each_keep_what_can_be_two_pulls() {
    let (db, files) = with_two_holes("two-holes");
    assert_eq!((names(&db, UID).len(), doubts(&db)), (7, 2));
    // Neither file read again adds one, and our own file carries which ones they are.
    let before = ids(&db);
    for file in &files {
        let again = give(&db, file);
        assert_eq!((again.added, doubts(&db)), (0, 2));
        assert_eq!(ids(&db), before);
    }
    let (ours, _) = export(&db, ExportFormat::Uigf4, None, None).unwrap();
    let there = temp_db("two-holes-elsewhere");
    for added in [5, 0] {
        assert_eq!(import(&there, &ours).unwrap().added, added);
        assert_eq!((names(&there, UID).len(), doubts(&there)), (7, 2));
    }
    assert_eq!(import(&db, &ours).unwrap().added, 0);
    assert_eq!(ids(&db), before);
}

#[test]
fn whoever_has_the_whole_ten_pull_says_what_was_there_twice() {
    // A file with every pull, whatever its ids are.
    let whole = [
        ten(without_ids()),
        ten((1..).map(|n: i64| n.to_string())),
        ten(of_the_game(101, 1)),
    ];
    for whole in whole {
        let (db, _) = with_two_holes("whole-ten");
        give(&db, &whole);
        assert_eq!(names(&db, UID), TEN);
        assert_eq!(doubts(&db), 0);
    }
    // And the game.
    let (db, _) = with_two_holes("whole-ten-of-the-game");
    let ids: Vec<String> = of_the_game(101, 1).take(10).collect();
    let mut list: Vec<_> = (ids.iter().zip(TEN))
        .map(|(id, name)| (id.as_str(), name, SECOND))
        .collect();
    list.push(("1704481200000000300", "Jean", "2024-01-06 03:04:05"));
    from_the_server(&db, &list);
    assert_eq!(names(&db, UID)[..10], TEN);
    assert_eq!((names(&db, UID).len(), doubts(&db)), (11, 0));
}

#[test]
fn a_pull_that_may_be_there_twice_becomes_one_when_a_source_has_more_of_it() {
    let (db, _) = with_two_holes("three-holes");
    // A third source with a hole that has two bows, but nothing on the swords.
    let third = part_of_ten(&[0, 1, 3, 8, 9], without_ids());
    let summary = give(&db, &third);
    // The second slingshot, the last pull, and the bow that counts from now on.
    assert_eq!(summary.added, 3);
    let (saved, notes) = (
        db.pulls_for("hk4e", UID).unwrap(),
        db.notes_for(Game::Hk4e, UID).unwrap(),
    );
    let sure = saved.iter().filter(|pull| {
        pull.name == "Raven Bow" && !notes.get(&pull.id).is_some_and(|note| note.maybe_twice)
    });
    assert_eq!(sure.count(), 2);
}

#[test]
fn of_two_items_in_another_order_nobody_knows_which_is_there_twice() {
    // One source has the slingshot before the bow, the other one behind it. So one of the two was pulled twice.
    let db = temp_db("crossed");
    give(&db, &part_of_ten(&[3, 5], of_the_game(101, 1)));
    let mut other = part_of_ten(&[5, 8], without_ids());
    // Its times show that it has the oldest pull first.
    other.push(row("", "Jean", 5, "2024-01-06 03:04:05"));
    for _ in 0..2 {
        give(&db, &other);
        let mut left = names(&db, UID);
        left.sort_unstable();
        let both = ["Jean", "Raven Bow", "Raven Bow", "Slingshot", "Slingshot"];
        assert_eq!(
            (left.as_slice(), doubts(&db)),
            (both.map(String::from).as_slice(), 2)
        );
    }
    // The whole ten-pull says how often each is there.
    give(&db, &ten(of_the_game(101, 1)));
    assert_eq!(names(&db, UID)[..10], TEN);
    assert_eq!((names(&db, UID).len(), doubts(&db)), (11, 0));
}

#[test]
fn a_rounded_id_that_two_rows_have_does_not_make_a_second_pull_of_them() {
    // The file has its one pull twice, and nothing says whether it is one.
    let db = temp_db("doubled-and-rounded");
    give(&db, &[row("1704394800000000415", "Raven Bow", 3, SECOND)]);
    let twice = vec![row("1704394800000000512", "Raven Bow", 3, SECOND); 2];
    for _ in 0..2 {
        assert_eq!(give(&db, &twice).added, 0);
        assert_eq!((names(&db, UID).len(), doubts(&db)), (2, 1));
    }
}

#[test]
fn a_ten_pull_that_two_sources_complete_has_no_order_until_one_has_it_whole() {
    let db = temp_db("completed-by-two");
    let is_in_place = |db: &Db| {
        let pulls = db.load(Game::Hk4e, UID).unwrap().unwrap().pulls;
        assert_eq!(pulls.len(), 10);
        let count = pulls.iter().filter(|pull| pull.is_in_place).count();
        assert!(count == 0 || count == 10, "{count}");
        count == 10
    };
    give(&db, &part_of_ten(&[0, 2, 4, 6, 8], of_the_game(101, 1)));
    give(&db, &part_of_ten(&[1, 3, 5, 7, 9], without_ids()));
    assert!(!is_in_place(&db));
    give(&db, &ten(of_the_game(101, 1)));
    assert!(is_in_place(&db));
    assert_eq!(names(&db, UID), TEN);
}

#[test]
fn the_place_of_a_pull_between_equal_ones_is_not_known() {
    // The first source lacks the two at the fourth place, the second one of the three bows behind them. Which one that
    // was decides between which of the bows of the first source the two belong.
    let db = temp_db("between-equals");
    let list = |names: &[&str]| -> Vec<Value> {
        let at_the_time = names
            .iter()
            .map(|name| row("", name, rank_of(name), SECOND));
        // Its times show that it has the oldest pull first.
        let later = row("", "Jean", 5, "2024-01-06 03:04:05");
        at_the_time.chain([later]).collect()
    };
    let start = ["Slingshot", "Cool Steel", "Jean"];
    let bows = [
        "Raven Bow",
        "Raven Bow",
        "Raven Bow",
        "Magic Guide",
        "Slingshot",
    ];
    give(&db, &list(&[&start[..], &bows].concat()));
    give(
        &db,
        &list(&[&start[..], &["Diona", "Diona"], &bows[1..]].concat()),
    );
    let pulls = db.load(Game::Hk4e, UID).unwrap().unwrap().pulls;
    assert_eq!(pulls.len(), 11);
    assert!(pulls[..10].iter().all(|pull| !pull.is_in_place));
}

#[test]
fn a_new_item_is_found_in_its_place_when_the_pull_before_it_is_missing() {
    // Between equal bows. The second source has the new hero by another name and lacks the bow before it.
    let db = temp_db("new-item-in-its-place");
    let list = |names: &[&str]| -> Vec<Value> {
        let at_the_time = names
            .iter()
            .map(|name| row("", name, rank_of(name), SECOND));
        let later = row("", "Jean", 5, "2024-01-06 03:04:05");
        at_the_time.chain([later]).collect()
    };
    let mut ten = ["Raven Bow"; 10];
    (ten[4], ten[6], ten[8]) = ("Slingshot", "Brand New Hero", "Cool Steel");
    give(&db, &list(&ten));
    let mut other = ten.to_vec();
    other[6] = "新しい英雄";
    other.remove(5);
    assert_eq!(give(&db, &list(&other)).added, 0);
    assert_eq!(names(&db, UID)[..10], ten);
}

#[test]
fn a_name_nobody_knows_makes_no_other_pull_a_copy() {
    // The new name can be a known weapon in another language as well as a new one. Whatever it is taken for, all ten of
    // the first source are pulls.
    let list = |names: &[&str]| -> Vec<Value> {
        let at_the_time = names.iter().map(|name| row("", name, 3, SECOND));
        let later = row("", "Jean", 5, "2024-01-06 03:04:05");
        at_the_time.chain([later]).collect()
    };
    let mut ten = ["Raven Bow"; 10];
    (ten[2], ten[4], ten[6]) = ("Brand New Sword", "Slingshot", "Other New Sword");
    for lacks in 0..10 {
        let db = temp_db("name-nobody-knows");
        give(&db, &list(&ten));
        let mut other = ten.to_vec();
        (other[2], other[6]) = ("新しい剣", "別の剣");
        other.remove(lacks);
        give(&db, &list(&other));
        let saved = names(&db, UID);
        for name in [
            "Raven Bow",
            "Brand New Sword",
            "Slingshot",
            "Other New Sword",
        ] {
            let count =
                |names: &mut dyn Iterator<Item = &str>| names.filter(|n| *n == name).count();
            let (had, has) = (
                count(&mut ten.into_iter()),
                count(&mut saved.iter().map(String::as_str)),
            );
            assert!(
                has >= had,
                "without {lacks}: {name} {has} of {had} in {saved:?}"
            );
        }
    }
}

#[test]
fn two_names_that_can_be_one_item_give_up_no_pull() {
    // Both sources lack a bow, and each has the new item by a name of its own. Taken for two items, everything that
    // both have makes a whole ten-pull, with one bow less than there was.
    let db = temp_db("two-names-one-item");
    let list = |name: &str, lacks: usize| -> Vec<Value> {
        let mut ten = ["Raven Bow"; 10].to_vec();
        ten[3] = name;
        ten.remove(lacks);
        let at_the_time = ten.iter().map(|name| row("", name, 3, SECOND));
        let later = row("", "Jean", 5, "2024-01-06 03:04:05");
        at_the_time.chain([later]).collect()
    };
    give(&db, &list("Brand New Sword", 7));
    give(&db, &list("新しい剣", 1));
    let bows = names(&db, UID)
        .iter()
        .filter(|name| *name == "Raven Bow")
        .count();
    assert_eq!(bows, 9);
}

/// The ten-pull above with the new hero in these places, by one of its names, and without one of the pulls. The file
/// shows that it has the oldest pull first.
fn with_the_hero(name: &str, places: [usize; 2], lacks: usize) -> Vec<Value> {
    let mut ten = TEN.to_vec();
    for at in places {
        ten[at] = name;
    }
    ten.remove(lacks);
    let rank = |item: &str| if item == name { 5 } else { rank_of(item) };
    let at_the_time = ten.iter().map(|item| row("", item, rank(item), SECOND));
    let later = row("", "Cool Steel", 3, "2024-01-06 03:04:05");
    at_the_time.chain([later]).collect()
}

#[test]
fn two_pulls_in_places_that_are_known_stay_two_when_their_names_turn_out_to_be_one() {
    // Each source lacks one of the two heroes, and what is around the other shows where it was.
    let db = temp_db("two-known-places");
    give(&db, &with_the_hero("Brand New Hero", [4, 7], 4));
    give(&db, &with_the_hero("新しい英雄", [4, 7], 7));
    assert_eq!((names(&db, UID).len(), doubts(&db)), (11, 0));
    db.use_catalog(that_knows_the_hero()).unwrap();
    assert_eq!((names(&db, UID).len(), doubts(&db)), (11, 0));

    // The same history in our own file, read by a version that knows the hero.
    let from = temp_db("two-known-places-from");
    give(&from, &with_the_hero("Brand New Hero", [4, 7], 4));
    give(&from, &with_the_hero("新しい英雄", [4, 7], 7));
    let file = exported(&from, ExportFormat::Uigf4, Game::Hk4e, UID).to_string();
    let to = temp_db("two-known-places-to");
    to.use_catalog(that_knows_the_hero()).unwrap();
    import(&to, &file).unwrap();
    assert_eq!((names(&to, UID).len(), doubts(&to)), (11, 0));
}

#[test]
fn a_pull_whose_place_nobody_knows_may_be_there_twice_when_two_names_turn_out_to_be_one() {
    // Both sources have the hero right behind the same pull: it can be one pull, and can be two.
    let db = temp_db("one-unknown-place");
    give(&db, &with_the_hero("Brand New Hero", [4, 5], 5));
    give(&db, &with_the_hero("新しい英雄", [4, 5], 5));
    assert_eq!((names(&db, UID).len(), doubts(&db)), (11, 0));
    db.use_catalog(that_knows_the_hero()).unwrap();
    assert_eq!((names(&db, UID).len(), doubts(&db)), (11, 1));
}

#[test]
fn the_place_of_a_pull_in_a_list_that_contradicts_the_saved_one_is_not_known() {
    let nine = [
        "Raven Bow",
        "Cool Steel",
        "Slingshot",
        "Magic Guide",
        "Bloodtainted Greatsword",
        "Harbinger of Dawn",
        "Ferrous Shadow",
        "White Tassel",
        "Debate Club",
    ];
    let list = |names: &[&str]| -> Vec<Value> {
        let at_the_time = names
            .iter()
            .map(|name| row("", name, rank_of(name), SECOND));
        let later = row("", "Cool Steel", 3, "2024-01-06 03:04:05");
        at_the_time.chain([later]).collect()
    };
    let db = temp_db("contradicts-and-adds");
    give(&db, &list(&nine));
    // The two halves the other way round, and Diona between them.
    give(&db, &list(&[&nine[5..], &["Diona"], &nine[..5]].concat()));
    let pulls = db.load(Game::Hk4e, UID).unwrap().unwrap().pulls;
    assert_eq!(pulls.len(), 11);
    assert!(
        pulls[..10].iter().all(|pull| !pull.is_in_place),
        "{:?}",
        names(&db, UID)
    );
}

#[test]
fn a_whole_ten_pull_with_two_new_items_leaves_nothing_open() {
    // Nobody knows the two heroes, and by their kind and rarity they can be one. But one list has both.
    let db = temp_db("two-new-items");
    let mut ten = TEN.to_vec();
    (ten[2], ten[6]) = ("Brand New Hero", "Other New Hero");
    let rank = |name: &str| {
        if name.ends_with("Hero") {
            5
        } else {
            rank_of(name)
        }
    };
    let list = |names: &[&str]| -> Vec<Value> {
        let rows = names.iter().map(|name| row("", name, rank(name), SECOND));
        rows.collect()
    };
    let without_them: Vec<&str> = ten.iter().filter(|name| rank(name) < 5).copied().collect();
    give(&db, &list(&without_them));
    give(&db, &list(&ten));
    assert_eq!((names(&db, UID).len(), doubts(&db)), (10, 0));
}

#[test]
fn a_pull_that_comes_with_the_whole_list_is_not_taken_for_the_marked_one() {
    // The first source has the ids of the game and lacks two pulls; the tool that rounds them has lost the last one
    // too, and has it the next time. The other Diona then is marked with the rounded id of her own pull.
    let db = temp_db("not-the-marked-one");
    let mut ten: Vec<(String, &str)> = of_the_game(101, 100).zip(TEN).collect();
    (ten[7].1, ten[9].1) = ("Diona", "Diona");
    ten[4].1 = "Magic Guide";
    let rows = |of: &[(String, &str)], is_rounded: bool| -> Vec<Value> {
        let id = |id: &str| {
            if is_rounded {
                rounded(id)
            } else {
                id.to_owned()
            }
        };
        let row = |(of, name): &(String, &str)| row(&id(of), name, rank_of(name), SECOND);
        of.iter().map(row).collect()
    };
    give(&db, &rows(&ten[1..9], false));
    give(&db, &rows(&ten[..9], true));
    assert!(doubts(&db) > 0);
    give(&db, &rows(&ten, true));
    let expected: Vec<&str> = ten.iter().map(|(_, name)| *name).collect();
    assert_eq!(
        (names(&db, UID), doubts(&db)),
        (expected.iter().map(ToString::to_string).collect(), 0)
    );
    // Every pull that had the id of the game has it still.
    let ids = ids(&db);
    assert!(ten[1..9].iter().all(|(id, _)| ids.contains(id)), "{ids:?}");
}

#[test]
fn a_list_with_every_pull_is_the_best_guess_at_an_order_nobody_knows() {
    // Three files with this one second and no ids: nothing shows which way they go, or how two of them belong together.
    let db = temp_db("best-guess");
    give(&db, &part_of_ten(&[0, 2, 4, 6, 8, 9], without_ids()));
    give(&db, &part_of_ten(&[1, 3, 5, 7], without_ids()));
    assert_ne!(names(&db, UID)[..10], TEN);
    give(&db, &ten(without_ids()));
    assert_eq!(names(&db, UID), TEN);
    // The other way round is the same list, and no reason to change anything.
    let before = ids(&db);
    let mut turned = ten(without_ids());
    turned.reverse();
    give(&db, &turned);
    assert_eq!(
        (names(&db, UID), ids(&db)),
        (TEN.map(str::to_owned).to_vec(), before)
    );
    assert!(
        ids(&db)
            .iter()
            .all(|id| id[id.len() - 3..].parse::<u32>().unwrap() >= 500)
    );
}

#[test]
fn of_equal_pulls_the_ids_of_the_game_show_which_is_which() {
    // Three of the pulls are known with the game's ids: a sword, a bow behind it and a sword behind that. The first
    // sword of the ten has none, and only the whole list says where it was.
    let db = temp_db("ids-among-equals");
    let ten = ["Cool Steel", "Raven Bow", "Cool Steel", "Slingshot", "Jean"];
    let ten: Vec<&str> = [
        &ten[..],
        &["Magic Guide", "Diona", "Debate Club"],
        &ten[3..4],
        &["White Tassel"],
    ]
    .concat();
    let real: Vec<String> = of_the_game(101, 100).take(10).collect();
    let list = |places: &[usize], id: &dyn Fn(usize) -> String| -> Vec<Value> {
        let row = |at: &usize| row(&id(*at), ten[*at], rank_of(ten[*at]), SECOND);
        places.iter().map(row).collect()
    };
    let none = |_: usize| String::new();
    // Nothing shows an order in the first file.
    give(&db, &list(&[4, 0, 5, 6, 7, 8, 9], &none));
    give(&db, &list(&[1, 2, 3], &|at| real[at].clone()));
    let mut whole = list(&(0..10).collect::<Vec<_>>(), &none);
    whole.push(row("", "Jean", 5, "2024-01-06 03:04:05"));
    give(&db, &whole);
    assert_eq!(names(&db, UID)[..10], ten);
    let ids = ids(&db);
    assert_eq!(ids[1..4], real[1..4]);
}

#[test]
fn two_lists_of_ten_that_contradict_each_other_keep_every_pull() {
    // Both have all ten, and one has a second Diona where the other has a bow. Her two ids are of the game.
    let db = temp_db("two-tens");
    let mut saved = ten(of_the_game(101, 100));
    saved[5] = row(saved[5]["id"].as_str().unwrap(), "Diona", 4, SECOND);
    give(&db, &saved);
    let said = give(&db, &ten(without_ids()));
    assert!(
        says_that_some_may_be_there_twice(&said),
        "{:?}",
        said.warnings
    );
    assert_eq!(names(&db, UID).len(), 11);
}

#[test]
fn a_rounded_id_that_ends_like_the_uid_does_not_make_two_pulls_one() {
    // Two swords of a ten-pull, of which the file has nothing else. Rounded, both end in the two zeros of the UID.
    let db = temp_db("rounded-like-the-uid");
    let uid = "800000100";
    let id = rounded("1704394800000060081");
    assert!(id.ends_with("00"));
    let two = json!([
        row(&id, "Cool Steel", 3, SECOND),
        row(&id, "Cool Steel", 3, SECOND)
    ]);
    assert_eq!(import(&db, &file_of("other", uid, &two)).unwrap().added, 1);
    let account = db.load(Game::Hk4e, uid).unwrap().unwrap();
    let marks: Vec<bool> = account.pulls.iter().map(|pull| pull.maybe_twice).collect();
    assert_eq!(marks, [false, true]);
}

/// Files of one second and a later pull, which shows that the oldest pull comes first.
fn in_order(rows: &[(&str, &str)]) -> Vec<Value> {
    let at_the_time = rows
        .iter()
        .map(|(id, name)| row(id, name, rank_of(name), SECOND));
    let later = row("", "Jean", 5, "2024-01-06 03:04:05");
    at_the_time.chain([later]).collect()
}

#[test]
fn a_rounded_id_does_not_decide_which_of_two_pulls_is_there_twice() {
    // One list has the greatsword before the sword and the other has it behind. The rounded ids of the greatsword can be
    // one, but every other id near it could be too.
    let db = temp_db("rounded-decides-nothing");
    let great = "Bloodtainted Greatsword";
    let first = [
        ("1704394800000060000", great),
        ("", "Cool Steel"),
        ("", "Raven Bow"),
    ];
    give(&db, &in_order(&first));
    let near = rounded("1704394800000060081");
    let second = ["Slingshot", "Cool Steel", great, "Raven Bow"].map(|name| (near.as_str(), name));
    give(&db, &in_order(&second));
    let account = db.load(Game::Hk4e, UID).unwrap().unwrap();
    let mut counted: Vec<(String, bool)> = Vec::new();
    for pull in &account.pulls {
        counted.push((account.items[pull.item].name.clone(), pull.maybe_twice));
    }
    let count = |name: &str, marked: bool| {
        counted
            .iter()
            .filter(|(n, m)| n == name && *m == marked)
            .count()
    };
    assert_eq!(
        [great, "Cool Steel"].map(|name| count(name, false)),
        [1, 1],
        "{counted:?}"
    );
    assert_eq!(
        [great, "Cool Steel"].map(|name| count(name, true)),
        [1, 1],
        "{counted:?}"
    );
}

#[test]
fn a_list_that_contradicts_and_adds_changes_nothing_the_second_time() {
    let names_in = |names: &[&'static str]| -> Vec<Value> {
        in_order(&names.iter().map(|name| ("", *name)).collect::<Vec<_>>())
    };
    let db = temp_db("contradicts-twice");
    give(
        &db,
        &names_in(&[
            "Diona",
            "Slingshot",
            "Slingshot",
            "Raven Bow",
            "Magic Guide",
            "Raven Bow",
            "Debate Club",
        ]),
    );
    let other = names_in(&[
        "Diona",
        "Slingshot",
        "Raven Bow",
        "Raven Bow",
        "White Tassel",
        "Cool Steel",
        "Magic Guide",
        "Cool Steel",
    ]);
    give(&db, &other);
    let before = (ids(&db), names(&db, UID));
    give(&db, &other);
    assert_eq!((ids(&db), names(&db, UID)), before);
}

#[test]
fn two_ids_of_our_own_that_are_the_same_place_in_two_lists_do_not_say_which_of_equal_pulls_it_is() {
    // The hero was before one of the four slingshots that another history has, and nothing shows before which. Both
    // histories have a slingshot at their fourth place, and so with one id.
    let great = "Bloodtainted Greatsword";
    let first = [
        great,
        "Cool Steel",
        "Jean",
        "Slingshot",
        great,
        "Cool Steel",
    ];
    let second = [
        great,
        "Diona",
        "Cool Steel",
        "Slingshot",
        "Slingshot",
        "Slingshot",
        "Slingshot",
        great,
        "Cool Steel",
    ];
    let rows = |names: &[&'static str]| -> Vec<Value> {
        in_order(&names.iter().map(|name| ("", *name)).collect::<Vec<_>>())
    };
    let (db, other) = (temp_db("our-places-a"), temp_db("our-places-b"));
    give(&db, &rows(&first));
    give(&other, &rows(&second));
    let (ours, _) = export(&other, ExportFormat::Uigf4, None, None).unwrap();
    import(&db, &ours).unwrap();
    let pulls = db.load(Game::Hk4e, UID).unwrap().unwrap().pulls;
    assert_eq!(pulls.len(), 11);
    assert!(pulls[..10].iter().all(|pull| !pull.is_in_place));
}

#[test]
fn a_rounded_id_beside_the_one_it_can_be_made_of_is_no_pull_of_its_own() {
    // One pull, which the first file has without an id, the second with a rounded one and another name for the hero, and
    // the third with the real one. That is as low as an id can be that is rounded to the second, so the two are in order.
    let db = temp_db("rounded-as-far-as-it-goes");
    let real = "1704394800000061312";
    assert_eq!(rounded(real), "1704394800000061400");
    let one = |id: &str, name: &str| give(&db, &[row(id, name, 5, SECOND)]);
    one("", "Brand New Hero");
    one(&rounded(real), "新しい英雄");
    one(real, "Brand New Hero");
    assert_eq!((names(&db, UID).len(), doubts(&db)), (2, 0));
    // No wish makes two pulls. One explains everything, and that is what every source had.
    db.use_catalog(that_knows_the_hero()).unwrap();
    assert_eq!((names(&db, UID).len(), doubts(&db)), (1, 0));
}

#[test]
fn an_id_goes_to_a_pull_only_when_it_is_certain_which_one_it_is() {
    // All ten without ids, and then a file that rounds and lacks everything between two swords and one of them.
    let great = "Bloodtainted Greatsword";
    let ten = [
        great,
        "Cool Steel",
        "Slingshot",
        "Diona",
        "Slingshot",
        "Cool Steel",
        "Raven Bow",
        "Jean",
        great,
        "Raven Bow",
    ];
    let real: Vec<String> = (0..10)
        .map(|n| format!("17043948000000{}", 60_100 + 300 * n))
        .collect();
    let db = temp_db("whose-id");
    let without: Vec<_> = ten.iter().map(|name| ("", *name)).collect();
    give(&db, &in_order(&without));
    let own = ids(&db);
    let near: Vec<String> = real.iter().map(|id| rounded(id)).collect();
    let few: Vec<_> = [0, 5, 6, 7].map(|at| (near[at].as_str(), ten[at])).to_vec();
    give(&db, &in_order(&few));
    let after = ids(&db);
    assert_eq!(after[1..3], own[1..3], "it can have been the later sword");
    assert_eq!((&after[0], &after[7]), (&near[0], &near[7]));
    // A list with all of them says it.
    let all: Vec<_> = near
        .iter()
        .zip(ten)
        .map(|(id, name)| (id.as_str(), name))
        .collect();
    give(&db, &in_order(&all));
    let after = ids(&db);
    assert_eq!(after[5], near[5]);
    give(&db, &in_order(&all));
    assert_eq!(ids(&db), after);
}

#[test]
fn a_list_that_goes_on_around_a_pull_shows_that_it_was_made_alone() {
    let later = |hours: u32| format!("2024-01-05 {:02}:04:05", 3 + hours);
    let single = row("", "Jean", 5, SECOND);
    let rest = |ten: usize| -> Vec<Value> {
        let ten = TEN.iter().take(ten).zip(20..);
        let ten = ten.map(|(name, id)| row(&id.to_string(), name, rank_of(name), &later(1)));
        ten.chain([row("40", "Diluc", 5, &later(2))]).collect()
    };
    let before = row("1", "Slingshot", 3, "2024-01-04 03:04:05");
    let alone = row("10", "Jean", 5, SECOND);
    // Whether the list has a pull before it, how many of a later ten-pull it has, and whether the mark stays.
    for (tag, has_one_before, ten, marks) in [
        ("whole", true, 10, 0),
        // The oldest pull of a list can be the last of a ten-pull that was cut off.
        ("oldest", false, 10, 1),
        // This one has lost some elsewhere, so it can have here.
        ("holes", true, 7, 1),
    ] {
        let db = temp_db(&format!("made-alone-{tag}"));
        let twice = file_of("other", UID, &json!([single, single]));
        import(&db, &twice).unwrap();
        assert_eq!((names(&db, UID).len(), doubts(&db)), (2, 1));
        let mut list = [vec![alone.clone()], rest(ten)].concat();
        if has_one_before {
            list.insert(0, before.clone());
        }
        import(&db, &file_of("other", UID, &json!(list))).unwrap();
        assert_eq!(doubts(&db), marks, "{tag}");
        // Nobody asks again, here or where our own file is read.
        let there = temp_db(&format!("made-alone-{tag}-there"));
        let (ours, _) = export(&db, ExportFormat::Uigf4, None, Some(UID)).unwrap();
        import(&there, &ours).unwrap();
        for db in [&db, &there] {
            import(db, &twice).unwrap();
            assert_eq!(doubts(db), marks, "{tag}");
        }
        // Another pull of that second is still one.
        let with_another = json!([single, row("", "Amber", 4, SECOND)]);
        import(&db, &file_of("other", UID, &with_another)).unwrap();
        assert!(names(&db, UID).contains(&"Amber".to_owned()), "{tag}");
        assert!(doubts(&db) > 0, "{tag}");
    }
}

#[test]
fn an_unknown_name_is_no_other_one_against_the_order_of_the_ids() {
    // A hero nobody knows comes twice in a ten-pull. One file had him alone, with a rounded id, and the next one nine of
    // the ten pulls in another language, without the second hero. So the first one is saved under both names.
    let id = |end: &str| format!("17043948000000{end}");
    let of_the_game = [
        ("63668", "Холодное лезвие", 3),
        ("63768", "까마귀깃 활", 3),
        ("63868", "Холодное лезвие", 3),
        ("63968", "탄궁", 3),
        ("64268", "新しい英雄", 5),
        ("64668", "까마귀깃 활", 3),
        ("64968", "엠버", 4),
        ("65168", "迪盧克", 5),
        ("65468", "Codex de Favonius", 4),
    ];
    let db = temp_db("two-heroes-three-names");
    give(&db, &[row(&id("64256"), "Brand New Hero", 5, SECOND)]);
    let nine = of_the_game.map(|(end, name, rank)| row(&id(end), name, rank, SECOND));
    give(&db, &nine);
    assert_eq!(names(&db, UID).len(), 10);
    // The whole list has a hero before the second bow and one behind it, and the ids of the game have the one with the
    // other name before it. So the row that is left is the one behind it.
    let ten = [
        ("63744", "Cool Steel", 3),
        ("63744", "Raven Bow", 3),
        ("63744", "Cool Steel", 3),
        ("64000", "Slingshot", 3),
        ("64256", "Brand New Hero", 5),
        ("64768", "Raven Bow", 3),
        ("64768", "Brand New Hero", 5),
        ("65024", "Amber", 4),
        ("65280", "Diluc", 5),
        ("65536", "Favonius Codex", 4),
    ];
    let whole = ten.map(|(end, name, rank)| row(&id(end), name, rank, SECOND));
    assert_eq!(give(&db, &whole).added, 0);
    let mut expected: Vec<&str> = ten.iter().map(|(_, name, _)| *name).collect();
    expected[4] = "新しい英雄";
    assert_eq!(
        (names(&db, UID), doubts(&db)),
        (expected.iter().map(|name| (*name).to_owned()).collect(), 0)
    );
}

#[test]
fn two_names_of_a_new_item_are_one_pull_when_only_one_source_says_how_rare_it_is() {
    let of = |name: &str, rank: Option<u8>, first_id: u64| {
        let mut rows = ten((0..10).map(|at| (first_id + 100 * at).to_string()));
        rows[7]["name"] = name.into();
        if rank.is_none() {
            rows[7].as_object_mut().unwrap().remove("rank_type");
        }
        file_of("other", UID, &json!(rows))
    };
    let db = temp_db("one-says-the-rarity");
    import(&db, &of("Brand New Hero", None, 1)).unwrap();
    let second = of("新しい英雄", Some(5), 1_704_394_800_000_071_068);
    assert_eq!(import(&db, &second).unwrap().added, 0);
    let pulls = db.pulls_for("hk4e", UID).unwrap();
    assert_eq!((pulls.len(), pulls[7].rank_type), (10, 5));
}

#[test]
fn a_rounded_id_that_several_pulls_have_stays_with_the_one_it_was_given_to() {
    // Two sources that both lack pulls of one ten-pull. The second one rounded, and all its rows have one id.
    let of = |id: &str, names: &[&str]| {
        let rows = names.iter().map(|name| match *name {
            "Diona" => row(id, name, 4, SECOND),
            _ => row(id, name, 3, SECOND),
        });
        // It shows that the list has its oldest pull first.
        let later = row("1704481200000064256", "Jean", 5, "2024-01-06 03:04:05");
        file_of("other", UID, &rows.chain([later]).collect())
    };
    let [bow, slingshot, great] = ["Raven Bow", "Slingshot", "Bloodtainted Greatsword"];
    let db = temp_db("one-id-for-all");
    import(
        &db,
        &of("", &[great, bow, bow, bow, slingshot, bow, "Diona"]),
    )
    .unwrap();
    let rounded = of(
        "1704394800000064256",
        &[bow, slingshot, bow, "Diona", slingshot],
    );
    let saved = |db: &Db| -> Vec<(String, String)> {
        let pulls = db.pulls_for("hk4e", UID).unwrap();
        pulls.into_iter().map(|pull| (pull.id, pull.name)).collect()
    };
    import(&db, &rounded).unwrap();
    let first = saved(&db);
    import(&db, &rounded).unwrap();
    assert_eq!(saved(&db), first);
}

#[test]
fn ten_pulls_that_one_list_had_stay_ten_when_two_names_turn_out_to_be_one_item() {
    // Two heroes one after the other. The first list has the id of the second one, and the next has rounded ids for all:
    // by these one hero can be the other one, and only the lists show that there were two.
    let id = |end: u32| format!("17043948000000{end}");
    let ends = [
        60_309, 60_609, 60_809, 61_209, 61_309, 61_509, 61_909, 62_109, 62_509, 62_609,
    ];
    let of = |heroes: [&str; 2], id_of: &dyn Fn(u32) -> String| {
        let rows = ends.iter().zip(TEN).zip(0..).map(|((end, name), at)| {
            let (name, rank) = match at {
                3 | 4 => (heroes[at - 3], 5),
                _ => (name, rank_of(name)),
            };
            row(&id_of(*end), name, rank, SECOND)
        });
        let later = row("", "Jean", 5, "2024-01-06 03:04:05");
        rows.chain([later]).collect::<Vec<Value>>()
    };
    let db = temp_db("proven-ten");
    let heroes = ["新しい英雄", "Brand New Hero"];
    let only_one = |end| {
        if end == 61_309 {
            id(end)
        } else {
            String::new()
        }
    };
    give(&db, &of(heroes, &only_one));
    give(&db, &of(heroes, &|end| id((end + 128) / 256 * 256)));
    assert_eq!(ids(&db)[3..5], [id(61_184), id(61_309)]);
    let there = temp_db("proven-ten-there");
    let (ours, _) = export(&db, ExportFormat::Uigf4, None, Some(UID)).unwrap();
    import(&there, &ours).unwrap();
    for db in [&db, &there] {
        let heroes = |db: &Db| {
            let names = names(db, UID);
            let is_hero =
                |name: &&String| ["Brand New Hero", "新しい英雄"].contains(&name.as_str());
            (
                names.len(),
                names.iter().filter(is_hero).count(),
                doubts(db),
            )
        };
        assert_eq!(heroes(db), (11, 2, 0));
        db.use_catalog(that_knows_the_hero()).unwrap();
        assert_eq!(heroes(db), (11, 2, 0));
    }
    // Our own file, read where the hero is known already.
    let later = temp_db("proven-ten-later");
    later.use_catalog(that_knows_the_hero()).unwrap();
    import(&later, &ours).unwrap();
    assert_eq!((names(&later, UID).len(), doubts(&later)), (11, 0));
}

/// Five pulls of the ten-pull above, every one listed twice, by a tool that has no ids.
fn five_of_ten_twice() -> Vec<Value> {
    let list = ten(without_ids());
    let five = [0, 1, 4, 7, 9].map(|at| list[at].clone());
    [five.clone(), five].concat()
}

#[test]
fn five_pulls_listed_twice_add_nothing_to_the_ten_they_are_of() {
    // Ten rows of one second look like a whole ten-pull. Beside ten pulls with the ids of the game they cannot be one.
    let db = temp_db("five-twice");
    give(&db, &ten(of_the_game(101, 100)));
    let said = give(&db, &five_of_ten_twice());
    assert_eq!((said.added, doubts(&db)), (0, 0));
    assert_eq!(names(&db, UID), TEN);
    assert!(
        said.warnings[0].contains("the game has told all pulls of the same moment"),
        "{:?}",
        said.warnings
    );
}

#[test]
fn ten_rows_that_can_be_five_pulls_twice_prove_nothing() {
    let is_proven = |rows: &[Value]| {
        let db = temp_db("five-or-ten");
        give(&db, rows);
        let (ours, _) = export(&db, ExportFormat::Uigf4, None, Some(UID)).unwrap();
        ours.matches("\"proven\"").count()
    };
    assert_eq!(is_proven(&ten(without_ids())), 10);
    assert_eq!(is_proven(&five_of_ten_twice()), 0);
    // With the ids of the game they are ten, whatever the items are.
    let mut five = five_of_ten_twice();
    for (row, id) in five.iter_mut().zip(of_the_game(101, 100)) {
        row["id"] = id.into();
    }
    assert_eq!(is_proven(&five), 10);
}

/// Every file is read and then read again, and in the end all of them once more, which must not change a thing. All lack
/// pulls of one ten-pull, and of the ids only the end is given. The first one shows no order when `is_in_order` is false.
fn read_every_file_twice(name: &str, is_in_order: bool, files: &[&[(&str, &str)]]) {
    let db = temp_db(name);
    let saved = |db: &Db| -> Vec<(String, String)> {
        let pulls = db.pulls_for("hk4e", UID).unwrap();
        pulls.into_iter().map(|pull| (pull.id, pull.name)).collect()
    };
    let rows_of = |(at, file): (usize, &&[(&str, &str)])| {
        let mut rows = in_order(file);
        if at == 0 && !is_in_order {
            rows.pop();
        }
        let with_id = file.iter().map(|(end, _)| end);
        for (row, end) in rows
            .iter_mut()
            .zip(with_id)
            .filter(|(_, end)| !end.is_empty())
        {
            row["id"] = format!("17043948000000{end}").into();
        }
        rows
    };
    let files: Vec<Vec<Value>> = files.iter().enumerate().map(rows_of).collect();
    for (at, file) in files.iter().enumerate() {
        give(&db, file);
        let first = saved(&db);
        give(&db, file);
        assert_eq!(saved(&db), first, "file {at}");
    }
    let all = saved(&db);
    for (at, file) in files.iter().enumerate() {
        give(&db, file);
        assert_eq!(saved(&db), all, "file {at} in the end");
    }
}

#[test]
fn a_rounded_id_goes_to_no_other_of_equal_pulls_when_the_file_is_read_again() {
    let [sling, steel] = ["Slingshot", "Cool Steel"];
    let without = [sling, sling, sling, sling, sling, steel, sling].map(|name| ("", name));
    let rounded = [
        ("76032", sling),
        ("76032", "Diona"),
        ("76288", sling),
        ("76288", steel),
        ("76544", sling),
        ("76800", steel),
    ];
    read_every_file_twice("equal-pulls-again", true, &[&without, &rounded]);
}

#[test]
fn a_rounded_id_that_one_pull_has_is_not_given_to_its_neighbour() {
    let [bow, steel] = ["Raven Bow", "Cool Steel"];
    let without = [bow, steel, steel, "Diona", steel, bow].map(|name| ("", name));
    let some = [
        ("80896", bow),
        ("81152", steel),
        ("81152", steel),
        ("81152", "Diona"),
        ("81408", bow),
        ("81664", bow),
    ];
    let more = [
        ("80896", bow),
        ("80896", steel),
        ("81152", steel),
        ("81152", "Diona"),
        ("81408", bow),
        ("81664", steel),
        ("81664", bow),
    ];
    read_every_file_twice("neighbours-again", false, &[&without, &some, &more]);
    // Once a list without ids has shown the order, it is certain that the swords can have it too.
    let all = more.map(|(_, name)| ("", name));
    read_every_file_twice("neighbours-in-order", false, &[&without, &some, &all]);
}
