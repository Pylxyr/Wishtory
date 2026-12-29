//! What a source has of one second of one pool, brought together with what is saved of it.
//!
//! `second.rs` says which rows are one pull and in which order they were made; here every pull that comes out of it gets
//! its row.

use super::{
    file_rows::greatest_common_divisor,
    second::{self, Compared, Entry, Side, TEN, is_one_item},
    stored::{self, Placed, Source, Stored},
};
use crate::{
    identity::{Item, Names, RankFrom, can_be_one_item, same_item},
    models::{Game, is_rerun_gacha_type, shared_wish_type},
    pull_id::{self, Form, MOST_IN_A_SECOND, Origin, Owner},
};
use std::{
    cmp::Ordering,
    collections::{BTreeMap, HashSet},
};

/// The rows a source has of one second, in the order it has them.
#[derive(Debug, Default)]
pub struct Rows {
    pub list: Vec<Placed>,
    /// Whether that is the order they were made in.
    pub is_sure: bool,
    /// Whether one source has listed them. Then each is a pull of its own, and they are in their order or in the one the
    /// other way round. Our own files have what several sources had: a pull can be there under two names, and what
    /// nobody knew about the order nobody knows still.
    pub is_one_list: bool,
    /// Whether the list shows that its one pull of the second was made alone, and not in a ten-pull it has lost.
    pub is_alone: bool,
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

/// A pull or a doubt on its way to its row.
#[derive(Debug)]
struct Kept {
    placed: Placed,
    /// Whether it was not saved before, or only as one that may be another one once more.
    is_new: bool,
    /// The id that the file has for it, as long as it has another one.
    offered: Option<Offered>,
}

#[derive(Debug)]
struct Offered {
    id: String,
    origin: Origin,
    source: Source,
}

impl Kept {
    fn just(placed: Placed) -> Self {
        Self {
            placed,
            is_new: false,
            offered: None,
        }
    }

    fn id(&self) -> (&str, Origin) {
        (&self.placed.row.id, self.placed.origin)
    }

    fn take(&mut self, offered: Offered) {
        let row = &mut self.placed.row;
        (row.id, self.placed.origin) = (offered.id, offered.origin);
        row.source = row.source.max(offered.source);
    }

    fn let_go(&mut self) {
        (self.placed.row.id, self.placed.origin) = (String::new(), Origin::None);
    }
}

/// What came out of it.
#[derive(Debug, Default)]
pub struct Met {
    /// The pulls of the second in their order, and behind them the rows that may be one of these once more.
    rows: Vec<Kept>,
    is_sure: bool,
    /// See [`Stored::is_proven`].
    are_proven: bool,
    /// Saved rows that turned out to be another one once more.
    pub repeats: usize,
    /// So many of the new rows may be, and nothing shows it.
    pub doubts: usize,
    /// Rows of the file that the game's complete list does not have.
    pub refused: usize,
    /// Rows of the file with the id of a saved pull that is another item.
    pub contradicting: usize,
    /// Rows beyond any number of pulls that can be sorted.
    pub too_many: usize,
}

impl Met {
    /// Gives the pulls the ids that the file has for them. `taken` has those of all pulls. Returns whether any changed.
    ///
    /// A tool that rounds makes a few numbers of all ids of a ten-pull, and two tools make different ones. So a pull keeps
    /// the rounded id it has until the file has a better one, and takes that only where it lies between the ids of the
    /// pulls around it and no other pull has it. What it had is free then, and another pull can take it. This goes on until
    /// nothing changes: else the same file once more would find something to do.
    pub fn take_ids(&mut self, owner: Owner<'_>, taken: &mut HashSet<String>) -> bool {
        let mut has_changed = false;
        while let Some((at, offered)) = self.next_id_to_take(owner, taken) {
            let is_of_the_game = offered.origin <= Origin::Game;
            taken.remove(&self.rows[at].placed.row.id);
            // Of the others of this second only one that is not in its place can have it, or one that is no pull for certain.
            let others = self.rows.iter_mut();
            for other in others.filter(|other| other.placed.row.id == offered.id) {
                other.let_go();
            }
            taken.insert(offered.id.clone());
            self.rows[at].take(offered);
            if is_of_the_game {
                self.put_in_order();
            }
            has_changed = true;
        }
        // A rounded id that is not in its place says nothing.
        let fits = self.which_ids_fit();
        for (at, fits) in fits.into_iter().enumerate() {
            let (id, origin) = self.rows[at].id();
            if origin == Origin::Unclear && !fits {
                let has_it = |kept: &&Kept| kept.placed.row.id == id;
                if self.rows.iter().filter(has_it).count() == 1 {
                    taken.remove(id);
                }
                self.rows[at].let_go();
                has_changed = true;
            }
        }
        has_changed
    }

    fn which_ids_fit(&self) -> Vec<bool> {
        let rows = &self.rows[..self.pulls()];
        let ids: Vec<(&str, Origin)> = rows.iter().map(Kept::id).collect();
        second::which_ids_fit(&ids)
    }

    /// How many are pulls. The others stand behind them.
    fn pulls(&self) -> usize {
        let is_pull = |kept: &&Kept| !kept.placed.row.maybe_twice;
        self.rows.iter().filter(is_pull).count()
    }

    /// The next pull that can take the id the file has for it.
    fn next_id_to_take(
        &mut self,
        owner: Owner<'_>,
        taken: &HashSet<String>,
    ) -> Option<(usize, Offered)> {
        let number = |id: &str| id.parse::<i64>().unwrap_or(0);
        if self.rows.iter().all(|kept| kept.offered.is_none()) {
            return None;
        }
        let fits = self.which_ids_fit();
        let rows = &self.rows[..fits.len()];
        let number_of = |at: usize| number(&rows[at].placed.row.id);
        let can_take = |at: &usize| {
            let Some(offered) = &rows[*at].offered else {
                return false;
            };
            let (id, origin) = rows[*at].id();
            let is_better = offered.origin < origin
                || (offered.origin == Origin::Unclear
                    && origin == Origin::Unclear
                    && (!fits[*at] || owner.is_nearer(&offered.id, id)));
            let is_free = !taken.contains(&offered.id)
                || self
                    .rows
                    .iter()
                    .any(|kept| kept.placed.row.id == offered.id);
            let is_between = || {
                let before = (0..*at).rfind(|at| fits[*at]);
                let behind = (*at + 1..rows.len()).find(|at| fits[*at]);
                before.is_none_or(|at| number_of(at) < number(&offered.id))
                    && behind.is_none_or(|at| number(&offered.id) < number_of(at))
            };
            is_better && is_free && (offered.origin <= Origin::Game || is_between())
        };
        // The ids of the game first: they say where the others belong.
        let of_the_game = |at: &usize| {
            let offered = rows[*at].offered.as_ref();
            offered.is_some_and(|offered| offered.origin <= Origin::Game)
        };
        let at = (0..rows.len())
            .filter(of_the_game)
            .find(can_take)
            .or_else(|| (0..rows.len()).find(can_take))?;
        Some((at, self.rows[at].offered.take()?))
    }

    /// What the game gave always rises.
    fn put_in_order(&mut self) {
        let doubts = self.rows.split_off(self.pulls());
        let ids: Vec<(&str, Origin)> = self.rows.iter().map(Kept::id).collect();
        if let Some(order) = second::as_the_games_ids_rise(&ids) {
            let mut rows: Vec<Option<Kept>> = std::mem::take(&mut self.rows)
                .into_iter()
                .map(Some)
                .collect();
            self.rows = order.into_iter().filter_map(|at| rows[at].take()).collect();
            self.is_sure = self.rows.iter().all(|kept| kept.id().1 <= Origin::Game);
        }
        self.rows.extend(doubts);
    }

    /// The rows of the second as they are saved, in their order, and the ids of the pulls that are new.
    pub fn numbered(self, owner: Owner<'_>, second: (&str, &str)) -> (Vec<Stored>, Vec<String>) {
        let rows = self.rows.into_iter();
        let rows: Vec<_> = rows.map(|kept| (kept.placed, kept.is_new)).collect();
        let (mut after, mut added) = (Vec::with_capacity(rows.len()), Vec::new());
        for (mut row, is_new) in stored::numbered(owner, second, rows, self.is_sure) {
            row.is_proven = self.are_proven;
            if is_new && !row.maybe_twice {
                added.push(row.id.clone());
            }
            after.push(row);
        }
        (after, added)
    }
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

/// Whether these are all pulls of their second, as a list that had every one of them says.
fn are_proven(rows: &[Placed]) -> bool {
    [1, TEN].contains(&rows.len()) && rows.iter().all(|placed| placed.row.is_proven)
}

fn count_of(rows: &[Placed], item: &Item) -> usize {
    let same = rows
        .iter()
        .filter(|other| is_one_item(&other.row.item, item));
    same.count()
}

/// The rows of a second that may be another one of it once more.
struct Doubts {
    saved: Vec<Placed>,
    new: Vec<Placed>,
    /// The ids of the saved ones that turned out to be a pull of their own. From now on they count.
    shown: HashSet<String>,
}

impl Doubts {
    /// Takes them out of both sides. What the other side shows to be a pull of its own goes to the others.
    fn of(saved: &mut Vec<Placed>, rows: &mut Rows) -> Self {
        let new = &mut rows.list;
        let is_one = |placed: &Placed| !placed.row.maybe_twice;
        let take = |rows: &mut Vec<Placed>| {
            let (pulls, doubts) = std::mem::take(rows).into_iter().partition(is_one);
            *rows = pulls;
            doubts
        };
        let mut doubts = Self {
            saved: take(saved),
            new: take(new),
            shown: HashSet::new(),
        };
        for row in &*new {
            // Neighbours can have one rounded id.
            let has_its_id = |other: &Placed| {
                row.origin <= Origin::Game
                    && other.origin <= Origin::Game
                    && other.row.id == row.row.id
            };
            if let Some(at) = doubts.saved.iter().position(has_its_id) {
                let mut shown = doubts.saved.remove(at);
                shown.row.maybe_twice = false;
                doubts.shown.insert(shown.row.id.clone());
                saved.push(shown);
            }
        }
        let mut left = Vec::new();
        for mut row in std::mem::take(&mut doubts.new) {
            let item = &row.row.item;
            if count_of(saved, item) > count_of(new, item) {
                row.row.maybe_twice = false;
                new.push(row);
                rows.is_sure = false; // its place among them is not known
            } else {
                left.push(row);
            }
        }
        doubts.new = left;
        // A file has those again that were saved when it was written. Only what it has more of is new.
        let mut left: Vec<Placed> = Vec::new();
        for (at, row) in doubts.new.iter().enumerate() {
            let item = &row.row.item;
            let known = count_of(saved, item) + count_of(&doubts.saved, item);
            let said = count_of(new, item);
            let so_far = said + count_of(&doubts.new[..at], item);
            if so_far >= known.max(said) + count_of(&left, item) {
                left.push(row.clone());
            }
        }
        doubts.new = left;
        // Without another pull there is nothing it can be once more.
        if saved.is_empty() && new.is_empty() {
            for (from, to) in [(&mut doubts.saved, saved), (&mut doubts.new, new)] {
                for mut placed in from.drain(..) {
                    placed.row.maybe_twice = false;
                    to.push(placed);
                }
            }
        }
        doubts
    }

    /// Of two rows that are taken for one pull but can be two, the one that does not stand for it: the better one does.
    /// `None` when an id that both have says that they are one. A rounded one does not: neighbours share it.
    fn between<'p>(saved: &'p Placed, new: &'p Placed) -> Option<&'p Placed> {
        let is_one_pulls = new.origin <= Origin::Game || new.origin == Origin::Own;
        if is_one_pulls && saved.row.id == new.row.id {
            None
        } else if new.origin < saved.origin {
            Some(saved)
        } else {
            Some(new)
        }
    }

    /// The saved one that a new pull can have been all along. There may be one more of its item, and this is one more.
    fn take(&mut self, pull: &Placed) -> Option<Placed> {
        let can_be = |other: &Placed| {
            let [a, b] = [other, pull].map(|placed| (placed.origin, placed.row.id.as_str()));
            is_one_item(&other.row.item, &pull.row.item) && pull_id::can_be_one_pull(a, b)
        };
        let at = self.saved.iter().position(can_be)?;
        let mut found = self.saved.remove(at);
        found.row.maybe_twice = false;
        Some(found)
    }

    fn add(&mut self, other: &Placed) {
        let mut other = other.clone();
        other.row.maybe_twice = true;
        other.row.source = other.row.source.min(Source::WholeId);
        self.new.push(other);
    }

    /// Rows that are a pull of their own in one of several ways to compare two lists. Every item is there so often at
    /// least, whether it was saved like that before or comes now.
    fn leave_open<'p>(&mut self, rows: impl Iterator<Item = &'p Placed>) {
        let mut so_far: Vec<Placed> = Vec::new();
        for row in rows {
            let item = &row.row.item;
            so_far.push(row.clone());
            if count_of(&self.saved, item) + count_of(&self.new, item) < count_of(&so_far, item) {
                self.add(row);
            }
        }
    }

    /// Keeps as many of each item as can be missing in the second, the saved ones first. A file has those again that it
    /// was written with. Returns how many saved ones go.
    fn keep(&mut self, missing: usize) -> usize {
        let before = self.saved.len();
        let mut kept: Vec<Placed> = Vec::new();
        for row in std::mem::take(&mut self.saved) {
            if count_of(&kept, &row.row.item) < missing {
                kept.push(row);
            }
        }
        self.saved = kept;
        let mut kept: Vec<Placed> = Vec::new();
        for row in std::mem::take(&mut self.new) {
            let item = &row.row.item;
            if count_of(&kept, item) + count_of(&self.saved, item) < missing {
                kept.push(row);
            }
        }
        self.new = kept;
        before - self.saved.len()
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

    fn has_every_name(&self, item: &Item) -> bool {
        self.names.has_every_name_of(self.owner.game, &item.item_id)
    }

    fn row<'b>(&self, placed: &'b Placed, origin: Origin) -> second::Row<'b> {
        second::Row {
            id: &placed.row.id,
            origin,
            item: &placed.row.item,
            is_known: self.is_known(&placed.row.item),
            has_every_name: self.has_every_name(&placed.row.item),
        }
    }

    fn side<'b>(&self, rows: &'b [Placed], is_sure: bool) -> Side<'b> {
        let rows = rows.iter().map(|placed| self.row(placed, placed.origin));
        Side {
            rows: rows.collect(),
            is_sure,
        }
    }

    /// `taken` has the ids of all pulls of other seconds, and after it those of this one too.
    pub fn meet(
        &self,
        mut saved: Vec<Placed>,
        mut new: Rows,
        from: From,
        taken: &mut HashSet<String>,
    ) -> Met {
        // A backup can carry proof to a new history. The word "proven" alone
        // cannot settle a doubt already saved on this PC.
        let restoring = saved.is_empty();
        let mut doubts = Doubts::of(&mut saved, &mut new);
        let (order, saved_is_sure) = stored::order_of(&saved);
        if !order.is_sorted() {
            let mut rows: Vec<Option<Placed>> = saved.into_iter().map(Some).collect();
            saved = order.iter().filter_map(|at| rows[*at].take()).collect();
        }
        let is_complete = from == From::Game { is_complete: true };
        let most = if is_complete { new.list.len() } else { TEN };
        if new.is_one_list
            && !new.is_sure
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
            mut copies,
            again,
            open,
            late,
        } = compared;
        // A list with every pull of the second has shown that none of them is another one by a second name.
        if are_proven(&saved) {
            copies.clear();
        }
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
        // More rows are saved than there were pulls, and a list of ten says which are the copies: those it does not have.
        // When it has another pull instead, both can be right, unless the row can be the pull of another one.
        let beyond: Vec<usize> = (0..saved.len())
            .filter(|x| stays[*x] && !saved_of.contains(&Some(*x)))
            .collect();
        let has_all = saved_of.iter().all(Option::is_some) && saved_of.len() == TEN;
        let is_whole = new.is_one_list && new.list.len() == TEN && again.is_empty();
        if from == From::File && (has_all || is_whole) {
            for x in beyond {
                let row = &saved[x];
                let is_it = |other: &Placed| same_item(&other.row.item, &row.row.item);
                let can_be_another = || {
                    let is_another = |(at, other): (usize, &Placed)| {
                        let ids =
                            [row, other].map(|placed| (placed.origin, placed.row.id.as_str()));
                        at != x
                            && stays[at]
                            && is_it(other)
                            && pull_id::can_be_one_pull(ids[0], ids[1])
                    };
                    !saved_is_sure && saved.iter().enumerate().any(is_another)
                };
                if !row.row.source.is_official()
                    && new.list.iter().any(is_it)
                    && (has_all || can_be_another())
                {
                    stays[x] = false;
                    met.repeats += 1;
                }
            }
        }
        let from_a_whole_list = |placed: &Placed| placed.row.source == Source::CompleteList;
        let is_ruled_out = from == From::File && saved.iter().any(from_a_whole_list);
        // Ten pulls with ten ids of the game are all there were. A list without such ids that has some of them, each as
        // often as the others, has them more than once. One that says anything else contradicts them, and nothing shows
        // which of the two is right.
        let is_part_of_them = from == From::File
            && saved.len() == TEN
            && saved.iter().all(|placed| placed.origin <= Origin::Game)
            && has_them_more_than_once(&new.list, &saved);
        // The limit is for files only. A refresh advances its mark past every
        // record here, so even a second filled by a file must take them all.
        let mut room = match from {
            From::File => {
                MOST_IN_A_SECOND.saturating_sub(stays.iter().filter(|stays| **stays).count())
            }
            From::Game { .. } => new.list.len(),
        };
        let mut takes_part = Vec::with_capacity(new.list.len());
        for (y, known) in saved_of.iter().enumerate() {
            if again.contains(&y) {
                continue;
            }
            if known.is_none() && (is_ruled_out || is_part_of_them) {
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
        // Nobody knows an order, but one list has every pull. Whichever way it goes, that is the better guess.
        let has_every_pull = left.iter().all(|x| saved_of.contains(&Some(*x)));
        let is_the_same_list = || {
            let same =
                |(x, y): (&usize, &usize)| is_one_item(&saved[*x].row.item, &new.list[*y].row.item);
            left.len() == takes_part.len()
                && (left.iter().zip(&takes_part).all(same)
                    || left.iter().zip(takes_part.iter().rev()).all(same))
        };
        let is_a_better_guess = new.is_one_list
            && !(new.is_sure || saved_is_sure)
            && has_every_pull
            && !is_the_same_list();
        let (order, is_sure) = if is_a_better_guess {
            let entry = |y: &usize| saved_of[*y].map_or(Entry::New(*y), Entry::Saved);
            (takes_part.iter().map(entry).collect(), false)
        } else if is_the_beginning {
            let new = takes_part.iter().map(|y| Entry::New(*y));
            let is_sure = takes_part.is_empty() && saved_is_sure;
            (
                new.chain(left.iter().map(|x| Entry::Saved(*x))).collect(),
                is_sure,
            )
        } else {
            let saved_rows = &saved;
            // Two lists that contradict each other show no order.
            let saved = (left.as_slice(), saved_is_sure && open.is_empty());
            let new_rows = (takes_part.as_slice(), new.is_sure);
            let (mut order, mut is_sure) = second::arrange(saved, new_rows, &saved_of);
            if !is_sure {
                // From now on the saved order is not sure, and the same list once more must not find another one.
                (order, _) = second::arrange((saved.0, false), new_rows, &saved_of);
            }
            let item = |entry: &Entry| match entry {
                Entry::Saved(x) => &saved_rows[*x].row.item,
                Entry::New(y) => &new.list[*y].row.item,
            };
            // The ids of the game rise, whatever a list says. One that adds no pull, and has them the other way round, moves
            // nothing.
            let id_of_the_game = |entry: &Entry| match entry {
                Entry::Saved(x) if saved_rows[*x].origin <= Origin::Game => {
                    saved_rows[*x].row.id.parse::<i64>().ok()
                }
                _ => None,
            };
            let has_a_new_one = order.iter().any(|entry| matches!(entry, Entry::New(_)));
            if !has_a_new_one && !order.iter().filter_map(id_of_the_game).is_sorted() {
                order = left.iter().map(|x| Entry::Saved(*x)).collect();
                is_sure &= saved_is_sure;
            }
            // Between equal pulls another place can do as well.
            let is_the_only_one = late.is_none_or(|late| {
                let (other, is_sure) = second::arrange(saved, new_rows, &late);
                let mut both = order.iter().map(item).zip(other.iter().map(item));
                is_sure && both.all(|(a, b)| is_one_item(a, b))
            });
            (order, is_sure && is_the_only_one)
        };
        // Whether one of the two sides has them all, so that they are in the order it has.
        let is_one_list =
            has_every_pull || !order.iter().any(|entry| matches!(entry, Entry::New(_)));
        // A file that lacks one of two equal pulls does not say which one it has. Its rounded id would be that of the wrong
        // one half of the time, and contradict the next source. An id as the game gave it is worth more than that: it
        // is the pull, wherever it stands, for every source that has it too.
        let can_be = |at: usize, row: usize| {
            let y = takes_part[row];
            let (pull, is_known) = match order[at] {
                Entry::New(other) => (&new.list[other], other == y),
                Entry::Saved(x) => (&saved[x], saved_of[y] == Some(x)),
            };
            let [a, b] = [pull, &new.list[y]].map(|placed| (placed.origin, placed.row.id.as_str()));
            (is_known || is_one_item(&pull.row.item, &new.list[y].row.item))
                && pull_id::can_be_one_pull(a, b)
        };
        let is_certain = if from == From::File && saved_is_sure && new.is_sure {
            second::only_one_can_be_it(order.len(), takes_part.len(), can_be)
        } else {
            let row_of = |entry: &Entry| {
                takes_part.iter().position(|y| match entry {
                    Entry::New(other) => other == y,
                    Entry::Saved(x) => saved_of[*y] == Some(*x),
                })
            };
            let row_of: Vec<Option<usize>> = order.iter().map(row_of).collect();
            second::list_has_all_it_can_be(takes_part.len(), &row_of, can_be)
        };
        let is_certain = |y: usize| {
            let row = takes_part.iter().position(|other| *other == y);
            row.is_none_or(|row| is_certain[row])
        };
        // Marked rows that are one of the new pulls.
        let mut pairs: Vec<(Placed, usize)> = Vec::new();
        // A file holds all these seconds until the ids settle. Most contain
        // just one pull, and a Kept is large enough that spare slots matter.
        met.rows.reserve_exact(order.len());
        for entry in order {
            let mut kept = match entry {
                Entry::New(y) => {
                    let marked = doubts.take(&new.list[y]);
                    let kept = if from == From::File {
                        self.with_what_a_file_says(marked.as_ref(), &new.list[y], true)
                    } else {
                        None
                    };
                    pairs.extend(marked.map(|row| (row, y)));
                    kept.unwrap_or_else(|| Kept::just(new.list[y].clone()))
                }
                Entry::Saved(x) => match saved_of.iter().position(|known| *known == Some(x)) {
                    None => Kept::just(saved[x].clone()),
                    Some(y) if from == From::File => {
                        let row = &new.list[y];
                        let kept = self.with_what_a_file_says(Some(&saved[x]), row, is_certain(y));
                        met.contradicting += usize::from(kept.is_none());
                        kept.unwrap_or_else(|| Kept::just(saved[x].clone()))
                    }
                    Some(y) => Kept::just(self.as_the_game_says(&saved[x].row, &new.list[y].row)),
                },
            };
            if kept.placed.origin != Origin::Record && taken.contains(&kept.placed.row.id) {
                kept.let_go();
            }
            kept.is_new = match entry {
                Entry::New(_) => true,
                Entry::Saved(x) => doubts.shown.contains(&saved[x].row.id),
            };
            met.rows.push(kept);
        }
        met.is_sure = is_sure;
        let ids = met.rows.iter().map(|kept| kept.placed.row.id.clone());
        taken.extend(ids.filter(|id| !id.is_empty()));
        met.put_in_order();
        met.take_ids(self.owner, taken);
        // Of a ten-pull that nobody has whole yet, the two sources can each have another pull of one item. An id of the game
        // shows as much when a pull of another second has it still.
        let of_the_second = met.rows.iter().map(|kept| {
            let offered = kept.offered.as_ref().map(|offered| offered.origin);
            let origin = kept.placed.origin;
            self.row(
                &kept.placed,
                offered.map_or(origin, |offered| offered.min(origin)),
            )
        });
        let mut at_least = second::at_least(&of_the_second.collect::<Vec<_>>());
        if new.is_one_list || new.is_sure {
            at_least = at_least.max(new.list.len() - again.len());
        }
        if saved_is_sure {
            at_least = at_least.max(left.len());
        }
        let has_more = !left.is_empty() && at_least > left.len() + pairs.len();
        if has_more && second::missing(at_least) > 0 {
            let known = saved_of.iter().enumerate();
            let known = known.filter_map(|(y, x)| Some((&saved[(*x)?], y)));
            for (saved, y) in known.chain(pairs.iter().map(|(row, y)| (row, *y))) {
                if let Some(other) = Doubts::between(saved, &new.list[y]) {
                    doubts.add(other);
                    // What only one side has got its place by the pulls that both have.
                    met.is_sure &= is_one_list;
                }
            }
        }
        let other = |y: &usize| Doubts::between(&saved[saved_of[*y]?], &new.list[*y]);
        doubts.leave_open(open.iter().filter_map(other));
        // One pull that is listed twice can be two of a ten-pull. A list with every pull of the second says that it is not.
        // That is saved with them, or a file that has one twice would mark it again, and two names that turn out to be one
        // item would. Five pulls listed twice look like ten.
        let pulls = met.rows.len();
        let is_whole = match pulls {
            1 => new.is_alone,
            TEN => {
                new.is_one_list
                    && new.list.len() == TEN
                    && again.is_empty()
                    && times_listed(&new.list) == 1
            }
            _ => false,
        };
        let has_as_many = |list: &[Placed]| list.len() == pulls && are_proven(list);
        met.are_proven = is_whole || has_as_many(&saved) || (restoring && has_as_many(&new.list));
        let is_settled = is_complete || is_ruled_out || met.are_proven;
        let room = if is_settled {
            0
        } else {
            TEN.saturating_sub(at_least)
        };
        let listed = doubts.new.len();
        met.repeats += doubts.keep(room);
        if from == From::File {
            let room = MOST_IN_A_SECOND.saturating_sub(pulls + doubts.saved.len());
            met.too_many += doubts.new.len().saturating_sub(room);
            doubts.new.truncate(room);
        }
        met.doubts = doubts.new.len();
        met.refused += if is_ruled_out { listed } else { 0 };
        let saved = doubts.saved.into_iter().map(|placed| (placed, false));
        for (placed, is_new) in saved.chain(doubts.new.into_iter().map(|placed| (placed, true))) {
            let mut kept = Kept {
                is_new,
                ..Kept::just(placed)
            };
            // It may be no pull of its own, so another one with this id keeps it.
            let id = &kept.placed.row.id;
            if !id.is_empty() && !taken.insert(id.clone()) {
                kept.let_go();
            }
            met.rows.push(kept);
        }
        met
    }

    /// The pull that a file has as `new`: with what is saved of it, and what the file adds. `None` when the file has another
    /// item under the id the game gave. It does not get the id yet; that is offered, unless the file cannot say whether it
    /// is this one of several equal pulls. A rounded id would be that of another one then.
    fn with_what_a_file_says(
        &self,
        saved: Option<&Placed>,
        new: &Placed,
        is_certain: bool,
    ) -> Option<Kept> {
        let offered = (new.origin.is_the_games() && (is_certain || new.origin <= Origin::Game))
            .then(|| Offered {
                id: new.row.id.clone(),
                origin: new.origin,
                source: new.row.source,
            });
        let mut kept = match saved {
            Some(saved) => Kept::just(self.with_gaps_filled(saved, new)?),
            None => Kept::just(new.clone()),
        };
        if saved.is_none() && offered.is_some() {
            kept.let_go();
        }
        kept.offered = offered;
        Some(kept)
    }

    /// A saved pull with what a file adds to it: an item nobody could name, a rarity in place of one that was only
    /// worked out, a banner id and a rerun channel. `None` when the file has another item under the id the game gave.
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
        // What the game has listed is no other item, whatever two rows were taken for one pull. Only its own whole id
        // proves that they are, and then a known name may be the one of the new item in English.
        let can_be_named = !saved.row.source.is_official()
            || (saved.row.id == new.row.id
                && new.origin <= Origin::Game
                && !self.has_every_name(there)
                && can_be_one_item(here, there));
        let is_better = (self.is_known(there) && can_be_named)
            || (says(there) > says(here) && same_item(here, there));
        if !self.is_known(here) && is_better {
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
        if !saved.row.source.is_official()
            && is_rerun_gacha_type(game.as_str(), &new.row.wish_type)
            && shared_wish_type(game.as_str(), &saved.row.wish_type)
                == shared_wish_type(game.as_str(), &new.row.wish_type)
        {
            after.row.wish_type.clone_from(&new.row.wish_type);
        }
        if after.row.wish_type == new.row.wish_type {
            after.row.channel_is_known |= new.row.channel_is_known;
        }
        if saved.row.gacha_id.is_empty() {
            after.row.gacha_id.clone_from(&new.row.gacha_id);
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
        // Two server lists may use the ordinary number for a rerun. Only a
        // rerun the server itself named can overrule its ordinary number.
        if saved.source.is_official()
            && shared_wish_type(game, &saved.wish_type) == shared_wish_type(game, &record.wish_type)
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
        // Nor how rare the item is.
        if record.item.rank_from == RankFrom::Nobody && same_item(&saved.item, &record.item) {
            (row.item.rank, row.item.rank_from) = (saved.item.rank, saved.item.rank_from);
        }
        row.source = saved.source.max(record.source);
        Placed {
            row,
            origin: Origin::Record,
        }
    }
}

/// How many times a list can have each of its pulls: twice when every item is there an even number of times. Ids of the
/// game show that each is a pull of its own.
fn times_listed(list: &[Placed]) -> usize {
    if list.iter().any(|row| row.origin <= Origin::Game) {
        return 1;
    }
    list.iter().fold(0, |times, row| {
        greatest_common_divisor(times, count_of(list, &row.row.item))
    })
}

/// Whether a list has some of these pulls, every one of them more than once.
fn has_them_more_than_once(list: &[Placed], pulls: &[Placed]) -> bool {
    let times = times_listed(list);
    let is_there = |row: &Placed| {
        let item = &row.row.item;
        count_of(list, item) / times <= count_of(pulls, item)
    };
    times > 1 && list.iter().all(is_there)
}
