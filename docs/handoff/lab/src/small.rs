//! The smallest histories, one per finding.
use crate::Folder;
use new::db::{AccountPulls, Db, Download};
use new::models::{Game, Pull};
use new::uigf;
use serde_json::{Value, json};
use std::sync::Arc;

pub const UID: &str = "800000009";
pub const T: &str = "2024-01-05 03:04:05"; // 1704394800 is the hour, 1704395045 the second

pub fn row(id: &str, name: &str, rank: u8, time: &str) -> Value {
    json!({"id": id, "gacha_type": "301", "uigf_gacha_type": "301", "name": name, "item_type": "Weapon",
           "rank_type": rank.to_string(), "time": time, "item_id": "", "count": "1"})
}
pub fn uigf_of(app: &str, uid: &str, tz: i32, rows: &[Value]) -> String {
    json!({"info": {"export_timestamp": 1, "export_app": app, "export_app_version": "0.8.1", "version": "v4.2"},
           "hk4e": [{"uid": uid, "timezone": tz, "lang": "en-us", "list": rows}]}).to_string()
}
pub fn paimon(uid: &str, rows: &[(&str, &str)]) -> String {
    let rows: Vec<Value> = rows.iter().map(|(key, time)| json!({"type": kind(key), "code": "301", "id": key, "time": time, "pity": 1})).collect();
    json!({"wish-uid": uid, "wish-counter-character-event": {"pulls": rows}}).to_string()
}
fn kind(key: &str) -> &'static str { if ["jean", "kaeya", "diluc", "brand_new_hero", "barbara"].contains(&key) { "character" } else { "weapon" } }

pub fn old_import(folder: &Folder, text: &str) {
    let db = old::db::Db::open(&folder.file()).unwrap();
    let s = old::uigf::import_with_catalog(&db, text, &old::catalog::Catalog::bundled()).unwrap();
    println!("  0.8.1 read a file: {} added, {} skipped", s.added, s.skipped);
}
pub fn old_game(folder: &Folder, uid: &str, tz: i32, pulls: &[Pull]) {
    let db = old::db::Db::open(&folder.file()).unwrap();
    let pulls: Vec<old::models::Pull> = pulls.iter().map(|p| serde_json::from_value(serde_json::to_value(p).unwrap()).unwrap()).collect();
    println!("  0.8.1 refreshed: {} added", db.merge("hk4e", uid, tz, &pulls).unwrap());
}
pub fn old_show(folder: &Folder, uid: &str) -> usize {
    let db = old::db::Db::open(&folder.file()).unwrap();
    let pulls = db.pulls_for("hk4e", uid).unwrap();
    println!("  saved by 0.8.1: {}", pulls.len());
    for p in &pulls { println!("    {} {} {} {}", p.time, p.id, p.gacha_type, p.name); }
    pulls.len()
}
pub fn game(uid: &str, id: &str, name: &str, rank: u8, time: &str) -> Pull {
    Pull { id: id.into(), game: "hk4e".into(), uid: uid.into(), gacha_type: "301".into(), gacha_id: String::new(), item_id: String::new(),
           name: name.into(), item_type: "Weapon".into(), rank_type: rank, time: time.into(), lang: "en-us".into(), count: 1 }
}
pub fn open(folder: &Folder) -> Db { Db::open(&folder.file()).unwrap() }
pub fn show(db: &Db, uid: &str, what: &str) -> usize {
    let pulls = db.pulls_for("hk4e", uid).unwrap();
    println!("  {what}: {} pulls, clock {:?}", pulls.len(), db.timezone_of(Game::Hk4e, uid).unwrap());
    for p in &pulls { println!("    {} {} {} {} ({}★)", p.time, p.id, p.gacha_type, p.name, p.rank_type); }
    pulls.len()
}
pub fn import(db: &Db, text: &str, what: &str) {
    match uigf::import(db, crate::wide::banners(), text) {
        Ok(s) => println!("  {what}: {} added, {} skipped, warnings {:#?}", s.added, s.skipped, s.warnings),
        Err(e) => println!("  {what}: ERROR {e}"),
    }
}
/// A refresh that read everything to its end.
pub fn refresh(db: &Db, uid: &str, tz: i32, pulls: Vec<Pull>, at: &str) {
    let newest = pulls.iter().map(|p| p.id.clone()).max().unwrap();
    let d = Download { account: AccountPulls { game: Game::Hk4e, uid: uid.into(), tz, pulls },
        marks: [("301".to_string(), newest)].into(), empty: vec![], gaps: vec![], parts: vec![],
        read_at: new::clock::parse(at).unwrap() - i64::from(tz) * 3600, began: db.begin_download() };
    let s = db.save_download(&d).unwrap();
    println!("  refresh: {} added, {} repeats removed", s.added.len(), s.repeats_removed);
}

pub fn run(only: &str) {
    let all: &[(&str, fn())] = &[
        ("upgrade_loss", upgrade_loss), ("upgrade_loss_single_tool", upgrade_loss_counted), ("old_export_loss", old_export_loss),
        ("mixed_rounded", mixed_rounded), ("ids_from_content", ids_from_content), ("ids_from_time", ids_from_time),
        ("twice_without_ids", twice_without_ids), ("paimon_then_ids_with_a_hole", hole), ("paimon_first_new_hero", paimon_first),
        ("old_clock", old_clock), ("gacha_id", gacha_id), ("pages", pages), ("uid_twice", uid_twice),
        ("uid_00", uid_00), ("filled_in", filled_in), ("rank_guess", rank_guess), ("rounded_by_js", rounded_by_js), ("own_formats", own_formats), ("unordered_ids", unordered_ids), ("rounded_then_paimon", rounded_then_paimon), ("two_rules", two_rules), ("wrong_number", wrong_number), ("two_counters", two_counters), ("zone_unsaid", zone_unsaid), ("kill_restores", kill_restores), ("after_closing", after_closing), ("advice_by_hand", advice_by_hand), ("damaged_pages", damaged_pages), ("a3", a3), ("odd_rank", odd_rank), ("restore_pushes_out", restore_pushes_out), ("what_081_did", what_081_did), ("tool_in_another_language", tool_in_another_language),
    ];
    for (name, f) in all { if only.is_empty() || *name == only { println!("\n== {name}"); f(); } }
}

/// One tool wrote rounded ids, so 0.8.1 kept one of two Raven Bows; the Paimon.moe file brought the other.
fn upgrade_loss() {
    let f = Folder::new("u1");
    let x = "1704394800000000000"; // three pulls of one ten-pull, rounded by a spreadsheet
    old_import(&f, &uigf_of("another", UID, 8, &[row(x, "Raven Bow", 3, T), row(x, "Raven Bow", 3, T), row(x, "Cool Steel", 3, T)]));
    old_import(&f, &paimon(UID, &[("raven_bow", T), ("raven_bow", T), ("cool_steel", T)]));
    old_show(&f, UID);
    let db = open(&f);
    show(&db, UID, "after the upgrade");
    println!("  notice: {:?}", db.upgrade_notice().unwrap());
    import(&db, &paimon(UID, &[("raven_bow", T), ("raven_bow", T), ("cool_steel", T)]), "the Paimon.moe file again");
    show(&db, UID, "after that");
}
/// The same with a tool that counts every wish from 1: the ids of two wishes collide.
fn upgrade_loss_counted() {
    let f = Folder::new("u2");
    let mut other = row("2", "Slingshot", 3, "2024-01-01 03:04:05"); other["gacha_type"] = "302".into(); other["uigf_gacha_type"] = "302".into();
    old_import(&f, &uigf_of("another", UID, 8, &[other, row("1", "Raven Bow", 3, T), row("2", "Raven Bow", 3, T)]));
    old_import(&f, &paimon(UID, &[("raven_bow", T), ("raven_bow", T)]));
    old_show(&f, UID);
    show(&open(&f), UID, "after the upgrade");
}
/// 0.8.1's own export of the same history.
fn old_export_loss() {
    let own = |n: u32| format!("7304874609111952{n:03}");
    let f = Folder::new("u3");
    let db = open(&f);
    import(&db, &uigf_of("Wishtory", UID, 8, &[row("1704394800000000000", "Raven Bow", 3, T), row(&own(1), "Raven Bow", 3, T), row(&own(2), "Cool Steel", 3, T)]), "an export of 0.8.1 with three pulls");
    show(&db, UID, "saved");
}
/// A file somebody put together: old rows with rounded ids, newer ones with whole ids.
fn mixed_rounded() {
    let f = Folder::new("m1");
    let db = open(&f);
    let mut rows = vec![];
    for n in 0..3 { rows.push(row(&format!("170439480000000{}", 1111 + n), "Slingshot", 3, "2024-01-05 03:04:05")); }
    rows.clear();
    // The ten-pull: its ids cross a multiple of 256 behind the second pull.
    let base = 1_704_394_800_000_000_512i64 - 128; // rounds up to ...512 from here on
    let names = ["Raven Bow", "Raven Bow", "Cool Steel", "Slingshot", "Magic Guide", "Debate Club", "Cool Steel", "Slingshot", "Magic Guide", "Debate Club"];
    for (n, name) in names.iter().enumerate() {
        let id = base - 2 + n as i64;
        rows.push(row(&((id + 128) / 256 * 256).to_string(), name, 3, T));
    }
    for n in 0..11 {
        let time = format!("2024-02-{:02} 03:04:05", n + 1);
        let hour = new::clock::parse(&time).unwrap() - 8 * 3600 - 245;
        rows.push(row(&format!("{hour}000000{:03}", 100 + n * 2 + 1), "Slingshot", 3, &time));
    }
    println!("  {} rows in the file", rows.len());
    import(&db, &uigf_of("another", UID, 8, &rows), "import");
    show(&db, UID, "saved");
}
/// A tool that makes the id from the time and the item.
fn ids_from_content() {
    let f = Folder::new("c1");
    let db = open(&f);
    let names = ["Raven Bow", "Cool Steel", "Raven Bow", "Slingshot", "Magic Guide", "Debate Club", "Emerald Orb", "Bloodtainted Greatsword", "Harbinger of Dawn", "Skyrider Sword"];
    let rows: Vec<Value> = names.iter().map(|name| { let h = name.bytes().fold(7u64, |h, b| h * 31 % 999_983 + u64::from(b)); row(&format!("{h}"), name, 3, T) }).collect();
    import(&db, &uigf_of("another", UID, 8, &rows), "a ten-pull with two Raven Bows");
    show(&db, UID, "saved");
}
/// A tool that makes the id from the second of the pull and a counter.
fn ids_from_time() {
    let f = Folder::new("t1");
    let db = open(&f);
    import(&db, &uigf_of("a", UID, 8, &[row("1704394800000000123", "Raven Bow", 3, T), row("1704394800000000124", "Cool Steel", 3, T)]), "a file with the ids of the game");
    import(&db, &uigf_of("b", UID, 8, &[row("1704395045000000001", "Raven Bow", 3, T), row("1704395045000000002", "Cool Steel", 3, T)]), "a file with the second of the pull and a counter as id");
    show(&db, UID, "saved");
}
fn twice_without_ids() {
    for (tag, id) in [("missing", ""), ("rounded", "1704394800000000000")] {
        let f = Folder::new(&format!("tw-{tag}"));
        let db = open(&f);
        let names = ["Raven Bow", "Cool Steel", "Slingshot", "Magic Guide", "Debate Club", "Emerald Orb", "Bloodtainted Greatsword", "Harbinger of Dawn", "Skyrider Sword", "Jean"];
        let once: Vec<Value> = names.iter().map(|n| row(id, n, 3, T)).collect();
        let twice: Vec<Value> = once.iter().chain(&once).cloned().collect();
        import(&db, &uigf_of("a", UID, 8, &twice), &format!("every row twice, ids {tag}"));
        println!("  saved {}", db.pulls_for("hk4e", UID).unwrap().len());
    }
}
/// A Paimon.moe file with the whole ten-pull, and a file with real ids that lacks one of them.
fn hole() {
    let f = Folder::new("h1");
    let db = open(&f);
    import(&db, &paimon(UID, &[("raven_bow", T), ("jean", T), ("cool_steel", T), ("slingshot", T)]), "Paimon.moe: Raven Bow, Jean, Cool Steel, Slingshot");
    import(&db, &uigf_of("b", UID, 8, &[row("1704394800000000123", "Raven Bow", 3, T), row("1704394800000000125", "Cool Steel", 3, T), row("1704394800000000126", "Slingshot", 3, T)]), "ids of the game without Jean, which the tool did not know");
    show(&db, UID, "saved");
    import(&db, &paimon(UID, &[("raven_bow", T), ("jean", T), ("cool_steel", T), ("slingshot", T)]), "Paimon.moe again");
    show(&db, UID, "saved");
}
/// 0.8.1: first Paimon.moe with an item it did not know, then the game in English, which had it.
fn paimon_first() {
    let f = Folder::new("p1");
    let file = paimon(UID, &[("raven_bow", T), ("brand_new_hero", T), ("cool_steel", T), ("slingshot", T)]);
    old_import(&f, &file);
    old_game(&f, UID, 8, &[game(UID, "1704394800000000123", "Raven Bow", 3, T), game(UID, "1704394800000000124", "Brand New Hero", 5, T), game(UID, "1704394800000000125", "Cool Steel", 3, T), game(UID, "1704394800000000126", "Slingshot", 3, T)]);
    old_show(&f, UID);
    let db = open(&f);
    show(&db, UID, "after the upgrade");
    import(&db, &file, "the Paimon.moe file again");
    show(&db, UID, "after that");
}
/// 0.8.1 took the clock a file states without moving the times. The account is on the America server.
fn old_clock() {
    let uid = "600000009";
    // 03:04:05 on the server's clock is 08:04:05 UTC: 1704441600 + ...
    let at = |day: u32| format!("2024-01-{day:02} 03:04:05");
    let id = |day: u32, n: u32| { let hour = new::clock::parse(&at(day)).unwrap() + 5 * 3600 - 245; format!("{hour}000000{n:03}") };
    for new_rows in [1u32, 3] {
        let f = Folder::new(&format!("z{new_rows}"));
        // The tool wrote the server's times and says "timezone: 8".
        let first: Vec<Value> = (1..=2).map(|d| row(&id(d, 101), "Raven Bow", 3, &at(d))).collect();
        old_import(&f, &uigf_of("a", uid, 8, &first));
        old_show(&f, uid);
        let db = open(&f);
        show(&db, uid, "after the upgrade");
        let more: Vec<Value> = (2..=2 + new_rows).map(|d| row(&id(d, 101), "Raven Bow", 3, &at(d))).collect();
        import(&db, &uigf_of("a", uid, -5, &more), &format!("a right file with {new_rows} new pulls, UTC-5"));
        show(&db, uid, "after that");
        let last = 2 + new_rows;
        refresh(&db, uid, -5, vec![game(uid, &id(last + 1, 101), "Cool Steel", 3, &at(last + 1))], &at(last + 2));
        show(&db, uid, "after a refresh with a newer pull");
    }
}
fn gacha_id() {
    let f = Folder::new("g1");
    let db = open(&f);
    let mut p = game(UID, "1704394800000000123", "Raven Bow", 3, T); p.gacha_id = "2024".into();
    refresh(&db, UID, 8, vec![p], "2024-02-05 03:04:05");
    println!("  gacha_id: {:?}", db.pulls_for("hk4e", UID).unwrap()[0].gacha_id);
    refresh(&db, UID, 8, vec![game(UID, "1704394800000000123", "Raven Bow", 3, T)], "2024-02-05 03:04:05");
    println!("  after a list without: {:?}", db.pulls_for("hk4e", UID).unwrap()[0].gacha_id);
}
/// The last page of a refresh ends in the middle of a second.
fn pages() {
    let f = Folder::new("pg");
    let db = open(&f);
    import(&db, &uigf_of("a", UID, 8, &[row("1704394800000000121", "Raven Bow", 3, T), row("1704394800000000122", "Raven Bow", 3, T)]), "two Raven Bows with their ids");
    // The list ends between them: the older one has just left the server.
    refresh(&db, UID, 8, vec![game(UID, "1704394800000000122", "Raven Bow", 3, T)], "2024-07-05 03:04:05");
    show(&db, UID, "saved");
}
fn uid_twice() {
    let f = Folder::new("ut");
    let db = open(&f);
    let text = json!({"info": {"export_timestamp": 1, "export_app": "a", "export_app_version": "1", "version": "v4.2"},
        "hk4e": [{"uid": UID, "timezone": 8, "lang": "en-us", "list": [row("1", "Raven Bow", 3, T)]},
                 {"uid": UID, "timezone": 8, "lang": "en-us", "list": [row("1", "Raven Bow", 3, T), row("2", "Cool Steel", 3, T)]}]}).to_string();
    import(&db, &text, "one UID in two blocks");
    show(&db, UID, "saved");
    let _ = Arc::new(0);
}

/// Ids as the game really makes them: steps of 100, and the last two digits are those of the UID.
pub fn real(time: &str, uid: &str, zone: i64, n: u64) -> String {
    let utc = new::clock::parse(time).unwrap() - zone * 3600;
    let begin = utc - (utc - 360).rem_euclid(3600);
    let last: u64 = uid[uid.len() - 2..].parse().unwrap();
    format!("{begin}{:09}", (600 + n) * 100 + last)
}
/// Two people with the same file: every pull twice in it (two exports put together), all with the ids of the game.
fn uid_00() {
    for uid in ["800000068", "800000100"] {
        println!(" UID {uid}");
        let r = |n: u64| real(T, uid, 8, n);
        let f = Folder::new(&format!("uid{uid}"));
        let db = open(&f);
        let once = [row(&r(1), "Raven Bow", 3, T), row(&r(2), "Cool Steel", 3, T)];
        let twice: Vec<Value> = once.iter().chain(&once).cloned().collect();
        import(&db, &uigf_of("a", uid, 8, &twice), "every pull twice, with its id of the game");
        show(&db, uid, "saved");
        // A new item in two languages, with one id of the game.
        let f = Folder::new(&format!("uidb{uid}"));
        let db = open(&f);
        import(&db, &uigf_of("a", uid, 8, &[row(&r(1), "新しい英雄", 5, T)]), "a file in Japanese with a new item");
        import(&db, &uigf_of("b", uid, 8, &[row(&r(1), "Brand New Hero", 5, T)]), "a file in English with the same pull and id");
        show(&db, uid, "saved");
        // Ids of the game are never replaced?
        let f = Folder::new(&format!("uidc{uid}"));
        let db = open(&f);
        import(&db, &paimon(uid, &[("raven_bow", T), ("cool_steel", T), ("slingshot", T)]), "Paimon.moe");
        import(&db, &uigf_of("a", uid, 8, &[row(&r(1), "Raven Bow", 3, T), row(&r(2), "Cool Steel", 3, T)]), "two of the three with their ids");
        show(&db, uid, "saved");
    }
}
/// UIGF 2 and 3 say how an app fills in missing ids: from the next pull that has one, one less for each pull before it.
fn filled_in() {
    let f = Folder::new("fill");
    let db = open(&f);
    let t1 = "2024-01-04 20:00:00";
    let first: u64 = real(T, UID, 8, 1).parse().unwrap();
    import(&db, &uigf_of("a", UID, 8, &[row(&(first - 2).to_string(), "Raven Bow", 3, t1), row(&(first - 1).to_string(), "Cool Steel", 3, t1), row(&first.to_string(), "Slingshot", 3, T)]), "a file whose tool filled in two ids as UIGF 3.0 asks");
    import(&db, &uigf_of("b", UID, 8, &[row(&real(t1, UID, 8, 5), "Raven Bow", 3, t1), row(&real(t1, UID, 8, 6), "Cool Steel", 3, t1), row(&first.to_string(), "Slingshot", 3, T)]), "a file with the ids of the game for all three");
    show(&db, UID, "saved");
}
/// The third pull of an account is a new 5-star. Paimon.moe's counters are the real ones.
fn rank_guess() {
    let day = |d: u32| format!("2024-01-{d:02} 03:04:05");
    let f = Folder::new("rk");
    let db = open(&f);
    let mut hero = row(&real(&day(3), UID, 8, 3), "Brand New Hero", 5, &day(3)); hero["item_type"] = "Character".into();
    import(&db, &uigf_of("a", UID, 8, &[row(&real(&day(1), UID, 8, 1), "Raven Bow", 3, &day(1)), row(&real(&day(2), UID, 8, 2), "Cool Steel", 3, &day(2)), hero.clone()]), "a UIGF file that says 5 stars");
    show(&db, UID, "saved");
    let rows: Vec<Value> = [("raven_bow", 1, 1), ("cool_steel", 2, 1), ("brand_new_hero", 3, 3)].iter().map(|(k, d, pity)| json!({"type": kind(k), "code": "301", "id": k, "time": day(*d), "pity": pity})).collect();
    let file = json!({"wish-uid": UID, "wish-counter-character-event": {"pulls": rows}}).to_string();
    import(&db, &file, "Paimon.moe with the same three pulls");
    show(&db, UID, "saved");
    import(&db, &uigf_of("a", UID, 8, &[hero]), "the UIGF file again");
    show(&db, UID, "saved");
}
/// Real ids (steps of 100) kept as a floating-point number, in a file with newer pulls that have theirs whole.
fn rounded_by_js() {
    let mut lost = 0;
    let names = ["Raven Bow", "Cool Steel", "Slingshot", "Magic Guide", "Debate Club", "Emerald Orb", "Bloodtainted Greatsword", "Harbinger of Dawn", "Skyrider Sword", "Thrilling Tales of Dragon Slayers", "Black Tassel", "Sharpshooter's Oath", "Skyrider Greatsword"];
    let mut seed = 7u64;
    let mut next = |end: u64| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed >> 32) % end };
    let f = Folder::new("js");
    let db = open(&f);
    let mut rows = vec![];
    for d in 1..=28 {
        let time = format!("2023-02-{d:02} 11:22:25");
        let start = next(9000);
        for n in 0..10 { let id: u64 = real(&time, UID, 8, start + n).parse().unwrap(); rows.push(row(&((id as f64) as u64).to_string(), names[next(13) as usize], 3, &time)); }
    }
    let rounded = rows.len();
    for d in 1..=28 { for h in 0..12 { let time = format!("2024-02-{d:02} {h:02}:22:25"); rows.push(row(&real(&time, UID, 8, 3), "Slingshot", 3, &time)); } }
    let s = uigf::import(&db, crate::wide::banners(), &uigf_of("a", UID, 8, &rows)).unwrap();
    lost += rows.len() - s.added;
    println!("  {} ten-pulls with rounded ids and {} newer pulls with whole ones: {} pulls in the file, {} saved, {lost} lost; {:?}", rounded / 10, rows.len() - rounded, rows.len(), s.added, s.warnings);
}
/// Our own files in every format, read again here and on an empty PC.
fn own_formats() {
    let uid = "600000009";
    for saved_zone in [-5, 8] {
        let f = Folder::new(&format!("of{saved_zone}"));
        let db = open(&f);
        // The second case: a file of another tool that states another clock than the server's, without ids that show it.
        let rows = [row("", "Raven Bow", 3, T), row("", "Jean", 5, T), row("", "Raven Bow", 3, T)];
        import(&db, &uigf_of("a", uid, saved_zone, &rows), &format!("three pulls, UTC{saved_zone:+}"));
        show(&db, uid, "saved");
        for format in [uigf::ExportFormat::Uigf4, uigf::ExportFormat::Uigf3, uigf::ExportFormat::Paimon] {
            let (text, _) = uigf::export(&db, format, Some(Game::Hk4e), Some(uid)).unwrap();
            import(&db, &text, &format!("our own {format:?} again"));
            let g = Folder::new(&format!("of{saved_zone}{format:?}"));
            let there = open(&g);
            import(&there, &text, "on an empty PC");
            show(&there, uid, "there");
        }
    }
}
/// Ids that are numbers without an order, as a hash gives.
fn unordered_ids() {
    let f = Folder::new("un");
    let db = open(&f);
    let names = ["Raven Bow", "Jean", "Cool Steel", "Slingshot"];
    let days = ["2024-01-05 03:04:05", "2024-01-06 03:04:05", "2024-01-07 03:04:05"];
    let mut rows = vec![];
    for (d, day) in days.iter().enumerate() { for (n, name) in names.iter().enumerate() { rows.push(row(&(1000 + (d * 7919 + n * 104_729) % 9973).to_string(), name, if *name == "Jean" { 5 } else { 3 }, day)); } }
    for r in &rows { println!("    in the file: {} {} {}", r["time"], r["id"], r["name"]); }
    import(&db, &uigf_of("a", UID, 8, &rows), "ids without an order");
    show(&db, UID, "saved");
}

/// A hundred ten-pulls: a file whose ids went through a floating-point number, then the Paimon.moe file of the same pulls.
fn rounded_then_paimon() {
    let items: Vec<(String, String)> = new::catalog::Catalog::bundled().items.iter().filter(|i| i.game == "hk4e" && i.kind == "weapon" && i.rarity == 3)
        .filter_map(|i| Some((i.name.clone(), i.paimon_key.clone()?))).filter(|(n, _)| ["Raven Bow", "Cool Steel", "Slingshot", "Magic Guide", "Debate Club", "Emerald Orb", "Bloodtainted Greatsword", "Harbinger of Dawn", "Skyrider Sword", "Thrilling Tales of Dragon Slayers", "Black Tassel", "Sharpshooter's Oath", "Ferrous Shadow"].contains(&n.as_str())).collect();
    assert_eq!(items.len(), 13);
    let mut seed = 7u64;
    let mut next = |end: u64| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed >> 32) % end };
    let (mut file, mut site) = (vec![], vec![]);
    for ten in 0..100 {
        let time = new::clock::format(new::clock::parse("2022-01-05 11:22:25").unwrap() + ten * 4 * 86_400);
        let start = next(9000);
        for n in 0..10 {
            let id: u64 = real(&time, UID, 8, start + n).parse().unwrap();
            let (name, key) = if n == 9 { ("The Flute".to_string(), "the_flute".to_string()) } else { items[next(13) as usize].clone() };
            file.push(row(&((id as f64) as u64).to_string(), &name, if n == 9 { 4 } else { 3 }, &time));
            site.push((key, time.clone()));
        }
    }
    let site: Vec<(&str, &str)> = site.iter().map(|(k, t)| (&k[..], &t[..])).collect();
    let f = Folder::new("rtp");
    old_import(&f, &uigf_of("a", UID, 8, &file));
    old_import(&f, &paimon(UID, &site));
    let text = { let db = old::db::Db::open(&f.file()).unwrap(); println!("  saved by 0.8.1: {} of 1000", db.pulls_for("hk4e", UID).unwrap().len());
        old::uigf::export_with_catalog(&db, old::uigf::ExportFormat::Uigf4, None, None, &old::catalog::Catalog::bundled()).unwrap() };
    let db = open(&f);
    println!("  after the upgrade: {}; notice {:?}", db.pulls_for("hk4e", UID).unwrap().len(), db.upgrade_notice());
    let g = Folder::new("rtp2");
    let there = open(&g);
    import(&there, &text, "the file of 0.8.1 on a new PC");
}
/// Two Favonius Swords from Paimon.moe and one of them from a French file: two rules each take one away.
fn two_rules() {
    for name in ["\u{c9}p\u{e9}e de Favonius", "Favonius Sword"] {
        let f = Folder::new("tr");
        old_import(&f, &paimon(UID, &[("favonius_sword", T), ("favonius_sword", T)]));
        old_import(&f, &uigf_of("a", UID, 8, &[row("5", name, 4, T)]));
        old_show(&f, UID);
        let text = { let db = old::db::Db::open(&f.file()).unwrap(); old::uigf::export_with_catalog(&db, old::uigf::ExportFormat::Uigf4, None, None, &old::catalog::Catalog::bundled()).unwrap() };
        show(&open(&f), UID, "after the upgrade");
        let g = Folder::new("tr2");
        let there = open(&g);
        import(&there, &text, "the file of 0.8.1 on a new PC");
        show(&there, UID, "there");
    }
}
/// A tool's file in French and the game in English, both read by 0.8.1.
fn tool_in_another_language() {
    let f = Folder::new("tal");
    old_import(&f, &uigf_of("a", UID, 8, &[row("1", "Lance-pierres", 3, T)]));
    old_game(&f, UID, 8, &[game(UID, "1704391560000060409", "Slingshot", 3, T)]);
    old_show(&f, UID);
    let text = { let db = old::db::Db::open(&f.file()).unwrap(); old::uigf::export_with_catalog(&db, old::uigf::ExportFormat::Uigf4, None, None, &old::catalog::Catalog::bundled()).unwrap() };
    let db = open(&f);
    show(&db, UID, "after the upgrade");
    println!("  notice {:?}", db.upgrade_notice());
    import(&db, &uigf_of("a", UID, 8, &[row("1", "Lance-pierres", 3, T)]), "the French file again");
    let g = Folder::new("tal2");
    let there = open(&g);
    import(&there, &text, "the file of 0.8.1 on a new PC");
    show(&there, UID, "there");
}

/// The files of the other experiments, read by the real 0.8.1 instead.
fn what_081_did() {
    let uid = "800000100";
    let r = |n: u64| real(T, uid, 8, n);
    let t1 = "2024-01-04 20:00:00";
    let first: u64 = real(T, UID, 8, 1).parse().unwrap();
    let ten = ["Raven Bow", "Cool Steel", "Raven Bow", "Slingshot", "Magic Guide", "Debate Club", "Emerald Orb", "Bloodtainted Greatsword", "Harbinger of Dawn", "Skyrider Sword"];
    let twice = |id: &str| -> Vec<Value> { ten.iter().chain(&ten).map(|n| row(id, n, 3, T)).collect() };
    let mut hero = row(&real(T, UID, 8, 3), "Brand New Hero", 5, T); hero["item_type"] = "Character".into();
    let cases: Vec<(&str, &str, Vec<String>)> = vec![
        ("N5.1 every pull twice with ids that end in 00 (right: 2)", uid, vec![uigf_of("a", uid, 8, &[row(&r(1), "Raven Bow", 3, T), row(&r(2), "Cool Steel", 3, T), row(&r(1), "Raven Bow", 3, T), row(&r(2), "Cool Steel", 3, T)])]),
        ("N5.2 a new item in two languages, one id (right: 1)", uid, vec![uigf_of("a", uid, 8, &[row(&r(1), "\u{65b0}\u{3057}\u{3044}\u{82f1}\u{96c4}", 5, T)]), uigf_of("a", uid, 8, &[row(&r(1), "Brand New Hero", 5, T)])]),
        ("N5.3 Paimon.moe, then ids of the game", uid, vec![paimon(uid, &[("raven_bow", T), ("cool_steel", T), ("slingshot", T)]), uigf_of("a", uid, 8, &[row(&r(1), "Raven Bow", 3, T), row(&r(2), "Cool Steel", 3, T)])]),
        ("N6 ids of the game, then ids made from the time (right: 2)", UID, vec![uigf_of("a", UID, 8, &[row("1704394800000000123", "Raven Bow", 3, T), row("1704394800000000124", "Cool Steel", 3, T)]), uigf_of("b", UID, 8, &[row("1704395045000000001", "Raven Bow", 3, T), row("1704395045000000002", "Cool Steel", 3, T)])]),
        ("N6 filled in ids, then the game's (right: 3)", UID, vec![uigf_of("a", UID, 8, &[row(&(first - 2).to_string(), "Raven Bow", 3, t1), row(&(first - 1).to_string(), "Cool Steel", 3, t1), row(&first.to_string(), "Slingshot", 3, T)]), uigf_of("b", UID, 8, &[row(&real(t1, UID, 8, 5), "Raven Bow", 3, t1), row(&real(t1, UID, 8, 6), "Cool Steel", 3, t1), row(&first.to_string(), "Slingshot", 3, T)])]),
        ("N7 every row twice without ids (right: 10)", UID, vec![uigf_of("a", UID, 8, &twice(""))]),
        ("N7 every row twice, one rounded id (right: 10)", UID, vec![uigf_of("a", UID, 8, &twice("1704394800000000000"))]),
        ("N10.1 Paimon.moe, then ids without Jean", UID, vec![paimon(UID, &[("raven_bow", T), ("jean", T), ("cool_steel", T), ("slingshot", T)]), uigf_of("b", UID, 8, &[row("1704394800000000123", "Raven Bow", 3, T), row("1704394800000000125", "Cool Steel", 3, T), row("1704394800000000126", "Slingshot", 3, T)])]),
        ("N12 a new 5-star, then Paimon.moe", UID, vec![uigf_of("a", UID, 8, &[hero]), paimon(UID, &[("brand_new_hero", T)])]),
    ];
    for (what, uid, files) in cases {
        println!(" {what}");
        let f = Folder::new("o81");
        for file in &files { old_import(&f, file); }
        let db = old::db::Db::open(&f.file()).unwrap();
        for p in db.pulls_for("hk4e", uid).unwrap().iter().take(6) { println!("    {} {} {} ({}\u{2605})", p.time, p.id, p.name, p.rank_type); }
        println!("    in all {}", db.pulls_for("hk4e", uid).unwrap().len());
    }
}

/// Looking through the copies with one small change in between.
fn restore_pushes_out() {
    let f = Folder::new("rpo");
    let db = open(&f);
    let day = |n: i64| new::clock::format(new::clock::parse("2023-01-05 03:04:05").unwrap() + n * 86_400);
    let of = |uid: &str, count: i64| { let rows: Vec<Value> = (0..count).map(|n| row(&real(&day(n), uid, 8, 1), "Raven Bow", 3, &day(n))).collect(); uigf_of("a", uid, 8, &rows) };
    let list = |what: &str| { println!("  {what}:"); for c in db.list_safety_copies() { println!("    {} {:?} pulls", c.id, c.pulls); } };
    import(&db, &of("800000009", 200), "account Y");
    db.clear_all_history().unwrap();
    import(&db, &of("800000017", 100), "account X, from a file");
    list("copies");
    let first = db.list_safety_copies()[0].id.clone();
    db.restore_safety_copy(&first).unwrap();
    list("after bringing Y back");
    db.set_nickname(Game::Hk4e, "800000009", "me").unwrap();
    db.restore_safety_copy(&first).unwrap();
    list("a nickname set, and the same copy brought back again");
    for c in db.list_safety_copies() { db.restore_safety_copy(&c.id).ok(); println!("  {} holds X: {}", c.id, db.list_accounts().unwrap().iter().any(|a| a.uid == "800000017")); }
}

/// A3 with the real 0.8.1: it leaves the new hero out, and the same file is read again after the upgrade.
fn a3() {
    let f = Folder::new("a3");
    let file = paimon(UID, &[("cool_steel", T), ("slingshot", T), ("brand_new_hero", T), ("raven_bow", T), ("magic_guide", T)]);
    old_import(&f, &file);
    let db = open(&f);
    for what in ["the same file after the upgrade", "and once more"] { import(&db, &file, what); show(&db, UID, "saved"); }
}
/// A11 and A15 together: a row whose rarity nobody can read, of an item nobody knows, through our own file.
fn odd_rank() {
    let f = Folder::new("odd");
    old_game(&f, UID, 8, &[game(UID, &real(T, UID, 8, 1), "Brand New Hero", 5, T), game(UID, &real(T, UID, 8, 2), "Raven Bow", 3, T)]);
    let odd = |change: &str| { rusqlite::Connection::open(f.file()).unwrap().execute_batch(change).unwrap(); };
    odd("UPDATE pulls SET rank_type = 'five' WHERE name = 'Brand New Hero'");
    let db = open(&f);
    show(&db, UID, "after the upgrade");
    let (text, _) = uigf::export(&db, uigf::ExportFormat::Uigf4, None, None).unwrap();
    let g = Folder::new("odd2");
    let there = open(&g);
    import(&there, &text, "our own file on a new PC");
}

/// One damaged page of a history of the present version, each page in turn.
fn damaged_pages() {
    let f = Folder::new("dmg");
    let day = |n: i64| new::clock::format(new::clock::parse("2023-01-05 03:04:05").unwrap() + n * 3600);
    {
        let db = open(&f);
        let rows: Vec<Value> = (0..1500).map(|n| row(&real(&day(n), UID, 8, 1), "Raven Bow", 3, &day(n))).collect();
        import(&db, &uigf_of("a", UID, 8, &rows), "1500 pulls");
        db.clear_all_history().unwrap();
        import(&db, &uigf_of("a", UID, 8, &rows), "and again");
    }
    rusqlite::Connection::open(f.file()).unwrap().execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").unwrap();
    let whole = std::fs::read(f.file()).unwrap();
    println!("  {} pages, wal there: {}", whole.len() / 4096, f.0.join("wishtory.db-wal").exists());
    let mut seen: std::collections::BTreeMap<String, usize> = Default::default();
    for page in 0..whole.len() / 4096 {
        let g = Folder::new("dmg2");
        std::fs::create_dir_all(g.0.join("backups")).unwrap();
        for e in std::fs::read_dir(f.0.join("backups")).unwrap().flatten() { std::fs::copy(e.path(), g.0.join("backups").join(e.file_name())).unwrap(); }
        let mut bytes = whole.clone();
        for b in &mut bytes[page * 4096..(page + 1) * 4096] { *b = 0xA5; }
        std::fs::write(g.file(), bytes).unwrap();
        let what = match Db::open(&g.file()) {
            Err(e) => { let e = e.to_string(); format!("does not open; names a copy: {}", e.contains("safety copy that is in order")) }
            Ok(db) => {
                let read = match db.load(Game::Hk4e, UID) { Ok(Some(a)) => format!("{} pulls", if a.pulls.len() == 1500 { "all" } else { "FEWER" }), Ok(None) => "NO ACCOUNT".into(), Err(e) => format!("error: {e}") };
                let id = db.list_safety_copies()[0].id.clone();
                let back = match db.restore_safety_copy(&id) { Ok(()) => format!("restored {}", db.pulls_for("hk4e", UID).map_or(0, |p| p.len())), Err(e) => format!("RESTORE FAILS: {e}") };
                format!("opens; reading: {read}; {back}")
            }
        };
        *seen.entry(what).or_default() += 1;
    }
    for (what, n) in seen { println!("  {n} pages: {what}"); }
}

/// The app says: move the damaged file away, copy the safety copy to its place. Beside it lies the `-wal` of the damaged one.
fn advice_by_hand() {
    for closed_by_checkpoint in [false, true] {
        let f = Folder::new("adv");
        let day = |n: i64| new::clock::format(new::clock::parse("2023-01-05 03:04:05").unwrap() + n * 3600);
        let of = |uid: &str, count: i64, name: &str| { let rows: Vec<Value> = (0..count).map(|n| row(&real(&day(n), uid, 8, 1), name, 3, &day(n))).collect(); uigf_of("a", uid, 8, &rows) };
        let id;
        {
            let db = open(&f);
            import(&db, &of(UID, 1500, "Raven Bow"), "the history");
            db.clear_all_history().unwrap();
            id = db.list_safety_copies()[0].id.clone();
            import(&db, &of("800000017", 300, "Cool Steel"), "another history later");
        }
        // The history was written back into the file at some time, and the last session changed a little.
        if closed_by_checkpoint {
            rusqlite::Connection::open(f.file()).unwrap().execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").unwrap();
            let db = open(&f);
            import(&db, &uigf_of("a", "800000017", 8, &[row("7", "Jean", 5, "2024-05-05 03:04:05")]), "one more pull in the last session");
        }
        let size = |n: &str| std::fs::metadata(f.0.join(n)).map_or(0, |m| m.len());
        println!("  after closing: wishtory.db {} bytes, wishtory.db-wal {} bytes", size("wishtory.db"), size("wishtory.db-wal"));
        let mut bytes = std::fs::read(f.file()).unwrap();
        for b in &mut bytes[..4096] { *b = 0xA5; }
        std::fs::write(f.file(), &bytes).unwrap();
        match Db::open(&f.file()) { Ok(_) => { println!("  opens although its first page is damaged"); } Err(e) => println!("  {e}") }
        println!("  before the file is moved: wishtory.db {} bytes, wishtory.db-wal {} bytes, wishtory.db-shm {} bytes", size("wishtory.db"), size("wishtory.db-wal"), size("wishtory.db-shm"));
        std::fs::rename(f.file(), f.0.join("moved.db")).unwrap();
        std::fs::copy(f.0.join("backups").join(format!("{id}.db")), f.file()).unwrap();
        match Db::open(&f.file()) {
            Err(e) => println!("  AFTER FOLLOWING THE ADVICE: does not open: {e}"),
            Ok(db) => { let accounts = db.list_accounts().unwrap(); for a in &accounts { println!("  AFTER FOLLOWING THE ADVICE: {} has {} pulls, read {:?}", a.uid, a.pull_count, db.pulls_for("hk4e", &a.uid).map(|p| p.len()).map_err(|e| e.to_string())); } }
        }
        let sound: Result<String, _> = rusqlite::Connection::open(f.file()).unwrap().query_row("PRAGMA quick_check(1)", [], |r| r.get(0));
        println!("  quick_check: {sound:?}");
    }
}

/// What lies on the disk after the app is closed.
fn after_closing() {
    let rows: Vec<Value> = (0..900).map(|n| { let day = new::clock::format(new::clock::parse("2023-01-05 03:04:05").unwrap() + n * 3600); row(&real(&day, UID, 8, 1), "Raven Bow", 3, &day) }).collect();
    let text = uigf_of("a", UID, 8, &rows);
    let sizes = |f: &Folder| { let s = |n: &str| std::fs::metadata(f.0.join(n)).map_or(0, |m| m.len()); println!("    wishtory.db {}, -wal {}", s("wishtory.db"), s("wishtory.db-wal")); };
    let alone = |f: &Folder| { let copy = f.0.join("alone.db"); std::fs::copy(f.file(), &copy).unwrap(); let n: Result<i64, _> = rusqlite::Connection::open(&copy).unwrap().query_row("SELECT COUNT(*) FROM pulls", [], |r| r.get(0)); println!("    wishtory.db alone holds: {n:?}"); };
    let f = Folder::new("c81");
    old_import(&f, &text);
    println!("  0.8.1, closed"); sizes(&f); alone(&f);
    let h = Folder::new("c81b");
    { let db = old::db::Db::open(&h.file()).unwrap(); old::uigf::import_with_catalog(&db, &text, &old::catalog::Catalog::bundled()).unwrap(); db.pulls_for("hk4e", UID).unwrap(); }
    println!("  0.8.1 that had shown the history, closed"); sizes(&h); alone(&h);
    let g = Folder::new("cnew");
    { let db = open(&g); import(&db, &text, "the version under review"); }
    println!("  closed"); sizes(&g); alone(&g);
    { let _ = open(&g); }
    println!("  opened and closed again"); sizes(&g); alone(&g);
}

/// Restores two copies in turn until it is killed. The folder is the argument.
pub fn restore_loop(folder: &str) {
    let db = Db::open(&std::path::Path::new(folder).join("wishtory.db")).unwrap();
    let ids: Vec<String> = std::fs::read_to_string(std::path::Path::new(folder).join("ids.txt")).unwrap().lines().map(String::from).collect();
    std::fs::write(std::path::Path::new(folder).join("ready"), "").unwrap();
    for n in 0.. { db.restore_safety_copy(&ids[n % 2]).unwrap(); }
}
/// Kills it at random moments, and looks whether the history is one of the two.
fn kill_restores() {
    let f = Folder::new("kill");
    let day = |n: i64| new::clock::format(new::clock::parse("2021-01-05 03:04:05").unwrap() + n * 1200);
    let of = |uid: &str, count: i64, name: &str| { let rows: Vec<Value> = (0..count).map(|n| row(&real(&day(n), uid, 8, 1), name, 3, &day(n))).collect(); uigf_of("a", uid, 8, &rows) };
    let mut ids = vec![];
    {
        let db = open(&f);
        for (count, name) in [(20_000, "Raven Bow"), (30_000, "Cool Steel")] {
            uigf::import(&db, crate::wide::banners(), &of(UID, count, name)).unwrap();
            db.clear_all_history().unwrap();
            ids.push(db.list_safety_copies()[0].id.clone());
            std::thread::sleep(std::time::Duration::from_millis(1100));
        }
        db.restore_safety_copy(&ids[0]).unwrap();
    }
    std::fs::write(f.0.join("ids.txt"), ids.join("\n")).unwrap();
    let mut seen: std::collections::BTreeMap<String, usize> = Default::default();
    let mut wait = 5u64;
    for _ in 0..120 {
        let _ = std::fs::remove_file(f.0.join("ready"));
        let mut child = std::process::Command::new(std::env::current_exe().unwrap()).args(["restore_loop", f.0.to_str().unwrap()]).spawn().unwrap();
        while !f.0.join("ready").exists() { std::thread::sleep(std::time::Duration::from_millis(1)); }
        wait = wait * 7919 % 997;
        std::thread::sleep(std::time::Duration::from_millis(wait));
        child.kill().unwrap(); child.wait().unwrap();
        let sound: String = rusqlite::Connection::open(f.file()).unwrap().query_row("PRAGMA integrity_check(1)", [], |r| r.get(0)).unwrap();
        let db = open(&f);
        let account = db.load(Game::Hk4e, UID).unwrap().unwrap();
        let first = &account.items[account.pulls[0].item].name;
        let one = account.pulls.iter().all(|p| account.items[p.item].name == *first);
        let copies = db.list_safety_copies();
        *seen.entry(format!("{sound}, {} pulls, all {first}: {one}, both copies there: {}, unreadable copies: {}", account.pulls.len(), ids.iter().all(|id| copies.iter().any(|c| c.id == *id)), copies.iter().filter(|c| c.pulls.is_none()).count())).or_default() += 1;
    }
    for (what, n) in seen { println!("  {n} kills: {what}"); }
    println!("  left in backups: {:?}", std::fs::read_dir(f.0.join("backups")).unwrap().flatten().map(|e| e.file_name()).collect::<Vec<_>>());
}

/// No ids, a stated zone that is not the server's, and nothing in common with what is saved.
fn zone_unsaid() {
    let uid = "600000009";
    for (what, zone) in [("the times are the server's, the file says 8", 8), ("the file says nothing about it being wrong", -5)] {
        let f = Folder::new("zu");
        let db = open(&f);
        import(&db, &uigf_of("a", uid, zone, &[row("", "Raven Bow", 3, "2024-01-01 03:04:05"), row("", "Jean", 5, "2024-01-02 03:04:05")]), what);
        show(&db, uid, "saved");
        refresh(&db, uid, -5, vec![game(uid, &real("2024-06-01 03:04:05", uid, -5, 1), "Cool Steel", 3, "2024-06-01 03:04:05")], "2024-06-02 03:04:05");
        show(&db, uid, "after the first refresh");
    }
    // A time months ahead.
    let f = Folder::new("zf");
    let db = open(&f);
    let ahead = new::clock::format(new::clock::utc_now() + 300 * 86_400);
    import(&db, &uigf_of("a", UID, 8, &[row("1", "Raven Bow", 3, &ahead)]), "a pull made in 300 days");
    show(&db, UID, "saved");
}

/// History 29106 by hand: two files that count from 1, with a new item each calls by another name.
fn two_counters() {
    let f = Folder::new("tc");
    let old = "2024-01-01 03:04:05";
    let a = [row("1", "Slingshot", 3, T), row("2", "Slingshot", 3, T), row("3", "Brand New Blade", 4, T)];
    let b = [row("1", "Cool Steel", 3, old), row("2", "Slingshot", 3, T), row("3", "Slingshot", 3, T), row("4", "\u{65b0}\u{5263}", 4, T)];
    let db = open(&f);
    import(&db, &uigf_of("a", UID, 8, &a), "a file that counts from its first pull");
    show(&db, UID, "saved");
    import(&db, &uigf_of("b", UID, 8, &b), "a longer file that does the same, in another language");
    show(&db, UID, "saved");
    let mut c = new::catalog::Catalog::bundled();
    c.items.push(new::catalog::CatalogItem { game: "hk4e".into(), id: "19999".into(), name: "Brand New Blade".into(), aliases: vec!["\u{65b0}\u{5263}".into()], rarity: 4, kind: "weapon".into(), traits: Default::default(), paimon_key: None });
    db.use_catalog(Arc::new(c)).unwrap();
    show(&db, UID, "after the catalog knows it");
    import(&db, &uigf_of("a", UID, 8, &a), "the first file again");
    show(&db, UID, "after that");
}

/// Two files that count from 1, the second with item numbers: 0.8.1 puts the number of one pull on another.
fn wrong_number() {
    let f = Folder::new("wn");
    let (d1, d2) = ("2024-01-05 03:04:05", "2024-01-09 03:04:05");
    let with = |id: &str, name: &str, number: &str, rank: u8, time: &str| { let mut r = row(id, name, rank, time); r["item_id"] = number.into(); r };
    old_import(&f, &uigf_of("a", UID, 8, &[row("1", "Slingshot", 3, d2)]));
    old_import(&f, &uigf_of("b", UID, 8, &[with("1", "Jean", "10000003", 5, d1), with("2", "Slingshot", "15304", 3, d2)]));
    let db = old::db::Db::open(&f.file()).unwrap();
    for p in db.pulls_for("hk4e", UID).unwrap() { println!("  0.8.1: {} id {} name {} item {} {}\u{2605}", p.time, p.id, p.name, p.item_id, p.rank_type); }
    for a in db.list_accounts().unwrap() { println!("  0.8.1: {} pulls", a.pull_count); }
    drop(db);
    let db = open(&f);
    show(&db, UID, "after the upgrade");
    println!("  notice {:?}", db.upgrade_notice().unwrap());
}
