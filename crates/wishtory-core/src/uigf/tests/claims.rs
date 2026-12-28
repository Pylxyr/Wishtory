//! A file can name any writer, including this app.

use super::{
    files::{SECOND, UID, doubts, file_of, from_the_game, names, row},
    *,
};
use crate::{
    clock,
    db::{AccountPulls, Download, SyncMarks},
    fetch::Known,
    pull_id::MOST_IN_A_SECOND,
};

fn claiming(rows: &[Value]) -> String {
    json!({
        "info": {"version":"v4.2", "export_app":"Wishtory"},
        "hk4e": [{"uid":UID, "timezone":8, "list":rows, "wishtory_coverage":{}}]
    })
    .to_string()
}

#[test]
fn possible_copies_share_the_file_limit_for_a_second() {
    let db = temp_db("claimed-copies");
    let mut rows = vec![row("", "Jean", 5, SECOND)];
    for n in 0..MOST_IN_A_SECOND {
        let mut item = row("", &format!("Something {n}"), 3, SECOND);
        item["wishtory_pull"] = "maybe twice".into();
        rows.push(item);
    }
    let summary = import(&db, &claiming(&rows)).unwrap();
    assert_eq!(summary.skipped, 1);
    assert_eq!(names(&db, UID).len(), MOST_IN_A_SECOND);
}

#[test]
fn a_change_in_coverage_alone_can_be_undone() {
    let db = temp_db("claimed-coverage");
    let mut file: Value = serde_json::from_str(&claiming(&[row("", "Jean", 5, SECOND)])).unwrap();
    import(&db, &file.to_string()).unwrap();
    let before = db.coverage(Game::Hk4e, UID).unwrap();
    file["hk4e"][0]["wishtory_coverage"] = json!({"301":[[SECOND, "2024-02-01 12:00:00"]]});
    let summary = import(&db, &file.to_string()).unwrap();
    assert_ne!(db.coverage(Game::Hk4e, UID).unwrap(), before);
    db.undo_import(&summary.safety_copy_id.unwrap()).unwrap();
    assert_eq!(db.coverage(Game::Hk4e, UID).unwrap(), before);
}

#[test]
fn a_file_cannot_use_up_the_places_the_server_needs() {
    let db = temp_db("places-for-game");
    let rows: Vec<_> = (0..MOST_IN_A_SECOND)
        .map(|n| row(&format!("17043948000001{n:05}"), "Raven Bow", 3, SECOND))
        .collect();
    let file = claiming(&rows);
    let copy = import(&db, &file).unwrap().safety_copy_id.unwrap();
    assert_eq!(names(&db, UID).len(), rows.len());
    db.undo_import(&copy).unwrap();
    assert!(db.list_accounts().unwrap().is_empty());
    import(&db, &file).unwrap();
    let restored = temp_db("full-second");
    let (text, _) = export(&db, ExportFormat::Uigf4, None, None).unwrap();
    let first = import(&restored, &text).unwrap();
    assert_eq!((first.added, first.skipped), (MOST_IN_A_SECOND, 0));
    assert_eq!(import(&restored, &text).unwrap().added, 0);
    let known = Known::of(&db, (Game::Hk4e, UID), clock::parse(SECOND).unwrap(), false);
    assert!(known.marks.is_empty() && known.still_kept.is_empty());

    let pulls = (101..111)
        .map(|n| from_the_game(&format!("1704394800000000{n}"), "Cool Steel", 3))
        .collect::<Vec<_>>();
    let marks = SyncMarks::from([("301".into(), pulls[9].id.clone())]);
    let account = AccountPulls {
        game: Game::Hk4e,
        uid: UID.into(),
        tz: 8,
        pulls,
    };
    let download = Download::of(&db, account, &marks);
    db.save_download(&download).unwrap();
    let saved = db.load(Game::Hk4e, UID).unwrap().unwrap();
    let official: Vec<_> = saved
        .pulls
        .iter()
        .filter(|p| p.source.is_official() && !p.maybe_twice)
        .collect();
    assert_eq!(official.len(), 10);
    for (saved, record) in official.iter().zip(&download.account.pulls) {
        assert_eq!(saved.id, record.id);
    }
    assert_eq!(db.sync_marks(Game::Hk4e, UID).unwrap(), marks);
    assert!(db.save_download(&download).unwrap().added.is_empty());
    assert_eq!(saved.pulls.len(), MOST_IN_A_SECOND + 10);
    for result in [
        export(&db, ExportFormat::Uigf4, None, None).map(|copy| copy.0),
        export(&db, ExportFormat::Uigf3, None, None).map(|copy| copy.0),
        export(&db, ExportFormat::Paimon, None, None).map(|copy| copy.0),
        export_backup(&db, &Catalog::bundled()),
    ] {
        match result {
            Ok(copy) => {
                let fresh = temp_db("overfull-second");
                let first = import(&fresh, &copy).unwrap();
                assert_eq!((first.added, first.skipped), (saved.pulls.len(), 0));
                assert_eq!(import(&fresh, &copy).unwrap().added, 0);
            }
            Err(error) => {
                let message = error.to_string();
                assert!(message.contains("one second"), "{error}");
                assert!(message.contains("Make a safety copy"), "{error}");
            }
        }
    }
    restore_all_pulls(&db, UID, MOST_IN_A_SECOND + 10);
    assert_eq!(db.sync_marks(Game::Hk4e, UID).unwrap(), marks);
}

#[test]
fn a_second_too_large_to_compare_cannot_replace_a_saved_item_on_a_guess() {
    let db = temp_db("impossible-second");
    let mut rows: Vec<_> = (301..361)
        .map(|n| row(&format!("1704394800000000{n}"), "Raven Bow", 3, SECOND))
        .collect();
    let mut unknown = row("1704394800000000101", "New hero", 5, SECOND);
    unknown["item_type"] = "Character".into();
    rows.push(unknown);
    import(&db, &claiming(&rows)).unwrap();
    let pull = from_the_game("1704394800000000102", "Another hero", 5);
    db.merge("hk4e", UID, 8, &[pull]).unwrap();
    let saved = names(&db, UID);
    assert!(saved.iter().any(|name| name == "New hero"));
    assert!(saved.iter().any(|name| name == "Another hero"));
}

#[test]
fn a_file_between_partial_refreshes_cannot_make_two_game_ids_one_pull() {
    let db = temp_db("partial-refreshes");
    let first = from_the_game("1704394800000000101", "First new hero", 5);
    let last = from_the_game("1704394800000000102", "Second new hero", 5);
    db.merge("hk4e", UID, 8, std::slice::from_ref(&first))
        .unwrap();
    let extra: Vec<_> = (301..310)
        .map(|n| row(&format!("1704394800000000{n}"), "Raven Bow", 3, SECOND))
        .collect();
    import(&db, &claiming(&extra)).unwrap();
    db.merge("hk4e", UID, 8, std::slice::from_ref(&last))
        .unwrap();
    let saved = db.load(Game::Hk4e, UID).unwrap().unwrap();
    let official: Vec<_> = saved
        .pulls
        .iter()
        .filter(|p| p.source.is_official() && !p.maybe_twice)
        .map(|p| &p.id)
        .collect();
    assert_eq!(official, [&first.id, &last.id]);
}

#[test]
fn a_claim_of_proof_cannot_discard_a_saved_possible_pull() {
    let db = temp_db("claimed-proof");
    let mut jean = row("", "Jean", 5, SECOND);
    import(&db, &file_of("other", UID, &json!([jean, jean]))).unwrap();
    assert_eq!(doubts(&db), 1);
    jean["wishtory_pull"] = "proven".into();
    let other = row("", "Raven Bow", 3, "2024-01-07 03:04:05");
    let copy = import(&db, &claiming(&[jean, other]))
        .unwrap()
        .safety_copy_id
        .unwrap();
    assert_eq!(names(&db, UID), ["Jean", "Jean", "Raven Bow"]);
    assert_eq!(doubts(&db), 1);
    db.undo_import(&copy).unwrap();
    assert_eq!(names(&db, UID), ["Jean", "Jean"]);
    assert_eq!(doubts(&db), 1);
    let records =
        ["1704394800000000101", "1704394800000000102"].map(|id| from_the_game(id, "Jean", 5));
    db.merge("hk4e", UID, 8, &records).unwrap();
    assert_eq!(names(&db, UID), ["Jean", "Jean"]);
    assert_eq!(doubts(&db), 0);
}

#[test]
fn the_game_supplies_the_count_even_after_a_file_claimed_the_id() {
    let db = temp_db("claimed-count");
    let id = "1704394800000000101";
    let mut item = row(id, "Raven Bow", 3, SECOND);
    item["count"] = "200".into();
    item["wishtory_pull"] = "proven".into();
    import(&db, &claiming(&[item])).unwrap();
    db.merge("hk4e", UID, 8, &[from_the_game(id, "Raven Bow", 3)])
        .unwrap();
    let saved = db.pulls_for("hk4e", UID).unwrap();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].count, 1);
}
