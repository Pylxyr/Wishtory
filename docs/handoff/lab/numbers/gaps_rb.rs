
// ---- experiments of review B ----
mod rb {
    use super::*;
    use crate::insights::{Insights, PoolPity, PullPlan};
    use crate::models::Pull;

    const Q: &str = "2026-12-20";

    fn row(game: Game, uid: &str, wish: &str, at: i64, n: i64, tz: i32, rank: u8, item: &str) -> Pull {
        let utc = at - i64::from(tz) * 3_600;
        Pull {
            id: format!("{utc}{n:09}"),
            game: game.as_str().into(),
            uid: uid.into(),
            gacha_type: wish.into(),
            gacha_id: String::new(),
            item_id: item.into(),
            name: item.into(),
            item_type: String::new(),
            rank_type: rank,
            time: clock::format(at),
            lang: "en-us".into(),
            count: 1,
        }
    }

    /// 3★, a 4★ on every tenth, and the given 5★ (position from 1, item).
    fn run_of(game: Game, uid: &str, wish: &str, from: i64, count: usize, fives: &[(usize, &str)]) -> Vec<Pull> {
        let (three, four) = match game {
            Game::Hk4e => ("11301", "10000021"),
            Game::Hkrpg => ("20000", "1001"),
            Game::Nap => ("12001", "1011"),
        };
        let mut since = 0;
        (1..=count)
            .map(|n| {
                since += 1;
                let (rank, item) = if let Some((_, item)) = fives.iter().find(|(at, _)| *at == n) {
                    (5, *item)
                } else if since >= 10 {
                    since = 0;
                    (4, four)
                } else {
                    (3, three)
                };
                row(game, uid, wish, from + 60 * n as i64, n as i64, 8, rank, item)
            })
            .collect()
    }

    fn refresh_of(db: &Db, game: Game, uid: &str, now: i64, pulls: Vec<Pull>, lists: &[&str]) {
        let mut marks = SyncMarks::new();
        let mut sorted = pulls.clone();
        sorted.sort_by_key(|p| p.id.parse::<i64>().unwrap());
        for pull in &sorted {
            marks.insert(game.pool_of(&pull.gacha_type).unwrap().wish_types[0].into(), pull.id.clone());
        }
        let empty = lists.iter().filter(|l| !marks.contains_key(**l)).map(ToString::to_string).collect();
        marks.retain(|wish, _| lists.contains(&wish.as_str()));
        let account = AccountPulls { game, uid: uid.into(), tz: 8, pulls };
        let download = Download { empty, read_at: now - 8 * 3_600, ..Download::of(db, account, &marks) };
        db.save_download(&download).unwrap();
    }

    fn analysis(db: &Db, game: Game, uid: &str) -> Analysis {
        let data = GameData { names: &db.names(), banners: &BannerSet::bundled(), rules: &RuleSet::bundled() };
        Analysis::new(db.load(game, uid).unwrap().unwrap(), data)
    }

    fn show(label: &str, a: &Analysis, pool: Pool) -> (PoolPity, PullPlan, Insights) {
        let now = day(Q);
        let p = a.pity(now).into_iter().find(|p| p.pool == pool).unwrap();
        let plan = a.plan(pool, 1).unwrap();
        println!(
            "{label}: pity {} at_least {} guaranteed {:?} incomplete {} total {} | plan pity {} incomplete {} guar {:?} cdf[1]={:.4} cdf[15]={:.4} len-1={}",
            p.pity, p.at_least, p.guaranteed, p.incomplete, p.total, plan.pity, plan.incomplete, plan.guaranteed,
            plan.cdf[1], plan.cdf.get(15).copied().unwrap_or(1.0), plan.cdf.len() - 1
        );
        for f in p.recent_fives.iter().rev() {
            println!("     5★ {} {} pity {} at_least {} {:?}", f.time, f.name, f.pity, f.at_least, f.outcome);
        }
        (p, plan, a.insights(now))
    }

    /// The plan after a gap starts at 0 although 75 pulls since the gap are saved.
    #[test]
    fn rb_plan_after_gap() {
        let folder = Folder::new("rb-plan");
        let db = folder.open();
        let g = Game::Hk4e;
        refresh_of(&db, g, UID, day("2025-01-20"), run_of(g, UID, "301", day("2025-01-10"), 40, &[(5, "10000003")]), &ALL);
        refresh_of(&db, g, UID, day("2026-06-20"), run_of(g, UID, "301", day("2026-06-10"), 75, &[]), &ALL);
        show("75 pulls after a gap", &analysis(&db, g, UID), Pool::Character);
    }

    /// Star Rail: the collaboration list goes back 24 months, the others 12.
    #[test]
    fn rb_collab_24_months() {
        let g = Game::Hkrpg;
        let every = ["11", "12", "1", "21", "22", "2"];
        for with_collab in [false, true] {
            let folder = Folder::new(if with_collab { "rb-collab-1" } else { "rb-collab-0" });
            let db = folder.open();
            // One pull on the collaboration in July 2025; the last refresh in September 2025: lost, then 30 pulls.
            let collab = run_of(g, UID, "21", day("2025-07-20"), 1, &[]);
            let mut first = run_of(g, UID, "11", day("2025-09-10"), 31, &[(1, "1003")]);
            if with_collab { first.extend(collab.clone()); }
            refresh_of(&db, g, UID, day("2025-09-20"), first, &every);
            // Not saved by anybody: October 2025, the guaranteed 5★. Now is 20 December 2026; the server has 12 months,
            // and 24 of the collaboration.
            let mut second = run_of(g, UID, "11", day("2026-12-10"), 20, &[]);
            if with_collab { second.extend(collab); }
            refresh_of(&db, g, UID, day(Q), second, &every);
            show(&format!("collab pull {with_collab}"), &analysis(&db, g, UID), Pool::Character);
        }
    }

    /// A hole that a 4★ run proves only after a 5★ was already judged.
    #[test]
    fn rb_four_run_after_a_five() {
        let g = Game::Hk4e;
        // Jean (lost), 4★; then 3★ x4, HOLE, 3★ x3, a featured 5★, 3★ x 6: 13 without a 4★.
        let from = day("2024-01-01");
        let mut pulls = vec![
            row(g, UID, "301", from, 1, 8, 5, "10000003"),
            row(g, UID, "301", from + 60, 2, 8, 4, "10000021"),
        ];
        for n in 0..7 { pulls.push(row(g, UID, "301", from + 120 + n, 3 + n, 8, 3, "11301")); }
        pulls.push(row(g, UID, "301", from + 200, 20, 8, 5, "10000091"));
        for n in 0..6 { pulls.push(row(g, UID, "301", from + 300 + n, 30 + n, 8, 3, "11301")); }
        let folder = Folder::new("rb-four");
        let db = folder.open();
        save_file(&db, pulls);
        let (p, _, i) = show("4★ run of 13 around a 5★", &analysis(&db, g, UID), Pool::Character);
        let c = i.pools.iter().find(|x| x.pool == Pool::Character).unwrap();
        println!("     avg {:?} earliest {:?} featured {:?}", p.avg_five_pity, c.earliest.as_ref().map(|f| f.pity), c.featured.as_ref().map(|f| (f.wins, f.losses, f.guaranteed)));
    }

    /// Ten 3★ in a row cannot happen either.
    #[test]
    fn rb_ten_threes() {
        let g = Game::Hk4e;
        let from = day("2024-01-01");
        let mut pulls = vec![row(g, UID, "301", from, 1, 8, 5, "10000003"), row(g, UID, "301", from + 1, 2, 8, 4, "10000021")];
        for n in 0..12 { pulls.push(row(g, UID, "301", from + 120 + n, 3 + n, 8, 3, "11301")); }
        let folder = Folder::new("rb-ten");
        let db = folder.open();
        save_file(&db, pulls);
        show("12 times 3★ in a row", &analysis(&db, g, UID), Pool::Character);
    }

    /// The Departure Warp after its 50 pulls.
    #[test]
    fn rb_departure_over() {
        let g = Game::Hkrpg;
        let folder = Folder::new("rb-dep");
        let db = folder.open();
        let pulls = run_of(g, UID, "2", day("2026-10-01"), 50, &[(10, "1003")]);
        refresh_of(&db, g, UID, day(Q), pulls, &["11", "12", "1", "21", "22", "2"]);
        let a = analysis(&db, g, UID);
        let p = a.pity(day(Q)).into_iter().find(|p| p.pool == Pool::Beginner).unwrap();
        println!("departure finished: pity {} of {} at_least {} total {} rates[40]={:.3} rates[49]={}", p.pity, p.hard_pity, p.at_least, p.total, p.rates[40], p.rates[49]);
        let i = a.insights(day(Q));
        let d = i.pools.iter().find(|x| x.pool == Pool::Beginner).unwrap();
        println!("     luck {:?} expected_pity {:.1}", d.luck, d.expected_pity);
        println!("     pools shown on {Q}: {:?}", a.pity(day(Q)).iter().map(|p| p.pool).collect::<Vec<_>>());
    }

    /// The second half of the Beginners' Wish, without Noelle.
    #[test]
    fn rb_second_half_of_beginners() {
        let g = Game::Hk4e;
        let folder = Folder::new("rb-begin");
        let db = folder.open();
        let mut pulls = run_of(g, UID, "100", day("2026-01-05"), 10, &[]);
        pulls.extend(run_of(g, UID, "301", day("2026-02-01"), 60, &[(3, "10000125")]));
        refresh_of(&db, g, UID, day(Q), pulls, &ALL);
        let (_, _, i) = show("history from the second half", &analysis(&db, g, UID), Pool::Character);
        let c = i.pools.iter().find(|x| x.pool == Pool::Character).unwrap();
        println!("     luck {:?} avg {:?}", c.luck, c.avg_five_pity);
        show("  weapon", &analysis(&db, g, UID), Pool::Weapon);
    }

    /// A wish that could not be read by the newest refresh.
    #[test]
    fn rb_wish_not_read() {
        let g = Game::Hk4e;
        let folder = Folder::new("rb-unread");
        let db = folder.open();
        refresh_of(&db, g, UID, day("2026-03-10"), run_of(g, UID, "301", day("2026-03-01"), 31, &[(1, "10000003")]), &ALL);
        // Nine months later the character wish fails, the others are read.
        refresh_of(&db, g, UID, day(Q), run_of(g, UID, "200", day("2026-12-19"), 5, &[]), &["302", "200", "500", "100"]);
        show("character wish not read since March", &analysis(&db, g, UID), Pool::Character);
    }

    /// 100 pulls without a 5★, then a 5★.
    #[test]
    fn rb_hundred_without() {
        let g = Game::Hk4e;
        for (count, fives) in [(100usize, vec![]), (89, vec![]), (90, vec![]), (120, vec![(100usize, "10000091")])] {
            let folder = Folder::new("rb-hundred");
            let db = folder.open();
            let mut pulls = run_of(g, UID, "301", day("2024-01-01") - 7200, 1, &[(1, "10000003")]);
            pulls.extend(run_of(g, UID, "301", day("2024-01-01"), count, &fives));
            save_file(&db, pulls);
            show(&format!("lost, then {count} with {fives:?}"), &analysis(&db, g, UID), Pool::Character);
        }
    }

    /// A file of another tool that has Rescreening pulls as ordinary ones.
    #[test]
    fn rb_rescreening_in_a_file() {
        let g = Game::Nap;
        for (label, day_of, item) in [("Rescreening agent in 2", "2026-08-25", "1411"), ("the same before Custom Search", "2026-01-05", "1411")] {
            let folder = Folder::new("rb-rescreen");
            let db = folder.open();
            let pulls = run_of(g, UID, "2", day(day_of), 40, &[(3, "1591"), (30, item)]);
            let block = AccountPulls { game: g, uid: UID.into(), tz: 8, pulls };
            db.merge_many(&[block]).unwrap();
            show(label, &analysis(&db, g, UID), Pool::Character);
        }
    }

    /// The evening before 4.6 in America.
    #[test]
    fn rb_two_versions_at_once() {
        let g = Game::Hkrpg;
        let at = |time: &str| clock::parse(time).unwrap();
        for (label, time, item) in [("3 star", "2026-09-27 23:00:00", "20000"), ("Himeko", "2026-09-27 23:00:00", "1003"), ("4.6 Phase I", "2026-09-27 23:00:00", "1505"), ("4.5 Phase II", "2026-09-27 16:00:00", "1513"), ("3 star before", "2026-09-27 16:00:00", "20000"), ("3 star on 5 October", "2026-10-05 16:00:00", "20000")] {
            let rank = if item.starts_with('2') { 3 } else { 5 };
            let folder = Folder::new("rb-two");
            let db = folder.open();
            db.merge_many(&[AccountPulls { game: g, uid: UID.into(), tz: -5, pulls: vec![row(g, UID, "11", at(time), 1, -5, rank, item)] }]).unwrap();
            let a = analysis(&db, g, UID);
            let t = a.history();
            println!("{label} {time}: banner {:?} outcome {:?}", t.banners.iter().map(|b| b.name.clone()).collect::<Vec<_>>(), t.outcome);
        }
        let list = BannerSet::bundled();
        for id in ["hkrpg-character-version-4-5-phase-ii", "hkrpg-character-version-4-6-phase-i", "hkrpg-character-version-4-6-main-warp"] {
            let e = list.banners.iter().find(|b| b.id == id).unwrap();
            for zone in [-5, 1, 8] {
                let (from, to) = crate::banners::open_from_to(e, zone).unwrap();
                println!("{id} zone {zone}: {} to {} UTC", clock::format(from), clock::format(to));
            }
        }
    }

    /// One file, nothing for 29 months, and the game had forgotten everything in between.
    #[test]
    fn rb_silence_in_a_file() {
        let g = Game::Hk4e;
        let folder = Folder::new("rb-silence");
        let db = folder.open();
        let mut pulls = run_of(g, UID, "301", day("2024-01-05"), 6, &[(1, "10000003")]);
        pulls.extend(run_of(g, UID, "301", day("2026-06-05"), 6, &[]));
        db.merge_many(&[AccountPulls { game: g, uid: UID.into(), tz: 8, pulls }]).unwrap();
        show("29 months of silence in one file", &analysis(&db, g, UID), Pool::Character);
    }

    /// One pull of the Beginners' Wish is enough to be "from the first day".
    #[test]
    fn rb_one_beginner_pull() {
        let g = Game::Hk4e;
        let folder = Folder::new("rb-one");
        let db = folder.open();
        let mut pulls = run_of(g, UID, "100", day("2026-01-05"), 1, &[]);
        pulls.extend(run_of(g, UID, "301", day("2026-01-06"), 1, &[(1, "10000111")]));
        refresh_of(&db, g, UID, day(Q), pulls, &ALL);
        show("one beginner pull", &analysis(&db, g, UID), Pool::Character);
    }

    /// The clock of the PC is a year ahead at one refresh.
    #[test]
    fn rb_clock_ahead() {
        let g = Game::Hk4e;
        let folder = Folder::new("rb-clock");
        let db = folder.open();
        refresh_of(&db, g, UID, day("2027-06-01"), run_of(g, UID, "301", day("2024-01-01"), 11, &[(1, "10000003")]), &ALL);
        refresh_of(&db, g, UID, day(Q), run_of(g, UID, "301", day("2026-12-01"), 20, &[]), &ALL);
        show("clock was ahead once", &analysis(&db, g, UID), Pool::Character);
    }

    /// Star Rail keeps 12 months: the last Light Cone Warp was 13 months ago, refreshes 8 months ago and today.
    #[test]
    fn rb_quiet_wish() {
        let g = Game::Hkrpg;
        let every = ["11", "12", "1", "21", "22", "2"];
        for (label, other) in [("nothing else pulled for 6 months", "2026-07-10"), ("a character pull 7 months ago", "2026-05-20")] {
            let folder = Folder::new("rb-quiet");
            let db = folder.open();
            refresh_of(&db, g, UID, day("2026-04-20"), run_of(g, UID, "12", day("2025-11-20"), 31, &[(1, "23000")]), &every);
            refresh_of(&db, g, UID, day(Q), run_of(g, UID, "11", day(other), 5, &[]), &every);
            show(label, &analysis(&db, g, UID), Pool::Weapon);
        }
    }
}
