//! One pass over the saved pulls of an account that everything else is read from: pity counters, results, banners.
//!
//! What a history can and cannot tell:
//!
//! * The first run of a pool may have begun before the first saved pull (the games only keep a year), so its length is
//!   "at least this many", unless the history reaches back to the account's first days and has everything since. The
//!   Beginners' Wish and the Departure Warp say so when their pulls are the oldest there are and none of them is
//!   missing: they are cheaper than any other and gone after a few ten-pulls, so they are made first. With one missing,
//!   it can have been made years before the others.
//! * Pulls are missing where one download or file ends before the next begins, and where a run is longer than the
//!   guarantee allows. The counters start again at such a place, because a 5★ may be among the missing pulls: from
//!   there they count what is proven, and the run that crosses it is "at least this many" too. The pool is marked
//!   incomplete, and whether the next 5★ is guaranteed is unknown until a later 5★ settles it.
//! * Whether there were pulls between two sources, or before the oldest one, only the person knows. When they say that none
//!   is missing there, that counts as if a source had said so, as long as no wish has more pulls in a row without a star
//!   than the games allow with it; see `gaps.rs`.
//! * A wish makes one pull or ten. So a second with two to nine pulls shows that others are missing, unless the game
//!   itself has told all of it, and nobody knows where among them they were: the counters start again at each. More than
//!   ten rows hold copies, and ten of them count.
//! * Two sources can have a ten-pull in different orders. Then the place of a 5★ or a 4★ in it is unknown, but not that
//!   there were ten: a run that goes on through all of them is ten longer, and one that ends in it is at least one.
//! * A pull that may be another one of its second once more is in no number.
//! * A hole can show long after it: at the ninetieth pull without a 5★, at the thirteenth without a 4★, or at a lost 5★
//!   when the one before it was lost as well. It may then be anywhere since the last of these, so what came in between is
//!   no longer certain either.
//! * So there are two kinds of places where a counter begins again because of missing pulls. Where only the person can know
//!   whether some are missing, the app asks. Where something shows it, it says so, with the time the hole can be in; see
//!   [`MissingPulls`].
//! * A pull of which nobody knows the rarity can have been a 5★ or a 4★, so the counters start again behind it. Nothing is
//!   missing there.
//! * A featured 5★ is a won 50/50 or a guaranteed one. Which of the two is known only when the 5★ before it is. One
//!   that is not featured has lost in any case, but it says nothing about luck when a won one would not have been known.
//! * A 5★ that the catalog does not know, or that does not belong on its banner, has no result, and leaves open
//!   whether the next one is guaranteed. So has one of a Zenless channel that can be from the rerun channel beside it,
//!   because only the game's own list tells the two apart.

use crate::{
    banners::{BannerIndex, Judge, Moment, Verdict, Window},
    catalog::{BannerEntry, BannerSet},
    clock,
    db::{BEGINNING, Between, SavedAccount, SavedPull, Source, Stamp, Stretch, TEN},
    identity::{Item, Names, rank_among, ranks_of},
    models::{Game, Kind, Pool, PoolSpec},
    odds::PoolOdds,
    rules::RuleSet,
};
use gaps::Counted;
pub use gaps::{Gap, MissingPulls};
use parts::Parts;
use serde::Serialize;
use std::collections::HashMap;

mod gaps;
mod parts;

/// A 4★ is certain within 10 pulls, and a 5★ on that pull pushes it back. Longer than this, pulls are missing.
const LONGEST_FOUR_RUN: u32 = 12;
/// A 4★ or better is certain in every ten pulls, so this many 3★ can follow each other.
const MOST_THREES: u32 = 9;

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
    /// 3 as long as nobody knows it.
    pub rank: u8,
    pub rank_is_known: bool,
}

impl ShownItem {
    fn known_rank(&self) -> Option<u8> {
        self.rank_is_known.then_some(self.rank)
    }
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
    /// It may be another pull of the same item in its second once more, so it is in no number.
    pub maybe_twice: bool,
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
    pub outcome: Option<Outcome>,
    /// It was known before it whether it was owed, so it could show either result.
    pub was_open: bool,
}

impl Star {
    /// Pulls may be missing before it. Lost is lost all the same.
    fn doubt(&mut self) {
        self.whole = false;
        self.was_open = false;
        self.outcome = self.outcome.filter(|outcome| *outcome == Outcome::Loss);
    }
}

/// A part of a history that begins with an empty counter and in which no pull is missing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Whole {
    pub pulls: u32,
    pub fives: u32,
}

/// Saved pulls that the games never give like this one after the other. So some are missing among them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hole {
    /// Positions of the first and the last of them in [`Analysis::pulls`].
    pub from: usize,
    pub pull: usize,
    pub proof: Proof,
}

/// What shows that pulls are missing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Proof {
    /// So many in a row, and none of them has so many stars.
    TooLong { count: u32, rank: u8 },
    /// The first and the last are 5★ that were lost, and there is none between them. After a lost one the next one is the
    /// featured one.
    LostTwice,
}

/// What the saved pulls of a second say about how many were made in it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Second {
    /// One pull, ten, or as many as the game says there were.
    #[default]
    Whole,
    /// A part of a ten-pull. The others are missing, and nobody knows before which of these.
    HasAHole,
    /// Others can be missing: these are a part of a ten-pull, or some are copies. Or copies are there for certain, and a 5★
    /// can be one of them.
    CanHaveAHole,
    /// Ten pulls, but not in which order.
    Shuffled(Shuffled),
    /// The same, and nobody knows how rare one of them is.
    Unclear,
}

/// A row of a ten-pull in an unknown order. More than ten rows hold copies, and it is unknown which they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Shuffled {
    is_first: bool,
    /// Not beyond the tenth.
    counts: bool,
    /// How many of them there are among the ten.
    fives: usize,
    fours: usize,
    /// All of its 5★ were lost for certain, so the first one was, whichever that is.
    is_lost: bool,
}

impl Second {
    /// For every pull the second it is in.
    fn of_each(
        pulls: &[SavedPull],
        pools: &[Option<Pool>],
        ranks: &[Option<u8>],
        verdicts: &[Verdict],
    ) -> Vec<Self> {
        #[derive(Default)]
        struct Rows {
            count: usize,
            seen: usize,
            fives: usize,
            fours: usize,
            lost: usize,
            is_complete: bool,
            is_shuffled: bool,
            of_unknown_rarity: usize,
            /// Not in `count`.
            doubtful: usize,
        }
        let mut seconds: HashMap<(&str, Pool), Rows> = HashMap::new();
        for (at, pull) in pulls.iter().enumerate() {
            let Some(pool) = pools[at] else {
                continue;
            };
            let rows = seconds.entry((&pull.time, pool)).or_default();
            if pull.maybe_twice {
                rows.doubtful += 1;
                continue;
            }
            rows.count += 1;
            rows.is_complete |= pull.source == Source::CompleteList;
            rows.is_shuffled |= !pull.is_in_place;
            rows.of_unknown_rarity += usize::from(ranks[at].is_none());
            rows.fives += usize::from(ranks[at] == Some(5));
            rows.fours += usize::from(ranks[at] == Some(4));
            rows.lost += usize::from(verdicts[at] == Verdict::Lost);
        }
        let mut of_each = Vec::with_capacity(pulls.len());
        for (pull, pool) in pulls.iter().zip(pools) {
            let second = pool.filter(|_| !pull.maybe_twice);
            let second = second.map(|pool| (pull.time.as_str(), pool));
            let Some(rows) = second.and_then(|second| seconds.get_mut(&second)) else {
                of_each.push(Self::Whole);
                continue;
            };
            rows.seen += 1;
            of_each.push(match rows.count {
                _ if rows.is_complete => Self::Whole,
                count @ 2..TEN if count + rows.doubtful < TEN => Self::HasAHole,
                2..TEN => Self::CanHaveAHole,
                // Listed twice, or two pulls of a ten-pull.
                1 if rows.doubtful > 0 => Self::CanHaveAHole,
                count if count > TEN && rows.fives > 1 => Self::CanHaveAHole,
                count if count > TEN || (count == TEN && rows.is_shuffled) => {
                    if rows.of_unknown_rarity > 0 {
                        of_each.push(Self::Unclear);
                        continue;
                    }
                    Self::Shuffled(Shuffled {
                        is_first: rows.seen == 1,
                        counts: rows.seen <= TEN,
                        fives: rows.fives,
                        fours: rows.fours,
                        is_lost: rows.fives > 0 && rows.lost == rows.fives,
                    })
                }
                _ => Self::Whole,
            });
        }
        of_each
    }

    /// Whether the counters begin again at each of its pulls and behind them.
    fn breaks_the_run(self) -> bool {
        matches!(self, Self::HasAHole | Self::CanHaveAHole)
    }
}

/// A saved pull as the counters take it.
#[derive(Debug, Clone, Copy)]
struct Step {
    /// Position in [`Analysis::pulls`].
    pull: usize,
    at: Option<i64>,
    /// `None` when nobody knows how rare it is.
    rank: Option<u8>,
    second: Second,
    /// Only says something of a 5★.
    verdict: Verdict,
}

/// Whether the counters go on behind a pull.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LastPull {
    OfKnownRarity,
    /// It can have been a 5★ or a 4★, or one was near it, and nobody knows.
    CanBeAStar,
}

/// The beginning of the account, when its oldest saved pull is its first.
#[derive(Clone, Copy)]
struct Start(Option<i64>);

impl Start {
    /// `pulls` are oldest first, with the pool and the time of each. Copies in a second prove nothing, so ten count.
    fn new(game: Game, pulls: &[SavedPull], pools: &[Option<Pool>], times: &[Option<i64>]) -> Self {
        let of_beginners = |pool: &Option<Pool>| *pool == Some(Pool::Beginner);
        if !pools.first().is_some_and(of_beginners) {
            return Self(None);
        }
        let mut seconds: HashMap<&str, usize> = HashMap::new();
        for (pull, pool) in pulls.iter().zip(pools) {
            if of_beginners(pool) && !pull.maybe_twice {
                *seconds.entry(&pull.time).or_default() += 1;
            }
        }
        let saved: usize = seconds.into_values().map(|count| count.min(TEN)).sum();
        let has_all = game.pulls_for_beginners().is_some_and(|all| saved >= all);
        Self(times[0].filter(|_| has_all))
    }

    /// Whether the account is known to begin at this moment or later. The person can have said that nothing was before the
    /// first source, and then everything is.
    fn is_not_before(self, moment: i64) -> bool {
        moment == BEGINNING || self.0.is_some_and(|start| moment <= start)
    }

    /// Whether nothing of a pool can be missing from the beginning up to a moment, or up to the last look at it.
    fn is_followed_to(self, moment: Option<i64>, of_pool: &[Stretch]) -> bool {
        of_pool.first().is_some_and(|stretch| {
            self.is_not_before(stretch.from)
                && moment.map_or(of_pool.len() == 1, |at| at <= stretch.to)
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

/// Whether the first saved pull of a pool is known to be the first one made in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Beginning {
    Saved,
    Unknown,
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
    /// What the last 5★ was.
    last_five: Verdict,
    /// Pulls are missing between saved ones, or after the last.
    pub incomplete: bool,
    /// The counters may be higher: the run began before the first saved pull, or pulls of it are missing.
    pub at_least: bool,
    pub four_at_least: bool,
    pub beginning: Beginning,
    /// Which saved pulls cannot have followed each other, oldest first.
    pub holes: Vec<Hole>,
    /// Every place where pulls are missing for certain, whatever shows it, oldest first. Nobody is asked about these.
    pub missing: Vec<MissingPulls>,
    /// Where nobody but the person knows whether some are missing, and where they have said that none is. Oldest first.
    pub gaps: Vec<Gap>,
    /// What averages and luck are measured on.
    five_parts: Parts,
    four_parts: Parts,
    /// The first of `fives` since the last 4★, and of `fours` since the last 5★: a hole that shows later can be before
    /// it.
    fives_in_doubt: usize,
    fours_in_doubt: usize,
    threes_in_a_row: u32,
    /// Positions of the first pulls that `pity`, `four_pity` and `threes_in_a_row` count.
    since: [usize; 3],
    covered: Covered,
    last: LastPull,
    /// The second of the last pull.
    second: Second,
    /// The counters before that second, while the order in it is unknown.
    before: (u32, u32),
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
    fn new(spec: &PoolSpec, game: Game, rules: &RuleSet, index: &BannerIndex<'_>) -> Self {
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
            last_five: Verdict::Unknown,
            incomplete: false,
            at_least: true,
            four_at_least: true,
            beginning: Beginning::Unknown,
            holes: Vec::new(),
            missing: Vec::new(),
            gaps: Vec::new(),
            five_parts: Parts::default(),
            four_parts: Parts::default(),
            fives_in_doubt: 0,
            fours_in_doubt: 0,
            threes_in_a_row: 0,
            since: [0; 3],
            covered: Covered {
                stretches: Vec::new(),
                current: 0,
                holds_the_last: false,
            },
            last: LastPull::OfKnownRarity,
            second: Second::Whole,
            before: (0, 0),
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

    /// The end of the last stretch without a gap.
    pub fn complete_to(&self) -> Option<i64> {
        self.covered.stretches.last().map(|stretch| stretch.to)
    }

    /// Star Rail's Departure Warp ends after its 50 pulls, and only one 5★ of it is certain.
    pub fn is_over(&self) -> bool {
        let last = self.odds.as_ref().map(|odds| odds.hard);
        self.pool == Pool::Beginner
            && (!self.fives.is_empty() || last.is_some_and(|last| self.total >= last))
    }

    /// The longest part that luck can be measured on.
    pub fn longest_whole(&self) -> Whole {
        let part = self.five_parts.longest();
        Whole {
            pulls: part.whole_pulls(),
            fives: part.stars,
        }
    }

    /// How many pulls a 5★ takes on average, and how many whole runs say so.
    pub fn average_five(&self, odds: &PoolOdds) -> (Option<f64>, u32) {
        (self.five_parts.average(&odds.rates), self.five_parts.runs())
    }

    /// The same for a 4★, which the published rules give no chances for.
    pub fn average_four(&self) -> Option<f64> {
        self.four_parts.average_from(f64::from(MOST_THREES) + 1.0)
    }

    /// Goes through all pulls of the pool, oldest first. In the times of `stretches` none is missing.
    fn over(mut self, stretches: Vec<Stretch>, steps: &[Step], start: Start) -> Self {
        self.covered.stretches = stretches;
        for step in steps {
            self.count(step, start);
            match step.rank {
                Some(5) => self.five(step.pull, step.verdict),
                Some(4) => self.four(step.pull),
                _ => {}
            }
        }
        self.finish(start);
        self
    }

    /// Before the first pull, or for a pool without any (`first` is `None`).
    fn begin(&mut self, first: Option<i64>, start: Start) {
        if start.is_followed_to(first, &self.covered.stretches) {
            self.beginning = Beginning::Saved;
            self.at_least = false;
            self.four_at_least = false;
            self.five_parts.begin();
            self.four_parts.begin();
            self.guaranteed = self.has_featured().then_some(false);
        }
    }

    /// Pulls may be missing here, and a 5★ or a 4★ may be among them.
    fn break_off(&mut self) {
        self.start_again();
        self.incomplete = true;
    }

    /// There may have been a 5★ or a 4★ here. From now on the counters say what is proven.
    fn start_again(&mut self) {
        self.five_parts.end();
        self.four_parts.end();
        self.fives_in_doubt = self.fives.len();
        self.fours_in_doubt = self.fours.len();
        self.threes_in_a_row = 0;
        self.pity = 0;
        self.four_pity = 0;
        self.current_fours.clear();
        self.guaranteed = None;
        self.at_least = true;
        self.four_at_least = true;
    }

    /// Looks whether the saved pulls can be all there were when one more comes, which can end a run or not, and with a 5★
    /// that was lost for certain or not. If they cannot, the hole is somewhere since the last star of the counter that
    /// shows it. The one that shows the nearest comes first: it explains what the others show as well.
    fn find_a_hole(&mut self, pull: usize, any_star: bool, ends_a_run: bool, is_lost: bool) {
        let hard = self.odds.as_ref().map(|odds| odds.hard);
        let run = self.pity + u32::from(!ends_a_run);
        let was_lost = self.guaranteed == Some(true) && self.last_five == Verdict::Lost;
        let is_lost_again = is_lost && was_lost;
        let [since_five, since_four, since_any] = self.since;
        let (from, proof) = if !any_star && self.threes_in_a_row >= MOST_THREES {
            let count = self.threes_in_a_row + 1;
            self.five_parts.end_before_the_last(MOST_THREES);
            self.four_parts.end_before_the_last(MOST_THREES);
            (since_any, Proof::TooLong { count, rank: 4 })
        } else if self.four_pity >= LONGEST_FOUR_RUN
            && !(is_lost_again && self.pity < self.four_pity)
        {
            let count = self.four_pity;
            let since = &mut self.fives[self.fives_in_doubt..];
            since.iter_mut().for_each(Star::doubt);
            self.five_parts.end_at_the_other();
            self.four_parts.end_at_the_last_star();
            (since_four, Proof::TooLong { count, rank: 4 })
        } else if is_lost_again || hard.is_some_and(|hard| run >= hard) {
            let since = &mut self.fours[self.fours_in_doubt..];
            since.iter_mut().for_each(Star::doubt);
            self.five_parts.end_at_the_last_star();
            self.four_parts.end_at_the_other();
            match self.fives.last() {
                Some(first) if is_lost_again => (first.pull, Proof::LostTwice),
                _ => (
                    since_five,
                    Proof::TooLong {
                        count: run,
                        rank: 5,
                    },
                ),
            }
        } else {
            return;
        };
        self.holes.push(Hole { from, pull, proof });
        self.break_off();
    }

    /// Goes on to the next pull, or to the end. What is known after a ten-pull whose order is not: whether a 5★ or a 4★
    /// was in it, but not how many pulls ago.
    fn leave_the_last_second(&mut self, next: Second) {
        let last = std::mem::replace(&mut self.second, next);
        let Second::Shuffled(ten) = last else {
            return;
        };
        if matches!(next, Second::Shuffled(next) if !next.is_first) {
            return;
        }
        if ten.fives > 0 {
            (self.pity, self.at_least) = (0, true);
            let rates = self.odds.as_ref().map(|odds| odds.rates.as_slice());
            self.five_parts.stars_in_a_ten(ten.fives, rates);
        }
        if ten.fives > 1 {
            self.guaranteed = None;
        }
        if ten.fours > 0 {
            (self.four_pity, self.four_at_least) = (0, true);
            self.four_parts.stars_in_a_ten(ten.fours, None);
        }
        // Nothing is missing inside the ten, so what shows later is behind them.
        if ten.fives > 0 {
            self.fours_in_doubt = self.fours.len();
            self.four_parts.star_of_the_other();
        }
        if ten.fours > 0 {
            self.fives_in_doubt = self.fives.len();
            self.five_parts.star_of_the_other();
        }
    }

    /// Counts one more pull.
    fn count(&mut self, step: &Step, start: Start) {
        let Step {
            pull,
            at,
            rank,
            second,
            verdict,
        } = *step;
        if self.total == 0 {
            self.begin(at, start);
        }
        let has_a_hole = self.second.breaks_the_run() || second.breaks_the_run();
        self.leave_the_last_second(second);
        if (self.covered.crosses_a_gap(at) && self.total > 0) || has_a_hole {
            self.break_off();
        }
        let this = if second == Second::Unclear || rank.is_none() {
            LastPull::CanBeAStar
        } else {
            LastPull::OfKnownRarity
        };
        let before = std::mem::replace(&mut self.last, this);
        if before == LastPull::CanBeAStar || second == Second::Unclear {
            self.start_again();
        }
        // Whether the run ends here, or can have, and whether it ends with a lost one.
        let (ends_five, any_star, is_lost) = if let Second::Shuffled(ten) = second {
            // Every pull of the ten says that a lost one is among them. It is compared with the 5★ before the ten, so once.
            let is_lost = ten.is_lost && ten.is_first;
            (ten.fives > 0, ten.fives + ten.fours > 0, is_lost)
        } else {
            let can_be = |stars| rank.is_none_or(|rank| rank >= stars);
            (can_be(5), can_be(4), verdict == Verdict::Lost)
        };
        self.find_a_hole(pull, any_star, ends_five, is_lost);
        self.total += 1;
        let (mut ends_five, mut ends_four) = (false, false);
        if let Second::Shuffled(ten) = second {
            if ten.is_first {
                self.before = (self.pity, self.four_pity);
            }
            if ten.fives > 1 {
                self.guaranteed = None;
            }
            if !ten.counts {
                return;
            }
            (ends_five, ends_four) = (ten.fives > 0, ten.fours > 0);
        }
        let counters = [self.pity, self.four_pity, self.threes_in_a_row];
        for (since, counter) in self.since.iter_mut().zip(counters) {
            if counter == 0 {
                *since = pull;
            }
        }
        self.pity += u32::from(!ends_five);
        self.four_pity += u32::from(!ends_four);
        self.threes_in_a_row = if any_star {
            0
        } else {
            self.threes_in_a_row + 1
        };
        if self.last == LastPull::CanBeAStar {
            self.five_parts.end();
            self.four_parts.end();
        }
        self.five_parts.count_a_pull();
        self.four_parts.count_a_pull();
    }

    /// After the last pull: whether later ones may be missing.
    fn finish(&mut self, start: Start) {
        self.leave_the_last_second(Second::Whole);
        if self.last == LastPull::CanBeAStar {
            self.start_again();
        }
        if self.total == 0 {
            self.begin(None, start);
        } else if self.covered.goes_on() && !self.is_over() {
            self.break_off();
        }
    }

    /// The last pull was a 5★.
    fn five(&mut self, pull: usize, verdict: Verdict) {
        let (outcome, was_open) = self.decide(verdict);
        let is_in_place = !matches!(self.second, Second::Shuffled(_));
        let (pity, whole) = match self.second {
            // The first of the ten, or a later one. Of two, one can come right after the other.
            Second::Shuffled(ten) => (if ten.fives == 1 { self.before.0 } else { 0 } + 1, false),
            _ => (
                std::mem::take(&mut self.pity),
                !std::mem::take(&mut self.at_least),
            ),
        };
        self.fives.push(Star {
            pull,
            pity,
            whole,
            outcome,
            was_open,
        });
        self.current_fours.clear();
        if is_in_place {
            self.five_parts.star();
            self.four_parts.star_of_the_other();
            self.fours_in_doubt = self.fours.len();
        }
    }

    /// The last pull was a 4★. A 5★ in between does not start this count again: the games guarantee a 4★ on a counter
    /// of its own.
    fn four(&mut self, pull: usize) {
        let is_in_place = !matches!(self.second, Second::Shuffled(_));
        let (pity, whole) = match self.second {
            Second::Shuffled(ten) => (if ten.fours == 1 { self.before.1 } else { 0 } + 1, false),
            _ => (
                std::mem::take(&mut self.four_pity),
                !std::mem::take(&mut self.four_at_least),
            ),
        };
        self.fours.push(Star {
            pull,
            pity,
            whole,
            outcome: None,
            was_open: false,
        });
        if is_in_place {
            self.current_fours.push(self.pity);
            self.four_parts.star();
            self.five_parts.star_of_the_other();
            self.fives_in_doubt = self.fives.len();
        }
    }

    /// What a 5★ of a pool with a featured item was, whether that was open before, and what it makes the next one.
    fn decide(&mut self, verdict: Verdict) -> (Option<Outcome>, bool) {
        let lost = match verdict {
            Verdict::Lost | Verdict::LooksLost => Some(true),
            Verdict::Featured => Some(false),
            Verdict::Either => (self.guaranteed == Some(true)).then_some(false),
            Verdict::Unknown => None,
        };
        self.last_five = verdict;
        let before = std::mem::replace(&mut self.guaranteed, lost);
        let outcome = lost.and_then(|lost| match (lost, before) {
            (true, _) => Some(Outcome::Loss),
            (false, Some(true)) => Some(Outcome::Guaranteed),
            (false, Some(false)) => Some(Outcome::Win),
            (false, None) => None,
        });
        (outcome, before.is_some())
    }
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
            answers,
        } = account;
        let items: Vec<ShownItem> = stored
            .iter()
            .zip(ranks_of(stored.iter()))
            .map(|(item, rank)| show(game, item, rank, data.names))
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
        let ranks: Vec<Option<u8>> = saved.iter().map(|p| items[p.item].known_rank()).collect();
        let fives = (0..saved.len()).filter(|at| ranks[*at] == Some(5));
        let whose_warps = judge.whose_warps(fives.filter_map(|at| {
            let name = items[saved[at].item].name.as_str();
            Some((moment(at)?, name))
        }));

        let mut stretches: HashMap<Pool, Vec<Stretch>> = HashMap::new();
        for stretch in coverage {
            if let Some(pool) = game.pool(&stretch.wish_type) {
                stretches.entry(pool).or_default().push(stretch);
            }
        }
        for of_pool in stretches.values_mut() {
            of_pool.sort_by_key(|stretch| stretch.from);
        }
        let start = Start::new(game, &saved, &pools, &times);
        let mut counted: Vec<Counted> = game
            .pools()
            .iter()
            .map(|spec| Counted {
                empty: PoolRun::new(spec, game, data.rules, &index),
                stretches: stretches.remove(&spec.pool).unwrap_or_default(),
                steps: Vec::new(),
            })
            .collect();
        let verdict = |at: usize| {
            if ranks[at] != Some(5) {
                return None;
            }
            let (pull, moment) = (&saved[at], moment(at)?);
            let item = &items[pull.item];
            let mut runs = counted.iter().map(|counted| &counted.empty);
            let run = runs.find(|run| run.pool == moment.pool)?;
            // A weapon on a character banner is a mistake in the data and proves nothing.
            let fits = (item.kind == Kind::Weapon) == moment.pool.gives_weapons();
            if !fits || !run.has_featured() {
                return None;
            }
            let whose_warp = whose_warps.get(moment.gacha_id).copied();
            let verdict = judge.verdict(moment, &item.name, placed[at], whose_warp);
            Some(if pull.channel_is_known {
                verdict
            } else {
                judge.without_a_channel(moment, verdict)
            })
        };
        let verdicts = (0..saved.len()).map(|at| verdict(at).unwrap_or(Verdict::Unknown));
        let verdicts: Vec<Verdict> = verdicts.collect();
        let seconds = Second::of_each(&saved, &pools, &ranks, &verdicts);
        for (at, pull) in saved.iter().enumerate() {
            let pool = pools[at].filter(|_| !pull.maybe_twice);
            let of_it = pool.and_then(|pool| counted.iter_mut().find(|c| c.empty.pool == pool));
            if let Some(of_it) = of_it {
                of_it.steps.push(Step {
                    pull: at,
                    at: times[at],
                    rank: ranks[at],
                    second: seconds[at],
                    verdict: verdicts[at],
                });
            }
        }
        let runs = gaps::count(&counted, &answers, start);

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
        let mut pulls: Vec<AnalysedPull> = saved
            .into_iter()
            .zip(pools)
            .zip(banner_of)
            .map(|((pull, pool), banner)| AnalysedPull {
                id: pull.id,
                time: pull.time,
                item: pull.item,
                wish_type: pull.wish_type,
                pool,
                banner,
                pity: None,
                at_least: false,
                outcome: None,
                maybe_twice: pull.maybe_twice,
            })
            .collect();
        for star in runs
            .iter()
            .flat_map(|run| run.fives.iter().chain(&run.fours))
        {
            let pull = &mut pulls[star.pull];
            (pull.pity, pull.at_least) = (Some(star.pity), !star.whole);
            pull.outcome = star.outcome;
        }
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

    /// A gap that some pool has.
    pub fn gap(&self, between: Between) -> Option<Gap> {
        let mut gaps = self.pools.iter().flat_map(|run| &run.gaps);
        gaps.find(|gap| gap.between == between).copied()
    }

    pub fn run(&self, pool: Pool) -> Option<&PoolRun> {
        self.pools.iter().find(|run| run.pool == pool)
    }

    /// The counters that go on: those of [`Analysis::pools_at`] without a Departure Warp that is over.
    pub fn counters(&self, now: i64) -> impl Iterator<Item = (&PoolRun, &PoolOdds)> {
        self.pools_at(now).filter(|(run, _)| !run.is_over())
    }

    /// Every pool the game has at `now` (UTC), pulled on or not, and those that are over and hold pulls. In the order of
    /// the game's pools.
    pub fn pools_at(&self, now: i64) -> impl Iterator<Item = (&PoolRun, &PoolOdds)> {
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

fn show(game: Game, item: &Item, rank: Option<u8>, names: &Names) -> ShownItem {
    // An item saved before the catalog knew it is recognised here too, so a release can be judged by what it would
    // change before it is applied.
    let better = names.identify(game, item);
    let item = better.as_ref().unwrap_or(item);
    let rank = rank_among(item, []).or(rank);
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
        rank: rank.unwrap_or(3),
        rank_is_known: rank.is_some(),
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
