//! Saving pulls. A pull can arrive from the game's own history server and from any number of files, and each source
//! may give it another id, another name and another idea of its rarity. The rules:
//!
//! * An id of the game names one pull, and two such ids are two pulls: a ten-pull really can hold the same weapon
//!   twice.
//! * Any other id says something only together with the rest of the row. A pull from the game and one from a file, or
//!   two from files, are the same pull when the same item came out of the same pool in the same second, as far as the
//!   order of the two sources allows it.
//! * What the game says wins: its row replaces the file's and keeps the real id. What a file says only fills gaps.
//! * Doubt keeps the row. A pull that stands there twice can be put right later, a lost one cannot.
//!
//! This module saves what the game says; `merge_file.rs` saves files. `meet.rs` joins the two sides of one second, and
//! `second.rs` has the rules for that.

use super::{
    AccountPulls, answers,
    clocks::{self, Said},
    coverage,
    items::ItemTable,
    meet::{self, From, Meeting, Rows, Second},
    second::TEN,
    stored::{self, Change, Placed, Source, Stored, Written},
};
use crate::{
    clock,
    error::AppError,
    identity::{Names, RankFrom},
    logging::Level,
    models::{Pull, shared_wish_type},
    pull_id::{Form, Origin, Owner},
};
use rusqlite::{Transaction, params};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Newest id of each wish type up to which a finished download saved everything the server still had.
pub type SyncMarks = HashMap<String, String>;

/// A finished download.
#[derive(Debug, Clone)]
pub struct Download {
    pub account: AccountPulls,
    /// The newest id of every wish type that was read without a gap, to its end or to where it was complete already.
    pub marks: SyncMarks,
    /// The wish types the server has nothing of.
    pub empty: Vec<String>,
    /// The wish types that were read except for single records, and the moment of each, in seconds on the server's clock.
    pub gaps: Vec<(String, i64)>,
    /// The wish types that were read only from now back to this moment, in seconds on the server's clock.
    pub parts: Vec<(String, i64)>,
    /// When the first of it was read, in seconds of UTC.
    pub read_at: i64,
    /// From before the first look at what is saved; see [`super::Db::begin_download`].
    pub began: Ticket,
}

#[cfg(test)]
impl Download {
    /// A download that begins and ends now.
    pub fn of(db: &super::Db, account: AccountPulls, marks: &SyncMarks) -> Self {
        Self {
            account,
            marks: marks.clone(),
            empty: Vec::new(),
            gaps: Vec::new(),
            parts: Vec::new(),
            read_at: clock::utc_now(),
            began: db.begin_download(),
        }
    }
}

/// How many times pulls had been removed from the history at some moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ticket(pub(super) usize);

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Saved {
    /// Ids of the pulls that were not saved before, in the order they came. Also of those that turned out to be pulls of
    /// their own and not another one once more.
    pub added: Vec<String>,
    /// Second copies of a pull that the game's own list exposed: rows saved twice, once from a file and once from the
    /// game.
    pub repeats_removed: usize,
    /// Rows of a file that were not saved because the game's complete list of that second does not have them.
    pub not_in_the_games_list: usize,
    /// Rows that were in a file twice.
    pub listed_twice: usize,
    /// Pulls of a file that are saved but may be another one once more. Nothing says which ones.
    pub maybe_twice: usize,
    /// Rows that were saved as such; see [`stored::Stored::maybe_twice`].
    pub doubts: usize,
    /// Rows of a file with the id of a saved pull that is another item. The saved one stays.
    pub contradicting: usize,
    /// Rows of a file beyond any number of pulls that one second can be sorted with.
    pub too_many_in_a_second: usize,
    /// The copy of the history from before a download that changed or removed saved pulls.
    pub safety_copy_id: Option<String>,
}

/// Saves a download and raises the revision of its account when anything changed. Says what became of the pulls that were
/// saved before.
pub fn save_download(
    tx: &Transaction<'_>,
    names: &Names,
    download: &Download,
) -> Result<(Saved, Written), AppError> {
    let block = &download.account;
    let known = stored::account_of(tx, block.game, &block.uid)?;
    if known.is_none() && block.pulls.is_empty() {
        return Ok(Default::default()); // nothing to remember an account for
    }
    let mut items = ItemTable::load(tx)?;
    let (mut written, mut repeats_removed) = (Written::Nothing, 0);
    let account = if let Some((account, zone)) = known {
        // Only the server knows its own clock for sure.
        if zone != block.tz {
            repeats_removed =
                move_to_the_servers_clock(tx, names, (account, zone), block, &mut items)?;
            tx.execute(
                "UPDATE accounts SET timezone = ?2 WHERE id = ?1",
                params![account, block.tz],
            )?;
            written = Written::Overwritten;
        }
        account
    } else {
        stored::add_account(tx, block)?
    };
    let mut merge = Merge {
        tx,
        names,
        account,
        owner: Owner {
            game: block.game,
            uid: &block.uid,
            zone: block.tz,
        },
        marks: &download.marks,
        saved: BTreeMap::new(),
        items,
        done: Saved {
            repeats_removed,
            ..Saved::default()
        },
    };
    written = written.max(merge.save(&block.pulls, known.is_some())?);
    let done = merge.done;
    let mut says_more = coverage::add_download(tx, account, download)?;
    says_more |= answers::drop_the_wrong(tx, account, &done.added)?;
    for (wish_type, id) in &download.marks {
        tx.execute(
            "INSERT INTO sync_marks (account_id, wish_type, complete_to) VALUES (?1, ?2, ?3)
             ON CONFLICT (account_id, wish_type) DO UPDATE SET complete_to = excluded.complete_to",
            params![account, wish_type, id],
        )?;
    }
    if says_more || written != Written::Nothing {
        stored::raise_revision(tx, account)?;
    }
    Ok((done, written))
}

struct Merge<'a> {
    tx: &'a Transaction<'a>,
    names: &'a Names,
    account: i64,
    owner: Owner<'a>,
    marks: &'a SyncMarks,
    /// What is saved from the first second of the download on.
    saved: BTreeMap<Second, Vec<Placed>>,
    items: ItemTable,
    done: Saved,
}

impl Merge<'_> {
    fn save(&mut self, pulls: &[Pull], is_saved: bool) -> Result<Written, AppError> {
        let game = self.owner.game;
        let mut seen = HashSet::new();
        let mut seconds: BTreeMap<Second, Vec<&Pull>> = BTreeMap::new();
        for pull in pulls.iter().filter(|pull| seen.insert(pull.id.as_str())) {
            let pool = shared_wish_type(game.as_str(), &pull.gacha_type).to_owned();
            let second = (pull.time.clone(), pool);
            seconds.entry(second).or_default().push(pull);
        }
        let Some(((first, _), _)) = seconds.first_key_value() else {
            return Ok(Written::Nothing);
        };
        let mut written = Written::Nothing;
        if is_saved {
            let records = pulls.iter().map(|p| (p.id.as_str(), p.time.as_str()));
            let form = Form::of(self.owner).as_seen_in(records);
            let rows = stored::since(self.tx, self.account, first)?;
            self.saved = meet::by_second(&form, game, rows);
            if self.bring_to_their_seconds(&seconds)? {
                written = Written::Overwritten;
            }
        }
        // A list can end in the middle of a ten-pull. It has all of its oldest second only when that is ten.
        let mut oldest: HashMap<&str, &str> = HashMap::new();
        for (time, pool) in seconds.keys() {
            oldest.entry(pool).or_insert(time);
        }
        let ends_there = |(time, pool): &Second, count: usize| {
            oldest.get(pool.as_str()) == Some(&time.as_str()) && count < TEN
        };
        for (second, mut records) in seconds.iter().map(|(second, r)| (second, r.clone())) {
            records.sort_by_key(|pull| pull.id.parse::<i64>().unwrap_or(0));
            let is_complete = records
                .iter()
                .all(|pull| self.is_complete(&pull.gacha_type))
                && !ends_there(second, records.len());
            written = written.max(self.save_second(second, &records, is_complete)?);
        }
        Ok(written)
    }

    /// Whether the download holds everything the server has of this wish. A record it could not read may be the very
    /// pull a file row stands for, so without this nothing is taken for a repeat.
    fn is_complete(&self, wish_type: &str) -> bool {
        self.owner
            .game
            .pool_of(wish_type)
            .is_some_and(|pool| self.marks.contains_key(pool.wish_types[0]))
    }

    /// A saved row with the id of a record is that pull, whatever time and wish it has.
    fn bring_to_their_seconds(
        &mut self,
        seconds: &BTreeMap<Second, Vec<&Pull>>,
    ) -> Result<bool, AppError> {
        let game = self.owner.game;
        let mut place_of: HashMap<String, Second> = HashMap::new();
        for (second, rows) in &self.saved {
            for placed in rows {
                place_of.insert(placed.row.id.clone(), second.clone());
            }
        }
        let form = Form::of(self.owner);
        let mut lost_one = BTreeSet::new();
        let mut arrive: Vec<(&Second, Placed)> = Vec::new();
        for (second, records) in seconds {
            for record in records {
                if place_of.get(&record.id) == Some(second) {
                    continue;
                }
                let Some(row) = stored::with_id(self.tx, self.account, &record.id)? else {
                    continue;
                };
                let there = meet::second_of(game, &row);
                if !self.saved.contains_key(&there) {
                    // From before the first second of the download.
                    let rows = stored::of_second(self.tx, self.account, &there.0)?;
                    self.saved.extend(meet::by_second(&form, game, rows));
                }
                if let Some(rows) = self.saved.get_mut(&there) {
                    rows.retain(|placed| placed.row.id != row.id);
                }
                stored::delete(self.tx, self.account, &row.id)?;
                lost_one.insert(there);
                let origin = Origin::Record;
                arrive.push((second, Placed { row, origin }));
            }
        }
        let has_changed = !lost_one.is_empty();
        for second in lost_one {
            let rows = self.saved.remove(&second).unwrap_or_default();
            let owned = (self.account, self.owner);
            let left = renumber(self.tx, owned, &second, &rows, &mut self.items)?;
            self.saved.extend(meet::by_second(&form, game, left));
        }
        for (second, placed) in arrive {
            self.saved.entry(second.clone()).or_default().push(placed);
        }
        Ok(has_changed)
    }

    fn save_second(
        &mut self,
        second: &Second,
        records: &[&Pull],
        is_complete: bool,
    ) -> Result<Written, AppError> {
        let game = self.owner.game;
        let list = records.iter().map(|pull| Placed {
            row: Stored {
                id: pull.id.clone(),
                time: pull.time.clone(),
                seq: 0,
                wish_type: pull.gacha_type.clone(),
                gacha_id: pull.gacha_id.clone(),
                source: if is_complete {
                    Source::CompleteList
                } else {
                    Source::Game
                },
                count: pull.count,
                maybe_twice: false,
                is_proven: false,
                channel_is_known: false, // its source says so
                item_row: 0,
                item: self.names.describe(game, pull, RankFrom::Game),
            },
            origin: Origin::Record,
        });
        let new = Rows {
            list: list.collect(),
            is_sure: true,
            is_one_list: true,
            is_alone: false,
        };
        let saved = self.saved.remove(second).unwrap_or_default();
        let before: Vec<Stored> = saved.iter().map(|placed| placed.row.clone()).collect();
        let meeting = Meeting {
            names: self.names,
            owner: self.owner,
        };
        let from = From::Game { is_complete };
        // An id of the game that another second has was brought here.
        let taken = &mut HashSet::new();
        let second = (second.0.as_str(), second.1.as_str());
        let met = meeting.meet(saved, new, from, taken);
        self.done.repeats_removed += met.repeats;
        let (after, mut added) = met.numbered(self.owner, second);
        self.done.added.append(&mut added);
        let change = &mut Change { before, after };
        stored::replace(self.tx, self.account, change, (&mut self.items, game))
    }
}

/// For the first download of an account known from files, or a file that is known to be on the server's clock, when the
/// times that are saved may be on another. A pull with an id of the game tells whether it is, for its whole second. The
/// others are moved to the server's when more pulls are right after that: by those ids, and by the pulls that come now.
/// When nothing tells, a clock other than that of the UID's region is one a file has stated, and that counts. Two files
/// on two clocks have saved their pulls twice, and are one again then. Returns how many rows went that way.
pub fn move_to_the_servers_clock(
    tx: &Transaction<'_>,
    names: &Names,
    (account, zone): (i64, i32),
    download: &AccountPulls,
    items: &mut ItemTable,
) -> Result<usize, AppError> {
    let rows = stored::since(tx, account, "")?;
    if rows.iter().any(|row| row.source.is_official()) {
        return Ok(0);
    }
    let by = i64::from(download.tz - zone) * 3_600;
    let owner = Owner {
        game: download.game,
        uid: &download.uid,
        zone: download.tz,
    };
    let moves = which_move(owner, names, zone, download, &rows);
    let count = moves.iter().filter(|moves| **moves).count();
    if count == 0 {
        return Ok(0);
    }
    let records = download.pulls.iter();
    let form = Form::of(owner).as_seen_in(records.map(|p| (p.id.as_str(), p.time.as_str())));
    let all = rows.len();
    let moving: HashSet<String> = rows
        .iter()
        .zip(moves)
        .filter(|(_, moves)| *moves)
        .map(|(row, _)| row.id.clone())
        .collect();
    let mut stay: BTreeMap<Second, Vec<Placed>> = BTreeMap::new();
    let mut arrive: BTreeMap<Second, Rows> = BTreeMap::new();
    // On the clock they were saved with, the ids of Wishtory are known as what they are.
    let as_saved = Form::of(Owner { zone, ..owner });
    for (second, rows) in meet::by_second(&as_saved, owner.game, rows) {
        let (_, is_sure) = stored::order_of(&rows);
        let (go, rest): (Vec<Placed>, Vec<Placed>) = rows
            .into_iter()
            .partition(|placed| moving.contains(&placed.row.id));
        let there = clock::parse(&second.0).map(|at| clock::format(at + by));
        if let Some(time) = there.filter(|_| !go.is_empty()) {
            let list = go.into_iter().map(|mut placed| {
                placed.row.time.clone_from(&time);
                if placed.origin != Origin::Own {
                    placed.origin = placed.row.origin(&form);
                }
                placed
            });
            let rows = Rows {
                list: list.collect(),
                is_sure,
                is_one_list: false,
                is_alone: false,
            };
            arrive.insert((time, second.1.clone()), rows);
        }
        if !rest.is_empty() {
            stay.insert(second, rest);
        }
    }
    // All are out of the way before anything takes one of their places.
    for id in &moving {
        stored::delete(tx, account, id)?;
    }
    let meeting = Meeting { names, owner };
    let mut repeats = 0;
    for (second, new) in arrive {
        let saved = stay.remove(&second).unwrap_or_default();
        let before: Vec<Stored> = saved.iter().map(|placed| placed.row.clone()).collect();
        let together = before.len() + new.list.len();
        let second = (second.0.as_str(), second.1.as_str());
        let met = meeting.meet(saved, new, From::File, &mut HashSet::new());
        let (after, _) = met.numbered(owner, second);
        repeats += together - after.len();
        let change = &mut Change { before, after };
        stored::replace(tx, account, change, (items, owner.game))?;
    }
    for (second, rows) in stay {
        renumber(tx, (account, owner), &second, &rows, items)?;
    }
    coverage::shift(tx, account, by, count == all)?;
    answers::shift(tx, account, by, count == all)?;
    wlog!(
        Level::Info,
        "{}: {count} of {all} pulls saved from files were moved from UTC{zone:+} to the server's clock, UTC{:+}",
        download.game.as_str(),
        download.tz
    );
    Ok(repeats)
}

/// For every saved row, whether it is on the clock the account had and not on that of the download.
fn which_move(
    owner: Owner<'_>,
    names: &Names,
    zone: i32,
    download: &AccountPulls,
    rows: &[Stored],
) -> Vec<bool> {
    let by = i64::from(owner.zone - zone) * 3_600;
    let said = Said::new(
        owner.game,
        rows.iter().map(|r| {
            (
                r.time.as_str(),
                r.wish_type.as_str(),
                r.id.as_str(),
                &r.item,
            )
        }),
    );
    // The server's own list shows whether the ids of this account begin with the hour. Nobody has seen that for every
    // server.
    let ids_tell = download
        .pulls
        .iter()
        .any(|pull| owner.is_of_the_hour(&pull.id, &pull.time));
    let (mut as_saved, mut if_moved) = (0, 0);
    for row in rows.iter().filter(|_| ids_tell) {
        as_saved += usize::from(owner.is_of_the_hour(&row.id, &row.time));
        let there = clock::parse(&row.time).map(|at| clock::format(at + by));
        if_moved += usize::from(there.is_some_and(|time| owner.is_of_the_hour(&row.id, &time)));
    }
    for pull in &download.pulls {
        let item = names.describe(download.game, pull, RankFrom::Game);
        as_saved += usize::from(said.agrees(&pull.time, pull, &item));
        // The pull as a file on the other clock would have it.
        let there = clock::parse(&pull.time).map(|at| clock::format(at - by));
        if_moved += usize::from(there.is_some_and(|time| said.agrees(&time, pull, &item)));
    }
    let was_stated = zone != owner.game.server_zone(owner.uid);
    let the_others_move = if_moved > as_saved || (if_moved == as_saved && was_stated);
    let pulls: Vec<_> = rows
        .iter()
        .map(|row| (row.id.as_str(), row.wish_type.as_str(), row.time.as_str()))
        .collect();
    let told = if ids_tell {
        clocks::are_on_the_other_clock(owner, zone, &pulls)
    } else {
        vec![None; pulls.len()]
    };
    rows.iter()
        .zip(told)
        .map(|(row, told)| told.unwrap_or(the_others_move) && clock::parse(&row.time).is_some())
        .collect()
}

/// For a second that lost a pull: the ids of Wishtory count the pulls that are left. `rows` are these, in their order.
fn renumber(
    tx: &Transaction<'_>,
    (account, owner): (i64, Owner<'_>),
    second: &Second,
    rows: &[Placed],
    items: &mut ItemTable,
) -> Result<Vec<Stored>, AppError> {
    let (_, is_sure) = stored::order_of(rows);
    let before: Vec<Stored> = rows.iter().map(|placed| placed.row.clone()).collect();
    let rows = rows.iter().map(|placed| (placed.clone(), ())).collect();
    let numbered = stored::numbered(owner, (&second.0, &second.1), rows, is_sure);
    let after = numbered.into_iter().map(|(row, ())| row).collect();
    let mut change = Change { before, after };
    stored::replace(tx, account, &mut change, (items, owner.game))?;
    Ok(change.after)
}
