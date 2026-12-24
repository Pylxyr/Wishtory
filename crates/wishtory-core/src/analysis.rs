//! One pass over the saved pulls of an account that everything else is read from: pity counters, results, banners.
//!
//! What a history can and cannot tell:
//!
//! * The first run of a pool may have begun before the first saved pull (the games only keep a year), so its length is
//!   "at least this many". It is shown, but it does not count in averages, unless the history reaches back to the
//!   account's first days and has everything since. The Beginners' Wish and the Departure Warp say so when their pulls
//!   are the oldest there are: they are cheaper than any other and gone after a few ten-pulls, so they are made first.
//! * Pulls are missing where one download or file ends before the next begins, and where a run is longer than the
//!   guarantee allows. The counters start again at such a place, because a 5★ may be among the missing pulls: from
//!   there they count what is proven, and the run that crosses it is "at least this many" too. The pool is marked
//!   incomplete, and whether the next 5★ is guaranteed is unknown until a later 5★ settles it.
//! * A featured 5★ is a won 50/50 or a guaranteed one. Which of the two is known only when the 5★ before it is.
//! * A 5★ that the catalog does not know, or that does not belong on its banner, has no result, and leaves open
//!   whether the next one is guaranteed.

use crate::{
    banners::{BannerIndex, Judge, Moment, Window},
    catalog::{BannerEntry, BannerSet},
    clock,
    db::{SavedAccount, Stamp, Stretch},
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
    /// It took at least so many: part of the run is not saved.
    pub at_least: bool,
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
    /// Whether every pull of its run is saved, as far as that can be told. If not, it took at least `pity` pulls.
    pub whole: bool,
}

/// A part of a history that begins with an empty counter and in which no pull is missing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Whole {
    pub pulls: u32,
    pub fives: u32,
}

/// The beginning of the account, when its oldest saved pull is one of its first.
#[derive(Clone, Copy)]
struct Start(Option<i64>);

impl Start {
    fn new(oldest: Option<(Pool, Option<i64>)>) -> Self {
        Self(oldest.and_then(|(pool, at)| at.filter(|_| pool == Pool::Beginner)))
    }

    /// Whether nothing of a pool can be missing from the beginning up to a moment, or up to the last look at it.
    fn is_followed_to(self, moment: Option<i64>, of_pool: &[Stretch]) -> bool {
        self.0.is_some_and(|start| {
            of_pool.first().is_some_and(|stretch| {
                stretch.from <= start && moment.map_or(of_pool.len() == 1, |at| at <= stretch.to)
            })
        })
    }
}

/// For which times the pulls of a pool are complete, while its pulls are gone through.
#[derive(Debug, Clone)]
struct Covered {
    /// Oldest first.
    stretches: Vec<Stretch>,
    /// The one the last pull is in or after, and whether it is in it.
    current: usize,
    holds_the_last: bool,
}

impl Covered {
    /// Moves on to a pull. Returns whether some may be missing between the last one and this: one that is in no stretch
    /// may have some on either side.
    fn crosses_a_gap(&mut self, at: Option<i64>) -> bool {
        let (before, held_the_last) = (self.current, self.holds_the_last);
        while let Some(at) = at
            && self.goes_on()
            && self.stretches[self.current].to < at
        {
            self.current += 1;
        }
        self.holds_the_last = at.is_none_or(|at| {
            let stretch = self.stretches.get(self.current);
            stretch.is_some_and(|stretch| (stretch.from..=stretch.to).contains(&at))
        });
        !(held_the_last && self.holds_the_last && self.current == before)
    }

    /// Whether there is a stretch after the one of the last pull.
    fn goes_on(&self) -> bool {
        self.current + 1 < self.stretches.len()
    }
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
    /// Pulls since the last 5★ and since the last 4★, or since the last place where pulls are missing.
    pub pity: u32,
    pub four_pity: u32,
    /// Where the open run gave a 4★, counted from 1.
    pub current_fours: Vec<u32>,
    /// `None` when it is not proven either way, and for a pool without a featured item.
    pub guaranteed: Option<bool>,
    /// Pulls are missing between saved ones, or after the last.
    pub incomplete: bool,
    /// The counters may be higher: the run began before the first saved pull, or pulls of it are missing.
    pub at_least: bool,
    pub four_at_least: bool,
    /// The part since the counter was last known to be empty, and the longest one before.
    since_known: Option<Whole>,
    longest_whole: Whole,
    covered: Covered,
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
        stretches: Vec<Stretch>,
    ) -> Self {
        let rules = rules.game(game);
        Self {
            pool: spec.pool,
            label: rules
                .banners
                .iter()
                .find(|b| b.key == spec.pool.as_str())
                .map_or_else(|| spec.name.to_owned(), |b| b.label.clone()),
            odds: PoolOdds::of(game, spec.pool, rules),
            total: 0,
            fives: Vec::new(),
            fours: Vec::new(),
            pity: 0,
            four_pity: 0,
            current_fours: Vec::new(),
            guaranteed: None,
            incomplete: false,
            at_least: true,
            four_at_least: true,
            since_known: None,
            longest_whole: Whole::default(),
            covered: Covered {
                stretches,
                current: 0,
                holds_the_last: false,
            },
            seasons: spec.pool.comes_and_goes().then(|| index.seasons(spec.pool)),
        }
    }

    pub fn has_featured(&self) -> bool {
        self.odds
            .as_ref()
            .is_some_and(|odds| odds.featured.is_some())
    }

    /// Pulls are missing in the open run, and not only before the first saved one.
    pub fn is_broken(&self) -> bool {
        self.incomplete && self.at_least
    }

    /// Star Rail's Departure Warp ends after its 50 pulls, and only one 5★ of it is certain.
    pub fn is_over(&self) -> bool {
        let last = self.odds.as_ref().map(|odds| odds.hard);
        self.pool == Pool::Beginner
            && (!self.fives.is_empty() || last.is_some_and(|last| self.total >= last))
    }

    /// The longest part that luck can be measured on.
    pub fn longest_whole(&self) -> Whole {
        let since = self.since_known.unwrap_or_default();
        if since.pulls >= self.longest_whole.pulls {
            since
        } else {
            self.longest_whole
        }
    }

    /// Before the first pull, or for a pool without any (`first` is `None`).
    fn begin(&mut self, first: Option<i64>, start: Start) {
        if start.is_followed_to(first, &self.covered.stretches) {
            self.at_least = false;
            self.four_at_least = false;
            self.since_known = Some(Whole::default());
            self.guaranteed = self.has_featured().then_some(false);
        }
    }

    /// Pulls are missing here, and a 5★ or a 4★ may be among them.
    fn break_off(&mut self) {
        self.longest_whole = self.longest_whole();
        self.since_known = None;
        self.pity = 0;
        self.four_pity = 0;
        self.current_fours.clear();
        self.guaranteed = None;
        self.incomplete = true;
        self.at_least = true;
        self.four_at_least = true;
    }

    /// Counts one more pull.
    fn count(&mut self, at: Option<i64>, rank: u8, start: Start) {
        if self.total == 0 {
            self.begin(at, start);
        }
        if self.covered.crosses_a_gap(at) && self.total > 0 {
            self.break_off();
        }
        let too_long = |odds: &PoolOdds| self.pity + u32::from(rank != 5) >= odds.hard;
        if self.four_pity >= LONGEST_FOUR_RUN || self.odds.as_ref().is_some_and(too_long) {
            // Somewhere since the last 5★ or 4★, so nothing of that part is a measure of luck.
            self.since_known = None;
            self.break_off();
        }
        self.total += 1;
        self.pity += 1;
        self.four_pity += 1;
        if let Some(whole) = &mut self.since_known {
            whole.pulls += 1;
        }
    }

    /// After the last pull: whether later ones may be missing.
    fn finish(&mut self, start: Start) {
        if self.total == 0 {
            self.begin(None, start);
        } else if self.covered.goes_on() && !self.is_over() {
            self.break_off();
        }
    }

    fn five(&mut self, pull: usize) -> Star {
        let star = Star {
            pull,
            pity: std::mem::take(&mut self.pity),
            whole: !std::mem::take(&mut self.at_least),
        };
        self.fives.push(star);
        self.current_fours.clear();
        // The first 5★ after an unknown start is not counted: it only says that the counter is empty now.
        match &mut self.since_known {
            Some(whole) => whole.fives += 1,
            unknown => *unknown = Some(Whole::default()),
        }
        star
    }

    fn four(&mut self, pull: usize) -> Star {
        // A 5★ in between does not start this count again: the games guarantee a 4★ on a counter of its own.
        let star = Star {
            pull,
            pity: std::mem::take(&mut self.four_pity),
            whole: !std::mem::take(&mut self.four_at_least),
        };
        self.current_fours.push(self.pity);
        self.fours.push(star);
        star
    }

    /// What a 5★ of a pool with a featured item was, and what that makes the next one.
    fn decide(&mut self, lost: Option<bool>) -> Option<Outcome> {
        let before = std::mem::replace(&mut self.guaranteed, lost);
        match (lost?, before) {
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
            coverage,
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

        let mut stretches: HashMap<Pool, Vec<Stretch>> = HashMap::new();
        for stretch in coverage {
            if let Some(pool) = game.pool(&stretch.wish_type) {
                stretches.entry(pool).or_default().push(stretch);
            }
        }
        for of_pool in stretches.values_mut() {
            of_pool.sort_by_key(|stretch| stretch.from);
        }
        let oldest = pools.first().and_then(|pool| Some(((*pool)?, times[0])));
        let start = Start::new(oldest);
        let mut runs: Vec<PoolRun> = game
            .pools()
            .iter()
            .map(|spec| {
                let of_pool = stretches.remove(&spec.pool).unwrap_or_default();
                PoolRun::new(spec, game, data.rules, &index, of_pool)
            })
            .collect();
        let mut results = Vec::with_capacity(saved.len());
        for (at, pull) in saved.iter().enumerate() {
            let Some(run) = pools[at].and_then(|pool| runs.iter_mut().find(|r| r.pool == pool))
            else {
                results.push((None, None));
                continue;
            };
            let item = &items[pull.item];
            run.count(times[at], item.rank, start);
            results.push(match item.rank {
                5 => {
                    let outcome = moment(at)
                        .filter(|_| run.has_featured())
                        .and_then(|moment| {
                            // A weapon on a character banner is a mistake in the data and proves nothing.
                            let fits = (item.kind == Kind::Weapon) == run.pool.gives_weapons();
                            let lost = judge.lost(moment, &item.name, placed[at]);
                            run.decide(lost.filter(|_| fits))
                        });
                    (Some(run.five(at)), outcome)
                }
                4 => (Some(run.four(at)), None),
                _ => (None, None),
            });
        }
        for run in &mut runs {
            run.finish(start);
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
            .map(|(((pull, (star, outcome)), pool), banner)| AnalysedPull {
                id: pull.id,
                time: pull.time,
                item: pull.item,
                wish_type: pull.wish_type,
                pool,
                banner,
                pity: star.map(|star: Star| star.pity),
                at_least: star.is_some_and(|star| !star.whole),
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
