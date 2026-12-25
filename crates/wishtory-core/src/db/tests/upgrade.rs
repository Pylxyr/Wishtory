//! Odd histories of older versions: whatever is in them, the app opens and no pull is lost.

use super::*;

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
    let folder = Folder::new(tag);
    old_file(&folder, version, rows);
    let db = folder.open();
    let mut left = Vec::new();
    for account in db.list_accounts().unwrap() {
        let pulls = db.pulls_for(account.game.as_str(), &account.uid).unwrap();
        left.extend(pulls.into_iter().map(|p| (p.id, p.name)));
    }
    let notice = db.upgrade_notice().unwrap();
    (left, notice.map_or(0, |notice| notice.pulls_saved_twice))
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
    // The first versions joined nothing.
    let (left, copies) = upgraded("upgrade-one-name-1", 1, &rows);
    assert_eq!((left.len(), copies), (3, 2), "{left:?}");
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
        // As many stay as the name with the most rows has.
        (
            vec![
                french("1", "Lance-pierres"),
                paimon(game.0, "Slingshot"),
                paimon(game.1, "Slingshot"),
            ],
            vec![
                (game.0.into(), "Slingshot".into()),
                (game.1.into(), "Slingshot".into()),
            ],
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
        // The number counts when the name is one of its own, is no known one, or is not there.
        (of("hk4e", UID, "15304", 3, "弾弓"), "15304", 3),
        (
            of("hk4e", UID, "10000003", 5, "Dandelion Knight"),
            "10000003",
            5,
        ),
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
