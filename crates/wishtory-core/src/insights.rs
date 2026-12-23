//! What the interface is sent about an account: plain views of an [`Analysis`], shaped by the contract in
//! `src/lib/backend/types.gen.ts`.

use crate::{
    analysis::{Analysis, Outcome, PoolRun, ShownItem, Star, average},
    clock,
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
    pub time: String,
    /// null when the pool has no featured item, or when the history cannot tell a win from a guaranteed one.
    pub outcome: Option<Outcome>,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct FourStar {
    pub item_id: String,
    pub name: String,
    pub pity: u32,
    pub time: String,
    pub is_character: bool,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct PoolPity {
    pub pool: Pool,
    pub label: String,
    /// Pulls since the last 5★.
    pub pity: u32,
    pub hard_pity: u32,
    pub soft_pity: Option<u32>,
    /// Pulls since the last 4★. A 5★ does not reset it.
    pub four_pity: u32,
    /// Positions (1-based) in the current run of `pity` pulls that gave a 4★.
    pub current_fours: Vec<u32>,
    /// Chance of a 5★ on pull 1, 2, … `hard_pity` of a run. Length is `hard_pity` and the last entry is 1.
    pub rates: Vec<f64>,
    pub guaranteed: Option<bool>,
    /// Chance in percent that the next 5★ is the featured one when nothing is guaranteed; null for pools without one.
    pub featured_odds: Option<f64>,
    pub total: u32,
    pub five_stars: u32,
    pub four_stars: u32,
    /// Average over the runs that are saved from their first pull to their last; null when there is none.
    pub avg_five_pity: Option<f64>,
    pub avg_four_pity: Option<f64>,
    /// Pulls are missing from the saved history of this pool, so counts across the gap are left out of averages.
    pub incomplete: bool,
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
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct HistoryBanner {
    pub pool: Option<Pool>,
    pub pool_label: String,
    pub name: Option<String>,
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
    pub outcome: Vec<Option<Outcome>>,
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
    #[cfg_attr(test, ts(inline))]
    pub streak: Option<Streak>,
    /// Every decided 5★, oldest first.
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
    pub avg_five_pity: Option<f64>,
    /// Average pulls per 5★ by the published rates.
    pub expected_pity: f64,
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
    pub pools: Vec<PoolInsight>,
    /// Every month from the first pull to the last, empty months included.
    pub months: Vec<MonthCount>,
    /// Every 4★ and 5★ in the saved history, best rank first, then most copies.
    pub collection: Vec<OwnedItem>,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct PullPlan {
    pub pool: Pool,
    pub copies: u32,
    /// Where the plan starts from: the account's own counter.
    pub pity: u32,
    pub guaranteed: bool,
    /// `cdf[n]` is the chance (0 to 1) of having all copies within n pulls; `cdf[0]` is 0 and the last entry is 1.
    pub cdf: Vec<f64>,
    /// False when the pool has no featured item: the plan is then about any 5★.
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
            time: self.pulls[star.pull].time.clone(),
            is_character: item.kind == Kind::Character,
        }
    }

    /// The counters of the pools at `now` (UTC); see [`Analysis::counters`].
    pub fn pity(&self, now: i64) -> Vec<PoolPity> {
        self.counters(now)
            .map(|(run, odds)| PoolPity {
                pool: run.pool,
                label: run.label.clone(),
                pity: run.pity,
                hard_pity: odds.hard,
                soft_pity: odds.soft,
                four_pity: run.four_pity,
                current_fours: run.current_fours.clone(),
                rates: odds.rates.clone(),
                guaranteed: run.guaranteed,
                featured_odds: odds.featured,
                total: run.total,
                five_stars: small(run.fives.len()),
                four_stars: small(run.fours.len()),
                avg_five_pity: average(&run.fives),
                avg_four_pity: average(&run.fours),
                incomplete: run.incomplete,
                recent_fives: newest(&run.fives, RECENT_FIVES)
                    .map(|s| self.five(s))
                    .collect(),
                recent_fours: newest(&run.fours, RECENT_FOURS)
                    .map(|s| self.four(s))
                    .collect(),
            })
            .collect()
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
            table.pity.push(pull.pity);
            table.outcome.push(pull.outcome);
        }
        table
    }

    /// `now` (UTC) decides which pools are listed; see [`Analysis::counters`].
    pub fn insights(&self, now: i64) -> Insights {
        let mut insights = Insights {
            total: small(self.pulls.len()),
            first: self.pulls.first().map(|p| p.time.clone()),
            last: self.pulls.last().map(|p| p.time.clone()),
            pools: self
                .counters(now)
                .map(|(run, odds)| self.pool_insight(run, odds))
                .collect(),
            ..Insights::default()
        };
        let mut owned: HashMap<&ShownItemKey, OwnedItem> = HashMap::new();
        let keys: Vec<ShownItemKey> = self.items.iter().map(ShownItemKey::of).collect();
        let mut day: Option<BusiestDay> = None;
        for pull in &self.pulls {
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
        let fives = small(run.fives.len());
        PoolInsight {
            pool: run.pool,
            label: run.label.clone(),
            total: run.total,
            five_stars: fives,
            hard_pity: odds.hard,
            soft_pity: odds.soft,
            rates: odds.rates.clone(),
            histogram,
            avg_five_pity: average(&run.fives),
            expected_pity: odds.average_run(),
            luck: (run.total >= LUCK_FROM && !run.incomplete)
                .then(|| odds::luck(&odds.rates, run.total, fives)),
            featured: self.featured_record(run, odds),
            // Of equals, the first one that happened.
            earliest: whole().min_by_key(|s| s.pity).map(|s| self.five(*s)),
            latest: whole().rev().max_by_key(|s| s.pity).map(|s| self.five(*s)),
        }
    }

    fn featured_record(&self, run: &PoolRun, odds: &PoolOdds) -> Option<FeaturedRecord> {
        let now = odds.featured?;
        let (mut chances, mut tosses) = (0.0, 0u32);
        let mut record = Vec::new();
        let mut streak: Option<Streak> = None;
        for star in &run.fives {
            let pull = &self.pulls[star.pull];
            let Some(outcome) = pull.outcome else {
                continue;
            };
            record.push(outcome);
            let kind = match outcome {
                Outcome::Win => StreakKind::Win,
                Outcome::Loss => StreakKind::Loss,
                Outcome::Guaranteed => continue, // nothing was left to chance
            };
            chances += odds
                .featured_at(clock::parse(&pull.time), self.timezone)
                .unwrap_or(now);
            tosses += 1;
            streak = Some(match streak {
                Some(streak) if streak.kind == kind => Streak {
                    kind,
                    length: streak.length + 1,
                },
                _ => Streak { kind, length: 1 },
            });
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
            streak,
            record,
        })
    }

    /// The exact chance of having some copies within so many pulls, from where the account's counter stands.
    pub fn plan(&self, pool: Pool, copies: u32) -> Result<PullPlan, AppError> {
        if !(1..=MOST_COPIES).contains(&copies) {
            return Err(AppError::Message(format!(
                "Choose between 1 and {MOST_COPIES} copies."
            )));
        }
        let run = self.run(pool);
        let odds = run.and_then(|r| r.odds.as_ref()).ok_or_else(|| {
            AppError::Message(
                "There is nothing to plan for this wish: no pull of it is certain to be a 5★. Choose another one.".into(),
            )
        })?;
        // A counter past the guarantee comes from a gap in the history; the next pull is then as good as certain.
        let pity = run.map_or(0, |r| r.pity).min(odds.hard - 1);
        let guaranteed = run.and_then(|r| r.guaranteed).unwrap_or(false);
        Ok(PullPlan {
            pool,
            copies,
            pity,
            guaranteed,
            cdf: odds::plan(odds, copies, pity, guaranteed),
            featured: odds.featured.is_some(),
        })
    }

    /// The 5★ among some pulls, oldest first.
    pub fn highlights(&self, ids: &std::collections::HashSet<&str>) -> Vec<Highlight> {
        self.pulls
            .iter()
            .filter(|p| self.items[p.item].rank == 5 && ids.contains(p.id.as_str()))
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
