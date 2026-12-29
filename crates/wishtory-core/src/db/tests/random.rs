//! Random histories, sent through every source in random order: a history of an older version and its exports,
//! Paimon.moe, files of several tools, the game itself with wishes and records that fail, our own exports, items the
//! catalog learns only later, and in between a restart, a cleared history or a safety copy brought back.
//!
//! What has to hold after every step, whatever the order was:
//!
//! * Every pull a source has given and nobody removed is there once. Only an item nobody knows yet may be there once
//!   for each of its names. A row that may be another one once more is marked, and only while no source has the whole
//!   ten-pull.
//! * There is no row that no source has given.
//! * A pull keeps its time, its wish, its item and its rarity, and an id the game gave it stays.
//! * The pulls of a second are in the order they were made in.
//! * No stretch of time is called complete in which a pull is missing.
//! * What the app says for certain about a counter, a result or a guarantee is what really happened.
//! * Where it says that pulls are missing, one was made in that time that is not saved.
//! * The same file once more changes nothing, and nothing touches the other account.
//!
//! After one complete file and one refresh, everything is known, no source has anything to add, and our own file is the
//! same history on another PC.

mod sources;
pub(super) mod world;

use super::*;
use crate::{
    analysis::{Analysis, GameData},
    catalog::BannerSet,
    models::{Pool, is_rerun_gacha_type},
    rules::RuleSet,
    uigf,
};
use sources::{Clock, Format, Ids, Tool, Whose};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::{
        LazyLock,
        atomic::{AtomicU64, AtomicUsize},
    },
};
use world::{Counter, DAY, LEARNED, Made, Random, TODAY, WORLDS, World, bundled};

/// Star Rail's post about how long it keeps warps.
static SAID_SO: LazyLock<i64> = LazyLock::new(|| clock::parse("2026-08-26 00:00:00").unwrap());

/// From one moment to another, both included. Every pull of a second is in it or none.
type Span = (i64, i64);

/// What a version up to 0.8.1 had been given.
#[derive(Debug, Clone, Copy)]
struct Older {
    file: Span,
    game: Span,
    language: usize,
    first_versions: bool,
}

#[derive(Debug, Clone, Copy)]
enum Removal {
    Clear,
    Account,
    /// Of somebody else, which must not disturb this one.
    Other,
    /// Brings back one of the safety copies there are.
    Restore(usize),
}

/// One thing that happens, with everything it needs, so that a failing history can be made smaller.
#[derive(Debug, Clone)]
enum Step {
    Upgrade {
        version: u32,
        had: Older,
    },
    OlderExport(Older),
    Paimon {
        span: Span,
        newest_first: bool,
        holes: Option<u64>,
    },
    Tool {
        span: Span,
        tool: Tool,
    },
    Refresh {
        full: bool,
        fails: Option<usize>,
        unreadable: Option<i64>,
    },
    /// Something is removed while a download runs.
    Overtaken(Removal),
    Remove(Removal),
    Learn,
    Restart,
    Export,
    ImportOwn(usize),
}

#[derive(Debug, Clone)]
struct Case {
    world: usize,
    uid: &'static str,
    /// How long the game's server keeps a pull, as long as nothing official says how long.
    keeps: i64,
    made: Vec<Made>,
    /// With the moment of each, on the server's clock.
    steps: Vec<(i64, Step)>,
}

impl Case {
    fn new(seed: u64) -> Self {
        let random = &mut Random::new(seed);
        let number = random.below(WORLDS.len() + 2).saturating_sub(2); // Genshin has the most sources
        let world = &WORLDS[number];
        let uid = *random.pick(match world.game {
            Game::Nap => &["1300000012", "1000000012", "1500000012", "1000000100"],
            _ => &["800000009", "600000009", "700000009", "600000100"],
        });
        let days = 200 + random.upto(700);
        let from = *TODAY - days * DAY + random.upto(DAY);
        let beginner = random.chance(50);
        let made = world.history(random, from, uid, beginner);
        let mut case = Self {
            world: number,
            uid,
            keeps: *random.pick(&[180, 365]) * DAY,
            made,
            steps: Vec::new(),
        };
        let mut at = from + random.upto(days) * DAY;
        if random.chance(50) {
            let had = older(random, from, at, world);
            let version = u32::try_from(random.below(6)).unwrap();
            case.steps.push((at, Step::Upgrade { version, had }));
        }
        for _ in 0..6 + random.below(14) {
            at = (at + random.upto(60) * DAY).min(*TODAY);
            let step = case.step(random, from, at);
            case.steps.push((at, step));
        }
        case
    }

    /// What the server still has at some moment. Star Rail keeps the collaboration twice as long as the rest.
    fn listed(&self, at: i64) -> Vec<Made> {
        let world = &WORLDS[self.world];
        let is_there = |m: &&Made| {
            let kept = match world.game.pool(m.wish) {
                _ if world.game != Game::Hkrpg || at < *SAID_SO => self.keeps,
                Some(Pool::Collab | Pool::CollabWeapon) => 730 * DAY,
                _ => 365 * DAY,
            };
            (at - kept..=at).contains(&m.at)
        };
        self.made.iter().filter(is_there).copied().collect()
    }

    fn step(&self, random: &mut Random, from: i64, at: i64) -> Step {
        let world = &WORLDS[self.world];
        let is_genshin = world.game == Game::Hk4e;
        let removal = |random: &mut Random| match random.below(6) {
            0 => Removal::Clear,
            1 => Removal::Account,
            2 => Removal::Other,
            _ => Removal::Restore(random.below(4)),
        };
        match random.below(100) {
            0..4 => Step::OlderExport(older(random, from, at, world)),
            4..18 if is_genshin => Step::Paimon {
                span: span(random, from, at),
                newest_first: random.chance(30),
                holes: holes(random),
            },
            4..45 => Step::Tool {
                span: span(random, from, at),
                tool: tool(random, world, world.game.server_zone(self.uid)),
            },
            45..73 => {
                let listed = self.listed(at);
                let unreadable = random.chance(10) && !listed.is_empty();
                Step::Refresh {
                    full: random.chance(20),
                    fails: random
                        .chance(15)
                        .then(|| random.below(world.game.pools().len())),
                    unreadable: unreadable.then(|| random.pick(&listed).id),
                }
            }
            73..77 => Step::Overtaken(removal(random)),
            77..83 => Step::Remove(removal(random)),
            83..87 => Step::Learn,
            87..91 => Step::Restart,
            91..96 => Step::Export,
            _ => Step::ImportOwn(random.below(4)),
        }
    }
}

fn span(random: &mut Random, from: i64, at: i64) -> Span {
    let long = (at - from).max(1);
    match random.below(4) {
        0 => (from, at),
        1 => (at - random.upto(long), at),
        2 => (from, from + random.upto(long)),
        _ => {
            let begin = from + random.upto(long);
            (begin, (begin + random.upto(long)).min(at))
        }
    }
}

fn older(random: &mut Random, from: i64, at: i64, world: &World) -> Older {
    let none = (0, -1);
    let (file, game) = match (world.game, random.below(4)) {
        (Game::Hk4e, 0) => (span(random, from, at), none),
        (Game::Hk4e, 1 | 2) => (span(random, from, at), span(random, from, at)),
        _ => (none, span(random, from, at)),
    };
    Older {
        file,
        game,
        language: if random.chance(50) {
            0
        } else {
            random.below(15)
        },
        first_versions: random.chance(30),
    }
}

fn tool(random: &mut Random, world: &World, zone: i32) -> Tool {
    let format = if world.game != Game::Nap && random.chance(30) {
        Format::Older
    } else {
        Format::Uigf4
    };
    let ids = *random.pick(&[
        Ids::Real,
        Ids::Real,
        Ids::Counted,
        Ids::CountedDown,
        Ids::Missing,
        Ids::Zero,
        Ids::Float,
        Ids::Js,
        Ids::Digits15,
    ]);
    Tool {
        format,
        ids,
        newest_first: random.chance(40),
        language: if random.chance(40) {
            0
        } else {
            random.below(15)
        },
        item_ids: random.chance(50),
        clock: if matches!(ids, Ids::Real | Ids::Float | Ids::Js | Ids::Digits15)
            && random.chance(30)
        {
            Clock::Mistaken
        } else {
            *random.pick(&[
                Clock::Stated(zone),
                Clock::Stated(zone),
                Clock::Stated(8),
                Clock::Unstated,
            ])
        },
        twice: random.chance(20),
        holes: holes(random),
    }
}

fn holes(random: &mut Random) -> Option<u64> {
    random.chance(20).then(|| random.below(1_000_000) as u64)
}

/// Without some of the pulls of every third ten-pull.
fn with_holes(given: Vec<Made>, holes: Option<u64>) -> Vec<Made> {
    let Some(number) = holes else {
        return given;
    };
    let by_chance = |id: i64, one_in: usize| {
        let mut random = Random::new(number ^ id.unsigned_abs());
        random.below(7);
        random.below(one_in) == 0
    };
    let ten_pulls = given.chunk_by(|a, b| a.at == b.at);
    ten_pulls
        .flat_map(|ten| {
            let has_holes = ten.len() > 1 && by_chance(ten[0].at, 3);
            ten.iter()
                .filter(move |m| !has_holes || !by_chance(m.id, 3))
        })
        .copied()
        .collect()
}

fn part(made: &[Made], (from, to): Span) -> Vec<Made> {
    let is_in = |m: &&Made| (from..=to).contains(&m.at);
    made.iter().filter(is_in).copied().collect()
}

/// What the sources said about the pulls that should be saved now, by the numbers the game gave them.
#[derive(Clone, Default)]
struct Known {
    seen: BTreeSet<i64>,
    /// Those whose number was in a source.
    numbered: BTreeSet<i64>,
    /// Those whose exact wish type was in a source; most files know no rerun channels.
    channelled: BTreeSet<i64>,
    /// Seconds of which the game sent some pulls and one that nobody could read. Their order is only sure when every
    /// pull has its number.
    torn: BTreeSet<i64>,
    /// Older versions did not say what is missing between their first pull and their last: what no source had, and the
    /// new items of a Paimon.moe file, which they left out without a word.
    left_out: BTreeSet<i64>,
    /// Pulls that may be there twice, as the app has said.
    maybe_twice: BTreeSet<i64>,
    /// The seconds of which one source had every pull.
    whole: BTreeSet<i64>,
    /// How many of an item one source had in a second. With other ones missing in every source nobody knows whether two
    /// sources mean the same one.
    most: BTreeMap<(i64, usize), usize>,
    /// The other account, as text.
    other: Option<String>,
}

impl Known {
    fn of(all: &[Made], made: &[Made], numbered: bool, channelled: bool) -> Self {
        let mut held = Self::without_holes(made, numbered, channelled);
        for ten in made.chunk_by(|a, b| a.at == b.at) {
            let at = ten[0].at;
            for m in ten {
                *held.most.entry((at, m.thing)).or_default() += 1;
            }
            let every = part(all, (at, at));
            if ten.len() == every.len() {
                held.whole.insert(at);
                continue;
            }
            held.torn.insert(at);
            // One pull that is left of ten looks like a single one.
            if ten.len() == 1 {
                held.left_out.extend(every.iter().map(|m| m.id));
            }
        }
        held
    }

    /// Five pulls that are left of a ten-pull and listed twice are ten rows, as those of a whole one. Only the rest of
    /// the file can show it, and one or two seconds are not enough.
    fn cannot_tell_five_twice_from_ten(&mut self, every: &[Made], given: &[Made]) {
        let seconds: Vec<&[Made]> = given.chunk_by(|a, b| a.at == b.at).collect();
        if seconds.len() < 3 && seconds.iter().all(|second| [1, 5].contains(&second.len())) {
            let of_five = seconds.iter().filter(|second| second.len() == 5);
            for second in of_five {
                let at = second[0].at;
                self.maybe_twice.extend(second.iter().map(|m| m.id));
                self.torn.remove(&at);
                let ten = every.iter().filter(|m| m.at == at);
                self.left_out.extend(ten.map(|m| m.id));
            }
        }
    }

    fn without_holes(made: &[Made], numbered: bool, channelled: bool) -> Self {
        let ids = |when: bool| made.iter().filter(move |_| when).map(|m| m.id).collect();
        // A number that looks as if a tool had rounded it shows by the others of its ten-pull that nobody has.
        let is_plain = |id: i64| id % 100 != 0 && id % 256 != 0;
        let ten_pulls = made.chunk_by(|a, b| a.at == b.at).filter(|_| numbered);
        let shown = ten_pulls.flat_map(|ten| {
            let is_shown = ten.iter().filter(|m| is_plain(m.id)).count() * 2 >= ten.len().max(4);
            ten.iter().filter(move |m| is_shown || is_plain(m.id))
        });
        Self {
            seen: ids(true),
            numbered: shown.map(|m| m.id).collect(),
            channelled: ids(channelled),
            ..Self::default()
        }
    }

    /// A ten-pull of which nothing is left shows nowhere.
    fn lose(&mut self, every: &[Made], given: &[Made]) {
        let left: BTreeSet<i64> = given.iter().map(|m| m.at).collect();
        let gone = every.iter().filter(|m| !left.contains(&m.at));
        self.left_out.extend(gone.map(|m| m.id));
    }

    fn join(&mut self, other: &Self) {
        self.seen.extend(&other.seen);
        self.numbered.extend(&other.numbered);
        self.channelled.extend(&other.channelled);
        self.left_out.extend(&other.left_out);
        self.torn.extend(&other.torn);
        self.maybe_twice.extend(&other.maybe_twice);
        self.whole.extend(&other.whole);
        for (of, count) in &other.most {
            let most = self.most.entry(*of).or_default();
            *most = (*most).max(*count);
        }
    }
}

/// The pulls one row or more can be, and those rows.
/// Positions in the pulls of the case, and in the rows of the export.
type MadeAndSaved = (Vec<usize>, Vec<usize>);
type Group<'a> = (Vec<&'a Made>, Vec<&'a Pull>);

/// The rule that was broken, and how.
struct Broken {
    rule: &'static str,
    how: String,
}

fn broken<T>(rule: &'static str, how: impl Into<String>) -> Result<T, Broken> {
    Err(Broken {
        rule,
        how: how.into(),
    })
}

impl From<AppError> for Broken {
    fn from(e: AppError) -> Self {
        Self {
            rule: "nothing fails",
            how: e.to_string(),
        }
    }
}

/// Everything that is saved of an account, a line for each pull.
fn text_of(db: &Db, game: Game, uid: &str) -> String {
    let pulls = db.pulls_for(game.as_str(), uid).unwrap();
    let lines: Vec<String> = pulls.iter().map(|p| format!("{p:?}")).collect();
    lines.join("\n")
}

const OTHER: &str = "800000123";
static DATA: LazyLock<(BannerSet, RuleSet)> =
    LazyLock::new(|| (BannerSet::bundled(), RuleSet::bundled()));

struct Play<'a> {
    case: &'a Case,
    whose: Whose,
    counters: Vec<Counter>,
    folder: &'a Folder,
    /// `None` only while it is opened again.
    db: Option<Db>,
    learned: bool,
    known: Known,
    /// What is in each safety copy.
    copies: HashMap<String, Known>,
    /// Everything that was imported, with what it holds, and our own files.
    files: Vec<(String, Known)>,
    exports: Vec<(String, Known)>,
    /// How often everything was known that is needed to compare the counters, and how often not.
    compared: (usize, usize),
}

impl<'a> Play<'a> {
    fn new(case: &'a Case, folder: &'a Folder) -> Self {
        let world = &WORLDS[case.world];
        Self {
            case,
            whose: Whose {
                world,
                uid: case.uid,
                zone: world.game.server_zone(case.uid),
            },
            counters: world.counted(&case.made),
            folder,
            db: None,
            learned: false,
            known: Known::default(),
            copies: HashMap::new(),
            files: Vec::new(),
            exports: Vec::new(),
            compared: (0, 0),
        }
    }

    fn db(&self) -> &Db {
        self.db.as_ref().unwrap()
    }

    fn game(&self) -> Game {
        self.whose.world.game
    }

    fn open(&mut self) -> Result<(), Broken> {
        self.db = None;
        let catalog = if self.learned {
            LEARNED.clone()
        } else {
            bundled()
        };
        let db = Db::open_with(&self.folder.file(), catalog)?;
        db.conn()
            .execute_batch("PRAGMA synchronous = OFF;")
            .unwrap();
        self.db = Some(db);
        Ok(())
    }

    fn text_of(&self, uid: &str) -> String {
        text_of(self.db(), self.game(), uid)
    }

    fn all(&mut self) -> Result<(usize, usize), Broken> {
        let mut steps = &self.case.steps[..];
        if let Some(((at, Step::Upgrade { version, had }), rest)) = steps.split_first() {
            self.upgrade(*at, *version, had)?;
            steps = rest;
        } else {
            self.open()?;
        }
        let is_known = |m: &&Made| !self.whose.world.things[m.thing].new;
        let Some(first) = self.case.made.iter().find(is_known) else {
            return Ok((0, 0));
        };
        let mut other = self.whose.listed(first, 0);
        other.uid = OTHER.into();
        self.db().merge(self.game().as_str(), OTHER, 8, &[other])?;
        self.known.other = Some(self.text_of(OTHER));
        for (at, step) in steps {
            let before = self.known.clone();
            self.step(*at, step)?;
            self.note_copies(&before);
            self.check(*at)?;
        }
        self.finale()?;
        Ok(self.compared)
    }

    fn upgrade(&mut self, at: i64, version: u32, had: &Older) -> Result<(), Broken> {
        let (mut rows, held) = self.older_rows(at, had);
        self.known = held;
        for row in rows.iter_mut().filter(|_| self.game() == Game::Nap) {
            row.rank_type -= 1;
        }
        old_file(self.folder, version, &rows);
        Connection::open(self.folder.file())
            .unwrap()
            .execute("UPDATE accounts SET timezone = ?1", [self.whose.zone])
            .unwrap();
        self.open()?;
        for copy in self.db().list_safety_copies() {
            self.copies.insert(copy.id, self.known.clone());
        }
        self.check(at)
    }

    fn older_rows(&self, at: i64, had: &Older) -> (Vec<Pull>, Known) {
        let until_now = |(from, to): Span| part(&self.case.made, (from, to.min(at)));
        let (file, game) = (until_now(had.file), until_now(had.game));
        let is_known = |m: &&Made| !self.whose.world.things[m.thing].new;
        let kept: Vec<Made> = file.iter().filter(is_known).copied().collect();
        let mut held = Known::of(&self.case.made, &kept, false, true);
        held.join(&Known::of(&self.case.made, &game, true, true));
        let times = || kept.iter().chain(&game).map(|m| m.at);
        if let (Some(from), Some(to)) = (times().min(), times().max()) {
            let ids: BTreeSet<i64> = kept.iter().chain(&game).map(|m| m.id).collect();
            let between = part(&self.case.made, (from, to));
            held.left_out
                .extend(between.iter().map(|m| m.id).filter(|id| !ids.contains(id)));
        }
        (
            self.whose
                .older_rows(&file, &game, had.language, had.first_versions),
            held,
        )
    }

    fn step(&mut self, at: i64, step: &Step) -> Result<(), Broken> {
        let made = &self.case.made;
        match step {
            Step::Upgrade { .. } => unreachable!("only the first"),
            Step::OlderExport(had) => {
                let (rows, held) = self.older_rows(at, had);
                self.import(self.whose.older_export(&rows), held)?;
            }
            Step::Paimon {
                span,
                newest_first,
                holes,
            } => {
                let every = part(made, (span.0, span.1.min(at)));
                let given = with_holes(every.clone(), *holes);
                let mut held = Known::of(made, &given, false, true);
                held.lose(&every, &given);
                self.import(self.whose.paimon(&given, *newest_first), held)?;
            }
            Step::Tool { span, tool } => {
                let every = part(made, (span.0, span.1.min(at)));
                let given = with_holes(every.clone(), tool.holes);
                let is_real = tool.ids == Ids::Real;
                let mut held = Known::of(made, &given, is_real, self.game() != Game::Nap);
                held.lose(&every, &given);
                if tool.twice {
                    held.cannot_tell_five_twice_from_ten(&every, &given);
                }
                self.import(self.whose.file(&given, *tool), held)?;
            }
            Step::Refresh {
                full,
                fails,
                unreadable,
            } => {
                let download = self.download(at, *full, *fails, *unreadable);
                if !download.account.pulls.is_empty() {
                    self.save(&download)?;
                }
            }
            Step::Overtaken(removal) => {
                let download = self.download(at, false, None, None);
                let removed = self.remove(*removal)?;
                if download.account.pulls.is_empty() {
                    return Ok(());
                }
                if !removed || matches!(removal, Removal::Other) {
                    return self.save(&download);
                }
                if !matches!(self.db().save_download(&download), Err(AppError::Cancelled)) {
                    return broken("a download that was overtaken is not saved", "it was");
                }
            }
            Step::Remove(removal) => {
                self.remove(*removal)?;
            }
            Step::Learn => {
                self.learned = true;
                self.db().use_catalog(LEARNED.clone())?;
            }
            Step::Restart => self.open()?,
            Step::Export => {
                if !self.known.seen.is_empty() {
                    let (text, _) = uigf::export(
                        self.db(),
                        uigf::ExportFormat::Uigf4,
                        Some(self.game()),
                        Some(self.case.uid),
                    )?;
                    self.exports.push((text, self.known.clone()));
                }
            }
            Step::ImportOwn(number) => {
                if !self.exports.is_empty() {
                    let (text, held) = self.exports[number % self.exports.len()].clone();
                    self.import(text, held)?;
                }
            }
        }
        Ok(())
    }

    fn download(
        &self,
        at: i64,
        full: bool,
        fails: Option<usize>,
        unreadable: Option<i64>,
    ) -> Download {
        let listed = self.case.listed(at);
        self.whose
            .download(self.db(), &listed, at, full, fails, unreadable)
    }

    fn save(&mut self, download: &Download) -> Result<(), Broken> {
        let before = self.known.clone();
        let ids: BTreeSet<i64> = download
            .account
            .pulls
            .iter()
            .map(|p| p.id.parse().unwrap())
            .collect();
        let given: Vec<Made> = self
            .case
            .made
            .iter()
            .filter(|m| ids.contains(&m.id))
            .copied()
            .collect();
        self.known
            .join(&Known::of(&self.case.made, &given, true, true));
        self.known.numbered.extend(&ids);
        self.known
            .torn
            .extend(download.gaps.iter().map(|(_, at)| *at));
        self.db().save_download(download)?;
        self.note_copies(&before);
        let zone = self.db().timezone_of(self.game(), self.case.uid)?;
        if zone != Some(self.whose.zone) {
            return broken("the server knows its clock", format!("{zone:?}"));
        }
        Ok(())
    }

    /// The copies that were made just now, of what was there before.
    fn note_copies(&mut self, before: &Known) {
        for copy in self.db().list_safety_copies() {
            self.copies.entry(copy.id).or_insert_with(|| before.clone());
        }
    }

    /// Returns whether there was anything to do.
    fn remove(&mut self, removal: Removal) -> Result<bool, Broken> {
        let before = self.known.clone();
        let removed = self.remove_now(removal)?;
        self.note_copies(&before);
        Ok(removed)
    }

    fn remove_now(&mut self, removal: Removal) -> Result<bool, Broken> {
        match removal {
            Removal::Clear => {
                self.db().clear_all_history()?;
                self.known = Known::default();
            }
            Removal::Account => {
                self.db().delete_account(self.game(), self.case.uid)?;
                let other = self.known.other.take();
                self.known = Known {
                    other,
                    ..Known::default()
                };
            }
            Removal::Other => {
                self.db().delete_account(self.game(), OTHER)?;
                self.known.other = None;
            }
            Removal::Restore(number) => {
                let copies = self.db().list_safety_copies();
                if copies.is_empty() {
                    return Ok(false);
                }
                let id = &copies[number % copies.len()].id;
                let held = self.copies[id].clone();
                self.db().restore_safety_copy(id)?;
                self.known = held;
            }
        }
        Ok(true)
    }

    /// A file without a pull is refused, which is fine.
    fn import(&mut self, text: String, mut held: Known) -> Result<(), Broken> {
        let count = |play: &Self| {
            let accounts = play.db().list_accounts().unwrap();
            let is_it = |a: &&Account| a.game == play.game() && a.uid == play.case.uid;
            accounts.iter().find(is_it).map_or(0, |a| a.pull_count)
        };
        let before = count(self);
        let read = uigf::tests::import(self.db(), &text);
        if held.seen.is_empty() {
            return Ok(());
        }
        let read = read?;
        if read
            .warnings
            .iter()
            .any(|w| w.contains("may be saved twice"))
        {
            held.maybe_twice.clone_from(&held.seen);
        }
        self.known.join(&held);
        let (added, now) = (i64::try_from(read.added).unwrap(), count(self));
        // A file can also show that two rows of an unknown item are one pull.
        if now > before + added || (self.learned && now < before + added) {
            return broken(
                "the summary says how many are new",
                format!("{added}, {before} before and {now} now"),
            );
        }
        let first = saved_of(self.db(), self.game(), self.case.uid)?;
        let again = uigf::tests::import(self.db(), &text)?;
        let second = saved_of(self.db(), self.game(), self.case.uid)?;
        if again.added > 0 || first != second {
            return broken(
                "the same file once more changes nothing",
                format!("{} added\n{}", again.added, what_differs(&first, &second)),
            );
        }
        self.files.push((text, held));
        Ok(())
    }

    /// The rows of the account with the pull each of them can be.
    fn check(&mut self, now: i64) -> Result<(), Broken> {
        let (game, uid) = (self.game(), self.case.uid);
        let other = Some(self.text_of(OTHER)).filter(|text| !text.is_empty());
        if other != self.known.other {
            return broken(
                "nothing touches the other account",
                format!("{other:?}\n{:?}", self.known.other),
            );
        }
        let world = self.whose.world;
        let rows = self.db().pulls_for(game.as_str(), uid)?;
        let notes = self.db().notes_for(game, uid)?;
        let is_marked = |row: &Pull| notes.get(&row.id).is_some_and(|note| note.maybe_twice);
        let zone = self.db().timezone_of(game, uid)?.unwrap_or(self.whose.zone);
        // From the server's clock to the one the account is saved with.
        let moved = i64::from(zone - self.whose.zone) * 3_600;
        let seen: Vec<usize> = (0..self.case.made.len())
            .filter(|at| self.known.seen.contains(&self.case.made[*at].id))
            .collect();

        let mut groups: BTreeMap<(i64, &str, usize), Group<'_>> = BTreeMap::new();
        for at in &seen {
            let m = &self.case.made[*at];
            let key = (m.at, world.shared(m.wish), m.thing);
            groups.entry(key).or_default().0.push(m);
        }
        for row in &rows {
            let Some(thing) = world.thing_of(row) else {
                return broken("no row that nobody has given", format!("{row:?}"));
            };
            let key = (
                clock::parse(&row.time).unwrap() - moved,
                world.shared(&row.gacha_type),
                thing,
            );
            groups.entry(key).or_default().1.push(row);
        }
        for ((at, _, thing), (made, rows)) in &groups {
            let thing = &world.things[*thing];
            let how = || {
                let near: Vec<String> = groups
                    .range((at - DAY, "", 0)..(at + DAY, "", 0))
                    .map(|((at, wish, thing), (made, rows))| {
                        let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
                        let made: Vec<i64> = made.iter().map(|m| m.id).collect();
                        format!(
                            "  {} {wish} {}: made {made:?}, saved {ids:?}",
                            clock::format(*at),
                            world.things[*thing].names[0]
                        )
                    })
                    .collect();
                format!(
                    "{} on {}\n{}",
                    thing.names[0],
                    clock::format(*at),
                    near.join("\n")
                )
            };
            let is_clear = self.learned || !thing.new;
            if made.is_empty() {
                return broken("no row that nobody has given", how());
            }
            let most = self.known.most.get(&(*at, made[0].thing)).copied();
            let is_whole = self.known.whole.contains(at);
            let given = if is_whole {
                made.len()
            } else {
                most.unwrap_or(0)
            };
            if rows.len() < given {
                return broken("no pull is lost", how());
            }
            let may_be_twice = made.iter().any(|m| self.known.maybe_twice.contains(&m.id));
            let counted = rows.iter().filter(|row| !is_marked(row)).count();
            if counted > made.len() && !may_be_twice && (is_clear || counted > made.len() * 4) {
                return broken("no pull is there twice", how());
            }
            let of_second = |m: &&usize| self.case.made[**m].at == *at;
            let all_clear = self.learned
                || !(seen.iter().filter(of_second))
                    .any(|m| world.things[self.case.made[*m].thing].new);
            let is_ten = part(&self.case.made, (*at, *at)).len() == 10;
            if is_whole && is_ten && all_clear && !may_be_twice && counted < rows.len() {
                return broken("whoever has the whole ten-pull settles it", how());
            }
            if is_clear
                && rows
                    .iter()
                    .any(|r| r.rank_type != thing.rank || r.item_id != thing.id)
            {
                return broken("an item is what it is", how());
            }
            let has_numbers = made
                .iter()
                .filter(|m| self.known.numbered.contains(&m.id))
                .all(|m| rows.iter().any(|row| row.id == m.id.to_string()));
            if !has_numbers {
                return broken("an id of the game stays", how());
            }
            let wish = made[0].wish; // one second is one wish
            let is_right = |row: &&Pull| {
                row.gacha_type == wish
                    || (row.gacha_type == world.shared(wish)
                        && !made.iter().all(|m| self.known.channelled.contains(&m.id)))
            };
            if !rows.iter().all(is_right) {
                return broken("a pull keeps its wish", how());
            }
        }

        for stretch in self.db().coverage(game, uid)? {
            let (from, to) = (stretch.from - moved, stretch.to - moved);
            if to > now {
                return broken("no stretch reaches into the future", clock::format(to));
            }
            // A second with two to nine pulls shows by itself that others are missing.
            let shows_it =
                |m: &Made| self.known.torn.contains(&m.at) && !self.known.whole.contains(&m.at);
            let missing = self.case.made.iter().find(|m| {
                world.list_of(m.wish) == stretch.wish_type
                    && (from..=to).contains(&m.at)
                    && !self.known.seen.contains(&m.id)
                    && !self.known.left_out.contains(&m.id)
                    && !shows_it(m)
            });
            if let Some(m) = missing {
                return broken(
                    "no pull is missing where nothing is",
                    format!(
                        "{} in {} from {} to {}",
                        clock::format(m.at),
                        stretch.wish_type,
                        clock::format(from),
                        clock::format(to)
                    ),
                );
            }
        }

        // From here on it must be clear what every item is.
        let is_new = |at: &usize| world.things[self.case.made[*at].thing].new;
        if !self.learned && seen.iter().any(is_new) {
            self.compared.1 += 1;
            return Ok(());
        }
        // The pulls of a second and the rows that count, each in their order.
        let mut seconds: BTreeMap<(i64, &str), MadeAndSaved> = BTreeMap::new();
        for at in &seen {
            let m = &self.case.made[*at];
            let second = seconds.entry((m.at, world.shared(m.wish))).or_default();
            second.0.push(*at);
        }
        for (at, row) in rows.iter().enumerate().filter(|(_, row)| !is_marked(row)) {
            let time = clock::parse(&row.time).unwrap() - moved;
            let second = seconds.entry((time, world.shared(&row.gacha_type)));
            second.or_default().1.push(at);
        }
        let mut pairs = Vec::new();
        for ((at, _), (made, saved)) in &seconds {
            if saved.len() > made.len() {
                self.compared.1 += 1; // some are there twice, as the app has said
                return Ok(());
            }
            let as_made = made.iter().map(|at| self.case.made[*at].thing);
            let as_saved = saved.iter().map(|at| world.thing_of(&rows[*at]).unwrap());
            if as_made.eq(as_saved) {
                pairs.extend(saved.iter().copied().zip(made.iter().copied()));
                continue;
            }
            let unnumbered = |at: &usize| !self.known.numbered.contains(&self.case.made[*at].id);
            // Of a ten-pull with holes in every source nobody knows the order, unless the ids of the game show it.
            if self.known.torn.contains(at) && made.iter().any(unnumbered) {
                continue;
            }
            let saved: Vec<String> = saved
                .iter()
                .map(|at| format!("{} {}", rows[*at].id, rows[*at].item_id))
                .collect();
            let made: Vec<String> = made
                .iter()
                .map(|at| &self.case.made[*at])
                .map(|m| format!("{} {}", m.id, world.things[m.thing].id))
                .collect();
            return broken(
                "a second is in order",
                format!("{}\nsaved {saved:#?}\nmade {made:#?}", clock::format(*at)),
            );
        }
        self.compare_the_counters(&seen, &pairs, zone)
    }

    /// What the app says for certain about counters and results has to be true.
    /// `pairs` says which row is which pull.
    fn compare_the_counters(
        &mut self,
        seen: &[usize],
        pairs: &[(usize, usize)],
        zone: i32,
    ) -> Result<(), Broken> {
        let made = &self.case.made;
        let world = self.whose.world;
        let known = &self.known;
        if seen.is_empty() {
            return Ok(());
        }
        // What makes the app believe something else, and cannot be seen in the pulls: another clock, a rerun channel
        // that was called by the ordinary one, and a pull an older version did not mention.
        let is_misled = zone != self.whose.zone
            || seen.iter().any(|at| {
                let m = &made[*at];
                is_rerun_gacha_type(world.game.as_str(), m.wish)
                    && !known.channelled.contains(&m.id)
            })
            || known.left_out.iter().any(|id| !known.seen.contains(id));
        if is_misled {
            self.compared.1 += 1;
            return Ok(());
        }
        self.compared.0 += 1;
        let names = self.db().names();
        let data = GameData {
            names: &names,
            banners: &DATA.0,
            rules: &DATA.1,
        };
        let account = self.db().load(world.game, self.case.uid)?.unwrap();
        let stretches = account.coverage.clone();
        let analysis = Analysis::new(account, data);
        let fits = |said: u32, at_least: bool, real: u32| {
            if at_least { said <= real } else { said == real }
        };
        let around = |at: usize| {
            let m = &made[at];
            let list = world.list_of(m.wish);
            let covered: Vec<String> = stretches
                .iter()
                .filter(|s| s.wish_type == list)
                .map(|s| format!("{} to {}", clock::format(s.from), clock::format(s.to)))
                .collect();
            format!(
                "{} {}\ncovered {covered:#?}",
                clock::format(m.at),
                world.things[m.thing].names[0]
            )
        };
        for (row, at) in pairs {
            let pull = &analysis.pulls[*row];
            let real = &self.counters[*at];
            let rank = world.things[made[*at].thing].rank;
            let pity = if rank == 5 {
                real.five_pity
            } else {
                real.four_pity
            };
            if pull
                .pity
                .is_some_and(|said| !fits(said, pull.at_least, pity))
            {
                return broken(
                    "a counter that is shown is right",
                    format!(
                        "{:?}, at least: {}, really {pity}: {}",
                        pull.pity,
                        pull.at_least,
                        around(*at)
                    ),
                );
            }
            if pull.outcome.is_some() && pull.outcome != real.outcome {
                return broken(
                    "a result that is shown is right",
                    format!(
                        "{:?}, really {:?}: {}",
                        pull.outcome,
                        real.outcome,
                        around(*at)
                    ),
                );
            }
        }
        let newest = made[seen[seen.len() - 1]].at;
        for run in &analysis.pools {
            let wish_type = world.game.spec(run.pool).unwrap().wish_types[0];
            for said in &run.missing {
                let is_in = |m: &Made| {
                    said.from.is_none_or(|from| from <= m.at) && said.to.is_none_or(|to| m.at <= to)
                };
                let is_missing = |m: &&Made| {
                    is_in(m) && world.list_of(m.wish) == wish_type && !known.seen.contains(&m.id)
                };
                if made.iter().find(is_missing).is_none() {
                    let time = |at: Option<i64>| at.map(clock::format);
                    let (from, to) = (time(said.from), time(said.to));
                    return broken(
                        "a pull is missing where the app says so",
                        format!("{:?} from {from:?} to {to:?}", run.pool),
                    );
                }
            }
            let of_pool = |at: &&usize| world.list_of(made[**at].wish) == wish_type;
            let last = seen.iter().rfind(of_pool);
            // Up to the last pull of the pool that is saved. Without one, up to the last look at the pool.
            let in_a_stretch = stretches.iter().filter(|s| s.wish_type == wish_type);
            let looked_at = in_a_stretch.map(|s| s.to.min(newest)).max();
            let at = last.copied().or_else(|| {
                let is_before = |m: &Made| {
                    looked_at.is_some_and(|look| m.at <= look) && world.list_of(m.wish) == wish_type
                };
                made.iter().rposition(is_before)
            });
            let real = at.map_or_default(|at| self.counters[at]);
            let place = last.map_or_default(|at| around(*at));
            if !fits(run.pity, run.at_least, real.five)
                || !fits(run.four_pity, run.four_at_least, real.four)
            {
                return broken(
                    "a counter that is shown is right",
                    format!(
                        "{:?}: {} and {}, at least: {} and {}, really {real:?}: {place}",
                        run.pool, run.pity, run.four_pity, run.at_least, run.four_at_least
                    ),
                );
            }
            if run.guaranteed.is_some_and(|said| said != real.guaranteed) {
                return broken(
                    "a guarantee that is shown is right",
                    format!(
                        "{:?}: {:?}, really {real:?}: {place}",
                        run.pool, run.guaranteed
                    ),
                );
            }
        }
        Ok(())
    }

    fn finale(&mut self) -> Result<(), Broken> {
        let now = *TODAY;
        self.step(now, &Step::Learn)?;
        self.check(now)?;
        let complete = Tool {
            format: Format::Uigf4,
            ids: Ids::Real,
            newest_first: false,
            language: 0,
            item_ids: true,
            clock: Clock::Stated(self.whose.zone),
            twice: false,
            holes: None,
        };
        let everything = (0, now);
        self.step(
            now,
            &Step::Tool {
                span: everything,
                tool: complete,
            },
        )?;
        self.check(now)?;
        self.step(
            now,
            &Step::Refresh {
                full: true,
                fails: None,
                unreadable: None,
            },
        )?;
        self.check(now)?;
        // What was cleared comes back with the files it was from, and then nothing is new any more.
        let files = std::mem::take(&mut self.files);
        for (file, held) in &files {
            uigf::tests::import(self.db(), file)?;
            self.known.join(held);
        }
        self.check(now)?;
        let before = saved_of(self.db(), self.game(), self.case.uid)?;
        for (file, _) in files {
            uigf::tests::import(self.db(), &file)?;
            let now = saved_of(self.db(), self.game(), self.case.uid)?;
            if now != before {
                return broken(
                    "in the end no source has anything to add",
                    format!("{}\n{file:.300}", what_differs(&before, &now)),
                );
            }
        }
        let after = self.text_of(self.case.uid);
        for full in [false, true] {
            self.step(
                now,
                &Step::Refresh {
                    full,
                    fails: None,
                    unreadable: None,
                },
            )?;
        }
        if self.text_of(self.case.uid) != after {
            return broken("in the end no source has anything to add", "a refresh");
        }
        let there = Folder::new(&format!(
            "{}-there",
            self.folder.0.file_name().unwrap().to_string_lossy()
        ));
        let there = (Db::open_with(&there.file(), LEARNED.clone())?, there);
        let (ours, _) = uigf::export(self.db(), uigf::ExportFormat::Uigf4, None, None)?;
        uigf::tests::import(&there.0, &ours)?;
        let game = self.game();
        let on_the_other_pc = text_of(&there.0, game, self.case.uid);
        if on_the_other_pc != after {
            return broken(
                "our own file is the same history on another PC",
                format!("{after}\n{on_the_other_pc}"),
            );
        }
        // A file does not say to the second how long ago the last look was.
        let newest = self.case.made.last().map_or(0, |m| m.at);
        let covered = |db: &Db| -> Result<Vec<Stretch>, AppError> {
            let mut stretches = db.coverage(game, self.case.uid)?;
            for stretch in &mut stretches {
                stretch.to = stretch.to.min(newest);
            }
            Ok(stretches)
        };
        let (here, there) = (covered(self.db())?, covered(&there.0)?);
        if here != there {
            return broken(
                "our own file is the same history on another PC",
                format!("{here:#?}\n{there:#?}"),
            );
        }
        Ok(())
    }
}

fn play(case: &Case) -> Result<(usize, usize), Broken> {
    static FOLDERS: AtomicU64 = AtomicU64::new(0);
    let folder = Folder::new(&format!(
        "random-{}",
        FOLDERS.fetch_add(1, Ordering::Relaxed)
    ));
    if case.made.is_empty() {
        return Ok((0, 0));
    }
    let played = std::panic::catch_unwind(|| Play::new(case, &folder).all());
    played.unwrap_or_else(|_| broken("nothing panics", "see above"))
}

/// The smallest part of a failing history that still breaks the same rule, and how it does.
fn shrink(mut case: Case, rule: &str) -> (Case, String) {
    let mut how = String::from("it does not fail every time");
    let mut tries = 0;
    let mut fails = |next: &Case| {
        tries += 1;
        let why = (tries < 1_000).then(|| play(next).err()).flatten();
        let why = why.filter(|why| why.rule == rule);
        why.map(|why| how = why.how).is_some()
    };
    if !fails(&case) {
        return (case, how);
    }
    loop {
        let mut changed = false;
        for at in (0..case.steps.len()).rev() {
            let mut next = case.clone();
            next.steps.remove(at);
            if fails(&next) {
                (case, changed) = (next, true);
            }
        }
        // A second of one wish holds one pull or ten, so all of them go or none.
        let seconds = |case: &Case| -> Vec<Vec<Made>> {
            let seconds = case.made.chunk_by(|a, b| a.at == b.at);
            seconds.map(<[Made]>::to_vec).collect()
        };
        let mut size = seconds(&case).len() / 2;
        while size > 0 {
            let mut at = 0;
            while at < seconds(&case).len() {
                let mut next = case.clone();
                let mut left = seconds(&case);
                left.drain(at..(at + size).min(left.len()));
                next.made = left.concat();
                if fails(&next) {
                    (case, changed) = (next, true);
                } else {
                    at += size;
                }
            }
            size /= 2;
        }
        if !changed {
            return (case, how);
        }
    }
}

fn describe(case: &Case) -> String {
    let world = &WORLDS[case.world];
    let mut text = format!(
        "{} {}, the server keeps {} days\n",
        world.game.display(),
        case.uid,
        case.keeps / DAY
    );
    for (at, step) in &case.steps {
        writeln!(text, "{} {step:?}", clock::format(*at)).unwrap();
    }
    for m in case.made.iter().take(40) {
        let thing = &world.things[m.thing];
        writeln!(
            text,
            "  {} ({}) {} {} {}★ {}",
            clock::format(m.at),
            m.at,
            m.id,
            m.wish,
            thing.rank,
            thing.names[0]
        )
        .unwrap();
    }
    if case.made.len() > 40 {
        writeln!(text, "  and {} more", case.made.len() - 40).unwrap();
    }
    text
}

/// `WISHTORY_HISTORIES=1000` plays more of them, and `WISHTORY_FIRST_HISTORY=77` begins at another one.
#[test]
fn whatever_the_order_every_pull_is_saved_once_and_in_its_place() {
    let number = |name: &str, usual: u64| std::env::var(name).map_or(usual, |n| n.parse().unwrap());
    let first = number("WISHTORY_FIRST_HISTORY", 1);
    let count = number("WISHTORY_HISTORIES", 16);
    let end = first + count;
    let next = AtomicU64::new(first);
    let compared = [AtomicUsize::new(0), AtomicUsize::new(0)];
    let failures = Mutex::new(BTreeMap::new());
    let workers = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(8);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let seed = next.fetch_add(1, Ordering::Relaxed);
                    if seed >= end {
                        return;
                    }
                    let case = Case::new(seed);
                    match play(&case) {
                        Ok((yes, no)) => {
                            compared[0].fetch_add(yes, Ordering::Relaxed);
                            compared[1].fetch_add(no, Ordering::Relaxed);
                        }
                        Err(why) => {
                            failures.lock().unwrap().insert(seed, why);
                        }
                    }
                }
            });
        }
    });
    let failures = failures.into_inner().unwrap();
    let [yes, no] = compared.map(AtomicUsize::into_inner);
    println!("{count} histories, the counters compared {yes} times and not {no} times");
    let mut rules: BTreeMap<&str, Vec<u64>> = BTreeMap::new();
    for (seed, why) in &failures {
        rules.entry(why.rule).or_default().push(*seed);
    }
    // One example of each.
    let examples: String = std::thread::scope(|scope| {
        let examples: Vec<_> = rules
            .iter()
            .map(|(rule, seeds)| {
                scope.spawn(move || {
                    let (case, why) = shrink(Case::new(seeds[0]), rule);
                    format!(
                        "{rule}: {seeds:?}\nHistory {} made smaller: {}\n{why}\n\n",
                        seeds[0],
                        describe(&case)
                    )
                })
            })
            .collect();
        examples
            .into_iter()
            .map(|example| example.join().unwrap())
            .collect()
    });
    assert!(
        examples.is_empty(),
        "{} of {count} histories failed.\n\n{examples}",
        failures.len()
    );
    assert!(
        count < 16 || yes * 3 > no,
        "too few histories in which the counters are known"
    );
}
