//! Saving the pulls of a file; the rules are at the top of `merge.rs`.
//!
//! Every row of a file is one pull, whatever it says about ids: rows that share an id, or have none, get one of
//! Wishtory's own. First the rows find their saved pull by the id. The ones left over find it by what came out of the
//! same pool in the same second. What is new after that is added.

use super::{
    AccountPulls, FileAccount, coverage,
    items::{ItemTable, Trust},
    merge::{self, Saved, Source, Stored},
};
use crate::{
    error::AppError,
    identity::{Item, Names, same_item},
    models::{Game, Pull, is_rerun_gacha_type, shared_wish_type},
    pull_id::{self, Owner},
};
use rusqlite::Transaction;
use std::collections::{HashMap, HashSet};

/// What became of a row of the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fate {
    /// Not known yet; in the end, a new pull.
    Open,
    /// It is this saved pull.
    Known(usize),
    /// It is no pull of its own, or cannot be one.
    Dropped,
}

struct Incoming<'a> {
    pull: &'a Pull,
    item: Item,
    /// "" when the row has no id that can be used.
    id: &'a str,
    second: Second<'a>,
    fate: Fate,
}

/// A second of one pool: its time and the wish type all records of the pool share.
type Second<'a> = (&'a str, &'a str);

fn second_of<'a>(game: Game, time: &'a str, wish_type: &'a str) -> Second<'a> {
    (time, shared_wish_type(game.as_str(), wish_type))
}

fn is_one_item(a: &Item, b: &Item) -> bool {
    a == b || same_item(a, b)
}

struct FileMerge<'a> {
    names: &'a Names,
    file: &'a AccountPulls,
    owner: Owner<'a>,
    rows: Vec<Incoming<'a>>,
    /// The pulls of the account as they are, oldest first, and where to find them.
    saved: &'a [Stored],
    seconds: HashMap<Second<'a>, Vec<usize>>,
    /// Seconds in which the file has the ids of the game. One in a hundred of those looks like a rounded number, which
    /// proves nothing alone.
    with_real_ids: HashSet<Second<'a>>,
    /// Whether a row of the file was found to be this saved pull.
    taken: Vec<bool>,
    /// Saved pulls that turned out to be another one under another name.
    copies: Vec<usize>,
    done: Saved,
}

/// Saves the pulls of a file and raises the revision of the account when anything changed.
pub fn save_file(
    tx: &Transaction<'_>,
    names: &Names,
    from: &FileAccount,
) -> Result<Saved, AppError> {
    let file = &from.account;
    if file.pulls.is_empty() {
        return Ok(Saved::default()); // nothing to remember an account for
    }
    let (account, zone) = match merge::account_of(tx, file.game, &file.uid)? {
        Some(known) => known,
        None => (merge::add_account(tx, file)?, file.tz),
    };
    let saved = merge::all_stored(tx, account)?;
    let mut merge = FileMerge::new(names, file, zone, &saved);
    // Our own files are in order, whatever tools their ids are from.
    let falling = if from.coverage.is_empty() {
        merge.pools_with_falling_ids()
    } else {
        HashSet::new()
    };
    let unclear = merge.compare_the_ids_in_the_file();
    merge.forget_falling_ids(&falling);
    let unclear = merge.find_by_id(unclear);
    merge.forget_the_ids_of(&unclear);
    merge.find_by_content();
    merge.join_rows_the_file_shows_to_be_one();
    merge.refuse_what_the_game_rules_out();
    let changed = merge.write(tx, account)?;
    let done = merge.done;
    if coverage::add_file(tx, account, from)? || changed {
        merge::raise_revision(tx, account)?;
    }
    Ok(done)
}

impl<'a> FileMerge<'a> {
    fn new(names: &'a Names, file: &'a AccountPulls, zone: i32, saved: &'a [Stored]) -> Self {
        let mut seconds: HashMap<Second<'_>, Vec<usize>> = HashMap::new();
        for (at, row) in saved.iter().enumerate() {
            seconds
                .entry(second_of(file.game, &row.time, &row.wish_type))
                .or_default()
                .push(at);
        }
        let incoming = |pull: &'a Pull| Incoming {
            pull,
            item: names.describe(file.game, pull, false),
            id: if pull_id::is_usable(&pull.id) {
                &pull.id
            } else {
                ""
            },
            second: second_of(file.game, &pull.time, &pull.gacha_type),
            fate: Fate::Open,
        };
        let owner = Owner {
            game: file.game,
            uid: &file.uid,
            zone,
        };
        let rows: Vec<Incoming<'_>> = file.pulls.iter().map(incoming).collect();
        let with_real_ids = rows
            .iter()
            .filter(|row| owner.got_from_the_game(row.id, &row.pull.gacha_type, &row.pull.time))
            .map(|row| row.second)
            .collect();
        Self {
            names,
            file,
            owner,
            rows,
            with_real_ids,
            taken: vec![false; saved.len()],
            copies: Vec::new(),
            saved,
            seconds,
            done: Saved::default(),
        }
    }

    /// Whether the id of a row in the file is one only the game gives.
    fn is_the_games(&self, row: &Incoming<'_>) -> bool {
        let pull = row.pull;
        self.owner
            .got_from_the_game(row.id, &pull.gacha_type, &pull.time)
    }

    /// The same for a saved pull.
    fn has_the_games_id(&self, saved: &Stored) -> bool {
        self.owner
            .got_from_the_game(&saved.id, &saved.wish_type, &saved.time)
    }

    fn is_known(&self, item: &Item) -> bool {
        self.names.get(self.file.game, &item.item_id).is_some()
    }

    /// Whether the file has the ids of the game without their last digits. Two pulls a few places apart then have one
    /// id, even when both are the same weapon.
    fn has_rounded_ids(&self) -> bool {
        let is_whole = |row: &Incoming<'_>| self.owner.is_whole(row.id, &row.pull.time);
        let (whole, rounded): (Vec<bool>, Vec<bool>) = self
            .rows
            .iter()
            .filter_map(is_whole)
            .partition(|whole| *whole);
        rounded.len() > whole.len()
    }

    /// Rows that share an id are one pull that is listed twice, or show that the id names nothing. Returns the seconds
    /// such an id is in.
    fn compare_the_ids_in_the_file(&mut self) -> HashSet<Second<'a>> {
        let are_rounded = self.has_rounded_ids();
        let mut first: HashMap<&str, usize> = HashMap::new();
        let mut again: Vec<usize> = Vec::new();
        let mut names_nothing: HashSet<&str> = HashSet::new();
        for (at, row) in self.rows.iter().enumerate() {
            if row.id.is_empty() {
                continue;
            }
            let known = *first.entry(row.id).or_insert(at);
            if known == at {
                continue;
            }
            again.push(at);
            let known = &self.rows[known];
            let one_item = is_one_item(&row.item, &known.item)
                // Under an id of the game, an item nobody knows may be the known one in another language.
                || (self.is_the_games(row)
                    && !(self.is_known(&row.item) && self.is_known(&known.item)));
            if are_rounded || row.second != known.second || !one_item {
                names_nothing.insert(row.id);
            }
        }
        for at in again {
            if !names_nothing.contains(self.rows[at].id) {
                self.rows[at].fate = Fate::Dropped;
                self.done.listed_twice += 1;
            }
        }
        let mut unclear = HashSet::new();
        for row in &mut self.rows {
            if names_nothing.contains(row.id) {
                row.id = "";
                unclear.insert(row.second);
            }
        }
        unclear
    }

    /// The pools a tool has numbered from the newest pull on. Every id of the file counts for that, those that name
    /// nothing too.
    fn pools_with_falling_ids(&self) -> HashSet<&'a str> {
        // For each pool the last id with its time, and how often the ids went up and down from one second to another.
        let mut pools: HashMap<&str, (&str, i64, i64)> = HashMap::new();
        for row in &self.rows {
            if row.id.is_empty() || self.is_the_games(row) {
                continue;
            }
            let (time, pool) = row.second;
            let id = pull_id::place(row.id);
            let (before, last, rises) = pools.entry(pool).or_insert((time, id, 0));
            if *before != time {
                *rises += (id - *last).signum();
                (*before, *last) = (time, id);
            }
        }
        let falls = |(pool, (_, _, rises))| (rises < 0).then_some(pool);
        pools.into_iter().filter_map(falls).collect()
    }

    /// Falling ids would turn every ten-pull around, so the order of the file counts, as if there were none.
    fn forget_falling_ids(&mut self, pools: &HashSet<&str>) {
        for at in 0..self.rows.len() {
            let row = &self.rows[at];
            if pools.contains(row.second.1) && !self.is_the_games(row) {
                self.rows[at].id = "";
            }
        }
    }

    /// Finds the saved pull with the id of a row. Only an id of the game settles it alone; any other has to come with
    /// the same item, pool and time, because two files can both count from 1. Adds the seconds in which it did not.
    fn find_by_id(&mut self, mut unclear: HashSet<Second<'a>>) -> HashSet<Second<'a>> {
        let by_id: HashMap<&str, usize> = self
            .saved
            .iter()
            .enumerate()
            .map(|(at, row)| (row.id.as_str(), at))
            .collect();
        for at in 0..self.rows.len() {
            let row = &self.rows[at];
            if row.fate != Fate::Open || row.id.is_empty() {
                continue;
            }
            let Some(&known) = by_id.get(row.id) else {
                continue;
            };
            let saved = &self.saved[known];
            let one_item = is_one_item(&row.item, &saved.item);
            let second = second_of(self.file.game, &saved.time, &saved.wish_type);
            let one_pull = self.is_the_games(row)
                || (one_item
                    && row.second.1 == second.1
                    && (saved.source.is_official() || row.second == second));
            if one_pull {
                let contradicts =
                    !one_item && self.is_known(&row.item) && self.is_known(&saved.item);
                self.done.contradicting += usize::from(contradicts);
                self.rows[at].fate = if contradicts {
                    Fate::Dropped
                } else {
                    Fate::Known(known)
                };
                self.taken[known] = true;
            } else {
                unclear.insert(row.second);
                self.rows[at].id = "";
            }
        }
        unclear
    }

    /// Where one row of a second has no id that means something, the others of the file there lose theirs too, unless
    /// the game gave it: only ids from one source sort the pulls of a second in the order they were made in.
    fn forget_the_ids_of(&mut self, unclear: &HashSet<Second<'a>>) {
        for at in 0..self.rows.len() {
            let row = &self.rows[at];
            if row.fate == Fate::Open && unclear.contains(&row.second) && !self.is_the_games(row) {
                self.rows[at].id = "";
            }
        }
    }

    /// Finds the saved pull of a row whose id is not saved: the first one of its second and pool that is the same
    /// item and that no other row is. Two different ids of the game are two pulls.
    fn find_by_content(&mut self) {
        for at in 0..self.rows.len() {
            let row = &self.rows[at];
            if row.fate != Fate::Open {
                continue;
            }
            let real = self.is_the_games(row);
            let found = self.seconds.get(&row.second).and_then(|rows| {
                rows.iter().copied().find(|known| {
                    let saved = &self.saved[*known];
                    !self.taken[*known]
                        && is_one_item(&row.item, &saved.item)
                        && !(real && self.has_the_games_id(saved))
                })
            });
            if let Some(known) = found {
                self.rows[at].fate = Fate::Known(known);
                self.taken[known] = true;
            }
        }
    }

    /// Sources with different names for an item nobody knows have each saved a pull. A file that knows it by several
    /// of them says so: its row is every one of these.
    fn join_rows_the_file_shows_to_be_one(&mut self) {
        let trust = |row: &Stored| {
            if row.source.is_official() {
                Trust::Official
            } else {
                Trust::of(&row.id, &row.wish_type, &row.time, self.owner)
            }
        };
        for row in &mut self.rows {
            let Fate::Known(mut best) = row.fate else {
                continue;
            };
            // The items the row stands for: one copy under each name.
            let mut names = vec![&self.saved[best].item];
            for other in self.seconds.get(&row.second).into_iter().flatten().copied() {
                let item = &self.saved[other].item;
                let is_another_name = !self.taken[other]
                    && is_one_item(&row.item, item)
                    && !names.iter().any(|name| is_one_item(name, item));
                let (copy, better) = if trust(&self.saved[other]) < trust(&self.saved[best]) {
                    (best, other)
                } else {
                    (other, best)
                };
                // Two records or two ids of the game are two pulls.
                if is_another_name && trust(&self.saved[copy]) > Trust::OfTheGame {
                    names.push(item);
                    self.taken[other] = true;
                    self.copies.push(copy);
                    best = better;
                }
            }
            row.fate = Fate::Known(best);
        }
    }

    /// Where a complete download has a pull of a second, the game has said everything about it: another row there is no
    /// pull, and the next complete download would remove it again.
    fn refuse_what_the_game_rules_out(&mut self) {
        for row in self.rows.iter_mut().filter(|r| r.fate == Fate::Open) {
            let known = self.seconds.get(&row.second);
            if known.is_some_and(|rows| {
                rows.iter()
                    .any(|at| self.saved[*at].source == Source::CompleteList)
            }) {
                row.fate = Fate::Dropped;
                self.done.not_in_the_games_list += 1;
            }
        }
    }

    /// Writes what is new and what changed. Returns whether that was anything.
    fn write(&mut self, tx: &Transaction<'_>, account: i64) -> Result<bool, AppError> {
        let mut items = ItemTable::load(tx)?;
        // The saved pulls that change, as they are afterwards.
        let mut after: HashMap<usize, Stored> = HashMap::new();
        for row in &self.rows {
            if let Fate::Known(at) = row.fate
                && let Some(better) = self.with_gaps_filled(tx, &mut items, &self.saved[at], row)?
            {
                after.insert(at, better);
            }
        }
        let own_ids = self.number_the_rows_without_an_id(&mut after);
        // All that change are out of the way before anything takes one of their ids.
        for at in after.keys().chain(&self.copies) {
            merge::delete(tx, account, &self.saved[*at].id)?;
        }
        for row in after.values() {
            merge::insert(tx, account, row)?;
        }
        for (at, row) in self.rows.iter().enumerate() {
            if row.fate != Fate::Open {
                continue;
            }
            let own = own_ids.get(&at).map_or("", String::as_str);
            let id = if row.id.is_empty() { own } else { row.id };
            if id.is_empty() {
                self.done.too_many_in_a_second += 1;
                continue;
            }
            let new = Stored {
                id: id.to_owned(),
                time: row.pull.time.clone(),
                wish_type: row.pull.gacha_type.clone(),
                gacha_id: row.pull.gacha_id.clone(),
                source: Source::File,
                count: row.pull.count,
                item_row: items.save(tx, self.file.game.as_str(), &row.item)?,
                item: row.item.clone(),
            };
            merge::insert(tx, account, &new)?;
            self.done.added.push(new.id);
        }
        Ok(!after.is_empty() || !self.copies.is_empty() || !self.done.added.is_empty())
    }

    /// What a file adds to a pull that is saved already: an item nobody could name, a banner id, a rerun channel, and
    /// an id in place of one that says less. `None` when that is nothing.
    fn with_gaps_filled(
        &self,
        tx: &Transaction<'_>,
        items: &mut ItemTable,
        saved: &Stored,
        row: &Incoming<'_>,
    ) -> Result<Option<Stored>, AppError> {
        let game = self.file.game;
        let in_catalog = |item: &Item| self.names.get(game, &item.item_id).is_some();
        let names_it = !in_catalog(&saved.item)
            && (in_catalog(&row.item)
                || (saved.item.item_id.is_empty()
                    && !row.item.item_id.is_empty()
                    && same_item(&saved.item, &row.item)));
        let better_channel = is_rerun_gacha_type(game.as_str(), &row.pull.gacha_type)
            && row.pull.gacha_type != saved.wish_type
            && row.second.1 == shared_wish_type(game.as_str(), &saved.wish_type);
        // An id of the game is better than any other, and the ids of one source sort its pulls.
        let better_id = !row.id.is_empty()
            && row.id != saved.id
            && (self.is_own(saved)
                || (self.with_real_ids.contains(&row.second)
                    && !saved.source.is_official()
                    && !self.has_the_games_id(saved)));
        let banner_id = saved.gacha_id.is_empty() && !row.pull.gacha_id.is_empty();
        if !(names_it || better_channel || better_id || banner_id) {
            return Ok(None);
        }
        let mut after = saved.clone();
        if names_it {
            // The rank the game gave stays.
            after.item = if saved.source.is_official() {
                Item {
                    rank: saved.item.rank,
                    guessed: false,
                    ..row.item.clone()
                }
            } else {
                row.item.clone()
            };
            after.item_row = items.save(tx, game.as_str(), &after.item)?;
        }
        if better_channel {
            after.wish_type.clone_from(&row.pull.gacha_type);
        }
        if better_id {
            row.id.clone_into(&mut after.id);
        }
        if banner_id {
            after.gacha_id.clone_from(&row.pull.gacha_id);
        }
        Ok(Some(after))
    }

    fn is_own(&self, row: &Stored) -> bool {
        !row.source.is_official()
            && pull_id::is_own(
                &row.id,
                self.file.game,
                &self.file.uid,
                &row.wish_type,
                &row.time,
            )
    }

    /// Ids for the new rows that have none, by their place in the file. These ids sort in the order of the pulls, so
    /// the saved pulls of the same second that have one may get another: a row that was missing belongs between them.
    fn number_the_rows_without_an_id(
        &self,
        after: &mut HashMap<usize, Stored>,
    ) -> HashMap<usize, String> {
        let is_new = |row: &Incoming<'_>| row.fate == Fate::Open && row.id.is_empty();
        let mut seconds: HashMap<Second<'_>, Vec<usize>> = self
            .rows
            .iter()
            .filter(|row| is_new(row))
            .map(|row| (row.second, Vec::new()))
            .collect();
        for (at, row) in self.rows.iter().enumerate() {
            if let Some(rows) = seconds.get_mut(&row.second) {
                rows.push(at);
            }
        }
        let mut ids = HashMap::new();
        for (second, rows) in seconds {
            let mut order: Vec<Numbered> = self
                .seconds
                .get(&second)
                .into_iter()
                .flatten()
                .filter(|at| !self.copies.contains(at))
                .filter(|at| self.is_own(after.get(at).unwrap_or(&self.saved[**at])))
                .map(|at| Numbered::Saved(*at))
                .collect();
            let place_of = |order: &[Numbered], row: usize| match self.rows[row].fate {
                Fate::Known(at) => order.iter().position(|n| *n == Numbered::Saved(at)),
                _ => None,
            };
            // Behind the pull that comes before it in the file; behind all of them when the file has none.
            let mut next = if rows.iter().any(|row| place_of(&order, *row).is_some()) {
                0
            } else {
                order.len()
            };
            for row in rows {
                if let Some(at) = place_of(&order, row) {
                    next = at + 1;
                } else if is_new(&self.rows[row]) && order.len() < pull_id::MOST_IN_A_SECOND {
                    order.insert(next, Numbered::New(row));
                    next += 1;
                }
            }
            for (place, entry) in order.into_iter().enumerate() {
                let id = pull_id::own(self.file.game, &self.file.uid, second.1, second.0, place);
                match entry {
                    Numbered::New(row) => {
                        ids.insert(row, id);
                    }
                    Numbered::Saved(at) => {
                        let row = after.get(&at).unwrap_or(&self.saved[at]);
                        if row.id != id {
                            after.insert(at, Stored { id, ..row.clone() });
                        }
                    }
                }
            }
        }
        ids
    }
}

/// A pull with an own id in the order of its second: a saved one or a row of the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Numbered {
    Saved(usize),
    New(usize),
}
