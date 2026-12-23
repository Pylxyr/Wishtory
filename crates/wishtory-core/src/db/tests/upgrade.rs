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
