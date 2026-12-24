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
    /// Whether the file has the ids of the game without their last digits. Two pulls a few places apart then have one
    /// id, even when both are the same weapon.
    are_rounded: bool,
    /// The pulls of the account as they are, oldest first, and where to find them.
    saved: &'a [Stored],
    seconds: HashMap<Second<'a>, Vec<usize>>,
    /// Seconds in which the file has the ids of the game.
    with_real_ids: HashSet<Second<'a>>,
    /// Seconds that are sorted by the ids a tool gave them in this file.
    with_ids_of_a_tool: HashSet<Second<'a>>,
    /// The rows of the file that are each saved pull. There are several when the file has it under several names.
    rows_of: Vec<Vec<usize>>,
    /// Saved pulls that turned out to be another one under another name, and which one.
    copies: HashMap<usize, usize>,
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
        // The file was read before a refresh found out which clock the account is on.
        Some((_, zone)) if zone != file.tz => {
            return save_file(tx, names, &from.moved_to(zone));
        }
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
    merge.compare_the_ids_in_the_file();
    merge.forget_falling_ids(&falling);
    merge.find_by_id();
    merge.find_by_content();
    merge.refuse_what_the_game_rules_out();
    merge.choose_the_ids_of_each_second();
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
        let is_whole = |row: &Incoming<'_>| owner.is_whole(row.id, &row.pull.time);
        let (whole, rounded): (Vec<bool>, Vec<bool>) =
            rows.iter().filter_map(is_whole).partition(|whole| *whole);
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
            // One in a hundred ids of the game looks rounded, which proves nothing alone.
            are_rounded: rounded.len() > whole.len(),
            with_real_ids,
            with_ids_of_a_tool: HashSet::new(),
            rows_of: vec![Vec::new(); saved.len()],
            copies: HashMap::new(),
            saved,
            seconds,
            done: Saved::default(),
        }
    }

    /// Whether the id of a row in the file is one only the game gives. One that looks rounded is, when others of its
    /// second have all their digits. The rest of the file does not tell: it may be from several sources.
    fn is_the_games(&self, row: &Incoming<'_>) -> bool {
        let (wish_type, time) = (&row.pull.gacha_type, &row.pull.time);
        self.with_real_ids.contains(&row.second)
            && self.owner.began_as_the_games(row.id, wish_type, time)
    }

    /// The same for a saved pull.
    fn has_the_games_id(&self, saved: &Stored) -> bool {
        self.owner
            .got_from_the_game(&saved.id, &saved.wish_type, &saved.time)
    }

    fn is_known(&self, item: &Item) -> bool {
        self.names.get(self.file.game, &item.item_id).is_some()
    }

    /// Whether a tool or Wishtory made up the id of a saved pull. One that may be the game's, rounded or not, stays.
    fn has_a_made_up_id(&self, saved: &Stored) -> bool {
        !saved.source.is_official()
            && !self
                .owner
                .began_as_the_games(&saved.id, &saved.wish_type, &saved.time)
    }

    /// Rows that share an id are one pull that is listed twice, or show that the id names nothing.
    fn compare_the_ids_in_the_file(&mut self) {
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
            if self.are_rounded || row.second != known.second || !one_item {
                names_nothing.insert(row.id);
            }
        }
        for at in again {
            if !names_nothing.contains(self.rows[at].id) {
                self.rows[at].fate = Fate::Dropped;
                self.done.listed_twice += 1;
            }
        }
        for row in &mut self.rows {
            if names_nothing.contains(row.id) {
                row.id = "";
            }
        }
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
    /// the same item, pool and time, because two files can both count from 1.
    fn find_by_id(&mut self) {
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
                self.rows_of[known].push(at);
            } else {
                self.rows[at].id = "";
            }
        }
    }

    /// Finds the saved pull of every row whose id is not saved: the first one of its second and pool that is the same
    /// item and that no other row with this item is. Two different ids of the game are two pulls.
    fn find_by_content(&mut self) {
        for at in 0..self.rows.len() {
            let row = &self.rows[at];
            let known = match row.fate {
                Fate::Dropped => continue,
                Fate::Known(known) => known,
                Fate::Open => {
                    let real = self.is_the_games(row);
                    let of_second = self.seconds.get(&row.second);
                    let found = of_second.into_iter().flatten().copied().find(|known| {
                        self.is_free_for(*known, at)
                            && !(real && self.has_the_games_id(&self.saved[*known]))
                    });
                    let Some(known) = found else { continue };
                    self.rows[at].fate = Fate::Known(known);
                    self.rows_of[known].push(at);
                    known
                }
            };
            self.join_what_a_row_shows_to_be_one(at, known);
        }
    }

    /// Whether a saved pull can be a row of the file: it is the same item, and no other row with this item is it.
    fn is_free_for(&self, known: usize, at: usize) -> bool {
        let item = &self.rows[at].item;
        !self.copies.contains_key(&known)
            && is_one_item(item, &self.saved[known].item)
            && !self.rows_of[known]
                .iter()
                .any(|other| is_one_item(item, &self.rows[*other].item))
    }

    /// Sources with different names for an item nobody knows have each saved a pull. A row that knows it by several of
    /// them shows it: it is every one of these, and the best one stays.
    fn join_what_a_row_shows_to_be_one(&mut self, at: usize, known: usize) {
        let trust = |known: usize| {
            let row = &self.saved[known];
            if row.source.is_official() {
                Trust::Official
            } else {
                Trust::of(&row.id, &row.wish_type, &row.time, self.owner)
            }
        };
        let mut best = known;
        let mut names = vec![&self.saved[known].item];
        let of_second = self.seconds.get(&self.rows[at].second);
        for other in of_second.into_iter().flatten().copied() {
            let item = &self.saved[other].item;
            // Under one name they were two pulls from the beginning.
            if !self.is_free_for(other, at) || names.iter().any(|name| is_one_item(name, item)) {
                continue;
            }
            let (copy, better) = if trust(other) < trust(best) {
                (best, other)
            } else {
                (other, best)
            };
            // So are two records and two ids of the game.
            if trust(copy) <= Trust::OfTheGame {
                continue;
            }
            names.push(item);
            let rows = std::mem::take(&mut self.rows_of[copy]);
            for row in &rows {
                self.rows[*row].fate = Fate::Known(better);
            }
            self.rows_of[better].extend(rows);
            self.copies.insert(copy, better);
            best = better;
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

    /// The ids sort the pulls of a second in the order they were made in, which only ids from one source do. Those a
    /// tool made up are used where its file has an id for every pull of the second that has no id of the game. Anywhere
    /// else they are forgotten, and the pulls get ids of Wishtory in the order of the file.
    fn choose_the_ids_of_each_second(&mut self) {
        let mut seconds: HashMap<Second<'a>, Vec<usize>> = HashMap::new();
        for (at, row) in self.rows.iter().enumerate() {
            if row.fate != Fate::Dropped && !self.is_the_games(row) {
                seconds.entry(row.second).or_default().push(at);
            }
        }
        for (second, rows) in seconds {
            let saved = self.seconds.get(&second).into_iter().flatten().copied();
            let others: Vec<usize> = saved
                .filter(|at| {
                    !self.copies.contains_key(at) && self.has_a_made_up_id(&self.saved[*at])
                })
                .collect();
            let is_settled = rows.iter().all(|at| self.rows[*at].fate != Fate::Open)
                && !others.iter().any(|at| self.is_own(&self.saved[*at]));
            if is_settled {
                continue; // or two files would take turns
            }
            let has_all = rows.iter().all(|at| !self.rows[*at].id.is_empty())
                && others.iter().all(|at| !self.rows_of[*at].is_empty());
            if has_all {
                self.with_ids_of_a_tool.insert(second);
            } else {
                for at in rows {
                    self.rows[at].id = "";
                }
            }
        }
    }

    fn is_own(&self, row: &Stored) -> bool {
        pull_id::is_own(
            &row.id,
            self.file.game,
            &self.file.uid,
            &row.wish_type,
            &row.time,
        )
    }

    /// Writes what is new and what changed. Returns whether that was anything.
    fn write(&mut self, tx: &Transaction<'_>, account: i64) -> Result<bool, AppError> {
        let mut items = ItemTable::load(tx)?;
        // The saved pulls that change, as they are afterwards.
        let mut after: HashMap<usize, Stored> = HashMap::new();
        for row in &self.rows {
            if let Fate::Known(at) = row.fate {
                let saved = after.get(&at).unwrap_or(&self.saved[at]);
                if let Some(better) = self.with_gaps_filled(tx, &mut items, saved, row)? {
                    after.insert(at, better);
                }
            }
        }
        let own_ids = self.number_the_rows_without_an_id(&mut after);
        // All that change are out of the way before anything takes one of their ids.
        for at in after.keys().chain(self.copies.keys()) {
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
        // The game's number of an item says more than another tool's key, and that more than nothing.
        let says = |item: &Item| {
            let id = &item.item_id;
            (
                !id.is_empty(),
                !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()),
            )
        };
        let names_it = !in_catalog(&saved.item)
            && (in_catalog(&row.item)
                || (says(&row.item) > says(&saved.item) && same_item(&saved.item, &row.item)));
        let better_channel = is_rerun_gacha_type(game.as_str(), &row.pull.gacha_type)
            && row.pull.gacha_type != saved.wish_type
            && row.second.1 == shared_wish_type(game.as_str(), &saved.wish_type);
        let better_id = row.id != saved.id
            && !saved.source.is_official()
            && if self.is_the_games(row) {
                !self.has_the_games_id(saved)
            } else {
                self.with_ids_of_a_tool.contains(&row.second) && self.has_a_made_up_id(saved)
            };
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

    /// Ids for the new rows that have none, by their place in the file. The saved pulls of the same second that have a
    /// made up id get another one with them: a row that was missing belongs between them.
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
                .filter(|at| !self.copies.contains_key(at))
                .filter(|at| self.has_a_made_up_id(after.get(at).unwrap_or(&self.saved[**at])))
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
