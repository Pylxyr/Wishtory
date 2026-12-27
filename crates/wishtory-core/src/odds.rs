//! The published chances of the games, and what follows from them: the chance on every pull, how lucky a history is
//! against them, and how many pulls a plan takes. Everything here is an exact calculation, no simulation.
//!
//! The games publish three numbers per wish: the base chance of a 5★, the chance with the guarantee counted in, and the
//! pull at which a 5★ is certain. They do not publish that the chance rises before that pull, but every large
//! collection of pulls shows it (the "soft pity" in `catalog/rules.json`). The rise used here is the one that makes the
//! average come out at the published number.

use crate::{
    clock,
    models::{Game, Pool},
    rules::GameRules,
};
use serde::Serialize;
use std::sync::{LazyLock, Mutex, PoisonError};

/// `(base, with the guarantee)` chances of a 5★, as the wish details in the games state them.
///
/// Star Rail's collaboration warps have the numbers of the ordinary event warps, and the pools whose details give no
/// numbers use the closest pool that does.
fn published(game: Game, pool: Pool) -> (f64, f64) {
    match (game, pool) {
        (Game::Hk4e, Pool::Weapon) => (0.007, 0.0185),
        (Game::Hkrpg, Pool::Weapon | Pool::CollabWeapon) => (0.008, 0.0187),
        (Game::Nap, Pool::Weapon | Pool::Reverberation | Pool::Bangboo) => (0.010, 0.020),
        _ => (0.006, 0.016),
    }
}

/// Genshin 5.0 raised the chance of the featured character from 50% to 55% ("Capturing Radiance").
const RADIANCE_FROM: &str = "2024-08-28 11:00:00";
const RADIANCE_ODDS: f64 = 55.0;

/// What is known about the 5★ of one pool.
#[derive(Debug, Clone, PartialEq)]
pub struct PoolOdds {
    /// The pull that is certain to be a 5★.
    pub hard: u32,
    /// The pull from which the chance rises.
    pub soft: Option<u32>,
    /// Chance of a 5★ on pull 1, 2, … `hard` of a run; the last is 1.
    pub rates: Vec<f64>,
    /// Chance in percent that a 5★ is the featured one while nothing is guaranteed, as it is today; `None` for a pool
    /// without a featured item.
    pub featured: Option<f64>,
    /// The same before it changed, and when it changed (UTC+8).
    earlier: Option<(f64, i64)>,
    /// Chance (0 to 1) that a 5★ is the one a person wants: while nothing is guaranteed, and with a featured one
    /// guaranteed. When it is not, the next 5★ is.
    wanted: (f64, f64),
}

impl PoolOdds {
    /// `None` for a pool the rules do not cover, and for Genshin's Beginners' Wish: it ends after 20 pulls and no
    /// pull of it is certain to be a 5★, so there is no counter to show.
    pub fn of(game: Game, pool: Pool, rules: &GameRules) -> Option<Self> {
        if (game, pool) == (Game::Hk4e, Pool::Beginner) {
            return None;
        }
        let rule_of = |pool: Pool| rules.banners.iter().find(|b| b.key == pool.as_str());
        let rule = rule_of(pool)?;
        // The collaboration warps have no soft pity and no featured chance in the published rules: apps released
        // before 0.9 would count every loss there as a win if they did. Their pity is that of the ordinary warps, and
        // so is the chance of the featured item: 50% for characters and 75% for Light Cones, by gacha-data.com
        // (Honkai: Star Rail, pull rates) and by the pity guide for the Fate collaboration on news.bittopup.com.
        let ordinary = match pool {
            Pool::Collab => Some((rule_of(Pool::Character), 50.0)),
            Pool::CollabWeapon => Some((rule_of(Pool::Weapon), 75.0)),
            _ => None,
        };
        let soft = rule.soft.or_else(|| {
            let (like, _) = ordinary?;
            like.filter(|like| like.hard == rule.hard)?.soft
        });
        let mut featured = rule
            .odds
            .map(f64::from)
            .or_else(|| ordinary.map(|(_, odds)| odds));
        let mut earlier = None;
        // Once the rules say something other than the old 50, they know better than this table.
        if (game, pool) == (Game::Hk4e, Pool::Character)
            && rule.odds == Some(50)
            && let Some(from) = clock::parse(RADIANCE_FROM)
        {
            earlier = Some((50.0, from));
            featured = Some(RADIANCE_ODDS);
        }
        let wanted = match featured.map(|percent| percent / 100.0) {
            None => (1.0, 1.0),
            // Two weapons share Genshin's weapon wish. With one of them chosen on the Epitomized Path, as it is since
            // version 5.0, half of the featured 5★ are the other one, and after any 5★ that is not the chosen one the
            // next is certain to be.
            Some(featured) if (game, pool) == (Game::Hk4e, Pool::Weapon) => (featured / 2.0, 0.5),
            Some(featured) => (featured, 1.0),
        };
        let (base, overall) = published(game, pool);
        Some(Self {
            hard: rule.hard,
            soft,
            rates: curve(base, overall, soft, rule.hard),
            featured,
            earlier,
            wanted,
        })
    }

    /// The featured chance at a moment on a server's clock.
    pub fn featured_at(&self, at: Option<i64>, zone: i32) -> Option<f64> {
        match (self.earlier, at) {
            (Some((odds, until)), Some(at)) if at - i64::from(zone - 8) * 3600 < until => {
                Some(odds)
            }
            _ => self.featured,
        }
    }

    /// Average number of pulls per 5★.
    pub fn average_run(&self) -> f64 {
        average_run(&self.rates)
    }
}

fn average_run(rates: &[f64]) -> f64 {
    let mut still_waiting = 1.0;
    let mut pulls = 0.0;
    for rate in rates {
        pulls += still_waiting;
        still_waiting *= 1.0 - rate;
    }
    pulls
}

/// How long a run is on average that has gone on for so many pulls.
pub fn expected_length(rates: &[f64], pulls: f64) -> f64 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a count of pulls, never negative and never beyond the guarantee"
    )]
    let done = (pulls.max(0.0).round() as usize).min(rates.len());
    pulls + average_run(&rates[done..])
}

/// Where the last of some stars was in a ten-pull, 1 to 10, when only their number is known. `run` has the chances of a
/// run and how far it was before; without it every place is as likely as the others.
pub fn last_of_ten(stars: usize, run: Option<(&[f64], f64)>) -> f64 {
    const PLACES: usize = 10;
    let stars = stars.clamp(1, PLACES);
    let likely = run.and_then(|(rates, before)| {
        // chance[n][last]: n stars so far, the last of them in this place; 0 when there was none.
        let mut chance = vec![[0.0; PLACES + 1]; stars + 1];
        chance[0][0] = 1.0;
        for place in 1..=PLACES {
            let so_far = std::mem::replace(&mut chance, vec![[0.0; PLACES + 1]; stars + 1]);
            for (n, row) in so_far.iter().enumerate() {
                for (last, here) in row.iter().enumerate().filter(|(_, here)| **here > 0.0) {
                    let begun = if last == 0 { before } else { 0.0 };
                    let rate = rate_after(rates, begun, place - 1 - last);
                    chance[n][last] += here * (1.0 - rate);
                    if n < stars {
                        chance[n + 1][place] += here * rate;
                    }
                }
            }
        }
        let all: f64 = chance[stars].iter().sum();
        let places = (0u32..).map(f64::from).zip(&chance[stars]);
        (all > 0.0).then(|| places.map(|(place, chance)| place * chance).sum::<f64>() / all)
    });
    likely.unwrap_or_else(|| {
        let stars = f64::from(u32::try_from(stars).unwrap_or_default());
        stars * 11.0 / (stars + 1.0)
    })
}

/// The chance on the pull after `begun` and `more` pulls of a run.
fn rate_after(rates: &[f64], begun: f64, more: usize) -> f64 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a count of pulls, never negative and never beyond the guarantee"
    )]
    let begun = begun.max(0.0).round() as usize;
    rates.get(begun + more).copied().unwrap_or(1.0)
}

/// The chance on every pull: `base` until soft pity, then rising by the same step each time, so that the average is
/// `overall`. Without a soft pity it stays at `base` until the pull that is certain.
fn curve(base: f64, overall: f64, soft: Option<u32>, hard: u32) -> Vec<f64> {
    /// A curve is asked for on every load, and there are only as many as there are kinds of pool.
    type Known = Vec<((u64, u64, Option<u32>, u32), Vec<f64>)>;
    static KNOWN: LazyLock<Mutex<Known>> = LazyLock::new(Mutex::default);
    let key = (base.to_bits(), overall.to_bits(), soft, hard);
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, rates)) = known.iter().find(|(k, _)| *k == key) {
        return rates.clone();
    }
    let with_step = |step: f64| -> Vec<f64> {
        (1..=hard)
            .map(|pull| {
                if pull == hard {
                    1.0
                } else {
                    let raised = soft.map_or(0, |soft| (pull + 1).saturating_sub(soft));
                    (base + f64::from(raised) * step).min(1.0)
                }
            })
            .collect()
    };
    let (mut low, mut high) = (0.0f64, 1.0f64);
    if soft.is_some() {
        for _ in 0..60 {
            let middle = f64::midpoint(low, high);
            if average_run(&with_step(middle)) > 1.0 / overall {
                low = middle;
            } else {
                high = middle;
            }
        }
    }
    let rates = with_step(low);
    known.push((key, rates.clone()));
    rates
}

/// The chance that a run which already has `pity` pulls ends on its next pull, the one after, and so on.
fn landing(rates: &[f64], pity: u32) -> Vec<f64> {
    // No run is that long, so nothing is known about this one: it is taken as a new one.
    let start = Some(pity as usize)
        .filter(|pity| *pity < rates.len())
        .unwrap_or_default();
    let mut still_waiting = 1.0;
    rates[start..]
        .iter()
        .map(|rate| {
            let here = still_waiting * rate;
            still_waiting *= 1.0 - rate;
            here
        })
        .collect()
}

/// A distribution over whole numbers: `chances[i]` belongs to `from + i`.
#[derive(Debug, Clone)]
struct Spread {
    from: usize,
    chances: Vec<f64>,
}

impl Spread {
    /// The sum of two independent numbers. Ends whose whole weight is far below what a `f64` near 1 can hold are cut
    /// off, so adding up a thousand runs stays quick.
    fn plus(&self, other: &Spread) -> Spread {
        const NOTHING: f64 = 1e-18;
        let mut chances = vec![0.0; self.chances.len() + other.chances.len() - 1];
        for (i, a) in self.chances.iter().enumerate() {
            for (sum, b) in chances[i..].iter_mut().zip(&other.chances) {
                *sum += a * b;
            }
        }
        let front = chances
            .iter()
            .position(|p| *p > NOTHING)
            .unwrap_or_default();
        let back = chances.iter().rposition(|p| *p > NOTHING).unwrap_or(front);
        chances.truncate(back + 1);
        chances.drain(..front);
        Spread {
            from: self.from + other.from + front,
            chances,
        }
    }

    /// The chance of at most `limit`.
    fn up_to(&self, limit: usize) -> f64 {
        limit.checked_sub(self.from).map_or(0.0, |last| {
            self.chances.iter().take(last + 1).sum::<f64>().min(1.0)
        })
    }
}

/// How a history compares with everyone else's by the published chances.
///
/// It is measured on the longest part of the history in which no pull is missing and which begins right after a 5★,
/// or with the account. Before that nobody knows how far the counter was, and counting those pulls from 0 would call
/// everyone lucky.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Luck {
    /// Share (0 to 1) of players who have fewer 5★ after as many pulls, plus half of those who have exactly as many,
    /// by the published rates. 0.5 is average.
    pub percentile: f64,
    /// The average number of 5★ in `pulls` pulls.
    pub expected_fives: f64,
    /// The pulls and the 5★ this was measured on.
    pub pulls: u32,
    pub fives: u32,
}

/// The place of `fives` 5★ among all the numbers of 5★ that so many pulls from an empty counter can give: the share
/// that have fewer, and half of those that have as many.
pub fn luck(rates: &[f64], pulls: u32, fives: u32) -> Luck {
    let one_run = Spread {
        from: 1,
        chances: landing(rates, 0),
    };
    let total = pulls as usize;
    // "At least n 5★ in t pulls" is "n runs take at most t pulls", so two sums of runs give both shares.
    let (mut sum, mut power, mut left) = (
        Spread {
            from: 0,
            chances: vec![1.0],
        },
        one_run.clone(),
        fives,
    );
    while left > 0 {
        if left % 2 == 1 {
            sum = sum.plus(&power);
        }
        left /= 2;
        if left > 0 {
            power = power.plus(&power);
        }
    }
    let at_least = sum.up_to(total);
    let more = sum.plus(&one_run).up_to(total);
    Luck {
        percentile: (1.0 - at_least + (at_least - more) / 2.0).clamp(0.0, 1.0),
        expected_fives: expected_fives(&one_run.chances, total),
        pulls,
        fives,
    }
}

/// The average number of 5★ in `total` pulls from an empty counter.
fn expected_fives(run: &[f64], total: usize) -> f64 {
    // chance[t]: that pull t is a 5★. It ends a run that began right after an earlier one, or at the start.
    let mut chance = vec![0.0; total + 1];
    chance[0] = 1.0;
    let mut sum = 0.0;
    for t in 1..=total {
        let here: f64 = run
            .iter()
            .take(t)
            .enumerate()
            .map(|(length, p)| p * chance[t - 1 - length])
            .sum();
        chance[t] = here;
        sum += here;
    }
    sum
}

/// The chance of having `copies` of one featured 5★ (or any 5★, in a pool without a featured one) within n pulls, for
/// every n up to the worst case. `cdf[0]` is 0 and the last entry is 1.
pub fn plan(odds: &PoolOdds, copies: u32, pity: u32, guaranteed: bool) -> Vec<f64> {
    let (open, promised) = odds.wanted;
    let fresh = landing(&odds.rates, 0);
    // `free` and `owed`: the chance of standing right after a 5★ on pull n, with the next one open or guaranteed.
    let (mut free, mut owed) = if guaranteed {
        (vec![0.0], vec![1.0])
    } else {
        (vec![1.0], vec![0.0])
    };
    let after = |stand: &[f64], run: &[f64]| -> Vec<f64> {
        let mut out = vec![0.0; stand.len() + run.len()];
        for (at, chance) in stand
            .iter()
            .enumerate()
            .filter(|(_, chance)| **chance > 0.0)
        {
            for (length, p) in run.iter().enumerate() {
                out[at + length + 1] += chance * p;
            }
        }
        out
    };
    let mut run = landing(&odds.rates, pity);
    for _ in 0..copies {
        let landed = after(&free, &run);
        let sure = after(&owed, &run);
        let of = |list: &[f64], at: usize| list.get(at).copied().unwrap_or_default();
        // It was another 5★, so the next one is certain to be the wanted one.
        let other: Vec<f64> = (0..landed.len().max(sure.len()))
            .map(|at| of(&landed, at) * (1.0 - open) + of(&sure, at) * (1.0 - promised))
            .collect();
        let second = if other.iter().any(|p| *p > 0.0) {
            after(&other, &fresh)
        } else {
            Vec::new()
        };
        let mut next = vec![0.0; second.len().max(other.len())];
        for (at, sum) in next.iter_mut().enumerate() {
            *sum = of(&second, at) + of(&landed, at) * open + of(&sure, at) * promised;
        }
        free = next;
        owed = vec![0.0];
        run.clone_from(&fresh);
    }
    let worst = free.iter().rposition(|p| *p > 0.0).unwrap_or_default();
    let mut sum = 0.0;
    let mut cdf: Vec<f64> = free[..=worst]
        .iter()
        .map(|p| {
            sum += p;
            f64::min(sum, 1.0)
        })
        .collect();
    if let Some(last) = cdf.last_mut() {
        *last = 1.0; // what is missing is rounding: every way to the last copy ends here
    }
    cdf
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::RuleSet;

    fn odds(game: Game, pool: Pool) -> PoolOdds {
        PoolOdds::of(game, pool, RuleSet::bundled().game(game)).unwrap()
    }

    #[test]
    fn rates_reproduce_published_overall_rate() {
        for game in Game::ALL {
            for spec in game.pools() {
                let Some(odds) = PoolOdds::of(game, spec.pool, RuleSet::bundled().game(game))
                else {
                    assert_eq!((game, spec.pool), (Game::Hk4e, Pool::Beginner));
                    continue;
                };
                let (base, overall) = published(game, spec.pool);
                assert_eq!(odds.rates.len(), odds.hard as usize);
                assert!((odds.rates[0] - base).abs() < 1e-12);
                assert!((odds.rates[odds.rates.len() - 1] - 1.0).abs() < 1e-12);
                assert!(odds.rates.is_sorted(), "{game:?} {:?}", spec.pool);
                if (game, spec.pool) == (Game::Hkrpg, Pool::Beginner) {
                    continue; // no published average, and no rise before its guarantee at 50
                }
                let average = 1.0 / odds.average_run();
                assert!(
                    (average - overall).abs() < 1e-6,
                    "{game:?} {:?}: {average}",
                    spec.pool
                );
                let soft = odds.soft.unwrap() as usize;
                assert!((odds.rates[soft - 2] - base).abs() < 1e-12);
                assert!(odds.rates[soft - 1] > base);
            }
        }
    }

    #[test]
    fn collaboration_warps_have_the_odds_of_the_ordinary_ones() {
        let (character, collab) = (
            odds(Game::Hkrpg, Pool::Character),
            odds(Game::Hkrpg, Pool::Collab),
        );
        assert_eq!(collab, character);
        let (cone, collab) = (
            odds(Game::Hkrpg, Pool::Weapon),
            odds(Game::Hkrpg, Pool::CollabWeapon),
        );
        assert_eq!(collab, cone);
        assert_eq!((collab.soft, collab.featured), (Some(66), Some(75.0)));
    }

    #[test]
    fn genshin_characters_have_55_percent_since_version_5_0() {
        let odds = odds(Game::Hk4e, Pool::Character);
        assert_eq!(odds.featured, Some(55.0));
        let at = |time: &str, zone| odds.featured_at(clock::parse(time), zone);
        assert_eq!(at("2024-08-28 10:59:59", 8), Some(50.0));
        assert_eq!(at("2024-08-28 11:00:00", 8), Some(55.0));
        // The same instant is still the evening of the 27th in America.
        assert_eq!(at("2024-08-27 21:59:59", -5), Some(50.0));
        assert_eq!(at("2024-08-27 22:00:00", -5), Some(55.0));
        // A later rules feed that says something else is believed.
        let mut rules = RuleSet::bundled();
        rules.game_mut(Game::Hk4e).banners[0].odds = Some(60);
        let odds = PoolOdds::of(Game::Hk4e, Pool::Character, rules.game(Game::Hk4e)).unwrap();
        assert_eq!((odds.featured, odds.earlier), (Some(60.0), None));
    }

    /// The number of 5★ counted pull by pull, to compare the sums of runs with.
    fn counted(rates: &[f64], total: usize) -> Vec<f64> {
        let hard = rates.len();
        let mut states = vec![vec![0.0; hard]; total + 1];
        states[0][0] = 1.0;
        for _ in 0..total {
            let mut next = vec![vec![0.0; hard]; total + 1];
            for (fives, by_pity) in states.iter().enumerate() {
                for (pity, chance) in by_pity.iter().enumerate().filter(|(_, c)| **c > 0.0) {
                    if fives < total {
                        next[fives + 1][0] += chance * rates[pity];
                    }
                    if pity + 1 < hard {
                        next[fives][pity + 1] += chance * (1.0 - rates[pity]);
                    }
                }
            }
            states = next;
        }
        states.iter().map(|by_pity| by_pity.iter().sum()).collect()
    }

    #[test]
    fn luck_is_the_exact_share_of_fewer_plus_half_of_equal() {
        let rates = odds(Game::Hk4e, Pool::Weapon).rates;
        for total in [50usize, 173, 300] {
            let shares = counted(&rates, total);
            let expected: f64 = shares
                .iter()
                .enumerate()
                .map(|(n, p)| f64::from(u32::try_from(n).unwrap()) * p)
                .sum();
            for fives in 0..8 {
                let exact = shares[..fives].iter().sum::<f64>() + shares[fives] / 2.0;
                let found = luck(
                    &rates,
                    u32::try_from(total).unwrap(),
                    u32::try_from(fives).unwrap(),
                );
                assert!(
                    (found.percentile - exact).abs() < 1e-9,
                    "{fives} of {total}: {} {exact}",
                    found.percentile
                );
                assert!((found.expected_fives - expected).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn luck_is_half_at_the_median() {
        for (game, pool) in [
            (Game::Hk4e, Pool::Character),
            (Game::Hkrpg, Pool::Weapon),
            (Game::Nap, Pool::Bangboo),
        ] {
            let odds = odds(game, pool);
            for total in [20_000u32, 50_000] {
                // A history starts with an empty counter, so the average is a little under one 5★ per average run.
                let expected = luck(&odds.rates, total, 0).expected_fives;
                assert!((expected - f64::from(total) / odds.average_run()).abs() < 1.0);
                // The median of a nearly even spread is the count next to its average. One count more or fewer moves
                // the share by up to 0.055 at these totals, so the middle is met to within half of that.
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "a small positive number"
                )]
                let below = expected.floor() as u32;
                let off = |fives: u32| (luck(&odds.rates, total, fives).percentile - 0.5).abs();
                let median = if off(below) < off(below + 1) {
                    below
                } else {
                    below + 1
                };
                assert!(
                    off(median) < 0.03,
                    "{game:?} {pool:?} {total}: {median} is {} off",
                    off(median)
                );
                assert!(luck(&odds.rates, total, median + 20).percentile > 0.8);
                assert!(luck(&odds.rates, total, median - 20).percentile < 0.2);
            }
        }
        // Nobody has fewer than none, and nobody has more than one per pull.
        let rates = odds(Game::Hk4e, Pool::Character).rates;
        assert!(luck(&rates, 90, 0).percentile < 1e-9);
        assert!((luck(&rates, 90, 90).percentile - 1.0).abs() < 1e-9);
        assert!(luck(&rates, 0, 0).percentile.is_finite());
    }

    #[test]
    fn the_last_star_of_a_ten_pull_is_where_the_chances_put_it() {
        let rates = odds(Game::Hk4e, Pool::Character).rates;
        for before in [0usize, 40, 70, 78] {
            // Every way ten pulls can go, one bit for each.
            let mut sums = [[0.0; 2]; 11];
            for ways in 0u32..1024 {
                let (mut chance, mut age, mut last) = (1.0, before, 0);
                for place in 1..=10u32 {
                    let rate = rates.get(age).copied().unwrap_or(1.0);
                    if ways & (1 << (place - 1)) == 0 {
                        (chance, age) = (chance * (1.0 - rate), age + 1);
                    } else {
                        (chance, age, last) = (chance * rate, 0, place);
                    }
                }
                let of = &mut sums[ways.count_ones() as usize];
                of[0] += chance;
                of[1] += chance * f64::from(last);
            }
            let start = f64::from(u32::try_from(before).unwrap());
            for (stars, [all, places]) in sums.into_iter().enumerate().skip(1) {
                let found = last_of_ten(stars, Some((&rates, start)));
                assert!(
                    (found - places / all).abs() < 1e-6,
                    "{before} {stars}: {found}"
                );
            }
        }
        // In the middle when nothing is known, and at the end when they are all stars.
        assert!((last_of_ten(1, None) - 5.5).abs() < 1e-12);
        assert!((last_of_ten(10, None) - 10.0).abs() < 1e-12);
        // Rows that cannot be do not make a strange number of it.
        assert!((last_of_ten(1, Some((&rates, 500.0))) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn plan_reaches_certainty_at_the_worst_case() {
        for (game, pool) in [
            (Game::Hk4e, Pool::Character),
            (Game::Hkrpg, Pool::CollabWeapon),
            (Game::Nap, Pool::Standard),
        ] {
            let odds = odds(game, pool);
            let runs = if odds.featured.is_some() { 2 } else { 1 };
            for (copies, pity, guaranteed) in
                [(1, 0, false), (1, 40, true), (3, 79, false), (7, 0, true)]
            {
                let cdf = plan(&odds, copies, pity, guaranteed);
                let owed = u32::from(guaranteed && runs == 2);
                let worst = copies * runs * odds.hard - owed * odds.hard - pity;
                assert_eq!(
                    cdf.len(),
                    worst as usize + 1,
                    "{game:?} {pool:?} {copies} {pity} {guaranteed}"
                );
                assert!(cdf[0].abs() < 1e-15 && (cdf[cdf.len() - 1] - 1.0).abs() < 1e-15);
                assert!(cdf.is_sorted());
                assert!(cdf[cdf.len() - 2] < 1.0);
            }
        }
    }

    #[test]
    fn a_plan_counts_the_pity_and_the_guarantee_it_starts_from() {
        let odds = odds(Game::Hkrpg, Pool::Character);
        let first = |pity, guaranteed| plan(&odds, 1, pity, guaranteed)[1];
        assert!((first(0, false) - 0.003).abs() < 1e-12, "half of 0.6%");
        assert!((first(0, true) - 0.006).abs() < 1e-12);
        assert!((first(89, true) - 1.0).abs() < 1e-12);
        assert!((first(89, false) - 0.5).abs() < 1e-12);
        // A counter that cannot be says nothing, least of all that the next pull is certain.
        assert!((first(90, true) - 0.006).abs() < 1e-12);
        assert!((first(400, false) - 0.003).abs() < 1e-12);
    }
}
