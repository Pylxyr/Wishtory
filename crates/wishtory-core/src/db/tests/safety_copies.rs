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

pub fn save(db: &Db, from: usize, count: usize) {
    db.merge("hk4e", "1", 8, &pulls(from, count)).unwrap();
}

fn held(db: &Db) -> Vec<Option<u32>> {
    db.list_safety_copies().iter().map(|c| c.pulls).collect()
}

/// The copies get their order from the second they were made in.
pub fn next_second() {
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

/// `count` pulls from a file, which is its own kind of copy.
fn import(db: &Db, from: usize, count: usize) -> Option<String> {
    let account = AccountPulls {
        game: Game::Hk4e,
        uid: "1".into(),
        tz: 8,
        pulls: pulls(from, count),
    };
    db.save_file(vec![FileAccount::of(account)], &[])
        .unwrap()
        .safety_copy_id
}

fn count(db: &Db) -> i64 {
    let accounts = db.list_accounts().unwrap();
    accounts.iter().map(|account| account.pull_count).sum()
}

#[test]
fn manual_copies_leave_every_row_copy_and_undo_in_place() {
    let folder = Folder::new("manual");
    let db = folder.open();
    assert!(db.create_safety_copy().is_err());
    // The oldest copy no longer has a reserved place, but is the only one with this pull.
    for n in 0..6 {
        save(&db, n, 1);
        db.clear_all_history().unwrap();
    }
    save(&db, 10, 1);
    db.set_nickname(Game::Hk4e, "1", "First").unwrap();
    db.merge("hkrpg", "2", -5, &pulls(8, 2)).unwrap();
    db.set_nickname(Game::Hkrpg, "2", "Second").unwrap();
    let id = import(&db, 0, 1).unwrap();
    let undo = db.last_import().unwrap();
    let before = foreign::everything(&db);
    let earlier = db.list_safety_copies();
    assert_eq!(earlier.len(), 7);
    let first = db.create_safety_copy().unwrap();
    let second = db.create_safety_copy().unwrap();
    assert_ne!(first.id, second.id);
    assert_eq!((first.reason, first.pulls), (SafetyReason::Manual, Some(4)));
    assert_eq!(
        first.size,
        copy_file(&folder, &first).metadata().unwrap().len()
    );
    assert!(first.size > 0);
    let now = db.list_safety_copies();
    assert_eq!(now.len(), earlier.len() + 2);
    for old in earlier {
        assert!(now.iter().any(|c| c.id == old.id));
    }
    assert_eq!(foreign::everything(&db), before);
    drop(db);
    let db = folder.open();
    assert_eq!(db.last_import(), Some(undo));
    db.undo_import(&id).unwrap();
    assert_eq!(count(&db), 3);
    for n in 20..28 {
        import(&db, n, 1).unwrap();
    }
    for saved in [first, second] {
        let listed = db.list_safety_copies();
        let copy = listed.iter().find(|c| c.id == saved.id).unwrap();
        assert_eq!((copy.reason, copy.pulls), (SafetyReason::Manual, Some(4)));
        db.restore_safety_copy(&copy.id).unwrap();
        let accounts = db.list_accounts().unwrap();
        assert_eq!(accounts.len(), 2);
        assert_eq!(
            (accounts[0].nickname.as_str(), accounts[0].pull_count),
            ("First", 2)
        );
        assert_eq!(
            (accounts[1].nickname.as_str(), accounts[1].pull_count),
            ("Second", 2)
        );
    }
}

#[test]
#[cfg(windows)]
fn a_manual_copy_leaves_a_colliding_work_file_alone() {
    let folder = Folder::new("manual-collision");
    let db = folder.open();
    save(&db, 0, 1);
    let backups = folder.0.join("backups");
    std::fs::create_dir(&backups).unwrap();
    // Windows opens the same file with either spelling. Cover the next seconds as well
    // so a tick during the test does not take the collision away.
    let now = clock::utc_now();
    let files = (now..now + 10)
        .map(|second| {
            let stamp = clock::format(second)
                .replace(['-', ':'], "")
                .replace(' ', "T");
            backups.join(format!("Wishtory-{stamp}Z-manual.part"))
        })
        .collect::<Vec<_>>();
    for file in &files {
        std::fs::write(file, "kept").unwrap();
    }
    db.create_safety_copy().unwrap();
    for file in files {
        assert_eq!(std::fs::read_to_string(file).unwrap(), "kept");
    }
}

#[test]
fn a_manual_copy_that_would_fail_restore_is_never_offered() {
    let folder = Folder::new("manual-invalid");
    let db = folder.open();
    let undo = import(&db, 0, 3).unwrap();
    db.conn()
        .execute_batch("CREATE TABLE foreign_part (x INTEGER)")
        .unwrap();
    let before = foreign::everything(&db);
    let error = db.create_safety_copy().unwrap_err();
    assert!(error.to_string().contains("could not verify"), "{error}");
    assert_eq!(foreign::everything(&db), before);
    assert_eq!(db.last_import().unwrap().safety_copy_id, undo);
    assert_eq!(
        std::fs::read_dir(db.safety_folder().unwrap())
            .unwrap()
            .count(),
        1
    );
}

#[test]
fn an_import_can_be_undone_as_long_as_nothing_else_was_saved() {
    let folder = Folder::new("undo");
    let db = folder.open();
    assert_eq!(db.last_import(), None);
    // The very first one, and one after it.
    let first = import(&db, 0, 5).unwrap();
    assert!(db.list_safety_copies().is_empty(), "there was nothing yet");
    let second = import(&db, 5, 3).unwrap();
    let last = db.last_import().unwrap();
    assert_eq!((last.safety_copy_id.as_str(), last.added), (&*second, 3));
    // The same file again brings nothing, so there is nothing to undo about it.
    assert_eq!(import(&db, 5, 3), None);
    assert_eq!(db.last_import(), Some(last));

    // Also after a restart. The one before it can be undone then.
    drop(db);
    let db = folder.open();
    assert!(db.undo_import(&first).is_err());
    db.undo_import(&second).unwrap();
    assert_eq!(count(&db), 5);
    assert_eq!(db.last_import().unwrap().safety_copy_id, first);
    db.undo_import(&first).unwrap();
    assert_eq!((count(&db), db.last_import()), (0, None));
    // And that can be undone as well.
    let all = db.list_safety_copies();
    let all = all.iter().find(|copy| copy.pulls == Some(8)).unwrap();
    db.restore_safety_copy(&all.id).unwrap();
    assert_eq!(count(&db), 8);

    // A pull that came later would go with the import, so the offer ends.
    let third = import(&db, 20, 1).unwrap();
    save(&db, 30, 1);
    assert_eq!(db.last_import(), None);
    let error = db.undo_import(&third).unwrap_err().to_string();
    assert!(error.contains("among the safety copies"), "{error}");
    assert_eq!(count(&db), 10);
}

#[test]
fn nothing_is_imported_when_no_copy_can_be_made_first() {
    let folder = Folder::new("no-room");
    let db = folder.open();
    // A file where the folder of the copies has to be.
    std::fs::write(folder.0.join("backups"), "in the way").unwrap();
    let account = AccountPulls {
        game: Game::Hk4e,
        uid: "1".into(),
        tz: 8,
        pulls: pulls(0, 2),
    };
    let error = db.merge_many(&[account]).unwrap_err().to_string();
    assert!(error.contains("nothing was changed"), "{error}");
    assert_eq!(count(&db), 0);
}

#[test]
fn a_refresh_is_copied_first_only_when_it_changes_a_saved_pull() {
    let folder = Folder::new("refresh-copy");
    let db = folder.open();
    let refresh = |pulls: Vec<Pull>| {
        let account = AccountPulls {
            game: Game::Hk4e,
            uid: "1".into(),
            tz: 8,
            pulls,
        };
        let download = Download::of(&db, account, &SyncMarks::new());
        db.save_download(&download).unwrap().safety_copy_id
    };
    assert_eq!(refresh(pulls(0, 3)), None);
    // New pulls, and one that says more than before.
    let mut again = pulls(0, 5);
    again[0].gacha_id = "101".into();
    assert_eq!(refresh(again), None);
    // The game corrects a pull.
    let mut again = pulls(0, 5);
    again[1].name = "Cool Steel".into();
    let copy = refresh(again).unwrap();
    let copies = db.list_safety_copies();
    let made = copies.iter().find(|made| made.id == copy).unwrap();
    assert_eq!((made.reason, made.pulls), (SafetyReason::Refresh, Some(5)));
    db.restore_safety_copy(&copy).unwrap();
    assert!(
        db.pulls_for("hk4e", "1")
            .unwrap()
            .iter()
            .all(|pull| pull.name == "Slingshot")
    );
}

#[test]
fn pulls_a_new_catalog_joins_are_copied_first() {
    let folder = Folder::new("catalog-copy");
    let db = folder.open();
    let two = [pull("1", "Brand New"), pull("2", "新しい")];
    let of = |pull: &Pull| AccountPulls {
        game: Game::Hk4e,
        uid: "1".into(),
        tz: 8,
        pulls: vec![Pull {
            id: String::new(),
            ..pull.clone()
        }],
    };
    db.merge_many(&[of(&two[0])]).unwrap();
    db.merge_many(&[of(&two[1])]).unwrap();
    assert_eq!(count(&db), 2);
    db.use_catalog(with_a_new_hero(&["Brand New", "新しい"]))
        .unwrap();
    assert_eq!(count(&db), 1);
    let copies = db.list_safety_copies();
    let made = copies.iter().find(|c| c.reason == SafetyReason::Catalog);
    assert_eq!(made.unwrap().pulls, Some(2));
}

#[test]
fn many_imports_push_out_no_copy_that_nothing_else_replaces() {
    let folder = Folder::new("many-imports");
    let db = folder.open();
    save(&db, 0, 9);
    db.clear_all_history().unwrap();
    for at in 0..12 {
        import(&db, 100 + at, 1).unwrap();
    }
    let of = |reason: SafetyReason| -> Vec<u32> {
        let copies = db.list_safety_copies();
        let of = copies.iter().filter(|copy| copy.reason == reason);
        of.filter_map(|copy| copy.pulls).collect()
    };
    // Each has all of the ones before it, so the newest five are enough. The cleared history is another one.
    assert_eq!(of(SafetyReason::Import), [11, 10, 9, 8, 7]);
    assert_eq!(of(SafetyReason::Clear), [9]);
}

#[test]
fn a_history_somebody_replaced_stays_until_a_newer_copy_has_its_pulls() {
    let folder = Folder::new("replaced");
    let db = folder.open();
    save(&db, 0, 1);
    db.clear_all_history().unwrap();
    let copy = db.list_safety_copies()[0].id.clone();
    // Four histories with other pulls, each replaced by the copy. The numbers of pulls say nothing about them.
    for (from, count) in [(100, 3), (200, 9), (300, 5), (400, 5)] {
        db.clear_all_history().unwrap();
        save(&db, from, count);
        db.restore_safety_copy(&copy).unwrap();
    }
    let mut replaced: Vec<Option<u32>> = db
        .list_safety_copies()
        .iter()
        .filter(|copy| copy.reason == SafetyReason::Restore)
        .map(|copy| copy.pulls)
        .collect();
    replaced.sort_unstable();
    assert_eq!(replaced, [3, 5, 5, 9].map(Some));
    // One that has all pulls of the third.
    db.clear_all_history().unwrap();
    save(&db, 300, 6);
    db.restore_safety_copy(&copy).unwrap();
    let left = db.list_safety_copies();
    let left = left.iter().filter(|c| c.reason == SafetyReason::Restore);
    let mut left: Vec<Option<u32>> = left.map(|copy| copy.pulls).collect();
    left.sort_unstable();
    assert_eq!(left, [3, 5, 6, 9].map(Some));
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
pub fn damage(path: &Path) {
    let mut file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
    let size = file.metadata().unwrap().len();
    assert!(size > 100_000, "{size}");
    file.seek(SeekFrom::Start(size / 2 / 4096 * 4096)).unwrap();
    file.write_all(&[0x5A; 8192]).unwrap();
}

pub fn copy_file(folder: &Folder, copy: &SafetyCopy) -> PathBuf {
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
    // Done by hand, a log that stays would be written into the copy.
    assert!(error.contains("wishtory.db-wal"), "{error}");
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

#[test]
fn invalid_saved_values_cannot_replace_a_history() {
    let mut accepted = Vec::new();
    for (number, sql) in [
        "UPDATE pulls SET maybe_twice = 52",
        "UPDATE pulls SET count = -2",
        "UPDATE accounts SET timezone = 9000000000",
        "UPDATE pulls SET source = 123",
        "UPDATE accounts SET nickname = 'X' || char(8238) || 'Y'",
        "UPDATE accounts SET uid = CAST(X'FF' AS TEXT) WHERE id = 1",
        "UPDATE items SET name = 'hidden' || char(0)",
        "UPDATE items SET rank = 256",
        "UPDATE items SET rank_from = 123",
        "UPDATE pulls SET time = '2024-02-30 01:02:03'",
        "UPDATE pulls SET channel_is_known = -1",
        "UPDATE pulls SET is_proven = 3",
        "UPDATE pulls SET wish_type = char(10)",
        "UPDATE answers SET missing = 2",
        "UPDATE coverage SET from_at = 9223372036854775807",
        "UPDATE sync_marks SET complete_to = char(8238)",
        "UPDATE last_steps SET safety_copy_id = '../another'",
    ]
    .iter()
    .enumerate()
    {
        let folder = Folder::new(&format!("copy-values-{number}"));
        let db = folder.open();
        earlier_history(&db);
        let copy = db.create_safety_copy().unwrap();
        Connection::open(copy_file(&folder, &copy))
            .unwrap()
            .execute_batch(sql)
            .unwrap();
        save(&db, 50, 2);
        let before = foreign::everything(&db);
        let listed = db
            .list_safety_copies()
            .into_iter()
            .find(|c| c.id == copy.id);
        match db.restore_safety_copy(&copy.id) {
            Ok(()) => accepted.push(*sql),
            Err(error) => {
                assert_eq!(foreign::everything(&db), before, "{sql}");
                assert!(
                    error.to_string().contains("Nothing was changed"),
                    "{sql}: {error}"
                );
                assert_eq!(listed.unwrap().pulls, None, "{sql}");
            }
        }
    }
    assert!(accepted.is_empty(), "Accepted {accepted:?}");
}

#[test]
fn invalid_saved_values_cannot_be_offered_as_a_manual_copy() {
    let folder = Folder::new("manual-values");
    let db = folder.open();
    save(&db, 0, 2);
    db.conn()
        .execute_batch("UPDATE pulls SET source = 123")
        .unwrap();
    let before = foreign::everything(&db);
    assert!(db.create_safety_copy().is_err());
    assert_eq!(foreign::everything(&db), before);
    assert!(db.list_safety_copies().is_empty());
}

#[test]
fn invalid_saved_values_in_the_last_restored_copy_do_not_cost_the_live_pulls() {
    let folder = Folder::new("restored-values");
    let db = folder.open();
    save(&db, 10, 1);
    let second = db.create_safety_copy().unwrap();
    // This manual copy came from a different PC. No other copy holds its two pulls.
    let other = Folder::new("restored-values-source");
    let source = other.open();
    save(&source, 0, 2);
    let first = source.create_safety_copy().unwrap();
    let incoming = "wishtory-20990101T000000Z-manual";
    let path = safety::file(&db.safety_folder().unwrap(), incoming);
    std::fs::copy(copy_file(&other, &first), &path).unwrap();
    db.restore_safety_copy(incoming).unwrap();
    Connection::open(path)
        .unwrap()
        .execute_batch("UPDATE pulls SET maybe_twice = 52")
        .unwrap();
    db.restore_safety_copy(&second.id).unwrap();
    let copies = db.list_safety_copies();
    let kept = copies
        .iter()
        .find(|copy| copy.reason == SafetyReason::Restore && copy.pulls == Some(2))
        .expect("before replacing these pulls, keep the readable rows");
    db.restore_safety_copy(&kept.id).unwrap();
    assert_eq!(ids(&db, "hk4e", "1"), ["1000000", "1000001"]);
}

#[test]
fn invalid_saved_values_in_a_newer_copy_cannot_retire_the_only_usable_one() {
    let folder = Folder::new("retire-values");
    let db = folder.open();
    // Two copies cover the same two rows. The second is damaged before the first
    // loses its reserved place among the five newest copies made before a clear.
    for _ in 0..2 {
        save(&db, 0, 2);
        db.clear_all_history().unwrap();
    }
    let copies = db.list_safety_copies();
    Connection::open(copy_file(&folder, &copies[0]))
        .unwrap()
        .execute_batch("UPDATE pulls SET source = 123")
        .unwrap();
    for at in 10..14 {
        save(&db, at, 1);
        db.clear_all_history().unwrap();
    }
    db.restore_safety_copy(&copies[1].id).unwrap();
    assert_eq!(ids(&db, "hk4e", "1"), ["1000000", "1000001"]);
}
