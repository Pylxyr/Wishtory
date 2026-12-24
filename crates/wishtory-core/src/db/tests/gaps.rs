//! From the sources of a history to what the app says about its counters: where pulls may be missing, nothing is
//! stated as certain.

use super::*;
use crate::{
    analysis::{Analysis, GameData, PoolRun},
    catalog::BannerSet,
    models::Pool,
    rules::RuleSet,
};

const UID: &str = "800000009";

fn day(day: &str) -> i64 {
    clock::parse(&format!("{day} 12:00:00")).unwrap()
}

/// `count` pulls on one wish from a moment on, one a minute: 3★ with a 4★ on every tenth, and a 5★ for each number in
/// `fives`, lost to Jean.
fn pulls(wish: &str, from: i64, count: usize, fives: &[usize]) -> Vec<Pull> {
    let mut four = 0;
    (1..=count)
        .map(|n| {
            four += 1;
            let (name, rank) = if fives.contains(&n) {
                ("Jean", 5)
            } else if four >= 10 {
                four = 0;
                ("Amber", 4)
            } else {
                ("Cool Steel", 3)
            };
            let at = from + 60 * i64::try_from(n).unwrap();
            let utc = at - 8 * 3_600;
            let mut pull = stamped(&format!("{utc}{n:09}"), name, &clock::format(at));
            (pull.uid, pull.gacha_type, pull.rank_type) = (UID.into(), wish.into(), rank);
            pull
        })
        .collect()
}

fn save_file(db: &Db, pulls: Vec<Pull>) {
    db.merge_many(&file(UID, 8, pulls)).unwrap();
}

/// A refresh that read every wish named in `lists` to its end: those with pulls, and those without.
fn refresh(db: &Db, now: i64, pulls: Vec<Pull>, lists: &[&str]) {
    let mut marks = SyncMarks::new();
    for pull in &pulls {
        marks.insert(pull.gacha_type.clone(), pull.id.clone());
    }
    let empty = lists.iter().filter(|list| !marks.contains_key(**list));
    let empty = empty.map(ToString::to_string).collect();
    let [account] = file(UID, 8, pulls);
    let download = Download {
        empty,
        read_at: now - 8 * 3_600,
        ..Download::of(db, account, &marks)
    };
    db.save_download(&download).unwrap();
}

const ALL: [&str; 5] = ["301", "302", "200", "500", "100"];

fn run(db: &Db, pool: Pool) -> PoolRun {
    let data = GameData {
        names: &db.names(),
        banners: &BannerSet::bundled(),
        rules: &RuleSet::bundled(),
    };
    let account = db.load(Game::Hk4e, UID).unwrap().unwrap();
    Analysis::new(account, data).run(pool).unwrap().clone()
}

/// The counter, whether it may be higher, and whether the next 5★ is the featured one.
fn state(db: &Db, pool: Pool) -> (u32, bool, Option<bool>) {
    let run = run(db, pool);
    (run.pity, run.at_least, run.guaranteed)
}

#[test]
fn a_counter_does_not_run_across_the_time_between_two_sources() {
    let folder = Folder::new("between");
    let db = folder.open();
    // A lost 5★ and 30 pulls in a file that ends in January 2025.
    let early = pulls("301", day("2025-01-10"), 40, &[5]);
    save_file(&db, early.clone());
    assert_eq!(state(&db, Pool::Character), (35, false, Some(true)));
    // The game does not go back that far any more. What it has begins in March 2026.
    let late = pulls("301", day("2026-03-10"), 20, &[]);
    refresh(&db, day("2026-04-01"), late.clone(), &ALL);
    assert_eq!(state(&db, Pool::Character), (20, true, None));
    assert!(run(&db, Pool::Character).incomplete);
    // Another tool has the time between, and a 5★ in it.
    let mut between = early[35..].to_vec();
    between.extend(pulls("301", day("2025-07-10"), 60, &[45]));
    between.extend(late[..5].to_vec());
    save_file(&db, between);
    assert_eq!(state(&db, Pool::Character), (35, false, Some(true)));
    assert!(!run(&db, Pool::Character).incomplete);
    assert_eq!(run(&db, Pool::Character).fives[1].pity, 80);
}

#[test]
fn two_refreshes_further_apart_than_the_server_remembers_leave_a_gap() {
    let folder = Folder::new("two-refreshes");
    let db = folder.open();
    refresh(
        &db,
        day("2025-01-20"),
        pulls("301", day("2025-01-10"), 40, &[5]),
        &ALL,
    );
    refresh(
        &db,
        day("2026-06-20"),
        pulls("301", day("2026-06-10"), 20, &[]),
        &ALL,
    );
    assert_eq!(state(&db, Pool::Character), (20, true, None));
    // Within half a year nothing can be lost between them.
    refresh(
        &db,
        day("2026-10-20"),
        pulls("301", day("2026-10-10"), 20, &[]),
        &ALL,
    );
    assert_eq!(state(&db, Pool::Character), (40, true, None));
}

#[test]
fn a_gap_counts_when_the_game_has_nothing_after_it() {
    // A year without a refresh, and since then only pulls of another wish.
    let folder = Folder::new("nothing-after");
    let db = folder.open();
    let early = pulls("301", day("2025-01-10"), 40, &[5]);
    refresh(&db, day("2025-01-20"), early, &ALL);
    assert_eq!(state(&db, Pool::Character), (35, false, Some(true)));
    let late = pulls("200", day("2026-06-10"), 3, &[]);
    refresh(&db, day("2026-06-20"), late, &ALL);
    assert_eq!(state(&db, Pool::Character), (0, true, None));
    assert!(run(&db, Pool::Character).incomplete);
}

#[test]
fn a_wish_that_was_not_read_is_not_called_empty() {
    // A new account: its first pulls are here, so whatever was read completely is known from the start.
    let first = pulls("100", day("2026-05-01"), 10, &[]);
    let folder = Folder::new("unread");
    let db = folder.open();
    refresh(&db, day("2026-06-20"), first.clone(), &ALL);
    assert_eq!(state(&db, Pool::Weapon), (0, false, Some(false)));

    // The weapon wish could not be read this time, and there may be a lost 5★ on it.
    let folder = Folder::new("unread-2");
    let db = folder.open();
    refresh(
        &db,
        day("2026-06-20"),
        first.clone(),
        &["301", "200", "500", "100"],
    );
    assert_eq!(state(&db, Pool::Weapon), (0, true, None));
    assert_eq!(state(&db, Pool::Character), (0, false, Some(false)));
    refresh(&db, day("2026-06-21"), first, &ALL);
    assert_eq!(state(&db, Pool::Weapon), (0, false, Some(false)));
}

#[test]
fn a_record_nobody_can_read_leaves_a_gap_in_its_own_place_only() {
    let folder = Folder::new("unreadable");
    let db = folder.open();
    let mut listed = pulls("301", day("2026-05-01"), 60, &[5, 45]);
    let whole = listed.clone();
    let unread = listed.remove(19);
    let download = |pulls: Vec<Pull>, gaps: Vec<(String, i64)>| {
        let mut marks = SyncMarks::new();
        if gaps.is_empty() {
            marks.insert("301".into(), whole[59].id.clone());
        }
        let [account] = file(UID, 8, pulls);
        let download = Download {
            read_at: day("2026-05-02"),
            gaps,
            ..Download::of(&db, account, &marks)
        };
        db.save_download(&download).unwrap();
    };
    let moment = clock::parse(&unread.time).unwrap();
    download(listed, vec![("301".into(), moment)]);
    let runs = run(&db, Pool::Character);
    // There may have been a 5★ in the gap, so the second one took at least the 25 pulls since, not 39 or 40.
    assert_eq!((runs.fives[1].pity, runs.fives[1].whole), (25, false));
    assert!(runs.incomplete);
    // What comes after the next 5★ is as certain as ever.
    assert_eq!(state(&db, Pool::Character), (15, false, Some(true)));
    // The next refresh can read it.
    download(whole.clone(), Vec::new());
    assert_eq!(run(&db, Pool::Character).fives[1].pity, 40);
    assert!(!run(&db, Pool::Character).incomplete);
}

#[test]
fn a_wish_without_a_pull_is_only_empty_while_no_time_is_missing() {
    let folder = Folder::new("between-wishes");
    let db = folder.open();
    // A file with two wishes has them all, so there was nothing on the weapon wish.
    let mut early = pulls("100", day("2026-01-10"), 10, &[]);
    early.extend(pulls("301", day("2026-01-11"), 10, &[]));
    save_file(&db, early);
    assert_eq!(state(&db, Pool::Weapon), (0, false, Some(false)));
    // One that begins a month later cannot know what happened in between.
    let mut late = pulls("200", day("2026-02-20"), 10, &[]);
    late.extend(pulls("301", day("2026-02-21"), 10, &[]));
    save_file(&db, late);
    assert_eq!(state(&db, Pool::Weapon), (0, true, None));

    // A file with a single wish says nothing about the others.
    let folder = Folder::new("single-wish");
    let db = folder.open();
    save_file(&db, pulls("100", day("2026-01-10"), 10, &[]));
    assert_eq!(state(&db, Pool::Weapon), (0, true, None));
}
