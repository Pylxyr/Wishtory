//! Made-up histories through the real 0.8.1 and then the version under review. What is true is only what happened.
use crate::Folder;
use crate::small::real;
use new::catalog::{Catalog, CatalogItem};
use new::db::Db;
use new::models::{Game, Pull};
use new::uigf;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

struct R(u64);
impl R {
    fn b(&mut self, n: u64) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 32) % n }
    fn p(&mut self, n: u64) -> bool { self.b(100) < n }
}
#[derive(Clone)]
struct Item { id: String, key: String, names: Vec<String>, rank: u8, character: bool, new: bool }
#[derive(Clone, Debug)]
struct Made { time: String, wish: &'static str, item: usize, id: String }
#[derive(Clone, Debug)]
enum Source { Game { lang: usize }, Paimon, Tool { ids: u8, lang: usize, zone: i32, item_ids: bool } }
#[derive(Clone, Debug)]
struct Step { from: usize, to: usize, source: Source }

fn items() -> Vec<Item> {
    let mut out = vec![];
    let catalog = Catalog::bundled();
    let tsv = include_str!("../../../../crates/wishtory-core/src/identity/genshin_names.tsv");
    let names: HashMap<&str, Vec<&str>> = tsv.lines().map(|l| { let mut c = l.split('\t'); (c.next().unwrap(), c.collect()) }).collect();
    for id in ["11301", "15304", "15301", "12302", "11401", "14401", "10000021", "10000003", "10000016"] {
        let i = catalog.items.iter().find(|i| i.game == "hk4e" && i.id == id).unwrap();
        let mut n = vec![i.name.clone()];
        n.extend(names[id].iter().map(ToString::to_string));
        out.push(Item { id: id.into(), key: i.paimon_key.clone().unwrap(), names: n, rank: i.rarity, character: i.kind == "character", new: false });
    }
    out.push(Item { id: "10009998".into(), key: "brand_new_hero".into(), names: vec!["Brand New Hero".into(), "新しい英雄".into(), "新英雄".into()], rank: 5, character: true, new: true });
    out
}
fn name(i: &Item, lang: usize) -> &str { if lang == 0 { &i.names[0] } else { &i.names[1 + lang % (i.names.len() - 1)] } }
fn shared(w: &str) -> &str { if w == "400" { "301" } else { w } }

struct Case { uid: &'static str, zone: i32, made: Vec<Made>, steps: Vec<Step> }
fn case(seed: u64, items: &[Item]) -> Case {
    let mut r = R(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let (uid, zone) = [("800000009", 8), ("800000009", 8), ("600000009", -5), ("700000068", 1)][r.b(4) as usize];
    let mut at = new::clock::parse("2024-01-05 03:04:05").unwrap();
    let mut made: Vec<Made> = vec![]; // whole seconds
    let mut n = 0;
    for _ in 0..1 + r.b(6) {
        let wish = ["301", "400", "302", "200"][r.b(4) as usize];
        for _ in 0..if r.p(60) { 10 } else { 1 } {
            let item = match r.b(100) { 0..70 => r.b(4), 70..88 => 4 + r.b(3), 88..95 => 7 + r.b(2), _ => 9 } as usize;
            n += 1 + r.b(4);
            let time = new::clock::format(at);
            made.push(Made { id: real(&time, uid, i64::from(zone), n), time, wish, item });
        }
        at += 600 + r.b(20) as i64 * 86_400;
    }
    let _ = items;
    let mut steps = vec![];
    for _ in 0..1 + r.b(4) {
        let source = match r.b(3) { 0 => Source::Game { lang: if r.p(60) { 0 } else { r.b(12) as usize } }, 1 => Source::Paimon,
            _ => Source::Tool { ids: r.b(3) as u8, lang: if r.p(60) { 0 } else { r.b(12) as usize }, zone: if r.p(75) { zone } else { 8 }, item_ids: r.p(40) } };
        // Whole seconds only.
        let mut cuts: Vec<usize> = (0..=made.len()).filter(|c| *c == 0 || *c == made.len() || made[*c].time != made[c - 1].time).collect();
        let whole = r.p(60);
        let a = cuts.remove(r.b(cuts.len() as u64 - if whole { cuts.len() as u64 - 1 } else { 1 }) as usize);
        let later: Vec<usize> = cuts.into_iter().filter(|c| *c > a).collect();
        let b = if later.is_empty() { made.len() } else { { let last = r.p(50); later[if last { later.len() - 1 } else { r.b(later.len() as u64) as usize }] } };
        steps.push(Step { from: a.min(b), to: a.max(b), source });
    }
    Case { uid, zone, made, steps }
}
fn as_pull(c: &Case, items: &[Item], m: &Made, lang: usize) -> Pull {
    let i = &items[m.item];
    Pull { id: m.id.clone(), game: "hk4e".into(), uid: c.uid.into(), gacha_type: m.wish.into(), gacha_id: String::new(), item_id: String::new(), name: name(i, lang).into(),
           item_type: if i.character { "Character" } else { "Weapon" }.into(), rank_type: i.rank, time: m.time.clone(), lang: if lang == 0 { "en-us" } else { "ja-jp" }.into(), count: 1 }
}
fn file(c: &Case, items: &[Item], s: &Step) -> Option<String> {
    let made = &c.made[s.from..s.to];
    match &s.source {
        Source::Game { .. } => None,
        Source::Paimon => {
            let mut root = json!({"wish-uid": c.uid});
            for (coll, w) in [("standard", "200"), ("character-event", "301"), ("weapon-event", "302")] {
                let (mut five, mut four) = (0, 0);
                let rows: Vec<Value> = made.iter().filter(|m| shared(m.wish) == w).map(|m| {
                    let i = &items[m.item]; five += 1; four += 1;
                    let pity = match i.rank { 5 => std::mem::take(&mut five), 4 => std::mem::take(&mut four), _ => 1 };
                    json!({"type": if i.character { "character" } else { "weapon" }, "code": m.wish, "id": i.key, "time": m.time, "pity": pity})
                }).collect();
                if !rows.is_empty() { root[format!("wish-counter-{coll}")] = json!({"pulls": rows}); }
            }
            Some(root.to_string())
        }
        Source::Tool { ids, lang, zone, item_ids } => {
            let mut counts: HashMap<&str, usize> = HashMap::new();
            let rows: Vec<Value> = made.iter().map(|m| {
                let i = &items[m.item];
                let n = counts.entry(shared(m.wish)).or_default(); *n += 1;
                let id = match ids { 0 => m.id.clone(), 1 => n.to_string(), _ => ((m.id.parse::<u64>().unwrap() as f64) as u64).to_string() };
                let mut row = json!({"id": id, "gacha_type": m.wish, "uigf_gacha_type": shared(m.wish), "name": name(i, *lang), "item_type": if i.character { "Character" } else { "Weapon" },
                    "rank_type": i.rank.to_string(), "time": m.time, "count": "1"});
                if *item_ids { row["item_id"] = i.id.clone().into(); }
                row
            }).collect();
            Some(json!({"info": {"export_timestamp": 1, "export_app": "another", "export_app_version": "1", "version": "v4.0"}, "hk4e": [{"uid": c.uid, "timezone": zone, "lang": if *lang == 0 { "en-us" } else { "zh-cn" }, "list": rows}]}).to_string())
        }
    }
}
static MARKS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static MARKED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
type Counts = BTreeMap<(String, String, usize), usize>;
fn which(items: &[Item], id: &str, name: &str, rank: u8) -> Option<usize> {
    let f = new::identity::fold(name);
    items.iter().position(|i| !id.is_empty() && (i.id == id || i.key == id)).or_else(|| items.iter().position(|i| i.rank == rank && i.names.iter().any(|n| new::identity::fold(n) == f)))
        .or_else(|| items.iter().position(|i| i.names.iter().any(|n| new::identity::fold(n) == f)))
}
fn counts<'a>(items: &[Item], rows: impl Iterator<Item = (&'a str, &'a str, &'a str, &'a str, u8)>) -> Counts {
    let mut c = Counts::new();
    for (time, wish, id, name, rank) in rows { *c.entry((time.into(), shared(wish).into(), which(items, id, name, rank).unwrap_or(99))).or_default() += 1; }
    c
}
fn learned(items: &[Item]) -> Arc<Catalog> {
    let mut c = Catalog::bundled();
    for i in items.iter().filter(|i| i.new) {
        c.items.push(CatalogItem { game: "hk4e".into(), id: i.id.clone(), name: i.names[0].clone(), aliases: i.names[1..].to_vec(), rarity: i.rank, kind: "character".into(), traits: BTreeMap::new(), paimon_key: Some(i.key.clone()) });
    }
    Arc::new(c)
}

fn play(c: &Case, items: &[Item], learned: &Arc<Catalog>, tag: u64) -> Vec<(&'static str, String)> {
    let mut bad = vec![];
    let f = Folder::new(&format!("w{tag}"));
    let old_catalog = old::catalog::Catalog::bundled();
    let (old_rows, old_file, old_zone);
    {
        let db = old::db::Db::open(&f.file()).unwrap();
        for s in &c.steps {
            if let Source::Game { lang } = s.source {
                let pulls: Vec<old::models::Pull> = c.made[s.from..s.to].iter().map(|m| serde_json::from_value(serde_json::to_value(as_pull(c, items, m, lang)).unwrap()).unwrap()).collect();
                db.merge("hk4e", c.uid, c.zone, &pulls).unwrap();
            } else { old::uigf::import_with_catalog(&db, &file(c, items, s).unwrap(), &old_catalog).ok(); }
        }
        old_rows = db.pulls_for("hk4e", c.uid).unwrap();
        old_zone = db.list_accounts().unwrap().first().map(|a| a.timezone);
        old_file = old::uigf::export_with_catalog(&db, old::uigf::ExportFormat::Uigf4, None, None, &old_catalog).ok();
    }
    // What is true: every pull a source had, once.
    let mut given = vec![false; c.made.len()];
    for s in &c.steps { for g in &mut given[s.from..s.to] { *g = true; } }
    let made: Vec<&Made> = c.made.iter().zip(&given).filter(|(_, g)| **g).map(|(m, _)| m).collect();
    let truth = { let mut t = Counts::new(); for m in &made { *t.entry((m.time.clone(), shared(m.wish).into(), m.item)).or_default() += 1; } t };
    let before = counts(items, old_rows.iter().map(|p| (&p.time[..], &p.gacha_type[..], if p.id.len() == 19 { &p.item_id[..] } else { "" }, &p.name[..], p.rank_type)));
    let now = |db: &Db| db.pulls_for("hk4e", c.uid).unwrap();
    let count_new = |rows: &[Pull]| counts(items, rows.iter().map(|p| (&p.time[..], &p.gacha_type[..], &p.item_id[..], &p.name[..], p.rank_type)));
    let dump = |rows: &[Pull]| rows.iter().map(|p| format!("      {} {} {} {}", p.time, p.id, p.gacha_type, p.name)).collect::<Vec<_>>().join("\n");
    let old_dump = old_rows.iter().map(|p| format!("      {} {} {} {}", p.time, p.id, p.gacha_type, p.name)).collect::<Vec<_>>().join("\n");
    let lost = |after: &Counts| truth.iter().find(|(k, t)| { let had = before.get(*k).copied().unwrap_or(0); after.get(*k).copied().unwrap_or(0) < had.min(**t) }).map(|(k, _)| k.clone());
    let twice = |after: &Counts| after.iter().find(|(k, n)| **n > truth.get(*k).copied().unwrap_or(0)).map(|(k, _)| k.clone());

    let db = Db::open(&f.file()).unwrap();
    let after = now(&db);
    if let Ok(Some(saved)) = db.load(new::models::Game::Hk4e, c.uid) {
        let marks = saved.pulls.iter().filter(|p| p.maybe_twice).count();
        MARKS.fetch_add(marks, std::sync::atomic::Ordering::Relaxed);
        MARKED.fetch_add(usize::from(marks > 0), std::sync::atomic::Ordering::Relaxed);
    }
    if let Some(k) = lost(&count_new(&after)) { bad.push(("the upgrade loses a pull", format!("{k:?}\n    0.8.1 had\n{old_dump}\n    after the upgrade\n{}", dump(&after)))); }
    if let Some(text) = old_file {
        let g = Folder::new(&format!("x{tag}"));
        let there = Db::open(&g.file()).unwrap();
        if uigf::import(&there, banners(), &text).is_ok() && old_zone == Some(c.zone) {
            let rows = now(&there);
            if let Some(k) = lost(&count_new(&rows)) { bad.push(("a file of 0.8.1 loses a pull", format!("{k:?}\n    0.8.1 had\n{old_dump}\n    on a new PC\n{}", dump(&rows)))); }
        }
    }
    // Every file once more, and the game's list if there was one; then the catalog learns the new item.
    let show = std::env::var("LAB_SHOW").is_ok();
    if show { println!("made\n{}", made.iter().map(|m| format!("      {} {} {} {}", m.time, m.id, m.wish, items[m.item].names[0])).collect::<Vec<_>>().join("\n")); println!("0.8.1\n{old_dump}\nupgraded\n{}", dump(&after)); }
    let mut said = false;
    for s in &c.steps { if let Some(text) = file(c, items, s) { let done = uigf::import(&db, banners(), &text);
        said |= done.as_ref().is_ok_and(|d| d.warnings.iter().any(|w| w.contains("nothing in the file shows which of the two is right"))); if show { println!("{:?} {}..{}: {done:?}\n{}", s.source, s.from, s.to, dump(&now(&db))); } } }
    if show { std::fs::copy(f.file(), "show.db").unwrap(); let _ = std::fs::copy(format!("{}-wal", f.file().display()), "show.db-wal"); }
    db.use_catalog(learned.clone()).unwrap();
    let end = now(&db);
    let clock = db.timezone_of(Game::Hk4e, c.uid).unwrap();
    let ends = count_new(&end);
    let marked: std::collections::HashSet<String> = db.load(new::models::Game::Hk4e, c.uid).unwrap().map(|saved| saved.pulls.into_iter().filter(|p| p.maybe_twice).map(|p| p.id).collect()).unwrap_or_default();
    let certain: Vec<Pull> = end.iter().filter(|p| !marked.contains(&p.id)).cloned().collect();
    let certain = count_new(&certain);
    let shown = || format!("clock saved by 0.8.1 {old_zone:?}, now {clock:?}, right {}\n    0.8.1 had\n{old_dump}\n    in the end\n{}", c.zone, dump(&end));
    if truth.iter().any(|(k, t)| ends.get(k).copied().unwrap_or(0) < *t) && old_zone == Some(c.zone) { bad.push(("every file again does not bring all back", shown())); }
    if !marked.is_empty() {
        let less = truth.iter().any(|(k, t)| certain.get(k).copied().unwrap_or(0) < *t);
        bad.push((if less { "a pull has only a mark, though every file was read again" } else { "a copy has a mark, though every file was read again" }, shown()));
    }
    if let Some(k) = twice(&certain) {
        let was = before.get(&k).copied().unwrap_or(0) > truth.get(&k).copied().unwrap_or(0);
        let float = c.steps.iter().any(|s| matches!(s.source, Source::Tool { ids: 2, .. }));
        if said { SAID.fetch_add(1, std::sync::atomic::Ordering::Relaxed); }
        if !said { bad.push((match (old_zone == Some(c.zone), was, float) {
            (false, ..) => "the clock of 0.8.1 was wrong: a pull at another time",
            (_, true, true) => "0.8.1 had a pull twice (rounded ids), and it stays so",
            (_, true, false) => "0.8.1 had a pull twice (no rounded ids), and it stays so",
            (_, false, true) => "NEW: a pull is there twice (rounded ids)",
            (_, false, false) => "NEW: a pull is there twice (no rounded ids)",
        }, format!("{k:?} {}", shown()))); }
    }
    if ends == truth {
        let got: Vec<usize> = end.iter().map(|p| which(items, &p.item_id, &p.name, p.rank_type).unwrap()).collect();
        let want: Vec<usize> = made.iter().map(|m| m.item).collect();
        if got != want {
            // Somebody has told the order of that whole second.
            let at = got.iter().zip(&want).position(|(a, b)| a != b).unwrap();
            let olds: Vec<usize> = old_rows.iter().filter(|p| p.time == end[at].time).filter_map(|p| which(items, &p.item_id, &p.name, p.rank_type)).collect();
            let right: Vec<usize> = made.iter().filter(|m| m.time == end[at].time).map(|m| m.item).collect();
            // An own id with a place from 500 on says that nobody is sure of the order.
            let open = end.iter().filter(|p| p.time == end[at].time).any(|p| p.id[p.id.len().saturating_sub(3)..].parse::<u32>().is_ok_and(|n| n >= 500) && !p.id.starts_with("17"));
            if !open { bad.push(("CLAIMED: a wrong order is called certain", end[at].time.clone())); }
            bad.push((if olds == right { "NEW: 0.8.1 had a ten-pull in order, now it is not" } else { "a ten-pull is in another order, as in 0.8.1 or with more pulls, though every file was read again" }, format!("{} (made {})\n{}", end[at].time, items[want[at]].names[0], shown())));
        }
    }
    bad
}

pub fn run(first: u64, count: u64) {
    let items = items();
    let learned = learned(&items);
    let mut found: BTreeMap<&str, (usize, usize, String)> = BTreeMap::new();
    let mut numbers: BTreeMap<&str, Vec<u64>> = BTreeMap::new();
    for seed in first..first + count {
        let c = case(seed, &items);
        for (what, how) in play(&c, &items, &learned, seed) {
            let size = c.made.len() * 10 + c.steps.len();
            let steps: String = c.steps.iter().map(|s| format!("    {:?} pulls {}..{}\n", s.source, s.from, s.to)).collect();
            let entry = found.entry(what).or_insert((0, usize::MAX, String::new()));
            entry.0 += 1;
            numbers.entry(what).or_default().push(seed);
            if size < entry.1 { entry.1 = size; entry.2 = format!("history {seed}, UID {}\n{steps}    {how}", c.uid); }
        }
    }
    println!("{count} histories from {first}, {MARKS:?} marked pulls after the upgrade in {MARKED:?} of them, {SAID:?} at another time after the import had said that nothing shows the clock");
    for (what, numbers) in &numbers { println!("# {what}: {numbers:?}"); }
    for (what, (n, _, example)) in found { println!("\n== {what}: {n} times. The smallest:\n  {example}"); }
}

pub fn banners() -> &'static new::catalog::BannerSet {
    static SET: std::sync::LazyLock<new::catalog::BannerSet> = std::sync::LazyLock::new(new::catalog::BannerSet::bundled);
    &SET
}

pub static SAID: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
