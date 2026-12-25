//! Which rows of two sources, or of one, are the same pull. A row is only given up when something proves that it is a
//! copy: a pull that is there twice can be put right later, a lost one cannot.

use super::{
    files::{SECOND, UID, file_of, from_the_game, names, paimon, row, that_knows_the_hero},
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
    let items = ["Raven Bow", "Jean", "Cool Steel", "Slingshot"];
    let of_paimon = paimon(&["raven_bow", "jean", "cool_steel", "slingshot"]);
    let with_a_hole = [
        row("1704394800000000301", "Raven Bow", 3, SECOND),
        row("1704394800000000303", "Cool Steel", 3, SECOND),
        row("1704394800000000304", "Slingshot", 3, SECOND),
    ];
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
    let newest_first = of_a_tool(&["Slingshot", "Cool Steel", "Jean", "Raven Bow"]);
    for whole in [&of_paimon, &oldest_first, &newest_first] {
        let db = temp_db("place-later");
        give(&db, &with_a_hole);
        give(&db, &[row("", "Jean", 5, SECOND)]);
        assert_eq!(names(&db, UID).len(), 4);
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
        let items = ["Slingshot", "Slingshot", hero].into_iter().zip(1..);
        items
            .map(|(name, n)| row(&n.to_string(), name, 3, SECOND))
            .collect()
    };
    let db = temp_db("two-counters");
    give(&db, &file("Brand New Hero"));
    give(&db, &file("新しい英雄"));
    // A third one has other numbers, and one that names both.
    give(&db, &file("새로운 영웅"));
    db.use_catalog(that_knows_the_hero()).unwrap();
    let expected = ["Slingshot", "Slingshot", "Brand New Hero"];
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
