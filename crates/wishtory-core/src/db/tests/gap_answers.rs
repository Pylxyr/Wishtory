//! A gap that only the person can explain: what they say about it is believed as long as nothing speaks against it, and it
//! never touches a saved pull.

use super::{
    gaps::{ALL, UID, day, pulls, refresh, run, run_of, save_file, state},
    *,
};
use crate::{
    analysis::{Analysis, GameData, Gap},
    catalog::BannerSet,
    models::Pool,
    rules::RuleSet,
    uigf,
};

fn said(db: &Db, pool: Pool, missing: Option<Missing>) -> Vec<Between> {
    let gaps = run(db, pool).gaps.into_iter();
    gaps.filter(|gap| gap.missing == missing)
        .map(|gap| gap.between)
        .collect()
}

/// The gaps of a wish that the app asks about.
fn asked(db: &Db, pool: Pool) -> Vec<Between> {
    said(db, pool, None)
}

fn answered(db: &Db, pool: Pool) -> Vec<Between> {
    said(db, pool, Some(Missing::Nothing))
}

fn say(db: &Db, between: Between) {
    let seen = db.stamp(Game::Hk4e, UID).unwrap().unwrap();
    db.answer(seen, between, Missing::Nothing).unwrap();
}

/// A tool that asks for every wish had a standard pull, a lost 5★ and `early` pulls after it, all in January 2024.
fn from_a_tool(early: usize) -> Vec<Pull> {
    let mut list = pulls("200", day("2024-01-09"), 1, &[]);
    list.extend(pulls("301", day("2024-01-10"), 5 + early, &[5]));
    list
}

/// The same, and from the game `late` pulls of June 2026. None of them is a 5★. Every tenth pull is a 4★, so `early` and
/// the five before it have to end with one.
fn two_sources(db: &Db, early: usize, late: usize) {
    save_file(db, from_a_tool(early));
    refresh(
        db,
        day("2026-06-20"),
        pulls("301", day("2026-06-10"), late, &[]),
        &ALL,
    );
}

/// The time between these two sources.
fn between(db: &Db) -> Between {
    asked(db, Pool::Character)[1]
}

#[test]
fn a_counter_runs_on_through_a_time_in_which_the_person_made_no_pulls() {
    let folder = Folder::new("answer");
    let db = folder.open();
    two_sources(&db, 35, 20);
    assert_eq!(state(&db, Pool::Character), (20, true, None));
    // They are asked about the time before the first pull, and about the one between the two sources.
    let gap = asked(&db, Pool::Character);
    let first = day("2024-01-09") + 60;
    let last_early = day("2024-01-10") + 60 * 40;
    assert_eq!(
        gap[0],
        Between {
            from: None,
            to: first - 1
        }
    );
    assert_eq!(gap[1].from, Some(last_early + 1));
    // The server goes back for 180 days at the least.
    assert_eq!(gap[1].to, day("2026-06-20") - 180 * 86_400 - 1);
    assert_eq!(gap.len(), 2);
    assert_eq!(asked(&db, Pool::Weapon), gap);

    let before = saved_of(&db, Game::Hk4e, UID).unwrap();
    say(&db, gap[1]);
    assert_eq!(state(&db, Pool::Character), (55, false, Some(true)));
    assert!(!run(&db, Pool::Character).incomplete);
    assert_eq!(answered(&db, Pool::Character), [gap[1]]);
    assert_eq!(asked(&db, Pool::Character), [gap[0]]);
    // One answer holds for every wish.
    assert_eq!(answered(&db, Pool::Weapon), [gap[1]]);
    assert_eq!(
        run(&db, Pool::Weapon).complete_to(),
        run(&db, Pool::Character).complete_to()
    );
    // It is still there after a start, and once.
    say(&db, gap[1]);
    drop(db);
    let db = folder.open();
    assert_eq!(state(&db, Pool::Character), (55, false, Some(true)));
    assert_eq!(db.answers(Game::Hk4e, UID).unwrap().len(), 1);

    db.take_back_answer(Game::Hk4e, UID, gap[1]).unwrap();
    assert_eq!(state(&db, Pool::Character), (20, true, None));
    assert_eq!(asked(&db, Pool::Character), gap);
    // Everything but the count of the writes is as it was.
    let after = saved_of(&db, Game::Hk4e, UID).unwrap();
    let rest = |text: &str| text.split_once('\n').unwrap().1.to_owned();
    assert_eq!(rest(&after), rest(&before));
}

#[test]
fn a_history_that_the_person_calls_whole_begins_with_an_empty_counter() {
    let folder = Folder::new("answer-first");
    let db = folder.open();
    save_file(&db, from_a_tool(35));
    let first = &run(&db, Pool::Character).fives[0];
    assert!(!first.whole);
    assert_eq!(state(&db, Pool::Weapon), (0, true, None));
    let gaps = asked(&db, Pool::Character);
    assert_eq!(gaps.len(), 1);
    say(&db, gaps[0]);
    let first = &run(&db, Pool::Character).fives[0];
    assert!(first.whole && first.was_open);
    assert_eq!(state(&db, Pool::Weapon), (0, false, Some(false)));
    assert_eq!(asked(&db, Pool::Character), []);
    // Nothing says that a tool asks for the Chronicled Wish, so nothing is known of it afterwards either.
    assert_eq!(state(&db, Pool::Chronicled), (0, true, None));
}

#[test]
fn who_says_that_pulls_are_missing_is_not_asked_again() {
    let folder = Folder::new("answer-yes");
    let db = folder.open();
    two_sources(&db, 35, 20);
    let (gap, counters) = (between(&db), state(&db, Pool::Character));
    let seen = db.stamp(Game::Hk4e, UID).unwrap().unwrap();
    db.answer(seen, gap, Missing::Something).unwrap();
    assert_eq!(state(&db, Pool::Character), counters);
    assert_eq!(asked(&db, Pool::Character).len(), 1);
    assert_eq!(said(&db, Pool::Weapon, Some(Missing::Something)), [gap]);
    let (_folder, other) = through_a_file(&db, "answer-yes-other");
    assert_eq!(
        said(&other, Pool::Character, Some(Missing::Something)),
        [gap]
    );
    // They look again and find that they were wrong.
    say(&db, gap);
    assert_eq!(state(&db, Pool::Character), (55, false, Some(true)));
    assert_eq!(db.answers(Game::Hk4e, UID).unwrap().len(), 1);
}

#[test]
fn a_file_cannot_override_an_answer_by_claiming_a_larger_interval() {
    use serde_json::json;
    let folder = Folder::new("answer-overlap");
    let db = folder.open();
    two_sources(&db, 35, 20);
    let gap = between(&db);
    let seen = db.stamp(Game::Hk4e, UID).unwrap().unwrap();
    db.answer(seen, gap, Missing::Something).unwrap();
    let before = db.answers(Game::Hk4e, UID).unwrap();
    let counters = state(&db, Pool::Character);
    let (from, to) = (clock::format(gap.begin() - 1), clock::format(gap.to + 1));
    let file = json!({
        "info":{"version":"v4.2","export_app":"Wishtory"},
        "hk4e":[{"uid":UID,"timezone":8,
            "list":[{"time":"2024-01-08 12:00:00","gacha_type":"302","name":"Slingshot","rank_type":3}],
            "wishtory_coverage":{"301":[[from,to]]},
            "wishtory_answers":[[clock::format(gap.begin()-1),clock::format(gap.to),"nothing",1]]
        }]
    });
    let copy = uigf::import(&db, &BannerSet::bundled(), file.to_string())
        .unwrap()
        .safety_copy_id
        .unwrap();
    assert_eq!(db.answers(Game::Hk4e, UID).unwrap(), before);
    assert_eq!(state(&db, Pool::Character), counters);
    assert_eq!(said(&db, Pool::Character, Some(Missing::Something)), [gap]);
    db.undo_import(&copy).unwrap();
    assert_eq!(db.answers(Game::Hk4e, UID).unwrap(), before);
    assert_eq!(state(&db, Pool::Character), counters);
}

#[test]
fn repeating_the_pulls_around_a_gap_does_not_cancel_an_answer() {
    let folder = Folder::new("answer-inferred");
    let db = folder.open();
    for date in ["2024-01-09", "2024-02-10"] {
        save_file(&db, pulls("301", day(date), 1, &[]));
    }
    let gap = between(&db);
    let seen = db.stamp(Game::Hk4e, UID).unwrap().unwrap();
    db.answer(seen, gap, Missing::Something).unwrap();
    let file = uigf::export_backup(&db, &crate::catalog::Catalog::bundled()).unwrap();
    let mut file: serde_json::Value = serde_json::from_str(&file).unwrap();
    file["hk4e"][0]["wishtory_coverage"] = serde_json::json!({});
    let read = uigf::import(&db, &BannerSet::bundled(), file.to_string()).unwrap();
    assert_eq!(read.added, 0);
    assert_eq!(said(&db, Pool::Character, Some(Missing::Something)), [gap]);
}

#[test]
fn a_file_that_disproves_an_answer_cannot_supply_its_replacement() {
    let folder = Folder::new("answer-replaced");
    let db = folder.open();
    two_sources(&db, 35, 20);
    let gap = between(&db);
    say(&db, gap);
    let file = serde_json::json!({
        "info":{"version":"v4.2","export_app":"Wishtory"},
        "hk4e":[{"uid":UID,"timezone":8,
            "list":[{"time":"2025-01-02 12:00:00","gacha_type":"302","name":"Slingshot","rank_type":3}],
            "wishtory_coverage":{},
            "wishtory_answers":[[clock::format(gap.begin()),clock::format(gap.to),"something",1]]
        }]
    });
    let copy = uigf::import(&db, &BannerSet::bundled(), file.to_string())
        .unwrap()
        .safety_copy_id
        .unwrap();
    assert_eq!(db.answers(Game::Hk4e, UID).unwrap(), []);
    assert_eq!(between(&db), gap);
    let again = uigf::import(&db, &BannerSet::bundled(), file.to_string()).unwrap();
    assert_eq!(again.safety_copy_id, None);
    assert_eq!(between(&db), gap);
    db.undo_import(&copy).unwrap();
    assert_eq!(answered(&db, Pool::Character), [gap]);
    assert_eq!(state(&db, Pool::Character), (55, false, Some(true)));
}

#[test]
fn an_answer_falls_when_a_pull_from_that_time_turns_up() {
    for name in ["file", "game"] {
        let folder = Folder::new(&format!("answer-falls-{name}"));
        let db = folder.open();
        two_sources(&db, 35, 20);
        say(&db, between(&db));
        // One from before or after says nothing about it.
        save_file(&db, pulls("302", day("2024-01-08"), 1, &[]));
        refresh(
            &db,
            day("2026-06-21"),
            pulls("302", day("2026-06-20"), 1, &[]),
            &ALL,
        );
        assert_eq!(
            state(&db, Pool::Character),
            (55, false, Some(true)),
            "{name}"
        );
        let mut late = pulls("302", day("2025-02-01"), 1, &[]);
        if name == "file" {
            save_file(&db, late);
        } else {
            late.extend(pulls("301", day("2026-06-10"), 20, &[]));
            refresh(&db, day("2026-06-21"), late, &ALL);
        }
        assert_eq!(db.answers(Game::Hk4e, UID).unwrap(), [], "{name}");
    }
}

#[test]
fn an_answer_stands_with_the_pulls_that_were_there_when_it_was_given() {
    let folder = Folder::new("answer-others");
    let db = folder.open();
    two_sources(&db, 35, 20);
    // Of the weapons a refresh knew more: read to its end, while the characters could not be read.
    refresh(
        &db,
        day("2025-01-10"),
        pulls("302", day("2025-01-02"), 3, &[]),
        &["302"],
    );
    let gap = between(&db);
    assert!(gap.begin() < day("2025-01-02") && day("2025-01-03") < gap.to);
    say(&db, gap);
    assert_eq!(state(&db, Pool::Character), (55, false, Some(true)));
    // The same pulls once more are no new ones. Another of the same wish is.
    save_file(&db, pulls("302", day("2025-01-02"), 3, &[]));
    assert_eq!(state(&db, Pool::Character), (55, false, Some(true)));
    save_file(&db, pulls("302", day("2025-01-02"), 4, &[]));
    assert_eq!(db.answers(Game::Hk4e, UID).unwrap(), []);
}

#[test]
fn nobody_is_asked_where_the_numbers_show_that_pulls_are_missing() {
    let folder = Folder::new("answer-proof");
    let db = folder.open();
    // 85 and 10 without a 5★: there was one between them.
    two_sources(&db, 85, 10);
    let only_the_first = |db: &Db| {
        let gaps = asked(db, Pool::Character);
        gaps.len() == 1 && gaps[0].from.is_none()
    };
    assert!(only_the_first(&db));
    // It is one time for all wishes.
    assert_eq!(asked(&db, Pool::Weapon), asked(&db, Pool::Character));

    // Four of a ten-pull are at the end of the file. The other six are missing in that very second, whatever they say.
    let folder = Folder::new("answer-hole");
    let db = folder.open();
    let mut early = from_a_tool(35);
    let last = early[37].time.clone();
    early[37..]
        .iter_mut()
        .for_each(|pull| pull.time.clone_from(&last));
    save_file(&db, early);
    let late = pulls("301", day("2026-06-10"), 10, &[]);
    refresh(&db, day("2026-06-20"), late, &ALL);
    assert!(only_the_first(&db));
    // It does say something about the weapons.
    assert_eq!(asked(&db, Pool::Weapon).len(), 2);
}

#[test]
fn an_answer_counts_for_nothing_once_the_numbers_speak_against_it() {
    let folder = Folder::new("answer-refuted");
    let db = folder.open();
    two_sources(&db, 65, 20);
    say(&db, between(&db));
    assert_eq!(state(&db, Pool::Character), (85, false, Some(true)));
    // 12 more without a 5★ make 97.
    let more = pulls("301", day("2026-06-10"), 32, &[]);
    refresh(&db, day("2026-06-21"), more, &ALL);
    assert_eq!(state(&db, Pool::Character), (32, true, None));
    assert_eq!(answered(&db, Pool::Weapon), []);
    assert_eq!(asked(&db, Pool::Weapon).len(), 1);
}

#[test]
fn an_answer_counts_for_nothing_once_the_next_five_star_was_lost_as_well() {
    let folder = Folder::new("answer-lost-twice");
    let db = folder.open();
    // Both wishes lost a 5★ in January 2025.
    let mut early = pulls("301", day("2025-01-10"), 40, &[5]);
    let mut weapons = pulls("302", day("2025-01-11"), 30, &[5]);
    weapons[4].name = "Skyward Harp".into();
    early.extend(weapons.clone());
    save_file(&db, early);
    let late = |count: usize, fives: &[usize]| {
        let mut list = pulls("301", day("2026-06-10"), count, fives);
        list.extend(pulls("302", day("2026-06-11"), 30, &[]));
        list
    };
    refresh(&db, day("2026-06-20"), late(11, &[]), &ALL);
    say(&db, between(&db));
    assert_eq!(state(&db, Pool::Weapon), (55, false, Some(true)));
    // Another one that was lost: there was a featured one in between, whatever they said.
    refresh(&db, day("2026-06-21"), late(20, &[12]), &ALL);
    let second = run(&db, Pool::Character).fives[1];
    assert_eq!((second.pity, second.whole), (12, false));
    assert_eq!(state(&db, Pool::Weapon), (30, true, None));
    assert_eq!(answered(&db, Pool::Weapon), []);
    assert_eq!(asked(&db, Pool::Weapon).len(), 1);
}

#[test]
fn nobody_is_asked_about_a_record_that_could_not_be_read() {
    let folder = Folder::new("answer-record");
    let db = folder.open();
    let list = pulls("301", day("2026-06-10"), 20, &[]);
    let [account] = file(UID, 8, list);
    let marks = SyncMarks::from([("301".to_owned(), account.pulls[19].id.clone())]);
    let download = Download {
        gaps: vec![("301".into(), day("2026-06-10") + 60 * 10 + 30)],
        read_at: day("2026-06-20") - 8 * 3_600,
        ..Download::of(&db, account, &marks)
    };
    db.save_download(&download).unwrap();
    assert_eq!(state(&db, Pool::Character), (10, true, None));
    let gaps = asked(&db, Pool::Character);
    assert_eq!(gaps.len(), 1);
    assert_eq!(gaps[0].from, None);
}

/// A line about missing pulls: the wish, how many pulls stand above it, between which moments they were made, and
/// whether it takes an answer to know.
type Line = (Pool, u32, Option<i64>, Option<i64>, bool);

/// Where the history says that pulls are missing.
fn lines(db: &Db) -> Vec<Line> {
    let data = GameData {
        names: &db.names(),
        banners: &BannerSet::bundled(),
        rules: &RuleSet::bundled(),
    };
    let account = db.load(Game::Hk4e, UID).unwrap().unwrap();
    let moment = |time: Option<String>| time.map(|time| clock::parse(&time).unwrap());
    let holes = Analysis::new(account, data).history().holes.into_iter();
    holes
        .map(|hole| {
            let (from, to) = (moment(hole.from), moment(hole.to));
            (hole.pool, hole.before, from, to, hole.rests_on_an_answer)
        })
        .collect()
}

#[test]
fn a_time_nobody_is_asked_about_has_a_line_only_in_the_wish_that_shows_the_hole() {
    // 85 and 10 without a 5★. What was between them is known from the end of the file on, up to the day from which the
    // game has everything.
    let folder = Folder::new("line-proof");
    let db = folder.open();
    two_sources(&db, 85, 10);
    let end = day("2024-01-10") + 60 * 90;
    let kept_from = day("2026-06-20") - 180 * 86_400;
    let hole = (Pool::Character, 10, Some(end), Some(kept_from), false);
    assert_eq!(lines(&db), [hole]);
    // Where the person can answer, nothing is said for certain. Nor when they have.
    let folder = Folder::new("line-asked");
    let db = folder.open();
    two_sources(&db, 35, 20);
    assert_eq!(lines(&db), []);
    say(&db, between(&db));
    assert_eq!(lines(&db), []);
    // Once the pulls speak against what they said, the line is there.
    let more = pulls("301", day("2026-06-10"), 60, &[]);
    refresh(&db, day("2026-06-21"), more, &ALL);
    let end = day("2024-01-10") + 60 * 40;
    let hole = (Pool::Character, 60, Some(end), Some(kept_from), false);
    assert_eq!(lines(&db), [hole]);
}

/// A file from a tool with `early` pulls after a 5★, one with 30 pulls of June 2025, and from the game `late` of June
/// 2026. Gives the two times between them, the older first.
fn three_sources(db: &Db, early: usize, late: usize) -> [Between; 2] {
    save_file(db, from_a_tool(early));
    let mut middle = pulls("301", day("2025-06-09"), 10, &[]);
    middle.extend(pulls("301", day("2025-06-10"), 20, &[]));
    save_file(db, middle);
    let list = pulls("301", day("2026-06-10"), late, &[]);
    refresh(db, day("2026-06-20"), list, &ALL);
    let gaps = asked(db, Pool::Character);
    // The first is the time before the first pull.
    [gaps[1], *gaps.get(2).unwrap_or(&gaps[1])]
}

/// The days of every line about missing pulls, and whether it takes an answer to know.
fn days(db: &Db) -> Vec<(String, String, bool)> {
    let day = |time: Option<i64>| clock::format(time.unwrap())[..10].to_owned();
    let lines = lines(db).into_iter();
    lines
        .map(|(_, _, from, to, by)| (day(from), day(to), by))
        .collect()
}

#[test]
fn a_line_that_follows_only_with_an_answer_says_so() {
    // 95 pulls without a 5★ in three parts. Each of the two times between them can be empty, but not both.
    let folder = Folder::new("line-answer");
    let db = folder.open();
    let [older, newer] = three_sources(&db, 35, 30);
    let line = |from: &str, to: &str| [(from.to_owned(), to.to_owned(), true)];
    assert_eq!(days(&db), []);
    say(&db, older);
    assert_eq!(days(&db), line("2025-06-10", "2025-12-22"));
    db.take_back_answer(Game::Hk4e, UID, older).unwrap();
    assert_eq!(days(&db), []);
    say(&db, newer);
    assert_eq!(days(&db), line("2024-01-10", "2025-06-09"));
    db.take_back_answer(Game::Hk4e, UID, newer).unwrap();
    assert_eq!(days(&db), []);
}

#[test]
fn what_the_pulls_show_by_themselves_does_not_rest_on_an_answer_about_another_time() {
    // The last two parts have 100 without a 5★, so the time between them needs no answer.
    let folder = Folder::new("line-answer-beside");
    let db = folder.open();
    let [older, _] = three_sources(&db, 35, 70);
    let line = [("2025-06-10".to_owned(), "2025-12-22".to_owned(), false)];
    assert_eq!(days(&db), line);
    say(&db, older);
    assert_eq!(answered(&db, Pool::Character), [older]);
    assert_eq!(days(&db), line);
}

#[test]
fn what_a_hole_beside_a_time_between_sources_explains_is_not_said_of_that_time() {
    // Eight 3★ at the end of the file, and ten at the beginning of what the game has. These ten show a hole among
    // themselves, and with it there need not be one before them.
    let folder = Folder::new("line-beside");
    let db = folder.open();
    save_file(&db, pulls("301", day("2024-01-10"), 18, &[]));
    let mut late = pulls("301", day("2026-06-10"), 12, &[]);
    (late[9].name, late[9].rank_type) = ("Cool Steel".into(), 3);
    refresh(&db, day("2026-06-20"), late, &ALL);
    let first = day("2026-06-10") + 60;
    let hole = (Pool::Character, 3, Some(first), Some(first + 60 * 9), false);
    assert_eq!(lines(&db), [hole]);
}

#[test]
fn a_record_that_could_not_be_read_has_a_line_in_its_place() {
    let lines_with = |name: &str, unread: i64, ten: Option<usize>| {
        let folder = Folder::new(name);
        let db = folder.open();
        let mut list = pulls("301", day("2026-06-10"), 20, &[]);
        if let Some(count) = ten {
            let of_ten = &mut list[10..10 + count];
            let time = clock::format(unread);
            for pull in of_ten {
                pull.time.clone_from(&time);
            }
        }
        let [account] = file(UID, 8, list);
        let download = Download {
            gaps: vec![("301".into(), unread)],
            read_at: day("2026-06-20") - 8 * 3_600,
            ..Download::of(&db, account, &SyncMarks::new())
        };
        db.save_download(&download).unwrap();
        lines(&db)
    };
    let minute = |n: i64| day("2026-06-10") + 60 * n;
    let of =
        |above: u32, from: i64, to: Option<i64>| (Pool::Character, above, Some(from), to, false);
    // Its own second is known.
    let at = minute(10) + 30;
    assert_eq!(lines_with("record", at, None), [of(10, at, Some(at))]);
    // It has the second of the pull it was listed beside: before that one or after it.
    let beside = of(9, minute(10), Some(minute(12)));
    assert_eq!(lines_with("record-beside", minute(11), None), [beside]);
    let newest = of(0, minute(19), None);
    assert_eq!(lines_with("record-newest", minute(20), None), [newest]);
    // It was one of a ten-pull, which lacks it. That is one line, not two.
    let one_of_ten = of(10, minute(11), Some(minute(11)));
    assert_eq!(
        lines_with("record-of-ten", minute(11), Some(9)),
        [one_of_ten]
    );
}

/// The history as one of our own files, read by another PC.
fn through_a_file(db: &Db, name: &str) -> (Folder, Db) {
    let folder = Folder::new(name);
    let other = folder.open();
    let text = uigf::export_backup(db, &crate::catalog::Catalog::bundled()).unwrap();
    uigf::import(&other, &BannerSet::bundled(), &text).unwrap();
    (folder, other)
}

#[test]
fn an_answer_goes_wherever_the_history_goes() {
    let folder = Folder::new("answer-goes");
    let db = folder.open();
    two_sources(&db, 35, 20);
    refresh(
        &db,
        day("2025-01-10"),
        pulls("302", day("2025-01-02"), 3, &[]),
        &["302"],
    );
    for gap in asked(&db, Pool::Character) {
        say(&db, gap);
    }
    let said = db.answers(Game::Hk4e, UID).unwrap();
    assert_eq!(said.len(), 2);
    assert_eq!((said[0].moments, said[1].moments), (0, 3));

    let (_other_folder, other) = through_a_file(&db, "answer-other");
    assert_eq!(other.answers(Game::Hk4e, UID).unwrap(), said);
    assert_eq!(state(&other, Pool::Character), state(&db, Pool::Character));
    // Where a pull from that time is saved, it is not believed.
    let third_folder = Folder::new("answer-third");
    let third = third_folder.open();
    save_file(&third, pulls("302", day("2025-05-01"), 1, &[]));
    let text = uigf::export_backup(&db, &crate::catalog::Catalog::bundled()).unwrap();
    uigf::import(&third, &BannerSet::bundled(), &text).unwrap();
    assert_eq!(third.answers(Game::Hk4e, UID).unwrap(), said[..1]);

    // A safety copy holds it too.
    db.clear_all_history().unwrap();
    let copy = db.list_safety_copies().remove(0);
    db.restore_safety_copy(&copy.id).unwrap();
    assert_eq!(db.answers(Game::Hk4e, UID).unwrap(), said);
    assert_eq!(state(&db, Pool::Character), (55, false, Some(true)));
}

#[test]
fn an_answer_moves_to_the_servers_clock_with_the_pulls() {
    let folder = Folder::new("answer-clock");
    let db = folder.open();
    // A tool in Germany wrote its own time zone. UID 8 is in Asia.
    let hours = |by: i64, mut list: Vec<Pull>| {
        for pull in &mut list {
            pull.time = clock::format(clock::parse(&pull.time).unwrap() + by * 3_600);
        }
        list
    };
    let mut list = from_a_tool(35);
    let late = pulls("301", day("2026-06-10"), 20, &[]);
    list.extend(late.clone());
    for pull in &mut list {
        pull.id = String::new();
    }
    db.merge_many(&file(UID, 1, hours(-7, list))).unwrap();
    let gap = between(&db);
    say(&db, gap);
    assert_eq!(state(&db, Pool::Character), (55, false, Some(true)));
    refresh(&db, day("2026-06-20"), late, &ALL);
    let on_the_servers = Between {
        from: gap.from.map(|from| from + 7 * 3_600),
        to: gap.to + 7 * 3_600,
    };
    let said: Vec<Between> = (db.answers(Game::Hk4e, UID).unwrap().iter())
        .map(|answer| answer.between)
        .collect();
    assert_eq!(said, [on_the_servers]);
    assert_eq!(state(&db, Pool::Character), (55, false, Some(true)));
}

#[test]
fn the_import_that_brought_the_question_can_still_be_undone_after_the_answer() {
    let folder = Folder::new("answer-undo");
    let db = folder.open();
    refresh(
        &db,
        day("2026-06-20"),
        pulls("301", day("2026-06-10"), 20, &[]),
        &ALL,
    );
    save_file(&db, from_a_tool(35));
    say(&db, between(&db));
    let last = db.last_import().expect("nothing was saved but the answer");
    db.undo_import(&last.safety_copy_id).unwrap();
    assert_eq!(state(&db, Pool::Character), (20, true, None));
    assert_eq!(db.answers(Game::Hk4e, UID).unwrap(), []);
}

#[test]
fn an_answer_to_a_question_from_before_the_last_save_is_refused() {
    let folder = Folder::new("answer-late");
    let db = folder.open();
    two_sources(&db, 35, 20);
    let (seen, gap) = (db.stamp(Game::Hk4e, UID).unwrap().unwrap(), between(&db));
    save_file(&db, pulls("302", day("2025-02-01"), 1, &[]));
    let error = db
        .answer(seen, gap, Missing::Nothing)
        .unwrap_err()
        .to_string();
    assert!(error.contains("saved meanwhile"), "{error}");
    assert_eq!(db.answers(Game::Hk4e, UID).unwrap(), []);
}

#[test]
fn a_departure_warp_that_ended_early_leaves_the_first_day_to_the_person() {
    // Its 5★ came with the thirtieth pull, so the other twenty never happen.
    let folder = Folder::new("answer-warp");
    let db = folder.open();
    let mut list = pulls("2", day("2024-01-10"), 30, &[30]);
    list.extend(pulls("11", day("2024-01-11"), 15, &[]));
    for pull in &mut list {
        pull.game = "hkrpg".into();
        if pull.rank_type == 4 {
            pull.name = "Shared Feeling".into(); // "Amber" is a 3★ there
        }
    }
    let mut accounts = file(UID, 8, list);
    accounts[0].game = Game::Hkrpg;
    db.merge_many(&accounts).unwrap();
    let state = |db: &Db| {
        let run = run_of(db, Game::Hkrpg, Pool::Character);
        (run.pity, run.at_least, run.guaranteed, run.gaps)
    };
    let (pity, at_least, guaranteed, gaps) = state(&db);
    assert_eq!((pity, at_least, guaranteed), (15, true, None));
    let seen = db.stamp(Game::Hkrpg, UID).unwrap().unwrap();
    db.answer(seen, gaps[0].between, Missing::Nothing).unwrap();
    let is_answered = Gap {
        missing: Some(Missing::Nothing),
        ..gaps[0]
    };
    assert_eq!(state(&db), (15, false, Some(false), vec![is_answered]));
}
