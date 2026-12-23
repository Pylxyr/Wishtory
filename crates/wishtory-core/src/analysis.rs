//! One pass over the saved pulls of an account that everything else is read from: pity counters, results, banners.
//!
//! What a history can and cannot tell:
//!
//! * The first run of a pool may have begun before the first saved pull (the games only keep a year), so its length is
//!   "at least this many". It is shown, but it does not count in averages, unless the history reaches back to the
//!   account's first days. The Beginners' Wish and the Departure Warp say so: they are cheaper than any other and gone
//!   after a few ten-pulls, so they are made first.
//! * A run longer than the guarantee allows has pulls missing in it. It does not count in averages either, the pool is
//!   marked incomplete, and whether the next 5★ is guaranteed is unknown again.
//! * A featured 5★ is a won 50/50 or a guaranteed one. Which of the two is known only when the 5★ before it is.

use crate::{
    banners::{BannerIndex, Judge, Moment, Window},
    catalog::{BannerEntry, BannerSet},
    clock,
    db::{SavedAccount, Stamp},
    identity::Names,
    models::{Game, Kind, Pool, PoolSpec},
    odds::PoolOdds,
    rules::RuleSet,
};
use serde::Serialize;
use std::collections::HashMap;

/// A 4★ is certain within 10 pulls, and a 5★ on that pull pushes it back. Longer than this, pulls are missing.
const LONGEST_FOUR_RUN: u32 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "PullOutcome"))]
pub enum Outcome {
    Win,
    Loss,
    Guaranteed,
}

/// The signed game data an account is read with.
#[derive(Clone, Copy)]
pub struct GameData<'a> {
    pub names: &'a Names,
    pub banners: &'a BannerSet,
    pub rules: &'a RuleSet,
}

/// An item as it is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownItem {
    /// "" when the catalog does not know the item.
    pub item_id: String,
    pub name: String,
    pub kind: Kind,
    pub rank: u8,
}

#[derive(Debug, Clone)]
pub struct AnalysedPull {
    pub id: String,
    pub time: String,
    /// Position in [`Analysis::items`].
    pub item: usize,
    /// The wish type as the game numbers it.
    pub wish_type: String,
    pub pool: Option<Pool>,
    /// Position in [`Analysis::banners`].
    pub banner: Option<usize>,
    /// Pulls it took to a 5★ or 4★; `None` for a 3★.
    pub pity: Option<u32>,
    pub outcome: Option<Outcome>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacedBanner {
    pub id: String,
    pub name: String,
    pub featured: Vec<String>,
}

/// A 4★ or 5★ of a pool.
#[derive(Debug, Clone, Copy)]
pub struct Star {
    /// Position in [`Analysis::pulls`].
    pub pull: usize,
    pub pity: u32,
    /// Whether every pull of its run is saved, as far as that can be told.
    pub whole: bool,
}

/// One pity counter from its first saved pull to its last.
#[derive(Debug, Clone)]
pub struct PoolRun {
    pub pool: Pool,
    /// Name from the rules feed, else the app's own.
    pub label: String,
    /// `None` when there is no counter to show; see [`PoolOdds::of`].
    pub odds: Option<PoolOdds>,
    pub total: u32,
    /// Oldest first.
    pub fives: Vec<Star>,
    pub fours: Vec<Star>,
    /// Pulls since the last 5★ and since the last 4★.
    pub pity: u32,
    pub four_pity: u32,
    /// Where the open run gave a 4★, counted from 1.
    pub current_fours: Vec<u32>,
    pub guaranteed: Option<bool>,
    /// Pulls are missing between saved ones.
    pub incomplete: bool,
    /// When the pool is open, on the account's server clock; `None` for one that always is.
    seasons: Option<Vec<Window>>,
}

/// Everything worked out about one account.
#[derive(Debug, Clone)]
pub struct Analysis {
    pub stamp: Stamp,
    pub game: Game,
    pub timezone: i32,
    pub items: Vec<ShownItem>,
    pub banners: Vec<PlacedBanner>,
    /// Oldest first.
    pub pulls: Vec<AnalysedPull>,
    /// In display order: every pool of the game, those without a pull too.
    pub pools: Vec<PoolRun>,
}

impl PoolRun {
    fn new(
        spec: &PoolSpec,
        game: Game,
        rules: &RuleSet,
        index: &BannerIndex<'_>,
        from_start: bool,
    ) -> Self {
        let rules = rules.game(game);
        let odds = PoolOdds::of(game, spec.pool, rules);
        Self {
            pool: spec.pool,
            label: rules
                .banners
                .iter()
                .find(|b| b.key == spec.pool.as_str())
                .map_or_else(|| spec.name.to_owned(), |b| b.label.clone()),
            guaranteed: odds
                .as_ref()
                .filter(|odds| odds.featured.is_some() && from_start)
                .map(|_| false),
            odds,
            total: 0,
            fives: Vec::new(),
            fours: Vec::new(),
            pity: 0,
            four_pity: 0,
            current_fours: Vec::new(),
            incomplete: false,
            seasons: spec.pool.comes_and_goes().then(|| index.seasons(spec.pool)),
        }
    }

    /// Counts one more pull, before its rank is looked at.
    fn count(&mut self) {
        self.total += 1;
        self.pity += 1;
        self.four_pity += 1;
        if self.odds.as_ref().is_some_and(|odds| self.pity > odds.hard) {
            self.incomplete = true;
            if self.guaranteed.is_some() {
                self.guaranteed = None;
            }
        }
    }

    fn five(&mut self, pull: usize, from_start: bool) -> u32 {
        let pity = std::mem::take(&mut self.pity);
        self.current_fours.clear();
        let within = self.odds.as_ref().is_none_or(|odds| pity <= odds.hard);
        self.fives.push(Star {
            pull,
            pity,
            whole: within && (from_start || !self.fives.is_empty()),
        });
        pity
    }

    fn four(&mut self, pull: usize, from_start: bool) -> u32 {
        // A 5★ in between does not start this count again: the games guarantee a 4★ on a counter of its own.
        let pity = std::mem::take(&mut self.four_pity);
        self.current_fours.push(self.pity);
        self.fours.push(Star {
            pull,
            pity,
            whole: pity <= LONGEST_FOUR_RUN && (from_start || !self.fours.is_empty()),
        });
        pity
    }

    /// What a 5★ of a pool with a featured item was, and what that makes the next one.
    fn decide(&mut self, lost: bool) -> Option<Outcome> {
        let before = self.guaranteed.replace(lost);
        match (lost, before) {
            (true, _) => Some(Outcome::Loss),
            (false, Some(true)) => Some(Outcome::Guaranteed),
            (false, Some(false)) => Some(Outcome::Win),
            (false, None) => None,
        }
    }
}

/// The average length of the whole runs.
pub fn average(stars: &[Star]) -> Option<f64> {
    let (mut sum, mut count) = (0u32, 0u32);
    for star in stars.iter().filter(|s| s.whole) {
        sum += star.pity;
        count += 1;
    }
    (count > 0).then(|| f64::from(sum) / f64::from(count))
}

impl Analysis {
    pub fn new(account: SavedAccount, data: GameData<'_>) -> Self {
        let SavedAccount {
            stamp,
            game,
            timezone,
            items: stored,
            pulls: saved,
            coverage: _,
        } = account;
        let items: Vec<ShownItem> = stored
            .iter()
            .map(|item| show(game, item, data.names))
            .collect();
        let index = BannerIndex::new(&data.banners.banners, game, timezone);
        let judge = Judge::new(data.rules.game(game), &index, timezone);
        let times: Vec<Option<i64>> = saved.iter().map(|p| clock::parse(&p.time)).collect();
        let pools: Vec<Option<Pool>> = saved.iter().map(|p| game.pool(&p.wish_type)).collect();
        let moment = |at: usize| {
            Some(Moment {
                pool: pools[at]?,
                at: times[at],
                gacha_id: &saved[at].gacha_id,
                item_id: &items[saved[at].item].item_id,
            })
        };
        let placed = index.place_all((0..saved.len()).map(moment));

        let from_start = pools.contains(&Some(Pool::Beginner));
        let mut runs: Vec<PoolRun> = game
            .pools()
            .iter()
            .map(|spec| PoolRun::new(spec, game, data.rules, &index, from_start))
            .collect();
        let mut results = Vec::with_capacity(saved.len());
        for (at, pull) in saved.iter().enumerate() {
            let Some(run) = pools[at].and_then(|pool| runs.iter_mut().find(|r| r.pool == pool))
            else {
                results.push((None, None));
                continue;
            };
            run.count();
            let item = &items[pull.item];
            results.push(match item.rank {
                5 => {
                    let has_featured = run.odds.as_ref().is_some_and(|o| o.featured.is_some());
                    let outcome = moment(at)
                        .filter(|_| has_featured)
                        .and_then(|moment| run.decide(judge.lost(moment, &item.name, placed[at])));
                    (Some(run.five(at, from_start)), outcome)
                }
                4 => (Some(run.four(at, from_start)), None),
                _ => (None, None),
            });
        }

        // Nobody is owed anything in a pool that was never pulled on.
        for run in runs.iter_mut().filter(|run| run.total == 0) {
            let has_featured = run.odds.as_ref().is_some_and(|o| o.featured.is_some());
            run.guaranteed = has_featured.then_some(false);
        }

        let mut banners = Vec::new();
        let mut numbers: HashMap<&str, usize> = HashMap::new();
        let banner_of: Vec<Option<usize>> = placed
            .iter()
            .map(|entry| {
                let entry = (*entry)?;
                Some(*numbers.entry(entry.id.as_str()).or_insert_with(|| {
                    banners.push(describe(entry, game, data.names));
                    banners.len() - 1
                }))
            })
            .collect();
        let pulls = saved
            .into_iter()
            .zip(results)
            .zip(pools)
            .zip(banner_of)
            .map(|(((pull, (pity, outcome)), pool), banner)| AnalysedPull {
                id: pull.id,
                time: pull.time,
                item: pull.item,
                wish_type: pull.wish_type,
                pool,
                banner,
                pity,
                outcome,
            })
            .collect();
        Self {
            stamp,
            game,
            timezone,
            items,
            banners,
            pulls,
            pools: runs,
        }
    }

    pub fn item_of(&self, star: Star) -> &ShownItem {
        &self.items[self.pulls[star.pull].item]
    }

    pub fn run(&self, pool: Pool) -> Option<&PoolRun> {
        self.pools.iter().find(|run| run.pool == pool)
    }

    /// The counters of every pool the game has at `now` (UTC), pulled on or not, and of those that are over and hold
    /// pulls. In the order of the game's pools.
    pub fn counters(&self, now: i64) -> impl Iterator<Item = (&PoolRun, &PoolOdds)> {
        let here = now + i64::from(self.timezone) * 3_600;
        let open = move |run: &PoolRun| {
            run.seasons
                .as_ref()
                .is_none_or(|seasons| seasons.iter().any(|window| window.holds(here)))
        };
        self.pools
            .iter()
            .filter(move |run| run.total > 0 || open(run))
            .filter_map(|run| Some((run, run.odds.as_ref()?)))
    }
}

fn show(game: Game, item: &crate::identity::Item, names: &Names) -> ShownItem {
    // An item saved before the catalog knew it is recognised here too, so a release can be judged by what it would
    // change before it is applied.
    let better = names.identify(game, item);
    let item = better.as_ref().unwrap_or(item);
    let known = names.get(game, &item.item_id);
    ShownItem {
        item_id: known.map_or_default(|i| i.id.clone()),
        name: known.map_or_else(
            || {
                if item.name.is_empty() {
                    format!("Unknown item {}", item.item_id)
                        .trim_end()
                        .to_owned()
                } else {
                    item.name.clone()
                }
            },
            |i| i.name.clone(),
        ),
        kind: known
            .and_then(|i| Kind::parse(&i.kind))
            .or_else(|| Kind::parse(&item.kind))
            .unwrap_or(Kind::Weapon),
        rank: item.rank,
    }
}

fn describe(entry: &BannerEntry, game: Game, names: &Names) -> PlacedBanner {
    PlacedBanner {
        id: entry.id.clone(),
        name: entry.name.clone(),
        featured: entry
            .featured_5
            .iter()
            .map(|id| {
                names
                    .get(game, id)
                    .map_or(id.as_str(), |i| i.name.as_str())
                    .to_owned()
            })
            .collect(),
    }
}

#[cfg(test)]
pub mod tests;
