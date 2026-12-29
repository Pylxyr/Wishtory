//! One second of one pool, which is one pull or ten: which rows of two sources are the same pull, and in which order the
//! pulls were made. The place inside a ten-pull is the pity of its 5★.
//!
//! A row is only given up when something proves that it is another one once more:
//!
//! * the same id of the game,
//! * the same item, when neither the ids nor the order of the two sources say that they are two pulls,
//! * or that there would be more pulls than anybody can make in one second.

use crate::{
    identity::{Item, RankFrom, can_be_one_item, same_item},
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
    /// See [`Names::has_every_name_of`](crate::identity::Names::has_every_name_of).
    pub has_every_name: bool,
}

/// Whether two rows can be one item that one of the two sources calls by a name nobody knows.
fn can_be_two_names(a: &Row<'_>, b: &Row<'_>) -> bool {
    !a.has_every_name && !b.has_every_name && can_be_an_old_name(a, b)
}

/// The same when the name can also be an old one of an item: of these nobody has a list.
fn can_be_an_old_name(a: &Row<'_>, b: &Row<'_>) -> bool {
    (!a.is_known || !b.is_known) && can_be_one_item(a.item, b.item) && looks_alike(a.item, b.item)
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

/// Whether the ids of a second show that each row is a pull of its own. They do when they give each a place, unless the
/// places are those of the game's ids and one of them can be another one rounded: as low or as high as that goes, the two
/// are in order and one pull all the same.
pub fn are_all_pulls(rows: &[(&str, Origin)]) -> bool {
    let has_a_place = |row: &(&str, Origin)| row.1 == Origin::Own;
    let can_be_another = |(at, (id, origin)): (usize, &(&str, Origin))| {
        let mut others = rows[at + 1..].iter();
        others.any(|(other, of)| {
            origin.is_the_games()
                && of.is_the_games()
                && pull_id::can_be_one_pull((*origin, id), (*of, other))
        })
    };
    order_by_ids(rows).1
        && (rows.iter().any(has_a_place) || !rows.iter().enumerate().any(can_be_another))
}

/// Which way a list goes that does not show it itself: `Greater` when it has the oldest pull first, `Less` when it has the
/// newest first. The saved pulls tell, as far as their order is known: when all ten are there, by the only way in which
/// the saved ones can be found among them, else by those that both sides have once.
pub fn way(saved: &Side<'_>, new: &Side<'_>) -> Option<Ordering> {
    let mut in_order: Vec<&Row<'_>> = Vec::new();
    for row in &saved.rows {
        let comes_after =
            |last: &&Row<'_>| pull_id::show_an_order((last.origin, last.id), (row.origin, row.id));
        if saved.is_sure || (row.origin.is_the_games() && in_order.last().is_none_or(comes_after)) {
            in_order.push(row);
        }
    }
    if new.rows.len() == TEN {
        // Whether the saved ones come one after the other in the whole list, read from this end.
        let are_in = |is_reversed: bool| {
            let mut found = 0;
            for at in 0..TEN {
                let other = &new.rows[if is_reversed { TEN - 1 - at } else { at }];
                let next = in_order.get(found);
                found += usize::from(next.is_some_and(|row| is_one_item(row.item, other.item)));
            }
            found == in_order.len()
        };
        let (forwards, backwards) = (are_in(false), are_in(true));
        if forwards != backwards {
            return Some(if forwards {
                Ordering::Greater
            } else {
                Ordering::Less
            });
        }
    }
    let once = |side: &Side<'_>, item: &Item| {
        let mut places = (0..side.rows.len()).filter(|at| is_one_item(side.rows[*at].item, item));
        places.next().filter(|_| places.next().is_none())
    };
    let places: Vec<usize> = in_order
        .into_iter()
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
    /// New rows that are a saved pull in one way to compare the two lists, and one of their own in another. Nothing shows
    /// which is true, so each has a saved one here and may be another pull all the same. See [`what_stays_open`].
    pub open: Vec<usize>,
    /// Another `saved_of` that is just as good, when there is one: the last of several equal pulls in place of the first.
    pub late: Option<Vec<Option<usize>>>,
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
                || (can_be_two_names(one, other) && is_alone(a, one.id) && is_alone(b, one.id));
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
    let mut found = in_common((a.len(), b.len()), in_order, most, worth, |_| 0);
    if new.is_sure
        && !saved.is_sure
        && let Some(better) = with_the_games_in_order(a, &found, worth)
    {
        found = better;
    }
    // Whether every row that is left can be a pull of its own.
    let fits = |found: &[Option<usize>]| a.len() + b.len() - found.iter().flatten().count() <= most;
    // Whether there can be as many pulls as they show. One side alone can have a new item under two names: a row too many
    // and no pull.
    let is_possible = |found: &[Option<usize>]| {
        let mut pulls = a.clone();
        for (y, x) in found.iter().enumerate() {
            match x {
                Some(x) => pulls[*x].origin = pulls[*x].origin.min(b[y].origin),
                None => pulls.push(b[y]),
            }
        }
        at_least(&pulls) <= most
    };
    // Rows whose names only may mean one item: nothing shows it, so it proves nothing more. An item without a known name
    // is likelier to be another one without than one the catalog knows.
    let likely = |x: usize, y: usize| {
        let known = u32::from(a[x].is_known) + u32::from(b[y].is_known);
        POSSIBLE - 10 * (known + 1)
    };
    // A file can make the second look overfull. That never licenses a
    // guess between two distinct records from separate server reads.
    let by_names = |x: usize, y: usize| {
        let records = a[x].origin == Origin::Record && b[y].origin == Origin::Record;
        (!records && can_be_two_names(&a[x], &b[y])).then(|| likely(x, y))
    };
    // Both can only be from the game, so they are two pulls.
    let are_two = |x: usize, y: usize| a[x].origin <= Origin::Game && b[y].origin <= Origin::Game;
    let by_an_old_name = |x: usize, y: usize| {
        let can_be_one = !are_two(x, y) && can_be_an_old_name(&a[x], &b[y]);
        can_be_one.then(|| likely(x, y))
    };
    let mut guess: &dyn Fn(usize, usize) -> Option<u32> = &by_names;
    let with_guesses = |found: &[Option<usize>], guess: &dyn Fn(usize, usize) -> Option<u32>| {
        let better = pair_the_unknown(saved, new, most, found, worth, guess);
        let by_the_ids = || pair_as_the_game_has_them(a, b.len(), most, worth, guess);
        better.or_else(|| by_the_ids().filter(|_| new.is_sure))
    };
    // The same limit as in_common: implausibly long lists do not justify
    // trying every possible number of guesses to make the rows fit.
    if !fits(&found) && a.len().max(b.len()) <= MOST_TO_COMPARE {
        // More than there can be. An item with two names explains it, and every id of the game is right then.
        let as_the_ids_allow = |x: usize, y: usize| {
            let ids = [&a[x], &b[y]].map(|row| (row.origin, row.id));
            by_names(x, y).filter(|_| pull_id::can_be_one_pull(ids[0], ids[1]))
        };
        let better = with_guesses(&found, &as_the_ids_allow);
        if let Some(better) = better.filter(|better| fits(better)) {
            found = better;
        } else if !is_possible(&found) {
            // Ids that contradict each other were made up on one side, unless only the game can have given both.
            found = in_any_order(a.len(), found, |x, y| {
                let can_be_one = is_alike(x, y) && !are_two(x, y);
                worth(x, y).or(can_be_one.then_some(POSSIBLE))
            });
            if !fits(&found) {
                found = with_guesses(&found, &by_names).unwrap_or(found);
            }
            // An old spelling is all that is left to explain it.
            if !is_possible(&found)
                && let Some(better) = with_guesses(&found, &by_an_old_name)
            {
                (found, guess) = (better, &by_an_old_name);
            }
        }
    }
    let is_guessed = |(y, x): (usize, &Option<usize>)| x.is_some_and(|x| worth(x, y).is_none());
    let pairs = found.iter().enumerate();
    let guesses = pairs.filter(|pair| is_guessed(*pair)).count();
    let is_one_way = in_order && a.len().max(b.len()) < TEN;
    // Of several pairs only an id of the game says which it is. A rounded one speaks for the neighbours as well, and one
    // of Wishtory is the place in a list that can lack something.
    let proven = |x: usize, y: usize| {
        worth(x, y).map(|worth| if worth == CERTAIN { CERTAIN } else { POSSIBLE })
    };
    let mut open = if is_one_way {
        what_stays_open(a, b, &mut found, most, proven, |_| 0)
    } else {
        Vec::new()
    };
    // Then the two lists show no order any more, and the same one once more is compared without. So it is now already.
    if !open.is_empty()
        && let Some(better) =
            with_the_games_in_order(a, &found, |x, y| worth(x, y).filter(|_| found[y].is_some()))
    {
        found = better;
    }
    let late = is_one_way
        .then(|| in_one_order_from_behind(a.len(), b.len(), guesses, proven, guess))
        .filter(|late| *late != found && open.is_empty());
    let is_shown = |x: usize, y: usize| is_alike(x, y) || worth(x, y).is_some();
    let copies = join(a, b, &mut found, is_shown);
    let mut new_of: Vec<Option<usize>> = vec![None; a.len()];
    for (y, x) in found.iter().enumerate() {
        if let Some(x) = x {
            new_of[*x] = Some(y);
        }
    }
    let mut again = Vec::new();
    for (copy, stays) in join(b, a, &mut new_of, |y, x| is_shown(x, y)) {
        // The better id stays with the pull.
        if let Some(x) = found[copy].take() {
            found[stays] = Some(x);
        }
        again.push(copy);
    }
    open.retain(|y| !again.contains(y));
    let has_all_rows = copies.is_empty() && again.is_empty();
    Compared {
        saved_of: found,
        copies,
        again,
        open,
        late: late.filter(|_| has_all_rows),
    }
}

/// Of several equal pulls the ids of the game show which one it is, also when nobody knows the order of all: they rise.
/// `found` with these in their order, if all of them have a place in it.
fn with_the_games_in_order(
    a: &[Row<'_>],
    found: &[Option<usize>],
    worth: impl Fn(usize, usize) -> Option<u32>,
) -> Option<Vec<Option<usize>>> {
    let number = |x: &usize| a[*x].id.parse::<i64>().unwrap_or(0);
    let pairs = found.iter().flatten();
    let mut games: Vec<usize> = pairs
        .copied()
        .filter(|x| a[*x].origin <= Origin::Game)
        .collect();
    let is_in_order = games.is_sorted_by_key(number);
    games.sort_by_key(number);
    let placed = in_one_order(games.len(), found.len(), |x, y| worth(games[x], y));
    if is_in_order || placed.iter().flatten().count() < games.len() {
        return None;
    }
    let is_game = |x: usize| games.contains(&x);
    let placed: Vec<Option<usize>> = placed.into_iter().map(|x| x.map(|x| games[x])).collect();
    let better = in_any_order(a.len(), placed.clone(), |x, y| {
        // They keep the places they have now.
        worth(x, y).filter(|_| !is_game(x) || placed[y] == Some(x))
    });
    (better.iter().flatten().count() == found.iter().flatten().count()).then_some(better)
}

/// The same as [`in_one_order_with`], but of equal pulls the last ones are paired and not the first.
fn in_one_order_from_behind(
    a: usize,
    b: usize,
    guesses: usize,
    worth: impl Fn(usize, usize) -> Option<u32>,
    guess: impl Fn(usize, usize) -> Option<u32>,
) -> Vec<Option<usize>> {
    let mirrored = |x: usize, y: usize| (a - 1 - x, b - 1 - y);
    let worth = |x, y| {
        let (x, y) = mirrored(x, y);
        worth(x, y)
    };
    let guess = |x, y| {
        let (x, y) = mirrored(x, y);
        guess(x, y)
    };
    let (_, mut found) = in_one_order_with(a, b, guesses, worth, guess, |_| 0);
    found.reverse();
    found.iter().map(|x| x.map(|x| a - 1 - x)).collect()
}

/// Two lists that are in their order and lack different pulls can be compared in several ways that are equally good: of
/// a bow and a sword that one list has the other way round, either the bow is the same or the sword. Two names that the
/// catalog does not know can be one item too. For every item, as many new rows as that makes a difference for.
///
/// And the best way need not be the true one. An item that both lists have left is there once for certain, and twice only
/// when something proves it: the places, because every way to take the two for one leaves more than `most` pulls,
/// whichever of the equal pulls has which id; or the ids, wherever the pulls stand. The two are asked one by one: an id
/// can stand at the wrong one of several equal pulls since an earlier list, and then both together prove too much. With a
/// sword, a sword, a bow and a slingshot in one list and a bow, a sword, a sword and a slingshot in the other, there was
/// one bow for certain, before the swords or behind them, so the second one stays open.
///
/// All of the rows get a saved one.
pub fn what_stays_open(
    a: &[Row<'_>],
    b: &[Row<'_>],
    found: &mut [Option<usize>],
    most: usize,
    worth: impl Fn(usize, usize) -> Option<u32>,
    before: impl Fn(usize) -> u32,
) -> Vec<usize> {
    let best_with = |worth: &dyn Fn(usize, usize) -> Option<u32>| {
        in_one_order_with(a.len(), b.len(), 0, worth, |_, _| None, &before)
    };
    let (value, in_order) = best_with(&|x, y| worth(x, y).filter(|_| found[y] == Some(x)));
    let the_order_decided = value == best_with(&worth).0 && in_order == found;
    let or_two_names = |x: usize, y: usize| {
        worth(x, y).or_else(|| {
            let (one, other) = (&a[x], &b[y]);
            let can_be_one = !(one.is_known || other.is_known)
                && can_be_two_names(one, other)
                && pull_id::can_be_one_pull((one.origin, one.id), (other.origin, other.id));
            can_be_one.then_some(POSSIBLE)
        })
    };
    let whatever_the_ids = |x: usize, y: usize| {
        let is_alike = is_one_item(a[x].item, b[y].item);
        or_two_names(x, y).or(is_alike.then_some(POSSIBLE))
    };
    let needed = (a.len() + b.len()).saturating_sub(most);
    let mut open = Vec::new();
    for first in 0..b.len() {
        let is_it = |y: usize| is_one_item(b[y].item, b[first].item);
        if (0..first).any(is_it) {
            continue;
        }
        let mine = (0..b.len()).filter(|y| is_it(*y));
        let (paired, alone): (Vec<usize>, Vec<usize>) = mine.partition(|y| found[*y].is_some());
        if the_order_decided {
            // Among the best ways the one with the fewest pairs of this item.
            let fewest = |worth: &dyn Fn(usize, usize) -> Option<u32>| {
                let more =
                    |x: usize, y: usize| worth(x, y).map(|worth| worth * 64 + u32::from(!is_it(y)));
                let none = |_: usize, _: usize| None;
                let before = |y: usize| before(y) * 64;
                let (_, found) = in_one_order_with(a.len(), b.len(), 0, more, none, before);
                let pairs = found.iter().enumerate();
                pairs.filter(|(y, x)| x.is_some() && is_it(*y)).count()
            };
            let fewest = fewest(&worth).min(fewest(&or_two_names));
            open.extend(paired.iter().rev().take(paired.len() - fewest));
        }
        if alone.is_empty() {
            continue;
        }
        // More of them can be a saved one, as far as the ids allow it and as often as the places do.
        let possible = most_of_one_item((a.len(), b.len()), needed, whatever_the_ids, is_it);
        let mut more = possible.saturating_sub(paired.len());
        for y in alone.into_iter().rev() {
            let of_it = |x: usize, y: usize| worth(x, y).filter(|_| is_it(y));
            if more > 0 && pair_one_more(a.len(), y, found, of_it) {
                open.push(y);
                more -= 1;
            }
        }
    }
    open
}

/// How many rows of one item can be the same pull when both sides are in the order they were made in: the most in all
/// ways that have at least `needed` pairs, and every one that is certain.
fn most_of_one_item(
    (a, b): (usize, usize),
    needed: usize,
    worth: impl Fn(usize, usize) -> Option<u32>,
    is_it: impl Fn(usize) -> bool,
) -> usize {
    // For so many pairs of the item, and from the rows `x` and `y` on: how many pairs are certain, and how many there are.
    let of_it = (0..b).filter(|y| is_it(*y)).count().min(a);
    let at = |x: usize, y: usize| x * (b + 1) + y;
    let mut best: Vec<Vec<Option<(usize, usize)>>> = Vec::with_capacity(of_it + 1);
    for count in 0..=of_it {
        let mut of_count = vec![(count == 0).then_some((0, 0)); at(a, b) + 1];
        for x in (0..a).rev() {
            for y in (0..b).rev() {
                let pair = worth(x, y).and_then(|worth| {
                    let rest = if is_it(y) {
                        best.get(count.checked_sub(1)?)?[at(x + 1, y + 1)]?
                    } else {
                        of_count[at(x + 1, y + 1)]?
                    };
                    Some((rest.0 + usize::from(worth == CERTAIN), rest.1 + 1))
                });
                let without = of_count[at(x + 1, y)].max(of_count[at(x, y + 1)]);
                of_count[at(x, y)] = pair.max(without);
            }
        }
        best.push(of_count);
    }
    let certain = best.iter().filter_map(|best| Some(best[0]?.0)).max();
    let is_possible = |count: &usize| {
        best[*count][0].is_some_and(|(sure, pairs)| Some(sure) == certain && pairs >= needed)
    };
    (0..=of_it).rfind(is_possible).unwrap_or(0)
}

/// Which of the rows of one side is each row of the other, as many as possible. `worth` says whether two can be one pull,
/// and how much speaks for it. When both sides are in the order they were made in, pulls that cross are two pulls,
/// unless there would then be more than `most`. `before` says how much speaks against a pull that only the first side has
/// right before a row of the second one; it only counts among as many pairs.
pub fn in_common(
    (a, b): (usize, usize),
    in_order: bool,
    most: usize,
    worth: impl Fn(usize, usize) -> Option<u32>,
    before: impl Fn(usize) -> u32,
) -> Vec<Option<usize>> {
    let is_certain = |x: usize, y: usize| worth(x, y) == Some(CERTAIN);
    let without_order = || in_any_order(a, vec![None; b], &worth);
    if a > MOST_TO_COMPARE || b > MOST_TO_COMPARE {
        return without_order();
    }
    let pairs = |found: &[Option<usize>]| found.iter().flatten().count();
    let (_, found) = in_one_order_with(a, b, 0, &worth, |_, _| None, before);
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
    in_one_order_with(a, b, 0, worth, |_, _| None, |_| 0).1
}

/// The same when up to `guesses` pairs can also be ones that nothing speaks for, with what all of it is worth. See
/// [`in_common`] for `before`.
fn in_one_order_with(
    a: usize,
    b: usize,
    guesses: usize,
    worth: impl Fn(usize, usize) -> Option<u32>,
    guess: impl Fn(usize, usize) -> Option<u32>,
    before: impl Fn(usize) -> u32,
) -> (u32, Vec<Option<usize>>) {
    // The best that the rows from `x` and `y` on can reach with so many guesses.
    let at = |left: usize, x: usize, y: usize| (left * (a + 1) + x) * (b + 1) + y;
    let mut best = vec![0u32; at(guesses, a, b) + 1];
    let paired = |best: &[u32], left: usize, x: usize, y: usize| {
        if let Some(worth) = worth(x, y) {
            return Some((worth + best[at(left, x + 1, y + 1)], left));
        }
        let left = left.checked_sub(1)?;
        Some((guess(x, y)? + best[at(left, x + 1, y + 1)], left))
    };
    for left in 0..=guesses {
        for x in (0..a).rev() {
            for y in (0..b).rev() {
                let pair = paired(&best, left, x, y).map_or(0, |(worth, _)| worth);
                let alone = best[at(left, x + 1, y)].saturating_sub(before(y));
                let without = alone.max(best[at(left, x, y + 1)]);
                best[at(left, x, y)] = pair.max(without);
            }
        }
    }
    let mut found = vec![None; b];
    let (mut left, mut x, mut y) = (guesses, 0, 0);
    while x < a && y < b {
        let here = best[at(left, x, y)];
        // The first one here is the first one there.
        if let Some((_, rest)) = paired(&best, left, x, y).filter(|(worth, _)| *worth == here) {
            found[y] = Some(x);
            (left, x, y) = (rest, x + 1, y + 1);
        } else if here == best[at(left, x, y + 1)] {
            y += 1;
        } else {
            x += 1;
        }
    }
    (best[at(guesses, 0, 0)], found)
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

/// Finds a saved row for one more, if perhaps by giving others another one. What is certain does not move.
fn pair_one_more(
    a: usize,
    y: usize,
    found: &mut [Option<usize>],
    worth: impl Fn(usize, usize) -> Option<u32>,
) -> bool {
    let mut new_of = vec![None; a];
    for (y, x) in found.iter().enumerate() {
        if let Some(x) = x {
            new_of[*x] = Some(y);
        }
    }
    let is_certain = |x: usize, y: usize| worth(x, y) == Some(CERTAIN);
    let mut tried: Vec<bool> = (0..a)
        .map(|x| new_of[x].is_some_and(|y| is_certain(x, y)))
        .collect();
    let can = |x: usize, y: usize| worth(x, y).is_some();
    make_room(y, found, &mut new_of, &mut tried, &can)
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
/// as far as the catalog does not know better. Which ones, the order tells, or that there is no choice. No more of them
/// than it takes: without a proof both rows stay.
fn pair_the_unknown(
    saved: &Side<'_>,
    new: &Side<'_>,
    most: usize,
    found: &[Option<usize>],
    worth: impl Fn(usize, usize) -> Option<u32>,
    guess: impl Fn(usize, usize) -> Option<u32>,
) -> Option<Vec<Option<usize>>> {
    let (a, b) = (&saved.rows, &new.rows);
    let needed = a.len() + b.len() - most;
    let fits = |found: &Vec<Option<usize>>| found.iter().flatten().count() >= needed;
    if saved.is_sure && new.is_sure {
        // Which of several equal pulls the others are depends on the guessed ones too.
        return (0..=a.len().min(b.len()))
            .map(|guesses| in_one_order_with(a.len(), b.len(), guesses, &worth, &guess, |_| 0).1)
            .find(fits);
    }
    let is_free = |x: usize| !found.contains(&Some(x));
    let could = |x: usize, y: usize| {
        found[y] == Some(x) || (found[y].is_none() && is_free(x) && guess(x, y).is_some())
    };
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
    let pair = |x: usize, y: usize| could(x, y).then_some(POSSIBLE);
    // The ids of the game show the order of those that have one, and the new list has all of them in its order.
    let is_in_order = |better: &Vec<Option<usize>>| {
        let games = by_the_ids_of_the_game(a, better.iter().flatten().copied());
        let can_be = |x: usize, y: usize| {
            worth(games[x], y)
                .or_else(|| guess(games[x], y).filter(|_| better[y] == Some(games[x])))
        };
        let placed = in_one_order(games.len(), b.len(), can_be);
        !new.is_sure || placed.iter().flatten().count() == games.len()
    };
    there_is_no_choice
        .then(|| in_any_order(a.len(), found.to_vec(), pair))
        .filter(|better| better.iter().flatten().count() == needed && is_in_order(better))
}

/// The same by the order that the ids of the game give the pulls that have one, when that of the others is not known. An
/// unknown name is that of the pull in the same place, and the other rows are what is left.
fn pair_as_the_game_has_them(
    a: &[Row<'_>],
    b: usize,
    most: usize,
    worth: impl Fn(usize, usize) -> Option<u32>,
    guess: impl Fn(usize, usize) -> Option<u32>,
) -> Option<Vec<Option<usize>>> {
    let games = by_the_ids_of_the_game(a, 0..a.len());
    let is_game = |x: usize| games.contains(&x);
    (1..=games.len()).find_map(|guesses| {
        let worth_of = |x: usize, y: usize| worth(games[x], y);
        let guess_of = |x: usize, y: usize| guess(games[x], y);
        let (_, placed) = in_one_order_with(games.len(), b, guesses, worth_of, guess_of, |_| 0);
        let placed: Vec<Option<usize>> = placed.into_iter().map(|x| x.map(|x| games[x])).collect();
        let found = in_any_order(a.len(), placed.clone(), |x, y| {
            worth(x, y).filter(|_| !is_game(x) || placed[y] == Some(x))
        });
        (a.len() + b - found.iter().flatten().count() <= most).then_some(found)
    })
}

/// Those of the rows that have an id as the game gave it, in the order of these.
fn by_the_ids_of_the_game(a: &[Row<'_>], rows: impl IntoIterator<Item = usize>) -> Vec<usize> {
    let rows = rows.into_iter();
    let mut games: Vec<usize> = rows.filter(|x| a[*x].origin <= Origin::Game).collect();
    games.sort_by_key(|x| a[*x].id.parse::<i64>().unwrap_or(0));
    games
}

/// Whether kind and rarity allow that two names are one item.
pub fn looks_alike(a: &Item, b: &Item) -> bool {
    let kinds = Kind::parse(&a.kind).zip(Kind::parse(&b.kind));
    let ranks = (a.rank_from.max(b.rank_from) <= RankFrom::File).then_some((a.rank, b.rank));
    kinds.is_none_or(|(a, b)| a == b) && ranks.is_none_or(|(a, b)| a == b)
}

/// Sources with different names for an item nobody knows have each saved a pull. A row that knows it by several of them
/// shows it: it is every one of these, and the best one stays. Returns the ones that go, each with the one that stays.
/// `is_shown` says whether something shows that a pair is one pull; one that was only guessed says nothing about others.
fn join(
    saved: &[Row<'_>],
    new: &[Row<'_>],
    saved_of: &mut [Option<usize>],
    is_shown: impl Fn(usize, usize) -> bool,
) -> Vec<(usize, usize)> {
    let mut copies: Vec<(usize, usize)> = Vec::new();
    for y in 0..new.len() {
        let Some(mut best) = saved_of[y].filter(|x| is_shown(*x, y)) else {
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
    // Of two sources that contradict each other the first one stays, for good. Where a pull is that only the second one
    // has, it cannot say.
    let contradict = saved_is_sure && !agree && order.len() == saved.len();
    let is_sure = is_sure || contradict || order.len() <= 1;
    (order, is_sure)
}

/// For each row of a list whether only one of the pulls of its second can be it, both in their order. Of two equal pulls
/// a list that lacks one can have either, unless the pulls around it show which. `is_it` says whether a pull, by its
/// place, can be a row. When the list is not there in its order at all, nothing speaks against any.
pub fn only_one_can_be_it(
    pulls: usize,
    list: usize,
    is_it: impl Fn(usize, usize) -> bool,
) -> Vec<bool> {
    let mut first = Vec::with_capacity(list);
    let mut from = 0;
    for row in 0..list {
        let Some(at) = (from..pulls).find(|at| is_it(*at, row)) else {
            return vec![true; list];
        };
        first.push(at);
        from = at + 1;
    }
    let mut only = vec![true; list];
    let mut to = pulls;
    for row in (0..list).rev() {
        let latest = (0..to).rfind(|at| is_it(*at, row)).unwrap_or(first[row]);
        only[row] = latest == first[row];
        to = latest;
    }
    only
}

/// The same when nobody knows the order: for each row whether the list has every pull that the row can be. Then it does
/// not matter which of these it is. `row_of` says which row each pull is, as far as the list has it. A pull without one
/// can be any row that fits it, and then the pull of that row is the one without.
pub fn list_has_all_it_can_be(
    list: usize,
    row_of: &[Option<usize>],
    can_be: impl Fn(usize, usize) -> bool,
) -> Vec<bool> {
    let mut pull_of = vec![None; list];
    let mut lacks = Vec::new();
    for (at, row) in row_of.iter().enumerate() {
        match row {
            Some(row) => pull_of[*row] = Some(at),
            None => lacks.push(at),
        }
    }
    let mut has_all = vec![true; list];
    while let Some(at) = lacks.pop() {
        for row in 0..list {
            if has_all[row] && can_be(at, row) {
                has_all[row] = false;
                lacks.extend(pull_of[row]);
            }
        }
    }
    has_all
}

/// The order in which the ids the game gave rise, as they always do, when the pulls of a second are not in it. All others
/// stay where they are.
pub fn as_the_games_ids_rise(rows: &[(&str, Origin)]) -> Option<Vec<usize>> {
    let number = |at: &usize| rows[*at].0.parse::<i64>().unwrap_or(0);
    let places: Vec<usize> = (0..rows.len())
        .filter(|at| rows[*at].1 <= Origin::Game)
        .collect();
    if places.is_sorted_by_key(number) {
        return None;
    }
    let mut sorted = places.clone();
    sorted.sort_by_key(number);
    let mut order: Vec<usize> = (0..rows.len()).collect();
    for (place, at) in places.into_iter().zip(sorted) {
        order[place] = at;
    }
    Some(order)
}

/// For each pull of a second, in their order, whether it has an id of the game, or a rounded one that rises with these.
/// One that was rounded need not.
pub fn which_ids_fit(rows: &[(&str, Origin)]) -> Vec<bool> {
    let number = |id: &str| id.parse::<i64>().unwrap_or(0);
    let mut last = 0;
    let mut fits = Vec::with_capacity(rows.len());
    for (at, (id, origin)) in rows.iter().enumerate() {
        let mut behind = rows[at..].iter();
        let next = behind.find(|(_, origin)| *origin <= Origin::Game);
        let next = next.map_or(i64::MAX, |(id, _)| number(id));
        let is_between = last < number(id) && number(id) < next;
        let is_it = *origin <= Origin::Game || (*origin == Origin::Unclear && is_between);
        if is_it {
            last = number(id);
        }
        fits.push(is_it);
    }
    fits
}

fn ids_and_origins<T>(rows: &[(T, String, Origin)]) -> Vec<(&str, Origin)> {
    rows.iter()
        .map(|(_, id, origin)| (id.as_str(), *origin))
        .collect()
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
    if let Some(order) = as_the_games_ids_rise(&ids_and_origins(&rows)) {
        let mut all: Vec<Option<_>> = rows.into_iter().map(Some).collect();
        rows = order.into_iter().filter_map(|at| all[at].take()).collect();
        is_sure = rows.iter().all(|row| row.2 <= Origin::Game);
    }
    let fits = which_ids_fit(&ids_and_origins(&rows));
    for (row, fits) in rows.iter_mut().zip(fits) {
        if row.2 == Origin::Unclear && !fits {
            row.2 = Origin::Tool;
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

/// Puts rows that may be another one once more behind the pulls of their second. An id of the game stays as long as no
/// other row has it.
pub fn add_doubts<T>(
    owner: Owner<'_>,
    (time, pool): (&str, &str),
    pulls: &mut Vec<(T, String)>,
    doubts: impl Iterator<Item = (T, String, Origin)>,
) {
    for (row, id, origin) in doubts {
        let is_free = |id: &str| !pulls.iter().any(|(_, other)| other == id);
        let id = if origin.is_the_games() && is_free(&id) {
            id
        } else {
            let place = Place {
                at: pulls.len(),
                is_sure: false,
            };
            pull_id::own_at(owner.game, owner.uid, pool, time, place)
        };
        pulls.push((row, id));
    }
}

/// Fewer pulls than this were not made in the second these rows are of. Two new items that look alike can be one that two
/// sources call by two names, unless the game has given both an id. `rows` are pulls of their own as far as that is known.
pub fn at_least(rows: &[Row<'_>]) -> usize {
    let mut left: Vec<&Row<'_>> = rows.iter().filter(|row| !row.is_known).collect();
    let mut again = 0;
    while let Some(first) = left.first().copied() {
        let (alike, others): (Vec<&Row<'_>>, Vec<&Row<'_>>) = left
            .into_iter()
            .partition(|row| looks_alike(row.item, first.item));
        let with_its_name = |row: &&Row<'_>| {
            let same = alike
                .iter()
                .filter(|other| is_one_item(other.item, row.item));
            same.count()
        };
        let most = alike.iter().map(with_its_name).max().unwrap_or(0);
        let made_up = alike.iter().filter(|row| row.origin > Origin::Game);
        again += made_up.count().min(alike.len() - most);
        left = others;
    }
    rows.len() - again
}

/// How many pulls of a second are in no source that anybody has seen, when there are at least so many. It holds one or
/// ten.
pub fn missing(pulls: usize) -> usize {
    if (2..TEN).contains(&pulls) {
        TEN - pulls
    } else {
        0
    }
}
