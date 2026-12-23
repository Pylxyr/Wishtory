use super::*;
use crate::{
    analysis::tests::{pull, quiet_day, read},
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
fn luck_is_left_out_where_it_cannot_be_told() {
    let luck = |ranks: Vec<u8>| {
        let i = read(Game::Hk4e, &history(Game::Hk4e, "301", ranks)).insights(quiet_day());
        let c = i
            .pools
            .into_iter()
            .find(|p| p.pool == Pool::Character)
            .unwrap();
        c.luck
    };
    assert!(luck(vec![3; 49]).is_none());
    let unlucky = luck(vec![3; 85]).unwrap();
    assert!(unlucky.percentile < 0.05);
    let mut lucky = vec![3; 60];
    lucky[5] = 5;
    lucky[6] = 5;
    assert!(luck(lucky).unwrap().percentile > 0.95);
    assert!(luck(vec![3; 120]).is_none(), "a gap");
}

#[test]
fn accounts_with_next_to_nothing_get_true_numbers_and_no_nan() {
    let nullable = [
        "soft_pity",
        "guaranteed",
        "featured_odds",
        "avg_five_pity",
        "avg_four_pity",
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
    assert_eq!((plan.pity, plan.guaranteed, plan.featured), (2, true, true));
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
    // A counter past the guarantee comes from a gap in the history.
    let a = read(Game::Hk4e, &history(Game::Hk4e, "301", [3; 200]));
    assert_eq!(a.plan(Pool::Character, 1).unwrap().pity, 89);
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
