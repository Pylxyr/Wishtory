use super::*;
use crate::{catalog::Catalog, db::SavedPull, insights::PoolPity, models::Pull};
use std::sync::Arc;

/// `id`, wish type, rank and item id; one pull a minute from 2024-01-01 on.
type Row<'a> = (&'a str, u8, &'a str);

pub fn pull(game: Game, wish_type: &str, n: usize, rank: u8, item_id: &str) -> Pull {
    Pull {
        id: (n + 1).to_string(),
        game: game.as_str().into(),
        uid: "1".into(),
        gacha_type: wish_type.into(),
        gacha_id: String::new(),
        item_id: item_id.into(),
        name: format!("name of {item_id}"),
        item_type: "Character".into(),
        rank_type: rank,
        time: clock::format(
            clock::parse("2024-01-01 00:00:00").unwrap() + 60 * i64::try_from(n).unwrap(),
        ),
        lang: "en-us".into(),
        count: 1,
    }
}

pub fn read_with(game: Game, pulls: &[Pull], banners: &BannerSet, rules: &RuleSet) -> Analysis {
    let names = Names::new(Arc::new(Catalog::bundled()));
    let data = GameData {
        names: &names,
        banners,
        rules,
    };
    Analysis::new(SavedAccount::of(&names, game, 8, pulls), data)
}

pub fn read(game: Game, pulls: &[Pull]) -> Analysis {
    read_with(game, pulls, &BannerSet::bundled(), &RuleSet::bundled())
}

/// A history with places where pulls may be missing: `(wish type, from, to)` are the times without a gap.
pub fn read_covered(game: Game, pulls: &[Pull], covered: &[(&str, &str, &str)]) -> Analysis {
    let names = Names::new(Arc::new(Catalog::bundled()));
    let mut account = SavedAccount::of(&names, game, 8, pulls);
    account.coverage = covered
        .iter()
        .map(|(wish_type, from, to)| Stretch {
            wish_type: (*wish_type).into(),
            from: clock::parse(from).unwrap(),
            to: clock::parse(to).unwrap(),
        })
        .collect();
    let data = GameData {
        names: &names,
        banners: &BannerSet::bundled(),
        rules: &RuleSet::bundled(),
    };
    Analysis::new(account, data)
}

/// A history in which the pulls with the same number are of one second. `(number, rank, item id)`, on Genshin's
/// character banner; `change` is what differs from the game's own complete list.
fn of_seconds(rows: &[(usize, u8, &str)], change: impl Fn(usize, &mut SavedPull)) -> Analysis {
    let pulls: Vec<Pull> = (rows.iter().enumerate())
        .map(|(at, (second, rank, item))| Pull {
            id: (at + 1).to_string(),
            ..pull(Game::Hk4e, "301", *second, *rank, item)
        })
        .collect();
    let names = Names::new(Arc::new(Catalog::bundled()));
    let mut account = SavedAccount::of(&names, Game::Hk4e, 8, &pulls);
    for (at, pull) in account.pulls.iter_mut().enumerate() {
        change(at, pull);
    }
    let data = GameData {
        names: &names,
        banners: &BannerSet::bundled(),
        rules: &RuleSet::bundled(),
    };
    Analysis::new(account, data)
}

fn five_average(run: &PoolRun) -> Option<f64> {
    run.average_five(run.odds.as_ref().unwrap()).0
}

fn of_rows(game: Game, rows: &[Row<'_>]) -> Analysis {
    let pulls: Vec<Pull> = rows
        .iter()
        .enumerate()
        .map(|(n, (wish, rank, item))| pull(game, wish, n, *rank, item))
        .collect();
    read(game, &pulls)
}

/// A moment of the bundled banner list in which no collaboration and no rerun channel is open.
pub fn quiet_day() -> i64 {
    clock::parse("2025-06-10 00:00:00").unwrap()
}

fn shown_at(a: &Analysis, now: i64) -> Vec<Pool> {
    a.counters(now).map(|(run, _)| run.pool).collect()
}

fn outcomes(analysis: &Analysis, pool: Pool) -> Vec<Option<Outcome>> {
    let run = analysis.run(pool).unwrap();
    run.fives
        .iter()
        .map(|s| analysis.pulls[s.pull].outcome)
        .collect()
}

const JEAN: &str = "10000003";
const NOELLE: &str = "10000034";
/// Navia, whose banner ran on the day of these pulls.
const LIMITED: &str = "10000091";
const NEVER: Option<Outcome> = None;
const WIN: Option<Outcome> = Some(Outcome::Win);
const LOSS: Option<Outcome> = Some(Outcome::Loss);
const SURE: Option<Outcome> = Some(Outcome::Guaranteed);

#[test]
fn counts_pity_and_fifty_fifty() {
    // 3 pulls, a standard-pool 5* (loses 50/50), then 2 more pulls.
    let a = of_rows(
        Game::Hk4e,
        &[
            ("301", 3, "a"),
            ("301", 4, "b"),
            ("301", 5, JEAN),
            ("301", 3, "c"),
            ("301", 3, "d"),
        ],
    );
    let run = a.run(Pool::Character).unwrap();
    assert_eq!(
        (run.pity, run.total, run.fives.len(), run.fours.len()),
        (2, 5, 1, 1)
    );
    assert_eq!(run.guaranteed, Some(true));
    assert_eq!(outcomes(&a, Pool::Character), [LOSS]);
    assert_eq!(
        a.pulls.iter().map(|p| p.pity).collect::<Vec<_>>(),
        [None, Some(2), Some(3), None, None]
    );
}

#[test]
fn a_loss_makes_the_next_one_certain_and_the_one_after_that_open() {
    for (game, wish, pool, lost, featured) in [
        (Game::Hk4e, "301", Pool::Character, JEAN, LIMITED),
        (Game::Hkrpg, "11", Pool::Character, "1003", "1212"),
        // Skyward Harp, then featured bows. A featured weapon counts as a win even when it is not the one chosen on
        // the Epitomized Path.
        (Game::Hk4e, "302", Pool::Weapon, "15501", "12512"),
        (Game::Hkrpg, "12", Pool::Weapon, "23013", "23020"),
        (Game::Nap, "2", Pool::Character, "1181", "1391"),
        (Game::Nap, "3", Pool::Weapon, "14102", "14139"),
        // The collaboration warps know a loss too.
        (Game::Hkrpg, "21", Pool::Collab, "1003", "1014"),
        (Game::Hkrpg, "22", Pool::CollabWeapon, "23013", "23045"),
    ] {
        let a = of_rows(
            game,
            &[
                (wish, 5, featured), // won or guaranteed: a history that starts here cannot say
                (wish, 5, lost),
                (wish, 5, featured),
                (wish, 5, featured),
            ],
        );
        assert_eq!(
            outcomes(&a, pool),
            [NEVER, LOSS, SURE, WIN],
            "{game:?} {pool:?}"
        );
        assert_eq!(a.run(pool).unwrap().guaranteed, Some(false));
    }
}

#[test]
fn blade_beside_two_other_warps_was_won_lost_or_guaranteed_as_far_as_the_history_shows() {
    // His own warp was open beside those of Firefly and Jingliu, which could give him as a lost one.
    let of = |rows: &[(&str, &str, &str)]| {
        let row = |(n, (time, item, gacha_id)): (usize, &(&str, &str, &str))| Pull {
            time: format!("2025-{time} 12:00:00"),
            gacha_id: (*gacha_id).into(),
            ..pull(Game::Hkrpg, "11", n, 5, item)
        };
        let pulls: Vec<Pull> = rows.iter().enumerate().map(row).collect();
        let a = read(Game::Hkrpg, &pulls);
        let guaranteed = a.run(Pool::Character).unwrap().guaranteed;
        (outcomes(&a, Pool::Character), guaranteed)
    };
    let (himeko, hysilens) = (("06-10", "1003", ""), ("08-14", "1410", ""));
    // After a lost one nothing but the featured one comes.
    let blade = ("07-25", "1205", "");
    assert_eq!(of(&[himeko, blade]), (vec![LOSS, SURE], Some(false)));
    assert_eq!(
        of(&[himeko, blade, hysilens]),
        (vec![LOSS, SURE, WIN], Some(false))
    );
    // Else he can be either, and nobody knows what the next one is.
    let jingliu = ("07-24", "1212", "");
    assert_eq!(
        of(&[himeko, jingliu, blade]),
        (vec![LOSS, SURE, NEVER], None)
    );
    // Firefly from the same warp shows that it was hers.
    let of_firefly = [
        ("07-24", "1310", "2085"),
        ("07-25", "1205", "2085"),
        ("07-26", "1310", "2085"),
    ];
    assert_eq!(
        of(&[&[himeko][..], &of_firefly].concat()),
        (vec![LOSS, SURE, LOSS, SURE], Some(false))
    );
}

#[test]
fn a_history_from_the_first_day_knows_that_nothing_was_guaranteed() {
    let since = [("301", 3, "a"), ("301", 5, LIMITED)];
    let a = of_rows(Game::Hk4e, &[&poor("100", 20)[..], &since].concat());
    assert_eq!(outcomes(&a, Pool::Character), [WIN]);
    let run = a.run(Pool::Character).unwrap();
    assert!(run.fives[0].whole, "and that the first run is all there");
}

/// So many pulls of a wish without a 5★, with a 4★ in every ten.
fn poor(wish: &str, count: usize) -> Vec<Row<'_>> {
    let rank = |n| if n % 10 == 9 { 4 } else { 3 };
    (0..count).map(|n| (wish, rank(n), "a")).collect()
}

#[test]
fn only_all_of_the_beginners_pulls_prove_the_first_day() {
    // Whoever made ten long ago and the rest today has only those of today in the game's list.
    for (game, beginner, all, other) in
        [(Game::Hk4e, "100", 20, "301"), (Game::Hkrpg, "2", 50, "11")]
    {
        let of = |count: usize| of_rows(game, &[poor(beginner, count), poor(other, 5)].concat());
        for count in [1, 10, all - 1] {
            let a = of(count);
            let run = a.run(Pool::Character).unwrap();
            assert_eq!((run.guaranteed, run.at_least), (None, true), "{count}");
        }
        let a = of(all);
        let run = a.run(Pool::Character).unwrap();
        assert_eq!((run.guaranteed, run.at_least), (Some(false), false));
    }
    // The first ten of Genshin always hold Noelle, but the second ten can give her too.
    let mut rows = poor("100", 10);
    rows[9].2 = NOELLE;
    let a = of_rows(Game::Hk4e, &[rows, poor("301", 5)].concat());
    let run = a.run(Pool::Character).unwrap();
    assert_eq!((run.guaranteed, run.at_least), (None, true));
    // Ten of them that two sources spelled differently are still ten.
    let mut pulls: Vec<Pull> = (0..21)
        .map(|n| pull(Game::Hk4e, "100", n, 3, "a"))
        .collect();
    for n in 1..20 {
        pulls[n].time = pulls[0].time.clone();
    }
    pulls[20].gacha_type = "301".into();
    let a = read(Game::Hk4e, &pulls);
    assert!(a.run(Pool::Character).unwrap().at_least);
}

#[test]
fn the_departure_warp_has_no_counter_once_it_is_over() {
    // It closes after its 50 pulls, and one 5★ is all it promises.
    let shows = |rows: &[Row<'_>]| {
        let a = of_rows(Game::Hkrpg, rows);
        assert!(a.run(Pool::Beginner).unwrap().total > 0);
        shown_at(&a, quiet_day()).contains(&Pool::Beginner)
    };
    assert!(shows(&poor("2", 49)));
    assert!(!shows(&poor("2", 50)));
    assert!(!shows(&[&poor("2", 20)[..], &[("2", 5, "1003")]].concat()));
    // What was pulled there is part of the insights all the same.
    let insights = of_rows(Game::Hkrpg, &poor("2", 50)).insights(quiet_day());
    let departure = insights.pools.iter().find(|p| p.pool == Pool::Beginner);
    assert_eq!(departure.unwrap().total, 50);
}

#[test]
fn an_item_is_recognised_in_any_language_and_without_an_id() {
    // A game that runs in Japanese, saved before ids were filled in.
    for (game, wish, rank_five) in [
        (Game::Hk4e, "301", "ディルック"),
        (Game::Hk4e, "301", "Diluc"),
        (Game::Hk4e, "302", "Amos\u{2019} Bow"), // typographic apostrophe
        (Game::Hkrpg, "11", "Clara"),
        (Game::Hkrpg, "12", "time waits for no one"),
        (Game::Nap, "3", "Weeping Cradle"),
    ] {
        let mut p = pull(game, wish, 0, 5, "");
        p.name = rank_five.into();
        let a = read(game, &[p]);
        assert_eq!(a.pulls[0].outcome, LOSS, "{rank_five}");
        assert!(!a.items[0].item_id.is_empty());
    }
    // Paimon.moe's own keys as well.
    let a = of_rows(Game::Hk4e, &[("301", 5, "tighnari")]);
    assert_eq!(a.pulls[0].outcome, LOSS);
}

#[test]
fn a_weapon_is_no_loss_on_a_character_banner_nor_the_other_way_round() {
    let a = of_rows(Game::Hk4e, &[("301", 5, "15502"), ("302", 5, JEAN)]);
    assert_eq!(
        a.pulls.iter().map(|p| p.outcome).collect::<Vec<_>>(),
        [NEVER, NEVER]
    );
    // Mizuki joined the permanent pool right away.
    let a = of_rows(Game::Hk4e, &[("301", 5, "10000109")]);
    assert_eq!(a.pulls[0].outcome, LOSS);
}

#[test]
fn pools_without_a_featured_item_record_no_result() {
    let a = of_rows(
        Game::Hk4e,
        &[("500", 5, JEAN), ("500", 5, "x"), ("200", 5, JEAN)],
    );
    assert!(a.pulls.iter().all(|p| p.outcome.is_none()));
    assert_eq!(a.run(Pool::Chronicled).unwrap().guaranteed, None);
    let a = of_rows(Game::Nap, &[("5", 5, "14102")]);
    assert_eq!(
        (a.pulls[0].outcome, a.run(Pool::Bangboo).unwrap().guaranteed),
        (None, None)
    );
}

#[test]
fn the_two_character_banners_of_genshin_share_a_counter() {
    let a = of_rows(
        Game::Hk4e,
        &[("301", 3, "a"), ("400", 3, "b"), ("301", 3, "c")],
    );
    let run = a.run(Pool::Character).unwrap();
    assert_eq!((run.pity, run.total), (3, 3));
}

#[test]
fn every_kind_of_warp_and_channel_has_its_own_counter() {
    let a = of_rows(
        Game::Hkrpg,
        &[
            ("11", 3, "a"),
            ("21", 3, "b"),
            ("21", 5, "1014"),
            ("22", 3, "c"),
            ("12", 3, "d"),
            ("99", 5, "1"),
        ],
    );
    let of = |pool| {
        let run = a.run(pool).unwrap();
        (run.pity, run.total)
    };
    assert_eq!(of(Pool::Character), (1, 1));
    assert_eq!(of(Pool::Collab), (0, 2));
    assert_eq!(of(Pool::CollabWeapon), (1, 1));
    assert_eq!(of(Pool::Weapon), (1, 1));
    // A wish type this version does not know is shown in the history and counted nowhere.
    assert_eq!((a.pulls[5].pool, a.pulls[5].pity), (None, None));
    assert_eq!(a.pools.iter().map(|r| r.total).sum::<u32>(), 5);

    // The Zenless rerun channels count over every period and apart from the ordinary ones.
    let mut rows = vec![("2", 3, "x"); 4];
    rows.extend([("102", 3, "x"); 5]);
    rows.extend([("102", 5, "x"), ("103", 3, "x")]);
    let a = of_rows(Game::Nap, &rows);
    assert_eq!(a.run(Pool::Character).unwrap().pity, 4);
    let run = a.run(Pool::Rescreening).unwrap();
    assert_eq!(
        (run.fives[0].pity, run.pity, run.label.as_str()),
        (6, 0, "Exclusive Rescreening")
    );
    assert_eq!(
        outcomes(&a, Pool::Rescreening),
        [NEVER],
        "the player picks the agent"
    );
    assert_eq!(a.run(Pool::Reverberation).unwrap().total, 1);
}

#[test]
fn pools_out_of_season_are_hidden_until_used() {
    let shown = |a: &Analysis| shown_at(a, quiet_day());
    let always = [Pool::Character, Pool::Weapon, Pool::Standard];
    assert_eq!(shown(&of_rows(Game::Hkrpg, &[])), always);
    assert_eq!(
        shown(&of_rows(Game::Nap, &[])),
        [&always[..], &[Pool::Bangboo]].concat()
    );
    assert_eq!(
        shown(&of_rows(Game::Hk4e, &[])),
        [&always[..], &[Pool::Chronicled]].concat()
    );
    assert_eq!(
        shown(&of_rows(Game::Hkrpg, &[("21", 3, "a")])),
        [&always[..], &[Pool::Collab]].concat()
    );
}

#[test]
fn every_pool_open_now_has_a_counter_before_the_first_pull() {
    let at = |text| clock::parse(text).unwrap();
    // Star Rail's collaborations opened on 2025-07-11 at 12:00 of every server's own clock, and nobody has named an end.
    let warps = of_rows(Game::Hkrpg, &[]);
    let always = [Pool::Character, Pool::Weapon, Pool::Standard];
    let with_collab = [&always[..], &[Pool::Collab, Pool::CollabWeapon]].concat();
    let zone = 8 * 3_600;
    for (local, expected) in [
        ("2025-07-11 11:59:59", &always[..]),
        ("2025-07-11 12:00:00", &with_collab[..]),
        ("2026-09-04 12:00:00", &with_collab[..]),
        ("2030-01-01 00:00:00", &with_collab[..]),
    ] {
        assert_eq!(shown_at(&warps, at(local) - zone), expected, "{local}");
    }
    // Zenless in a rerun period: the order is the one of the game's own pools.
    let searches = of_rows(Game::Nap, &[]);
    let pools: Vec<Pool> = Game::Nap.pools().iter().map(|spec| spec.pool).collect();
    assert_eq!(shown_at(&searches, at("2026-09-01 00:00:00")), pools);

    // Nobody pulled here: all zeros and the whole curve of chances. Pulls from before the history could still be
    // missing, so nothing is said about a guarantee.
    let wishes = of_rows(Game::Hk4e, &[]);
    for (a, now) in [
        (&warps, at("2026-08-01 00:00:00")),
        (&searches, at("2026-09-01 00:00:00")),
        (&wishes, quiet_day()),
    ] {
        for pool in a.pity(now) {
            let name = &pool.label;
            assert_eq!((pool.pity, pool.four_pity, pool.total), (0, 0, 0), "{name}");
            assert_eq!((pool.five_stars, pool.four_stars), (0, 0), "{name}");
            assert!(pool.recent_fives.is_empty() && pool.recent_fours.is_empty());
            assert_eq!((pool.avg_five_pity, pool.incomplete), (None, false));
            assert_eq!((pool.guaranteed, pool.at_least), (None, true), "{name}");
            assert_eq!(pool.rates.len(), pool.hard_pity as usize, "{name}");
            assert!((pool.rates[pool.rates.len() - 1] - 1.0).abs() < 1e-12);
        }
    }
    let collab = warps
        .pity(at("2026-08-01 00:00:00"))
        .into_iter()
        .find(|p| p.pool == Pool::Collab)
        .unwrap();
    assert_eq!(
        (collab.guaranteed, collab.featured_odds, collab.hard_pity),
        (None, Some(50.0), 90)
    );
}

#[test]
fn a_pool_without_pulls_is_known_to_be_empty_only_when_the_history_is_complete() {
    let weapon = |a: &Analysis| -> (Option<bool>, bool) {
        let pools: Vec<PoolPity> = a.pity(quiet_day());
        let weapon = pools.iter().find(|p| p.pool == Pool::Weapon).unwrap();
        (weapon.guaranteed, weapon.at_least)
    };
    // A year ago a lost 5★ may have left a guarantee that the games no longer list.
    let middle = of_rows(Game::Hk4e, &[("301", 3, "a")]);
    assert_eq!(weapon(&middle), (None, true));
    // The account's first pulls are the oldest ones here.
    let start = of_rows(Game::Hk4e, &[poor("100", 20), poor("301", 1)].concat());
    assert_eq!(weapon(&start), (Some(false), false));
    // The same, but nobody looked for half a year, and weapon pulls of that time would be missing here too.
    let mut pulls: Vec<Pull> = (0..22)
        .map(|n| pull(Game::Hk4e, if n < 20 { "100" } else { "301" }, n, 3, "a"))
        .collect();
    pulls[21].time = "2025-06-01 00:00:00".into();
    let gap = [
        ("301", "2024-01-01 00:00:00", "2024-02-01 00:00:00"),
        ("301", "2025-01-01 00:00:00", "2025-06-02 00:00:00"),
    ];
    assert_eq!(
        weapon(&read_covered(Game::Hk4e, &pulls, &gap)),
        (None, true)
    );
    // Unless the list of the weapon wish itself was complete all the time.
    let covered = [
        gap[0],
        gap[1],
        ("302", "2023-12-01 00:00:00", "2025-06-02 00:00:00"),
    ];
    assert_eq!(
        weapon(&read_covered(Game::Hk4e, &pulls, &covered)),
        (Some(false), false)
    );
}

#[test]
fn beginner_pulls_prove_a_complete_start_only_as_the_oldest_ones() {
    // The Beginners' Wish made late: what was before the first saved pull is as unknown as ever.
    let a = of_rows(
        Game::Hk4e,
        &[
            ("301", 3, "a"),
            ("100", 3, "a"),
            ("301", 5, LIMITED),
            ("302", 3, "a"),
        ],
    );
    assert_eq!(outcomes(&a, Pool::Character), [NEVER]);
    assert!(!a.run(Pool::Character).unwrap().fives[0].whole);
    let weapon = a.run(Pool::Weapon).unwrap();
    assert_eq!((weapon.guaranteed, weapon.at_least), (None, true));
}

#[test]
fn the_beginners_wish_of_genshin_has_no_counter_to_ninety() {
    // It ends after 20 pulls, so "of 90" would be wrong.
    let a = of_rows(
        Game::Hk4e,
        &[("100", 3, "a"), ("100", 4, "b"), ("100", 5, JEAN)],
    );
    assert!(!shown_at(&a, quiet_day()).contains(&Pool::Beginner));
    let run = a.run(Pool::Beginner).unwrap();
    assert_eq!(
        (run.total, run.fives.len()),
        (3, 1),
        "its pulls are still counted"
    );
    assert_eq!(a.pulls[2].pity, Some(3));
    // Star Rail's Departure Warp does guarantee a 5★, at 50.
    let a = of_rows(Game::Hkrpg, &[("2", 3, "a")]);
    let (_, odds) = a
        .counters(quiet_day())
        .find(|(run, _)| run.pool == Pool::Beginner)
        .unwrap();
    assert_eq!(odds.hard, 50);
}

// ---- What a history with holes can still tell ----

#[test]
fn a_five_star_does_not_start_the_four_star_count_again() {
    // The 5★ is pull 5, the 4★ pull 11.
    let rows: Vec<Row<'_>> = (1..=14)
        .map(|n| {
            (
                "301",
                match n {
                    5 => 5,
                    11 => 4,
                    _ => 3,
                },
                "x",
            )
        })
        .collect();
    let a = of_rows(Game::Hk4e, &rows);
    let run = a.run(Pool::Character).unwrap();
    assert_eq!(run.fours[0].pity, 11);
    assert_eq!((run.pity, run.four_pity), (9, 3));
    assert_eq!(run.current_fours, [6], "the sixth pull of the open run");
}

#[test]
fn a_gap_in_the_history_is_said_and_left_out_of_averages() {
    // Two blocks of 60 pulls without a 5★ cannot be one run of 120.
    let mut rows = vec![("301", 5, JEAN), ("301", 3, "x"), ("301", 5, LIMITED)];
    rows.extend([("301", 3, "x"); 120]);
    let a = of_rows(Game::Hk4e, &rows);
    let run = a.run(Pool::Character).unwrap();
    assert!(run.incomplete);
    assert_eq!(
        run.guaranteed, None,
        "whatever was guaranteed may have been used in the gap"
    );
    assert_eq!(five_average(run), Some(2.0));

    rows.push(("301", 5, LIMITED));
    rows.extend([("301", 3, "x"), ("301", 5, LIMITED)]);
    let a = of_rows(Game::Hk4e, &rows);
    let run = a.run(Pool::Character).unwrap();
    assert!(!run.fives[2].whole && run.fives[3].whole);
    assert_eq!(five_average(run), Some(2.0));
    assert_eq!(outcomes(&a, Pool::Character), [LOSS, SURE, NEVER, WIN]);
    // A long run without a 4★ is a gap as well. The average of the 4★ begins with ten pulls, in which everybody has one.
    let mut rows = vec![("301", 4, "x"), ("301", 4, "x")];
    rows.extend([("301", 3, "x"); 12]);
    rows.push(("301", 4, "x"));
    let a = of_rows(Game::Hk4e, &rows);
    assert_eq!(a.run(Pool::Character).unwrap().average_four(), None);
    let mut rows = vec![("301", 4, "x"), ("301", 4, "x")];
    rows.extend([("301", 3, "x"); 8]);
    rows.push(("301", 4, "x"));
    let a = of_rows(Game::Hk4e, &rows);
    assert_eq!(a.run(Pool::Character).unwrap().average_four(), Some(5.0));
}

/// 3★ with a 4★ on every tenth, as the games give them.
fn plain(game: Game, wish: &str, from: usize, count: usize) -> Vec<Pull> {
    (0..count)
        .map(|n| {
            if n % 10 == 9 {
                pull(game, wish, from + n, 4, "10000021")
            } else {
                pull(game, wish, from + n, 3, "11301")
            }
        })
        .collect()
}

fn on_day(day: &str, pulls: Vec<Pull>) -> Vec<Pull> {
    pulls
        .into_iter()
        .map(|mut p| {
            p.time.replace_range(..10, day);
            p
        })
        .collect()
}

#[test]
fn across_missing_pulls_the_counter_starts_again_and_the_guarantee_is_open() {
    // A lost 5★ and ten pulls in January 2024. The next download, in June 2026, did not reach back to them.
    let mut pulls = vec![pull(Game::Hk4e, "301", 0, 5, JEAN)];
    pulls.extend(plain(Game::Hk4e, "301", 1, 10));
    let early = pulls.clone();
    pulls.extend(on_day("2026-06-01", plain(Game::Hk4e, "301", 11, 45)));
    let covered = [
        ("301", "2023-06-01 00:00:00", "2024-01-02 00:00:00"),
        ("301", "2025-12-01 00:00:00", "2026-06-02 00:00:00"),
    ];
    let state = |a: &Analysis| {
        let run = a.run(Pool::Character).unwrap();
        (
            run.pity,
            run.four_pity,
            run.at_least,
            run.incomplete,
            run.guaranteed,
        )
    };
    // 55 pulls since the 5★ that is saved, but in between another one may have come and used the guarantee up.
    let a = read_covered(Game::Hk4e, &pulls, &covered);
    assert_eq!(state(&a), (45, 5, true, true, None));
    assert_eq!(
        a.run(Pool::Character).unwrap().current_fours,
        [10, 20, 30, 40]
    );
    // The same pulls from one complete list.
    let whole = [("301", "2023-06-01 00:00:00", "2026-06-02 00:00:00")];
    let a = read_covered(Game::Hk4e, &pulls, &whole);
    assert_eq!(state(&a), (55, 5, false, false, Some(true)));
    // Nothing was pulled since the gap: the counter is somewhere between 0 and its end.
    let a = read_covered(Game::Hk4e, &early, &covered);
    assert_eq!(state(&a), (0, 0, true, true, None));

    // The next 5★ settles it. It took at least 46 pulls and is a loss for certain; the one after that is guaranteed.
    pulls.extend(on_day(
        "2026-06-01",
        vec![pull(Game::Hk4e, "301", 60, 5, JEAN)],
    ));
    pulls.extend(on_day("2026-06-01", plain(Game::Hk4e, "301", 61, 3)));
    let a = read_covered(Game::Hk4e, &pulls, &covered);
    assert_eq!(state(&a).0, 3);
    assert_eq!((state(&a).2, state(&a).4), (false, Some(true)));
    assert!(state(&a).3, "the pool still has a gap");
    let run = a.run(Pool::Character).unwrap();
    assert_eq!((run.fives[1].pity, run.fives[1].whole), (46, false));
    assert_eq!(outcomes(&a, Pool::Character), [LOSS, LOSS]);
    assert!(a.pulls[run.fives[1].pull].at_least);
}

#[test]
fn a_run_no_guarantee_allows_starts_again_where_it_became_impossible() {
    let state = |pulls: &[Pull]| {
        let a = read(Game::Hk4e, pulls);
        let run = a.run(Pool::Character).unwrap();
        (run.pity, run.at_least, run.incomplete, run.guaranteed)
    };
    let mut pulls = vec![pull(Game::Hk4e, "301", 0, 5, JEAN)];
    pulls.extend(plain(Game::Hk4e, "301", 1, 89));
    assert_eq!(state(&pulls), (89, false, false, Some(true)));
    // The ninetieth is a 5★ for certain. This one is not, so a 5★ is missing somewhere before it.
    pulls.extend(plain(Game::Hk4e, "301", 90, 1));
    assert_eq!(state(&pulls), (1, true, true, None));
    // Nine 3★ in a row happen, ten never do.
    let mut pulls = vec![pull(Game::Hk4e, "301", 0, 5, JEAN)];
    pulls.extend(plain(Game::Hk4e, "301", 1, 9));
    pulls.extend(plain(Game::Hk4e, "301", 10, 9));
    assert_eq!(state(&pulls), (9, true, true, None));
    let a = read(Game::Hk4e, &pulls);
    let run = a.run(Pool::Character).unwrap();
    assert_eq!((run.four_pity, run.four_at_least), (9, true));
}

#[test]
fn a_five_star_that_cannot_be_placed_leaves_the_guarantee_open() {
    // Lost, then somebody the catalog does not know yet, then Hu Tao while a banner of others was running.
    for unknown in ["99999999", "10000046"] {
        let a = of_rows(
            Game::Hk4e,
            &[
                ("301", 5, JEAN),
                ("301", 5, unknown),
                ("301", 3, "a"),
                ("301", 5, LIMITED),
                ("301", 5, LIMITED),
            ],
        );
        assert_eq!(
            outcomes(&a, Pool::Character),
            [LOSS, NEVER, NEVER, WIN],
            "{unknown}"
        );
        let a = of_rows(Game::Hk4e, &[("301", 5, JEAN), ("301", 5, unknown)]);
        assert_eq!(a.run(Pool::Character).unwrap().guaranteed, None);
    }
}

#[test]
fn a_run_that_began_before_the_history_does_not_count_in_the_average() {
    // The first 5★ says "at least 2 pulls", the second exactly 4.
    let a = of_rows(
        Game::Hk4e,
        &[
            ("301", 3, "a"),
            ("301", 5, JEAN),
            ("301", 3, "a"),
            ("301", 3, "a"),
            ("301", 3, "a"),
            ("301", 5, LIMITED),
        ],
    );
    assert_eq!(five_average(a.run(Pool::Character).unwrap()), Some(4.0));
    let a = of_rows(Game::Hk4e, &[("301", 3, "a"), ("301", 5, JEAN)]);
    assert_eq!(five_average(a.run(Pool::Character).unwrap()), None);
}

// ---- What the signed data decides ----

#[test]
fn the_rules_and_the_banner_list_decide_not_the_code() {
    let pulls = [
        pull(Game::Hk4e, "301", 0, 5, "diluc"),
        pull(Game::Hk4e, "301", 1, 5, "navia"),
    ];
    let a = read(Game::Hk4e, &pulls);
    assert_eq!(outcomes(&a, Pool::Character), [LOSS, SURE]);
    assert_eq!(
        a.run(Pool::Character).unwrap().odds.as_ref().unwrap().hard,
        90
    );

    // Here Diluc leaves the permanent pool, so neither the pool nor the banner explains him, and the guarantee moves.
    let mut rules = RuleSet::bundled();
    rules.game_mut(Game::Hk4e).standard.character = crate::rules::ItemSet::default();
    rules.game_mut(Game::Hk4e).banners[0].hard = 80;
    let a = read_with(Game::Hk4e, &pulls, &BannerSet::bundled(), &rules);
    assert_eq!(outcomes(&a, Pool::Character), [NEVER, NEVER]);
    assert_eq!(
        a.run(Pool::Character).unwrap().odds.as_ref().unwrap().hard,
        80
    );

    // And here a banner about Jean makes her the featured one while it runs.
    let mut list = BannerSet::bundled();
    let mut entry = list
        .banners
        .iter()
        .find(|b| b.game == "hk4e" && b.pool == "character")
        .unwrap()
        .clone();
    (entry.id, entry.name) = ("jean".into(), "Jean's Banner".into());
    (entry.start, entry.end) = ("2030-01-01 18:00:00".into(), "2030-01-21 17:59:59".into());
    entry.featured_5 = vec![JEAN.into()];
    list.banners.push(entry);
    let mut jean = pull(Game::Hk4e, "301", 0, 5, "");
    (jean.name, jean.time) = ("Jean".into(), "2030-01-05 12:00:00".into());
    let mut later = jean.clone();
    (later.id, later.time) = ("2".into(), "2030-02-05 12:00:00".into());
    let a = read_with(Game::Hk4e, &[jean, later], &list, &RuleSet::bundled());
    assert_eq!(outcomes(&a, Pool::Character), [NEVER, LOSS]);
    let placed = &a.banners[a.pulls[0].banner.unwrap()];
    assert_eq!(
        (placed.name.as_str(), &placed.featured[..]),
        ("Jean's Banner", &["Jean".to_string()][..])
    );
}

#[test]
fn a_ten_pull_with_a_hole_says_that_pulls_are_missing() {
    // A lost 50/50, four of a ten-pull, and a single pull.
    let rows = [
        (0, 5, JEAN),
        (1, 3, "a"),
        (1, 3, "b"),
        (1, 4, "c"),
        (1, 3, "d"),
        (2, 3, "e"),
    ];
    let a = of_seconds(&rows, |_, pull| pull.source = Source::File);
    let run = a.run(Pool::Character).unwrap();
    // One of the six others can have been a 5★, and nobody knows where among the four they were.
    assert_eq!((run.pity, run.at_least, run.incomplete), (1, true, true));
    assert_eq!((run.four_pity, run.four_at_least), (1, true));
    assert_eq!(run.guaranteed, None);
    assert_eq!((a.pulls[3].pity, a.pulls[3].at_least), (Some(1), true));
    // The game itself knows how many there were.
    let a = of_seconds(&rows, |_, _| ());
    let run = a.run(Pool::Character).unwrap();
    assert_eq!((run.pity, run.at_least, run.incomplete), (5, false, false));
    assert_eq!(run.guaranteed, Some(true));
}

#[test]
fn a_ten_pull_with_a_hole_at_the_very_beginning_is_no_empty_counter() {
    let mut rows = vec![(0, 3, "a"); 4];
    rows.push((1, 5, JEAN));
    let a = of_seconds(&rows, |_, pull| pull.source = Source::File);
    let five = a.run(Pool::Character).unwrap().fives[0];
    assert_eq!((five.pity, five.whole), (1, false));
}

#[test]
fn of_a_second_with_more_rows_than_pulls_ten_count() {
    let with = |rank: u8, item: &'static str| {
        let mut rows = vec![(0, 5, JEAN)];
        rows.extend([(1, 3, "a"); 12]);
        rows[3] = (1, rank, item);
        rows.push((2, 3, "b"));
        of_seconds(&rows, |_, pull| pull.source = Source::File)
    };
    // Which place a 4★ or a 5★ had is not known.
    let a = with(4, "c");
    let run = a.run(Pool::Character).unwrap();
    assert_eq!((run.pity, run.at_least, run.incomplete), (11, false, false));
    assert_eq!((run.guaranteed, run.total), (Some(true), 14));
    assert_eq!((run.four_pity, run.four_at_least), (1, true));
    assert_eq!((run.fours[0].pity, run.fours[0].whole), (2, false));
    assert!(run.current_fours.is_empty());
    let a = with(5, LIMITED);
    let run = a.run(Pool::Character).unwrap();
    assert_eq!((run.fives[1].pity, run.fives[1].whole), (1, false));
    assert_eq!((run.pity, run.at_least), (1, true));
    // No ten-pull is without a 4★, so there is one among the pulls that are missing.
    let a = with(3, "a");
    assert!(a.run(Pool::Character).unwrap().incomplete);
}

#[test]
fn a_pull_that_may_be_there_twice_is_shown_and_not_counted() {
    let rows = [
        (0, 5, JEAN),
        (1, 3, "a"),
        (1, 5, LIMITED),
        (1, 5, LIMITED),
        (2, 3, "b"),
    ];
    let a = of_seconds(&rows, |at, pull| {
        (pull.source, pull.maybe_twice) = (Source::File, at == 3);
    });
    let run = a.run(Pool::Character).unwrap();
    assert_eq!((run.total, run.fives.len()), (4, 2));
    assert_eq!((a.pulls[3].pity, a.pulls[3].outcome), (None, None));
    let table = a.history();
    assert_eq!((table.id.len(), table.maybe_twice), (5, vec![1]));
    let insights = a.insights(quiet_day());
    assert_eq!((insights.total, insights.five_stars), (4, 2));
    assert_eq!(insights.months[0].pulls, 4);
    assert_eq!(insights.busiest_day.unwrap().pulls, 4);
    let hero = insights
        .collection
        .iter()
        .find(|have| have.item_id == LIMITED);
    assert_eq!(hero.unwrap().count, 1);
    assert_eq!(a.highlights(&["3", "4"].into()).len(), 1);
    // One pull listed twice, or two of a ten-pull: then a 5★ can be among the others.
    let rows = [(0, 5, JEAN), (1, 3, "a"), (1, 3, "a"), (2, 3, "b")];
    let a = of_seconds(&rows, |at, pull| {
        (pull.source, pull.maybe_twice) = (Source::File, at == 2);
    });
    let run = a.run(Pool::Character).unwrap();
    assert_eq!((run.total, run.pity, run.at_least), (3, 1, true));
}

#[test]
fn a_ten_pull_in_an_unknown_order_says_only_what_holds_for_every_order() {
    // A lost 50/50, three pulls, a ten-pull that two sources had in different orders, and two pulls.
    let with = |second: &[(u8, &'static str)]| {
        let mut rows = vec![(0, 5, JEAN), (1, 3, "a"), (2, 3, "a"), (3, 3, "a")];
        rows.extend([(4, 3, "b"); 10]);
        for (row, (rank, item)) in rows[7..].iter_mut().zip(second) {
            *row = (4, *rank, *item);
        }
        rows.extend([(5, 3, "a"), (6, 3, "a")]);
        of_seconds(&rows, |at, pull| {
            pull.source = Source::File;
            pull.is_in_place = !(4..14).contains(&at);
        })
    };
    // Without a 5★ all ten count, wherever they were.
    let a = with(&[(4, "c")]);
    let run = a.run(Pool::Character).unwrap();
    assert_eq!((run.pity, run.at_least, run.incomplete), (15, false, false));
    assert_eq!((run.fours[0].pity, run.fours[0].whole), (5, false));
    assert_eq!((run.four_pity, run.four_at_least), (2, true));
    assert!(run.current_fours.is_empty(), "nobody knows its place");
    // A 5★ was the first of them, or a later one. What it was is known all the same.
    let a = with(&[(5, LIMITED), (4, "c")]);
    let run = a.run(Pool::Character).unwrap();
    assert_eq!((run.fives[1].pity, run.fives[1].whole), (4, false));
    assert_eq!(outcomes(&a, Pool::Character), [LOSS, SURE]);
    assert_eq!((run.pity, run.at_least, run.incomplete), (2, true, false));
    assert_eq!(run.guaranteed, Some(false));
    // Of two nobody knows which was the first.
    let a = with(&[(5, LIMITED), (5, JEAN), (4, "c")]);
    let run = a.run(Pool::Character).unwrap();
    let two: Vec<_> = run.fives[1..].iter().map(|s| (s.pity, s.whole)).collect();
    assert_eq!(two, [(1, false), (1, false)]);
    assert_eq!(outcomes(&a, Pool::Character), [LOSS, NEVER, LOSS]);
    assert_eq!((run.guaranteed, run.incomplete), (None, false));
    // One that cannot follow the lost one shows a hole, and that is before the ten, whatever its place in them.
    let b = with(&[(3, "b"), (5, JEAN), (4, "c")]);
    let run = b.run(Pool::Character).unwrap();
    assert!(run.incomplete);
    assert_eq!((run.fives[1].pity, run.fours[0].pity), (1, 1));
    let run = a.run(Pool::Character).unwrap();
    // How many 5★ there were among how many pulls does not depend on the order.
    let whole = run.longest_whole();
    assert_eq!((whole.pulls, whole.fives), (15, 2));
}

#[test]
fn ten_three_stars_in_a_row_show_that_pulls_are_missing() {
    let state = |threes: usize| {
        let mut rows = vec![("301", 5, JEAN), ("301", 4, "a")];
        rows.extend(vec![("301", 3, "b"); threes]);
        let a = of_rows(Game::Hk4e, &rows);
        let run = a.run(Pool::Character).unwrap();
        (run.pity, run.at_least, run.incomplete, run.guaranteed)
    };
    assert_eq!(state(9), (10, false, false, Some(true)));
    // A 4★ or better is certain in every ten.
    assert_eq!(state(10), (1, true, true, None));
    assert_eq!(state(12), (3, true, true, None));
    // A 5★ is better, so with one among them it can take more than ten.
    let mut rows = vec![("301", 4, "a")];
    rows.extend([("301", 3, "b"); 9]);
    rows.push(("301", 5, JEAN));
    rows.push(("301", 4, "a"));
    let a = of_rows(Game::Hk4e, &rows);
    let run = a.run(Pool::Character).unwrap();
    assert_eq!((run.fours[1].pity, run.fours[1].whole), (11, true));
    assert!(!run.incomplete);
}

#[test]
fn two_lost_ones_in_a_row_show_that_pulls_are_missing_between_them() {
    // After a lost one the next one is the featured one for certain, so there was one between these two.
    let mut rows = vec![("301", 5, JEAN)];
    rows.extend([("301", 3, "a"); 4]);
    rows.extend([("301", 5, JEAN), ("301", 3, "a")]);
    let a = of_rows(Game::Hk4e, &rows);
    let run = a.run(Pool::Character).unwrap();
    assert!(run.incomplete);
    assert_eq!((run.fives[1].pity, run.fives[1].whole), (1, false));
    assert_eq!(outcomes(&a, Pool::Character), [LOSS, LOSS]);
    // What the second one makes the next is certain all the same.
    assert_eq!((run.pity, run.guaranteed), (1, Some(true)));
}

/// After this 5★, if any, so many ten-pulls that two sources had in different orders, each with a lost 5★ in the middle.
fn lost_ones_in_shuffled_tens(before: Option<&str>, tens: usize) -> Analysis {
    let mut rows: Vec<(usize, u8, &str)> = before.map(|item| (0, 5, item)).into_iter().collect();
    let first = rows.len();
    for ten in 1..=tens {
        rows.extend([(ten, 3, "a"); 3]);
        rows.push((ten, 5, JEAN));
        rows.extend([(ten, 3, "a"); 5]);
        rows.push((ten, 4, "b"));
    }
    let shuffled = first..rows.len();
    rows.extend([(tens + 1, 3, "a"), (tens + 2, 3, "a")]);
    of_seconds(&rows, |at, pull| {
        pull.source = Source::File;
        pull.is_in_place = !shuffled.contains(&at);
    })
}

#[test]
fn a_lost_one_in_a_ten_pull_of_unknown_order_is_not_two_in_a_row() {
    for before in [None, Some(LIMITED)] {
        let a = lost_ones_in_shuffled_tens(before, 1);
        let run = a.run(Pool::Character).unwrap();
        assert_eq!(run.holes.len(), 0, "{before:?}: {:?}", run.holes);
        assert_eq!((run.incomplete, run.guaranteed), (false, Some(true)));
    }
}

#[test]
fn a_lost_one_in_each_of_two_ten_pulls_of_unknown_order_shows_a_hole_between_them() {
    let a = lost_ones_in_shuffled_tens(None, 2);
    let run = a.run(Pool::Character).unwrap();
    let holes: Vec<_> = run
        .holes
        .iter()
        .map(|hole| (hole.from, hole.pull))
        .collect();
    // From the first lost one to the ten with the second.
    assert_eq!(holes, [(3, 10)]);
    assert_eq!(run.holes[0].proof, Proof::LostTwice);
    assert_eq!((run.incomplete, run.guaranteed), (true, Some(true)));
}

#[test]
fn only_what_was_lost_for_certain_shows_that_pulls_are_missing() {
    let is_missing = |game: Game, wish: &str, item: &str, days: [&str; 2], is_known: bool| {
        let pulls = days.iter().enumerate().map(|(n, day)| {
            let pulls = vec![pull(game, wish, n, 5, item)];
            on_day(day, pulls).remove(0)
        });
        let names = Names::new(Arc::new(Catalog::bundled()));
        let mut account = SavedAccount::of(&names, game, 8, &pulls.collect::<Vec<_>>());
        for pull in &mut account.pulls {
            pull.channel_is_known = is_known;
        }
        let data = GameData {
            names: &names,
            banners: &BannerSet::bundled(),
            rules: &RuleSet::bundled(),
        };
        let a = Analysis::new(account, data);
        assert_eq!(a.pulls[1].outcome, LOSS);
        a.pools.iter().any(|run| run.incomplete)
    };
    // Himeko, twice while the list has the warps, and once before.
    let himeko = |days| is_missing(Game::Hkrpg, "11", "1003", days, true);
    assert!(himeko(["2025-09-01", "2025-09-10"]));
    assert!(!himeko(["2024-01-01", "2025-09-10"]));
    // Nekomata, once while the Rescreening channel was open. Only the game tells which of the two gave her.
    let nekomata = |is_known| {
        let days = ["2026-08-10", "2026-08-25"];
        is_missing(Game::Nap, "2", "1021", days, is_known)
    };
    assert!(nekomata(true));
    assert!(!nekomata(false));
}

#[test]
fn an_agent_whose_channel_the_list_lacks_promises_no_guarantee() {
    // Nekomata was lost, and Alice was the one of a channel that the list does not have yet. That of another agent was
    // open beside it. Custom Search does not offer Alice, so nothing says that she was lost.
    let mut banners = BannerSet::bundled();
    let before = banners.banners.len();
    let is_hers = |id: &str| id == "nap-character-2027-01-01-alice";
    banners.banners.retain(|banner| !is_hers(&banner.id));
    assert_eq!(banners.banners.len() + 1, before);
    let of = |n: usize, item: &str, day: &str| {
        on_day(day, vec![pull(Game::Nap, "2", n, 5, item)]).remove(0)
    };
    let pulls = [of(0, "1021", "2026-12-20"), of(1, "1401", "2027-01-02")];
    let a = read_with(Game::Nap, &pulls, &banners, &RuleSet::bundled());
    let run = a.run(Pool::Character).unwrap();
    assert_eq!((run.guaranteed, run.incomplete), (None, false));
    assert_eq!(outcomes(&a, Pool::Character), [LOSS, NEVER]);
}

#[test]
fn a_hole_found_late_takes_back_what_it_may_have_changed() {
    // Thirteen pulls after the 4★ and no other: pulls are missing, before the last 5★ or after it.
    let with = |last: &'static str| {
        let mut rows = vec![("301", 5, JEAN), ("301", 4, "a")];
        rows.extend([("301", 3, "b"); 7]);
        rows.push(("301", 5, last));
        rows.extend([("301", 3, "b"); 6]);
        of_rows(Game::Hk4e, &rows)
    };
    let a = with(LIMITED);
    let run = a.run(Pool::Character).unwrap();
    assert!(run.incomplete && run.guaranteed.is_none());
    assert_eq!((run.fives[1].pity, run.fives[1].whole), (9, false));
    let shown = &a.pulls[run.fives[1].pull];
    assert_eq!((shown.pity, shown.at_least), (Some(9), true));
    assert_eq!(outcomes(&a, Pool::Character), [LOSS, NEVER]);
    // A permanent character has lost whatever came before.
    assert_eq!(outcomes(&with(JEAN), Pool::Character), [LOSS, LOSS]);

    // Ninety pulls without a 5★: each of the 4★ since the last one can have the hole before it.
    let mut pulls = vec![pull(Game::Hk4e, "301", 0, 5, JEAN)];
    pulls.extend(plain(Game::Hk4e, "301", 1, 90));
    let a = read(Game::Hk4e, &pulls);
    let run = a.run(Pool::Character).unwrap();
    assert!(run.incomplete);
    assert!(run.fours.iter().all(|four| !four.whole));
}

#[test]
fn a_pull_of_which_nobody_knows_the_rarity_ends_what_the_counters_know() {
    let state = |after: usize| {
        let mut rows = vec![("301", 5, JEAN), ("301", 4, "a")];
        rows.extend([("301", 3, "b"); 6]);
        rows.push(("301", 0, "new"));
        rows.extend(vec![("301", 3, "b"); after]);
        of_rows(Game::Hk4e, &rows)
    };
    // It can have been a 5★ or a 4★. But no pull is missing.
    for after in [0, 5, 9] {
        let a = state(after);
        let run = a.run(Pool::Character).unwrap();
        let counters = (run.pity as usize, run.four_pity as usize);
        assert_eq!(counters, (after, after));
        assert!(run.at_least && run.four_at_least && !run.incomplete);
        assert_eq!((run.guaranteed, run.total as usize), (None, 9 + after));
        let item = &a.items[a.pulls[8].item];
        assert_eq!((item.rank, item.rank_is_known), (3, false));
    }
    // Nor does it show that some are, as the tenth 3★ in a row would.
    let mut rows = vec![("301", 5, JEAN), ("301", 4, "a")];
    rows.extend([("301", 3, "b"); 9]);
    rows.push(("301", 0, "new"));
    let a = of_rows(Game::Hk4e, &rows);
    assert!(!a.run(Pool::Character).unwrap().incomplete);
}

#[test]
fn a_rarity_that_one_pull_of_an_item_shows_counts_for_the_others() {
    let mut pulls: Vec<Pull> = (0..3)
        .map(|at| pull(Game::Hk4e, "301", at, 3, "b"))
        .collect();
    (pulls[0].item_id, pulls[0].rank_type) = ("new".into(), 5);
    (pulls[2].item_id, pulls[2].rank_type) = ("new".into(), 0);
    let a = read(Game::Hk4e, &pulls);
    let run = a.run(Pool::Character).unwrap();
    assert_eq!((run.fives.len(), run.pity), (2, 0));
}

#[test]
fn one_pull_of_unknown_rarity_leaves_a_ten_pull_in_no_order_open() {
    // She can be a 5★, and she can be the last of the ten as well as the first.
    let mut rows = vec![(0, 5, JEAN), (1, 4, "a"), (2, 0, "new")];
    rows.extend([(2, 3, "b"); 4]);
    rows.push((2, 4, "a"));
    rows.extend([(2, 3, "b"); 4]);
    rows.push((3, 3, "b"));
    let of = |is_in_place: bool| {
        let a = of_seconds(&rows, |_, pull| {
            pull.is_in_place = is_in_place;
            if !is_in_place {
                pull.source = Source::File;
            }
        });
        let run = a.run(Pool::Character).unwrap();
        assert!(run.at_least && !run.incomplete && run.guaranteed.is_none());
        (run.pity, run.four_pity, run.four_at_least)
    };
    assert_eq!(of(true), (10, 5, false));
    assert_eq!(of(false), (1, 1, true));
}

// ---- Where the history says that pulls are missing ----

/// Every line about missing pulls: how many pulls of the list stand above it, and from which minute to which they were
/// made.
fn lines(a: &Analysis) -> Vec<(u32, String, String)> {
    let minute = |time: Option<String>| time.unwrap()[11..16].to_owned();
    let holes = a.history().holes.into_iter();
    holes
        .map(|hole| (hole.before, minute(hole.from), minute(hole.to)))
        .collect()
}

fn line(above: u32, from: &str, to: &str) -> (u32, String, String) {
    (above, from.into(), to.into())
}

#[test]
fn pulls_that_cannot_follow_each_other_have_a_line_with_all_the_time_the_hole_can_be_in() {
    // A 4★ is certain in every ten.
    let mut rows = vec![("301", 5, JEAN), ("301", 4, "a")];
    rows.extend([("301", 3, "b"); 9]);
    assert_eq!(lines(&of_rows(Game::Hk4e, &rows)), []);
    rows.extend([("301", 3, "b"); 3]);
    let tenth = line(3, "00:02", "00:11");
    assert_eq!(lines(&of_rows(Game::Hk4e, &rows)), [tenth]);
    // Thirteen pulls after a 4★ and no other, with a 5★ among them: before that one or after it.
    let mut rows = vec![("301", 5, JEAN), ("301", 4, "a")];
    rows.extend([("301", 3, "b"); 7]);
    rows.push(("301", 5, LIMITED));
    rows.extend([("301", 3, "b"); 6]);
    let thirteenth = line(2, "00:02", "00:14");
    assert_eq!(lines(&of_rows(Game::Hk4e, &rows)), [thirteenth]);
    // The ninetieth without a 5★.
    let mut pulls = vec![pull(Game::Hk4e, "301", 0, 5, JEAN)];
    pulls.extend(plain(Game::Hk4e, "301", 1, 95));
    let ninetieth = line(6, "00:01", "01:30");
    assert_eq!(lines(&read(Game::Hk4e, &pulls)), [ninetieth]);
    // Two lost ones in a row. Pulls of another wish between them and after them only move the line.
    let mut rows = vec![("301", 5, JEAN)];
    rows.extend([("302", 3, "a"); 4]);
    rows.extend([("301", 5, JEAN), ("302", 3, "a"), ("301", 3, "a")]);
    let a = of_rows(Game::Hk4e, &rows);
    assert_eq!(lines(&a), [line(3, "00:00", "00:05")]);
    let hole = a.history().holes.remove(0);
    assert_eq!(
        (hole.pool, hole.pool_label.as_str()),
        (Pool::Character, "Character")
    );
}

#[test]
fn a_line_about_missing_pulls_never_stands_inside_a_whole_ten_pull() {
    // The tenth 3★ in a row is the ninth of a ten-pull that has all ten: the hole is before them.
    let mut rows = vec![(0, 5, JEAN), (1, 3, "a")];
    rows.extend([(2, 3, "a"); 9]);
    rows.extend([(2, 4, "b"), (3, 3, "a")]);
    let a = of_seconds(&rows, |_, _| ());
    assert_eq!(lines(&a), [line(11, "00:01", "00:02")]);
    // The same between two ten-pulls of which nobody knows the order.
    let a = lost_ones_in_shuffled_tens(None, 2);
    assert_eq!(lines(&a), [line(12, "00:01", "00:02")]);
}

#[test]
fn a_second_that_lacks_some_of_its_ten_has_one_line_of_its_own() {
    let mut rows = vec![(0, 5, JEAN)];
    rows.extend([
        (1, 3, "a"),
        (1, 4, "b"),
        (1, 3, "a"),
        (2, 3, "a"),
        (2, 5, JEAN),
    ]);
    rows.push((3, 3, "a"));
    let a = of_seconds(&rows, |_, pull| pull.source = Source::File);
    let both = [line(3, "00:02", "00:02"), line(6, "00:01", "00:01")];
    assert_eq!(lines(&a), both);
    // The game itself knows how many there were.
    assert_eq!(lines(&of_seconds(&rows[..5], |_, _| ())), []);
    // More rows than ten, and no 4★: some are copies, and the 4★ is missing in that very second.
    let mut rows = vec![(0, 5, JEAN)];
    rows.extend([(1, 3, "a"); 12]);
    let a = of_seconds(&rows, |_, pull| pull.source = Source::File);
    assert_eq!(lines(&a), [line(12, "00:01", "00:01")]);
}

#[test]
fn no_line_stands_where_only_the_counters_begin_again() {
    // A ten-pull in an unknown order.
    assert_eq!(lines(&lost_ones_in_shuffled_tens(Some(LIMITED), 1)), []);
    // A pull of unknown rarity.
    let mut rows = vec![("301", 5, JEAN), ("301", 4, "a"), ("301", 0, "new")];
    rows.extend([("301", 3, "b"); 9]);
    assert_eq!(lines(&of_rows(Game::Hk4e, &rows)), []);
    // Copies in a ten-pull, and one of its two 5★ can be one.
    let mut rows = vec![(0, 3, "a"), (1, 5, JEAN), (1, 5, JEAN), (1, 4, "b")];
    rows.extend([(1, 3, "a"); 8]);
    let copies = of_seconds(&rows, |_, pull| pull.source = Source::File);
    assert_eq!(lines(&copies), []);
    // One pull listed twice, or two of a ten-pull.
    let doubtful = |rows: &[(usize, u8, &str)], from: usize| {
        lines(&of_seconds(rows, |at, pull| {
            (pull.source, pull.maybe_twice) = (Source::File, at >= from);
        }))
    };
    assert_eq!(doubtful(&[(0, 3, "a"), (1, 3, "a"), (1, 3, "a")], 2), []);
    // Five that may be there twice are five of a ten-pull or all ten. Four can only be a part.
    let rows = |count: usize| [vec![(0, 3, "a")], vec![(1, 3, "a"); count]].concat();
    assert_eq!(doubtful(&rows(10), 6), []);
    assert_eq!(doubtful(&rows(8), 5), [line(8, "00:01", "00:01")]);
}

#[test]
fn a_pool_starts_late_when_its_first_saved_pull_may_not_be_the_first_one() {
    let late = |rows: &[Row<'_>]| of_rows(Game::Hk4e, rows).history().starts_late;
    let since = [("302", 3, "a"), ("301", 3, "a")];
    assert_eq!(late(&since), [Pool::Character, Pool::Weapon]);
    // A hole in the first run does not change that.
    let hole = [vec![("301", 3, "a"); 12], vec![("301", 5, JEAN)]].concat();
    assert_eq!(late(&hole), [Pool::Character]);
    // All of the beginners' pulls prove the first day.
    assert_eq!(late(&[&poor("100", 20)[..], &since].concat()), []);
}
