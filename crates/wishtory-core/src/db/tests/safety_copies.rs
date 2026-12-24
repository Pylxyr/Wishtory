//! Which safety copies are kept, and going back when something is damaged.

use super::*;
use std::io::{Seek, SeekFrom, Write};

/// `count` pulls of one account, a minute apart, with ids from `from` on.
fn pulls(from: usize, count: usize) -> Vec<Pull> {
    (from..from + count)
        .map(|n| {
            let mut pull = pull(&(1_000_000 + n).to_string(), "Slingshot");
            pull.time = clock::format(
                clock::parse("2024-01-01 00:00:00").unwrap() + 60 * i64::try_from(n).unwrap(),
            );
            pull
        })
        .collect()
}

fn save(db: &Db, from: usize, count: usize) {
    db.merge("hk4e", "1", 8, &pulls(from, count)).unwrap();
}

fn held(db: &Db) -> Vec<Option<u32>> {
    db.list_safety_copies().iter().map(|c| c.pulls).collect()
}

/// The copies get their order from the second they were made in.
fn next_second() {
    let now = clock::utc_now();
    while clock::utc_now() == now {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

#[test]
fn bringing_a_copy_back_pushes_no_other_out() {
    // The history was cleared at 499 pulls, and then four times with next to nothing in it.
    let folder = Folder::new("browse");
    let db = folder.open();
    for count in [499, 1, 2, 3, 4] {
        save(&db, 0, count);
        db.clear_all_history().unwrap();
    }
    save(&db, 600, 7);
    let copies = db.list_safety_copies();
    assert_eq!(held(&db), [4, 3, 2, 1, 499].map(Some));
    // Looking for the full one, newest first.
    for copy in &copies {
        db.restore_safety_copy(&copy.id).unwrap();
        assert_eq!(
            db.list_accounts().unwrap()[0].pull_count,
            i64::from(copy.pulls.unwrap())
        );
    }
    let now = db.list_safety_copies();
    for copy in &copies {
        assert!(now.iter().any(|c| c.id == copy.id), "{}", copy.id);
    }
    // The history from before the first look is there as well, once, and so is the way back to it.
    let restores: Vec<&SafetyCopy> = now
        .iter()
        .filter(|c| c.reason == SafetyReason::Restore)
        .collect();
    assert_eq!((restores.len(), now.len()), (1, 6));
    assert_eq!(restores[0].pulls, Some(7));
    db.restore_safety_copy(&restores[0].id).unwrap();
    assert_eq!(ids(&db, "hk4e", "1")[0], "1000600");
}

#[test]
fn a_copy_made_before_a_restore_pushes_out_none_made_before_a_deletion() {
    // The oldest copy holds the least, so nothing but its kind keeps it.
    let folder = Folder::new("kinds");
    let db = folder.open();
    for count in 1..=5 {
        save(&db, 0, count);
        db.clear_all_history().unwrap();
    }
    let copies = db.list_safety_copies();
    assert_eq!(held(&db), [5, 4, 3, 2, 1].map(Some));
    // Every time the history has changed before the next copy is brought back.
    for (copy, at) in copies.iter().zip(600..) {
        save(&db, at, 1);
        db.restore_safety_copy(&copy.id).unwrap();
    }
    let now = db.list_safety_copies();
    for copy in &copies {
        assert!(now.iter().any(|c| c.id == copy.id), "{}", copy.id);
    }
}

#[test]
fn a_changed_history_is_copied_before_another_takes_its_place() {
    let folder = Folder::new("changed");
    let db = folder.open();
    save(&db, 0, 5);
    db.clear_all_history().unwrap();
    let copy = db.list_safety_copies()[0].id.clone();
    db.restore_safety_copy(&copy).unwrap();
    assert_eq!(db.list_safety_copies().len(), 1, "nothing was replaced");
    // One pull more, after a restart: that is in no copy.
    drop(db);
    let db = folder.open();
    save(&db, 5, 1);
    db.restore_safety_copy(&copy).unwrap();
    assert!(held(&db).contains(&Some(6)));
    // Neither is a new nickname.
    db.set_nickname(Game::Hk4e, "1", "Lumine").unwrap();
    next_second();
    db.restore_safety_copy(&copy).unwrap();
    let undo = db.list_safety_copies();
    let undo = undo.iter().find(|c| c.reason == SafetyReason::Restore);
    db.restore_safety_copy(&undo.unwrap().id).unwrap();
    assert_eq!(db.list_accounts().unwrap()[0].nickname, "Lumine");
}

#[test]
fn a_copy_stays_while_it_holds_more_than_every_newer_one() {
    let folder = Folder::new("most");
    let db = folder.open();
    for count in [9, 30, 8, 1, 1, 1, 1, 1] {
        save(&db, 0, count);
        db.clear_all_history().unwrap();
    }
    // The newest five, and before them those with more pulls than everything that came later.
    assert_eq!(held(&db), [1, 1, 1, 1, 1, 8, 30].map(Some));
    save(&db, 0, 12);
    db.clear_all_history().unwrap();
    assert_eq!(held(&db), [12, 1, 1, 1, 1, 30].map(Some));
}

/// Writes over the middle of a file, where the pulls are.
fn damage(path: &Path) {
    let mut file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
    let size = file.metadata().unwrap().len();
    assert!(size > 100_000, "{size}");
    file.seek(SeekFrom::Start(size / 2 / 4096 * 4096)).unwrap();
    file.write_all(&[0x5A; 8192]).unwrap();
}

fn copy_file(folder: &Folder, copy: &SafetyCopy) -> PathBuf {
    folder.0.join(format!("backups/{}.db", copy.id))
}

#[test]
fn a_copy_is_brought_back_whole_in_one_step() {
    // The app may be closed right after it, so nothing may be left to do for the next step.
    let folder = Folder::new("one-step");
    let db = folder.open();
    db.merge("hk4e", "1", 8, &[pull("10", "Brand New")])
        .unwrap();
    db.clear_all_history().unwrap();
    let copy = db.list_safety_copies().remove(0).id;
    let names = Names::new(with_a_new_hero(&["Brand New"]));
    let mut conn = db.conn();
    safety::restore(&mut conn, &safety::folder(&folder.file()), &copy, &names).unwrap();
    drop(conn);
    assert_eq!(db.pulls_for("hk4e", "1").unwrap()[0].item_id, "10009999");
    // Known as the copy, so looking at the next one does not make another copy of it.
    let before = db.list_safety_copies().len();
    db.restore_safety_copy(&copy).unwrap();
    assert_eq!(db.list_safety_copies().len(), before);
}

#[test]
fn a_damaged_copy_is_refused_and_nothing_changes() {
    let folder = Folder::new("bad-copy");
    let db = folder.open();
    save(&db, 0, 3000);
    db.clear_all_history().unwrap();
    save(&db, 0, 2);
    let copy = db.list_safety_copies().remove(0);
    damage(&copy_file(&folder, &copy));
    let error = db.restore_safety_copy(&copy.id).unwrap_err().to_string();
    assert!(error.contains("This safety copy is damaged"), "{error}");
    assert_eq!(ids(&db, "hk4e", "1").len(), 2);
    // A file that is no database at all, too.
    std::fs::write(copy_file(&folder, &copy), "not a database, but long enough").unwrap();
    assert_eq!(db.list_safety_copies()[0].pulls, None);
    let error = db.restore_safety_copy(&copy.id).unwrap_err().to_string();
    assert!(error.contains("This safety copy is damaged"), "{error}");
    assert_eq!(ids(&db, "hk4e", "1").len(), 2);
}

#[test]
fn a_damaged_history_is_replaced_by_a_safety_copy_and_kept_beside_them() {
    let folder = Folder::new("bad-history");
    let db = folder.open();
    save(&db, 0, 3000);
    db.clear_all_history().unwrap();
    save(&db, 0, 3000);
    drop(db);
    damage(&folder.file());
    let damaged = std::fs::read(folder.file()).unwrap();

    // The app opens: only what was in the damaged place cannot be read. Whatever needs it says what to do.
    let db = folder.open();
    for error in [
        db.pulls_for("hk4e", "1").unwrap_err(),
        db.clear_all_history().unwrap_err(),
    ] {
        let error = error.to_string();
        assert!(
            error.contains("Bring back a safety copy in Settings"),
            "{error}"
        );
    }
    let copies = db.list_safety_copies();
    db.restore_safety_copy(&copies[0].id).unwrap();
    assert_eq!(ids(&db, "hk4e", "1").len(), 3000);
    save(&db, 3000, 1);
    assert_eq!(
        db.list_safety_copies().len(),
        1,
        "a damaged file is no copy"
    );
    let kept: Vec<PathBuf> = std::fs::read_dir(folder.0.join("backups"))
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("damaged-")
        })
        .collect();
    let main = kept
        .iter()
        .find(|path| path.extension().is_some_and(|e| e == "db"))
        .unwrap();
    // The bytes of the damaged file, as far as they were not changed by opening it.
    let kept = std::fs::read(main).unwrap();
    let middle = damaged.len() / 2 / 4096 * 4096;
    assert_eq!(kept[middle..middle + 8192], damaged[middle..middle + 8192]);
    drop(db);
    let db = folder.open();
    assert_eq!(ids(&db, "hk4e", "1").len(), 3001);
    let mode: String = db
        .conn()
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .unwrap();
    assert_eq!(mode, "wal");
}

#[test]
fn the_advice_for_a_file_that_does_not_open_names_a_copy_that_does() {
    let folder = Folder::new("advice");
    let db = folder.open();
    save(&db, 0, 3000);
    db.clear_all_history().unwrap();
    next_second();
    save(&db, 0, 3001);
    db.clear_all_history().unwrap();
    drop(db);
    let db = folder.open();
    let copies = db.list_safety_copies();
    drop(db);
    damage(&copy_file(&folder, &copies[0]));
    std::fs::write(
        folder.file(),
        "this was a history once, before the disk failed",
    )
    .unwrap();
    let error = Db::open(&folder.file()).err().unwrap().to_string();
    assert!(error.contains("is damaged"), "{error}");
    assert!(error.contains(&copies[1].id), "{error}");
    assert!(!error.contains(&copies[0].id), "{error}");
}

#[test]
fn a_file_that_is_in_use_is_not_called_damaged() {
    let folder = Folder::new("in-use");
    old_file(&folder, 5, &old_rows());
    let other = Connection::open(folder.file()).unwrap();
    other
        .execute_batch("PRAGMA locking_mode = EXCLUSIVE; BEGIN EXCLUSIVE;")
        .unwrap();
    let error = Db::open(&folder.file()).err().unwrap().to_string();
    assert!(error.contains("Another program is using"), "{error}");
}

#[test]
fn what_a_run_that_was_cut_short_left_behind_is_in_nobodys_way() {
    let folder = Folder::new("leftover");
    let db = folder.open();
    for count in [5000, 3000] {
        save(&db, 0, count);
        db.clear_all_history().unwrap();
    }
    let backups = folder.0.join("backups");
    let copies = db.list_safety_copies();
    let (copy, other) = (&copies[0], &copies[1]);
    // A restore of the other copy that ended while it changed its working copy. The journal would write pages of that
    // one into this one.
    let working = backups.join("restoring.part");
    std::fs::copy(copy_file(&folder, other), &working).unwrap();
    let conn = Connection::open(&working).unwrap();
    conn.execute_batch("PRAGMA cache_size = 1; BEGIN; UPDATE pulls SET count = 2;")
        .unwrap();
    let journal = std::fs::read(backups.join("restoring.part-journal")).unwrap();
    assert!(journal.len() > 100_000, "{}", journal.len());
    drop(conn);
    let _ = std::fs::remove_file(&working);
    std::fs::write(backups.join("restoring.part-journal"), &journal).unwrap();
    db.restore_safety_copy(&copy.id).unwrap();
    assert_eq!(ids(&db, "hk4e", "1").len(), 3000);
    drop(db);
    // Half a copy, and a file of the person's own.
    for name in [
        "wishtory-20260101T000000Z-clear.part",
        "wishtory-20260101T000000Z-clear.part-journal",
        "restoring.part-journal",
        "my notes.part",
    ] {
        std::fs::write(backups.join(name), "x").unwrap();
    }
    let db = folder.open();
    let mut left: Vec<String> = std::fs::read_dir(&backups)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().into_string().unwrap())
        .collect();
    left.sort();
    assert_eq!(left[0], "my notes.part");
    let mut kept = [other, copy].map(|copy| format!("{}.db", copy.id));
    kept.sort();
    assert_eq!(left[1..], kept);
    assert_eq!(ids(&db, "hk4e", "1").len(), 3000);
}
