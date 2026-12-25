//! Which clock the times of an account are on. The ids of the game begin with the hour of their pull and show it; so do
//! pulls that another source has at another time.

use crate::{
    clock,
    identity::{Item, can_be_one_item},
    models::{Game, Pull, shared_wish_type},
    pull_id::{self, Owner},
};
use std::collections::{HashMap, HashSet};

/// For pulls in the order of their times, each with its id, wish type and time: whether it is on the clock `other`
/// instead of that of the owner. The ids of the game tell it for the whole second, which is one ten-pull; `None` where
/// no id does.
pub fn are_on_the_other_clock(
    owner: Owner<'_>,
    other: i32,
    pulls: &[(&str, &str, &str)],
) -> Vec<Option<bool>> {
    let told = |(id, wish_type, time): &(&str, &str, &str)| {
        let is_right_on = |zone| Owner { zone, ..owner }.is_of_the_hour(id, time);
        if pull_id::is_own(id, owner.game, owner.uid, wish_type, time) {
            None
        } else if is_right_on(owner.zone) {
            Some(false)
        } else {
            is_right_on(other).then_some(true)
        }
    };
    pulls
        .chunk_by(|a, b| a.2 == b.2)
        .flat_map(|second| {
            let each: Vec<Option<bool>> = second.iter().map(told).collect();
            let mut answers = each.iter().flatten();
            let first = answers.next().copied();
            // Pulls of two clocks can have the same time by chance. Then each only speaks for itself.
            let all = first.filter(|first| answers.all(|answer| answer == first));
            each.into_iter().map(move |answer| answer.or(all))
        })
        .collect()
}

/// Puts an id and a time on another clock.
pub fn moved(owner: Owner<'_>, by: i64, pull: (&str, &str, &str)) -> Option<(String, String)> {
    let (id, wish_type, time) = pull;
    let to = clock::format(clock::parse(time)? + by);
    Some((pull_id::moved(id, owner, wish_type, time, &to), to))
}

/// What one side says happened in each second, to count how often another side agrees.
pub struct Said<'a> {
    game: Game,
    seconds: HashMap<(&'a str, &'a str), Vec<&'a Item>>,
    ids: HashSet<(&'a str, &'a str)>,
}

impl<'a> Said<'a> {
    /// Takes the time, wish type, id and item of every pull.
    pub fn new(
        game: Game,
        pulls: impl Iterator<Item = (&'a str, &'a str, &'a str, &'a Item)>,
    ) -> Self {
        let mut said = Self {
            game,
            seconds: HashMap::new(),
            ids: HashSet::new(),
        };
        for (time, wish_type, id, item) in pulls {
            let wish = shared_wish_type(game.as_str(), wish_type);
            said.seconds.entry((time, wish)).or_default().push(item);
            said.ids.insert((time, id));
        }
        said
    }

    /// Whether the pull is there at this time, by its id or by its item and pool. Nobody pulls in the same second of
    /// another half day, so an item that may be the same is enough.
    pub fn agrees(&self, time: &str, pull: &Pull, item: &Item) -> bool {
        let wish = shared_wish_type(self.game.as_str(), &pull.gacha_type);
        (!pull.id.is_empty() && self.ids.contains(&(time, pull.id.as_str())))
            || self
                .seconds
                .get(&(time, wish))
                .is_some_and(|there| there.iter().any(|other| can_be_one_item(other, item)))
    }
}
