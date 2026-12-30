//! What the interface is sent about an account: plain views of an [`Analysis`], shaped by the contract in
//! `src/lib/backend/types.gen.ts`.

use crate::{
    analysis::{self, Analysis, Beginning, MissingPulls, Outcome, PoolRun, ShownItem, Star},
    clock,
    db::Missing,
    error::AppError,
    models::{Kind, Pool},
    odds::{self, Luck, PoolOdds},
};
use serde::Serialize;
use std::collections::HashMap;

/// How many of the newest 5★ and 4★ of a pool come with its counter; the rest are fetched when asked for.
const RECENT_FIVES: usize = 50;
const RECENT_FOURS: usize = 20;
/// Below this many pulls luck says nothing.
const LUCK_FROM: u32 = 50;
/// A character has six constellations, so seven copies are all there is to plan for.
const MOST_COPIES: u32 = 7;

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct FiveStar {
    /// Catalog id, "" when the item is not in the catalog.
    pub item_id: String,
    pub name: String,
    /// Pulls it took, this one included.
    pub pity: u32,
    /// It took at least so many: the run began before the first saved pull, or pulls of it are missing.
    pub at_least: bool,
    pub time: String,
    /// null when the pool has no featured item, when the history cannot tell a win from a guaranteed one, and when the
    /// item is unknown or does not belong on its banner.
    pub outcome: Option<Outcome>,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct FourStar {
    pub item_id: String,
    pub name: String,
    pub pity: u32,
    /// As for a 5★.
    pub at_least: bool,
    pub time: String,
    pub is_character: bool,
}

/// A time that no source of the history covers. The app asks the person once whether pulls are missing in it, and
/// `answer_gap` takes the answer, which holds for every pool of the account.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Gap {
    /// First second, server time. null: everything before `to`, from the first day of the account on.
    pub from: Option<String>,
    /// Last second, server time.
    pub to: String,
    /// What the person has said. null: nothing yet. With `nothing` the counters run across this time; when a pull from it
    /// turns up later, or the saved pulls show that some are missing, it is not believed any more.
    pub missing: Option<Missing>,
}

impl From<&analysis::Gap> for Gap {
    fn from(gap: &analysis::Gap) -> Self {
        Self {
            from: gap.between.from.map(clock::format),
            to: clock::format(gap.between.to),
            missing: gap.missing,
        }
    }
}

/// The counter of one pool. A Departure Warp that is over has none.
///
/// Its times are on the clock of the account's server, like those of the pulls. The banners of `get_banners` are in UTC,
/// so whoever compares the two needs the time zone of the account.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct PoolPity {
    pub pool: Pool,
    pub label: String,
    /// Pulls since the last 5★, or since the last place where pulls are missing.
    pub pity: u32,
    /// The counter may be higher than `pity`: the history begins in the middle of this run, or pulls of it are missing.
    /// Also true for a pool without saved pulls, unless the history is complete from the account's first day.
    pub at_least: bool,
    pub hard_pity: u32,
    pub soft_pity: Option<u32>,
    /// Pulls since the last 4★. A 5★ does not reset it. It can be 10 and more, because a 5★ on the tenth pull pushes the
    /// 4★ back: then the next pull that is no 5★ is one, and "of 10" would be wrong.
    pub four_pity: u32,
    pub four_at_least: bool,
    /// Positions (1-based) in the current run of `pity` pulls that gave a 4★.
    pub current_fours: Vec<u32>,
    /// Chance of a 5★ on pull 1, 2, … `hard_pity` of a run. Length is `hard_pity` and the last entry is 1.
    pub rates: Vec<f64>,
    /// Whether the next 5★ is certain to be a featured one. null when the saved pulls do not prove it either way, and
    /// for a pool without a featured item (`featured_odds` is null as well then).
    pub guaranteed: Option<bool>,
    /// Chance in percent that the next 5★ is a featured one when nothing is guaranteed; null for pools without one.
    ///
    /// Genshin raises its 55% after several lost ones in a row (Capturing Radiance) but does not say by how much, so
    /// the 55% are used throughout. The Chronicled Wish has no value here: which items a person set their path to
    /// is not in the history, so any 5★ counts there.
    pub featured_odds: Option<f64>,
    pub total: u32,
    pub five_stars: u32,
    pub four_stars: u32,
    /// How many pulls a 5★ takes this person on average: the average of the runs that are saved from their first pull
    /// to their last. As long as there is none, how many the open run will take on average by the published chances, so
    /// 50 pulls without a 5★ give 76. Runs on both sides of a gap count by the length of their part. null when the
    /// place of no pull in its run is known.
    pub avg_five_pity: Option<f64>,
    /// How many runs that average is made of; with 0 it is the outlook for the open one.
    pub avg_five_runs: u32,
    /// Over whole runs only, from the tenth pull on that is known to be in its place.
    pub avg_four_pity: Option<f64>,
    /// Pulls may be missing between the saved pulls of this pool, or after the last. Runs across such a place are left
    /// out of averages, and `guaranteed` is null until a later 5★ settles it.
    pub incomplete: bool,
    /// Up to this moment (server time) every pull of this pool is known, except for the gaps that `incomplete` names.
    /// Older than that of another pool when this one could not be read, so its counters say how things stood then. null
    /// when no source has ever had a whole list of it.
    pub complete_to: Option<String>,
    /// The times in which pulls of this pool may be missing and nobody but the person knows it, and those they have already
    /// spoken about, oldest first. Times are left out in which the saved pulls themselves show that some are missing. When
    /// `at_least` is true, what `pity` depends on is the newest one that is not answered with `nothing`; none when
    /// `incomplete` explains it, because they show a newer place.
    pub gaps: Vec<Gap>,
    /// Newest first: at most 50 and 20. `get_pool_stars` returns the rest.
    pub recent_fives: Vec<FiveStar>,
    pub recent_fours: Vec<FourStar>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct PoolStars {
    pub fives: Vec<FiveStar>,
    pub fours: Vec<FourStar>,
}

/// `rank` is 5, 4 or 3 in every game (Zenless S, A and B).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct HistoryItem {
    pub item_id: String,
    pub name: String,
    pub kind: Kind,
    pub rank: u8,
    /// False while neither a source nor the game catalog knows how rare it is; `rank` is 3 until then, and the pull can be
    /// anything.
    pub rank_is_known: bool,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct HistoryBanner {
    pub pool: Option<Pool>,
    pub pool_label: String,
    pub name: Option<String>,
}

/// A place where pulls of a pool are missing for certain. Nobody has to be asked: the saved ones cannot have followed each
/// other, a second has only some of its ten, or the game listed a record that could not be read. None of these places is in
/// `PoolPity.gaps`, and none is where a counter begins again although nothing is missing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct HistoryHole {
    pub pool: Pool,
    /// Like `pool_label` of a banner.
    pub pool_label: String,
    /// The missing pulls were made between these two moments, both included, server time. Both are the same when it was in
    /// that second. null: no saved pull of the pool is on that side, so any time before `to` or after `from`.
    pub from: Option<String>,
    pub to: Option<String>,
    /// Position of the pull that the line about them stands above in a list, newest first. It is the number of all pulls
    /// when the line comes after the last one.
    pub before: u32,
    /// The saved pulls alone do not show it: it follows only with what the person said about another time (`PoolPity.gaps`).
    pub rests_on_an_answer: bool,
}

/// The history as columns: one entry per pull at the same index of every array, newest first.
#[derive(Debug, Clone, Default, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct HistoryTable {
    /// Each distinct item and banner once; `item` and `banner` below are indexes into these.
    pub items: Vec<HistoryItem>,
    pub banners: Vec<HistoryBanner>,
    pub id: Vec<String>,
    pub time: Vec<String>,
    pub item: Vec<u32>,
    pub banner: Vec<u32>,
    /// Pity at which a 4★ or 5★ landed; null for 3★.
    pub pity: Vec<Option<u32>>,
    /// The positions in `pity` that say "at least": the run began before the first saved pull, or pulls of it are
    /// missing. There are only a few of these, in rising order.
    pub pity_at_least: Vec<u32>,
    pub outcome: Vec<Option<Outcome>>,
    /// The positions of the pulls that may be another one of their second once more, in rising order. Of these ten-pulls
    /// no source has all ten, so nobody can tell. They are in no number, and `pity` and `outcome` say nothing for them.
    pub maybe_twice: Vec<u32>,
    /// Where pulls are missing for certain, newest first, so `before` is in rising order.
    pub holes: Vec<HistoryHole>,
    /// The pools whose first saved pull may not have been the first one made. Where `PoolPity.gaps` has the time before it,
    /// the question about that says so already.
    pub starts_late: Vec<Pool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum StreakKind {
    Win,
    Loss,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Streak {
    #[cfg_attr(test, ts(inline))]
    pub kind: StreakKind,
    pub length: u32,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct FeaturedRecord {
    /// The chance in percent the wins are measured against.
    pub odds: f64,
    pub wins: u32,
    pub losses: u32,
    pub guaranteed: u32,
    /// Lost ones that count nowhere above, because nobody knows whether they were owed: they could only be lost ones or
    /// nothing, and would make every record look worse than it is. The first 5★ of most histories is one.
    pub left_out: u32,
    /// The last ones that are known to have followed each other, one that was left out included.
    #[cfg_attr(test, ts(inline))]
    pub streak: Option<Streak>,
    /// Every 5★ that is counted above, oldest first.
    pub record: Vec<Outcome>,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct PoolInsight {
    pub pool: Pool,
    pub label: String,
    pub total: u32,
    pub five_stars: u32,
    pub hard_pity: u32,
    pub soft_pity: Option<u32>,
    /// Same meaning as in `PoolPity`.
    pub rates: Vec<f64>,
    /// How many 5★ landed on pull 1, 2, … `hard_pity`. Only runs saved from their first pull to their last count.
    pub histogram: Vec<u32>,
    /// Same meaning as in `PoolPity`, and to be compared with `expected_pity`.
    pub avg_five_pity: Option<f64>,
    pub avg_five_runs: u32,
    /// Average pulls per 5★ by the published rates.
    pub expected_pity: f64,
    /// null with fewer than 50 pulls it can be measured on.
    pub luck: Option<Luck>,
    pub featured: Option<FeaturedRecord>,
    pub earliest: Option<FiveStar>,
    pub latest: Option<FiveStar>,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct MonthCount {
    /// Like `2026-12`.
    pub month: String,
    pub pulls: u32,
    pub five_stars: u32,
    pub four_stars: u32,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct OwnedItem {
    pub item_id: String,
    pub name: String,
    pub kind: Kind,
    pub rank: u8,
    pub count: u32,
    pub first: String,
    pub last: String,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BusiestDay {
    pub day: String,
    pub pulls: u32,
}

#[derive(Debug, Clone, Default, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Insights {
    pub total: u32,
    pub five_stars: u32,
    pub four_stars: u32,
    pub first: Option<String>,
    pub last: Option<String>,
    /// Most pulls made on one server day.
    #[cfg_attr(test, ts(inline))]
    pub busiest_day: Option<BusiestDay>,
    /// Every pool with a guarantee that is open now or has pulls. Genshin's Beginners' Wish has none, and so no rate to
    /// compare with. `total` counts its pulls all the same, so show them as a part of their own.
    pub pools: Vec<PoolInsight>,
    /// Every month from the first pull to the last, empty months included.
    pub months: Vec<MonthCount>,
    /// Every 4★ and 5★ in the saved history, best rank first, then most copies.
    pub collection: Vec<OwnedItem>,
}

/// How many pulls it takes to have some copies of one featured 5★ the person has in mind, or any 5★ where the pool has
/// no featured one (the Chronicled Wish too, whose chosen path is not in the history).
///
/// On Genshin's weapon wish the plan assumes that this weapon is chosen on the Epitomized Path, as it works since
/// version 5.0: the first 5★ is the chosen one in 37.5% of cases (50% with a guarantee carried over from an earlier
/// banner), and the 5★ after another one is certain to be. A Fate Point that was already collected on this banner is not
/// in the history, so none is assumed; with one, the next 5★ is certain.
///
/// On Zenless' Rescreening and Reverberation channels the first S-Rank of every period is the one the person picked. So
/// a plan for one copy is about that one as long as none came in this period, and a plan for more is about any S-Rank.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct PullPlan {
    pub pool: Pool,
    pub copies: u32,
    /// The most copies this pool can be planned for: 7, or 1 for Star Rail's Departure Warp. More is an error.
    pub most_copies: u32,
    /// Where the plan starts from: the same counter as in `PoolPity`.
    pub pity: u32,
    /// The counter may be higher than `pity`. Every chance in `cdf` is then at least so high, and the last entry is the
    /// most pulls it can take.
    pub at_least: bool,
    /// Pulls are missing in the open run: `pity` counts from there on.
    pub incomplete: bool,
    /// null when it is not known; the plan then counts on none, which makes its chances the least there are. Also null for a pool without a featured item.
    pub guaranteed: Option<bool>,
    /// `cdf[n]` is the chance (0 to 1) of having all copies within n pulls; `cdf[0]` is 0 and the last entry is 1.
    pub cdf: Vec<f64>,
    /// False when the pool has no featured item: the plan is then about any 5★. That is so on the Standard, Stellar,
    /// Chronicled, Departure, Bangboo, Rescreening and Reverberation pools.
    pub featured: bool,
}

/// A 5★ that a refresh found.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Highlight {
    pub item_id: String,
    pub name: String,
    pub kind: Kind,
    pub rank: u8,
    pub time: String,
    pub pool: Option<Pool>,
    pub pity: Option<u32>,
    /// It took at least `pity` pulls, as in `FiveStar`.
    pub at_least: bool,
    pub outcome: Option<Outcome>,
}

fn small(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

impl Analysis {
    fn five(&self, star: Star) -> FiveStar {
        let (item, pull) = (self.item_of(star), &self.pulls[star.pull]);
        FiveStar {
            item_id: item.item_id.clone(),
            name: item.name.clone(),
            pity: star.pity,
            at_least: !star.whole,
            time: pull.time.clone(),
            outcome: pull.outcome,
        }
    }

    fn four(&self, star: Star) -> FourStar {
        let item = self.item_of(star);
        FourStar {
            item_id: item.item_id.clone(),
            name: item.name.clone(),
            pity: star.pity,
            at_least: !star.whole,
            time: self.pulls[star.pull].time.clone(),
            is_character: item.kind == Kind::Character,
        }
    }

    /// The counters at `now` (UTC); see [`Analysis::counters`].
    pub fn pity(&self, now: i64) -> Vec<PoolPity> {
        let pity_of = |(run, odds): (&PoolRun, &PoolOdds)| {
            let (avg_five_pity, avg_five_runs) = run.average_five(odds);
            PoolPity {
                pool: run.pool,
                label: run.label.clone(),
                pity: run.pity,
                at_least: run.at_least,
                hard_pity: odds.hard,
                soft_pity: odds.soft,
                four_pity: run.four_pity,
                four_at_least: run.four_at_least,
                current_fours: run.current_fours.clone(),
                rates: odds.rates.clone(),
                guaranteed: run.guaranteed,
                featured_odds: odds.featured,
                total: run.total,
                five_stars: small(run.fives.len()),
                four_stars: small(run.fours.len()),
                avg_five_pity,
                avg_five_runs,
                avg_four_pity: run.average_four(),
                incomplete: run.incomplete,
                complete_to: run.complete_to().map(clock::format),
                gaps: run.gaps.iter().map(Gap::from).collect(),
                recent_fives: newest(&run.fives, RECENT_FIVES)
                    .map(|s| self.five(s))
                    .collect(),
                recent_fours: newest(&run.fours, RECENT_FOURS)
                    .map(|s| self.four(s))
                    .collect(),
            }
        };
        self.counters(now).map(pity_of).collect()
    }

    /// Every 5★ or 4★ of one pool, oldest first.
    pub fn stars(&self, pool: Pool, rank: u8) -> Result<PoolStars, AppError> {
        let run = self.run(pool);
        let mut stars = PoolStars::default();
        match rank {
            5 => {
                stars.fives =
                    run.map_or_default(|r| r.fives.iter().map(|s| self.five(*s)).collect());
            }
            4 => {
                stars.fours =
                    run.map_or_default(|r| r.fours.iter().map(|s| self.four(*s)).collect());
            }
            _ => return Err(AppError::Message("Choose the 4★ or the 5★ pulls.".into())),
        }
        Ok(stars)
    }

    pub fn history(&self) -> HistoryTable {
        let count = self.pulls.len();
        let mut table = HistoryTable {
            id: Vec::with_capacity(count),
            time: Vec::with_capacity(count),
            item: Vec::with_capacity(count),
            banner: Vec::with_capacity(count),
            pity: Vec::with_capacity(count),
            outcome: Vec::with_capacity(count),
            ..HistoryTable::default()
        };
        let mut items: Vec<Option<u32>> = vec![None; self.items.len()];
        let mut banners: HashMap<(&str, Option<usize>), u32> = HashMap::new();
        for pull in self.pulls.iter().rev() {
            table.id.push(pull.id.clone());
            table.time.push(pull.time.clone());
            table.item.push(*items[pull.item].get_or_insert_with(|| {
                let item = &self.items[pull.item];
                table.items.push(HistoryItem {
                    item_id: item.item_id.clone(),
                    name: item.name.clone(),
                    kind: item.kind,
                    rank: item.rank,
                    rank_is_known: item.rank_is_known,
                });
                small(table.items.len() - 1)
            }));
            // Two wish types of one pool (Genshin's two character banners) read the same, so they share an entry.
            let spec = self.game.pool_of(&pull.wish_type);
            let label = spec.map_or(pull.wish_type.as_str(), |spec| spec.short);
            table
                .banner
                .push(*banners.entry((label, pull.banner)).or_insert_with(|| {
                    table.banners.push(HistoryBanner {
                        pool: pull.pool,
                        pool_label: label.to_owned(),
                        name: pull.banner.map(|at| {
                            let banner = &self.banners[at];
                            if banner.featured.is_empty() {
                                banner.name.clone()
                            } else {
                                format!("{} ({})", banner.name, banner.featured.join(", "))
                            }
                        }),
                    });
                    small(table.banners.len() - 1)
                }));
            if pull.at_least {
                table.pity_at_least.push(small(table.pity.len()));
            }
            if pull.maybe_twice {
                table.maybe_twice.push(small(table.pity.len()));
            }
            table.pity.push(pull.pity);
            table.outcome.push(pull.outcome);
        }
        table.holes = self.holes();
        let starts_late = |run: &&PoolRun| run.beginning == Beginning::Unknown && run.total > 0;
        let late = self.pools.iter().filter(starts_late);
        table.starts_late = late.map(|run| run.pool).collect();
        table
    }

    /// Where pulls are missing for certain, newest first.
    fn holes(&self) -> Vec<HistoryHole> {
        let of_pool = |run: &PoolRun| {
            let (pool, spec) = (run.pool, self.game.spec(run.pool));
            let label = spec.map_or(pool.as_str(), |spec| spec.short);
            let hole = move |missing: &MissingPulls| {
                let place = clock::format(missing.place);
                let older = self.pulls.partition_point(|pull| pull.time < place);
                HistoryHole {
                    pool,
                    pool_label: label.to_owned(),
                    from: missing.from.map(clock::format),
                    to: missing.to.map(clock::format),
                    before: small(self.pulls.len() - older),
                    rests_on_an_answer: missing.rests_on_an_answer,
                }
            };
            run.missing.iter().map(hole).collect::<Vec<_>>()
        };
        let mut holes: Vec<HistoryHole> = self.pools.iter().flat_map(of_pool).collect();
        holes.sort_by_key(|hole| hole.before);
        holes
    }

    /// `now` (UTC) decides which pools are listed; see [`Analysis::pools_at`].
    pub fn insights(&self, now: i64) -> Insights {
        let pulls: Vec<_> = self.pulls.iter().filter(|p| !p.maybe_twice).collect();
        let mut insights = Insights {
            total: small(pulls.len()),
            first: pulls.first().map(|p| p.time.clone()),
            last: pulls.last().map(|p| p.time.clone()),
            pools: self
                .pools_at(now)
                .map(|(run, odds)| self.pool_insight(run, odds))
                .collect(),
            ..Insights::default()
        };
        let mut owned: HashMap<&ShownItemKey, OwnedItem> = HashMap::new();
        let keys: Vec<ShownItemKey> = self.items.iter().map(ShownItemKey::of).collect();
        let mut day: Option<BusiestDay> = None;
        for pull in pulls {
            let (month, today) = (
                pull.time.get(..7).unwrap_or_default(),
                pull.time.get(..10).unwrap_or_default(),
            );
            match &mut day {
                Some(day) if day.day == today => day.pulls += 1,
                _ => {
                    keep_busier(&mut insights.busiest_day, day.take());
                    day = Some(BusiestDay {
                        day: today.to_owned(),
                        pulls: 1,
                    });
                }
            }
            extend_months(&mut insights.months, month);
            let Some(counted) = insights.months.last_mut() else {
                continue;
            };
            counted.pulls += 1;
            let item = &self.items[pull.item];
            match item.rank {
                5 => {
                    counted.five_stars += 1;
                    insights.five_stars += 1;
                }
                4 => {
                    counted.four_stars += 1;
                    insights.four_stars += 1;
                }
                _ => continue,
            }
            owned
                .entry(&keys[pull.item])
                .and_modify(|have| {
                    have.count += 1;
                    have.last.clone_from(&pull.time);
                })
                .or_insert_with(|| OwnedItem {
                    item_id: item.item_id.clone(),
                    name: item.name.clone(),
                    kind: item.kind,
                    rank: item.rank,
                    count: 1,
                    first: pull.time.clone(),
                    last: pull.time.clone(),
                });
        }
        keep_busier(&mut insights.busiest_day, day);
        insights.collection = owned.into_values().collect();
        insights.collection.sort_by(|a, b| {
            (b.rank, b.count)
                .cmp(&(a.rank, a.count))
                .then_with(|| a.name.cmp(&b.name))
                .then_with(|| a.item_id.cmp(&b.item_id))
        });
        insights
    }

    fn pool_insight(&self, run: &PoolRun, odds: &PoolOdds) -> PoolInsight {
        let mut histogram = vec![0; odds.hard as usize];
        for star in run.fives.iter().filter(|s| s.whole) {
            if let Some(bar) = histogram.get_mut(star.pity as usize - 1) {
                *bar += 1;
            }
        }
        let whole = || run.fives.iter().filter(|s| s.whole);
        let measured = run.longest_whole();
        let (avg_five_pity, avg_five_runs) = run.average_five(odds);
        PoolInsight {
            pool: run.pool,
            label: run.label.clone(),
            total: run.total,
            five_stars: small(run.fives.len()),
            hard_pity: odds.hard,
            soft_pity: odds.soft,
            rates: odds.rates.clone(),
            histogram,
            avg_five_pity,
            avg_five_runs,
            expected_pity: odds.average_run(),
            luck: (measured.pulls >= LUCK_FROM)
                .then(|| odds::luck(&odds.rates, measured.pulls, measured.fives)),
            featured: self.featured_record(run, odds),
            // Of equals, the first one that happened.
            earliest: whole().min_by_key(|s| s.pity).map(|s| self.five(*s)),
            latest: whole().rev().max_by_key(|s| s.pity).map(|s| self.five(*s)),
        }
    }

    fn featured_record(&self, run: &PoolRun, odds: &PoolOdds) -> Option<FeaturedRecord> {
        let now = odds.featured?;
        let (mut chances, mut tosses, mut left_out) = (0.0, 0u32, 0);
        let mut record = Vec::new();
        let mut streak: Option<Streak> = None;
        for star in &run.fives {
            if !star.was_open {
                // Others may be missing before it.
                streak = None;
            }
            let Some(outcome) = star.outcome else {
                streak = None;
                continue;
            };
            let kind = match outcome {
                Outcome::Win => Some(StreakKind::Win),
                Outcome::Loss => Some(StreakKind::Loss),
                Outcome::Guaranteed => None, // nothing was left to chance
            };
            if let Some(kind) = kind {
                let before = streak.filter(|streak| streak.kind == kind);
                let length = before.map_or(0, |streak| streak.length) + 1;
                streak = Some(Streak { kind, length });
            }
            if !star.was_open {
                left_out += 1;
                continue;
            }
            record.push(outcome);
            if kind.is_some() {
                let at = clock::parse(&self.pulls[star.pull].time);
                chances += odds.featured_at(at, self.timezone).unwrap_or(now);
                tosses += 1;
            }
        }
        let count = |outcome| small(record.iter().filter(|o| **o == outcome).count());
        Some(FeaturedRecord {
            // Genshin's chance went up in 2024, so a record from both sides of it is measured against its own average.
            odds: if tosses == 0 {
                now
            } else {
                (chances / f64::from(tosses) * 10.0).round() / 10.0
            },
            wins: count(Outcome::Win),
            losses: count(Outcome::Loss),
            guaranteed: count(Outcome::Guaranteed),
            left_out,
            streak,
            record,
        })
    }

    /// The exact chance of having some copies within so many pulls, from where the account's counter stands.
    pub fn plan(&self, pool: Pool, copies: u32) -> Result<PullPlan, AppError> {
        let problem = |text: &str| Err(AppError::Message(text.into()));
        let Some(run) = self.run(pool) else {
            return problem("This game does not have that wish. Choose another one.");
        };
        let Some(odds) = &run.odds else {
            return problem(
                "There is nothing to plan for this wish: no pull of it is certain to be a 5★. Choose another one.",
            );
        };
        let ends = pool == Pool::Beginner;
        if ends && run.is_over() {
            return problem(
                "There is nothing left to plan here: this warp makes one 5★ certain, and only within its first pulls. Choose another warp.",
            );
        }
        let most_copies = if ends { 1 } else { MOST_COPIES };
        if copies == 0 || copies > most_copies {
            return Err(AppError::Message(if ends {
                "This warp makes only one 5★ certain. Choose 1 copy.".into()
            } else {
                format!("Choose between 1 and {MOST_COPIES} copies.")
            }));
        }
        Ok(PullPlan {
            pool,
            copies,
            most_copies,
            pity: run.pity,
            at_least: run.at_least,
            incomplete: run.is_broken(),
            guaranteed: run.guaranteed,
            cdf: odds::plan(odds, copies, run.pity, run.guaranteed == Some(true)),
            featured: run.has_featured(),
        })
    }

    /// The 5★ among some pulls, oldest first.
    pub fn highlights(&self, ids: &std::collections::HashSet<&str>) -> Vec<Highlight> {
        self.pulls
            .iter()
            .filter(|p| {
                self.items[p.item].rank == 5 && !p.maybe_twice && ids.contains(p.id.as_str())
            })
            .map(|pull| {
                let item = &self.items[pull.item];
                Highlight {
                    item_id: item.item_id.clone(),
                    name: item.name.clone(),
                    kind: item.kind,
                    rank: item.rank,
                    time: pull.time.clone(),
                    pool: pull.pool,
                    pity: pull.pity,
                    at_least: pull.at_least,
                    outcome: pull.outcome,
                }
            })
            .collect()
    }
}

/// What makes two pulls copies of one item: its id, or its name when the catalog does not know it.
#[derive(PartialEq, Eq, Hash)]
struct ShownItemKey(String, u8);

impl ShownItemKey {
    fn of(item: &ShownItem) -> Self {
        let name = if item.item_id.is_empty() {
            format!("?{}", item.name)
        } else {
            item.item_id.clone()
        };
        Self(name, item.rank)
    }
}

fn newest(stars: &[Star], most: usize) -> impl Iterator<Item = Star> {
    stars.iter().rev().take(most).copied()
}

/// The first of the days with the most pulls stays.
fn keep_busier(best: &mut Option<BusiestDay>, day: Option<BusiestDay>) {
    if let Some(day) = day
        && best.as_ref().is_none_or(|best| day.pulls > best.pulls)
    {
        *best = Some(day);
    }
}

/// Adds the months up to `month`, empty ones included. A month that cannot be read is added as it is.
fn extend_months(months: &mut Vec<MonthCount>, month: &str) {
    let number = |month: &str| -> Option<u32> {
        let (year, month) = month.split_once('-')?;
        let (year, month): (u32, u32) = (year.parse().ok()?, month.parse().ok()?);
        (1..=12).contains(&month).then(|| year * 12 + month - 1)
    };
    let last = months.last().map(|m| m.month.as_str());
    if last == Some(month) {
        return;
    }
    let new = match (last.and_then(number), number(month)) {
        // Not more than the games have existed for: a record with a wrong year must not fill the chart.
        (Some(from), Some(to)) if from < to && to - from <= 240 => (from + 1..=to)
            .map(|n| format!("{:04}-{:02}", n / 12, n % 12 + 1))
            .collect(),
        _ => vec![month.to_owned()],
    };
    months.extend(new.into_iter().map(|month| MonthCount {
        month,
        pulls: 0,
        five_stars: 0,
        four_stars: 0,
    }));
}

#[cfg(test)]
mod tests;
