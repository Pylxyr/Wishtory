//! A history that does not open: a safety copy takes its place in one step, and wherever that stops, one whole file is
//! there at the next start and the damaged one is kept.

use super::{
    safety_copies::{copy_file, damage, next_second, save},
    *,
};
use crate::db::way_back::{decide, finish, go_back, keep_the_old, newest_copy, write_new};

/// The files of a history that was open when the power failed, the last change still in its log, and damaged so that it
/// does not open. Its newest safety copy has 3000 pulls and no nickname.
fn that_does_not_open(name: &str) -> Folder {
    let folder = Folder::new(name);
    let db = folder.open();
    save(&db, 0, 3000);
    db.clear_all_history().unwrap();
    save(&db, 5000, 200);
    db.write_back().unwrap();
    db.set_nickname(Game::Hk4e, "1", "from the log").unwrap();
    let log = std::fs::read(log_of(&folder)).unwrap();
    assert!(log.len() > 4096, "{}", log.len());
    drop(db);
    std::fs::write(folder.file(), "a history until the disk failed").unwrap();
    std::fs::write(log_of(&folder), log).unwrap();
    folder
}

fn log_of(folder: &Folder) -> PathBuf {
    folder.0.join("wishtory.db-wal")
}

fn files_in(folder: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder).unwrap().flatten();
    entries.map(|entry| entry.path()).collect()
}

/// The damaged history and its log, as they were kept.
fn kept(folder: &Folder) -> Vec<(Vec<u8>, Vec<u8>)> {
    let is_kept = |path: &PathBuf| {
        let name = path.file_name().unwrap().to_string_lossy();
        name.starts_with("damaged-") && name.ends_with(".db")
    };
    let all = files_in(&folder.0.join("backups"));
    all.iter()
        .filter(|path| is_kept(path))
        .map(|path| {
            let log = path.with_extension("db-wal");
            (std::fs::read(path).unwrap(), std::fs::read(log).unwrap())
        })
        .collect()
}

fn the_two(folder: &Folder) -> (Vec<u8>, Vec<u8>) {
    let read = |path: PathBuf| std::fs::read(path).unwrap();
    (read(folder.file()), read(log_of(folder)))
}

/// It opens with everything the copy has and nothing of the damaged one, and takes new pulls.
fn is_the_copy(folder: &Folder, damaged: &(Vec<u8>, Vec<u8>)) {
    let db = folder.open();
    assert_eq!(ids(&db, "hk4e", "1").len(), 3000);
    assert_eq!(db.list_accounts().unwrap()[0].nickname, "");
    save(&db, 3000, 1);
    drop(db);
    assert_eq!(ids(&folder.open(), "hk4e", "1").len(), 3001);
    assert!(kept(folder).contains(damaged));
    let left = files_in(&folder.0);
    assert!(
        !left
            .iter()
            .any(|path| path.to_string_lossy().contains(".new")),
        "{left:?}"
    );
}

#[test]
fn a_history_that_does_not_open_is_replaced_by_the_newest_copy_in_one_press() {
    let folder = that_does_not_open("back");
    let damaged = the_two(&folder);
    let error = Db::open(&folder.file()).err().unwrap().to_string();
    assert!(error.contains("is damaged"), "{error}");
    let copy = newest_copy(&folder.file()).unwrap();
    assert_eq!((copy.pulls, copy.reason), (Some(3000), SafetyReason::Clear));
    go_back(&folder.file(), &copy.id).unwrap();
    is_the_copy(&folder, &damaged);
    // The copy itself is still among the others, and there is no way back from a history that opens.
    let db = folder.open();
    assert!(
        db.list_safety_copies()
            .iter()
            .any(|other| other.id == copy.id)
    );
    drop(db);
    assert!(newest_copy(&folder.file()).is_none());
}

#[test]
fn wherever_the_way_back_stops_one_whole_file_is_left_and_the_damaged_one_is_kept() {
    type Moment = (&'static str, bool, fn(&Path, &str));
    // What has happened by then, and whether the copy is the history from that moment on.
    let moments: [Moment; 7] = [
        ("half-written", false, |history, _| {
            let part = history.with_file_name("wishtory.db.new.part");
            std::fs::write(part, "SQLite format 3").unwrap();
        }),
        ("written", false, |history, id| {
            write_new(history, id).unwrap();
        }),
        ("half-kept", false, |history, id| {
            write_new(history, id).unwrap();
            let part = history
                .with_file_name("backups")
                .join("damaged-20260101T000000Z.db.part");
            std::fs::write(part, "a hist").unwrap();
        }),
        ("kept", false, |history, id| {
            write_new(history, id).unwrap();
            keep_the_old(history).unwrap();
        }),
        ("decided", true, |history, id| {
            write_new(history, id).unwrap();
            keep_the_old(history).unwrap();
            decide(history).unwrap();
        }),
        ("log-gone", true, |history, id| {
            write_new(history, id).unwrap();
            keep_the_old(history).unwrap();
            decide(history).unwrap();
            std::fs::remove_file(history.with_file_name("wishtory.db-wal")).unwrap();
        }),
        ("finished", true, |history, id| {
            write_new(history, id).unwrap();
            keep_the_old(history).unwrap();
            decide(history).unwrap();
            finish(history).unwrap();
        }),
    ];
    for (name, is_done, until_then) in moments {
        let folder = that_does_not_open(&format!("back-{name}"));
        let damaged = the_two(&folder);
        let copy = newest_copy(&folder.file()).unwrap();
        until_then(&folder.file(), &copy.id);
        if !is_done {
            // Nothing of the damaged history is touched, and the same way is open at the next start.
            assert_eq!(the_two(&folder), damaged, "{name}");
            let error = Db::open(&folder.file()).err().unwrap().to_string();
            assert!(error.contains("is damaged"), "{name}: {error}");
            let again = newest_copy(&folder.file()).unwrap();
            assert_eq!(again.id, copy.id, "{name}");
            go_back(&folder.file(), &again.id).unwrap();
        }
        is_the_copy(&folder, &damaged);
        let parts = files_in(&folder.0.join("backups"));
        assert!(
            !parts
                .iter()
                .any(|path| path.extension().is_some_and(|e| e == "part")),
            "{name}: {parts:?}"
        );
    }
}

#[test]
fn a_press_after_the_choice_was_made_finishes_it() {
    let folder = that_does_not_open("back-twice");
    let damaged = the_two(&folder);
    let copy = newest_copy(&folder.file()).unwrap();
    write_new(&folder.file(), &copy.id).unwrap();
    keep_the_old(&folder.file()).unwrap();
    decide(&folder.file()).unwrap();
    go_back(&folder.file(), &copy.id).unwrap();
    is_the_copy(&folder, &damaged);
    assert_eq!(kept(&folder).len(), 1);
}

#[test]
fn only_a_whole_copy_that_holds_pulls_and_can_be_read_is_offered() {
    let folder = that_does_not_open("back-which");
    let backups = folder.0.join("backups");
    let good = newest_copy(&folder.file()).unwrap();
    let with = |id: &str, change: fn(&Path)| {
        let path = backups.join(format!("{id}.db"));
        std::fs::copy(copy_file(&folder, &good), &path).unwrap();
        change(&path);
    };
    with("wishtory-20990101T000000Z-import", |path| {
        Connection::open(path)
            .unwrap()
            .execute_batch("DELETE FROM pulls;")
            .unwrap();
    });
    with("wishtory-20990102T000000Z-clear", damage);
    with("wishtory-20990103T000000Z-upgrade", |path| {
        Connection::open(path)
            .unwrap()
            .execute_batch("PRAGMA user_version = 99;")
            .unwrap();
    });
    assert_eq!(newest_copy(&folder.file()).unwrap().id, good.id);
    // Nor does one get there by its name.
    let damaged = the_two(&folder);
    for id in [
        "wishtory-20990102T000000Z-clear",
        "wishtory-20990103T000000Z-upgrade",
        "../wishtory",
    ] {
        go_back(&folder.file(), id).unwrap_err();
        assert_eq!(the_two(&folder), damaged, "{id}");
        assert!(kept(&folder).is_empty(), "{id}");
    }
}

#[test]
fn a_history_that_can_be_read_is_never_replaced() {
    let folder = Folder::new("back-sound");
    let db = folder.open();
    save(&db, 0, 10);
    db.clear_all_history().unwrap();
    next_second();
    save(&db, 0, 20);
    let copy = db.list_safety_copies().remove(0);
    // Not while it is open either.
    for _ in 0..2 {
        let error = go_back(&folder.file(), &copy.id).unwrap_err().to_string();
        assert!(error.contains("nothing was changed"), "{error}");
    }
    drop(db);
    go_back(&folder.file(), &copy.id).unwrap_err();
    assert_eq!(ids(&folder.open(), "hk4e", "1").len(), 20);
}

#[test]
fn recovery_skips_unusable_legacy_copies_and_rechecks_the_choice() {
    let folder = Folder::new("back-legacy");
    let path = folder.file();
    let db = folder.open();
    save(&db, 0, 2);
    let good = db.create_safety_copy().unwrap();
    let backups = db.safety_folder().unwrap();
    drop(db);
    let broken = b"history damaged on disk";
    std::fs::write(&path, broken).unwrap();
    let old = |id: &str, tables: &str| {
        let copy = Connection::open(safety::file(&backups, id)).unwrap();
        copy.execute_batch("PRAGMA user_version = 5;").unwrap();
        copy.execute_batch(tables).unwrap();
    };
    let incomplete = "wishtory-20990103T000000Z-upgrade";
    old(
        incomplete,
        "CREATE TABLE pulls(id, game, uid);
         INSERT INTO pulls VALUES('1', 'hk4e', '600000001');",
    );
    // The required fields exist but the upgrade cannot create its own index.
    let collision = "wishtory-20990102T000000Z-upgrade";
    let lean = "CREATE TABLE pulls(id, game, uid, gacha_type, rank_type, time);
                INSERT INTO pulls VALUES('1', 'hk4e', '600000001', '301', 5, '2024-01-05 03:04:05');";
    old(
        collision,
        &format!("{lean} CREATE INDEX pulls_by_id ON pulls (id);"),
    );
    assert_eq!(newest_copy(&path).unwrap().id, good.id);
    for id in [incomplete, collision] {
        assert!(go_back(&path, id).is_err(), "{id}");
        assert_eq!(std::fs::read(&path).unwrap(), broken);
    }
    let legacy = "wishtory-20990101T000000Z-upgrade";
    old(legacy, lean);
    let chosen = newest_copy(&path).unwrap();
    assert_eq!(chosen.id, legacy);
    go_back(&path, &chosen.id).unwrap();
    let db = folder.open();
    assert_eq!(db.pulls_for("hk4e", "600000001").unwrap().len(), 1);
    assert_eq!(
        schema::version(&Connection::open(safety::file(&backups, legacy)).unwrap()).unwrap(),
        5
    );
    db.restore_safety_copy(&good.id).unwrap();
    assert_eq!(ids(&db, "hk4e", "1").len(), 2);
}

#[test]
fn recovery_skips_invalid_saved_values() {
    let folder = Folder::new("back-values");
    let db = folder.open();
    save(&db, 0, 2);
    let good = db.create_safety_copy().unwrap();
    let wrong = db.create_safety_copy().unwrap();
    Connection::open(copy_file(&folder, &wrong))
        .unwrap()
        .execute_batch("UPDATE accounts SET timezone = 9000000000")
        .unwrap();
    drop(db);
    let broken = b"damaged";
    std::fs::write(folder.file(), broken).unwrap();
    assert_eq!(newest_copy(&folder.file()).unwrap().id, good.id);
    go_back(&folder.file(), &wrong.id).unwrap_err();
    assert_eq!(std::fs::read(folder.file()).unwrap(), broken);
    go_back(&folder.file(), &good.id).unwrap();
    assert_eq!(ids(&folder.open(), "hk4e", "1").len(), 2);
}

#[test]
fn interrupted_recovery_rechecks_the_staged_rows_before_replacing_the_history() {
    let folder = that_does_not_open("back-staged");
    let path = folder.file();
    let broken = the_two(&folder);
    let copy = newest_copy(&path).unwrap();
    write_new(&path, &copy.id).unwrap();
    keep_the_old(&path).unwrap();
    decide(&path).unwrap();
    Connection::open(folder.0.join("wishtory.db.new"))
        .unwrap()
        .execute_batch("UPDATE pulls SET count = -2")
        .unwrap();
    assert!(Db::open(&path).is_err());
    assert_eq!(the_two(&folder), broken);
    let again = newest_copy(&path).unwrap();
    go_back(&path, &again.id).unwrap();
    is_the_copy(&folder, &broken);
}
