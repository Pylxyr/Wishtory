//! The parts of a history that an average or luck can be measured on: each begins with an empty counter, and nothing is
//! missing in it.
//!
//! Which average is right? Runs that are saved from their first pull to their last are, but only when everybody has
//! some: whoever has made 50 pulls and got a 5★ in them was lucky, and 49 of the 62.5 pulls a 5★ takes would be shown
//! for a history of 100. Counting the open run in as if it ended here, or as long as it will be on average, is wrong the
//! other way, because how many runs fit into so many pulls depends on their length.
//!
//! So a part counts with its whole runs, and one without any with the length its open run has on average by the
//! published chances. That is right for every number of pulls: of the runs that fit into a part each could just as well
//! have been the first, so on average they are as long as the first run is, and the first run is either whole or open.
//! Several parts count by their length, which does not depend on what was pulled in them.

use crate::{db::TEN, odds};

/// A part of the history of one counter.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Part {
    /// Its pulls. When it begins or ends its last run in a ten-pull in an unknown order, that is at its likely place.
    pub pulls: f64,
    /// The 5★ in it, or the 4★ on their counter.
    pub stars: u32,
    /// The pulls up to the last of them.
    to_last: f64,
    /// It ends where it does because of what was pulled, not because of when somebody looked.
    is_cut: bool,
}

impl Part {
    pub fn whole_pulls(&self) -> u32 {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a count of pulls, never negative"
        )]
        let pulls = self.pulls.round() as u32;
        pulls
    }

    /// How long its whole runs are on average.
    fn mean(&self) -> Option<f64> {
        (self.stars > 0).then(|| self.to_last / f64::from(self.stars))
    }
}

/// The parts of one counter, while its pulls are gone through.
#[derive(Debug, Clone, Default)]
pub struct Parts {
    /// The part of the pulls that come now. `None` while nobody knows how far the counter was.
    open: Option<Part>,
    closed: Vec<Part>,
    /// The open part as it was at the last star of the other counter.
    at_the_other: Option<Part>,
}

impl Parts {
    /// The counter is empty here.
    pub fn begin(&mut self) {
        self.open = Some(Part::default());
    }

    pub fn count_a_pull(&mut self) {
        if let Some(part) = &mut self.open {
            part.pulls += 1.0;
        }
    }

    /// The last pull was a star. The first one after an unknown start only says that the counter is empty now.
    pub fn star(&mut self) {
        match &mut self.open {
            Some(part) => {
                part.stars += 1;
                part.to_last = part.pulls;
            }
            unknown => *unknown = Some(Part::default()),
        }
    }

    /// There were stars among the last ten pulls, and nobody knows in which places. `rates` are the chances of a star on
    /// every pull of a run, where they are known.
    pub fn stars_in_a_ten(&mut self, stars: usize, rates: Option<&[f64]>) {
        const TEN_PULLS: f64 = 10.0;
        debug_assert_eq!(TEN, 10);
        if let Some(part) = &mut self.open {
            let before = part.pulls - TEN_PULLS;
            let run = rates.map(|rates| (rates, before - part.to_last));
            part.to_last = before + odds::last_of_ten(stars, run);
            part.stars += u32::try_from(stars).unwrap_or_default();
        } else {
            self.open = Some(Part {
                pulls: TEN_PULLS - odds::last_of_ten(stars, None),
                ..Part::default()
            });
        }
    }

    /// The last pull, or one of the last ten, was a star of the other counter.
    pub fn star_of_the_other(&mut self) {
        self.at_the_other = self.open;
    }

    /// Pulls may be missing here.
    pub fn end(&mut self) {
        self.at_the_other = None;
        self.closed.extend(self.open.take());
    }

    /// Pulls are missing somewhere since the last star.
    pub fn end_at_the_last_star(&mut self) {
        let cut = self.open.take().map(|part| Part {
            pulls: part.to_last,
            ..part
        });
        self.end_as(cut);
    }

    /// Pulls are missing somewhere since the last star of the other counter.
    pub fn end_at_the_other(&mut self) {
        let cut = self.at_the_other;
        self.end_as(cut);
    }

    /// Pulls are missing somewhere among the last ones.
    pub fn end_before_the_last(&mut self, pulls: u32) {
        let cut = self.open.take().map(|part| Part {
            pulls: part.pulls - f64::from(pulls),
            ..part
        });
        self.end_as(cut);
    }

    fn end_as(&mut self, cut: Option<Part>) {
        (self.open, self.at_the_other) = (None, None);
        self.closed.extend(cut.map(|part| Part {
            is_cut: true,
            ..part
        }));
    }

    fn all(&self) -> impl Iterator<Item = &Part> {
        self.closed.iter().chain(&self.open)
    }

    /// The longest one that luck can be measured on.
    pub fn longest(&self) -> Part {
        let fair = self.all().filter(|part| !part.is_cut).copied();
        // Of equals the newest.
        fair.max_by(|a, b| a.pulls.total_cmp(&b.pulls))
            .unwrap_or_default()
    }

    /// How many runs are saved from their first pull to their last.
    pub fn runs(&self) -> u32 {
        self.all().map(|part| part.stars).sum()
    }

    /// The average length of a run of a counter with these chances. `None` when nobody knows the place of any pull.
    pub fn average(&self, rates: &[f64]) -> Option<f64> {
        self.average_of(|part| {
            let open = || odds::expected_length(rates, part.pulls);
            Some(part.mean().unwrap_or_else(open))
        })
    }

    /// The same without published chances: over the parts so long that every history has a whole run in them.
    pub fn average_from(&self, pulls: f64) -> Option<f64> {
        self.average_of(|part| part.mean().filter(|_| part.pulls >= pulls))
    }

    fn average_of(&self, length: impl Fn(&Part) -> Option<f64>) -> Option<f64> {
        let (mut sum, mut pulls) = (0.0, 0.0);
        for part in self.all() {
            if let Some(length) = length(part) {
                sum += length * part.pulls;
                pulls += part.pulls;
            }
        }
        (pulls > 0.0).then(|| sum / pulls)
    }
}

#[cfg(test)]
mod tests;
