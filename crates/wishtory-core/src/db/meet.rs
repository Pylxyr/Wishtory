//! What a source has of one second of one pool, brought together with what is saved of it.
//!
//! `second.rs` says which rows are one pull and in which order they were made; here every pull that comes out of it gets
//! its row.

use super::{
    second::{self, Compared, Entry, Side},
    stored::{self, Placed, Stored},
};
use crate::{
    identity::{Item, Names, same_item},
    models::{Game, is_rerun_gacha_type, shared_wish_type},
    pull_id::{Form, MOST_IN_A_SECOND, Origin, Owner},
};
use std::{cmp::Ordering, collections::BTreeMap};

/// The rows a source has of one second, in the order it has them.
#[derive(Debug, Default)]
pub struct Rows {
    pub list: Vec<Placed>,
    /// Whether that is the order they were made in.
    pub is_sure: bool,
    /// Whether some may be another one once more, but nothing in the source proves it.
    pub maybe_twice: bool,
}

/// Which source it is, which decides what becomes of rows that only one side has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum From {
    File,
    /// The list of the game, and whether it has every pull of the second.
    Game {
        is_complete: bool,
    },
}

/// What came out of it.
#[derive(Debug, Default)]
pub struct Met {
    /// The rows of the second, in their order.
    pub after: Vec<Stored>,
    /// The ids of those that were not saved before.
    pub added: Vec<String>,
    /// Saved rows that turned out to be another one once more.
    pub repeats: usize,
    /// Rows of the file that the game's complete list does not have.
    pub refused: usize,
    /// Rows of the file with the id of a saved pull that is another item.
    pub contradicting: usize,
    /// Rows beyond any number of pulls that can be sorted.
    pub too_many: usize,
}

/// A second of one pool: its time, and the wish type all records of the pool share.
pub type Second = (String, String);

pub fn second_of(game: Game, row: &Stored) -> Second {
    let pool = shared_wish_type(game.as_str(), &row.wish_type).to_owned();
    (row.time.clone(), pool)
}

/// The rows of an account by second and pool, each with where its id is from.
pub fn by_second(
    form: &Form<'_>,
    game: Game,
    rows: impl IntoIterator<Item = Stored>,
) -> BTreeMap<Second, Vec<Placed>> {
    let mut seconds: BTreeMap<Second, Vec<Placed>> = BTreeMap::new();
    for row in rows {
        let origin = row.origin(form);
        seconds
            .entry(second_of(game, &row))
            .or_default()
            .push(Placed { row, origin });
    }
    seconds
}

/// Two tools can have rounded the id of one pull in two ways, and only one of the two may be in line with the others of
/// its second.
fn take_the_ids_that_fit(rows: &mut [(Placed, bool)], other_ids: Vec<Option<String>>) {
    let number = |id: &str| id.parse::<i64>().unwrap_or(0);
    let mut last = 0;
    for (at, other) in other_ids.into_iter().enumerate() {
        let mut behind = rows[at + 1..].iter().map(|(placed, _)| placed);
        let next = behind.find(|placed| placed.origin <= Origin::Game);
        let next = next.map_or(i64::MAX, |placed| number(&placed.row.id));
        let fits = |id: &str| last < number(id) && number(id) < next;
        let placed = &mut rows[at].0;
        if let Some(other) = other
            && !fits(&placed.row.id)
            && fits(&other)
        {
            placed.row.id = other;
        }
        if placed.origin.is_the_games() && fits(&placed.row.id) {
            last = number(&placed.row.id);
        }
    }
}

pub struct Meeting<'a> {
    pub names: &'a Names,
    pub owner: Owner<'a>,
}

impl Meeting<'_> {
    fn is_known(&self, item: &Item) -> bool {
        self.names.get(self.owner.game, &item.item_id).is_some()
    }

    fn side<'b>(&self, rows: &'b [Placed], is_sure: bool) -> Side<'b> {
        let row = |placed: &'b Placed| second::Row {
            id: &placed.row.id,
            origin: placed.origin,
            item: &placed.row.item,
            is_known: self.is_known(&placed.row.item),
        };
        Side {
            rows: rows.iter().map(row).collect(),
            is_sure,
        }
    }

    /// `is_taken` says whether a pull of another second has an id.
    pub fn meet(
        &self,
        second: (&str, &str),
        mut saved: Vec<Placed>,
        mut new: Rows,
        from: From,
        is_taken: impl Fn(&str) -> bool,
    ) -> Met {
        let ids: Vec<(&str, Origin)> = saved
            .iter()
            .map(|placed| (placed.row.id.as_str(), placed.origin))
            .collect();
        let (order, saved_is_sure) = second::order_by_ids(&ids);
        if !order.is_sorted() {
            let mut rows: Vec<Option<Placed>> = saved.into_iter().map(Some).collect();
            saved = order.iter().filter_map(|at| rows[*at].take()).collect();
        }
        let is_complete = from == From::Game { is_complete: true };
        let most = if is_complete {
            new.list.len()
        } else {
            second::TEN
        };
        if !new.is_sure
            && let Some(way) = second::way(
                &self.side(&saved, saved_is_sure),
                &self.side(&new.list, new.is_sure),
            )
        {
            if way == Ordering::Less {
                new.list.reverse();
            }
            new.is_sure = true;
        }
        let compared = second::compare(
            &self.side(&saved, saved_is_sure),
            &self.side(&new.list, new.is_sure),
            most,
        );
        let Compared {
            saved_of,
            copies,
            again,
        } = compared;
        let mut met = Met {
            repeats: copies.len(),
            ..Met::default()
        };

        // Where the game has said everything about a second, another row there is no pull.
        let mut stays: Vec<bool> = (0..saved.len())
            .map(|x| !copies.iter().any(|(copy, _)| *copy == x))
            .collect();
        if is_complete {
            for x in 0..saved.len() {
                let row = &saved[x].row;
                let is_left = stays[x] && !row.source.is_official() && !saved_of.contains(&Some(x));
                let is_one_of_them = || new.list.iter().any(|n| same_item(&n.row.item, &row.item));
                if is_left && is_one_of_them() {
                    stays[x] = false;
                    met.repeats += 1;
                }
            }
        }
        let is_ruled_out = from == From::File
            && saved
                .iter()
                .any(|placed| placed.row.source == stored::Source::CompleteList);
        let mut room =
            MOST_IN_A_SECOND.saturating_sub(stays.iter().filter(|stays| **stays).count());
        let mut takes_part = Vec::with_capacity(new.list.len());
        for (y, known) in saved_of.iter().enumerate() {
            if again.contains(&y) {
                continue;
            }
            if known.is_none() && is_ruled_out {
                met.refused += 1;
            } else if known.is_none() && room == 0 {
                met.too_many += 1;
            } else {
                room -= usize::from(known.is_none());
                takes_part.push(y);
            }
        }

        let left: Vec<usize> = (0..saved.len()).filter(|x| stays[*x]).collect();
        // The game lists the newest pulls first. So of a ten-pull it did not send to the end, the first ones are missing.
        let is_from_the_game = |x: &usize| saved[*x].row.source.is_official();
        let is_the_beginning = from == From::File
            && !left.is_empty()
            && left.iter().all(is_from_the_game)
            && takes_part
                .iter()
                .all(|y| saved_of[*y].is_none() && !new.list[*y].origin.is_the_games());
        let (order, is_sure) = if is_the_beginning {
            let new = takes_part.iter().map(|y| Entry::New(*y));
            let is_sure = takes_part.is_empty() && saved_is_sure;
            (
                new.chain(left.iter().map(|x| Entry::Saved(*x))).collect(),
                is_sure,
            )
        } else {
            let saved = (left.as_slice(), saved_is_sure);
            second::arrange(saved, (&takes_part, new.is_sure), &saved_of)
        };
        let mut rows = Vec::with_capacity(order.len());
        // For each row the rounded id that it does not have, when the two sources have rounded it in two ways.
        let mut other_ids = Vec::with_capacity(order.len());
        for entry in order {
            let mut other = None;
            let mut placed = match entry {
                Entry::New(y) => new.list[y].clone(),
                Entry::Saved(x) => match saved_of.iter().position(|known| *known == Some(x)) {
                    None => saved[x].clone(),
                    Some(y) if from == From::File => {
                        let filled = self.with_gaps_filled(&saved[x], &new.list[y]);
                        met.contradicting += usize::from(filled.is_none());
                        let filled = filled.unwrap_or_else(|| saved[x].clone());
                        let both = [&saved[x], &new.list[y]];
                        if both.iter().all(|placed| placed.origin == Origin::Unclear) {
                            other = both
                                .into_iter()
                                .map(|placed| &placed.row.id)
                                .find(|id| **id != filled.row.id && !is_taken(id))
                                .cloned();
                        }
                        filled
                    }
                    Some(y) => self.as_the_game_says(&saved[x].row, &new.list[y].row),
                },
            };
            if placed.origin != Origin::Record && is_taken(&placed.row.id) {
                (placed.row.id, placed.origin) = (String::new(), Origin::None);
            }
            other_ids.push(other);
            rows.push((placed, matches!(entry, Entry::New(_))));
        }
        take_the_ids_that_fit(&mut rows, other_ids);
        for (row, is_new) in stored::numbered(self.owner, second, rows, is_sure) {
            if is_new {
                met.added.push(row.id.clone());
            }
            met.after.push(row);
        }
        met
    }

    /// A saved pull with what a file adds to it: an item nobody could name, a rarity in place of one that was only
    /// worked out, a banner id, a rerun channel, and an id in place of one that says less. `None` when the file has
    /// another item under the id the game gave.
    fn with_gaps_filled(&self, saved: &Placed, new: &Placed) -> Option<Placed> {
        let game = self.owner.game;
        let (here, there) = (&saved.row.item, &new.row.item);
        if !same_item(here, there) && self.is_known(here) && self.is_known(there) {
            return None;
        }
        let mut after = saved.clone();
        // The game's number of an item says more than another tool's key, and that more than nothing.
        let says = |item: &Item| {
            let id = &item.item_id;
            let is_a_number = !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit());
            (!id.is_empty(), is_a_number)
        };
        if !self.is_known(here)
            && (self.is_known(there) || (says(there) > says(here) && same_item(here, there)))
        {
            after.row.item = there.clone();
        }
        if !self.is_known(&after.row.item) {
            // Whoever knows more about the rarity counts, whatever the name is from.
            let best = if there.rank_from < here.rank_from {
                there
            } else {
                here
            };
            (after.row.item.rank, after.row.item.rank_from) = (best.rank, best.rank_from);
        } else if saved.row.source.is_official() {
            (after.row.item.rank, after.row.item.rank_from) = (here.rank, here.rank_from);
        }
        if is_rerun_gacha_type(game.as_str(), &new.row.wish_type)
            && shared_wish_type(game.as_str(), &saved.row.wish_type)
                == shared_wish_type(game.as_str(), &new.row.wish_type)
        {
            after.row.wish_type.clone_from(&new.row.wish_type);
        }
        if saved.row.gacha_id.is_empty() {
            after.row.gacha_id.clone_from(&new.row.gacha_id);
        }
        let is_better = new.origin < saved.origin
            || (new.origin == Origin::Unclear
                && saved.origin == Origin::Unclear
                && self.owner.is_nearer(&new.row.id, &saved.row.id));
        if is_better && new.origin.is_the_games() {
            after.row.id.clone_from(&new.row.id);
            after.origin = new.origin;
        }
        if after.row.id == new.row.id {
            after.row.source = saved.row.source.max(new.row.source);
        }
        Some(after)
    }

    /// A saved row in line with what the game says about the same pull.
    fn as_the_game_says(&self, saved: &Stored, record: &Stored) -> Placed {
        let game = self.owner.game.as_str();
        let mut row = record.clone();
        if row.gacha_id.is_empty() {
            row.gacha_id.clone_from(&saved.gacha_id);
        }
        // The ordinary channel's number never replaces a rerun channel's: other tools, and the server's own records,
        // call both by the ordinary one.
        if shared_wish_type(game, &saved.wish_type) == shared_wish_type(game, &record.wish_type)
            && is_rerun_gacha_type(game, &saved.wish_type)
            && !is_rerun_gacha_type(game, &record.wish_type)
        {
            row.wish_type.clone_from(&saved.wish_type);
        }
        // The server may not send an item id. An id known from elsewhere is kept when it is the same item.
        if record.item.item_id.is_empty()
            && !saved.item.item_id.is_empty()
            && same_item(&saved.item, &record.item)
        {
            row.item = Item {
                rank: record.item.rank,
                rank_from: record.item.rank_from,
                ..saved.item.clone()
            };
        }
        row.source = saved.source.max(record.source);
        row.count = saved.count;
        Placed {
            row,
            origin: Origin::Record,
        }
    }
}
