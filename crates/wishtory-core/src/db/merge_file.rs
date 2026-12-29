//! Saving the pulls of a file; the rules are at the top of `merge.rs`.

use super::{
    FileAccount, answers, coverage, file_rows,
    items::ItemTable,
    meet::{self, From, Meeting, Rows, Second},
    merge::{Saved, move_to_the_servers_clock},
    second::{TEN, is_one_item},
    stored::{self, Change, Placed, Source, Stored, Written},
};
use crate::{
    error::AppError,
    identity::{Item, Names},
    import_progress::Control,
    pull_id::{self, Form, Origin, Owner},
};
use rusqlite::{Transaction, params};
use std::collections::{BTreeMap, HashMap, HashSet};

/// So many seconds in which a file has other ids of the game for the same pulls, and none in which it has the same, show
/// that its ids are made up.
const ENOUGH_TO_DOUBT: usize = 3;

/// Saves the pulls of a file and raises the revision of the account when anything changed.
pub fn save_file(
    tx: &Transaction<'_>,
    names: &Names,
    mut from: FileAccount,
    control: &Control,
) -> Result<Saved, AppError> {
    let file = &from.account;
    if file.pulls.is_empty() {
        return Ok(Saved::default()); // nothing to remember an account for
    }
    let known = stored::account_of(tx, file.game, &file.uid)?;
    if let Some((account, zone)) = known.filter(|_| from.shows_the_servers_clock)
        && zone == file.tz
        && !has_official_pulls(tx, account)?
    {
        return put_on_the_servers_clock(tx, names, from, (account, zone), control);
    }
    let (account, zone) = match known {
        // The file was read before a refresh found out which clock the account is on.
        Some((_, zone)) if zone != file.tz => {
            return save_file(tx, names, from.moved_to(zone), control);
        }
        Some(known) => known,
        None => (stored::add_account(tx, file)?, file.tz),
    };
    let owner = Owner {
        game: from.account.game,
        uid: &from.account.uid,
        zone,
    };
    // The file reader needs only the shape of the game's ids. Wait to load
    // saved names and rows until the original file pulls have been released.
    let form = official_form(tx, account, owner, control)?;
    let read = file_rows::read(owner, &form, names, &from, control)?;
    control.check()?;
    // Protect answers as they stood before the import. A new pull can make
    // one obsolete, but the same file cannot then answer in the person's place.
    if !from.answers.is_empty() {
        let answered = answers::load(tx, account)?;
        from.answers.retain(|answer| {
            let gap = answer.between;
            !answered
                .iter()
                .any(|old| old.between.overlaps(gap.begin(), gap.to))
        });
    }
    let stretches = coverage::of_a_file(&from);
    // Everything about them is in `read` by now. Both together are what takes the most memory.
    from.account.pulls = Vec::new();
    let mut merge = FileMerge {
        control,
        tx,
        account,
        meeting: Meeting { names, owner },
        taken: HashSet::new(),
        saved: BTreeMap::new(),
        done: Saved {
            listed_twice: read.listed_twice,
            too_many_in_a_second: read.too_many,
            ..Saved::default()
        },
    };
    let mut seconds = read.seconds;
    merge.read_saved(&form, &seconds)?;
    if merge.has_other_ids_throughout(&seconds) {
        for placed in seconds.values_mut().flat_map(|rows| &mut rows.list) {
            if placed.origin.is_the_games() {
                placed.origin = Origin::Tool;
            }
        }
    }
    merge.take_to_their_seconds(&mut seconds);
    control.check()?;
    // A made-up id that looks like one of the game would be taken for one as soon as it is saved. Then the same file once
    // more, or the next one with the real ids, has another pull for it.
    for placed in seconds.values_mut().flat_map(|rows| &mut rows.list) {
        let row = &placed.row;
        if placed.origin == Origin::Tool
            && form
                .origin(&row.id, &row.wish_type, &row.time)
                .is_the_games()
        {
            (placed.row.id, placed.origin) = (String::new(), Origin::None);
        }
    }
    let mut changed = merge.save(seconds)?;
    let done = merge.done;
    changed |= answers::drop_the_wrong(tx, account, &done.added)?;
    changed |= coverage::add_file(tx, account, &stretches)?;
    // Carry answers with the pulls they came with. Re-reading the very
    // same file must not reinstate an answer that fell or was taken back.
    if !done.added.is_empty() {
        changed |= answers::add_file(tx, account, &from.answers)?;
    }
    if changed {
        stored::raise_revision(tx, account)?;
    }
    Ok(done)
}

/// Whether the game itself has said which clock an account is on.
fn has_official_pulls(tx: &Transaction<'_>, account: i64) -> Result<bool, AppError> {
    Ok(tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM pulls WHERE account_id = ?1 AND source >= ?2)",
        params![account, Source::Game as u8],
        |row| row.get(0),
    )?)
}

fn official_form<'a>(
    tx: &Transaction<'_>,
    account: i64,
    owner: Owner<'a>,
    control: &Control,
) -> Result<Form<'a>, AppError> {
    let mut query =
        tx.prepare_cached("SELECT id, time FROM pulls WHERE account_id = ?1 AND source >= ?2")?;
    let mut rows = query.query(params![account, Source::Game as u8])?;
    let mut records: Vec<(String, String)> = Vec::new();
    while let Some(row) = rows.next()? {
        control.check()?;
        records.push((row.get(0)?, row.get(1)?));
    }
    Ok(Form::of(owner).as_seen_in(
        records
            .iter()
            .map(|(id, time)| (id.as_str(), time.as_str())),
    ))
}

/// See [`FileAccount::shows_the_servers_clock`]. Pulls that two files saved on two clocks are one again after this.
fn put_on_the_servers_clock(
    tx: &Transaction<'_>,
    names: &Names,
    mut from: FileAccount,
    (account, zone): (i64, i32),
    control: &Control,
) -> Result<Saved, AppError> {
    from.shows_the_servers_clock = false;
    let file = &mut from.account;
    file.tz = file.game.server_zone(&file.uid);
    let mut items = ItemTable::for_file();
    let repeats = move_to_the_servers_clock(tx, names, (account, zone), file, &mut items)?;
    tx.execute(
        "UPDATE accounts SET timezone = ?2 WHERE id = ?1",
        params![account, file.tz],
    )?;
    stored::raise_revision(tx, account)?;
    let mut done = save_file(tx, names, from, control)?;
    done.repeats_removed += repeats;
    Ok(done)
}

struct FileMerge<'a> {
    control: &'a Control,
    tx: &'a Transaction<'a>,
    account: i64,
    meeting: Meeting<'a>,
    saved: BTreeMap<Second, Vec<Placed>>,
    /// The ids of all pulls.
    taken: HashSet<String>,
    done: Saved,
}

impl FileMerge<'_> {
    /// Keep an id reserved for every saved pull. Only seconds named in this
    /// file can participate in a merge, including those reached by an id
    /// even though the file gave that pull a different time.
    fn read_saved(
        &mut self,
        form: &Form<'_>,
        seconds: &BTreeMap<Second, Rows>,
    ) -> Result<(), AppError> {
        let times: HashSet<&str> = seconds.keys().map(|(time, _)| time.as_str()).collect();
        let ids: HashSet<&str> = seconds
            .values()
            .flat_map(|rows| &rows.list)
            .map(|placed| placed.row.id.as_str())
            .filter(|id| !id.is_empty())
            .collect();
        let game = self.meeting.owner.game;
        stored::visit_times(self.tx, self.account, |rows| {
            self.control.check()?;
            let keep = times.contains(rows[0].time.as_str())
                || rows.iter().any(|row| ids.contains(row.id.as_str()));
            for row in rows.drain(..) {
                if keep {
                    self.taken.insert(row.id.clone());
                    let origin = row.origin(form);
                    self.saved
                        .entry(meet::second_of(game, &row))
                        .or_insert_with(|| Vec::with_capacity(1))
                        .push(Placed { row, origin });
                } else {
                    self.taken.insert(row.id);
                }
            }
            Ok(())
        })
    }

    fn is_known(&self, item: &Item) -> bool {
        self.meeting
            .names
            .get(self.meeting.owner.game, &item.item_id)
            .is_some()
    }

    /// Whether the file and the saved pulls never have the same id for a pull that both have, although both have ids
    /// that look like the game's.
    fn has_other_ids_throughout(&self, seconds: &BTreeMap<Second, Rows>) -> bool {
        let mut contradict = 0;
        for (second, rows) in seconds {
            for new in rows.list.iter().filter(|new| new.origin.is_the_games()) {
                if self.taken.contains(&new.row.id) {
                    return false;
                }
            }
            let saved = self.saved.get(second).map_or(&[][..], Vec::as_slice);
            let has_another = |new: &Placed| {
                let mut same = saved
                    .iter()
                    .filter(|old| is_one_item(&old.row.item, &new.row.item))
                    .peekable();
                same.peek().is_some() && same.all(|old| old.origin <= Origin::Game)
            };
            let of_the_file = rows.list.iter();
            contradict += usize::from(
                of_the_file
                    .filter(|new| new.origin <= Origin::Game)
                    .any(has_another),
            );
        }
        contradict >= ENOUGH_TO_DOUBT
    }

    /// An id of the game names one pull, whatever time a file has for it. When the two are items the catalog knows apart,
    /// it is no id of the game. One that was rounded says less: a neighbour may have the same. Its pull only changes its
    /// second when the time of the file cannot be right.
    fn take_to_their_seconds(&self, seconds: &mut BTreeMap<Second, Rows>) {
        let mut place_of: HashMap<&str, (&Second, &Placed)> = HashMap::new();
        for (second, rows) in &self.saved {
            for placed in rows.iter().filter(|placed| placed.origin.is_the_games()) {
                place_of.insert(&placed.row.id, (second, placed));
            }
        }
        if place_of.is_empty() {
            return;
        }
        let mut seconds_of: HashMap<String, usize> = HashMap::new();
        for rows in seconds.values() {
            let ids: HashSet<&str> = rows.list.iter().map(|new| new.row.id.as_str()).collect();
            for id in ids {
                *seconds_of.entry(id.to_owned()).or_default() += 1;
            }
        }
        let mut moved: Vec<(Second, Placed)> = Vec::new();
        for (second, rows) in seconds.iter_mut() {
            let previous = std::mem::take(&mut rows.list);
            rows.list.reserve_exact(previous.len());
            for mut new in previous {
                let known = place_of.get(new.row.id.as_str());
                let fits = new.origin.is_the_games();
                // What the game has under this id is it, even when the time in the file fits no id of the game.
                if known.is_some_and(|(_, saved)| saved.origin == Origin::Record) && !fits {
                    new.origin = if pull_id::looks_rounded(&new.row.id) {
                        Origin::Unclear
                    } else {
                        Origin::Game
                    };
                }
                let is_elsewhere = match new.origin {
                    Origin::Record | Origin::Game => true,
                    Origin::Unclear => !fits && seconds_of[&new.row.id] == 1,
                    _ => false,
                };
                let Some((there, saved)) =
                    known.filter(|(there, _)| *there != second && is_elsewhere)
                else {
                    rows.list.push(new);
                    continue;
                };
                let can_be = |saved: &Placed| {
                    let (a, b) = (&saved.row.item, &new.row.item);
                    is_one_item(a, b) || !(self.is_known(a) && self.is_known(b))
                };
                let is_there = if new.origin == Origin::Unclear {
                    self.saved[*there].iter().any(can_be)
                } else {
                    can_be(saved)
                };
                if is_there {
                    new.row.time.clone_from(&saved.row.time);
                    moved.push(((*there).clone(), new));
                } else {
                    new.row.id.clear();
                    new.origin = Origin::None;
                    rows.list.push(new);
                }
            }
        }
        for (second, new) in moved {
            let rows = seconds.entry(second).or_default();
            rows.list.push(new);
            rows.is_sure = rows.list.len() == 1;
        }
        seconds.retain(|_, rows| !rows.list.is_empty());
    }

    /// Brings every second of the file together with the saved one, and writes what changed. Returns whether that was
    /// anything.
    fn save(&mut self, seconds: BTreeMap<Second, Rows>) -> Result<bool, AppError> {
        let owner = self.meeting.owner;
        let mut all = Vec::with_capacity(seconds.len());
        for (second, new) in seconds {
            self.control.check()?;
            let saved = self.saved.remove(&second).unwrap_or_default();
            let before: Vec<Stored> = saved.iter().map(|placed| placed.row.clone()).collect();
            for row in &before {
                self.taken.remove(&row.id);
            }
            let met = self.meeting.meet(saved, new, From::File, &mut self.taken);
            all.push((second, before, met));
        }
        // A pull that got a better id leaves its own to one of another second.
        let mut goes_on = true;
        while goes_on {
            goes_on = false;
            for (.., met) in &mut all {
                self.control.check()?;
                goes_on |= met.take_ids(owner, &mut self.taken);
            }
        }
        let mut changes = Vec::with_capacity(all.len());
        for (second, before, met) in all {
            self.control.check()?;
            self.done.doubts += met.doubts;
            self.done.repeats_removed += met.repeats;
            self.done.not_in_the_games_list += met.refused;
            self.done.contradicting += met.contradicting;
            self.done.too_many_in_a_second += met.too_many;
            let (after, mut added) = met.numbered(owner, (&second.0, &second.1));
            // Beyond ten there are copies for certain, only not which rows.
            let pulls = after.iter().filter(|row| !row.maybe_twice).count();
            self.done.maybe_twice += pulls.saturating_sub(TEN);
            self.done.added.append(&mut added);
            changes.push(Change { before, after });
        }
        let items = &mut ItemTable::for_file();
        let written = stored::replace_all(
            self.tx,
            self.account,
            &mut changes,
            (items, owner.game),
            Some(self.control),
        )?;
        Ok(written != Written::Nothing)
    }
}
