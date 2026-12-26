//! Ten-pulls and single pulls of one hour, listed by several tools that lost some, rounded the ids or left them out, in
//! any order. Read straight into a database, many thousands a minute, where `random.rs` plays whole histories.
//!
//! * A list read twice changes nothing the second time, not even the order or a mark.
//! * Every item is there as often as in the list that has it most, a row that may be another one once more counted too,
//!   and no pull counts twice. Every id that the game gave stays.
//! * Read in turn, over and over, the lists come to an end.

use super::{super::random::Random, *};
use std::collections::BTreeMap;

const GAME: Game = Game::Hk4e;
/// Few of them, so that a ten-pull has some more than once. The last two are one that nobody knows yet, in two languages.
const NAMES: [&str; 7] = [
    "Raven Bow",
    "Cool Steel",
    "Slingshot",
    "Diona",
    "Jean",
    "Brand New Hero",
    "新しい英雄",
];
const NEW: usize = 5;

#[derive(Debug, Clone, Copy)]
struct Made {
    at: i64,
    end: i64,
    item: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ids {
    Real,
    Missing,
    Counted,
    AllDigits,
    Fewest,
    Digits15,
}

#[derive(Debug, Clone)]
struct List {
    ids: Ids,
    /// The places of the pulls it has, oldest first.
    has: Vec<usize>,
    is_newest_first: bool,
    speaks_another_language: bool,
}

/// One row of a ten-pull is the same as a single pull to everybody, so no list keeps only one.
fn without_lone_ones(made: &[Made], mut has: Vec<usize>) -> Vec<usize> {
    let count = |list: &[usize], at: i64| list.iter().filter(|has| made[**has].at == at).count();
    let all: Vec<usize> = (0..made.len()).collect();
    let before = has.clone();
    has.retain(|has| count(&before, made[*has].at) > 1 || count(&all, made[*has].at) == 1);
    has
}

#[derive(Debug, Clone)]
struct Case {
    made: Vec<Made>,
    lists: Vec<List>,
}

impl Case {
    fn new(seed: u64) -> Self {
        let random = &mut Random::new(seed);
        let kinds = 2 + random.below(4);
        let step = *random.pick(&[9, 9, 100, 400]);
        let mut end = 50_000 + random.upto(20_000);
        let mut made = Vec::new();
        for second in 0..1 + random.below(3) {
            let at =
                clock::parse("2024-01-05 03:04:05").unwrap() + 60 * i64::try_from(second).unwrap();
            for _ in 0..if random.chance(70) { 10 } else { 1 } {
                end += 1 + random.upto(step);
                let item = if random.chance(8) {
                    NEW
                } else {
                    random.below(kinds)
                };
                made.push(Made { at, end, item });
            }
            end += random.upto(4_000);
        }
        let lists = (0..2 + random.below(3)).map(|_| {
            let lost = *random.pick(&[0, 10, 30, 60]);
            let ids = *random.pick(&[
                Ids::Real,
                Ids::Missing,
                Ids::Counted,
                Ids::AllDigits,
                Ids::Fewest,
                Ids::Digits15,
            ]);
            let has = (0..made.len()).filter(|_| !random.chance(lost)).collect();
            List {
                ids,
                has: without_lone_ones(&made, has),
                is_newest_first: random.chance(50),
                speaks_another_language: random.chance(30),
            }
        });
        Self {
            lists: lists.collect(),
            made,
        }
    }

    fn file(&self, list: &List) -> FileAccount {
        let pull = |(number, at): (usize, &usize)| {
            let Made { at, end, item } = self.made[*at];
            let is_other = item == NEW && list.speaks_another_language;
            Pull {
                id: match list.ids {
                    Ids::Real => real(end).to_string(),
                    Ids::Missing => String::new(),
                    Ids::Counted => (number + 1).to_string(),
                    Ids::AllDigits => all_digits(end),
                    Ids::Fewest => js(end),
                    Ids::Digits15 => digits15(end),
                },
                uid: UID.into(),
                item_type: "Weapon".into(),
                rank_type: match item {
                    0..3 => 3,
                    3 => 4,
                    _ => 5,
                },
                ..stamped("", NAMES[item + usize::from(is_other)], &clock::format(at))
            }
        };
        let mut pulls: Vec<Pull> = list.has.iter().enumerate().map(pull).collect();
        // Only the times show which way a list goes. The reader of a file sorts by them.
        let is_in_order = pulls.iter().any(|pull| pull.time != pulls[0].time);
        if list.is_newest_first && !is_in_order {
            pulls.reverse();
        }
        FileAccount {
            is_in_order,
            ..FileAccount::of(AccountPulls {
                game: GAME,
                uid: UID.into(),
                tz: 8,
                pulls,
            })
        }
    }

    /// What is wrong with it, if anything is. Nothing stays in the database.
    fn play(&self, db: &Db) -> Option<String> {
        let names = db.names();
        let mut conn = db.conn();
        let tx = conn.transaction().unwrap();
        let read = |list: &List| {
            merge_file::save_file(&tx, &names, &self.file(list))?;
            what_is_saved(&tx, GAME, UID)
        };
        for (at, list) in self.lists.iter().enumerate() {
            let both = read(list).and_then(|first| Ok((first, read(list)?)));
            let (first, second) = match both {
                Ok(both) => both,
                Err(why) => return Some(format!("{CANNOT_BE_READ}: list {at}, {why:?}")),
            };
            if first != second && std::env::var("ONLY_LOST").is_err() {
                return Some(format!(
                    "{ONCE_MORE}: list {at}, {}",
                    what_differs(&first, &second)
                ));
            }
            if let Some(wrong) = self.wrong_after(&tx, &self.lists[..=at]) {
                return Some(format!("{wrong}, after list {at}. Saved:{}", rows_of(&tx)));
            }
        }
        // Without an id nothing shows which of two lists has the right order. Everything else comes to an end.
        let round = || {
            self.lists.iter().for_each(|list| drop(read(list).unwrap()));
            let mut rows: Vec<String> = rows_of(&tx).lines().map(String::from).collect();
            for row in &mut rows {
                if !row.contains(" 1704394800") {
                    *row = row.replace(|c: char| c.is_ascii_digit(), "");
                }
            }
            rows.sort_unstable();
            rows
        };
        let mut before = round();
        for _ in 0..6 {
            let now = round();
            if before == now {
                return None;
            }
            before = now;
        }
        Some(format!("{NO_END}: {before:#?}\n{:#?}", round()))
    }

    fn wrong_after(&self, tx: &rusqlite::Transaction<'_>, lists: &[List]) -> Option<String> {
        let (account, _) = stored::account_of(tx, GAME, UID).unwrap()?;
        let rows = stored::since(tx, account, "").unwrap();
        let mut groups: BTreeMap<(i64, usize), Vec<usize>> = BTreeMap::new();
        for (at, made) in self.made.iter().enumerate() {
            groups.entry((made.at, made.item)).or_default().push(at);
        }
        for ((moment, item), made) in groups {
            let time = clock::format(moment);
            let is_it = |row: &&stored::Stored| {
                let its = NAMES.iter().position(|name| *name == row.item.name);
                row.time == time && its.map(|its| its.min(NEW)) == Some(item)
            };
            let has = |list: &List| made.iter().filter(|at| list.has.contains(at)).count();
            let most = lists.iter().map(has).max().unwrap_or(0);
            let seen = made
                .iter()
                .filter(|at| lists.iter().any(|list| list.has.contains(at)));
            let saved: Vec<_> = rows.iter().filter(is_it).collect();
            let counted = saved.iter().filter(|row| !row.maybe_twice).count();
            // An id as the game gave it is that of one pull, whoever has it.
            let whole = lists.iter().filter(|list| list.ids == Ids::Real);
            let mut whole = whole
                .flat_map(|list| &list.has)
                .filter(|at| made.contains(at));
            if saved.len() < most {
                return Some(format!("{LOST}: {time} {}", NAMES[item]));
            }
            if item != NEW && counted > seen.count() {
                return Some(format!("{TWICE}: {time} {}", NAMES[item]));
            }
            let is_there = |at: &usize| {
                let id = real(self.made[*at].end).to_string();
                saved.iter().any(|row| row.id == id)
            };
            if !whole.all(is_there) {
                return Some(format!("{NO_ID}: {time} {}", NAMES[item]));
            }
        }
        None
    }

    fn describe(&self) -> String {
        let mut text = String::new();
        for list in &self.lists {
            let file = self.file(list);
            let shows = if file.is_in_order {
                ""
            } else {
                ", nothing shows the order"
            };
            writeln!(text, "{:?}{shows}", list.ids).unwrap();
            for pull in file.account.pulls {
                let at = pull.id.strip_prefix("17043948000000").unwrap_or(&pull.id);
                writeln!(text, "  {} {at:5} {}", &pull.time[11..], pull.name).unwrap();
            }
        }
        text
    }

    /// The smallest part of it that is still wrong in this way.
    fn shrink(mut self, db: &Db, kind: &str) -> (Self, String) {
        let mut why = self.play(db).unwrap_or_default();
        loop {
            let mut smaller = Vec::new();
            for list in 0..self.lists.len() {
                let mut next = self.clone();
                next.lists.remove(list);
                smaller.push(next);
                for at in 0..self.lists[list].has.len() {
                    let mut next = self.clone();
                    next.lists[list].has.remove(at);
                    let has = std::mem::take(&mut next.lists[list].has);
                    next.lists[list].has = without_lone_ones(&next.made, has);
                    smaller.push(next);
                }
            }
            for at in 0..self.made.len() {
                let mut next = self.clone();
                for list in &mut next.lists {
                    let mut has = std::mem::take(&mut list.has);
                    has.retain(|has| *has != at);
                    list.has = without_lone_ones(&self.made, has);
                }
                if self.lists.iter().any(|list| list.has.contains(&at)) {
                    smaller.push(next);
                }
            }
            let found = smaller.into_iter().find_map(|next| {
                let why = next.play(db).filter(|why| why.contains(kind))?;
                Some((next, why))
            });
            match found {
                Some((next, its)) => (self, why) = (next, its),
                None => return (self, why),
            }
        }
    }
}

fn rows_of(tx: &rusqlite::Transaction<'_>) -> String {
    let mut text = String::new();
    let Some((account, _)) = stored::account_of(tx, GAME, UID).unwrap() else {
        return text; // every list was empty
    };
    for row in stored::since(tx, account, "").unwrap() {
        let mark = if row.maybe_twice { " (marked)" } else { "" };
        write!(
            text,
            "\n  {} {} {}{mark}",
            &row.time[11..],
            row.id,
            row.item.name
        )
        .unwrap();
    }
    text
}

const CANNOT_BE_READ: &str = "a list cannot be read";
const ONCE_MORE: &str = "a list once more changes something";
const LOST: &str = "a pull is lost";
const TWICE: &str = "a pull is there twice";
const NO_ID: &str = "an id of the game is gone";
const NO_END: &str = "the lists come to no end";
const KINDS: [&str; 6] = [CANNOT_BE_READ, ONCE_MORE, LOST, TWICE, NO_ID, NO_END];

/// `WISHTORY_LISTS=100000` plays more of them, and `WISHTORY_FIRST_LIST=77` begins at another one.
#[test]
fn whatever_the_files_are_reading_one_twice_changes_nothing() {
    let number = |name: &str, usual: u64| std::env::var(name).map_or(usual, |n| n.parse().unwrap());
    let first = number("WISHTORY_FIRST_LIST", 1);
    let count = number("WISHTORY_LISTS", 2_000);
    let workers = 4;
    let failures: Vec<(u64, String)> = std::thread::scope(|scope| {
        let play = |worker: u64| {
            let folder = Folder::new(&format!("any-files-{worker}"));
            let db = folder.open();
            let seeds = (first..first + count).filter(|seed| seed % workers == worker);
            let wrong = seeds.filter_map(|seed| Some((seed, Case::new(seed).play(&db)?)));
            wrong.collect::<Vec<_>>()
        };
        let workers: Vec<_> = (0..workers).map(|n| scope.spawn(move || play(n))).collect();
        let found = workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap());
        found.collect()
    });
    if let Ok(file) = std::env::var("WISHTORY_LISTS_TO") {
        let all: Vec<String> = failures
            .iter()
            .map(|(seed, why)| format!("## {seed} {why}"))
            .collect();
        std::fs::write(file, all.join("\n")).unwrap();
    }
    if failures.is_empty() {
        return;
    }
    // One example of each kind.
    let mut kinds: BTreeMap<&str, Vec<u64>> = BTreeMap::new();
    for (seed, why) in &failures {
        let kind = KINDS.iter().find(|kind| why.contains(**kind));
        kinds.entry(kind.unwrap_or(&"")).or_default().push(*seed);
    }
    let folder = Folder::new("any-files-smaller");
    let db = folder.open();
    let mut text = format!("{} of {count} failed.\n", failures.len());
    for (kind, mut seeds) in kinds {
        seeds.sort_unstable();
        let (case, why) = Case::new(seeds[0]).shrink(&db, kind);
        if std::env::var("DBG").is_ok() {
            eprintln!("FINAL");
            case.play(&db);
            eprintln!("END");
        }
        writeln!(
            text,
            "\n{kind}: {} times, {:?}\nNumber {} made smaller: {}{why}",
            seeds.len(),
            &seeds[..seeds.len().min(12)],
            seeds[0],
            case.describe()
        )
        .unwrap();
    }
    panic!("{text}");
}
