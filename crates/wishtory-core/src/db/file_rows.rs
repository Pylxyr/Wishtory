//! What a file says, before it is compared with what is saved: which of its rows are one pull listed twice, where their
//! ids are from, and in which order the pulls of each second were made.
//!
//! No game lets anybody make more than ten pulls in one second, and a second of one pool holds one or ten. More rows
//! than ten prove that some are copies. As many or fewer prove nothing, and all of them stay.

use super::{
    FileAccount,
    meet::Rows,
    second::{self, TEN, is_one_item},
    stored::{Placed, Source, Stored},
};
use crate::{
    error::AppError,
    identity::{Item, Names, RankFrom},
    import_progress::Control,
    models::{Game, shared_wish_type},
    pull_id::{self, Form, MOST_IN_A_SECOND, Origin, Owner},
};
use std::{
    cmp::Ordering,
    collections::{BTreeMap, HashMap, HashSet},
};

/// So many seconds that all have every item twice show that the file lists everything twice.
const ENOUGH_SECONDS: usize = 3;

/// So many seconds on each side of one are looked at. The pulls of one source stand together.
const NEIGHBOURS: usize = 8;

/// One real id in a hundred looks as if a tool had rounded it. A tool either rounds all ids or none, so one in its file is
/// whole when others of its second are, or some just before and just after it. Among the saved pulls and in our own files
/// that proves nothing: every pull can be from another source. Takes the seconds of one pool, oldest first.
fn believe_what_the_neighbours_show(seconds: &mut [Vec<&mut Origin>]) {
    let is_whole = |origin: &&mut Origin| **origin <= Origin::Game;
    let from_the_game: Vec<(usize, bool)> = seconds
        .iter()
        .enumerate()
        .filter(|(_, second)| second.iter().any(|origin| origin.is_the_games()))
        .map(|(at, second)| (at, second.iter().any(is_whole)))
        .collect();
    let shows = |some: &[(usize, bool)]| some.iter().any(|(_, is_whole)| *is_whole);
    for (place, (at, has_a_whole_one)) in from_the_game.iter().enumerate() {
        let before = &from_the_game[place.saturating_sub(NEIGHBOURS)..place];
        let after = &from_the_game[place + 1..from_the_game.len().min(place + 1 + NEIGHBOURS)];
        if *has_a_whole_one || (shows(before) && shows(after)) {
            for origin in &mut seconds[*at] {
                if **origin == Origin::Unclear {
                    **origin = Origin::Game;
                }
            }
        }
    }
}

/// The pulls of a file.
#[derive(Debug, Default)]
pub struct FileRows {
    /// By time and pool.
    pub seconds: BTreeMap<(String, String), Rows>,
    /// Rows that are another one once more.
    pub listed_twice: usize,
    /// Rows beyond any number of pulls that can be sorted.
    pub too_many: usize,
}

struct Row<'a> {
    item: Item,
    id: &'a str,
    origin: Origin,
    is_known: bool,
    /// Its place in the file.
    at: usize,
}

type Second<'a> = (&'a str, &'a str);

struct Reader<'a> {
    from: &'a FileAccount,
    rows: Vec<Row<'a>>,
    /// The rows of every second that are pulls of their own, in the order of the file.
    seconds: BTreeMap<Second<'a>, Vec<usize>>,
    /// Seconds whose order got lost when copies went.
    out_of_order: HashSet<Second<'a>>,
    /// The rows that may be another pull of their second once more, as our own file says or as they look.
    doubts: BTreeMap<Second<'a>, Vec<usize>>,
    done: FileRows,
}

pub fn read(
    owner: Owner<'_>,
    form: &Form<'_>,
    names: &Names,
    from: &FileAccount,
    control: &Control,
) -> Result<FileRows, AppError> {
    let mut reader = Reader::new(owner.game, form, names, from, control)?;
    if !from.is_ours {
        reader.look_at_the_neighbours();
        control.check()?;
        reader.find_the_ids_an_app_filled_in();
        reader.drop_whole_lists();
    }
    control.check()?;
    reader.drop_rows_with_one_id();
    if !from.is_ours {
        control.check()?;
        reader.drop_what_is_too_much();
    }
    reader.sort(control)
}

impl<'a> Reader<'a> {
    fn new(
        game: Game,
        form: &Form<'_>,
        names: &Names,
        from: &'a FileAccount,
        control: &Control,
    ) -> Result<Self, AppError> {
        let mut done = FileRows::default();
        let mut rows = Vec::with_capacity(from.account.pulls.len());
        let mut seconds: BTreeMap<Second<'_>, Vec<usize>> = BTreeMap::new();
        let mut doubts: BTreeMap<Second<'_>, Vec<usize>> = BTreeMap::new();
        for (at, pull) in from.account.pulls.iter().enumerate() {
            control.check()?;
            let pool = shared_wish_type(game.as_str(), &pull.gacha_type);
            let key = (pull.time.as_str(), pool);
            let second = seconds.entry(key).or_default();
            if second.len() + doubts.get(&key).map_or(0, Vec::len) >= MOST_IN_A_SECOND {
                done.too_many += 1;
                continue;
            }
            if from.maybe_twice.contains(&at) {
                doubts.entry(key).or_default().push(rows.len());
            } else {
                second.push(rows.len());
            }
            let rank_from = if from.worked_out.contains(&at) {
                RankFrom::Counters
            } else {
                RankFrom::File
            };
            let item = names.describe(game, pull, rank_from);
            let origin = match form.origin(&pull.id, &pull.gacha_type, &pull.time) {
                Origin::Unclear if from.whole_ids.contains(&at) => Origin::Game,
                origin => origin,
            };
            rows.push(Row {
                is_known: names.get(game, &item.item_id).is_some(),
                item,
                id: &pull.id,
                origin,
                at,
            });
        }
        Ok(Self {
            from,
            rows,
            seconds,
            out_of_order: HashSet::new(),
            doubts,
            done,
        })
    }

    fn look_at_the_neighbours(&mut self) {
        let mut origins: Vec<Option<&mut Origin>> = self
            .rows
            .iter_mut()
            .map(|row| Some(&mut row.origin))
            .collect();
        let mut pools: HashMap<&str, Vec<Vec<&mut Origin>>> = HashMap::new();
        for ((_, pool), rows) in &self.seconds {
            let of_second = rows.iter().filter_map(|at| origins[*at].take()).collect();
            pools.entry(pool).or_default().push(of_second);
        }
        for seconds in pools.values_mut() {
            believe_what_the_neighbours_show(seconds);
        }
    }

    /// UIGF asks an app to fill in a missing id by counting back from the next pull that has one. The ids of the game
    /// count the pulls of a whole server, so two pulls of one person at different times never follow each other.
    fn find_the_ids_an_app_filled_in(&mut self) {
        let mut ids: Vec<(i64, usize)> = (0..self.rows.len())
            .filter(|at| self.rows[*at].origin.is_the_games())
            .filter_map(|at| Some((self.rows[at].id.parse().ok()?, at)))
            .collect();
        ids.sort_unstable();
        let time_of = |at: usize| self.from.account.pulls[self.rows[at].at].time.as_str();
        let mut made_up = Vec::new();
        for run in ids.chunk_by(|a, b| b.0 - a.0 <= 1) {
            let (Some(first), Some(last)) = (run.first(), run.last()) else {
                continue;
            };
            if run.iter().any(|(_, at)| time_of(*at) != time_of(first.1)) {
                made_up.extend(
                    run.iter()
                        .filter(|(id, _)| *id != last.0)
                        .map(|(_, at)| *at),
                );
            }
        }
        for at in made_up {
            self.rows[at].origin = Origin::Tool;
        }
    }

    /// An id of the game that comes again is one pull listed twice, or names nothing. That of a tool is only when the
    /// tool has numbered the pulls: one made of the time and the item is the same for two equal weapons of a ten-pull.
    fn drop_rows_with_one_id(&mut self) {
        let numbered = self.pools_with_numbers();
        let mut with_id: HashMap<&str, Vec<(Second<'a>, usize)>> = HashMap::new();
        for (second, rows) in &self.seconds {
            for at in rows {
                if self.rows[*at].origin != Origin::None {
                    let id = self.rows[*at].id;
                    with_id.entry(id).or_default().push((*second, *at));
                }
            }
        }
        let mut gone = HashSet::new();
        let mut names_nothing = Vec::new();
        for rows in with_id.into_values().filter(|rows| rows.len() > 1) {
            let (second, first) = rows[0];
            let is_one_second = rows.iter().all(|(other, _)| *other == second);
            let could_be_one = |a: usize, b: usize| {
                let (a, b) = (&self.rows[a], &self.rows[b]);
                // Under an id of the game, an item nobody knows may be the known one in another language.
                is_one_item(&a.item, &b.item)
                    || (a.origin <= Origin::Game && !(a.is_known && b.is_known))
            };
            let all_one = is_one_second && rows.iter().all(|(_, at)| could_be_one(first, *at));
            // A tool that rounds gives neighbours in a ten-pull one id, and nothing in the id tells.
            let is_twice = all_one
                && match self.rows[first].origin {
                    Origin::Record | Origin::Game | Origin::Own => true,
                    Origin::Tool => self.from.is_ours || numbered.contains(second.1),
                    Origin::Unclear | Origin::None => false,
                };
            if is_twice {
                // The one with a name the catalog knows says the most.
                let kept = rows.iter().find(|(_, at)| self.rows[*at].is_known);
                let kept = kept.map_or(first, |(_, at)| *at);
                gone.extend(rows.iter().map(|(_, at)| *at).filter(|at| *at != kept));
            } else if self.rows[first].origin == Origin::Game {
                names_nothing.extend(rows.iter().map(|(_, at)| *at));
            }
        }
        for at in names_nothing {
            self.rows[at].origin = Origin::None;
        }
        self.done.listed_twice += gone.len();
        for rows in self.seconds.values_mut() {
            rows.retain(|at| !gone.contains(at));
        }
    }

    /// The pools in which the ids of a tool count the pulls one by one.
    fn pools_with_numbers(&self) -> HashSet<&'a str> {
        let mut ids: HashMap<&str, Vec<i64>> = HashMap::new();
        for ((_, pool), rows) in &self.seconds {
            let of_tools = rows
                .iter()
                .filter(|at| self.rows[**at].origin == Origin::Tool);
            ids.entry(pool)
                .or_default()
                .extend(of_tools.filter_map(|at| self.rows[*at].id.parse::<i64>().ok()));
        }
        ids.into_iter()
            .filter(|(_, ids)| {
                let mut ids = ids.clone();
                ids.dedup();
                let steps: Vec<i64> = ids.windows(2).map(|two| two[1] - two[0]).collect();
                steps.len() >= 2
                    && steps[0].abs() == 1
                    && steps.iter().all(|step| *step == steps[0])
            })
            .map(|(pool, _)| pool)
            .collect()
    }

    /// The rows of a second by their items.
    fn by_item(&self, rows: &[usize]) -> Vec<Vec<usize>> {
        let mut groups: Vec<Vec<usize>> = Vec::new();
        for at in rows {
            let is_it = |group: &&mut Vec<usize>| {
                is_one_item(&self.rows[group[0]].item, &self.rows[*at].item)
            };
            if let Some(group) = groups.iter_mut().find(is_it) {
                group.push(*at);
            } else {
                groups.push(vec![*at]);
            }
        }
        groups
    }

    /// When every pull of the file is there twice, or more often, the file has been put together from several that are
    /// alike. Every second then has one pull or ten so many times.
    fn drop_whole_lists(&mut self) {
        let mut common = 0;
        for rows in self.seconds.values() {
            for group in self.by_item(rows) {
                common = greatest_common_divisor(common, group.len());
            }
            if common == 1 {
                return;
            }
        }
        let is_sure = self.seconds.len() >= ENOUGH_SECONDS
            || self.seconds.values().any(|rows| rows.len() > TEN);
        if common == 0 || !is_sure {
            return;
        }
        let fits = |times: usize, can_be: fn(usize) -> bool| {
            common.is_multiple_of(times)
                && self.seconds.values().all(|rows| can_be(rows.len() / times))
        };
        let whole = |pulls| pulls == 1 || pulls == TEN;
        // A list that lacks some pulls can have been put together too.
        let (times, is_whole) = if let Some(times) = (1..=common).find(|n| fits(*n, whole)) {
            (times, true)
        } else if let Some(times) = (2..=common).find(|n| fits(*n, |pulls| pulls <= TEN)) {
            (times, false)
        } else {
            return;
        };
        if times == 1 {
            return;
        }
        let seconds: Vec<Second<'a>> = self.seconds.keys().copied().collect();
        for second in seconds {
            let kept = self.one_of(&self.seconds[&second], times);
            // Lists that lack some pulls and are not in one order may lack different ones.
            if let Some(kept) = kept.filter(|(_, is_in_order)| is_whole || *is_in_order) {
                self.keep(second, kept);
            }
        }
    }

    /// More rows than anybody can make pulls in a second. And a second has one or ten, so when a few are left of it and
    /// all of them are there twice, that may be one pull or two: one counts, and the other stays beside it.
    fn drop_what_is_too_much(&mut self) {
        let seconds: Vec<Second<'a>> = self.seconds.keys().copied().collect();
        for second in seconds {
            let rows = &self.seconds[&second];
            if rows.len() > TEN {
                if let Some(kept) = self.the_ten_of(rows) {
                    self.keep(second, kept);
                }
            } else if rows.len() < TEN {
                let groups = self.by_item(rows);
                let times = groups.iter().map(Vec::len).fold(0, greatest_common_divisor);
                let pulls = if times > 1 {
                    self.one_of(rows, times)
                } else {
                    None
                };
                // Two ids of the game are two pulls.
                let can_be_one = |same: &Vec<usize>| {
                    let id = |at: &usize| (self.rows[*at].origin, self.rows[*at].id);
                    let is_it = |(a, b)| pull_id::can_be_one_pull(id(a), id(b));
                    let pairs = same.iter().enumerate();
                    pairs
                        .flat_map(|(at, a)| same[at + 1..].iter().map(move |b| (a, b)))
                        .all(is_it)
                };
                let Some((pulls, is_in_order)) =
                    pulls.filter(|(pulls, _)| pulls.iter().all(can_be_one))
                else {
                    continue;
                };
                if !is_in_order {
                    self.out_of_order.insert(second);
                }
                let kept: Vec<usize> = pulls.iter().map(|same| self.best_of(same)).collect();
                let others = rows.iter().copied().filter(|at| !kept.contains(at));
                self.doubts.entry(second).or_default().extend(others);
                self.seconds.insert(second, kept);
            }
        }
    }

    /// Keeps the best row of each pull. Every one comes with its copies.
    fn keep(&mut self, second: Second<'a>, (pulls, is_in_order): (Vec<Vec<usize>>, bool)) {
        let rows: usize = pulls.iter().map(Vec::len).sum();
        self.done.listed_twice += rows - pulls.len();
        if !is_in_order {
            self.out_of_order.insert(second);
        }
        let kept = pulls.iter().map(|same| self.best_of(same)).collect();
        self.seconds.insert(second, kept);
    }

    /// Ten pulls that explain a second with more rows than that. Each comes with its copies.
    fn the_ten_of(&self, rows: &[usize]) -> Option<(Vec<Vec<usize>>, bool)> {
        if rows.len().is_multiple_of(TEN)
            && let Some(found) = self.one_of(rows, rows.len() / TEN)
        {
            return Some(found);
        }
        // Rows that say exactly the same.
        let mut distinct: Vec<Vec<usize>> = Vec::new();
        for at in rows {
            let row = &self.rows[*at];
            let is_it = |same: &&mut Vec<usize>| {
                let other = &self.rows[same[0]];
                row.origin != Origin::None
                    && row.id == other.id
                    && is_one_item(&row.item, &other.item)
            };
            match distinct.iter_mut().find(is_it) {
                Some(same) => same.push(*at),
                None => distinct.push(vec![*at]),
            }
        }
        if distinct.len() == TEN {
            return Some((distinct, true));
        }
        self.two_lists(rows)
    }

    /// Two lists one behind the other, each in the order of the pulls, of which one lacks some or both do. Where the
    /// second begins is not written anywhere. So this only counts when all ways to divide the rows give the same ten
    /// pulls, and there is none that needs fewer: then nobody knows what the tenth was.
    fn two_lists(&self, rows: &[usize]) -> Option<(Vec<Vec<usize>>, bool)> {
        let is_one = |a: usize, b: usize| is_one_item(&self.rows[a].item, &self.rows[b].item);
        let mut found: Option<(Vec<Vec<usize>>, bool)> = None;
        for begin in rows.len().saturating_sub(TEN).max(1)..=TEN.min(rows.len() - 1) {
            let (first, second) = rows.split_at(begin);
            let same = second::in_one_order(first.len(), second.len(), |x, y| {
                is_one(first[x], second[y]).then_some(1)
            });
            let pulls = rows.len() - same.iter().flatten().count();
            if pulls > TEN {
                continue;
            }
            if pulls < TEN || !self.is_the_only_way(first, second, &same) {
                return None;
            }
            // The order is only sure when it is the same with every common pull as early as it can be, and as late.
            let (ten, is_in_order) = merged(first, second, &same);
            let backwards = |list: &[usize]| -> Vec<usize> { list.iter().rev().copied().collect() };
            let (last_first, last_second) = (backwards(first), backwards(second));
            let late = second::in_one_order(first.len(), second.len(), |x, y| {
                is_one(last_first[x], last_second[y]).then_some(1)
            });
            let (from_behind, _) = merged(&last_first, &last_second, &late);
            let are_alike = |a: &[Vec<usize>], b: &mut dyn Iterator<Item = &Vec<usize>>| {
                a.iter().zip(b).all(|(a, b)| is_one(a[0], b[0]))
            };
            let is_in_order = is_in_order && are_alike(&ten, &mut from_behind.iter().rev());
            let Some((others, was_in_order)) = &mut found else {
                found = Some((ten, is_in_order));
                continue;
            };
            let mut left: Vec<usize> = others.iter().map(|same| same[0]).collect();
            for same in &ten {
                let there = left.iter().position(|at| is_one(*at, same[0]))?;
                left.remove(there);
            }
            *was_in_order &= is_in_order && are_alike(others, &mut ten.iter());
        }
        found
    }

    /// Whether every way to find so many common pulls in two lists finds the same items.
    fn is_the_only_way(&self, first: &[usize], second: &[usize], same: &[Option<usize>]) -> bool {
        let is_one = |a: usize, b: usize| is_one_item(&self.rows[a].item, &self.rows[b].item);
        let count = |same: &[Option<usize>], item: usize| {
            let found = same.iter().flatten();
            found.filter(|x| is_one(first[**x], item)).count()
        };
        second.iter().all(|item| {
            // As many of this item as can be, and as few.
            [1_001, 999].into_iter().all(|worth| {
                let another = second::in_one_order(first.len(), second.len(), |x, y| {
                    let worth = if is_one(second[y], *item) {
                        worth
                    } else {
                        1_000
                    };
                    is_one(first[x], second[y]).then_some(worth)
                });
                count(&another, *item) == count(same, *item)
            })
        })
    }

    /// The pulls of a second that is listed so many times, each with its copies, and whether they are in the order they
    /// were made in. `None` when an item is not there often enough, or has more ids of the game than it has pulls then: two
    /// of them are two pulls.
    fn one_of(&self, rows: &[usize], times: usize) -> Option<(Vec<Vec<usize>>, bool)> {
        let groups = self.by_item(rows);
        if groups
            .iter()
            .any(|group| !group.len().is_multiple_of(times))
        {
            return None;
        }
        let count = rows.len() / times;
        let are_one = |rows: &[usize]| {
            let first = &self.rows[rows[0]].item;
            rows.iter()
                .all(|at| is_one_item(first, &self.rows[*at].item))
                && !self.have_two_ids_of_the_game(rows)
        };
        // One list after the other, or every row several times in its place.
        let lists: Vec<Vec<usize>> = (0..count)
            .map(|at| rows.iter().skip(at).step_by(count).copied().collect())
            .collect();
        if lists.iter().all(|same| are_one(same)) {
            return Some((lists, true));
        }
        let doubled: Vec<Vec<usize>> = rows.chunks(times).map(<[_]>::to_vec).collect();
        if doubled.iter().all(|same| are_one(same)) {
            return Some((doubled, true));
        }
        let mut pulls: Vec<Vec<usize>> = groups
            .into_iter()
            .flat_map(|mut group| {
                group.sort_by_key(|at| self.rows[*at].origin > Origin::Game);
                let pulls = group.len() / times;
                (0..pulls).map(move |at| group.iter().skip(at).step_by(pulls).copied().collect())
            })
            .collect();
        pulls.sort_by_key(|same: &Vec<usize>| same[0]);
        let is_right = !pulls.iter().any(|same| self.have_two_ids_of_the_game(same));
        is_right.then_some((pulls, false))
    }

    fn have_two_ids_of_the_game(&self, rows: &[usize]) -> bool {
        let rows = rows.iter().map(|at| &self.rows[*at]);
        let mut ids = rows
            .filter(|row| row.origin <= Origin::Game)
            .map(|row| row.id);
        ids.next().is_some_and(|first| ids.any(|id| id != first))
    }

    /// The row of a pull that says the most.
    fn best_of(&self, same: &[usize]) -> usize {
        let says = |at: &&usize| {
            let row = &self.rows[**at];
            (!row.is_known, row.origin, row.item.rank_from)
        };
        same.iter().min_by_key(says).copied().unwrap_or(same[0])
    }

    /// Which way the ids of a tool go in each pool, from one second to the next. Without one they say nothing.
    fn directions(&self) -> HashMap<&'a str, Ordering> {
        let mut pools: HashMap<&str, (i64, i64, Option<Ordering>)> = HashMap::new();
        for ((_, pool), rows) in &self.seconds {
            let ids = rows
                .iter()
                .filter(|at| self.rows[**at].origin == Origin::Tool)
                .filter_map(|at| self.rows[*at].id.parse::<i64>().ok());
            let Some((low, high)) = ids.fold(None, |ends: Option<(i64, i64)>, id| {
                let (low, high) = ends.unwrap_or((id, id));
                Some((low.min(id), high.max(id)))
            }) else {
                continue;
            };
            let Some((last_low, last_high, way)) = pools.get(pool).copied() else {
                pools.insert(pool, (low, high, None));
                continue;
            };
            let here = if last_high < low {
                Ordering::Greater
            } else if high < last_low {
                Ordering::Less
            } else {
                Ordering::Equal
            };
            let way = way.map_or(here, |way| if way == here { way } else { Ordering::Equal });
            pools.insert(pool, (low, high, Some(way)));
        }
        pools
            .into_iter()
            .filter_map(|(pool, (_, _, way))| Some((pool, way?)))
            .collect()
    }

    /// Puts the rows of every second in the order the pulls were made in, as far as the file shows it.
    fn sort(mut self, control: &Control) -> Result<FileRows, AppError> {
        let directions = self.directions();
        let whole = self.pools_with_every_pull();
        for ((time, pool), mut rows) in std::mem::take(&mut self.seconds) {
            control.check()?;
            let number = |at: &usize| self.rows[*at].id.parse::<i64>().unwrap_or(0);
            let mut is_sure = self.from.is_in_order && !self.out_of_order.contains(&(time, pool));
            if self.from.is_ours {
                let ids: Vec<(&str, Origin)> = rows
                    .iter()
                    .map(|at| (self.rows[*at].id, self.rows[*at].origin))
                    .collect();
                let (order, by_ids) = second::order_by_ids(&ids);
                rows = order.into_iter().map(|at| rows[at]).collect();
                is_sure = by_ids;
            } else {
                let of_the_game: Vec<i64> = rows
                    .iter()
                    .filter(|at| self.rows[**at].origin.is_the_games())
                    .map(number)
                    .collect();
                let all_have_one = of_the_game.len() == rows.len();
                let falls = of_the_game.is_sorted_by(|a, b| a >= b);
                let rises = of_the_game.is_sorted();
                if of_the_game.len() > 1 && (falls || rises) && falls != rises {
                    if falls {
                        rows.reverse();
                    }
                    is_sure = true;
                } else if all_have_one {
                    // Neighbours that were rounded to one id stay as the file has them.
                    rows.sort_by_key(number);
                    is_sure |= rows.is_sorted_by(|a, b| number(a) < number(b));
                } else if rows.iter().all(|at| self.rows[*at].origin == Origin::Tool) {
                    match directions.get(pool) {
                        Some(Ordering::Greater) => {
                            rows.sort_by_key(number);
                            is_sure = true;
                        }
                        Some(Ordering::Less) => {
                            rows.sort_by_key(|at| std::cmp::Reverse(number(at)));
                            is_sure = true;
                        }
                        // Most count from the oldest pull, so this list has the newest first.
                        _ if !is_sure && rows.is_sorted_by(|a, b| number(a) > number(b)) => {
                            rows.reverse();
                        }
                        _ => {}
                    }
                } else if of_the_game.len() > 1 {
                    is_sure = false;
                }
            }
            is_sure |= rows.len() == 1;
            let doubts = self.doubts.remove(&(time, pool)).unwrap_or_default();
            let is_alone = rows.len() == 1
                && doubts.is_empty()
                && whole.get(pool).is_some_and(|oldest| *oldest < time);
            let rows = Rows {
                list: rows
                    .iter()
                    .map(|at| self.placed(*at, false))
                    .chain(doubts.iter().map(|at| self.placed(*at, true)))
                    .collect(),
                is_sure,
                is_one_list: !self.from.is_ours,
                is_alone,
            };
            let second = (time.to_owned(), pool.to_owned());
            self.done.seconds.insert(second, rows);
        }
        Ok(self.done)
    }

    /// The pools of which the list has every pull after its oldest second, as far as it shows: no ten-pull there lacks one.
    /// With the time of that second, which can be the end of a ten-pull the list was cut in. Our own files say themselves
    /// what may be there twice.
    fn pools_with_every_pull(&self) -> HashMap<&'a str, &'a str> {
        let mut oldest: HashMap<&str, &str> = HashMap::new();
        let mut has_holes = HashSet::new();
        for ((time, pool), rows) in self.seconds.iter().filter(|_| !self.from.is_ours) {
            if *oldest.entry(pool).or_insert(time) != *time && second::missing(rows.len()) > 0 {
                has_holes.insert(*pool);
            }
        }
        oldest.retain(|pool, _| !has_holes.contains(pool));
        oldest
    }

    fn placed(&self, at: usize, maybe_twice: bool) -> Placed {
        let row = &self.rows[at];
        let pull = &self.from.account.pulls[row.at];
        let has_an_id = row.origin != Origin::None && pull_id::is_usable(row.id);
        Placed {
            row: Stored {
                id: if has_an_id { row.id } else { "" }.to_owned(),
                time: pull.time.clone(),
                seq: 0,
                wish_type: pull.gacha_type.clone(),
                gacha_id: pull.gacha_id.clone(),
                source: Source::of_file(row.id, row.origin),
                count: pull.count,
                maybe_twice,
                is_proven: self.from.proven.contains(&row.at),
                channel_is_known: self.from.known_channels.contains(&row.at),
                item_row: 0,
                item: row.item.clone(),
            },
            origin: row.origin,
        }
    }
}

/// Two lists of one second as one, each pull with its rows, and whether there is only one order that fits both. `same`
/// says which row of the first list each of the second is.
fn merged(first: &[usize], second: &[usize], same: &[Option<usize>]) -> (Vec<Vec<usize>>, bool) {
    let mut pulls = Vec::new();
    let mut is_in_order = true;
    let (mut x, mut y) = (0, 0);
    while x < first.len() || y < second.len() {
        let next = (y..second.len()).find(|y| same[*y].is_some());
        let ends = next.map_or((first.len(), second.len()), |y| {
            (same[y].unwrap_or(first.len()), y)
        });
        // What only one of them has stands between what both have.
        is_in_order &= x == ends.0 || y == ends.1;
        pulls.extend(first[x..ends.0].iter().map(|at| vec![*at]));
        pulls.extend(second[y..ends.1].iter().map(|at| vec![*at]));
        (x, y) = ends;
        if next.is_some() {
            pulls.push(vec![first[x], second[y]]);
            (x, y) = (x + 1, y + 1);
        }
    }
    (pulls, is_in_order)
}

pub fn greatest_common_divisor(a: usize, b: usize) -> usize {
    if b == 0 {
        a
    } else {
        greatest_common_divisor(b, a % b)
    }
}
