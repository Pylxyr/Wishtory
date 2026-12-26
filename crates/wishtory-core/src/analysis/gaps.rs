//! The times in which pulls may be missing, and what the person said about them.
//!
//! Between two sources, and before the oldest one, nobody but the person knows whether there were pulls. So the app asks,
//! and "nothing is missing" closes that time for every wish, as if a source had it. Nobody is asked, and an answer counts for nothing,
//! where the saved pulls show that some are missing: with none there, a wish would have more in a row without a star than
//! the games allow, or two lost 5★ in a row.
//!
//! Before the first day of a wish nothing can be missing, so that time counts like an answer that nobody has to give.

use super::{PoolRun, Second, Start, Step};
use crate::{
    clock,
    db::{Answer, BEGINNING, Between, Missing, Stretch},
};
use std::collections::HashMap;

/// A record that nobody could read leaves a gap of its second. There was a pull, so there is nothing to ask.
const A_RECORD: i64 = 60;

/// A time of which nobody but the person knows whether a pull is missing in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gap {
    pub between: Between,
    /// What they have said, when nothing speaks against it.
    pub missing: Option<Missing>,
}

/// What the counters of a pool are worked out from.
pub(super) struct Counted {
    /// Before the first pull.
    pub empty: PoolRun,
    /// The times that the sources have, oldest first.
    pub stretches: Vec<Stretch>,
    /// Oldest first.
    pub steps: Vec<Step>,
}

/// Whether nothing is missing in the whole of a time.
fn holds(stretches: &[Stretch], time: Between) -> bool {
    let has_it = |s: &Stretch| s.from <= time.begin() && time.to <= s.to;
    stretches.iter().any(has_it)
}

impl Counted {
    /// The time in which nobody could pull on this wish yet, as [`Self::joined`] takes an answer. A pull from that time
    /// shows that the day is wrong.
    fn before_the_first_day(&self) -> Option<(i64, i64, bool)> {
        let day = self.empty.pool.first_day().and_then(clock::parse)?;
        let mut steps = self.steps.iter();
        let is_right = steps.all(|step| step.at >= Some(day));
        is_right.then_some((BEGINNING, day - 1, true))
    }

    /// The times of the sources together with those the person answered for, and the one before the first day. Such a time
    /// only closes what touches the time of a source. Alone it would say something about a wish that no source was asked for.
    fn joined(&self, answers: &[Between]) -> Vec<Stretch> {
        struct Part {
            from: i64,
            to: i64,
            has_a_source: bool,
            ends_with_an_answer: bool,
        }
        let sources = self.stretches.iter().map(|s| (s.from, s.to, false));
        let answers = answers.iter().map(|a| (a.begin(), a.to, true));
        let answers = answers.chain(self.before_the_first_day());
        let mut all: Vec<(i64, i64, bool)> = sources.chain(answers).collect();
        all.sort_unstable();
        let mut parts: Vec<Part> = Vec::new();
        for (from, to, is_answer) in all {
            match parts.last_mut() {
                // No moment is between them. Of two sources the second one may have been cut off inside a ten-pull.
                Some(part)
                    if from <= part.to
                        || (from == part.to.saturating_add(1)
                            && (is_answer || part.ends_with_an_answer)) =>
                {
                    part.has_a_source |= !is_answer;
                    if to > part.to {
                        (part.to, part.ends_with_an_answer) = (to, is_answer);
                    }
                }
                _ => parts.push(Part {
                    from,
                    to,
                    has_a_source: !is_answer,
                    ends_with_an_answer: is_answer,
                }),
            }
        }
        let known = parts.into_iter().filter(|part| part.has_a_source);
        known
            .map(|part| Stretch {
                wish_type: String::new(),
                from: part.from,
                to: part.to,
            })
            .collect()
    }

    /// Whether some pulls of a second are missing right before a time, right after it or in it. The counters begin again
    /// there whatever was made in between.
    fn has_a_hole_at(&self, between: Between) -> bool {
        let before = self
            .steps
            .partition_point(|step| step.at < Some(between.begin()));
        let up_to = self
            .steps
            .partition_point(|step| step.at <= Some(between.to));
        let near = before.saturating_sub(1)..(up_to + 1).min(self.steps.len());
        self.steps[near]
            .iter()
            .any(|step| step.second == Second::HasAHole)
    }

    /// Whether the last of these answers cannot be true for this pool.
    fn refutes(&self, answers: &[Between], start: Start) -> bool {
        let Some((this, others)) = answers.split_last() else {
            return false;
        };
        let is_before = |step: &Step| step.at.is_some_and(|at| at <= this.to);
        if !self.steps.first().is_some_and(is_before) || holds(&self.joined(others), *this) {
            return false; // no row of pulls reaches across it, or a source has that time
        }
        let mut joined = self.joined(answers).into_iter();
        let Some(stretch) = joined.find(|s| holds(std::slice::from_ref(s), *this)) else {
            return false;
        };
        // At both ends of the stretch the counters begin again, so the other pulls do not matter.
        let ends = stretch.from..=stretch.to;
        let is_in = |step: &&Step| step.at.is_some_and(|at| ends.contains(&at));
        let steps: Vec<Step> = self.steps.iter().filter(is_in).copied().collect();
        let run = self.empty.clone().over(vec![stretch], &steps, start);
        let at = |pull: usize| steps.iter().find(|step| step.pull == pull)?.at;
        run.holes.iter().any(|hole| {
            at(hole.from).is_none_or(|from| from <= this.to)
                && at(hole.pull).is_none_or(|to| this.begin() <= to)
        })
    }
}

/// The counters of every pool, each with its gaps.
pub(super) fn count(pools: &[Counted], said: &[Answer], start: Start) -> Vec<PoolRun> {
    let is_refuted =
        |answers: &[Between]| pools.iter().any(|counted| counted.refutes(answers, start));
    let mut answers: Vec<Between> = Vec::with_capacity(said.len() + 1);
    let says_nothing = |answer: &&Answer| answer.missing == Missing::Nothing;
    for answer in said.iter().filter(says_nothing) {
        answers.push(answer.between);
        if is_refuted(&answers) {
            answers.pop();
        }
    }
    let mut asked: HashMap<Between, bool> = HashMap::new();
    let mut can_be_asked = |between: Between| {
        *asked.entry(between).or_insert_with(|| {
            let mut answers = answers.clone();
            answers.push(between);
            !is_refuted(&answers)
        })
    };
    let runs = pools.iter().map(|counted| {
        let joined = counted.joined(&answers);
        let without = counted.joined(&[]);
        let closes = |answer: &&Between| holds(&joined, **answer) && !holds(&without, **answer);
        let answered = answers.iter().filter(closes).map(|answer| Gap {
            between: *answer,
            missing: Some(Missing::Nothing),
        });
        let first = joined.first().map(|first| first.from);
        let before = first.filter(|from| *from > BEGINNING && !start.is_not_before(*from));
        let before = before.map(|from| Between {
            from: None,
            to: from - 1,
        });
        let later = joined.windows(2).map(|pair| Between {
            from: Some(pair[0].to + 1),
            to: pair[1].from - 1,
        });
        let open = before
            .into_iter()
            .chain(later)
            .filter(|gap| gap.to.saturating_sub(gap.begin()) >= A_RECORD)
            .filter(|gap| !counted.has_a_hole_at(*gap) && can_be_asked(*gap))
            .map(|between| Gap {
                between,
                missing: (said.iter())
                    .find(|answer| answer.between == between)
                    .map(|answer| answer.missing),
            });
        let mut gaps: Vec<Gap> = answered.chain(open).collect();
        gaps.sort_by_key(|gap| gap.between.begin());
        let mut run = counted
            .empty
            .clone()
            .over(joined.clone(), &counted.steps, start);
        run.gaps = gaps;
        run
    });
    runs.collect()
}
