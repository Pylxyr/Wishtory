//! What happens while something else is still running.

use super::*;
use std::{sync::atomic::AtomicBool, thread};

fn text_of(db: &Db) -> String {
    let pulls = db.pulls_for("hk4e", "1").unwrap();
    format!("{pulls:?} {:?}", db.sync_marks(Game::Hk4e, "1").unwrap())
}

#[test]
fn a_download_is_not_saved_when_its_history_was_taken_away_meanwhile() {
    // It read back to the newest saved pull and no further. Without that pull it would leave a gap, and its mark would
    // tell every later refresh that nothing is missing.
    type Removal = fn(&Db);
    let removals: [(&str, bool, Removal); 4] = [
        ("cleared", false, |db| {
            db.clear_all_history().unwrap();
        }),
        ("deleted", false, |db| {
            db.delete_account(Game::Hk4e, "1").unwrap();
        }),
        ("brought back", false, |db| {
            let older = db.list_safety_copies().pop().unwrap();
            db.restore_safety_copy(&older.id).unwrap();
        }),
        ("another deleted", true, |db| {
            db.delete_account(Game::Hk4e, "2").unwrap();
        }),
    ];
    for (what, is_saved, remove) in removals {
        let folder = Folder::new("overtaken");
        let db = folder.open();
        for uid in ["1", "2", "3"] {
            db.merge("hk4e", uid, 8, &[pull("10", "Jean")]).unwrap();
        }
        db.delete_account(Game::Hk4e, "3").unwrap(); // makes a safety copy
        db.merge(
            "hk4e",
            "1",
            8,
            &[stamped("11", "Diluc", "2024-01-02 00:00:00")],
        )
        .unwrap();

        let marks = SyncMarks::from([("301".to_owned(), "12".to_owned())]);
        let [account] = file("1", 8, vec![stamped("12", "Mona", "2024-01-03 00:00:00")]);
        let download = Download::of(&db, account, &marks);
        remove(&db);
        let before = text_of(&db);
        let saved = db.save_download(&download);
        if is_saved {
            assert_eq!(saved.unwrap().added, ["12"], "{what}");
            assert_eq!(db.sync_marks(Game::Hk4e, "1").unwrap(), marks, "{what}");
        } else {
            assert!(
                matches!(saved, Err(AppError::Cancelled)),
                "{what}: {saved:?}"
            );
            assert_eq!(text_of(&db), before, "{what}");
        }
    }
}

#[test]
fn a_history_read_while_a_copy_is_brought_back_is_not_taken_for_the_new_one() {
    let folder = Folder::new("read-meanwhile");
    let db = folder.open();
    let pulls: Vec<Pull> = (1..=3_000)
        .map(|n| {
            stamped(
                &n.to_string(),
                "Slingshot",
                &clock::format(1_700_000_000 + n),
            )
        })
        .collect();
    let copy = || {
        db.merge("hk4e", "2", 8, &pulls[..1]).unwrap();
        db.delete_account(Game::Hk4e, "2").unwrap();
        db.list_safety_copies().remove(0).id
    };
    db.merge("hk4e", "1", 8, &pulls).unwrap();
    let base = copy();
    // Two histories that went on from the same one, so that the number of the account and of its changes are the same.
    let copies = ["Cool Steel", "Raven Bow"].map(|last| {
        db.restore_safety_copy(&base).unwrap();
        let last = stamped("3001", last, &clock::format(1_700_003_001));
        db.merge("hk4e", "1", 8, &[last]).unwrap();
        copy()
    });

    let read = || {
        let account = db.load(Game::Hk4e, "1").unwrap().unwrap();
        let last = account.pulls.last().unwrap().item;
        (account.stamp, account.items[last].name.clone())
    };
    for round in 0..10 {
        let is_done = AtomicBool::new(false);
        let while_it_ran = thread::scope(|scope| {
            let reads = scope.spawn(|| {
                let mut reads = Vec::new();
                while !is_done.load(Ordering::Acquire) {
                    reads.push(read());
                }
                reads
            });
            let restored = db.restore_safety_copy(&copies[round % 2]);
            is_done.store(true, Ordering::Release);
            restored.unwrap();
            reads.join().unwrap()
        });
        let (stamp, last) = read();
        for (then, name) in while_it_ran {
            assert!(
                then != stamp || name == last,
                "round {round}: what was worked out from the old history would stay"
            );
        }
    }
}

#[test]
fn a_pull_that_comes_in_while_the_catalog_changes_is_known_afterwards() {
    let new = [pull("11", "Brand New")];
    let refresh = |db: &Db| {
        db.merge("hk4e", "1", 8, &new).unwrap();
    };
    let import = |db: &Db| {
        db.merge_many(&file("1", 8, new.to_vec())).unwrap();
    };
    let restore = |db: &Db| {
        let copy = db.list_safety_copies().remove(0);
        db.restore_safety_copy(&copy.id).unwrap();
    };
    let ways: [&(dyn Fn(&Db) + Sync); 3] = [&refresh, &import, &restore];
    for round in 0..12 {
        let folder = Folder::new("catalog-meanwhile");
        let db = folder.open();
        refresh(&db);
        db.clear_all_history().unwrap();
        // Both wait for the end of another write, and either may be the first after it.
        let writer = db.conn();
        thread::scope(|scope| {
            let save = || ways[round % 3](&db);
            let learn = || {
                db.use_catalog(with_a_new_hero(&["Brand New"])).unwrap();
            };
            let pause = || thread::sleep(std::time::Duration::from_millis(20));
            if round % 2 == 0 {
                scope.spawn(learn);
                pause();
                scope.spawn(save);
            } else {
                scope.spawn(save);
                pause();
                scope.spawn(learn);
            }
            pause();
            drop(writer);
        });
        let saved = db.pulls_for("hk4e", "1").unwrap();
        assert_eq!(saved[0].item_id, "10009999", "round {round}");
    }
}

#[test]
fn a_file_read_before_the_game_named_its_clock_is_moved_to_it() {
    // The file was read when the account was on Asia's clock or not saved at all, and is saved after a refresh.
    let folder = Folder::new("clock-meanwhile");
    let db = folder.open();
    let on_the_servers = "2024-01-01 00:00:00";
    let read_before = FileAccount {
        is_ours: true,
        is_in_order: true,
        worked_out: HashSet::new(),
        whole_ids: HashSet::new(),
        account: AccountPulls {
            game: Game::Hk4e,
            uid: "1".into(),
            tz: 8,
            pulls: vec![
                stamped("", "Jean", "2024-01-01 13:00:00"),
                stamped("", "Diluc", "2024-01-01 14:00:00"),
            ],
        },
        coverage: vec![Stretch {
            wish_type: "301".into(),
            from: clock::parse("2024-01-01 13:00:00").unwrap(),
            to: clock::parse("2024-01-01 15:00:00").unwrap(),
        }],
        answers: Vec::new(),
        shows_the_servers_clock: false,
        maybe_twice: HashSet::new(),
        proven: HashSet::new(),
        known_channels: HashSet::new(),
    };
    db.merge("hk4e", "1", -5, &[stamped("10", "Jean", on_the_servers)])
        .unwrap();
    for added in [1, 0] {
        let saved = db
            .save_file(std::slice::from_ref(&read_before), &[])
            .unwrap()
            .accounts;
        assert_eq!(saved[0].added.len(), added);
    }
    let times: Vec<String> = db
        .pulls_for("hk4e", "1")
        .unwrap()
        .into_iter()
        .map(|p| p.time)
        .collect();
    assert_eq!(times, [on_the_servers, "2024-01-01 01:00:00"]);
    let covered = db.coverage(Game::Hk4e, "1").unwrap();
    assert_eq!(covered[0].from, clock::parse(on_the_servers).unwrap());
}

#[test]
fn ids_that_do_not_begin_with_the_hour_of_the_server_move_nothing() {
    // A server whose ids begin 13 hours before the pull, as if its clock were the one of China. The times are right,
    // and only what the file says about them is wrong.
    let folder = Folder::new("ids-of-another-form");
    let db = folder.open();
    let time = "2024-01-05 03:04:05";
    let older = "2023-05-05 03:04:05";
    db.merge_many(&file(
        "600000001",
        8,
        vec![
            stamped("1683226800000000101", "Slingshot", older),
            stamped("1704394800000000102", "Raven Bow", time),
        ],
    ))
    .unwrap();
    let there = stamped("1704394800000000102", "Raven Bow", time);
    db.merge("hk4e", "600000001", -5, &[there]).unwrap();
    assert_eq!(zone(&db, "600000001"), -5);
    let pulls = db.pulls_for("hk4e", "600000001").unwrap();
    let times: Vec<&str> = pulls.iter().map(|p| p.time.as_str()).collect();
    assert_eq!(times, [older, time]);
}
