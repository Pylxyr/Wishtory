//! Random histories, sent through every source in random order: an older version's file and its exports, Paimon.moe,
//! files of other tools, the game itself, and items the catalog learns only later. Whatever the order, each pull is
//! there once, in its place, with its rarity, and no stretch counts as complete in which one is missing.

use super::*;
use crate::{catalog::CatalogItem, models::shared_wish_type, uigf};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::LazyLock,
};

const UID: &str = "800000009";
const ZONE: i32 = 8;
const DAY: i64 = 86_400;

/// Small and repeatable: a failing history is found again by its number.
struct Random(u64);

impl Random {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from((self.0 >> 32) % end as u64).unwrap()
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    fn pick<'a, T>(&mut self, from: &'a [T]) -> &'a T {
        &from[self.below(from.len())]
    }
}

struct Thing {
    id: &'static str,
    key: &'static str,
    rank: u8,
    kind: &'static str,
    /// In English, Japanese and Chinese.
    names: [&'static str; 3],
    /// The catalog this version came with does not have it.
    new: bool,
}

const fn thing(
    id: &'static str,
    key: &'static str,
    rank: u8,
    names: [&'static str; 3],
    new: bool,
) -> Thing {
    Thing {
        id,
        key,
        rank,
        kind: if id.len() > 5 { "Character" } else { "Weapon" },
        names,
        new,
    }
}

const THINGS: [Thing; 9] = [
    thing(
        "11301",
        "cool_steel",
        3,
        ["Cool Steel", "冷刃", "冷刃"],
        false,
    ),
    thing(
        "15304",
        "slingshot",
        3,
        ["Slingshot", "弾弓", "弹弓"],
        false,
    ),
    thing(
        "15301",
        "raven_bow",
        3,
        ["Raven Bow", "鴉羽の弓", "鸦羽弓"],
        false,
    ),
    thing(
        "11401",
        "favonius_sword",
        4,
        ["Favonius Sword", "西風剣", "西风剑"],
        false,
    ),
    thing("10000003", "jean", 5, ["Jean", "ジン", "琴"], false),
    thing(
        "10000016",
        "diluc",
        5,
        ["Diluc", "ディルック", "迪卢克"],
        false,
    ),
    thing(
        "10009998",
        "brand_new_hero",
        5,
        ["Brand New Hero", "新しい英雄", "新英雄"],
        true,
    ),
    thing(
        "10009999",
        "other_new_hero",
        4,
        ["Other New Hero", "別の英雄", "另一英雄"],
        true,
    ),
    thing(
        "11999",
        "brand_new_blade",
        4,
        ["Brand New Blade", "新しい刃", "新刃"],
        true,
    ),
];

/// A pull as it happened.
#[derive(Clone, Copy)]
struct Made {
    /// On the server's clock.
    at: i64,
    wish: &'static str,
    thing: usize,
    id: i64,
}

impl Made {
    fn thing(&self) -> &'static Thing {
        &THINGS[self.thing]
    }

    fn pool(&self) -> &'static str {
        if self.wish == "400" { "301" } else { self.wish }
    }

    fn pull(&self, language: usize) -> Pull {
        let thing = self.thing();
        Pull {
            id: self.id.to_string(),
            game: "hk4e".into(),
            uid: UID.into(),
            gacha_type: self.wish.into(),
            gacha_id: String::new(),
            item_id: String::new(),
            name: thing.names[language].into(),
            item_type: thing.kind.into(),
            rank_type: thing.rank,
            time: clock::format(self.at),
            lang: ["en-us", "ja-jp", "zh-cn"][language].into(),
            count: 1,
        }
    }
}

/// Fifteen months of pulls up to now, oldest first: single ones and ten-pulls, often with one weapon several times.
fn history(random: &mut Random, now: i64) -> Vec<Made> {
    let mut made = Vec::new();
    let mut at = now - 450 * DAY + i64::try_from(random.below(1_000_000)).unwrap();
    let mut number = 0;
    while at < now {
        let wish = *random.pick(&["301", "301", "400", "302", "200"]);
        for _ in 0..if random.chance(40) { 10 } else { 1 } {
            number += 1 + i64::try_from(random.below(9)).unwrap();
            let thing = match random.below(100) {
                0..70 => random.below(3),
                70..85 => 3,
                85..90 => 4 + random.below(2),
                _ => 6 + random.below(3),
            };
            // The game's numbers begin with a moment up to an hour before the pull, in seconds of UTC.
            let utc = at - i64::from(ZONE) * 3_600;
            made.push(Made {
                at,
                wish,
                thing,
                id: (utc - utc.rem_euclid(3_600)) * 1_000_000_000 + number,
            });
        }
        at += match random.below(4) {
            0 => 1,
            1 => 600,
            _ => i64::try_from(random.below(20)).unwrap() * DAY + 3_600,
        };
    }
    made
}

/// The pulls between two moments. Every pull of a second is in it or none.
fn part(made: &[Made], from: i64, to: i64) -> Vec<Made> {
    let is_in = |m: &&Made| (from..=to).contains(&m.at);
    made.iter().filter(is_in).copied().collect()
}

static BUNDLED: LazyLock<Arc<Catalog>> = LazyLock::new(|| Arc::new(Catalog::bundled()));

/// The next catalog, which knows the new items.
static LEARNED: LazyLock<Arc<Catalog>> = LazyLock::new(|| {
    let mut catalog = Catalog::bundled();
    for thing in THINGS.iter().filter(|t| t.new) {
        catalog.items.push(CatalogItem {
            game: "hk4e".into(),
            id: thing.id.into(),
            name: thing.names[0].into(),
            aliases: thing.names[1..].iter().map(|n| (*n).into()).collect(),
            rarity: thing.rank,
            kind: thing.kind.to_lowercase(),
            traits: BTreeMap::new(),
            paimon_key: Some(thing.key.into()),
        });
    }
    Arc::new(catalog)
});

/// A Paimon.moe backup, with the counters it shows.
fn paimon(made: &[Made]) -> String {
    let mut root = json!({"wish-uid": UID});
    for (collection, pool) in [
        ("standard", "200"),
        ("character-event", "301"),
        ("weapon-event", "302"),
    ] {
        let (mut fives, mut fours) = (0, 0);
        let rows: Vec<Value> = made
            .iter()
            .filter(|m| m.pool() == pool)
            .map(|m| {
                (fives, fours) = (fives + 1, fours + 1);
                let pity = match m.thing().rank {
                    5 => std::mem::take(&mut fives),
                    4 => std::mem::take(&mut fours),
                    _ => 1,
                };
                json!({"type": m.thing().kind.to_lowercase(), "code": m.wish, "id": m.thing().key,
                       "time": clock::format(m.at), "pity": pity})
            })
            .collect();
        root[format!("wish-counter-{collection}")] = json!({"pulls": rows});
    }
    root.to_string()
}

/// What an older version saved of a Paimon.moe file: with ids of its own, and without the items it did not know,
/// which it did not even count. The first versions counted through a whole wish, later ones through a second.
fn as_older_versions_read_paimon(made: &[Made], first_versions: bool) -> Vec<Pull> {
    let mut places: HashMap<(&str, i64), usize> = HashMap::new();
    let known = made.iter().filter(|m| !m.thing().new);
    known
        .map(|m| {
            let mut pull = m.pull(0);
            let second = if first_versions { 0 } else { m.at };
            let place = places.entry((m.pool(), second)).or_default();
            pull.id = if first_versions {
                format!("pmoe-{}-{place}", m.pool())
            } else {
                pull_id::own(Game::Hk4e, UID, m.wish, &pull.time, *place)
            };
            *place += 1;
            pull
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ids {
    Real,
    /// From 1 in every wish.
    Counted,
    Missing,
}

/// A file of another tool, with Chinese names and item ids.
fn of_another_tool(made: &[Made], ids: Ids, newest_first: bool) -> String {
    let mut counters: HashMap<&str, usize> = HashMap::new();
    let mut rows: Vec<Value> = made
        .iter()
        .map(|m| {
            let counter = counters.entry(m.pool()).or_default();
            *counter += 1;
            json!({
                "id": match ids {
                    Ids::Real => m.id.to_string(),
                    Ids::Counted => counter.to_string(),
                    Ids::Missing => String::new(),
                },
                "gacha_type": m.wish, "uigf_gacha_type": m.pool(), "item_id": m.thing().id,
                "name": m.thing().names[2], "item_type": m.thing().kind, "rank_type": m.thing().rank.to_string(),
                "time": clock::format(m.at), "count": "1"
            })
        })
        .collect();
    if newest_first {
        rows.reverse();
    }
    json!({
        "info": {"export_timestamp": 1, "export_app": "another", "export_app_version": "1", "version": "v4.0"},
        "hk4e": [{"uid": UID, "timezone": ZONE, "lang": "zh-cn", "list": rows}]
    })
    .to_string()
}

/// What version 0.8.1 wrote for the rows it had: every one of them, in its order.
fn older_export(rows: &[Pull]) -> String {
    let list: Vec<Value> = rows
        .iter()
        .map(|p| {
            json!({
                "id": p.id, "gacha_type": p.gacha_type, "uigf_gacha_type": if p.gacha_type == "400" { "301" } else { &p.gacha_type },
                "item_id": p.item_id, "name": p.name, "item_type": p.item_type, "rank_type": p.rank_type.to_string(),
                "time": p.time, "lang": p.lang, "count": "1", "gacha_id": ""
            })
        })
        .collect();
    json!({
        "info": {"export_timestamp": 1, "export_app": "Wishtory", "export_app_version": "0.8.1", "version": "v4.2"},
        "hk4e": [{"uid": UID, "timezone": ZONE, "lang": "ja-jp", "list": list}]
    })
    .to_string()
}

/// A refresh at `now`, as `fetch.rs` does one: back to the mark, or as far as the server goes.
fn refresh(db: &Db, made: &[Made], now: i64, keeps: i64) {
    let marks = db.sync_marks(Game::Hk4e, UID).unwrap();
    let listed = part(made, now - keeps, now);
    let mut pulls = Vec::new();
    let (mut new_marks, mut empty) = (SyncMarks::new(), Vec::new());
    for pool in ["301", "302", "200", "500", "100"] {
        let mut newest_first: Vec<&Made> = listed.iter().filter(|m| m.pool() == pool).collect();
        newest_first.sort_by_key(|m| std::cmp::Reverse(m.id));
        let Some(newest) = newest_first.first() else {
            empty.push(pool.to_owned());
            continue;
        };
        new_marks.insert(pool.into(), newest.id.to_string());
        let mark: Option<i64> = marks.get(pool).map(|id| id.parse().unwrap());
        for page in newest_first.chunks(20) {
            pulls.extend(page.iter().map(|m| m.pull(0)));
            if mark.is_some_and(|mark| page.iter().any(|m| m.id <= mark)) {
                break;
            }
        }
    }
    if pulls.is_empty() {
        return; // the app says that there is nothing
    }
    let account = AccountPulls {
        game: Game::Hk4e,
        uid: UID.into(),
        tz: ZONE,
        pulls,
    };
    let download = Download {
        empty,
        read_at: now - i64::from(ZONE) * 3_600,
        ..Download::of(db, account, &new_marks)
    };
    db.save_download(&download).unwrap();
}

type Row = (String, String, String, u8);

fn saved_rows(db: &Db) -> Vec<Row> {
    let pulls = db.pulls_for("hk4e", UID).unwrap();
    let row = |p: Pull| {
        let wish = shared_wish_type("hk4e", &p.gacha_type).to_owned();
        (p.time, wish, p.item_id, p.rank_type)
    };
    pulls.into_iter().map(row).collect()
}

fn expected_rows<'a>(made: impl Iterator<Item = &'a Made>) -> Vec<Row> {
    let row = |m: &Made| {
        let thing = m.thing();
        (
            clock::format(m.at),
            m.pool().to_owned(),
            thing.id.to_owned(),
            thing.rank,
        )
    };
    made.map(row).collect()
}

/// One history, sent through a random selection of everything. Returns what was done, for the message of a failure.
fn play(seed: u64, folder: &Folder) -> Result<(), String> {
    let mut random = Random::new(seed);
    let now = clock::utc_now() + i64::from(ZONE) * 3_600;
    let made = history(&mut random, now);
    let mut log = vec![format!("{} pulls", made.len())];
    // Which pulls any source has had; the ones an older version left out have to come from another source.
    let mut seen: BTreeSet<i64> = BTreeSet::new();
    let moment = |random: &mut Random| now - i64::try_from(random.below(480)).unwrap() * DAY;
    let stretch = |random: &mut Random| {
        let (a, b) = (moment(random), moment(random));
        part(
            &made,
            a.min(b),
            if random.chance(50) { now } else { a.max(b) },
        )
    };

    // The history of an older version: from Paimon.moe, and again from a game in Japanese.
    let (first, second) = (stretch(&mut random), stretch(&mut random));
    let mut older = as_older_versions_read_paimon(&first, random.chance(30));
    older.extend(second.iter().map(|m| m.pull(1)));
    older.sort_by(|a, b| {
        let key = |p: &Pull| (p.time.clone(), pull_id::place(&p.id));
        key(a)
            .cmp(&key(b))
            .then_with(|| pull_id::order(&a.id).cmp(&pull_id::order(&b.id)))
    });
    let older_has: Vec<i64> = {
        let known = first.iter().filter(|m| !m.thing().new);
        known.chain(&second).map(|m| m.id).collect()
    };
    let upgraded = random.chance(50) && !older.is_empty();
    if upgraded {
        log.push(format!("upgrade of {} rows", older.len()));
        old_file(folder, 5, &older);
        Connection::open(folder.file())
            .unwrap()
            .execute("UPDATE accounts SET timezone = 8", [])
            .unwrap();
        seen.extend(&older_has);
    }
    let mut catalog = BUNDLED.clone();
    let open = |catalog: &Arc<Catalog>| Db::open_with(&folder.file(), catalog.clone()).unwrap();
    let mut db = open(&catalog);
    // Where an older version left pulls out, nothing says so.
    let mut has_left_out = upgraded;
    let mut last_refresh = now - 440 * DAY;
    // How far back the server goes. A pull it once forgot never comes back.
    let keeps = i64::try_from(185 + random.below(200)).unwrap() * DAY;

    for _ in 0..3 + random.below(6) {
        match random.below(8) {
            0 if !older.is_empty() => {
                log.push("export of the older version".into());
                uigf::import(&db, &older_export(&older)).unwrap();
                seen.extend(&older_has);
                has_left_out = true;
            }
            1 => {
                let made = stretch(&mut random);
                log.push(format!("Paimon.moe, {} pulls", made.len()));
                uigf::import(&db, &paimon(&made)).unwrap();
                seen.extend(made.iter().map(|m| m.id));
            }
            2 | 3 => {
                let made = stretch(&mut random);
                let ids = *random.pick(&[Ids::Real, Ids::Counted, Ids::Missing]);
                log.push(format!("another tool, {} pulls, ids {ids:?}", made.len()));
                if !made.is_empty() {
                    uigf::import(&db, &of_another_tool(&made, ids, random.chance(50))).unwrap();
                }
                seen.extend(made.iter().map(|m| m.id));
            }
            4 | 5 => {
                let days = i64::try_from(random.below(300)).unwrap();
                last_refresh = (last_refresh + days * DAY).min(now);
                log.push(format!("refresh {} days ago", (now - last_refresh) / DAY));
                refresh(&db, &made, last_refresh, keeps);
                let listed = part(&made, last_refresh - keeps, last_refresh);
                seen.extend(listed.iter().map(|m| m.id));
            }
            6 => {
                log.push("catalog update".into());
                catalog = LEARNED.clone();
                db.use_catalog(catalog.clone()).unwrap();
            }
            _ => {
                log.push("restart".into());
                drop(db);
                db = open(&catalog);
            }
        }
    }
    db.use_catalog(LEARNED.clone()).unwrap();
    let fail = |what: &str, rows: &[Row], expected: &[Row]| {
        let at = rows.iter().zip(expected).position(|(a, b)| a != b);
        let at = at.unwrap_or(rows.len().min(expected.len()));
        let around = |rows: &[Row]| {
            let near = rows.iter().skip(at.saturating_sub(3)).take(14);
            near.map(|r| format!("  {r:?}"))
                .collect::<Vec<_>>()
                .join("\n")
        };
        Err(format!(
            "history {seed}: {what}\n{}\nsaved {}:\n{}\nmade {}:\n{}",
            log.join("; "),
            rows.len(),
            around(rows),
            expected.len(),
            around(expected)
        ))
    };
    let expected = expected_rows(made.iter().filter(|m| seen.contains(&m.id)));
    let rows = saved_rows(&db);
    let sorted = |rows: &[Row]| {
        let mut rows = rows.to_vec();
        rows.sort();
        rows
    };
    if sorted(&rows) != sorted(&expected) {
        return fail("not every pull once", &sorted(&rows), &sorted(&expected));
    }

    // Nothing is said to be complete where a pull is missing.
    if !has_left_out {
        for stretch in db.coverage(Game::Hk4e, UID).unwrap() {
            let missing = made.iter().find(|m| {
                m.pool() == stretch.wish_type
                    && (stretch.from..=stretch.to).contains(&m.at)
                    && !seen.contains(&m.id)
            });
            if let Some(missing) = missing {
                return Err(format!(
                    "history {seed}: {} is missing in {} from {} to {}\n{}",
                    clock::format(missing.at),
                    stretch.wish_type,
                    clock::format(stretch.from),
                    clock::format(stretch.to),
                    log.join("; ")
                ));
            }
        }
    }

    // One complete file puts every second in order, and after it nothing is new for anyone.
    uigf::import(&db, &of_another_tool(&made, Ids::Real, false)).unwrap();
    let all = expected_rows(made.iter());
    let rows = saved_rows(&db);
    if rows != all {
        return fail("not in order after a complete file", &rows, &all);
    }
    let sources = [
        older_export(&older),
        paimon(&first),
        of_another_tool(&second, Ids::Counted, true),
        of_another_tool(&second, Ids::Missing, false),
        uigf::export(&db, uigf::ExportFormat::Uigf4, None, None)
            .unwrap()
            .0,
    ];
    for source in &sources {
        // A file without a pull is refused, which is fine here.
        let _ = uigf::import(&db, source);
    }
    refresh(&db, &made, now, keeps);
    let rows = saved_rows(&db);
    if rows != all {
        return fail("something was new the second time", &rows, &all);
    }
    // Our own file is the same history on another PC.
    let other = Folder::new(&format!("random-{seed}-other"));
    let there = Db::open_with(&other.file(), LEARNED.clone()).unwrap();
    let (ours, _) = uigf::export(&db, uigf::ExportFormat::Uigf4, None, None).unwrap();
    uigf::import(&there, &ours).unwrap();
    let as_text = |db: &Db| format!("{:?}", db.pulls_for("hk4e", UID).unwrap());
    if as_text(&db) != as_text(&there) {
        return Err(format!(
            "history {seed}: another PC reads our file differently"
        ));
    }
    Ok(())
}

#[test]
fn whatever_the_order_every_pull_is_saved_once_and_in_its_place() {
    // `WISHTORY_HISTORIES=1000 cargo test whatever_the_order` plays more of them.
    let count = std::env::var("WISHTORY_HISTORIES").map_or(12, |n| n.parse().unwrap());
    let failures: Vec<String> = (1..=count)
        .filter_map(|seed| {
            let folder = Folder::new(&format!("random-{seed}"));
            play(seed, &folder).err()
        })
        .collect();
    assert!(
        failures.is_empty(),
        "{} of {count} failed. The first:\n{}",
        failures.len(),
        failures
            .iter()
            .take(3)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n\n")
    );
}
