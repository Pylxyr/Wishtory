//! One second of one pool, which is one pull or ten: which rows of two sources are the same pull, and in which order the
//! pulls were made. The place inside a ten-pull is the pity of its 5★.
//!
//! A row is only given up when something proves that it is another one once more:
//!
//! * the same id of the game,
//! * the same item, when neither the ids nor the order of the two sources say that they are two pulls,
//! * or that there would be more pulls than anybody can make in one second.

use crate::{
    identity::{Item, RankFrom, same_item},
    models::Kind,
    pull_id::{self, MOST_IN_A_SECOND, Origin, Owner, Place},
};

use std::cmp::Ordering;

/// No game lets anybody make more at once.
pub const TEN: usize = 10;
/// Beyond this a second is a mistake of its file, and looking for the best answer would take long.
const MOST_TO_COMPARE: usize = 60;

/// A row as far as it matters here.
#[derive(Debug, Clone, Copy)]
pub struct Row<'a> {
    pub id: &'a str,
    pub origin: Origin,
    pub item: &'a Item,
    /// Whether the catalog knows the item.
    pub is_known: bool,
}

/// The rows of one source, or of what is saved, in their order.
#[derive(Debug)]
pub struct Side<'a> {
    pub rows: Vec<Row<'a>>,
    /// Whether something shows that this is the order they were made in.
    pub is_sure: bool,
}

pub fn is_one_item(a: &Item, b: &Item) -> bool {
    a == b || same_item(a, b)
}

/// The order that the ids of a second give its rows, and whether they are sure of it. An own id says which place its
/// pull has in the whole second, and with it whether the order of that second was known; the others sort themselves and
/// take the places that are left. Without an own id, a rounded one beside an id it can have been made of may belong on
/// the other side of it.
pub fn order_by_ids(rows: &[(&str, Origin)]) -> (Vec<usize>, bool) {
    let number = |at: &usize| rows[*at].0.parse::<i64>().unwrap_or(0);
    let place = |at: &usize| Place::of(rows[*at].0).unwrap_or(Place::sure(0));
    let (mut own, mut others): (Vec<usize>, Vec<usize>) =
        (0..rows.len()).partition(|at| rows[*at].1 == Origin::Own);
    own.sort_by_key(|at| place(at).at);
    others.sort_by_key(number);
    let show_an_order = |pair: &[usize]| {
        let [a, b] = [rows[pair[0]], rows[pair[1]]].map(|(id, origin)| (origin, id));
        !(a.0.is_the_games() && b.0.is_the_games()) || pull_id::show_an_order(a, b)
    };
    let is_sure = if own.is_empty() {
        others.windows(2).all(show_an_order)
    } else {
        own.iter().all(|at| place(at).is_sure)
    };
    let (mut own, mut others) = (own.into_iter().peekable(), others.into_iter().peekable());
    let mut order = Vec::with_capacity(rows.len());
    loop {
        let is_here = own.peek().is_some_and(|at| place(at).at <= order.len());
        let next = if is_here || others.peek().is_none() {
            own.next()
        } else {
            others.next()
        };
        match next {
            Some(at) => order.push(at),
            None => return (order, is_sure),
        }
    }
}

/// Which way a list goes that does not show it itself: `Greater` when it has the oldest pull first, `Less` when it has the
/// newest first. The saved pulls tell, when their order is known and both sides have at least two of them once.
pub fn way(saved: &Side<'_>, new: &Side<'_>) -> Option<Ordering> {
    let once = |side: &Side<'_>, item: &Item| {
        let mut places = (0..side.rows.len()).filter(|at| is_one_item(side.rows[*at].item, item));
        places.next().filter(|_| places.next().is_none())
    };
    let places: Vec<usize> = saved
        .rows
        .iter()
        .filter(|row| saved.is_sure || row.origin.is_the_games())
        .filter(|row| once(saved, row.item).is_some())
        .filter_map(|row| once(new, row.item))
        .collect();
    if places.len() < 2 {
        None
    } else if places.is_sorted() {
        Some(Ordering::Greater)
    } else {
        let falls = places.is_sorted_by(|a, b| a > b);
        falls.then_some(Ordering::Less)
    }
}

/// What two sources have of one second.
#[derive(Debug, Default)]
pub struct Compared {
    /// For every new row the saved one that is the same pull.
    pub saved_of: Vec<Option<usize>>,
    /// Saved rows that a new row shows to be one pull, saved under two names: the one that goes, and the one that stays.
    pub copies: Vec<(usize, usize)>,
    /// New rows that a saved row shows to be another new one under another name.
    pub again: Vec<usize>,
}

/// What [`in_common`] is told of two rows that can be one pull. What speaks for it only counts among as many pairs.
pub const POSSIBLE: u32 = 1_000;
/// The same of two that are one for certain.
pub const CERTAIN: u32 = 1_000_000;

/// Finds the pulls that are in both. `most` is how many the second can have.
pub fn compare(saved: &Side<'_>, new: &Side<'_>, most: usize) -> Compared {
    let (a, b) = (&saved.rows, &new.rows);
    let most = most.max(a.len()).max(b.len());
    let is_alike = |x: usize, y: usize| is_one_item(a[x].item, b[y].item);
    let is_alone = |rows: &[Row<'_>], id: &str| rows.iter().filter(|row| row.id == id).count() == 1;
    let worth = |x: usize, y: usize| {
        let (one, other) = (&a[x], &b[y]);
        let have_the_games = one.origin.is_the_games() && other.origin.is_the_games();
        let have_one_id = one.id == other.id && !one.id.is_empty();
        if have_the_games && have_one_id {
            if one.origin.max(other.origin) <= Origin::Game {
                return Some(CERTAIN);
            }
            // A rounded id can be that of several neighbours. The pull is one of them when no other row has it, and the
            // two can be one item in two languages.
            let can_be_one = is_alike(x, y)
                || (!(one.is_known && other.is_known)
                    && looks_alike(one.item, other.item)
                    && is_alone(a, one.id)
                    && is_alone(b, one.id));
            return can_be_one.then_some(POSSIBLE + 3);
        }
        let can_be_one = is_alike(x, y)
            && pull_id::can_be_one_pull((one.origin, one.id), (other.origin, other.id));
        // A rounded id is that of a pull it can have been made of. One a tool made up settles nothing, but of two equal
        // items it is the one with the same.
        let speaks_for_it = if have_the_games {
            2
        } else {
            u32::from(have_one_id)
        };
        can_be_one.then_some(POSSIBLE + speaks_for_it)
    };
    let in_order = saved.is_sure && new.is_sure;
    let mut found = in_common((a.len(), b.len()), in_order, most, worth);
    let fits = |found: &[Option<usize>]| a.len() + b.len() - found.iter().flatten().count() <= most;
    if !fits(&found) {
        // More than there can be: ids that contradict each other were made up on one side.
        let are_records =
            |x: usize, y: usize| a[x].origin == Origin::Record && b[y].origin == Origin::Record;
        found = in_any_order(a.len(), found, |x, y| {
            let can_be_one = is_alike(x, y) && !are_records(x, y);
            worth(x, y).or(can_be_one.then_some(POSSIBLE))
        });
    }
    if !fits(&found) {
        pair_the_unknown(saved, new, most, &mut found);
    }
    let copies = join(a, b, &mut found);
    let mut new_of: Vec<Option<usize>> = vec![None; a.len()];
    for (y, x) in found.iter().enumerate() {
        if let Some(x) = x {
            new_of[*x] = Some(y);
        }
    }
    let mut again = Vec::new();
    for (copy, stays) in join(b, a, &mut new_of) {
        // The better id stays with the pull.
        if let Some(x) = found[copy].take() {
            found[stays] = Some(x);
        }
        again.push(copy);
    }
    Compared {
        saved_of: found,
        copies,
        again,
    }
}

/// Which of the rows of one side is each row of the other, as many as possible. `worth` says whether two can be one pull,
/// and how much speaks for it. When both sides are in the order they were made in, pulls that cross are two pulls,
/// unless there would then be more than `most`.
pub fn in_common(
    (a, b): (usize, usize),
    in_order: bool,
    most: usize,
    worth: impl Fn(usize, usize) -> Option<u32>,
) -> Vec<Option<usize>> {
    let is_certain = |x: usize, y: usize| worth(x, y) == Some(CERTAIN);
    let without_order = || in_any_order(a, vec![None; b], &worth);
    if a > MOST_TO_COMPARE || b > MOST_TO_COMPARE {
        return without_order();
    }
    let pairs = |found: &[Option<usize>]| found.iter().flatten().count();
    let found = in_one_order(a, b, &worth);
    let certain = |found: &[Option<usize>]| {
        let pairs = found.iter().enumerate();
        pairs
            .filter(|(y, x)| x.is_some_and(|x| is_certain(x, *y)))
            .count()
    };
    let more = without_order();
    let keeps_all = certain(&found) == certain(&more);
    // Of the ways to pair as many as possible, one that keeps both orders is the likeliest.
    let is_possible = in_order && a + b - pairs(&found) <= most;
    if keeps_all && (is_possible || pairs(&found) == pairs(&more)) {
        found
    } else {
        more
    }
}

/// The most rows that can be the same pull when both sides are in the order they were made in.
pub fn in_one_order(
    a: usize,
    b: usize,
    worth: impl Fn(usize, usize) -> Option<u32>,
) -> Vec<Option<usize>> {
    // The best that the rows from `x` and `y` on can reach.
    let mut best = vec![vec![0u32; b + 1]; a + 1];
    for x in (0..a).rev() {
        for y in (0..b).rev() {
            let paired = worth(x, y).map_or(0, |worth| worth + best[x + 1][y + 1]);
            best[x][y] = paired.max(best[x + 1][y]).max(best[x][y + 1]);
        }
    }
    let mut found = vec![None; b];
    let (mut x, mut y) = (0, 0);
    while x < a && y < b {
        // The first one here is the first one there.
        if worth(x, y).is_some_and(|worth| best[x][y] == worth + best[x + 1][y + 1]) {
            found[y] = Some(x);
            (x, y) = (x + 1, y + 1);
        } else if best[x][y] == best[x][y + 1] {
            y += 1;
        } else {
            x += 1;
        }
    }
    found
}

/// The same when the order says nothing. What is found already stays found, if perhaps with another row.
fn in_any_order(
    a: usize,
    mut found: Vec<Option<usize>>,
    worth: impl Fn(usize, usize) -> Option<u32>,
) -> Vec<Option<usize>> {
    let b = found.len();
    let mut new_of = vec![None; a];
    for (y, x) in found.iter().enumerate() {
        if let Some(x) = x {
            new_of[*x] = Some(y);
        }
    }
    let is_certain = |x: usize, y: usize| worth(x, y) == Some(CERTAIN);
    let can = |x: usize, y: usize| worth(x, y).is_some();
    for least in [CERTAIN, POSSIBLE + 3, POSSIBLE + 2, POSSIBLE + 1] {
        for (y, x) in found.iter_mut().enumerate().filter(|(_, x)| x.is_none()) {
            let fits = |x: &usize| new_of[*x].is_none() && worth(*x, y).is_some_and(|w| w >= least);
            *x = (0..a).find(fits);
            if let Some(x) = x {
                new_of[*x] = Some(y);
            }
        }
    }
    for y in 0..b {
        if found[y].is_some() {
            continue;
        }
        if let Some(x) = (0..a).find(|x| new_of[*x].is_none() && can(*x, y)) {
            (found[y], new_of[x]) = (Some(x), Some(y));
        } else if a <= MOST_TO_COMPARE && b <= MOST_TO_COMPARE {
            // What is certain does not move.
            let mut tried: Vec<bool> = (0..a)
                .map(|x| new_of[x].is_some_and(|y| is_certain(x, y)))
                .collect();
            make_room(y, &mut found, &mut new_of, &mut tried, &can);
        }
    }
    found
}

/// Finds a saved row for `y`, if one can be had by giving others another one.
fn make_room(
    y: usize,
    found: &mut [Option<usize>],
    new_of: &mut [Option<usize>],
    tried: &mut [bool],
    can: &impl Fn(usize, usize) -> bool,
) -> bool {
    for x in 0..new_of.len() {
        if tried[x] || !can(x, y) {
            continue;
        }
        tried[x] = true;
        if new_of[x].is_none_or(|other| make_room(other, found, new_of, tried, can)) {
            (found[y], new_of[x]) = (Some(x), Some(y));
            return true;
        }
    }
    false
}

/// When there would still be more pulls than there can be, rows that are left on both sides are one pull with two names,
/// as far as the catalog does not know better. Which ones, the order tells, or that there is no choice.
fn pair_the_unknown(saved: &Side<'_>, new: &Side<'_>, most: usize, found: &mut Vec<Option<usize>>) {
    let (a, b) = (&saved.rows, &new.rows);
    let is_free = |x: usize| !found.contains(&Some(x));
    let could = |x: usize, y: usize| {
        found[y] == Some(x)
            || (found[y].is_none()
                && is_free(x)
                && !(a[x].is_known && b[y].is_known)
                && looks_alike(a[x].item, b[y].item))
    };
    let pairs = found.iter().flatten().count();
    let left_out = a.len() + b.len() - pairs - most;
    let better = if saved.is_sure && new.is_sure {
        in_one_order(a.len(), b.len(), |x, y| could(x, y).then_some(1))
    } else {
        let left: Vec<usize> = (0..b.len()).filter(|y| found[*y].is_none()).collect();
        let is_one = |rows: &[Row<'_>], of: &[usize]| {
            of.windows(2)
                .all(|two| is_one_item(rows[two[0]].item, rows[two[1]].item))
        };
        // Which of several rows with one name does not matter.
        let there_is_no_choice = (0..b.len()).all(|y| {
            let of_new: Vec<usize> = (0..a.len()).filter(|x| could(*x, y)).collect();
            is_one(a, &of_new)
        }) && (0..a.len()).filter(|x| is_free(*x)).all(|x| {
            let of_saved: Vec<usize> = left.iter().copied().filter(|y| could(x, *y)).collect();
            is_one(b, &of_saved)
        });
        if !there_is_no_choice {
            return;
        }
        in_any_order(a.len(), found.clone(), |x, y| {
            could(x, y).then_some(POSSIBLE)
        })
    };
    if better.iter().flatten().count() == pairs + left_out {
        *found = better;
    }
}

/// Whether kind and rarity allow that two names are one item.
pub fn looks_alike(a: &Item, b: &Item) -> bool {
    let kinds = Kind::parse(&a.kind).zip(Kind::parse(&b.kind));
    let ranks = (a.rank_from != RankFrom::Counters && b.rank_from != RankFrom::Counters)
        .then_some((a.rank, b.rank));
    kinds.is_none_or(|(a, b)| a == b) && ranks.is_none_or(|(a, b)| a == b)
}

/// Sources with different names for an item nobody knows have each saved a pull. A row that knows it by several of them
/// shows it: it is every one of these, and the best one stays. Returns the ones that go, each with the one that stays.
fn join(saved: &[Row<'_>], new: &[Row<'_>], saved_of: &mut [Option<usize>]) -> Vec<(usize, usize)> {
    let mut copies: Vec<(usize, usize)> = Vec::new();
    for y in 0..new.len() {
        let Some(mut best) = saved_of[y] else {
            continue;
        };
        let mut names = vec![saved[best].item];
        for other in 0..saved.len() {
            let is_free =
                !saved_of.contains(&Some(other)) && !copies.iter().any(|(copy, _)| *copy == other);
            let item = saved[other].item;
            if !is_free
                || !is_one_item(item, new[y].item)
                // Under one name they were two pulls from the beginning.
                || names.iter().any(|name| is_one_item(name, item))
                || !pull_id::can_be_one_pull(
                    (saved[best].origin, saved[best].id),
                    (saved[other].origin, saved[other].id),
                )
            {
                continue;
            }
            names.push(item);
            if saved[other].origin < saved[best].origin {
                copies.push((best, other));
                best = other;
            } else {
                copies.push((other, best));
            }
        }
        saved_of[y] = Some(best);
    }
    copies
}

/// A pull in its second: one that is saved, or a new row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    Saved(usize),
    New(usize),
}

/// The order of everything that is in one of the two sides, and whether it is sure. `saved` are the saved rows that
/// stay, in their order, and `new` all new ones in theirs.
///
/// A sure order stays, or two sources that contradict each other would take turns; one that is not gives way to it.
/// What only one side has goes behind the pull that comes before it there.
pub fn arrange(
    (saved, saved_is_sure): (&[usize], bool),
    (new, new_is_sure): (&[usize], bool),
    saved_of: &[Option<usize>],
) -> (Vec<Entry>, bool) {
    let entry = |y: &usize| saved_of[*y].map_or(Entry::New(*y), Entry::Saved);
    let as_new: Vec<Entry> = new.iter().map(entry).collect();
    let place_in_new = |x: &usize| as_new.iter().position(|e| *e == Entry::Saved(*x));
    let shared: Vec<usize> = saved.iter().filter_map(place_in_new).collect();
    let agree = shared.is_sorted();
    let mut order: Vec<Entry> = saved.iter().map(|x| Entry::Saved(*x)).collect();
    if shared.len() == saved.len() && (agree || (new_is_sure && !saved_is_sure)) {
        // Everything that is saved is in the other one.
        return (
            as_new,
            new_is_sure || (saved_is_sure && saved.len() == new.len()),
        );
    }
    if !agree && new_is_sure && !saved_is_sure {
        let mut sorted = shared.clone();
        sorted.sort_unstable();
        let mut sorted = sorted.into_iter();
        for entry in &mut order {
            if as_new.contains(entry)
                && let Some(at) = sorted.next()
            {
                *entry = as_new[at];
            }
        }
    }
    let mut is_sure = saved_is_sure && (new_is_sure || shared.len() == new.len());
    let at = |order: &[Entry], entry: &Entry| order.iter().position(|e| e == entry);
    let mut next = 0;
    let mut begins = true;
    for (here, entry) in as_new.iter().enumerate() {
        if let Some(place) = at(&order, entry) {
            next = place + 1;
            begins = false;
            continue;
        }
        let behind = as_new[here..].iter().find_map(|entry| at(&order, entry));
        if begins {
            // Before the first pull both have; behind all when there is none.
            next = behind.unwrap_or(order.len());
        }
        // Another place would do as well when a pull that only the saved side has is there too.
        let is_between = behind.map_or(next == order.len(), |behind| behind == next);
        is_sure &= is_between && !(begins && next > 0);
        order.insert(next, *entry);
        next += 1;
        begins = false;
    }
    // Of two sources that contradict each other the first one stays, for good.
    let contradict = saved_is_sure && !agree;
    let is_sure = is_sure || contradict || order.len() <= 1;
    (order, is_sure)
}

/// Puts the pulls of a second in an order that their ids allow, and gives them the ids that keep it: those of the game
/// stay, those of a tool stay when all pulls have one and they rise, and every other pull gets one of Wishtory by its
/// place. Returns the rows in their order with these ids.
pub fn with_ids<T>(
    owner: Owner<'_>,
    (time, pool): (&str, &str),
    rows: Vec<(T, String, Origin)>,
    mut is_sure: bool,
) -> Vec<(T, String)> {
    let number = |id: &str| id.parse::<i64>().unwrap_or(0);
    let mut rows = rows;
    // What the game gave always rises.
    let certain: Vec<usize> = (0..rows.len())
        .filter(|at| rows[*at].2 <= Origin::Game)
        .collect();
    if !certain.is_sorted_by_key(|at| number(&rows[*at].1)) {
        let mut in_order = certain.clone();
        in_order.sort_by_key(|at| number(&rows[*at].1));
        let mut order: Vec<usize> = (0..rows.len()).collect();
        for (place, at) in certain.iter().zip(in_order) {
            order[*place] = at;
        }
        let mut all: Vec<Option<_>> = rows.into_iter().map(Some).collect();
        rows = order.into_iter().filter_map(|at| all[at].take()).collect();
        is_sure = rows.iter().all(|row| row.2 <= Origin::Game);
    }
    // One that was rounded need not.
    let mut last = 0;
    for at in 0..rows.len() {
        let next = rows[at..].iter().find(|row| row.2 <= Origin::Game);
        let next = next.map_or(i64::MAX, |row| number(&row.1));
        let id = number(&rows[at].1);
        if rows[at].2 == Origin::Unclear && !(last < id && id < next) {
            rows[at].2 = Origin::Tool;
        }
        if rows[at].2.is_the_games() {
            last = id;
        }
    }
    // An old history can have more than places can be counted for. Then their numbers are only different ones.
    is_sure |= rows.len() > MOST_IN_A_SECOND;
    let have_ids_of_a_tool = is_sure
        && rows.iter().all(|row| row.2 == Origin::Tool)
        && rows.is_sorted_by(|a, b| number(&a.1) < number(&b.1));
    rows.into_iter()
        .enumerate()
        .map(|(at, (row, id, origin))| {
            if origin.is_the_games() || have_ids_of_a_tool {
                (row, id)
            } else {
                let place = Place { at, is_sure };
                let id = pull_id::own_at(owner.game, owner.uid, pool, time, place);
                (row, id)
            }
        })
        .collect()
}
