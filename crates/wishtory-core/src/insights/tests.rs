use super::*;
use crate::{
    analysis::tests::{pull, quiet_day, read, read_covered},
    models::{Game, Pull},
};

fn history(game: Game, wish: &str, ranks: impl IntoIterator<Item = u8>) -> Vec<Pull> {
    ranks
        .into_iter()
        .enumerate()
        .map(|(n, rank)| {
            let item = match rank {
                5 => "10000003",
                4 => "10000021",
                _ => "11301",
            };
            pull(game, wish, n, rank, item)
        })
        .collect()
}

fn of_pool(pools: &[PoolPity], pool: Pool) -> &PoolPity {
    pools.iter().find(|p| p.pool == pool).unwrap()
}

/// Every number in a value, to find one that is not finite: JSON has no word for those and writes null.
fn no_strange_numbers(value: &serde_json::Value, nullable: &[&str], path: &str) {
    match value {
        serde_json::Value::Array(list) => {
            for v in list {
                no_strange_numbers(v, nullable, path);
            }
        }
        serde_json::Value::Object(fields) => {
            for (key, v) in fields {
                no_strange_numbers(v, nullable, key);
            }
        }
        serde_json::Value::Null => assert!(nullable.contains(&path), "{path} is null"),
        _ => {}
    }
}

#[test]
fn the_newest_stars_come_first_and_the_rest_on_request() {
    let pulls = history(
        Game::Hk4e,
        "301",
        (1..=5000).map(|i| if i % 3 == 0 { 5 } else { 4 }),
    );
    let a = read(Game::Hk4e, &pulls);
    let pools = a.pity(quiet_day());
    let c = of_pool(&pools, Pool::Character);
    assert_eq!((c.recent_fives.len(), c.recent_fours.len()), (50, 20));
    assert_eq!((c.five_stars, c.four_stars, c.total), (1666, 3334, 5000));
    let fives = a.stars(Pool::Character, 5).unwrap().fives;
    let fours = a.stars(Pool::Character, 4).unwrap().fours;
    assert_eq!((fives.len(), fours.len()), (1666, 3334));
    // The ones sent are the newest, newest first, with the same pity and result.
    for (sent, all) in c.recent_fives.iter().zip(fives.iter().rev()) {
        assert_eq!(
            (sent.pity, &sent.time, sent.outcome),
            (all.pity, &all.time, all.outcome)
        );
    }
    assert_eq!(c.recent_fours[0].time, fours[fours.len() - 1].time);
    assert!(a.stars(Pool::Character, 3).is_err());
    assert!(a.stars(Pool::Weapon, 5).unwrap().fives.is_empty());
}

#[test]
fn a_counter_says_what_the_interface_needs_to_draw_it() {
    let mut pulls = history(Game::Hk4e, "301", [5, 3, 4, 3, 5, 3, 3, 4, 3]);
    let mut weapon = pull(Game::Hk4e, "302", 9, 4, "11401");
    weapon.item_type = "Weapon".into();
    pulls.push(weapon);
    let pools = read(Game::Hk4e, &pulls).pity(quiet_day());
    let c = of_pool(&pools, Pool::Character);
    assert_eq!(
        (c.pity, c.four_pity, &c.current_fours[..]),
        (4, 1, &[3][..])
    );
    assert_eq!(
        (c.hard_pity, c.soft_pity, c.featured_odds),
        (90, Some(74), Some(55.0))
    );
    assert_eq!((c.guaranteed, c.incomplete), (Some(true), false));
    assert_eq!((c.avg_five_pity, c.avg_four_pity), (Some(4.0), Some(5.0)));
    assert_eq!(c.rates.len(), 90);
    let four = &c.recent_fours[0];
    assert_eq!(
        (four.item_id.as_str(), four.name.as_str(), four.is_character),
        ("10000021", "Amber", true)
    );
    assert!(!of_pool(&pools, Pool::Weapon).recent_fours[0].is_character);
}

#[test]
fn the_history_is_newest_first_with_every_item_and_banner_once() {
    let mut pulls = history(Game::Hk4e, "301", [3, 3, 4, 5, 3]);
    pulls[1].gacha_type = "400".into();
    let mut odd = pull(Game::Hk4e, "777", 5, 3, "11301");
    odd.time = "2024-01-01 00:05:00".into();
    pulls.push(odd);
    let a = read(Game::Hk4e, &pulls);
    let t = a.history();
    assert_eq!(t.id, ["6", "5", "4", "3", "2", "1"]);
    assert_eq!(t.items.len(), 3);
    for column in [
        t.time.len(),
        t.item.len(),
        t.banner.len(),
        t.pity.len(),
        t.outcome.len(),
    ] {
        assert_eq!(column, 6);
    }
    assert_eq!(t.pity, [None, None, Some(4), Some(3), None, None]);
    assert_eq!(t.items[t.item[2] as usize].name, "Jean");
    assert_eq!(t.items[t.item[0] as usize].kind, Kind::Weapon);
    let labels: Vec<_> = t
        .banners
        .iter()
        .map(|b| (b.pool, b.pool_label.as_str()))
        .collect();
    assert_eq!(
        labels[0],
        (None, "777"),
        "a wish type nobody knows keeps its number"
    );
    assert!(
        labels[1..]
            .iter()
            .all(|l| *l == (Some(Pool::Character), "Character"))
    );
    let name = t.banners[t.banner[3] as usize].name.as_deref();
    assert!(name.is_none_or(|n| !n.contains('·')), "{name:?}");
}

#[test]
fn insights_add_up() {
    // Two days, then nothing for a month, then one more pull.
    let mut pulls = history(Game::Hk4e, "301", [5, 3, 4, 5, 5, 3, 4]);
    for p in &mut pulls[3..6] {
        p.time.replace_range(..10, "2024-01-02");
    }
    pulls[6].time = "2024-03-05 12:00:00".into();
    let i = read(Game::Hk4e, &pulls).insights(quiet_day());
    assert_eq!((i.total, i.five_stars, i.four_stars), (7, 3, 2));
    assert_eq!(
        (i.first.as_deref(), i.last.as_deref()),
        (Some("2024-01-01 00:00:00"), Some("2024-03-05 12:00:00"))
    );
    let day = i.busiest_day.unwrap();
    assert_eq!(
        (day.day.as_str(), day.pulls),
        ("2024-01-01", 3),
        "of equals, the first"
    );
    let months: Vec<_> = i
        .months
        .iter()
        .map(|m| (m.month.as_str(), m.pulls, m.five_stars, m.four_stars))
        .collect();
    assert_eq!(
        months,
        [
            ("2024-01", 6, 3, 1),
            ("2024-02", 0, 0, 0),
            ("2024-03", 1, 0, 1)
        ]
    );
    let owned: Vec<_> = i
        .collection
        .iter()
        .map(|o| (o.name.as_str(), o.rank, o.count))
        .collect();
    assert_eq!(owned, [("Jean", 5, 3), ("Amber", 4, 2)]);
    assert_eq!(i.collection[1].last, "2024-03-05 12:00:00");

    let c = i.pools.iter().find(|p| p.pool == Pool::Character).unwrap();
    // The first run may have begun before the history, so two runs count: 3 pulls and 1.
    assert_eq!(
        (
            c.histogram[0],
            c.histogram[2],
            c.histogram.iter().sum::<u32>()
        ),
        (1, 1, 2)
    );
    assert_eq!(c.avg_five_pity, Some(2.0));
    assert_eq!(c.earliest.as_ref().map(|f| f.pity), Some(1));
    assert_eq!(c.latest.as_ref().map(|f| f.pity), Some(3));
    assert!(c.luck.is_none(), "7 pulls say nothing about luck");
    assert!((c.expected_pity - 62.5).abs() < 0.01);
    let f = c.featured.as_ref().unwrap();
    assert_eq!((f.wins, f.losses, f.guaranteed), (0, 3, 0));
    assert_eq!(
        f.streak.as_ref().map(|s| (s.kind, s.length)),
        Some((StreakKind::Loss, 3))
    );
    assert!((f.odds - 50.0).abs() < 1e-9, "the odds of January 2024");
}

#[test]
fn a_record_is_measured_against_the_odds_of_its_own_time() {
    // Half of these tosses were made before Capturing Radiance.
    let mut pulls = history(Game::Hk4e, "301", [5, 5, 5, 5]);
    for p in &mut pulls[2..] {
        p.time.replace_range(..10, "2025-06-01");
    }
    let record = |pulls: &[Pull]| {
        let i = read(Game::Hk4e, pulls).insights(quiet_day());
        let c = i
            .pools
            .into_iter()
            .find(|p| p.pool == Pool::Character)
            .unwrap();
        c.featured.unwrap()
    };
    assert!((record(&pulls).odds - 52.5).abs() < 1e-9);
    assert!((record(&pulls[2..]).odds - 55.0).abs() < 1e-9);
    assert!((record(&[]).odds - 55.0).abs() < 1e-9);
}

#[test]
fn luck_is_measured_where_the_counter_is_known() {
    let luck = |wish: &[(&str, Vec<u8>)]| {
        let mut pulls = Vec::new();
        for (wish, ranks) in wish {
            for (n, p) in history(Game::Hk4e, wish, ranks.iter().copied())
                .into_iter()
                .enumerate()
            {
                let at = pulls.len();
                assert!(n <= at);
                let mut p = p;
                p.id = (at + 1).to_string();
                p.time = pull(Game::Hk4e, wish, at, 3, "").time;
                pulls.push(p);
            }
        }
        let i = read(Game::Hk4e, &pulls).insights(quiet_day());
        let c = i.pools.into_iter().find(|p| p.pool == Pool::Character);
        c.unwrap().luck
    };
    let used = |luck: Option<Luck>| luck.map(|l| (l.pulls, l.fives));
    let start = || ("100", vec![3]);
    // From the account's first day every pull counts.
    assert!(luck(&[start(), ("301", ranks(49, &[]))]).is_none());
    let unlucky = luck(&[start(), ("301", ranks(85, &[]))]).unwrap();
    assert!(unlucky.percentile < 0.05);
    assert_eq!(used(Some(unlucky)), Some((85, 0)));
    let lucky = luck(&[start(), ("301", ranks(60, &[5, 6]))]).unwrap();
    assert!(lucky.percentile > 0.95);
    // A history that begins in the middle: how far the counter was is unknown, so it is measured from the first 5★.
    assert!(luck(&[("301", ranks(85, &[]))]).is_none());
    assert!(luck(&[("301", ranks(85, &[40]))]).is_none(), "45 pulls");
    let later = luck(&[("301", ranks(150, &[40, 110]))]);
    assert_eq!(used(later), Some((110, 1)));
    // A 5★ is missing at the end. What came before the last whole stretch still counts, the broken one does not.
    assert!(luck(&[start(), ("301", ranks(120, &[]))]).is_none());
}

/// The rule the numbers rest on, for a player whose counter was anywhere when the saved history begins.
#[test]
fn an_average_player_gets_an_average_luck_whatever_the_history_begins_with() {
    let odds = PoolOdds::of(
        Game::Hk4e,
        Pool::Character,
        crate::rules::RuleSet::bundled().game(Game::Hk4e),
    )
    .unwrap();
    // A small generator of random numbers (xorshift), so the test is the same every time.
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut chance = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        #[allow(clippy::cast_precision_loss, reason = "a random number from 0 to 1")]
        let of_one = (state >> 11) as f64 / (1u64 << 53) as f64;
        of_one
    };
    let (mut sum, mut players) = (0.0, 0u32);
    for _ in 0..400 {
        // 500 pulls nobody saved, then the 300 a server still lists.
        let mut pity = 0usize;
        let mut fives = Vec::new();
        for _ in 0..800 {
            let five = chance() < odds.rates[pity];
            pity = if five { 0 } else { pity + 1 };
            fives.push(five);
        }
        let i = read(
            Game::Hk4e,
            &history(
                Game::Hk4e,
                "301",
                with_fours(fives.into_iter()).split_off(500),
            ),
        )
        .insights(quiet_day());
        let pool = i.pools.iter().find(|p| p.pool == Pool::Character).unwrap();
        if let Some(luck) = &pool.luck {
            sum += luck.percentile;
            players += 1;
        }
    }
    let average = sum / f64::from(players);
    assert!(players > 390, "{players}");
    assert!((average - 0.5).abs() < 0.03, "{average}");
}

#[test]
fn accounts_with_next_to_nothing_get_true_numbers_and_no_nan() {
    let nullable = [
        "soft_pity",
        "guaranteed",
        "featured_odds",
        "avg_five_pity",
        "avg_four_pity",
        "complete_to",
        "outcome",
        "first",
        "last",
        "busiest_day",
        "luck",
        "featured",
        "earliest",
        "latest",
        "streak",
        "pool",
        "name",
        "pity",
    ];
    let cases = [
        vec![],
        history(Game::Hk4e, "301", [3]),
        history(Game::Hk4e, "301", [5]),
        history(Game::Hk4e, "301", [3; 70]),
        history(Game::Hk4e, "301", [3; 500]),
    ];
    for pulls in cases {
        let a = read(Game::Hk4e, &pulls);
        let (pity, insights, table) = (a.pity(quiet_day()), a.insights(quiet_day()), a.history());
        assert_eq!(pity.len(), 4, "the pools that are always open are shown");
        assert_eq!(insights.total as usize, pulls.len());
        assert_eq!(table.id.len(), pulls.len());
        assert_eq!(insights.first.is_some(), !pulls.is_empty());
        for value in [
            serde_json::to_value(&pity).unwrap(),
            serde_json::to_value(&insights).unwrap(),
            serde_json::to_value(&table).unwrap(),
        ] {
            no_strange_numbers(&value, &nullable, "");
        }
        let plan = a.plan(Pool::Character, 1).unwrap();
        assert!((plan.cdf[plan.cdf.len() - 1] - 1.0).abs() < 1e-12);
    }
}

#[test]
fn a_plan_starts_from_the_accounts_own_counter() {
    let a = read(Game::Hk4e, &history(Game::Hk4e, "301", [5, 3, 3]));
    let plan = a.plan(Pool::Character, 2).unwrap();
    assert_eq!(
        (plan.pity, plan.guaranteed, plan.featured),
        (2, Some(true), true)
    );
    // 88 pulls to the guaranteed one, then 90 and 90.
    assert_eq!(plan.cdf.len(), 88 + 180 + 1);
    let standard = a.plan(Pool::Standard, 1).unwrap();
    assert_eq!((standard.featured, standard.cdf.len()), (false, 91));
    for copies in [0, 8] {
        assert!(a.plan(Pool::Character, copies).is_err());
    }
    // Nothing on the Beginners' Wish is certain, and this game has no Bangboo.
    assert!(a.plan(Pool::Beginner, 1).is_err());
    assert!(a.plan(Pool::Bangboo, 1).is_err());
    let of = |found: Result<PullPlan, AppError>| found.unwrap_err().to_string();
    assert!(of(a.plan(Pool::Beginner, 1)).contains("no pull of it is certain"));
    assert!(of(a.plan(Pool::Bangboo, 1)).contains("does not have that wish"));
}

/// As many pulls as asked for, with a 5★ on those named and a 4★ on every tenth pull after the last one, as the games
/// give them.
fn ranks(count: usize, fives: &[usize]) -> Vec<u8> {
    with_fours((1..=count).map(|n| fives.contains(&n)))
}

fn with_fours(is_five: impl Iterator<Item = bool>) -> Vec<u8> {
    let mut since = 0;
    let rank = |five: bool| {
        since += 1;
        match (five, since) {
            (true, _) => 5,
            (false, 10..) => {
                since = 0;
                4
            }
            _ => 3,
        }
    };
    is_five.map(rank).collect()
}

#[test]
fn a_plan_starts_from_what_is_proven_when_pulls_are_missing() {
    let read = |wish: &str, ranks: Vec<u8>| read(Game::Hk4e, &history(Game::Hk4e, wish, ranks));
    // 95 pulls without a 5★ up to the end of the guarantee: one is missing among them, and five came after that.
    for (wish, pool, longest) in [
        ("200", Pool::Standard, 84),
        ("301", Pool::Character, 84 + 90),
    ] {
        let a = read(wish, ranks(95, &[]));
        let plan = a.plan(pool, 1).unwrap();
        assert_eq!((plan.pity, plan.incomplete, plan.at_least), (6, true, true));
        assert_eq!(of_pool(&a.pity(quiet_day()), pool).pity, plan.pity);
        assert_eq!(plan.guaranteed, None);
        assert_eq!(plan.cdf.len(), longest + 1, "{pool:?}");
    }
    // Two parts with a silence between them that nobody has read. The 75 pulls after it are proven, so a 5★ is at most
    // fifteen away.
    let mut pulls = history(Game::Hk4e, "301", ranks(85, &[1]));
    for pull in &mut pulls[10..] {
        pull.time.replace_range(..10, "2026-06-01");
    }
    let covered = [
        ("301", "2023-06-01 00:00:00", "2024-01-02 00:00:00"),
        ("301", "2025-12-01 00:00:00", "2026-06-02 00:00:00"),
    ];
    let plan = read_covered(Game::Hk4e, &pulls, &covered)
        .plan(Pool::Character, 1)
        .unwrap();
    assert_eq!(
        (plan.pity, plan.incomplete, plan.at_least),
        (75, true, true)
    );
    assert_eq!((plan.guaranteed, plan.cdf.len()), (None, 15 + 90 + 1));
    assert!(plan.cdf[1] > 0.05, "{}", plan.cdf[1]);
    // A history that begins in the middle: the counter is at least this, and nobody knows about a guarantee. It is
    // planned as if there were none.
    let plan = read("301", ranks(40, &[]))
        .plan(Pool::Character, 1)
        .unwrap();
    assert_eq!(
        (plan.pity, plan.incomplete, plan.at_least, plan.guaranteed),
        (40, false, true, None)
    );
    assert_eq!(plan.cdf.len(), 50 + 90 + 1);
    // Known again after the next 5★.
    let plan = read("301", ranks(100, &[97]))
        .plan(Pool::Character, 1)
        .unwrap();
    assert_eq!(
        (plan.pity, plan.incomplete, plan.at_least, plan.guaranteed),
        (3, false, false, Some(true))
    );
}

#[test]
fn a_plan_for_a_genshin_weapon_is_about_the_one_on_the_path() {
    let mut pulls = history(Game::Hk4e, "302", ranks(61, &[1]));
    let plan = |pulls: &[Pull]| read(Game::Hk4e, pulls).plan(Pool::Weapon, 1).unwrap();
    // The first 5★ was a permanent weapon: a featured one is certain, but half of those are the other one.
    pulls[0].item_id = "15501".into();
    let lost = plan(&pulls);
    assert_eq!((lost.pity, lost.guaranteed), (60, Some(true)));
    assert!((lost.cdf[20] - 0.54).abs() < 0.01, "{}", lost.cdf[20]);
    assert!(lost.cdf[99] < 1.0);
    assert_eq!(lost.cdf.len(), 100 + 1);
    let fresh = plan(&[]);
    assert!((fresh.cdf[80] - 0.51).abs() < 0.01, "{}", fresh.cdf[80]);
    assert_eq!((fresh.cdf.len(), fresh.most_copies), (160 + 1, 7));
}

#[test]
fn the_departure_warp_is_planned_for_its_one_certain_five_star() {
    let plan = |ranks: Vec<u8>, copies| {
        let a = read(Game::Hkrpg, &history(Game::Hkrpg, "2", ranks));
        a.plan(Pool::Beginner, copies)
    };
    let open = plan(ranks(20, &[]), 1).unwrap();
    assert_eq!((open.cdf.len(), open.most_copies), (30 + 1, 1));
    let error = |found: Result<PullPlan, AppError>| found.unwrap_err().to_string();
    assert!(error(plan(ranks(20, &[]), 2)).contains("only one 5★"));
    assert!(error(plan(ranks(20, &[]), 0)).contains("only one 5★"));
    assert!(error(plan(ranks(20, &[7]), 1)).contains("nothing left to plan"));
    assert!(error(plan(ranks(50, &[50]), 1)).contains("nothing left to plan"));
}

#[test]
fn highlights_are_the_new_five_stars_with_their_result() {
    let a = read(Game::Hk4e, &history(Game::Hk4e, "301", [5, 4, 3, 5]));
    let found = a.highlights(&["2", "3", "4"].into());
    assert_eq!(found.len(), 1);
    assert_eq!(
        (found[0].name.as_str(), found[0].pity, found[0].outcome),
        ("Jean", Some(3), Some(Outcome::Loss))
    );
}

#[test]
fn history_of_50k_pulls_is_columns_and_under_4_mb() {
    // One object per pull would be 14 MB.
    let pulls: Vec<Pull> = (0..50_000)
        .map(|n| {
            let mut p = pull(
                Game::Hk4e,
                "301",
                n,
                3,
                ["11301", "12301", "13303", "15301"][n % 4],
            );
            p.id = format!("17{n:017}");
            if n % 9 == 0 {
                (p.rank_type, p.item_id) = (4, "10000021".into());
            }
            if n % 73 == 0 {
                (p.rank_type, p.item_id) = (5, "10000003".into());
            }
            p
        })
        .collect();
    let table = read(Game::Hk4e, &pulls).history();
    let json = serde_json::to_string(&table).unwrap();
    assert!(json.len() < 4_000_000, "{} bytes", json.len());
    assert!(table.items.len() <= 6);
}

#[test]
fn a_counter_says_up_to_when_it_knows_its_wish() {
    let pulls = history(Game::Hk4e, "301", [5, 3, 3]);
    let covered = [
        ("301", "2023-06-01 00:00:00", "2024-03-10 08:00:00"),
        ("200", "2023-06-01 00:00:00", "2024-12-24 18:30:00"),
    ];
    let pools = read_covered(Game::Hk4e, &pulls, &covered).pity(quiet_day());
    let up_to = |pool| of_pool(&pools, pool).complete_to.clone();
    // The refresh of December could read the other wish only.
    assert_eq!(
        up_to(Pool::Character).as_deref(),
        Some("2024-03-10 08:00:00")
    );
    assert_eq!(
        up_to(Pool::Standard).as_deref(),
        Some("2024-12-24 18:30:00")
    );
    assert_eq!(up_to(Pool::Weapon), None, "nobody has ever looked");
}
