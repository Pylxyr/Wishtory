//! Odd histories of older versions: whatever is in them, the app opens and no pull is lost.

use super::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const TIME: &str = "2024-01-05 03:04:05";
const UID: &str = "800000009";

fn paimon(id: &str, name: &str) -> Pull {
    old_pull("hk4e", UID, "301", id, 3, name, TIME)
}

fn names(db: &Db) -> Vec<String> {
    let pulls = db.pulls_for("hk4e", UID).unwrap();
    pulls.into_iter().map(|p| p.name).collect()
}

#[test]
fn an_upgrade_keeps_the_order_of_rows_with_ids_that_are_no_numbers() {
    let folder = Folder::new("upgrade-pmoe-order");
    // A ten-pull as the first versions saved it. As text, 10 and 11 sort before 2.
    let items = [
        "Cool Steel",
        "Raven Bow",
        "Slingshot",
        "Magic Guide",
        "Debate Club",
        "Jean",
        "Harbinger of Dawn",
        "Skyrider Sword",
        "Bloodtainted Greatsword",
        "Emerald Orb",
        "Thrilling Tales of Dragon Slayers",
    ];
    let mut rows: Vec<Pull> = items
        .iter()
        .zip(1..)
        .map(|(name, n)| paimon(&format!("pmoe-character-event-{n}"), name))
        .collect();
    rows.reverse();
    old_file(&folder, 5, &rows);
    let db = folder.open();
    assert_eq!(names(&db), items);
    // The ids are numbers now, the same ones a file gives these pulls, so importing it changes nothing.
    let found = ids(&db, "hk4e", UID);
    let expected: Vec<String> = (0..items.len())
        .map(|place| pull_id::own(Game::Hk4e, UID, "301", TIME, place))
        .collect();
    assert_eq!(found, expected);
}

#[test]
fn one_odd_row_does_not_keep_the_history_from_opening() {
    for (number, change) in [
        "UPDATE pulls SET rank_type = 'five' WHERE id = '2'",
        "UPDATE pulls SET rank_type = 3.5 WHERE id = '2'",
        "UPDATE pulls SET rank_type = 300 WHERE id = '2'",
        "UPDATE pulls SET count = -1 WHERE id = '2'",
        "UPDATE pulls SET count = 'one' WHERE id = '2'",
        "UPDATE pulls SET name = CAST('Raven Bow' AS BLOB) WHERE id = '2'",
        "UPDATE pulls SET id = CAST('1' AS BLOB) WHERE id = '2'",
        "UPDATE pulls SET game = CAST('hk4e' AS BLOB) WHERE id = '2'",
        "UPDATE accounts SET timezone = 'eight'",
        "UPDATE accounts SET timezone = 800",
        "UPDATE accounts SET nickname = X'FFFE'",
    ]
    .into_iter()
    .enumerate()
    {
        let folder = Folder::new(&format!("upgrade-odd-{number}"));
        let rows = [
            paimon("1", "Cool Steel"),
            paimon("2", "Raven Bow"),
            paimon("3", "Slingshot"),
        ];
        old_file(&folder, 5, &rows);
        Connection::open(folder.file())
            .unwrap()
            .execute_batch(change)
            .unwrap();
        let db = Db::open(&folder.file()).unwrap_or_else(|e| panic!("{change}: {e}"));
        let mut found = names(&db);
        found.sort();
        assert_eq!(found, ["Cool Steel", "Raven Bow", "Slingshot"], "{change}");
        // The catalog knows the rarity.
        let pulls = db.pulls_for("hk4e", UID).unwrap();
        assert!(pulls.iter().all(|p| p.rank_type == 3), "{change}");
        assert!(clock::ZONES.contains(&zone(&db, UID)));
    }
}

#[test]
fn an_upgrade_takes_the_rarity_of_a_known_item_from_the_catalog() {
    let folder = Folder::new("upgrade-rank");
    // A file once said that Jean is a 4-star and nobody contradicted it.
    let mut jean = paimon("1", "Jean");
    jean.rank_type = 4;
    old_file(&folder, 5, &[jean]);
    assert_eq!(
        folder.open().pulls_for("hk4e", UID).unwrap()[0].rank_type,
        5
    );
}

/// What is left of old rows after the upgrade: the id and name of each pull, and how many copies the person is told of.
fn upgraded(tag: &str, version: u32, rows: &[Pull]) -> (Vec<(String, String)>, u32) {
    let (left, notice) = upgraded_with_notice(tag, version, rows);
    (left, notice.map_or(0, |notice| notice.pulls_saved_twice))
}

fn upgraded_with_notice(
    tag: &str,
    version: u32,
    rows: &[Pull],
) -> (Vec<(String, String)>, Option<UpgradeNotice>) {
    let folder = Folder::new(tag);
    old_file(&folder, version, rows);
    let db = folder.open();
    let mut left = Vec::new();
    for account in db.list_accounts().unwrap() {
        let pulls = db.pulls_for(account.game.as_str(), &account.uid).unwrap();
        left.extend(pulls.into_iter().map(|p| (p.id, p.name)));
    }
    (left, db.upgrade_notice().unwrap())
}

fn made(place: usize) -> String {
    pull_id::own(Game::Hk4e, UID, "301", TIME, place)
}

#[test]
fn two_rows_an_older_version_kept_under_one_name_are_two_pulls() {
    // Every version from 0.0.4 on joined rows of one second, wish, rarity and name when it saved them. So a ten-pull
    // with the bow twice, one of them from a tool's file and the other from Paimon.moe, has it twice.
    let rows = [
        paimon("17", "Raven Bow"),
        paimon(&made(1), "Raven Bow"),
        paimon("1704394800000000512", "Slingshot"),
        paimon(&made(4), "Slingshot"),
        paimon(&made(6), "Slingshot"),
    ];
    for version in 2..=5 {
        let (left, copies) = upgraded(&format!("upgrade-one-name-{version}"), version, &rows);
        assert_eq!((left.len(), copies), (5, 0), "{version}: {left:?}");
    }
    // The first versions joined nothing. So with seven others, these are ten pulls and two of them once more.
    let others = [
        "Diluc", "Mona", "Keqing", "Qiqi", "Tighnari", "Dehya", "Klee",
    ];
    let others = others.iter().zip(21..);
    let others: Vec<Pull> = others
        .map(|(name, id)| paimon(&id.to_string(), name))
        .collect();
    let (left, copies) = upgraded("upgrade-one-name-1", 1, &[&rows[..], &others].concat());
    assert_eq!((left.len(), copies), (10, 2), "{left:?}");
}

#[test]
fn a_pull_an_older_version_had_under_two_names_stays_once() {
    let french = |id: &str, name: &str| paimon(id, name);
    let game = ("1704394800000000101", "1704394800000000102");
    let mut second_banner = paimon("2", "Slingshot");
    second_banner.gacha_type = "400".into();
    let mut new = paimon("1", "Brand New Hero");
    new.rank_type = 4;
    let mut new_as_the_game_said = paimon(game.0, "Brand New Hero");
    new_as_the_game_said.rank_type = 5;
    let only = |id: &str, name: &str| vec![(id.to_owned(), name.to_owned())];
    let names = [
        "Slingshot",
        "Slingshot",
        "Cool Steel",
        "Cool Steel",
        "Raven Bow",
    ];
    let ten = names.iter().cycle().zip(1..=10);
    let ten: Vec<Pull> = ten
        .map(|(name, at)| paimon(&format!("17043948000000001{at:02}"), name))
        .collect();
    for (at, (rows, left)) in [
        // A tool's file in French, then the game in English.
        (
            vec![french("1", "Lance-pierres"), paimon(game.0, "Slingshot")],
            only(game.0, "Slingshot"),
        ),
        // Two tools in two languages, or on the two character banners.
        (
            vec![french("1", "Lance-pierres"), paimon("2", "Slingshot")],
            only("1", "Slingshot"),
        ),
        (
            vec![paimon("1", "Slingshot"), second_banner],
            only("1", "Slingshot"),
        ),
        // Two sources that disagree about the rarity of an item nobody knows.
        (
            vec![new, new_as_the_game_said],
            only(game.0, "Brand New Hero"),
        ),
        // As many stay of a ten-pull as the name with the most rows has.
        (
            [vec![french("1", "Lance-pierres")], ten.clone()].concat(),
            ten.iter()
                .map(|row| (row.id.clone(), row.name.clone()))
                .collect(),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let (found, copies) = upgraded(&format!("upgrade-two-names-{at}"), 5, &rows);
        assert_eq!(found, left, "{at}");
        assert_eq!(copies as usize, rows.len() - left.len(), "{at}");
    }
    // Two ids of the game are two pulls whatever they are called.
    let rows = [french(game.0, "Lance-pierres"), paimon(game.1, "Slingshot")];
    let (found, copies) = upgraded("upgrade-two-real-ids", 5, &rows);
    assert_eq!((found.len(), copies), (2, 0));
}

#[test]
fn a_zenless_pull_saved_with_both_ways_to_count_ranks_stays_once() {
    let zenless = |id: &str, rank| {
        let mut pull = old_pull("nap", "1300000001", "2", id, rank, "Soldier 11", TIME);
        pull.item_id = "1041".into();
        pull
    };
    // The game counts an S as 4, some files as 5.
    let rows = [zenless("1", 5), zenless("1704394800000000101", 4)];
    let (found, copies) = upgraded("upgrade-zenless-ranks", 5, &rows);
    assert_eq!(copies, 1);
    assert_eq!(
        found,
        [("1704394800000000101".to_owned(), "Soldier 11".to_owned())]
    );
}

#[test]
fn the_name_of_an_old_row_counts_when_its_item_number_is_another_items() {
    // Two files that both count from 1: older versions kept the name, kind and rarity of the first and only filled in
    // the number of the second.
    let of = |game: &str, uid: &str, item_id: &str, rank, name: &str| {
        let mut pull = old_pull(game, uid, "301", "1", rank, name, TIME);
        pull.item_id = item_id.into();
        pull
    };
    for (at, (row, item_id, rank)) in [
        (of("hk4e", UID, "10000003", 3, "Slingshot"), "15304", 3),
        // Also when nobody knows the number yet.
        (of("hk4e", UID, "10009998", 3, "弾弓"), "15304", 3),
        // A name nobody knows is a new item's when the number is one of another rarity or kind.
        (of("hk4e", UID, "15304", 5, "Brand New Hero"), "", 5),
        // So it is when they agree: every name of the items we know is known.
        (of("hk4e", UID, "10000003", 5, "Brand New Hero"), "", 5),
        // Two pulls never share an id of the game, so there the number was always the pull's own.
        (
            Pull {
                id: "1704394800000000101".into(),
                ..of("hk4e", UID, "10000003", 5, "Dandelion Knight")
            },
            "10000003",
            5,
        ),
        // The number counts when the name is one of its own or is not there.
        (of("hk4e", UID, "15304", 3, "弾弓"), "15304", 3),
        (of("hk4e", UID, "10000003", 5, ""), "10000003", 5),
        // Star Rail gives a new character the name of an old one, and its number tells them apart.
        (of("hkrpg", "800000009", "1224", 4, "March 7th"), "1224", 4),
        (of("hkrpg", "800000009", "1999", 4, "March 7th"), "1999", 4),
    ]
    .into_iter()
    .enumerate()
    {
        let folder = Folder::new(&format!("upgrade-wrong-number-{at}"));
        let (game, uid) = (row.game.clone(), row.uid.clone());
        old_file(&folder, 5, &[row]);
        let found = folder.open().pulls_for(&game, &uid).unwrap();
        assert_eq!(
            (found[0].item_id.as_str(), found[0].rank_type),
            (item_id, rank),
            "{at}"
        );
    }
}

/// An account in America as 0.8.1 left it: on the clock its newest file stated, with every time as its source had it.
fn on_the_clock_of_a_file(folder: &Folder, zone: i32, rows: &[(&str, &str, &str)]) {
    let rows: Vec<Pull> = rows
        .iter()
        .map(|(id, name, time)| old_pull("hk4e", "600000009", "301", id, 3, name, time))
        .collect();
    old_file(folder, 5, &rows);
    let conn = Connection::open(folder.file()).unwrap();
    conn.execute("UPDATE accounts SET timezone = ?1", [zone])
        .unwrap();
}

fn times(db: &Db) -> Vec<String> {
    let pulls = db.pulls_for("hk4e", "600000009").unwrap();
    pulls.into_iter().map(|p| p.time).collect()
}

#[test]
fn an_upgrade_believes_the_ids_of_the_game_more_than_the_clock_of_a_file() {
    // 1704438000 is 2024-01-05 02:00:00 in New York, and 1704524400 the same hour a day later.
    let folder = Folder::new("upgrade-clock");
    on_the_clock_of_a_file(
        &folder,
        8,
        &[
            ("1704438000000000101", "Cool Steel", "2024-01-05 02:04:05"),
            ("1704524400000000102", "Raven Bow", "2024-01-06 02:04:05"),
            ("7", "Slingshot", "2024-01-07 02:04:05"),
        ],
    );
    let right = [
        "2024-01-05 02:04:05",
        "2024-01-06 02:04:05",
        "2024-01-07 02:04:05",
    ];
    let db = folder.open();
    assert_eq!(zone(&db, "600000009"), -5);
    assert_eq!(times(&db), right);
    // A refresh finds the clock right, and nothing moves.
    let mut newest = pull("1704697200000000103", "Magic Guide");
    (newest.uid, newest.time) = ("600000009".into(), "2024-01-08 02:04:05".into());
    db.merge("hk4e", "600000009", -5, &[newest]).unwrap();
    assert_eq!(times(&db)[..3], right);

    // Without an id of the game nothing speaks against the file.
    let folder = Folder::new("upgrade-clock-unsaid");
    on_the_clock_of_a_file(&folder, 8, &[("7", "Slingshot", "2024-01-07 02:04:05")]);
    assert_eq!(zone(&folder.open(), "600000009"), 8);
}

#[test]
fn an_upgrade_sees_from_a_banner_on_which_clock_an_account_is() {
    // The wish of the Raiden Shogun opened at 18:00 on 9 January 2024 on every server, and closed on 30 January at 14:59.
    for (tag, made, clock) in [
        ("servers", "2024-01-09 19:00:00", -5),
        ("files", "2024-01-31 03:00:00", 8),
    ] {
        let folder = Folder::new(&format!("upgrade-clock-of-a-banner-{tag}"));
        let sword = "2024-01-05 03:04:05";
        let rows = [("1", "Cool Steel", sword), ("2", "Raiden Shogun", made)];
        on_the_clock_of_a_file(&folder, 8, &rows);
        let db = folder.open();
        assert_eq!(zone(&db, "600000009"), clock, "{tag}");
        assert_eq!(times(&db), [sword, made], "{tag}");
    }
}

#[test]
fn an_upgrade_puts_the_rows_of_two_clocks_on_one() {
    // The game's rows are on the server's clock, those of the file are 13 hours ahead. The bow is one pull of both.
    let of_the_bow = "2024-01-06 02:04:05";
    let bow = pull_id::own(Game::Hk4e, "600000009", "301", of_the_bow, 0);
    let rows = [
        ("1704438000000000101", "Cool Steel", "2024-01-05 02:04:05"),
        ("1704524400000000102", "Raven Bow", of_the_bow),
        (&bow, "鴉羽の弓", of_the_bow),
        ("1704610800000000103", "Slingshot", "2024-01-07 02:04:05"),
        ("1704351600000000100", "Magic Guide", "2024-01-04 15:04:05"),
        ("8", "Debate Club", "2024-01-04 15:04:05"),
    ];
    // Whether the file was read last, or the game was.
    for stated in [8, -5] {
        let folder = Folder::new(&format!("upgrade-two-clocks{stated}"));
        on_the_clock_of_a_file(&folder, stated, &rows);
        let db = folder.open();
        assert_eq!(zone(&db, "600000009"), -5);
        // A row without such an id goes with the others of its ten-pull.
        assert_eq!(
            times(&db),
            [
                "2024-01-04 02:04:05",
                "2024-01-04 02:04:05",
                "2024-01-05 02:04:05",
                of_the_bow,
                "2024-01-07 02:04:05",
            ]
        );
    }
    // Where no id is right on the server's clock, nobody knows how the ids of that server begin.
    let folder = Folder::new("upgrade-one-clock");
    on_the_clock_of_a_file(&folder, -5, &rows[4..]);
    assert_eq!(times(&folder.open()), [rows[4].2, rows[4].2]);
}

#[test]
fn an_upgrade_gives_up_no_row_because_of_a_number_that_may_be_another_items() {
    // The file with the number counted from 1 as well: the number of the greatsword is that of the pull after it.
    let greatsword = |id: &str, rank, name: &str| {
        let mut pull = old_pull("hk4e", UID, "301", id, rank, name, TIME);
        pull.item_id = "12302".into();
        pull
    };
    for (at, name, rank) in [(1, "Brand New Hero", 5), (2, "Brand New Blade", 3)] {
        let rows = [
            greatsword("7", rank, name),
            greatsword("8", 3, "Bloodtainted Greatsword"),
        ];
        let (left, copies) = upgraded(&format!("upgrade-new-name-{at}"), 5, &rows);
        assert_eq!((left.len(), copies), (2, 0), "{left:?}");
    }
}

#[test]
fn two_names_with_a_number_nobody_can_check_are_one_pull_once_the_catalog_knows_both() {
    let folder = Folder::new("upgrade-two-names-one-number");
    let new_item = |id: &str, name: &str| {
        let mut pull = old_pull("hk4e", UID, "301", id, 5, name, TIME);
        pull.item_id = "10009999".into();
        pull
    };
    // Two of it in one ten-pull, from a tool in English and from the game in Japanese.
    let real = |at: usize| format!("17043915600000{:05}", at * 100 + 9);
    let of_the_game = (1..=10).map(|at| match at {
        1 | 2 => new_item(&real(at), "新しい"),
        _ => paimon(&real(at), "Raven Bow"),
    });
    let of_the_tool = [new_item("7", "Brand New"), new_item("8", "Brand New")];
    let rows: Vec<Pull> = of_the_game.chain(of_the_tool.clone()).collect();
    let knows_both = with_a_new_hero(&["Brand New", "新しい"]);
    // With one more of another name, no two names alone make it ten.
    let one_more = paimon("9", "Slingshot");
    old_file(&folder, 5, &[rows.clone(), vec![one_more]].concat());
    let db = folder.open();
    assert_eq!(ids(&db, "hk4e", UID).len(), 13, "nobody can tell yet");
    db.use_catalog(knows_both.clone()).unwrap();
    assert_eq!(ids(&db, "hk4e", UID).len(), 11);

    // Ten pulls of which each source has lost one of the new item: they are ten, whatever its names.
    let folder = Folder::new("upgrade-two-names-in-ten");
    let rows = [&rows[1..10], &of_the_tool[..1]].concat();
    old_file(&folder, 5, &rows);
    let db = folder.open();
    assert_eq!(ids(&db, "hk4e", UID).len(), 10);
    db.use_catalog(knows_both).unwrap();
    assert_eq!(ids(&db, "hk4e", UID).len(), 10);
}

#[test]
fn rows_whose_rounded_ids_fell_together_take_their_places_from_a_list_that_has_all() {
    let [bow, cool, slingshot, great] = [
        "Raven Bow",
        "Cool Steel",
        "Slingshot",
        "Bloodtainted Greatsword",
    ];
    let of_the_hour = |end: u32| format!("17043948000000{end:05}");
    let own = pull_id::own(Game::Hk4e, UID, "301", TIME, 3);
    for (at, (before, made)) in [
        // The tool wrote 64512 for the first two pulls, and only the slingshot was saved. The game's list then had one
        // more Cool Steel than was there, and it became the one with an id nobody had yet: 65280 was made of it. That
        // also happens when another pull has the id 65280, so before the list comes one of the two is only marked.
        (
            vec![
                (of_the_hour(64_512), slingshot),
                (of_the_hour(65_024), bow),
                (of_the_hour(65_268), cool),
                (of_the_hour(65_280), cool),
            ],
            [slingshot, cool, bow, cool],
        ),
        // The same with a Paimon.moe file.
        (
            vec![
                (of_the_hour(64_512), slingshot),
                (of_the_hour(65_024), bow),
                (of_the_hour(65_280), cool),
                (own, cool),
            ],
            [slingshot, cool, bow, cool],
        ),
        // 68096 was made of 67968, which is before the pull of the game's list and not behind it.
        (
            vec![
                (of_the_hour(64_512), slingshot),
                (of_the_hour(65_024), bow),
                (of_the_hour(68_068), cool),
                (of_the_hour(68_096), great),
            ],
            [slingshot, bow, great, cool],
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let folder = Folder::new(&format!("upgrade-fell-together-{at}"));
        let rows: Vec<Pull> = before.iter().map(|(id, name)| paimon(id, name)).collect();
        old_file(&folder, 5, &rows);
        let db = folder.open();
        assert_eq!(names(&db).len(), 4, "{at}");
        let list = made.map(|name| paimon("", name)).to_vec();
        let marked = db.upgrade_notice().unwrap();
        let marked = marked.map_or(0, |notice| notice.pulls_maybe_twice as usize);
        assert_eq!(marked, usize::from(at == 0), "{at}");
        for is_new in [marked, 0] {
            let saved = db.merge_many(&file(UID, 8, list.clone())).unwrap();
            assert_eq!(saved, is_new, "{at}");
            assert_eq!(names(&db), made, "{at}");
        }
        // What the game gave stays, whatever a file says about the order.
        let is_the_games = |id: &String| *id == of_the_hour(65_268) || *id == of_the_hour(68_068);
        let there = before.iter().filter(|(id, _)| is_the_games(id)).count();
        let kept = ids(&db, "hk4e", UID)
            .iter()
            .filter(|id| is_the_games(id))
            .count();
        assert_eq!(kept, there, "{at}");
    }
}

/// Ten rows as an old file counted them, from the number `first` on.
fn ten(first: usize) -> Vec<Pull> {
    let names = [
        "Cool Steel",
        "Diluc",
        "Raven Bow",
        "Slingshot",
        "Cool Steel",
        "Amber",
        "Raven Bow",
        "Slingshot",
        "Jean",
        "Raven Bow",
    ];
    let row = |(at, name): (usize, &&str)| {
        let rank = match *name {
            "Diluc" | "Jean" => 5,
            "Amber" => 4,
            _ => 3,
        };
        old_pull(
            "hk4e",
            UID,
            "301",
            &(first + at).to_string(),
            rank,
            name,
            TIME,
        )
    };
    names.iter().enumerate().map(row).collect()
}

fn names_of(rows: &[Pull]) -> Vec<&str> {
    rows.iter().map(|row| row.name.as_str()).collect()
}

#[test]
fn a_ten_pull_that_is_there_twice_word_for_word_is_one() {
    // Two files that counted from 1 and began at different pulls. Nobody can make twenty pulls in one second.
    let rows = [ten(1), ten(11)].concat();
    let (found, copies) = upgraded("upgrade-ten-twice", 5, &rows);
    assert_eq!(copies, 10);
    let found: Vec<&str> = found.iter().map(|(_, name)| name.as_str()).collect();
    assert_eq!(found, names_of(&ten(1)));
    // Also when one of the files ends or begins in the middle of it.
    for part in [&rows[..17], &rows[4..]] {
        let (found, copies) = upgraded("upgrade-ten-and-a-part", 5, part);
        assert_eq!((found.len(), copies as usize), (10, part.len() - 10));
    }
    // Two parts, and both can lack one of two that are alike: nobody can tell which ten they were.
    let parts = [&rows[..7], &rows[13..18]].concat();
    let (found, copies) = upgraded("upgrade-two-parts", 5, &parts);
    assert_eq!((found.len(), copies), (12, 0));
}

/// The rows of a second as one source has them: ids and names.
fn rows_of(rows: &[(&str, &str)]) -> Vec<Pull> {
    rows.iter().map(|(id, name)| paimon(id, name)).collect()
}

/// How often each name is left.
fn how_often(left: &[(String, String)]) -> BTreeMap<&str, usize> {
    let mut count = BTreeMap::new();
    for (_, name) in left {
        *count.entry(name.as_str()).or_default() += 1;
    }
    count
}

#[test]
fn a_new_item_with_two_names_pushes_no_known_one_out_of_a_ten_pull() {
    // A tool that counts, in German, has all ten. One that rounds has eight: two ids of neighbours fell together.
    let german = [
        ("1", "新しい英雄"),
        ("2", "Drachenblutschwert"),
        ("3", "Steinschleuder"),
        ("4", "新しい英雄"),
        ("5", "Drachenblutschwert"),
        ("6", "진"),
        ("7", "Hoja Fría"),
        ("8", "Drachenblutschwert"),
        ("9", "Steinschleuder"),
        ("10", "Rabenbogen"),
    ];
    let english = [
        ("1704394800000060416", "Brand New Hero"),
        ("1704394800000060928", "Slingshot"),
        ("1704394800000061184", "Brand New Hero"),
        ("1704394800000061440", "Jean"),
        ("1704394800000061696", "Cool Steel"),
        ("1704394800000062208", "Bloodtainted Greatsword"),
        ("1704394800000062464", "Slingshot"),
        ("1704394800000062976", "Raven Bow"),
    ];
    let rows = [rows_of(&german), rows_of(&english)].concat();
    let (left, copies) = upgraded("upgrade-new-in-ten", 5, &rows);
    assert_eq!((left.len(), copies), (10, 8), "{left:?}");
    let count = how_often(&left);
    assert_eq!(count["Bloodtainted Greatsword"], 3, "{left:?}");
    assert_eq!((count["Slingshot"], count["Brand New Hero"]), (2, 2));

    // The same with two tools that both round, each in its way.
    let other = [
        ("1704394800000060400", "新しい英雄"),
        ("1704394800000060500", "Drachenblutschwert"),
        ("1704394800000060900", "Steinschleuder"),
        ("1704394800000061100", "新しい英雄"),
        ("1704394800000061300", "Drachenblutschwert"),
        ("1704394800000061400", "진"),
        ("1704394800000061800", "Hoja Fría"),
        ("1704394800000062200", "Drachenblutschwert"),
        ("1704394800000062500", "Steinschleuder"),
        ("1704394800000062900", "Rabenbogen"),
    ];
    let rows = [rows_of(&other), rows_of(&english)].concat();
    let (left, copies) = upgraded("upgrade-new-in-ten-rounded", 5, &rows);
    assert_eq!((left.len(), copies), (10, 8), "{left:?}");
    assert_eq!(how_often(&left)["Bloodtainted Greatsword"], 3, "{left:?}");
}

#[test]
fn a_new_item_with_two_names_hides_no_pull_that_another_place_shows() {
    // Two slingshots were made, and each tool has lost one of them. In the order of both lists they are two. The other
    // way to come to ten is one slingshot out of its place, and a new item more.
    let chinese = [
        ("2", "新英雄"),
        ("3", "Kühle Klinge"),
        ("4", "Kühle Klinge"),
        ("5", "アンバー"),
        ("6", "彈弓"),
        ("7", "新英雄"),
        ("8", "Kühle Klinge"),
        ("9", "沐浴龍血的劍"),
        ("10", "鴉羽弓"),
    ];
    let english = [
        ("1704394800000060928", "Slingshot"),
        ("1704394800000061440", "Cool Steel"),
        ("1704394800000061696", "Cool Steel"),
        ("1704394800000061952", "Amber"),
        ("1704394800000062208", "Brand New Hero"),
        ("1704394800000062464", "Cool Steel"),
    ];
    // Both can have a number for the new item too, which the catalog does not know either.
    let with_numbers = |rows: &[(&str, &str)]| -> Vec<Pull> {
        let mut rows = rows_of(rows);
        for row in &mut rows {
            if ["新英雄", "Brand New Hero"].contains(&row.name.as_str()) {
                row.item_id = "10009998".into();
            }
        }
        rows
    };
    let rows = [with_numbers(&chinese), with_numbers(&english)].concat();
    let (left, copies) = upgraded("upgrade-new-with-number", 5, &rows);
    assert_eq!((left.len(), copies), (10, 5), "{left:?}");
    assert_eq!(how_often(&left)["Slingshot"], 2, "{left:?}");
    let rows = [rows_of(&chinese), rows_of(&english)].concat();
    let (left, copies) = upgraded("upgrade-new-in-order", 5, &rows);
    assert_eq!((left.len(), copies), (10, 5), "{left:?}");
    assert_eq!(how_often(&left)["Slingshot"], 2, "{left:?}");
}

#[test]
fn a_pull_that_two_old_sources_with_gaps_have_in_another_place_counts_once() {
    // One tool has the bow behind the two swords, the other one before them. With the swords there more often it is one
    // bow, and that makes no more than ten either.
    let rows = [
        rows_of(&[
            ("2", "Cool Steel"),
            ("3", "Cool Steel"),
            ("4", "Raven Bow"),
            ("5", "Slingshot"),
        ]),
        rows_of(&[
            ("1704394800000060928", "Rabenbogen"),
            ("1704394800000061440", "Kühle Klinge"),
            ("1704394800000061696", "Kühle Klinge"),
            ("1704394800000061952", "Steinschleuder"),
        ]),
    ];
    let folder = Folder::new("upgrade-another-place");
    old_file(&folder, 5, &rows.concat());
    let account = folder.open().load(Game::Hk4e, UID).unwrap().unwrap();
    let bows = account.pulls.iter();
    let bows = bows.filter(|pull| account.items[pull.item].name == "Raven Bow");
    let marked: Vec<bool> = bows.map(|pull| pull.maybe_twice).collect();
    assert_eq!(marked, [false, true]);
}

#[test]
fn a_new_item_with_two_names_can_hide_that_a_pull_is_missing() {
    // The game's list of ten pulls, of which a tool's row took the id of the last one: it was another item. With the
    // two names of the new item there seem to be ten.
    let game = [
        ("1704394800000063068", "Diluc"),
        ("1704394800000063168", "Brand New Hero"),
        ("1704394800000063268", "Slingshot"),
        ("1704394800000063468", "Raven Bow"),
        ("1704394800000063668", "Bloodtainted Greatsword"),
        ("1704394800000063968", "Raven Bow"),
        ("1704394800000064368", "Slingshot"),
        ("1704394800000064468", "Amber"),
        ("1704394800000064668", "Raven Bow"),
    ];
    let tool = [
        ("1704394800000062976", "다이루크"),
        ("1704394800000063232", "新英雄"),
        ("1704394800000063488", "Arco de Cuervo"),
        ("1704394800000063744", "Gran Espada Sangrienta"),
        ("1704394800000064000", "Arco de Cuervo"),
        ("1704394800000064256", "Tirachinas"),
        ("1704394800000064512", "Эмбер"),
        ("1704394800000064768", "Arco de Cuervo"),
    ];
    let rows = [rows_of(&game), rows_of(&tool)].concat();
    let (left, copies) = upgraded("upgrade-new-and-one-gone", 5, &rows);
    let count = how_often(&left);
    // The two bows more that the tool has cannot both be missing, as one is all there is room for.
    assert_eq!((count["Amber"], count["Raven Bow"]), (2, 4), "{left:?}");
    assert_eq!((left.len(), copies), (15, 2), "{left:?}");
}

#[test]
fn a_ten_pull_that_no_source_has_whole_keeps_every_row_that_can_be_a_pull_of_its_own() {
    // Ten pulls were made, with the bow three times. One tool has two of them. The one the other tool has can be the third,
    // and nothing shows that it is one of the two once more.
    let one = [
        ("1704394800000063300", "Favonius Codex"),
        ("1704394800000063900", "Raven Bow"),
        ("1704394800000064200", "Slingshot"),
        ("1704394800000064700", "Raven Bow"),
        ("1704394800000065000", "Bloodtainted Greatsword"),
    ];
    let other = [
        ("1704394800000063232", "Codice di Favonius"),
        ("1704394800000064256", "Sapan"),
        ("1704394800000064768", "Kuzgun Yayı"),
        ("1704394800000065024", "Kanlı Büyük Kılıç"),
    ];
    let rows = [rows_of(&one), rows_of(&other)].concat();
    let folder = Folder::new("upgrade-no-whole");
    old_file(&folder, 5, &rows);
    let db = folder.open();
    let left = db.pulls_for("hk4e", UID).unwrap();
    let bows = left.iter().filter(|pull| pull.name == "Raven Bow").count();
    assert_eq!((left.len(), bows), (9, 3), "{left:?}");
    let notice = db.upgrade_notice().unwrap().unwrap();
    assert_eq!((notice.pulls_saved_twice, notice.pulls_maybe_twice), (0, 4));
}

#[test]
fn an_upgrade_says_that_some_pulls_may_be_there_twice() {
    let rows = [ten(1), ten(11)].concat();
    let folder = Folder::new("upgrade-maybe");
    old_file(&folder, 5, &[&rows[..7], &rows[13..18]].concat());
    let notice = folder.open().upgrade_notice().unwrap().unwrap();
    // Twelve, of which ten can be there.
    assert_eq!((notice.pulls_saved_twice, notice.pulls_maybe_twice), (0, 2));
}

#[test]
fn rows_that_are_there_twice_are_one_when_the_ids_of_the_game_leave_no_more_room() {
    // Seven pulls with rounded ids, and the other three from two files that counted their pulls.
    let of_the_game = ten(0).into_iter().enumerate().skip(3).map(|(at, mut row)| {
        row.id = (1_704_394_800_000_001_024_u64 + 512 * at as u64).to_string();
        row
    });
    let rows: Vec<Pull> = of_the_game
        .chain(ten(21).into_iter().take(3))
        .chain(ten(31).into_iter().take(3))
        .collect();
    let (found, copies) = upgraded("upgrade-three-twice", 5, &rows);
    assert_eq!((found.len(), copies), (10, 3));
    // Without one of the seven there may be a fourth.
    let (found, copies) = upgraded("upgrade-three-twice-or-not", 5, &rows[1..]);
    assert_eq!((found.len(), copies), (12, 0));
}

#[test]
fn ten_pulls_with_ids_of_the_game_leave_no_room_for_another() {
    let mut of_the_game = ten(0);
    for (at, row) in of_the_game.iter_mut().enumerate() {
        row.id = format!("17043948000000{:05}", 1_001 + 100 * at);
    }
    of_the_game[3].name = "新しい弓".into();
    // A new item under two names, and one that two sources had twice in the same words.
    let mut more = [
        old_pull("hk4e", UID, "301", "7", 3, "Brand New Bow", TIME),
        ten(1).remove(0),
    ];
    let rows = [of_the_game.clone(), more.to_vec()].concat();
    let (found, copies) = upgraded("upgrade-full-ten", 5, &rows);
    assert_eq!(copies, 2);
    let ids: Vec<&str> = found.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(
        ids,
        of_the_game
            .iter()
            .map(|row| row.id.as_str())
            .collect::<Vec<_>>()
    );
    // What none of the ten can be is no copy of them.
    more[1].name = "Favonius Codex".into();
    more[1].rank_type = 4;
    let (found, _) = upgraded(
        "upgrade-full-ten-and-another",
        5,
        &[of_the_game, more.to_vec()].concat(),
    );
    assert_eq!(found.len(), 12);
}

#[test]
fn two_sources_that_both_lack_pulls_can_lack_different_ones() {
    let in_chinese = |name: &str| match name {
        "Cool Steel" => "冷刃",
        "Diluc" => "迪卢克",
        "Raven Bow" => "鸦羽弓",
        "Slingshot" => "弹弓",
        "Amber" => "安柏",
        _ => "琴",
    };
    let rounded = |gone: &[usize]| -> Vec<Pull> {
        let rows = ten(0).into_iter().enumerate();
        rows.filter(|(at, _)| !gone.contains(at))
            .map(|(at, mut row)| {
                row.id = (1_704_394_800_000_001_024_u64 + 512 * at as u64).to_string();
                row.name = in_chinese(&row.name).into();
                row
            })
            .collect()
    };
    // Of ten pulls one is in neither list, so perhaps one that looks like a copy is that one.
    let counted = ten(1).split_off(3);
    let rows = [rounded(&[0, 8]), counted.clone()].concat();
    let (found, copies) = upgraded("upgrade-both-lack-one", 5, &rows);
    // Of the bow and the slingshot both have two, and there can have been three, but not four.
    assert_eq!((found.len(), copies), (13, 2));
    // Together they have all ten.
    let rows = [rounded(&[8]), counted].concat();
    let (found, copies) = upgraded("upgrade-both-have-all", 5, &rows);
    assert_eq!((found.len(), copies), (10, 6));
}

#[test]
fn the_place_of_one_of_several_equal_pulls_is_not_known_after_an_upgrade() {
    // Version 0.8.1 saved a bow of the second file because it had one more, whichever of the three was missing. It was
    // the first pull, and the row says that it is the last.
    let tool = [
        "Bloodtainted Greatsword",
        "Raven Bow",
        "Cool Steel",
        "Amber",
        "Cool Steel",
        "Cool Steel",
        "Diluc",
        "Raven Bow",
    ];
    let mut rows: Vec<Pull> = (3..)
        .zip(tool)
        .map(|(id, name)| paimon(&id.to_string(), name))
        .collect();
    rows.push(paimon(&made(1), "Favonius Codex"));
    rows.push(paimon(&made(9), "Raven Bow"));
    let (left, _) = upgraded("upgrade-one-of-equals", 5, &rows);
    assert_eq!(left.len(), 10);
    let place = |id: &str| id[id.len() - 3..].parse::<usize>().unwrap();
    assert!(left.iter().all(|(id, _)| place(id) >= 500), "{left:?}");
}

#[test]
fn the_numbers_of_a_tool_do_not_prove_an_order_after_an_upgrade() {
    // The first pull has the number 1, which another wish had too, so version 0.8.1 left it out. A second file that
    // counts from one pull earlier had it once more, as the number of its own last one.
    let made = [
        "Jean",
        "Slingshot",
        "Cool Steel",
        "Raven Bow",
        "Jean",
        "Slingshot",
        "Cool Steel",
        "Raven Bow",
        "Slingshot",
        "Jean",
    ];
    let mut rows: Vec<Pull> = (2..)
        .zip(&made[1..])
        .map(|(id, name)| paimon(&id.to_string(), name))
        .collect();
    rows.push(paimon("11", "Jean"));
    let (left, _) = upgraded("upgrade-two-counters", 5, &rows);
    let place = |id: &str| id[id.len().saturating_sub(3)..].parse::<usize>().unwrap();
    assert_eq!(left.len(), 10);
    assert!(left.iter().all(|(id, _)| place(id) >= 500), "{left:?}");
}

#[test]
fn a_list_of_all_ten_pulls_shows_the_copy_an_older_version_had() {
    // The rounded id of the sword was that of the bow behind it. So version 0.8.1 took that bow for saved, and had the
    // sword twice.
    let ten = [
        ("63268", "Bloodtainted Greatsword"),
        ("63368", "Bloodtainted Greatsword"),
        ("63668", "Favonius Sword"),
        ("63768", "Favonius Sword"),
        ("64168", "Diluc"),
        ("64568", "Slingshot"),
        ("64668", "Cool Steel"),
        ("64768", "Raven Bow"),
        ("64868", "Raven Bow"),
        ("65268", "Raven Bow"),
    ];
    let had = [
        ("63232", "Bloodtainted Greatsword"),
        ("63488", "Bloodtainted Greatsword"),
        ("63744", "Favonius Sword"),
        ("63768", "Favonius Sword"),
        ("64256", "Diluc"),
        ("64512", "Slingshot"),
        ("64668", "Cool Steel"),
        ("64768", "Cool Steel"),
        ("65268", "Raven Bow"),
        ("65280", "Raven Bow"),
    ];
    let whole = |id: &str| format!("17043948000000{id}");
    let folder = Folder::new("upgrade-ten-with-a-copy");
    let rows: Vec<Pull> = had
        .iter()
        .map(|(id, name)| paimon(&whole(id), name))
        .collect();
    old_file(&folder, 5, &rows);
    let db = folder.open();
    // As a number with 53 bits, in which these are multiples of 256.
    let rounded = |id: &str| (whole(id).parse::<i64>().unwrap() + 128) / 256 * 256;
    let mut list: Vec<Value> = ten
        .iter()
        .map(|(id, name)| {
            json!({"id": rounded(id).to_string(), "gacha_type": "301", "uigf_gacha_type": "301", "name": name,
                "item_type": "Weapon", "rank_type": "3", "time": TIME, "count": "1"})
        })
        .collect();
    let mut later = list[0].clone();
    (later["id"], later["time"]) = ("1704481200000060000".into(), "2024-01-06 03:04:05".into());
    list.push(later);
    let file = json!({
        "info": {"export_timestamp": 1, "export_app": "another", "export_app_version": "1", "version": "v4.0"},
        "hk4e": [{"uid": UID, "timezone": 8, "lang": "en-us", "list": list}]
    });
    crate::uigf::tests::import(&db, &file.to_string()).unwrap();
    let expected: Vec<&str> = ten.iter().map(|(_, name)| *name).collect();
    assert_eq!(names(&db)[..10], expected);
    assert_eq!(names(&db).len(), 11);
}

#[test]
fn two_files_that_count_their_pulls_do_not_mix_up_a_ten_pull() {
    // Two files with one ten-pull, the second in other languages and with numbers that go on after the first. The game
    // itself had seven of them. The hero is so new that no catalog knows either of her names.
    let ten = [
        ("Brand New Hero", "新英雄", ""),
        ("Slingshot", "Nỏ Kéo", "弾弓"),
        ("Cool Steel", "Lama fredda", "Lâmina Fria"),
        ("Cool Steel", "Lama fredda", "Lâmina Fria"),
        ("Diluc", "Дилюк", "迪卢克"),
        ("Amber", "アンバー", ""),
        ("Cool Steel", "Lama fredda", "Lâmina Fria"),
        ("Jean", "ジン", ""),
        (
            "Bloodtainted Greatsword",
            "Kiếm Huyết Rồng",
            "龍血を浴びた剣",
        ),
        ("Raven Bow", "Cung Lông Quạ", "鴉羽の弓"),
    ];
    let row = |id: String, name: &str, of: &str| {
        let rank = match of {
            "Brand New Hero" | "Diluc" | "Jean" => 5,
            "Amber" => 4,
            _ => 3,
        };
        let mut row = old_pull("hk4e", UID, "301", &id, rank, name, TIME);
        row.item_type = if rank == 3 { "Weapon" } else { "Character" }.into();
        row
    };
    let mut rows = Vec::new();
    for (at, (first, second, of_the_game)) in ten.iter().enumerate() {
        rows.push(row((at + 1).to_string(), first, first));
        rows.push(row((at + 11).to_string(), second, first));
        if !of_the_game.is_empty() {
            let id = format!("17043948000000{}68", 601 + 4 * at);
            rows.push(row(id, of_the_game, first));
        }
    }
    let (left, _) = upgraded("upgrade-two-files-that-count", 5, &rows);
    let count = how_often(&left);
    let heroes = count.get("Brand New Hero").or(count.get("新英雄"));
    assert_eq!((left.len(), heroes), (10, Some(&1)), "{left:?}");
    assert_eq!(count["Raven Bow"], 1, "{left:?}");
}

fn of_the_ten(id: &str, name: &str, rank: u8) -> Pull {
    let mut row = old_pull("hk4e", UID, "301", id, rank, name, TIME);
    row.item_type = if rank == 3 { "Weapon" } else { "Character" }.into();
    row
}

#[test]
fn a_pull_whose_rounded_id_was_that_of_its_neighbour_is_there_once_more() {
    // A tool rounded the id of the slingshot to that of Jean behind it. So she had no place in its file, and the game's
    // list with her id under 0.8.1 changed nothing either; it added the slingshot with its real id. The own file of
    // Paimon.moe brought her. The hero that no catalog knows has nothing to do with it.
    let rows = [
        ("1704394800000062720", "Diluc", 5),
        ("1704394800000062976", "Cool Steel", 3),
        ("1704394800000063232", "Brand New Hero", 5),
        ("1704394800000063488", "Brand New Hero", 5),
        ("1704394800000063744", "Favonius Codex", 4),
        ("1704394800000064000", "Bloodtainted Greatsword", 3),
        ("1704394800000064256", "Favonius Codex", 4),
        ("1704394800000064512", "Cool Steel", 3),
        ("1704394800000064668", "Slingshot", 3),
        ("1704394800000064768", "Slingshot", 3),
        (&made(7), "Jean", 5),
    ];
    let rows: Vec<Pull> = rows
        .map(|(id, name, rank)| of_the_ten(id, name, rank))
        .into();
    let (left, copies) = upgraded("upgrade-neighbours-id", 5, &rows);
    let count = how_often(&left);
    assert_eq!((left.len(), copies), (10, 1), "{left:?}");
    assert_eq!(
        (count["Brand New Hero"], count["Jean"], count["Slingshot"]),
        (2, 1, 1)
    );
}

#[test]
fn between_two_numbers_that_follow_each_other_there_was_no_pull() {
    // One ten-pull from two files that both lost pulls in 0.8.1. The first counts from 1, and a 1 was there already. The
    // second rounds, and two pulls had the id of the one before them. What both have left can be put together in two
    // ways, with two swords and two books or with three swords and one book. But nothing was between 3 and 4.
    let counted = [
        ("Bloodtainted Greatsword", 3),
        ("Favonius Codex", 4),
        ("Jean", 5),
        ("Slingshot", 3),
        ("Bloodtainted Greatsword", 3),
        ("Cool Steel", 3),
        ("Amber", 4),
        ("Amber", 4),
        ("Slingshot", 3),
    ];
    let rounded = [
        ("60416", "Кодекс Фавония", 4),
        ("60928", "Espadão Sangrento", 3),
        ("61184", "Джинн", 5),
        ("61696", "Estilingue", 3),
        ("61952", "Espadão Sangrento", 3),
        ("62208", "Lãnh Nhẫn", 3),
        ("62464", "Эмбер", 4),
        ("62720", "Estilingue", 3),
    ];
    let mut rows = Vec::new();
    for ((name, rank), number) in counted.iter().zip(2..) {
        rows.push(of_the_ten(&number.to_string(), name, *rank));
    }
    for (end, name, rank) in rounded {
        rows.push(of_the_ten(&format!("17043948000000{end}"), name, rank));
    }
    let (left, _) = upgraded("upgrade-numbers-in-a-row", 5, &rows);
    let is_a_book = |name: &str| ["Favonius Codex", "Кодекс Фавония"].contains(&name);
    let books = left.iter().filter(|(_, name)| is_a_book(name)).count();
    assert_eq!((left.len(), books), (10, 2), "{left:?}");
}

/// A row that has the name of one item and the number of another.
fn with_the_number(id: &str, name: &str, number: &str) -> Pull {
    let mut row = of_the_ten(id, name, 3);
    row.item_id = number.into();
    row
}

#[test]
fn a_row_with_the_name_of_one_pull_and_the_number_of_another_shows_both() {
    // A tool rounds, and the slingshot at 64668 got the id of the bow behind it. Older versions then left the bow out.
    // The next file had every id whole, with item numbers. Its bow was taken for the row with that id and only gave it
    // its number, and its slingshot was saved as one more.
    let real = [
        ("1704394800000063232", "Bloodtainted Greatsword"),
        ("1704394800000063488", "Cool Steel"),
        ("1704394800000063744", "Bloodtainted Greatsword"),
        ("1704394800000064256", "Slingshot"),
        ("1704394800000064512", "Bloodtainted Greatsword"),
    ];
    let behind = [
        ("1704394800000065280", "Cool Steel"),
        ("1704394800000065536", "Bloodtainted Greatsword"),
        ("1704394800000065792", "Magic Guide"),
    ];
    let of_both = with_the_number("1704394800000064768", "Slingshot", "15301");
    let rows = |more: &[(&str, &str)]| -> Vec<Pull> {
        let mut rows = [rows_of(&real), rows_of(more), rows_of(&behind)].concat();
        rows.push(of_both.clone());
        rows
    };
    let said = |notice: Option<UpgradeNotice>| {
        notice.map(|said| {
            [
                said.pulls_saved_twice,
                said.pulls_maybe_twice,
                said.pulls_brought_back,
            ]
        })
    };
    let (left, notice) = upgraded_with_notice(
        "upgrade-name-and-number",
        5,
        &rows(&[("1704394800000064668", "Slingshot")]),
    );
    let count = how_often(&left);
    assert_eq!(
        (left.len(), said(notice)),
        (10, Some([0, 0, 1])),
        "{left:?}"
    );
    assert_eq!((count["Slingshot"], count["Raven Bow"]), (2, 1));
    assert!(left.contains(&("1704394800000064768".into(), "Raven Bow".into())));
    // Without the slingshot in the next file there is one row for both.
    let (left, notice) = upgraded_with_notice("upgrade-name-and-number-2", 5, &rows(&[]));
    let count = how_often(&left);
    assert_eq!(
        (left.len(), said(notice)),
        (10, Some([0, 0, 1])),
        "{left:?}"
    );
    assert_eq!((count["Slingshot"], count["Raven Bow"]), (2, 1));
    // Where all ten are there without the bow, its number was wrong.
    let (left, notice) = upgraded_with_notice(
        "upgrade-name-and-number-3",
        5,
        &rows(&[("1704394800000065024", "Magic Guide")]),
    );
    assert_eq!((left.len(), said(notice)), (10, None));
    assert_eq!(how_often(&left).get("Raven Bow"), None);
}

#[test]
fn a_pull_that_only_one_of_two_ways_to_read_the_rows_has_stays_with_a_mark() {
    // Two files of one ten-pull that both lack pulls. The slingshot and the book stand the other way round in them, so
    // either there were two slingshots or two books, ten pulls both times, and no number tells.
    let behind = [
        "Diluc",
        "Cool Steel",
        "Jean",
        "Raven Bow",
        "Amber",
        "Keqing",
    ];
    let rounded = ["Slingshot", "Magic Guide"].into_iter().chain(behind);
    let counted = [(2, "Magic Guide"), (4, "Slingshot")].into_iter();
    let counted = counted.chain((6..).zip(behind).chain([(12, "Mona")]));
    let mut rows: Vec<Pull> = counted
        .map(|(number, name)| paimon(&number.to_string(), name))
        .collect();
    for (at, name) in rounded.enumerate() {
        let id = format!("17043948000000{}", 60416 + 512 * at);
        // As a tool in another language has it, or the older version had joined them.
        rows.push(Pull {
            gacha_type: "400".into(),
            ..paimon(&id, name)
        });
    }
    let (left, notice) = upgraded_with_notice("upgrade-either-way", 5, &rows);
    let count = how_often(&left);
    assert_eq!(
        (count["Slingshot"], count["Magic Guide"]),
        (2, 2),
        "{left:?}"
    );
    assert_eq!((left.len(), notice.unwrap().pulls_maybe_twice), (11, 2));
}

#[test]
fn two_rows_that_no_file_can_have_had_both_are_one_pull_for_certain_and_one_perhaps() {
    // Files that count their pulls. 0.8.1 took another pull with the number 1 for the bow it had, and then saved the bow
    // of the second file once more. A file has the ten pulls of a second under numbers that are at most nine apart, and
    // a second with nothing but one item in it was one pull, or a ten-pull that nearly all is missing of.
    let rows = |numbered: &[(u32, &str)]| -> Vec<Pull> {
        let rows = numbered.iter();
        rows.map(|(number, name)| paimon(&number.to_string(), name))
            .collect()
    };
    let bow = "Raven Bow";
    for (at, (numbered, marked)) in [
        (vec![(1, bow), (11, bow)], 1),
        (vec![(21, bow), (22, bow)], 1),
        (vec![(3, bow), (4, "Slingshot"), (5, "Jean"), (17, bow)], 1),
        // One file can have had these.
        (vec![(3, bow), (4, "Slingshot"), (5, "Jean"), (7, bow)], 0),
        (vec![(1, bow), (11, "Slingshot")], 0),
    ]
    .into_iter()
    .enumerate()
    {
        let folder = Folder::new(&format!("upgrade-no-file-has-both-{at}"));
        old_file(&folder, 5, &rows(&numbered));
        let db = folder.open();
        let saved = db.load(Game::Hk4e, UID).unwrap().unwrap().pulls;
        let marks = saved.iter().filter(|pull| pull.maybe_twice).count();
        assert_eq!((saved.len(), marks), (numbered.len(), marked), "{at}");
        let notice = db.upgrade_notice().unwrap();
        let said = notice.map_or(0, |notice| notice.pulls_maybe_twice);
        assert_eq!(said, u32::try_from(marked).unwrap(), "{at}");
    }
}

#[test]
fn a_bow_that_came_last_is_no_proof_of_a_pull_nobody_else_has() {
    // The hero at 64768 is in no row: the tool gave the bow before him his id, so 0.8.1 left him out twice. Paimon.moe
    // does not know him either. Of its two bows the first one was taken for the tool's, and the second one was added,
    // behind the sword. That does not show a tenth pull, and nor does the second name of the other hero. One is missing, and
    // any row can be that of it.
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
    let rounded = [
        ("63744", "Cool Steel", 3),
        ("64000", "Slingshot", 3),
        ("64256", "Brand New Hero", 5),
        ("64768", "Raven Bow", 3),
        ("65024", "Amber", 4),
        ("65280", "Diluc", 5),
        ("65536", "Favonius Codex", 4),
    ];
    let mut rows = Vec::new();
    for (end, name, rank) in of_the_game.into_iter().chain(rounded) {
        rows.push(of_the_ten(&format!("17043948000000{end}"), name, rank));
    }
    rows.push(of_the_ten(&made(2), "Cool Steel", 3));
    rows.push(of_the_ten(&made(4), "Raven Bow", 3));
    let folder = Folder::new("upgrade-bow-came-last");
    old_file(&folder, 5, &rows);
    let db = folder.open();
    let left = names(&db);
    let heroes = ["Brand New Hero", "新しい英雄"].map(|name| left.contains(&name.to_owned()));
    assert_eq!(heroes, [true; 2], "{left:?}");
    let marked = db
        .upgrade_notice()
        .unwrap()
        .map(|said| said.pulls_maybe_twice);
    assert_eq!((left.len(), marked), (16, Some(7)), "{left:?}");

    // The file of the tool again. He is behind the second bow there. So the one that is saved in front of it, with an id of
    // the game, is not him but the first hero, who was saved under both names.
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
    let row = |(end, name, rank): (&str, &str, u8), time: &str| {
        let pull = of_the_ten(&format!("17043948000000{end}"), name, rank);
        json!({"id": pull.id, "gacha_type": "301", "uigf_gacha_type": "301", "name": name, "time": time,
            "item_type": pull.item_type, "rank_type": rank.to_string(), "count": "1"})
    };
    let mut list: Vec<Value> = ten.iter().map(|pull| row(*pull, TIME)).collect();
    let mut later = row(ten[0], "2024-01-06 03:04:05");
    later["id"] = "1704481200000060160".into();
    list.push(later);
    let file = json!({
        "info": {"export_timestamp": 1, "export_app": "another", "export_app_version": "1", "version": "v4.0"},
        "hk4e": [{"uid": UID, "timezone": 8, "lang": "en-us", "list": list}]
    });
    let summary = crate::uigf::tests::import(&db, &file.to_string()).unwrap();
    let mut expected: Vec<&str> = ten.iter().map(|(_, name, _)| *name).collect();
    expected[4] = "新しい英雄";
    assert_eq!(names(&db)[..10], expected);
    assert_eq!((summary.added, names(&db).len()), (2, 11));
}

#[test]
fn the_only_pull_without_an_id_of_the_game_can_be_a_copy_when_a_tool_gave_that_id() {
    // The game's list was saved whole in another language, so every pull has its id, except one that found its id taken.
    // That was the book at 71168: a tool had given its id to the slingshot in front of it. Later the same list came in the
    // language of the tool and found one slingshot too few, because one of the two rows was the book's now.
    let of_the_game = [
        ("71068", "Рогатка", 3),
        ("71268", "Raven Bow", 3),
        ("71468", "Tây Phong Kiếm", 4),
        ("71568", "Soğuk Çelik", 3),
        ("71968", "Soğuk Çelik", 3),
        ("72268", "安柏", 4),
        ("72568", "Tây Phong Mật Điển", 4),
        ("72668", "Tây Phong Mật Điển", 4),
        ("73068", "Slingshot", 3),
    ];
    let rounded = [
        ("71168", "Slingshot", 3),
        ("71424", "Favonius Sword", 4),
        ("71680", "Cool Steel", 3),
        ("71936", "Cool Steel", 3),
        ("72192", "Amber", 4),
        ("72448", "Favonius Codex", 4),
        ("72704", "Favonius Codex", 4),
        ("72960", "Slingshot", 3),
    ];
    let rows = || -> Vec<Pull> {
        let all = of_the_game.iter().chain(&rounded);
        let row = |(end, name, rank): &(&str, &str, u8)| {
            of_the_ten(&format!("17043948000000{end}"), name, *rank)
        };
        all.map(row).collect()
    };
    let (left, notice) = upgraded_with_notice("upgrade-one-without-an-id", 5, &rows());
    let marked = notice.map_or(0, |said| said.pulls_maybe_twice);
    assert_eq!(left.len() - marked as usize, 9, "{left:?}");
    assert_eq!(how_often(&left)["Slingshot"], 3, "{left:?}");
    // Also where another pull has no id of its own, because both sources call its item by one name.
    let mut rows_of_eight = rows();
    rows_of_eight.retain(|row| row.name != "安柏");
    let (left, notice) = upgraded_with_notice("upgrade-two-without-an-id", 5, &rows_of_eight);
    let marked = notice.map_or(0, |said| said.pulls_maybe_twice);
    assert_eq!(left.len() - marked as usize, 9, "{left:?}");
    // One with another item is the tenth, whatever id it was made of.
    let mut with_a_guide = rows();
    let taken = with_a_guide
        .iter_mut()
        .find(|row| row.id.ends_with("72704"));
    *taken.unwrap() = of_the_ten("1704394800000072704", "Magic Guide", 3);
    let (left, notice) = upgraded_with_notice("upgrade-one-without-an-id-2", 5, &with_a_guide);
    assert_eq!((left.len(), notice.unwrap().pulls_maybe_twice), (10, 0));
    assert_eq!(how_often(&left)["Slingshot"], 2, "{left:?}");
}

#[test]
fn a_rarity_nobody_can_read_is_said_and_is_no_three_star() {
    let folder = Folder::new("upgrade-no-rarity");
    let hero = old_pull("hk4e", UID, "301", "2", 5, "Brand New Hero", TIME);
    old_file(&folder, 5, &[hero, paimon("1", "Raven Bow")]);
    let change = "UPDATE pulls SET rank_type = 'five'";
    let conn = Connection::open(folder.file()).unwrap();
    conn.execute_batch(change).unwrap();
    drop(conn);
    let db = folder.open();
    let ranks = |db: &Db| -> Vec<u8> {
        let pulls = db.pulls_for("hk4e", UID).unwrap();
        pulls.iter().map(|pull| pull.rank_type).collect()
    };
    // The catalog knows the bow, but not the hero.
    let mut found = ranks(&db);
    found.sort_unstable();
    assert_eq!(found, [0, 3]);
    let notice = db.upgrade_notice().unwrap().unwrap();
    assert_eq!(notice.pulls_without_rarity, 1);
    db.use_catalog(with_a_new_hero(&["Brand New Hero"]))
        .unwrap();
    found = ranks(&db);
    found.sort_unstable();
    assert_eq!(found, [3, 5]);
}
