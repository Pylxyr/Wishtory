//! What the pulls look like on their way into the app: the files of every tool, and the list of the game's server.

use super::{
    super::*,
    world::{Made, World},
};
use crate::models::is_rerun_gacha_type;
use serde_json::{Value, json};
use std::collections::HashMap;

/// Whose pulls they are.
#[derive(Clone, Copy)]
pub struct Whose {
    pub world: &'static World,
    pub uid: &'static str,
    /// The clock of the server.
    pub zone: i32,
}

/// What another tool did to the ids of the game.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ids {
    Real,
    /// From 1 in every wish.
    Counted,
    /// From 1 in every wish as well, but in the order of a list with the newest first.
    CountedDown,
    Missing,
    /// What some tools write for a missing one.
    Zero,
    /// Kept as a floating-point number, which only knows multiples of 256, and written with all its digits.
    Float,
    /// The same, written with the fewest digits, as JavaScript does.
    Js,
    /// Kept by a spreadsheet, which only knows 15 digits.
    Digits15,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    Uigf4,
    /// UIGF 2 or 3 for Genshin and SRGF for Star Rail: one account, and the clock need not be stated.
    Older,
}

/// The clock a tool writes its times on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Clock {
    /// The server's, without saying so.
    Unstated,
    /// This one, and it says so.
    Stated(i32),
    /// The server's, but it says that it is Asia's. Only the ids can show it.
    Mistaken,
}

impl Clock {
    fn stated(self) -> Option<i32> {
        match self {
            Self::Unstated => None,
            Self::Stated(zone) => Some(zone),
            Self::Mistaken => Some(8),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Tool {
    pub format: Format,
    pub ids: Ids,
    pub newest_first: bool,
    /// The one the game ran in; 0 is English.
    pub language: usize,
    /// Star Rail and Zenless always send them, Genshin never does; a tool may look them up.
    pub item_ids: bool,
    pub clock: Clock,
    /// The tool put two of its own files together and has every row twice.
    pub twice: bool,
    /// It lost some pulls of ten-pulls; which ones follows from the number.
    pub holes: Option<u64>,
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "that is what those tools do"
)]
fn as_float(id: i64) -> i64 {
    id as f64 as i64
}

/// Whether a file shows in which order its pulls are written. When each wish was made in a single second, nobody can
/// tell.
fn shows_its_order(world: &World, made: &[Made]) -> bool {
    let mut first: HashMap<&str, i64> = HashMap::new();
    made.iter()
        .any(|m| *first.entry(world.shared(m.wish)).or_insert(m.at) != m.at)
}

impl Whose {
    fn time(&self, made: &Made, clock: Clock) -> String {
        let zone = match clock {
            Clock::Stated(zone) => zone,
            Clock::Unstated | Clock::Mistaken => self.zone,
        };
        clock::format(made.at + i64::from(zone - self.zone) * 3_600)
    }

    /// The pull as the game's server lists it for a refresh, or listed it for an older version in some language.
    pub fn listed(&self, made: &Made, language: usize) -> Pull {
        let game = self.world.game;
        let thing = &self.world.things[made.thing];
        Pull {
            id: made.id.to_string(),
            game: game.as_str().into(),
            uid: self.uid.into(),
            gacha_type: made.wish.into(),
            gacha_id: String::new(),
            item_id: if game == Game::Hk4e {
                String::new()
            } else {
                thing.id.clone()
            },
            name: thing.name(language).into(),
            item_type: thing.kind.game_word(game).into(),
            rank_type: thing.rank,
            time: clock::format(made.at),
            lang: if language == 0 { "en-us" } else { "ja-jp" }.into(),
            count: 1,
        }
    }

    /// A Paimon.moe backup, with the counters it shows.
    pub fn paimon(&self, made: &[Made], newest_first: bool) -> String {
        let mut root = json!({"wish-uid": self.uid});
        for (collection, list) in [
            ("beginners", "100"),
            ("standard", "200"),
            ("character-event", "301"),
            ("weapon-event", "302"),
            ("chronicled", "500"),
        ] {
            let (mut fives, mut fours) = (0, 0);
            let mut rows: Vec<Value> = made
                .iter()
                .filter(|m| self.world.shared(m.wish) == list)
                .map(|m| {
                    let thing = &self.world.things[m.thing];
                    (fives, fours) = (fives + 1, fours + 1);
                    let pity = match thing.rank {
                        5 => std::mem::take(&mut fives),
                        4 => std::mem::take(&mut fours),
                        _ => 1,
                    };
                    json!({"type": thing.kind.as_str(), "code": m.wish, "id": thing.key,
                           "time": clock::format(m.at), "pity": pity})
                })
                .collect();
            if newest_first && shows_its_order(self.world, made) {
                rows.reverse();
            }
            if !rows.is_empty() {
                root[format!("wish-counter-{collection}")] = json!({"pulls": rows});
            }
        }
        root.to_string()
    }

    /// The rows a version up to 0.8.1 had after reading a Paimon.moe file and downloading the history in some language.
    /// It did not count the items of the file that it did not know, and compared names, so that only an English game
    /// and the file were recognised as one. The first versions counted through a whole wish, later ones through a
    /// second.
    pub fn older_rows(
        &self,
        file: &[Made],
        game: &[Made],
        language: usize,
        first_versions: bool,
    ) -> Vec<Pull> {
        let mut places: HashMap<(&str, i64), usize> = HashMap::new();
        let mut rows: Vec<Pull> = game.iter().map(|m| self.listed(m, language)).collect();
        let mut listed: HashMap<(i64, &str, usize), usize> = HashMap::new();
        for m in game.iter().filter(|_| language == 0) {
            *listed
                .entry((m.at, self.world.shared(m.wish), m.thing))
                .or_default() += 1;
        }
        for m in file.iter().filter(|m| !self.world.things[m.thing].new) {
            let shared = self.world.shared(m.wish);
            let place = places
                .entry((shared, if first_versions { 0 } else { m.at }))
                .or_default();
            let mut pull = self.listed(m, 0);
            pull.id = if first_versions {
                format!("pmoe-{shared}-{place}")
            } else {
                pull_id::own(self.world.game, self.uid, m.wish, &pull.time, *place)
            };
            *place += 1;
            match listed.get_mut(&(m.at, shared, m.thing)) {
                Some(count @ 1..) => *count -= 1,
                _ => rows.push(pull),
            }
        }
        rows.sort_by_key(|p| (p.time.clone(), p.id.parse::<i64>().unwrap_or(0)));
        rows
    }

    /// What version 0.8.1 wrote for the rows it had: every one of them, in its order.
    pub fn older_export(&self, rows: &[Pull]) -> String {
        let game = self.world.game.as_str();
        let list: Vec<Value> = rows
            .iter()
            .map(|p| {
                let shared = self.world.shared(&p.gacha_type);
                let mut row = json!({
                    "id": p.id, "gacha_type": if game == "nap" { shared } else { &p.gacha_type },
                    "item_id": p.item_id, "name": p.name, "item_type": p.item_type,
                    "rank_type": self.written_rank(p.rank_type), "time": p.time, "lang": p.lang, "count": "1",
                    "gacha_id": "", "uigf_gacha_type": shared,
                });
                if is_rerun_gacha_type(game, &p.gacha_type) {
                    row["wishtory_gacha_type"] = p.gacha_type.clone().into();
                }
                row
            })
            .collect();
        json!({
            "info": {"export_timestamp": 1, "export_app": "Wishtory", "export_app_version": "0.8.1", "version": "v4.2"},
            game: [{"uid": self.uid, "timezone": self.zone, "lang": "ja-jp", "list": list}]
        })
        .to_string()
    }

    fn written_rank(&self, rank: u8) -> String {
        (if self.world.game == Game::Nap {
            rank - 1
        } else {
            rank
        })
        .to_string()
    }

    /// A file of another tool.
    pub fn file(&self, made: &[Made], tool: Tool) -> String {
        let game = self.world.game;
        let mut counters: HashMap<&str, usize> = HashMap::new();
        let mut of_wish: HashMap<&str, Vec<Made>> = HashMap::new();
        for m in made {
            of_wish
                .entry(self.world.shared(m.wish))
                .or_default()
                .push(*m);
        }
        let mut rows: Vec<Value> = made
            .iter()
            .map(|m| {
                let thing = &self.world.things[m.thing];
                let shared = self.world.shared(m.wish);
                let counter = counters.entry(shared).or_default();
                *counter += 1;
                let of_wish = &of_wish[shared];
                let id = match tool.ids {
                    Ids::Real => m.id.to_string(),
                    Ids::CountedDown if shows_its_order(self.world, of_wish) => (of_wish.len() + 1 - *counter).to_string(),
                    Ids::Counted | Ids::CountedDown => counter.to_string(),
                    Ids::Missing => String::new(),
                    Ids::Zero => "0".into(),
                    Ids::Float => as_float(m.id).to_string(),
                    Ids::Js => as_float(m.id).to_string().parse::<f64>().unwrap().to_string(),
                    Ids::Digits15 => (m.id / 10_000 * 10_000).to_string(),
                };
                let mut row = json!({
                    "id": id, "uigf_gacha_type": shared, "name": thing.name(tool.language),
                    "gacha_type": if game == Game::Nap { shared } else { m.wish },
                    "item_type": thing.kind.game_word(game), "rank_type": self.written_rank(thing.rank),
                    "time": self.time(m, tool.clock), "count": "1"
                });
                if tool.item_ids || game != Game::Hk4e {
                    row["item_id"] = thing.id.clone().into();
                }
                row
            })
            .collect();
        if tool.twice {
            rows = rows.iter().chain(&rows).cloned().collect();
        }
        if tool.newest_first && shows_its_order(self.world, made) {
            rows.reverse();
        }
        let mut account =
            json!({"uid": self.uid, "lang": if tool.language == 0 { "en-us" } else { "zh-cn" }});
        let mut info =
            json!({"export_timestamp": 1, "export_app": "another", "export_app_version": "1"});
        if tool.format == Format::Uigf4 || game == Game::Nap {
            if let Some(zone) = tool.clock.stated() {
                account["timezone"] = zone.into();
            }
            account["list"] = rows.into();
            info["version"] = "v4.0".into();
            return json!({"info": info, game.as_str(): [account]}).to_string();
        }
        for (key, value) in account.as_object().unwrap() {
            info[key] = value.clone();
        }
        if let Some(zone) = tool.clock.stated() {
            info["region_time_zone"] = zone.into();
        }
        info[if game == Game::Hk4e {
            "uigf_version"
        } else {
            "srgf_version"
        }] = if game == Game::Hk4e { "v2.2" } else { "v1.0" }.into();
        json!({"info": info, "list": rows}).to_string()
    }

    /// What a refresh gets that asks for `listed`, as `fetch.rs` does it: every wish back to its mark, or as far as the
    /// server goes. Of the wish `fails` nothing arrives, and the record of `unreadable` is one nobody can read.
    pub fn download(
        &self,
        db: &Db,
        listed: &[Made],
        at: i64,
        full: bool,
        fails: Option<usize>,
        unreadable: Option<i64>,
    ) -> Download {
        let game = self.world.game;
        let marks = if full {
            SyncMarks::new()
        } else {
            db.sync_marks(game, self.uid).unwrap()
        };
        let mut pulls = Vec::new();
        let (mut new_marks, mut empty, mut gaps) = (SyncMarks::new(), Vec::new(), Vec::new());
        for (number, pool) in game.pools().iter().enumerate() {
            let list = pool.wish_types[0];
            if fails == Some(number) {
                continue;
            }
            let of_list = |m: &&Made| self.world.list_of(m.wish) == list;
            let mut newest_first: Vec<&Made> = listed.iter().filter(of_list).collect();
            newest_first.reverse();
            let Some(newest) = newest_first.first() else {
                empty.push(list.to_owned());
                continue;
            };
            let mark: Option<i64> = marks.get(list).map(|id| id.parse().unwrap());
            for page in newest_first.chunks(20) {
                for m in page {
                    if unreadable == Some(m.id) {
                        gaps.push((list.to_owned(), m.at));
                    } else {
                        pulls.push(self.listed(m, 0));
                    }
                }
                if mark.is_some_and(|mark| page.iter().any(|m| m.id <= mark)) {
                    break;
                }
            }
            if !gaps.iter().any(|(wish, _)| wish == list) {
                new_marks.insert(list.into(), newest.id.to_string());
            }
        }
        let account = AccountPulls {
            game,
            uid: self.uid.into(),
            tz: self.zone,
            pulls,
        };
        Download {
            empty,
            gaps,
            read_at: at - i64::from(self.zone) * 3_600,
            ..Download::of(db, account, &new_marks)
        }
    }
}
