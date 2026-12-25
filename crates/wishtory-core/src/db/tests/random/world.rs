//! What really happened: accounts, items and pulls as the games make them. Every pull knows its true counters, so that
//! whatever the app says about them can be compared.

use crate::{
    analysis::Outcome,
    banners::BannerIndex,
    catalog::{BannerSet, Catalog, CatalogItem},
    clock,
    identity::fold,
    models::{Game, Kind, Pool, Pull, shared_wish_type},
    rules::RuleSet,
};
use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, LazyLock},
};

pub const DAY: i64 = 86_400;
/// The rate-up lists the results are read from end soon after this. Nothing here depends on the clock of the PC, so a
/// history is the same whenever it is played again.
pub static TODAY: LazyLock<i64> = LazyLock::new(|| clock::parse("2026-12-20 12:00:00").unwrap());

/// Small and repeatable: a failing history is found again by its number.
pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from((self.0 >> 32) % end as u64).unwrap()
    }

    /// The same as a number of seconds or days.
    pub fn upto(&mut self, end: i64) -> i64 {
        i64::try_from(self.below(usize::try_from(end).unwrap())).unwrap()
    }

    pub fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    pub fn pick<'a, T>(&mut self, from: &'a [T]) -> &'a T {
        &from[self.below(from.len())]
    }
}

pub struct Thing {
    pub id: String,
    /// What Paimon.moe calls it.
    pub key: String,
    pub rank: u8,
    pub kind: Kind,
    /// In English, and then in any other languages.
    pub names: Vec<String>,
    /// The catalog this version came with does not have it.
    pub new: bool,
}

impl Thing {
    pub fn name(&self, language: usize) -> &str {
        match language {
            0 => &self.names[0],
            other => &self.names[1 + other % (self.names.len() - 1)],
        }
    }
}

/// The items of one game that are pulled here. A few 3★ only, so that a ten-pull often has one of them several times.
pub struct World {
    pub game: Game,
    pub things: Vec<Thing>,
    /// The wish types, as often as they are used. The ones with a featured item only while a banner runs.
    wishes: &'static [&'static str],
    /// Positions in `things`, by rank and by where they come from.
    ordinary: [Vec<usize>; 2],
    lost: [Vec<usize>; 2],
    by_id: HashMap<String, usize>,
    by_name: HashMap<String, Vec<usize>>,
    banners: BannerSet,
}

static BUNDLED: LazyLock<Arc<Catalog>> = LazyLock::new(|| Arc::new(Catalog::bundled()));

/// The catalog this version came with.
pub fn bundled() -> Arc<Catalog> {
    BUNDLED.clone()
}

/// The next catalog, which knows the new items.
pub static LEARNED: LazyLock<Arc<Catalog>> = LazyLock::new(|| {
    let mut catalog = Catalog::bundled();
    for world in WORLDS.iter() {
        for thing in world.things.iter().filter(|t| t.new) {
            catalog.items.push(CatalogItem {
                game: world.game.as_str().into(),
                id: thing.id.clone(),
                name: thing.names[0].clone(),
                aliases: thing.names[1..].to_vec(),
                rarity: thing.rank,
                kind: thing.kind.as_str().into(),
                traits: BTreeMap::new(),
                paimon_key: (world.game == Game::Hk4e).then(|| thing.key.clone()),
            });
        }
    }
    Arc::new(catalog)
});

pub static WORLDS: LazyLock<[World; 3]> = LazyLock::new(|| {
    [
        World::new(
            Game::Hk4e,
            &["301", "301", "400", "302", "200", "500"],
            &["11301", "15304", "15301", "12302"],
            // The names of the last one are those of a 5★ in some languages.
            &["11401", "10000021", "14401", "10000039", "15435"],
        ),
        World::new(
            Game::Hkrpg,
            &["11", "11", "12", "1", "21"],
            &["20000", "20001", "20002"],
            &["1001", "1002", "21000", "21001"],
        ),
        World::new(
            Game::Nap,
            &["2", "2", "102", "3", "103", "1"],
            &["12001", "12002", "12003"],
            &["1011", "1061", "13001", "13002"],
        ),
    ]
});

/// A pull as it happened.
#[derive(Debug, Clone, Copy)]
pub struct Made {
    /// On the server's clock.
    pub at: i64,
    pub wish: &'static str,
    pub thing: usize,
    pub id: i64,
    /// For a 5★ of a pool with a featured item, whether it was another one.
    pub lost: Option<bool>,
}

/// The numbers the game gives to pulls. They begin with a moment up to an hour before the pull, in seconds of UTC, and
/// then count the pulls of a whole server. Those of Star Rail and Zenless all end in the last two digits of the UID; in
/// Genshin some do.
struct Numbers {
    game: Game,
    /// The last two digits of the UID.
    end: i64,
    /// Where in an hour a number begins.
    begins: i64,
    hour: i64,
    count: i64,
}

impl Numbers {
    fn new(random: &mut Random, game: Game, uid: &str) -> Self {
        Self {
            game,
            end: uid[uid.len() - 2..].parse().unwrap(),
            begins: if random.chance(25) { 360 } else { 0 },
            hour: 0,
            count: 0,
        }
    }

    /// Those of the pulls of one second.
    fn next(&mut self, random: &mut Random, utc: i64, count: usize) -> Vec<i64> {
        let hour = utc - (utc - self.begins).rem_euclid(3_600);
        if hour != self.hour {
            (self.hour, self.count) = (hour, 0);
        }
        self.count += 1_000 + random.upto(200_000);
        let ends_like_the_uid = self.game != Game::Hk4e || random.chance(10);
        (0..count)
            .map(|_| {
                self.count += 1 + random.upto(9);
                if ends_like_the_uid {
                    self.count = (self.count / 100 + 1) * 100 + self.end;
                }
                self.hour * 1_000_000_000 + self.count
            })
            .collect()
    }
}

/// The true counters of a pool, and what the pull was that they are given with.
#[derive(Debug, Clone, Copy, Default)]
pub struct Counter {
    /// Which pull it was since the last 5★ and since the last 4★.
    pub five_pity: u32,
    pub four_pity: u32,
    pub outcome: Option<Outcome>,
    /// The counters after it.
    pub five: u32,
    pub four: u32,
    pub guaranteed: bool,
}

impl Counter {
    fn next(self, rank: u8, lost: Option<bool>) -> Self {
        let (five, four) = (self.five + 1, self.four + 1);
        Self {
            five_pity: five,
            four_pity: four,
            outcome: lost.map(|lost| match (lost, self.guaranteed) {
                (true, _) => Outcome::Loss,
                (false, true) => Outcome::Guaranteed,
                (false, false) => Outcome::Win,
            }),
            five: if rank == 5 { 0 } else { five },
            four: if rank == 4 { 0 } else { four },
            guaranteed: lost.unwrap_or(self.guaranteed),
        }
    }
}

impl World {
    fn new(game: Game, wishes: &'static [&'static str], threes: &[&str], fours: &[&str]) -> Self {
        let translated: HashMap<&str, Vec<&str>> =
            include_str!("../../../identity/genshin_names.tsv")
                .lines()
                .map(|line| {
                    let mut cells = line.split('\t');
                    (cells.next().unwrap(), cells.collect())
                })
                .collect();
        let mut things: Vec<Thing> = Vec::new();
        for item in bundled().items.iter().filter(|i| i.game == game.as_str()) {
            let mut names = vec![item.name.clone()];
            if game == Game::Hk4e {
                let Some(others) = translated.get(item.id.as_str()) else {
                    continue;
                };
                names.extend(others.iter().map(ToString::to_string));
            } else {
                names.push(format!("{} の", item.name));
            }
            if item.paimon_key.is_none() && game == Game::Hk4e {
                continue; // not everything here could name it
            }
            things.push(Thing {
                id: item.id.clone(),
                key: item.paimon_key.clone().unwrap_or_default(),
                rank: item.rarity,
                kind: Kind::parse(&item.kind).unwrap(),
                names,
                new: false,
            });
        }
        for (id, rank, kind, name, others) in [
            (
                "10009998",
                5,
                Kind::Character,
                "Brand New Hero",
                ["新しい英雄", "新英雄"],
            ),
            (
                "10009999",
                4,
                Kind::Character,
                "Other New Hero",
                ["別の英雄", "另一英雄"],
            ),
            (
                "19999",
                4,
                Kind::Weapon,
                "Brand New Blade",
                ["新しい刃", "新刃"],
            ),
        ] {
            things.push(Thing {
                id: id.into(),
                key: name.to_lowercase().replace(' ', "_"),
                rank,
                kind,
                names: [name].into_iter().chain(others).map(Into::into).collect(),
                new: true,
            });
        }
        let by_id: HashMap<String, usize> = things
            .iter()
            .enumerate()
            .map(|(at, t)| (t.id.clone(), at))
            .collect();
        let of = |ids: &[&str]| -> Vec<usize> {
            ids.iter()
                .map(|id| *by_id.get(*id).unwrap_or_else(|| panic!("{id}")))
                .collect()
        };
        let rules = RuleSet::bundled();
        let standard = &rules.game(game).standard;
        let known = |ids: &[String]| -> Vec<usize> {
            ids.iter().filter_map(|id| by_id.get(id).copied()).collect()
        };
        let mut by_name: HashMap<String, Vec<usize>> = HashMap::new();
        for (at, thing) in things.iter().enumerate() {
            for name in &thing.names {
                by_name.entry(fold(name)).or_default().push(at);
            }
        }
        Self {
            game,
            wishes,
            ordinary: [of(threes), [of(fours), of(&["10009999", "19999"])].concat()],
            lost: [known(&standard.character.ids), known(&standard.weapon.ids)],
            by_id,
            by_name,
            things,
            banners: BannerSet::bundled(),
        }
    }

    /// The item a saved row stands for: by its id or key, else by its name in any language.
    pub fn thing_of(&self, row: &Pull) -> Option<usize> {
        let by_key = || {
            let key = |t: &Thing| !row.item_id.is_empty() && t.key == row.item_id;
            self.things.iter().position(key)
        };
        self.by_id
            .get(&row.item_id)
            .copied()
            .or_else(by_key)
            .or_else(|| {
                let found = self.by_name.get(&fold(&row.name))?;
                let right = found
                    .iter()
                    .find(|at| self.things[**at].rank == row.rank_type);
                right.or(found.first()).copied()
            })
    }

    /// The number of a pool: the wish type its server list has.
    pub fn list_of(&self, wish: &str) -> &'static str {
        self.game.pool_of(wish).unwrap().wish_types[0]
    }

    pub fn shared<'a>(&self, wish: &'a str) -> &'a str {
        shared_wish_type(self.game.as_str(), wish)
    }

    /// The pulls of an account from its first day on, oldest first: single ones and ten-pulls, with the guarantees of
    /// the games.
    pub fn history(&self, random: &mut Random, from: i64, uid: &str, beginner: bool) -> Vec<Made> {
        let zone = self.game.server_zone(uid);
        let mut numbers = Numbers::new(random, self.game, uid);
        let index = BannerIndex::new(&self.banners.banners, self.game, zone);
        let rules = RuleSet::bundled();
        let windows = &rules.game(self.game).featured_windows;
        let mut counters: HashMap<&'static str, Counter> = HashMap::new();
        let mut made: Vec<Made> = Vec::new();
        let mut at = from;
        let mut beginners = if beginner { 2 } else { 0 };
        while at < *TODAY {
            let is_beginner = beginners > 0;
            beginners -= i32::from(is_beginner);
            let wish = match (is_beginner, self.game) {
                (true, Game::Hk4e) => "100",
                (true, Game::Hkrpg) => "2",
                _ => *random.pick(self.wishes),
            };
            let pool = self.game.pool(wish).unwrap();
            let has_featured = !matches!(pool, Pool::Standard | Pool::Chronicled | Pool::Beginner);
            let of_banners: Vec<usize> = index
                .live(pool, Some(at))
                .iter()
                .flat_map(|banner| &banner.featured_5)
                .filter_map(|id| self.by_id.get(id).copied())
                .collect();
            let side = if has_featured {
                usize::from(pool.gives_weapons())
            } else {
                random.below(2)
            };
            // What had not joined the permanent items yet, or was on a banner itself, is no lost 5★.
            let (before, after) = (clock::format(at - 2 * DAY), clock::format(at + 2 * DAY));
            let is_out = |thing: &usize| {
                windows.iter().any(|w| {
                    w.id == self.things[*thing].id
                        && w.from[..] <= after[..10]
                        && w.to[..] >= before[..10]
                })
            };
            let lost: Vec<usize> = self.lost[side]
                .iter()
                .copied()
                .filter(|thing| !of_banners.contains(thing) && !is_out(thing))
                .collect();
            let featured: Vec<usize> = of_banners
                .into_iter()
                .filter(|thing| !self.lost[side].contains(thing))
                .collect();
            let is_open = !has_featured || !featured.is_empty();
            let count = match (is_open, is_beginner || random.chance(45)) {
                (false, _) => 0,
                (_, true) => 10,
                (_, false) => 1,
            };
            for id in numbers.next(random, at - i64::from(zone) * 3_600, count) {
                let counter = counters.entry(self.list_of(wish)).or_default();
                let mut is_lost = None;
                let thing = if counter.five >= 79 || (!is_beginner && random.chance(4)) {
                    if !has_featured {
                        if random.chance(20) {
                            self.by_id["10009998"]
                        } else {
                            *random.pick(&lost)
                        }
                    } else if counter.guaranteed || random.chance(50) {
                        is_lost = Some(false);
                        *random.pick(&featured)
                    } else {
                        is_lost = Some(true);
                        *random.pick(&lost)
                    }
                } else if counter.four >= 9 || random.chance(10) {
                    *random.pick(&self.ordinary[1])
                } else {
                    *random.pick(&self.ordinary[0])
                };
                *counter = counter.next(self.things[thing].rank, is_lost);
                made.push(Made {
                    at,
                    wish,
                    thing,
                    id,
                    lost: is_lost,
                });
            }
            at += match random.below(5) {
                0 => 1,
                1 => 600,
                2 => 3 * 3_600,
                _ => random.upto(24) * DAY + 3_600,
            };
        }
        made
    }

    /// What the counters of its pool were at each pull.
    pub fn counted(&self, made: &[Made]) -> Vec<Counter> {
        let mut counters: HashMap<&'static str, Counter> = HashMap::new();
        made.iter()
            .map(|m| {
                let counter = counters.entry(self.list_of(m.wish)).or_default();
                *counter = counter.next(self.things[m.thing].rank, m.lost);
                *counter
            })
            .collect()
    }
}
