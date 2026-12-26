//! What the versions before data version 6 made of a history, for the upgrade and for the files they wrote: pulls that are
//! there twice, times on two clocks, and an order inside a ten-pull that follows from whatever ids the rows have.
//!
//! From 0.0.4 on they compared a row that came with an id they did not know with the saved ones of its second: the same
//! wish type, rarity and name meant the same pull. So two rows they kept that are alike in all of these are two pulls,
//! as in a ten-pull with the same weapon twice. A row that differs in one of them, although it is the same item, came
//! from a source with another clock, another language, another channel number or another idea of the rarity: that is one
//! pull, saved once more. When both sources show the order of the ten-pull, it has to fit as well. And there have to be
//! ten: of a ten-pull that no source had whole, what looks like a copy can be one of those that are missing.

use super::{
    clocks,
    items::copies_among,
    second::{self, Entry, TEN},
};
use crate::{
    identity::{Item, Names, Number, RankFrom, fold, known, same_item},
    models::{Game, Kind, Pull, shared_wish_type},
    pull_id::{self, Form, Origin, Owner},
};
use std::cmp::Reverse;

/// New items of one ten-pull that two sources can have had two names for.
const MOST_NEW_ITEMS: usize = 3;
/// Ways to take names for one item that are tried in one second. A damaged history can have any number of names.
const MOST_TO_TRY: usize = 200;

/// What older versions compared, as a row has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spelled {
    time: String,
    wish_type: String,
    rank: u8,
    name: String,
}

impl Spelled {
    /// For a row as it was written, before anything about it is put right, with the rarity it said.
    pub fn of(pull: &Pull, rank: u8) -> Self {
        let words = pull.name.split_whitespace().collect::<Vec<_>>().join(" ");
        Self {
            time: pull.time.clone(),
            wish_type: pull.gacha_type.trim().to_owned(),
            rank,
            // Without a name they went by the number of the item.
            name: if words.is_empty() {
                pull.item_id.trim().to_lowercase()
            } else {
                words.to_lowercase()
            },
        }
    }
}

/// What the item number of a row says that an older version saved.
#[derive(Debug, Clone, Default)]
pub struct Checked {
    /// Whether it is certain which item the row is.
    pub is_certain: bool,
    /// The item with the number, when the row has the name of another one. A pull of it had the same id, and older
    /// versions only filled its number into the row that was there.
    pub also: Option<Item>,
}

impl Checked {
    /// A row that nothing speaks against.
    pub fn certain() -> Self {
        Self {
            is_certain: true,
            also: None,
        }
    }
}

/// Takes the item number off a row of an older version when it belongs to another item than the name.
pub fn check_the_number(names: &Names, game: Game, pull: &mut Pull) -> Checked {
    let number = names.number_beside_the_name(game, pull);
    let also = (number != Number::Fits)
        .then(|| names.get(game, pull.item_id.trim()))
        .flatten()
        .map(known);
    if number == Number::OfAnother {
        pull.item_id.clear();
    }
    Checked {
        is_certain: number != Number::Unproven,
        also,
    }
}

/// A row an older version saved, with what is known about it now.
#[derive(Debug, Clone)]
pub struct OldRow {
    pub pull: Pull,
    pub spelled: Spelled,
    pub item: Item,
    /// See [`Checked`]. When the item is not certain, only the names count.
    pub checked: Checked,
    /// Whether the others of its second show that the id is the one the game gave, although it looks rounded.
    pub has_its_id: bool,
    /// See [`Stored::maybe_twice`](super::stored::Stored::maybe_twice).
    pub maybe_twice: bool,
}

impl OldRow {
    /// Whether the catalog does not know the item.
    fn is_new(&self) -> bool {
        self.item.rank_from != RankFrom::Game
    }

    fn is_one_item_with(&self, other: &Self) -> bool {
        if self.checked.is_certain && other.checked.is_certain {
            same_item(&self.item, &other.item)
        } else {
            fold(&self.spelled.name) == fold(&other.spelled.name)
        }
    }
}

/// Which rule an older version had for a pull that was there already.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joined {
    /// Rows that are alike in what [`Spelled`] holds were made one.
    WhatIsSpelledAlike,
    /// The same, but a pull whose id was there already found no row that was like it. A tool can have rounded the id of
    /// its neighbour to that id. Then the older versions took the neighbour for the pull, and saved it once more with
    /// its real id.
    UnlessItsIdWasTaken,
    /// The first versions compared nothing: they saved a Paimon.moe file beside the game's list, and every pull of both
    /// is there twice.
    Nothing,
}

/// Second copies of pulls in an older history.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Copies {
    pub dropped: usize,
    /// So many of the rows that stay may be copies, and nothing shows whether they are, or which ones.
    pub kept: usize,
    /// Pulls the older version had left out, of which the row of another pull still has the number.
    pub brought_back: usize,
}

impl std::ops::AddAssign for Copies {
    fn add_assign(&mut self, more: Self) {
        self.dropped += more.dropped;
        self.kept += more.kept;
        self.brought_back += more.brought_back;
    }
}

/// Puts the pulls of one account in the order they were made in, each once, on the clock of `owner`, and with ids that
/// keep the order. `clocks` are the others that some of its times can be on. Returns the rows with the copies there were.
pub fn settle(
    owner: Owner<'_>,
    clocks: &[i32],
    mut rows: Vec<OldRow>,
    joined: Joined,
) -> (Vec<OldRow>, Copies) {
    put_on_one_clock(owner, clocks, &mut rows);
    rows.sort_by(|a, b| {
        let pool = |row: &'_ OldRow| {
            shared_wish_type(owner.game.as_str(), &row.pull.gacha_type).to_owned()
        };
        let in_time = a.pull.time.cmp(&b.pull.time);
        in_time.then_with(|| pool(a).cmp(&pool(b)))
    });
    let form = Form::of(owner);
    let mut settled = Vec::with_capacity(rows.len());
    let mut copies = Copies::default();
    let mut rows = rows.into_iter().peekable();
    while let Some(first) = rows.next() {
        let pool = shared_wish_type(owner.game.as_str(), &first.pull.gacha_type).to_owned();
        let time = first.pull.time.clone();
        let mut second = vec![first];
        while let Some(next) = rows.next_if(|row| {
            row.pull.time == time
                && shared_wish_type(owner.game.as_str(), &row.pull.gacha_type) == pool
        }) {
            second.push(next);
        }
        let (second, of_it) = settle_second(owner, &form, (&time, &pool), second, joined);
        copies += of_it;
        settled.extend(second);
    }
    (settled, copies)
}

/// Older versions left every time as its source had it. A pull whose id shows that it is right on another clock than
/// the account's is moved.
fn put_on_one_clock(owner: Owner<'_>, clocks: &[i32], rows: &mut [OldRow]) {
    // Without one that is right here, nothing shows how the ids of this account begin.
    if !rows
        .iter()
        .any(|row| owner.is_of_the_hour(&row.pull.id, &row.pull.time))
    {
        return;
    }
    for other in clocks.iter().copied().filter(|other| *other != owner.zone) {
        rows.sort_by(|a, b| a.pull.time.cmp(&b.pull.time));
        let pulls: Vec<_> = rows
            .iter()
            .map(|row| {
                let pull = &row.pull;
                (
                    pull.id.as_str(),
                    pull.gacha_type.as_str(),
                    pull.time.as_str(),
                )
            })
            .collect();
        let on_the_other = clocks::are_on_the_other_clock(owner, other, &pulls);
        let by = i64::from(owner.zone - other) * 3_600;
        for (row, moves) in rows.iter_mut().zip(on_the_other) {
            let pull = &mut row.pull;
            if moves == Some(true)
                && let Some((id, time)) =
                    clocks::moved(owner, by, (&pull.id, &pull.gacha_type, &pull.time))
            {
                (pull.id, pull.time) = (id, time);
            }
        }
    }
}

/// Whether two rows of a second can be one pull that two sources had.
fn can_be_one((a, x): (&OldRow, Origin), (b, y): (&OldRow, Origin), joined: Joined) -> bool {
    a.is_one_item_with(b) && are_two_sources((a, x), (b, y), joined)
}

/// The same as far as the item does not matter.
fn are_two_sources((a, x): (&OldRow, Origin), (b, y): (&OldRow, Origin), joined: Joined) -> bool {
    let are_two = match joined {
        Joined::WhatIsSpelledAlike => a.spelled != b.spelled,
        Joined::UnlessItsIdWasTaken => {
            a.spelled != b.spelled || (x.is_the_games() && y.is_the_games())
        }
        Joined::Nothing => (x == Origin::Own) != (y == Origin::Own),
    };
    are_two && pull_id::can_be_one_pull((x, &a.pull.id), (y, &b.pull.id))
}

/// Whether two rows can be one item because nobody knows one of the names yet.
fn can_be_a_new_item(a: &OldRow, b: &OldRow) -> bool {
    let has_a_number = |row: &OldRow| row.checked.is_certain && !row.item.item_id.is_empty();
    (a.is_new() || b.is_new())
        && !a.is_one_item_with(b)
        && !(has_a_number(a) && has_a_number(b))
        && second::looks_alike(&a.item, &b.item)
}

/// One real id in a hundred looks as if a tool had rounded it. It is whole when the others of its second are, and none of
/// them can be the pull it was rounded from. Two of ten happen, but more than two are what a tool left. Only those of a
/// UID that ends in two zeros look so all the time.
fn believe_what_the_others_show(
    owner: Owner<'_>,
    rows: &mut [OldRow],
    origins: &mut [Origin],
    joined: Joined,
) {
    let unclear: Vec<usize> = (0..rows.len())
        .filter(|at| origins[*at] == Origin::Unclear)
        .collect();
    let whole = origins
        .iter()
        .filter(|origin| **origin == Origin::Game)
        .count();
    let is_a_surprise = |at: &&usize| !owner.ends_like_the_uid(&rows[**at].pull.id);
    let enough = match unclear.iter().filter(is_a_surprise).count() {
        0 | 1 => unclear.len().max(2),
        2 => unclear.len().max(8),
        _ => return,
    };
    if unclear.is_empty() || whole + unclear.len() > TEN || whole < enough {
        return;
    }
    let is_another_too = |x: usize| {
        (0..rows.len()).any(|y| {
            x != y
                && origins[y].is_the_games()
                && can_be_one((&rows[x], origins[x]), (&rows[y], origins[y]), joined)
        })
    };
    let shown: Vec<usize> = unclear
        .into_iter()
        .filter(|x| !is_another_too(*x))
        .collect();
    for at in shown {
        origins[at] = Origin::Game;
        rows[at].has_its_id = true;
    }
}

/// Older versions filled the number of a pull into another one that had the same id. That only happened with ids that are
/// none of the game's, or have been rounded. A name nobody knows there is that of a new item, although its number is one
/// the catalog knows.
fn trust_the_names(rows: &mut [OldRow], origins: &[Origin]) {
    for (row, origin) in rows.iter_mut().zip(origins) {
        let name = row.pull.name.trim();
        let is_named_by_its_number = !row.checked.is_certain && row.item.name != name;
        if is_named_by_its_number && *origin > Origin::Game {
            row.pull.item_id.clear();
            row.item = Item {
                item_id: String::new(),
                name: name.to_owned(),
                kind: row.item.kind.clone(),
                rank: row.item.rank,
                rank_from: RankFrom::File,
                lang: row.pull.lang.trim().to_owned(),
            };
        }
    }
}

/// A tool that rounds can give the pull before or behind another one its id. Older versions then left out the second of
/// the two. When it came with the number of its item, that was filled into the row of the first, which so has the name
/// of one pull and the number of the other. Both were made: the one with the number is brought back. Returns how many.
fn find_the_pulls_whose_id_was_taken(rows: &mut Vec<OldRow>, origins: &mut Vec<Origin>) -> usize {
    let mut found = 0;
    for at in 0..rows.len() {
        // The numbers of tools begin again in every file, so there the other pull can have been made at any time.
        if origins[at] != Origin::Unclear {
            continue;
        }
        let Some(item) = rows[at].checked.also.clone() else {
            continue;
        };
        let game = Game::parse(&rows[at].pull.game).unwrap_or(Game::Hk4e);
        let kind = Kind::parse(&item.kind).map(|kind| kind.game_word(game));
        let other = OldRow {
            pull: Pull {
                item_id: item.item_id.clone(),
                name: item.name.clone(),
                item_type: kind.unwrap_or(&item.kind).into(),
                rank_type: item.rank,
                lang: item.lang.clone(),
                ..rows[at].pull.clone()
            },
            item,
            checked: Checked::certain(),
            ..rows[at].clone()
        };
        let id = |y: usize| (origins[y], rows[y].pull.id.as_str());
        let is_there_again = (0..rows.len()).any(|y| {
            y != at
                && origins[y].is_the_games()
                && rows[y].is_one_item_with(&rows[at])
                // A name nobody knows can be another spelling of the item with the number.
                && rows[y].checked.also != rows[at].checked.also
                && pull_id::can_be_one_pull(id(y), id(at))
        });
        if is_there_again {
            // The next file did not find the first pull any more, and saved it once more with another id.
            rows[at] = other;
            found += 1;
        } else if rows[at].checked.is_certain
            && (2..TEN).contains(&rows.len())
            && !rows.iter().any(|row| row.is_one_item_with(&other))
        {
            rows.push(other);
            origins.push(Origin::Unclear);
            found += 1;
        }
    }
    found
}

/// The rows of a second that are one pull; the first one stays.
type OnePull = Vec<usize>;

/// Returns the rows that stay, and what became of the others.
fn settle_second(
    owner: Owner<'_>,
    form: &Form<'_>,
    second: (&str, &str),
    rows: Vec<OldRow>,
    joined: Joined,
) -> (Vec<OldRow>, Copies) {
    let mut rows = rows;
    let mut origins: Vec<Origin> = rows
        .iter()
        .map(|row| form.origin(&row.pull.id, &row.pull.gacha_type, &row.pull.time))
        .collect();
    believe_what_the_others_show(owner, &mut rows, &mut origins, joined);
    trust_the_names(&mut rows, &origins);
    let before = rows.len();
    let brought_back = find_the_pulls_whose_id_was_taken(&mut rows, &mut origins);
    let (all, has_two_with_one_id) = (rows.len(), rows.len() > before);
    if rows.len() == 1 && origins[0] != Origin::Own {
        // Nearly all of them.
        let rows = if origins[0] == Origin::None {
            with_ids(
                owner,
                second,
                rows,
                &origins,
                (vec![vec![0]], true),
                Vec::new(),
            )
        } else {
            rows
        };
        return (rows, Copies::default());
    }
    let (mut together, mut fewest) = with_as_few_as_there_were(&rows, &origins, joined);
    if joined != Joined::Nothing {
        for at in whose_id_was_taken(&together, &rows, &origins)
            .into_iter()
            .rev()
        {
            let pull = together.pulls.remove(at);
            together.open.push(best_row(&pull, &rows, &origins));
        }
        fewest = fewest.min(together.len());
    }
    let Together {
        mut pulls,
        mut is_sure,
        open: mut doubts,
        ..
    } = together;
    let of_another_file = that_no_file_had_beside_another(&mut pulls, &rows, &origins);
    if pulls.len() > 1 {
        let fewest = fewest.saturating_sub(of_another_file.len());
        doubts.extend(that_can_be_missing(
            &mut pulls,
            &rows,
            &doubts,
            second::missing(fewest),
        ));
    }
    doubts.extend(of_another_file);
    is_sure &= !have_taken_a_place(&mut rows, &mut origins, &pulls) && !has_two_with_one_id;
    let doubts: Vec<_> = doubts
        .into_iter()
        .map(|at| {
            let mut row = rows[at].clone();
            row.maybe_twice = true;
            let id = std::mem::take(&mut row.pull.id);
            (row, id, origins[at])
        })
        .collect();
    let open = doubts.len();
    let mut rows = with_ids(owner, second, rows, &origins, (pulls, is_sure), doubts);
    drop_the_numbers_of_two_names(&mut rows);
    let copies = Copies {
        dropped: all - rows.len(),
        kept: open.max(rows.len().saturating_sub(TEN)),
        brought_back,
    };
    (rows, copies)
}

/// Pulls in their order, and whether that is sure.
type InOrder = (Vec<OnePull>, bool);

/// The rows of a second put together.
#[derive(Default)]
struct Together {
    pulls: Vec<OnePull>,
    /// Whether the order of the pulls is sure.
    is_sure: bool,
    /// Rows that are one of the pulls or one more, and nothing shows which.
    open: Vec<usize>,
    /// How many of the open rows are pulls of their own, whichever they are.
    more: usize,
}

impl Together {
    /// How many pulls there are.
    fn len(&self) -> usize {
        self.pulls.len() + self.more
    }

    /// There are no more than ten, so when all of them are certain, nothing is open.
    fn when_all_are_there(mut self) -> Self {
        if self.pulls.len() >= TEN {
            self.open.clear();
            self.more = 0;
        }
        self
    }
}

/// The pulls of a second, no more than ten if there is a way to have so few. The number is how many there are at least.
fn with_as_few_as_there_were(
    rows: &[OldRow],
    origins: &[Origin],
    joined: Joined,
) -> (Together, usize) {
    let new_items = NewItems::among(rows, origins);
    // Two lists of one ten-pull have it in one order. Some ids say nothing about that, so it counts only as long as there
    // are not too many.
    let ways = [usize::MAX, TEN].map(|most| {
        move |joined: Joined, one_item: &[Pair]| {
            put_together(rows, origins, joined, one_item, most).when_all_are_there()
        }
    });
    let mut is_open = false;
    for way in &ways {
        let together = way(joined, &[]);
        if together.len() <= TEN {
            // With two names of a new item for one, one more can be missing.
            let as_it_was = |one_item: &[Pair]| way(joined, one_item);
            let fewest = new_items.fewest(&as_it_was).min(together.len());
            return (together, fewest);
        }
        // There are more than ten rows for ten pulls. What explains it counts when nothing else does as well.
        let as_it_was = |one_item: &[Pair]| way(joined, one_item);
        let by_the_names = new_items.ten(&as_it_was, &new_items.of_new);
        let by_the_ids = (joined == Joined::WhatIsSpelledAlike)
            .then(|| way(Joined::UnlessItsIdWasTaken, &[]))
            .filter(|together| together.len() == TEN);
        match (by_the_names, by_the_ids) {
            (Some(names), Some(ids)) if new_items.items_of(&names) != new_items.items_of(&ids) => {
                is_open = true;
            }
            (Some(together), _) | (None, Some(together)) => return (together, TEN),
            (None, None) => {}
        }
    }
    // Only when nothing else explains the rows is an item that everybody knows taken for one with another name.
    for way in ways.iter().filter(|_| !is_open) {
        let as_it_was = |one_item: &[Pair]| way(joined, one_item);
        if let Some(together) = new_items.ten(&as_it_was, &new_items.of_all) {
            return (together, TEN);
        }
    }
    let together = ways[1](joined, &[]);
    let (pulls, is_sure) =
        without_what_is_too_much(together.pulls, rows, origins, together.is_sure);
    let together = Together {
        pulls,
        is_sure,
        ..together
    };
    (together.when_all_are_there(), TEN)
}

/// Rows with two names that can be one item.
type Pair = (usize, usize);

/// Puts the rows of a second together, with the names of these pairs taken for one.
type Way<'a> = &'a dyn Fn(&[Pair]) -> Together;

/// Two sources that had different names for a new item have each pull of it twice. Nobody knows which names are one item,
/// but when there are ten pulls with some of them taken for one, and more without, they are.
struct NewItems<'a> {
    rows: &'a [OldRow],
    origins: &'a [Origin],
    /// The first row of each name.
    names: Vec<usize>,
    /// Ways to take names for one, those with fewer names first. The catalog has every name of the items it knows, so
    /// here nobody knows either name.
    of_new: Vec<Vec<Pair>>,
    /// The same, also for an item that is known: a tool can have changed its name.
    of_all: Vec<Vec<Pair>>,
}

impl<'a> NewItems<'a> {
    fn among(rows: &'a [OldRow], origins: &'a [Origin]) -> Self {
        let is_new = |at: usize| rows[at].is_new();
        let mut names: Vec<usize> = Vec::new();
        // Nearly always there is none.
        let any = if (0..rows.len()).any(is_new) {
            rows.len()
        } else {
            0
        };
        for at in 0..any {
            let mut there = names.iter();
            if !there.any(|name| rows[*name].is_one_item_with(&rows[at])) {
                names.push(at);
            }
        }
        let mut pairs: Vec<Pair> = Vec::new();
        for (at, x) in names.iter().enumerate() {
            let others = names[at + 1..].iter();
            let alike = others.filter(|y| can_be_a_new_item(&rows[*x], &rows[**y]));
            pairs.extend(alike.map(|y| (*x, *y)));
        }
        let new = pairs.iter().copied();
        Self {
            rows,
            origins,
            names,
            of_new: together(
                &new.filter(|(x, y)| is_new(*x) && is_new(*y))
                    .collect::<Vec<_>>(),
            ),
            of_all: together(&pairs),
        }
    }

    /// The fewest pulls there can have been.
    fn fewest(&self, way: Way<'_>) -> usize {
        let counts = self.of_new.iter().map(|pairs| way(pairs).len());
        counts.min().unwrap_or(usize::MAX)
    }

    /// The ten pulls there were, with some of these names taken for one. `None` when that never leads to ten, or in two
    /// ways to different ones.
    fn ten(&self, way: Way<'_>, names: &[Vec<Pair>]) -> Option<Together> {
        let tens = names.iter().map(|pairs| (pairs.len(), way(pairs)));
        let mut tens = tens.filter(|(_, together)| together.len() == TEN);
        let (fewest, ten) = tens.next()?;
        let items = self.items_of(&ten);
        tens.take_while(|(more, _)| *more == fewest)
            .all(|(_, together)| self.items_of(&together) == items)
            .then_some(ten)
    }

    /// The items of the pulls, and those that are open.
    fn items_of(&self, together: &Together) -> Vec<usize> {
        let open: Vec<OnePull> = together.open.iter().map(|at| vec![*at]).collect();
        let item_of = |pull| {
            let name = best_name(pull, self.rows, self.origins);
            let is_it = |other: &usize| self.rows[*other].is_one_item_with(&self.rows[name]);
            self.names.iter().position(is_it).unwrap_or(usize::MAX)
        };
        let mut all: Vec<usize> = together.pulls.iter().chain(&open).map(item_of).collect();
        all.sort_unstable();
        all
    }
}

/// All ways to take some of the pairs together, each name in one of them at most, those with fewer pairs first.
fn together(pairs: &[Pair]) -> Vec<Vec<Pair>> {
    let mut all: Vec<Vec<Pair>> = Vec::new();
    let mut from = vec![Vec::new()];
    for _ in 0..MOST_NEW_ITEMS {
        let mut more = Vec::new();
        for set in &from {
            let has = |at: usize| set.iter().any(|(x, y)| *x == at || *y == at);
            let is_next = |pair: &&Pair| set.last().is_none_or(|last| *pair > last);
            for (x, y) in pairs.iter().filter(is_next) {
                if !has(*x) && !has(*y) {
                    more.push([set.as_slice(), &[(*x, *y)]].concat());
                }
            }
        }
        if all.len() + more.len() > MOST_TO_TRY {
            break;
        }
        all.extend(more.iter().cloned());
        from = more;
    }
    all
}

/// The row of a pull that says which item it is: one with an item somebody knows, and of those the one with the best id.
fn best_name(pull: &OnePull, rows: &[OldRow], origins: &[Origin]) -> usize {
    let order = |at: &usize| {
        let id = &rows[*at].pull.id;
        let is_new = rows[*at].is_new();
        (is_new, origins[*at], Reverse(id.len()), id.clone())
    };
    pull.iter().copied().min_by_key(order).unwrap_or_default()
}

/// The row whose id is worth most.
fn best_row(pull: &OnePull, rows: &[OldRow], origins: &[Origin]) -> usize {
    let order = |at: &usize| {
        let id = &rows[*at].pull.id;
        (origins[*at], Reverse(id.len()), id.clone())
    };
    pull.iter().copied().min_by_key(order).unwrap_or_default()
}

/// The pulls that the rows of a second are. `one_item` are rows with two names that are taken for one item. When there are
/// more than `most` in the order of the ids, the order does not count.
fn put_together(
    rows: &[OldRow],
    origins: &[Origin],
    joined: Joined,
    one_item: &[Pair],
    most: usize,
) -> Together {
    let row = |at: usize| (&rows[at], origins[at]);
    let can_be_one = |x: usize, y: usize| {
        let is = |at: usize, name: usize| rows[at].is_one_item_with(&rows[name]);
        let are_one_item = || {
            let mut pairs = one_item.iter();
            pairs.any(|(a, b)| (is(x, *a) && is(y, *b)) || (is(x, *b) && is(y, *a)))
        };
        can_be_one(row(x), row(y), joined)
            || (are_one_item() && are_two_sources(row(x), row(y), joined))
    };
    // The ids of the game, those of other tools and those of Wishtory sort the rows that have them. What a source with
    // two languages has twice among them is one pull at once.
    let of = |kind: fn(Origin) -> bool| -> Vec<OnePull> {
        let mut these: Vec<usize> = (0..rows.len()).filter(|at| kind(origins[*at])).collect();
        these.sort_by(|a, b| {
            pull_id::order(&rows[*a].pull.id).cmp(&pull_id::order(&rows[*b].pull.id))
        });
        let compared: Vec<_> = these
            .iter()
            .map(|at| (origins[*at], rows[*at].pull.id.as_str(), *at))
            .collect();
        let copies = copies_among(&compared, |a, b| can_be_one(*a, *b));
        let mut pulls: Vec<OnePull> = these.iter().map(|at| vec![*at]).collect();
        for (at, original) in copies.iter().enumerate() {
            if let Some(original) = original {
                let copy = std::mem::take(&mut pulls[at]);
                pulls[*original].extend(copy);
            }
        }
        pulls.retain(|pull| !pull.is_empty());
        pulls
    };
    let are_one = |a: &OnePull, b: &OnePull| {
        let mut pairs = a.iter().flat_map(|x| b.iter().map(move |y| (*x, *y)));
        pairs.all(|(x, y)| can_be_one(x, y))
    };
    // Numbers that follow each other are those of neighbours in one file. A pull that only the game's list has between two
    // of them was missing there too, and that says more than that an older version left it out.
    let follow = |a: &OnePull, b: &OnePull| {
        let number = |at: &usize| pull_id::order(&rows[*at].pull.id);
        a.iter().any(|x| {
            let (kind, before, _) = number(x);
            b.iter()
                .any(|y| (kind, before + 1) == (number(y).0, number(y).1))
        })
    };
    let as_rows = |pulls: &[OnePull]| -> Vec<second::Row<'_>> {
        let row = |pull: &OnePull| second::Row {
            id: &rows[pull[0]].pull.id,
            origin: origins[pull[0]],
            item: &rows[pull[0]].item,
            is_known: !rows[pull[0]].is_new(),
            has_every_name: false, // only two new ones are compared by it here
        };
        pulls.iter().map(row).collect()
    };
    let (mut open, mut more) = (Vec::new(), 0);
    let are_alike = |a: &OnePull, b: &OnePull| {
        let (x, y) = (a[0], b[0]);
        let id = |at: usize| (origins[at], rows[at].pull.id.as_str());
        rows[x].is_one_item_with(&rows[y]) && pull_id::can_be_one_pull(id(x), id(y))
    };
    // Of several equal pulls the older versions saved the ones that were more, whichever they were. So a row stands where
    // any of the equal ones was, as long as there are not more such rows than pulls that can be meant.
    let whichever_it_was = |a: &[OnePull], b: &[OnePull], same: &[Option<usize>]| {
        let pairs = |same: &[Option<usize>]| same.iter().flatten().count();
        let worth = |x: usize, y: usize| are_one(&a[x], &b[y]).then_some(second::POSSIBLE);
        let alike = |x: usize, y: usize| are_alike(&a[x], &b[y]).then_some(second::POSSIBLE);
        let lists = (a.len(), b.len());
        let possible = second::in_common(lists, false, most, worth, |_| 0);
        let found = second::in_common(lists, true, most, alike, |_| 0);
        let count = |same: &[Option<usize>], item: usize| {
            let of_it = same.iter().zip(b).filter(|(x, pull)| {
                x.is_some() && rows[pull[0]].is_one_item_with(&rows[b[item][0]])
            });
            of_it.count()
        };
        let is_enough = (0..b.len()).all(|y| count(&found, y) <= count(&possible, y));
        (pairs(&found) > pairs(same) && is_enough).then_some(found)
    };
    // The rows of `b` that are left, with the ones of `a` they are. The two lists can lack different pulls, and then there
    // can be several ways to put them together that are equally good. What is a pull in only some of them is open.
    let mut join = |a: &[OnePull], b: Vec<OnePull>, in_order: bool| {
        let worth = |x: usize, y: usize| are_one(&a[x], &b[y]).then_some(second::POSSIBLE);
        let before = |y: usize| u32::from(y > 0 && follow(&b[y - 1], &b[y]));
        let mut same = second::in_common((a.len(), b.len()), in_order, most, worth, before);
        let pairs = |same: &[Option<usize>]| same.iter().flatten().count();
        if in_order
            && pairs(&same) < b.len()
            && let Some(found) = whichever_it_was(a, &b, &same)
        {
            return (b, found);
        }
        if !in_order || a.len().max(b.len()) >= TEN {
            return (b, same);
        }
        let alone = b.len() - pairs(&same);
        let is_open =
            second::what_stays_open(&as_rows(a), &as_rows(&b), &mut same, TEN, worth, before);
        let (left, same): (Vec<_>, Vec<_>) = b
            .into_iter()
            .zip(same)
            .enumerate()
            .filter_map(|(y, pair)| {
                if is_open.contains(&y) {
                    open.push(best_row(&pair.0, rows, origins));
                    None
                } else {
                    Some(pair)
                }
            })
            .unzip();
        more += alone - (left.len() - pairs(&same));
        (left, same)
    };
    // So when both lists have a pull that the other one lacks, the place of such a one shows nothing.
    let is_clear = |a: &[OnePull], b: &[OnePull], same: &[Option<usize>]| {
        let pairs = same.iter().flatten().count();
        let is_the_only_one = |(y, pull): (usize, &OnePull)| {
            let mut alike = (0..a.len()).filter(|x| are_alike(&a[*x], pull));
            alike.next() == same[y] && alike.next().is_none()
        };
        pairs == a.len() || pairs == b.len() || b.iter().enumerate().all(is_the_only_one)
    };
    let of_the_game = of(Origin::is_the_games);
    let of_tools = of(|origin| matches!(origin, Origin::Tool | Origin::None));
    let of_tools = in_the_order_of_their_files(of_tools, |at| pull_id::order(&rows[at].pull.id));
    let own = of(|origin| origin == Origin::Own);
    let (of_tools, same_as_a_tool) = join(&of_the_game, of_tools, true);
    let are_two_parts = same_as_a_tool.iter().all(Option::is_none);
    let (mut pulls, mut is_sure) = if are_two_parts && !of_the_game.is_empty() {
        // The game lists the newest pulls first. So of a ten-pull it did not send to the end, the first ones are missing.
        let both = [of_tools.as_slice(), of_the_game.as_slice()].concat();
        (both, of_tools.is_empty())
    } else {
        let clear = is_clear(&of_the_game, &of_tools, &same_as_a_tool);
        let (pulls, is_sure) = arrange((&of_the_game, true), &of_tools, &same_as_a_tool);
        (pulls, is_sure && clear)
    };
    // The numbers of a tool can be from two files that count from different pulls, and nothing in the history shows it.
    let is_in_the_games = || same_as_a_tool.iter().all(Option::is_some);
    is_sure &= of_tools.len() < 2 || is_in_the_games();
    if !own.is_empty() {
        let (own, same) = join(&pulls, own, is_sure);
        let clear = is_clear(&pulls, &own, &same);
        let together = arrange((&pulls, is_sure), &own, &same);
        (pulls, is_sure) = if together.1 {
            together
        } else {
            by_their_places(pulls, own, &same, rows, is_sure)
        };
        is_sure &= clear;
    }
    Together {
        is_sure: is_sure && open.is_empty(),
        pulls,
        open,
        more,
    }
}

/// Files of tools that count their pulls can have one ten-pull each, with numbers that go on from file to file or begin
/// again. A row of a pull that came before in the numbers begins the next file. Each file has the pulls in their order,
/// so together they say more than the numbers of the rows that happened to stay.
fn in_the_order_of_their_files<K: Ord>(
    pulls: Vec<OnePull>,
    number_of: impl Fn(usize) -> K,
) -> Vec<OnePull> {
    let mut numbers: Vec<(K, usize)> = Vec::new();
    for (pull, rows) in pulls.iter().enumerate() {
        numbers.extend(rows.iter().map(|at| (number_of(*at), pull)));
    }
    numbers.sort();
    let mut files: Vec<Vec<usize>> = vec![Vec::new()];
    for (_, pull) in numbers {
        if files.last().is_some_and(|file| file.contains(&pull)) {
            files.push(Vec::new());
        }
        if let Some(file) = files.last_mut() {
            file.push(pull);
        }
    }
    let mut files = files.into_iter();
    let mut order = files.next().unwrap_or_default();
    for file in files {
        let same: Vec<Option<usize>> = file
            .iter()
            .map(|pull| order.iter().position(|there| there == pull))
            .collect();
        let (saved, new): (Vec<usize>, Vec<usize>) =
            ((0..order.len()).collect(), (0..file.len()).collect());
        let (together, _) = second::arrange((&saved, true), (&new, true), &same);
        order = together
            .into_iter()
            .map(|entry| match entry {
                Entry::Saved(at) => order[at],
                Entry::New(at) => file[at],
            })
            .collect();
    }
    let mut pulls: Vec<Option<OnePull>> = pulls.into_iter().map(Some).collect();
    order
        .into_iter()
        .filter_map(|pull| pulls[pull].take())
        .collect()
}

/// The places of the pulls that may be none. A tool that rounds can have given a pull the id of its neighbour. When the
/// game's list came, the neighbour was taken for saved, and the pull itself was not any more: it was saved once more under
/// its own id, although a row like it was there. Two equal neighbours look the same, and nothing tells which it was. Then
/// one pull is missing, and nobody knows what it was.
///
/// When nine of ten pulls have the id the game gave them, the tenth was certainly taken for saved, so there the row does
/// not have to be like the other in everything.
fn whose_id_was_taken(together: &Together, rows: &[OldRow], origins: &[Origin]) -> Vec<usize> {
    let pulls = &together.pulls;
    if together.len() > TEN {
        return Vec::new();
    }
    let has_its_id = |pull: &OnePull| pull.iter().any(|at| origins[*at] <= Origin::Game);
    let is_the_only_one = pulls.iter().filter(|pull| has_its_id(pull)).count() == TEN - 1;
    let id = |at: usize| (origins[at], rows[at].pull.id.as_str());
    let is_another = |x: &usize| {
        origins[*x] == Origin::Unclear
            && pulls.iter().flatten().any(|y| {
                let (one, other) = (&rows[*x], &rows[*y]);
                let are_alike = if is_the_only_one {
                    one.is_one_item_with(other) || can_be_a_new_item(one, other)
                } else {
                    one.is_one_item_with(other) && one.spelled == other.spelled
                };
                origins[*y] <= Origin::Game && are_alike && pull_id::can_be_one_pull(id(*x), id(*y))
            })
    };
    (0..pulls.len())
        .filter(|at| pulls[*at].iter().all(is_another))
        .collect()
}

/// A second holds one pull or ten. When there are fewer than ten, `missing` ones are in no source, and two rows that were
/// taken for one pull can be two of an item that was there more often: each source then lacks another one. Takes these
/// rows out of the pulls, as many of each item as can have been there.
fn that_can_be_missing(
    pulls: &mut [OnePull],
    rows: &[OldRow],
    open: &[usize],
    missing: usize,
) -> Vec<usize> {
    // How many more each item has got, by one of its rows. The open ones are among them.
    let mut more: Vec<(usize, usize)> = Vec::new();
    let place_of = |item: usize, more: &mut Vec<(usize, usize)>| {
        let is_it = |(other, _): &(usize, usize)| rows[*other].is_one_item_with(&rows[item]);
        more.iter().position(is_it).unwrap_or_else(|| {
            more.push((item, 0));
            more.len() - 1
        })
    };
    for item in open {
        let at = place_of(*item, &mut more);
        more[at].1 += 1;
    }
    let mut out = Vec::new();
    for pull in pulls {
        let at = place_of(pull[0], &mut more);
        let count = (pull.len() - 1).min(missing.saturating_sub(more[at].1));
        more[at].1 += count;
        out.extend(pull.split_off(pull.len() - count));
    }
    out
}

/// Rows of tools that count their pulls can be alike in everything and one pull all the same: older versions took another
/// pull with the number of the first one for it, and then found nothing that was like the second one. A file has the pulls
/// of a second under numbers that follow each other, so of rows that are further apart it did not have both. And where
/// there is nothing but one item, it was a single pull, or a ten-pull of which even the 4★ is missing. Takes the rows out
/// of the pulls that so may be another one once more.
fn that_no_file_had_beside_another(
    pulls: &mut Vec<OnePull>,
    rows: &[OldRow],
    origins: &[Origin],
) -> Vec<usize> {
    let of_tools = pulls.iter().flatten();
    let is_alone = of_tools
        .clone()
        .all(|at| origins[*at] == Origin::Tool && rows[*at].is_one_item_with(&rows[pulls[0][0]]));
    if !(2..TEN).contains(&pulls.len()) {
        return Vec::new();
    }
    let of_tools: Vec<usize> = of_tools
        .copied()
        .filter(|at| origins[*at] == Origin::Tool)
        .collect();
    let mut out = Vec::new();
    for first in 0..of_tools.len() {
        let is_like_it = |at: &usize| rows[*at].spelled == rows[of_tools[first]].spelled;
        if of_tools[..first].iter().any(is_like_it) {
            continue;
        }
        let mut alike: Vec<(u64, usize)> = of_tools
            .iter()
            .copied()
            .filter(is_like_it)
            .map(|at| (pull_id::order(&rows[at].pull.id).1, at))
            .collect();
        alike.sort_unstable();
        // The most of them that one file can have.
        let from = |(number, _): &(u64, usize)| {
            let count = alike
                .iter()
                .filter(|(other, _)| (*number..*number + TEN as u64).contains(other));
            count.count()
        };
        let most = alike.iter().map(from).max().unwrap_or(0);
        let begins = alike.iter().position(|row| from(row) == most).unwrap_or(0);
        let kept = begins..begins + if is_alone { 1 } else { most };
        let others = alike.iter().enumerate();
        out.extend(
            others
                .filter(|(place, _)| !kept.contains(place))
                .map(|(_, (_, at))| *at),
        );
    }
    // One that another source has too can be a pull of its own by that.
    out.retain(|at| pulls.contains(&vec![*at]));
    pulls.retain(|pull| pull.len() > 1 || !out.contains(&pull[0]));
    out
}

/// Nobody can make more than ten pulls in a second. So more rows are copies, also those that are alike in everything, when
/// one list of ten explains all of them: ten pulls with ids of the game, or ten that are all there equally often.
fn without_what_is_too_much(
    pulls: Vec<OnePull>,
    rows: &[OldRow],
    origins: &[Origin],
    is_sure: bool,
) -> (Vec<OnePull>, bool) {
    let row = |pull: &OnePull| &rows[pull[0]];
    let is_whole = |pull: &OnePull| pull.iter().any(|at| origins[*at] <= Origin::Game);
    let (mut ten, others): (Vec<OnePull>, Vec<OnePull>) = pulls.iter().cloned().partition(is_whole);
    if ten.len() == TEN {
        let mut left = false;
        for other in &others {
            // The one with its name before one that only looks like it.
            let same = ten
                .iter()
                .position(|pull| row(pull).is_one_item_with(row(other)));
            let same = same.or_else(|| {
                ten.iter()
                    .position(|pull| can_be_a_new_item(row(pull), row(other)))
            });
            match same {
                Some(at) => ten[at].extend(other),
                None => left = true,
            }
        }
        if !left {
            return (ten, true);
        }
    }
    let is_same = |a: &OnePull, b: &OnePull| row(a).is_one_item_with(row(b));
    if let Some(kept) = list_with_parts_of_it(&pulls, TEN, is_same) {
        return (kept, is_sure);
    }
    // So many rows of the ten have ids of the game that all others share the places that are left.
    let has_one = |pull: &OnePull| pull.iter().any(|at| origins[*at].is_the_games());
    let (of_the_game, others): (Vec<OnePull>, Vec<OnePull>) =
        pulls.iter().cloned().partition(has_one);
    // Unless one of the others can be one of the ten under another name.
    let is_open = others.iter().any(|a| {
        of_the_game
            .iter()
            .any(|b| can_be_a_new_item(row(a), row(b)))
    });
    if (1..TEN).contains(&of_the_game.len())
        && !is_open
        && let Some(kept) = list_with_parts_of_it(&others, TEN - of_the_game.len(), is_same)
    {
        return ([kept, of_the_game].concat(), false);
    }
    let times = pulls.len() / TEN;
    let how_often = |pull: &OnePull| pulls.iter().filter(|other| is_same(pull, other)).count();
    let are_all_so_often = pulls.len().is_multiple_of(TEN)
        && pulls
            .iter()
            .all(|pull| how_often(pull).is_multiple_of(times));
    if !are_all_so_often {
        return (pulls, is_sure);
    }
    let mut kept: Vec<OnePull> = Vec::new();
    for pull in pulls {
        let is_it = |there: &&mut OnePull| is_same(there, &pull) && there.len() < times;
        match kept.iter_mut().find(is_it) {
            Some(there) => there.extend(pull),
            None => kept.push(pull),
        }
    }
    (kept, false)
}

/// Two files that both counted their pulls from 1 left one ten-pull after the other, one of them perhaps not to its end.
/// When all that stands before and after `room` rows is there among them, in their order, and no other rows can be meant,
/// they are the pulls. `room` is how many there can be.
fn list_with_parts_of_it(
    pulls: &[OnePull],
    room: usize,
    is_same: impl Fn(&OnePull, &OnePull) -> bool,
) -> Option<Vec<OnePull>> {
    if pulls.len() <= room {
        return None;
    }
    if pulls.len() <= 2 * room {
        // Two sources: of each item one of them has at least half of the rows. There are no more pulls when that fills
        // the room.
        let is_needed = |(at, pull): &(usize, &OnePull)| {
            let in_all = pulls.iter().filter(|other| is_same(pull, other)).count();
            let before = pulls[..*at]
                .iter()
                .filter(|other| is_same(pull, other))
                .count();
            before < in_all.div_ceil(2)
        };
        if pulls.iter().enumerate().filter(is_needed).count() != room {
            return None;
        }
    }
    (0..=pulls.len() - room).find_map(|from| {
        let list = &pulls[from..from + room];
        let mut kept = list.to_vec();
        for part in [&pulls[..from], &pulls[from + room..]] {
            let mut next = 0;
            for pull in part {
                let found = list[next..].iter().position(|there| is_same(there, pull))?;
                kept[next + found].extend(pull);
                next += found + 1;
            }
        }
        Some(kept)
    })
}

/// Two neighbours can have one rounded id, and older versions then saved only the first of them. The next source added
/// what was missing, but as the last of its name and not as the one that was: so of two rows under one name, one from a
/// tool that rounds and one from another source, nobody knows the places. Where the id of the first was even made of
/// that of the other, it is not its own. Returns whether there are such rows.
fn have_taken_a_place(rows: &mut [OldRow], origins: &mut [Origin], pulls: &[OnePull]) -> bool {
    let best = |pull: &OnePull| pull.iter().copied().min_by_key(|at| origins[*at]);
    let kept: Vec<usize> = pulls.iter().filter_map(best).collect();
    let mut not_their_own = Vec::new();
    let mut is_open = false;
    for x in kept.iter().filter(|x| origins[**x] == Origin::Unclear) {
        for y in kept
            .iter()
            .filter(|y| rows[*x].is_one_item_with(&rows[**y]))
        {
            is_open |= origins[*y] == Origin::Own;
            let id = |at: usize| (origins[at], rows[at].pull.id.as_str());
            if origins[*y] == Origin::Game && pull_id::can_be_one_pull(id(*x), id(*y)) {
                not_their_own.push(*x);
            }
        }
    }
    is_open |= !not_their_own.is_empty();
    for at in not_their_own {
        rows[at].pull.id.clear();
        origins[at] = Origin::None;
    }
    is_open
}

/// Two names with one item number that the catalog does not know stayed two pulls. While both have the number, everything
/// after the upgrade takes them for one item that was pulled twice, and nothing would be left to compare when the catalog
/// learns the names.
fn drop_the_numbers_of_two_names(rows: &mut [OldRow]) {
    let has_another_name = |row: &OldRow, other: &OldRow| {
        let number = &other.item.item_id;
        // An item the catalog knows has its name from there.
        let is_unknown = !row.checked.is_certain && fold(&row.item.name) == fold(&row.spelled.name);
        is_unknown
            && !number.is_empty()
            && row.item.item_id == *number
            && fold(&row.spelled.name) != fold(&other.spelled.name)
    };
    let unclear: Vec<usize> = (0..rows.len())
        .filter(|at| rows.iter().any(|other| has_another_name(&rows[*at], other)))
        .collect();
    for at in unclear {
        rows[at].pull.item_id.clear();
        rows[at].item.item_id.clear();
    }
}

/// Keeps the row of each pull with the id that is worth most, and gives it the id that keeps the order. The doubts come
/// behind them.
fn with_ids(
    owner: Owner<'_>,
    second: (&str, &str),
    rows: Vec<OldRow>,
    origins: &[Origin],
    (mut pulls, is_sure): InOrder,
    doubts: Vec<(OldRow, String, Origin)>,
) -> Vec<OldRow> {
    let mut rows = rows;
    for pull in &mut pulls {
        pull.sort_by_key(|at| {
            let id = &rows[*at].pull.id;
            (origins[*at], Reverse(id.len()), id.clone())
        });
        let name = best_name(pull, &rows, origins);
        if let Some(first) = pull.first().filter(|first| **first != name) {
            let named = rows[name].clone();
            let row = &mut rows[*first];
            row.pull = Pull {
                id: std::mem::take(&mut row.pull.id),
                gacha_type: std::mem::take(&mut row.pull.gacha_type),
                gacha_id: std::mem::take(&mut row.pull.gacha_id),
                ..named.pull
            };
            (row.spelled, row.item) = (named.spelled, named.item);
            row.checked.is_certain = named.checked.is_certain;
        }
    }
    let mut rows: Vec<Option<OldRow>> = rows.into_iter().map(Some).collect();
    let kept = pulls
        .iter()
        .filter_map(|pull| {
            let at = *pull.first()?;
            let mut row = rows[at].take()?;
            let id = std::mem::take(&mut row.pull.id);
            Some((row, id, origins[at]))
        })
        .collect();
    let mut all = second::with_ids(owner, second, kept, is_sure);
    second::add_doubts(owner, second, &mut all, doubts.into_iter());
    all.into_iter()
        .map(|(mut row, id)| {
            row.pull.id = id;
            row
        })
        .collect()
}

/// Joins two lists of pulls, both in their order.
fn arrange(
    (a, is_sure): (&[OnePull], bool),
    b: &[OnePull],
    same: &[Option<usize>],
) -> (Vec<OnePull>, bool) {
    let saved: Vec<usize> = (0..a.len()).collect();
    let new: Vec<usize> = (0..b.len()).collect();
    let (order, is_sure) = second::arrange((&saved, is_sure), (&new, true), same);
    let pulls = order
        .into_iter()
        .map(|entry| match entry {
            Entry::New(y) => b[y].clone(),
            Entry::Saved(x) => {
                let there = same.iter().position(|found| *found == Some(x));
                let there = there.map_or(&[][..], |y| b[y].as_slice());
                [a[x].as_slice(), there].concat()
            }
        })
        .collect();
    (pulls, is_sure)
}

/// Older versions counted the places in their ids through all pulls of a Paimon.moe file that they knew the item of, also
/// those that were saved already. So a place that is missing belongs to one of the other rows. One more row than there
/// are places for is an item they did not know, and then it is not sure where it goes.
fn by_their_places(
    pulls: Vec<OnePull>,
    own: Vec<OnePull>,
    same: &[Option<usize>],
    rows: &[OldRow],
    was_sure: bool,
) -> (Vec<OnePull>, bool) {
    let number = |pull: &OnePull| pull_id::order(&rows[pull[0]].pull.id).1;
    // The first versions counted through a whole wish, so the number of the first pull of the second is not known.
    let has_a_number_of_the_wish = |pull: &&OnePull| !pull_id::is_usable(&rows[pull[0]].pull.id);
    let of_the_wish = own.iter().filter(has_a_number_of_the_wish).map(number);
    let first = of_the_wish.min();
    let place = |pull: &OnePull| match first {
        Some(first) if has_a_number_of_the_wish(&pull) => number(pull) - first,
        _ => number(pull) % 1_000,
    };
    let mut free = Vec::new();
    let mut placed: Vec<(u64, OnePull)> = Vec::new();
    for (x, pull) in pulls.into_iter().enumerate() {
        match same.iter().position(|found| *found == Some(x)) {
            Some(y) => placed.push((place(&own[y]), [pull, own[y].clone()].concat())),
            None => free.push(pull),
        }
    }
    let is_sure = was_sure
        && placed.is_sorted_by_key(|(place, _)| *place)
        && (first.is_none() || free.is_empty());
    for (y, pull) in own.into_iter().enumerate() {
        if same[y].is_none() {
            placed.push((place(&pull), pull));
        }
    }
    placed.sort_by_key(|(place, _)| *place);
    let (mut placed, mut free) = (placed.into_iter().peekable(), free.into_iter().peekable());
    let mut order: Vec<OnePull> = Vec::new();
    let mut ends_free = false;
    loop {
        let is_here = placed
            .peek()
            .is_some_and(|(place, _)| *place <= order.len() as u64);
        ends_free = if is_here || free.peek().is_none() {
            let Some((_, pull)) = placed.next() else {
                return (order, is_sure && !ends_free);
            };
            order.push(pull);
            false
        } else {
            order.extend(free.next());
            true
        };
    }
}
