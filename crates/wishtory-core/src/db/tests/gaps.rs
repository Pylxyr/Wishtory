//! From the sources of a history to what the app says about its counters: where pulls may be missing, nothing is
//! stated as certain.

use super::*;
use crate::{
    analysis::{Analysis, GameData, Outcome, PoolRun},
    catalog::BannerSet,
    models::Pool,
    rules::RuleSet,
};

pub const UID: &str = "800000009";

pub fn day(day: &str) -> i64 {
    clock::parse(&format!("{day} 12:00:00")).unwrap()
}

/// `count` pulls on one wish from a moment on, one a minute: 3★ with a 4★ on every tenth, and a 5★ for each number in
/// `fives`, lost to Jean.
pub fn pulls(wish: &str, from: i64, count: usize, fives: &[usize]) -> Vec<Pull> {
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

pub fn save_file(db: &Db, pulls: Vec<Pull>) {
    db.merge_many(&file(UID, 8, pulls)).unwrap();
}

/// A refresh that read every wish named in `lists` to its end: those with pulls, and those without.
pub fn refresh(db: &Db, now: i64, pulls: Vec<Pull>, lists: &[&str]) {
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

pub const ALL: [&str; 5] = ["301", "302", "200", "500", "100"];

pub fn run(db: &Db, pool: Pool) -> PoolRun {
    run_of(db, Game::Hk4e, pool)
}

pub fn run_of(db: &Db, game: Game, pool: Pool) -> PoolRun {
    let data = GameData {
        names: &db.names(),
        banners: &BannerSet::bundled(),
        rules: &RuleSet::bundled(),
    };
    let account = db.load(game, UID).unwrap().unwrap();
    Analysis::new(account, data).run(pool).unwrap().clone()
}

/// The counter, whether it may be higher, and whether the next 5★ is the featured one.
pub fn state(db: &Db, pool: Pool) -> (u32, bool, Option<bool>) {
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
    // Another tool has the time between, and a 5★ in it, which was the featured one after the lost one.
    let mut between = early[35..].to_vec();
    let mut june = pulls("301", day("2025-06-10"), 60, &[45]);
    june[44].name = "Raiden Shogun".into();
    between.extend(june);
    between.extend(pulls("200", day("2025-10-10"), 1, &[]));
    between.extend(late[..5].to_vec());
    save_file(&db, between);
    assert_eq!(state(&db, Pool::Character), (35, false, Some(false)));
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

/// A refresh as Star Rail's server answers it: every list was read to its end.
fn star_rail(db: &Db, now: i64, pulls: Vec<Pull>) {
    const LISTS: [&str; 6] = ["11", "12", "21", "22", "1", "2"];
    let mut marks = SyncMarks::new();
    for pull in &pulls {
        marks.insert(pull.gacha_type.clone(), pull.id.clone());
    }
    let empty = LISTS.iter().filter(|list| !marks.contains_key(**list));
    let empty = empty.map(ToString::to_string).collect();
    let download = Download {
        empty,
        read_at: now - 8 * 3_600,
        ..Download::of(db, of_star_rail(pulls), &marks)
    };
    db.save_download(&download).unwrap();
}

fn of_star_rail(pulls: Vec<Pull>) -> AccountPulls {
    AccountPulls {
        game: Game::Hkrpg,
        uid: UID.into(),
        tz: 8,
        pulls,
    }
}

/// Warps of Star Rail, with a 5★ of the loss pool for each number in `fives`.
fn warps(wish: &str, from: i64, count: usize, fives: &[usize]) -> Vec<Pull> {
    let mut warps = pulls(wish, from, count, fives);
    for warp in &mut warps {
        warp.game = "hkrpg".into();
        let (name, kind) = match warp.rank_type {
            5 if wish == "12" => ("Time Waits for No One", "Light Cone"),
            5 => ("Himeko", "Character"),
            4 => ("Arlan", "Character"),
            _ => ("Arrows", "Light Cone"),
        };
        (warp.name, warp.item_type) = (name.into(), kind.into());
    }
    warps
}

fn star_rail_state(db: &Db, pool: Pool) -> (u32, bool, Option<bool>) {
    let run = run_of(db, Game::Hkrpg, pool);
    (run.pity, run.at_least, run.guaranteed)
}

#[test]
fn a_warp_that_is_kept_longer_shows_nothing_about_the_others() {
    // 30 warps after a lost one, then more than a year without a refresh. The collaboration is kept for two years, so one
    // of its warps is still there. What came in October 2025 on the other warps is not.
    let early = warps("11", day("2025-09-10"), 31, &[1]);
    let collab = warps("21", day("2025-07-20"), 1, &[]);
    let late = warps("11", day("2026-12-10"), 20, &[]);
    let folder = Folder::new("collab-refresh");
    let db = folder.open();
    let first = [collab.clone(), early.clone()].concat();
    star_rail(&db, day("2025-09-20"), first);
    star_rail(
        &db,
        day("2026-12-20"),
        [collab.clone(), late.clone()].concat(),
    );
    assert_eq!(star_rail_state(&db, Pool::Character), (20, true, None));

    // The same out of a file of another tool that asked the server for everything.
    let folder = Folder::new("collab-file");
    let db = folder.open();
    db.merge_many(&[of_star_rail(early)]).unwrap();
    let standard = warps("1", day("2026-01-05"), 1, &[]);
    let between = warps("1", day("2026-07-01"), 1, &[]);
    let file = [collab, standard, between, late].concat();
    db.merge_many(&[of_star_rail(file)]).unwrap();
    assert_eq!(star_rail_state(&db, Pool::Character), (20, true, None));
}

#[test]
fn nobody_is_asked_about_the_time_before_the_collaboration_began() {
    let first_refresh = |name: &str, on: &str, list: Vec<Pull>| {
        let folder = Folder::new(name);
        let db = folder.open();
        star_rail(&db, day(on), list);
        let asked = |pool| {
            let gaps = run_of(&db, Game::Hkrpg, pool).gaps.into_iter();
            gaps.map(|gap| gap.between).collect::<Vec<_>>()
        };
        let state = star_rail_state(&db, Pool::Collab);
        let five = run_of(&db, Game::Hkrpg, Pool::Collab).fives.pop();
        let of_both = [asked(Pool::Collab), asked(Pool::CollabWeapon)];
        (state, five, of_both, asked(Pool::Character))
    };
    let before = |to: i64| vec![Between { from: None, to }];
    let year = 365 * 86_400;
    // The server goes back two years for the collaboration, which is younger than that, and one year for the others.
    let list = warps("21", day("2026-08-01"), 45, &[]);
    let (state, _, asked, of_others) = first_refresh("collab-young", "2026-12-20", list.clone());
    assert_eq!(state, (45, false, Some(false)));
    assert_eq!(asked, [vec![], vec![]]);
    assert_eq!(of_others, before(day("2026-12-20") - year - 1));
    // So the first Saber was won.
    let mut won = warps("21", day("2026-08-01"), 28, &[28]);
    won[27].name = "Saber".into();
    let (_, saber, ..) = first_refresh("collab-saber", "2026-12-20", won);
    assert_eq!(saber.unwrap().outcome, Some(Outcome::Win));
    // Two years later there was time for others before what the server still has.
    let (state, _, asked, _) = first_refresh("collab-old", "2028-07-20", list);
    assert_eq!(state, (45, true, None));
    let earlier = before(day("2028-07-20") - 2 * year - 1);
    assert_eq!(asked, [earlier.clone(), earlier]);
}

#[test]
fn star_rail_keeps_a_warp_for_a_year_so_an_empty_list_proves_as_much() {
    let folder = Folder::new("quiet");
    let db = folder.open();
    let cones = warps("12", day("2025-11-10"), 31, &[1]);
    star_rail(&db, day("2026-04-10"), cones);
    assert_eq!(star_rail_state(&db, Pool::Weapon), (30, false, Some(true)));
    // More than 180 days later, and only other warps since.
    let other = warps("11", day("2026-12-01"), 5, &[]);
    star_rail(&db, day("2026-12-10"), other);
    assert_eq!(star_rail_state(&db, Pool::Weapon), (30, false, Some(true)));
    // More than a year later nobody knows.
    let other = warps("11", day("2028-01-01"), 5, &[]);
    star_rail(&db, day("2028-01-10"), other);
    assert_eq!(star_rail_state(&db, Pool::Weapon), (0, true, None));
}

#[test]
fn a_silence_longer_than_pulls_are_kept_ends_what_a_source_shows() {
    // A lost 5★ and five pulls in January 2024, four in June 2026, nothing between.
    let mut rows = pulls("301", day("2024-01-10"), 6, &[1]);
    rows.extend(pulls("301", day("2026-06-10"), 4, &[]));
    let folder = Folder::new("silence-file");
    let db = folder.open();
    save_file(&db, rows.clone());
    assert_eq!(state(&db, Pool::Character), (4, true, None));
    let folder = Folder::new("silence-upgrade");
    old_file(&folder, 5, &rows);
    assert_eq!(state(&folder.open(), Pool::Character), (4, true, None));
    // Another wish shows that somebody refreshed in between.
    for on in [
        "2024-06-10",
        "2024-11-10",
        "2025-04-10",
        "2025-09-10",
        "2026-02-10",
    ] {
        rows.extend(pulls("200", day(on), 1, &[]));
    }
    let folder = Folder::new("no-silence");
    let db = folder.open();
    save_file(&db, rows);
    assert_eq!(state(&db, Pool::Character), (9, false, Some(true)));
}

#[test]
fn a_stretch_ends_when_the_server_was_asked_and_not_later() {
    let folder = Folder::new("until");
    let db = folder.open();
    let few = pulls("301", day("2026-06-10"), 5, &[1]);
    refresh(&db, day("2026-06-20"), few, &ALL);
    let account = db.load(Game::Hk4e, UID).unwrap().unwrap();
    assert_eq!(account.coverage.len(), ALL.len());
    // The last two hours are left out: a pull does not show up in the list at once.
    let until = day("2026-06-20") - 7_200;
    assert!(account.coverage.iter().all(|stretch| stretch.to == until));
}

#[test]
fn a_wish_that_was_read_in_part_is_known_from_there_on() {
    let folder = Folder::new("in-part");
    let db = folder.open();
    let early = pulls("301", day("2026-05-10"), 40, &[5]);
    refresh(&db, day("2026-06-01"), early, &ALL);
    // Of 60 newer pulls the 20 newest came, with a 5★ among them that ended a run of nobody knows how many.
    let newest = pulls("301", day("2026-06-10"), 60, &[45])[40..].to_vec();
    let from = clock::parse(&newest[0].time).unwrap();
    let [account] = file(UID, 8, newest);
    let download = Download {
        parts: vec![("301".into(), from)],
        read_at: day("2026-06-20") - 8 * 3_600,
        ..Download::of(&db, account, &SyncMarks::new())
    };
    db.save_download(&download).unwrap();
    assert_eq!(state(&db, Pool::Character), (15, false, Some(true)));
    // Another pull of the second of the oldest one may be missing.
    let fives = run(&db, Pool::Character).fives;
    assert_eq!((fives[1].pity, fives[1].whole), (4, false));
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
    let first = pulls("100", day("2026-05-01"), 20, &[]);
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
    listed[4].name = "Nefer".into(); // the featured one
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
    let mut early = pulls("100", day("2026-01-10"), 20, &[]);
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
    save_file(&db, pulls("100", day("2026-01-10"), 20, &[]));
    assert_eq!(state(&db, Pool::Weapon), (0, true, None));
}
