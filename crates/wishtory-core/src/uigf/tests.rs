use super::{export::BACKUP_SECTION, *};
use crate::{
    catalog::{BannerSet, Catalog},
    db::Db,
    error::AppError,
    models::{Game, Pull},
};
use serde_json::{Value, json};
use std::sync::{Arc, LazyLock};

/// A database in a folder of its own, which goes when the test is over.
pub(super) struct TempDb {
    /// `None` only while the folder is removed.
    db: Option<Db>,
    folder: std::path::PathBuf,
}

impl std::ops::Deref for TempDb {
    type Target = Db;

    fn deref(&self) -> &Db {
        self.db.as_ref().unwrap()
    }
}

impl Drop for TempDb {
    fn drop(&mut self) {
        self.db = None; // Windows removes no file that is open
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// Reads a file with the list of banners this version comes with.
pub(crate) fn import(db: &Db, text: &str) -> Result<ImportSummary, AppError> {
    static BANNERS: LazyLock<BannerSet> = LazyLock::new(BannerSet::bundled);
    super::import(db, &BANNERS, text)
}

pub(super) fn temp_db(name: &str) -> TempDb {
    temp_db_with(name, Arc::new(Catalog::bundled()))
}

/// One account too large to bring back from JSON. Compare even the rows left out of the counters.
fn restore_all_pulls(db: &Db, uid: &str, expected: usize) {
    let game = Game::Hk4e;
    db.set_nickname(game, uid, "旅人").unwrap();
    let saved = db.load(game, uid).unwrap().unwrap();
    assert_eq!(saved.pulls.len(), expected);
    let counted = saved.pulls.iter().filter(|p| !p.maybe_twice).count();
    let copy = db.create_safety_copy().unwrap();
    assert_eq!(copy.pulls, Some(u32::try_from(counted).unwrap()));
    assert_eq!(db.clear_all_history().unwrap(), expected);
    db.restore_safety_copy(&copy.id).unwrap();
    let accounts = db.list_accounts().unwrap();
    assert_eq!(accounts.len(), 1);
    let account = &accounts[0];
    assert_eq!(
        (account.game, account.uid.as_str(), account.timezone),
        (game, uid, 8)
    );
    assert_eq!(account.nickname, "旅人");
    assert_eq!(account.pull_count, i64::try_from(counted).unwrap());
    let restored = db.load(game, uid).unwrap().unwrap();
    assert_eq!(restored.pulls.len(), expected);
    for (old, new) in saved.pulls.iter().zip(&restored.pulls) {
        assert_eq!(old.id, new.id);
        assert_eq!(old.time, new.time);
        assert_eq!((old.source, old.maybe_twice), (new.source, new.maybe_twice));
        assert_eq!(saved.items[old.item], restored.items[new.item]);
    }
}

fn temp_db_with(name: &str, catalog: Arc<Catalog>) -> TempDb {
    let folder = std::env::temp_dir().join(format!("wishtory-uigf-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let db = Some(Db::open_with(&folder.join("wishtory.db"), catalog).unwrap());
    TempDb { db, folder }
}

fn pull(id: &str, gt: &str, rank: u8) -> Pull {
    Pull {
        id: id.into(),
        game: "hk4e".into(),
        uid: "800000001".into(),
        gacha_type: gt.into(),
        gacha_id: String::new(),
        item_id: "10000003".into(),
        name: "Jean".into(),
        item_type: "Character".into(),
        rank_type: rank,
        time: "2024-01-01 10:00:00".into(),
        lang: "en-us".into(),
        count: 1,
    }
}

fn exported(db: &Db, format: ExportFormat, game: Game, uid: &str) -> Value {
    serde_json::from_str(&export(db, format, Some(game), Some(uid)).unwrap().0).unwrap()
}

fn v4(game: &str, uid: &str, rows: &Value) -> String {
    json!({
        "info": {"export_timestamp": 1, "export_app": "f", "export_app_version": "1", "version": "v4.2"},
        game: [{"uid": uid, "lang": "en-us", "list": rows}]
    })
    .to_string()
}

fn wish_types(db: &Db, game: &str, uid: &str) -> Vec<String> {
    db.pulls_for(game, uid)
        .unwrap()
        .into_iter()
        .map(|p| p.gacha_type)
        .collect()
}

#[test]
fn export_formats_are_named_once_and_unknown_names_are_refused() {
    let read = |name: &str| serde_json::from_value::<ExportFormat>(Value::from(name));
    for (name, format) in [
        ("uigf4", ExportFormat::Uigf4),
        ("uigf3", ExportFormat::Uigf3),
        ("srgf1", ExportFormat::Srgf1),
        ("paimon", ExportFormat::Paimon),
    ] {
        assert_eq!(read(name).unwrap(), format);
    }
    for bad in ["", "UIGF4", "csv", "uigf4 "] {
        assert!(read(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn single_account_formats_refuse_the_wrong_game_and_several_accounts() {
    let db = temp_db("single-format");
    db.merge("hk4e", "800000001", 8, &[pull("1", "301", 5)])
        .unwrap();
    let one = |format| export(&db, format, Some(Game::Hk4e), Some("800000001"));
    assert!(one(ExportFormat::Uigf3).is_ok());
    let wrong = one(ExportFormat::Srgf1).unwrap_err().to_string();
    assert!(
        wrong.contains("exactly one Honkai: Star Rail account"),
        "{wrong}"
    );
    db.merge("hk4e", "800000002", 8, &[pull("1", "301", 5)])
        .unwrap();
    assert!(export(&db, ExportFormat::Uigf3, Some(Game::Hk4e), None).is_err());
}

#[test]
fn backups_carry_nicknames_but_standard_exports_do_not() {
    let a = temp_db("nick-a");
    a.merge("hk4e", "800000001", 8, &[pull("1", "301", 5)])
        .unwrap();
    a.set_nickname(Game::Hk4e, "800000001", "Lumine").unwrap();

    // The standard export has no place for a nickname and must not leak it.
    let plain = export(&a, ExportFormat::Uigf4, None, None).unwrap().0;
    assert!(!plain.contains("Lumine") && !plain.contains(&format!("\"{BACKUP_SECTION}\"")));

    let backup = export_backup(&a, &Catalog::bundled()).unwrap();
    assert!(backup.contains("Lumine"));
    // It is still a UIGF file the importer reads.
    let b = temp_db("nick-b");
    let s = import(&b, &backup).unwrap();
    assert_eq!((s.accounts, s.added), (1, 1));
    let nick = |db: &Db| db.list_accounts().unwrap()[0].nickname.clone();
    assert_eq!(nick(&b), "Lumine");

    // Restoring again changes nothing, and never replaces a nickname chosen here. A nickname that comes alone can be
    // undone like everything else a file brings.
    b.set_nickname(Game::Hk4e, "800000001", "").unwrap();
    let copy = import(&b, &backup).unwrap().safety_copy_id.unwrap();
    assert_eq!(nick(&b), "Lumine");
    b.undo_import(&copy).unwrap();
    assert_eq!(nick(&b), "");
    b.set_nickname(Game::Hk4e, "800000001", "Mine").unwrap();
    assert_eq!(import(&b, &backup).unwrap().safety_copy_id, None);
    assert_eq!(nick(&b), "Mine");
}

#[test]
fn restore_ignores_bad_nicknames_and_files_that_are_not_backups() {
    let db = temp_db("nick-bad");
    db.merge("hk4e", "800000001", 8, &[pull("1", "301", 5)])
        .unwrap();
    let mut file: Value =
        serde_json::from_str(&export(&db, ExportFormat::Uigf4, None, None).unwrap().0).unwrap();
    import(&db, &file.to_string()).unwrap();
    for section in [
        json!({"nicknames": [
            {"game": "hk4e", "uid": "800000001", "nickname": "evil\u{202E}name"},
            {"game": "hk4e", "uid": "123", "nickname": "No such account"},
            {"game": "hk4e", "uid": "800000001", "nickname": ""}]}),
        json!(5),
        json!({"nicknames": "x"}),
        Value::Null,
    ] {
        file[BACKUP_SECTION] = section;
        let summary = import(&db, &file.to_string()).unwrap();
        assert_eq!((summary.accounts, summary.added), (1, 0));
        assert_eq!(summary.safety_copy_id, None, "nothing changed");
        assert_eq!(db.list_accounts().unwrap()[0].nickname, "");
    }
}

#[test]
fn uigf4_roundtrip_is_idempotent() {
    let a = temp_db("a");
    a.merge(
        "hk4e",
        "800000001",
        8,
        &[pull("1", "301", 5), pull("2", "400", 5)],
    )
    .unwrap();
    let json = export(&a, ExportFormat::Uigf4, None, None).unwrap().0;
    let b = temp_db("b");
    let s = import(&b, &json).unwrap();
    assert_eq!((s.accounts, s.added), (1, 2));
    assert_eq!(
        import(&b, &json).unwrap().added,
        0,
        "re-import must not duplicate"
    );
    assert!(json.contains("\"uigf_gacha_type\": \"301\""));
}

const UIGF3: &str = r#"{"info":{"uid":"800000002","lang":"en-us","uigf_version":"v3.0","region_time_zone":-5},
        "list":[{"gacha_type":"301","item_id":"1","count":"1","time":"2024-01-01 00:00:00","name":"X","item_type":"Weapon","rank_type":"4","id":"9","uigf_gacha_type":"301"}]}"#;
const SRGF: &str = r#"{"info":{"uid":"100000001","lang":"en-us","region_time_zone":8,"srgf_version":"v1.0"},
        "list":[{"gacha_id":"1","gacha_type":"11","item_id":"1","time":"2024-01-01 00:00:00","name":"Y","item_type":"Character","rank_type":"5","id":"7","count":"1"}]}"#;
const UIGF2: &str = r#"{"info":{"uid":"800000009","lang":"en-us","export_timestamp":1700000000,
        "export_app":"Paimon Wish Converter","export_app_version":"1.0.0","uigf_version":"v2.2"},
        "list":[{"gacha_type":"400","uigf_gacha_type":"301","count":"1",
        "time":"2024-01-05 03:04:05","name":"Jean","item_type":"Character","rank_type":"5","id":"1665723900010000001"}]}"#;

#[test]
fn imports_legacy_uigf3_and_srgf() {
    let db = temp_db("legacy");
    assert_eq!(import(&db, UIGF3).unwrap().added, 1);
    assert_eq!(import(&db, SRGF).unwrap().added, 1);
    for bad in ["{\"info\":{}}", "{}", "x", r#"{"info":{"version":"v4.0"}}"#] {
        assert!(import(&db, bad).is_err(), "{bad}");
    }
    // The older formats come out as they went in.
    let back = exported(&db, ExportFormat::Srgf1, Game::Hkrpg, "100000001");
    assert_eq!(back["info"]["srgf_version"], "v1.0");
    assert_eq!(back["list"][0]["gacha_id"], "1");
    assert_eq!(back["list"][0]["rank_type"], "5");
}

#[test]
fn imports_paimon_moe_uigf_v22_export_and_exports_compatible_v3() {
    // Shape emitted by Paimon.moe's published UIGF converter: a legacy `info` block
    // (`uigf_version`) and a flat list with string count/rank fields.
    let db = temp_db("paimon-v22");
    let imported = import(&db, UIGF2).unwrap();
    assert_eq!((imported.accounts, imported.added), (1, 1));
    let pulls = db.pulls_for("hk4e", "800000009").unwrap();
    assert_eq!(
        (pulls[0].gacha_type.as_str(), pulls[0].rank_type),
        ("400", 5)
    );
    assert_eq!(pulls[0].name, "Jean");
    let value = exported(&db, ExportFormat::Uigf3, Game::Hk4e, "800000009");
    assert_eq!(value["info"]["uigf_version"], "v3.0");
    assert_eq!(value["list"][0]["uigf_gacha_type"], "301");
}

// ---- Paimon.moe's own backup ----

const PAIMON: &str = r#"{"wish-uid":"800000009","locale":"en-us",
  "wish-counter-character-event":{"total":5,"legendary":0,"rare":2,"pulls":[
    {"type":"weapon","code":"301","id":"cool_steel","time":"2024-01-05 03:04:05","pity":1},
    {"type":"character","code":"400","id":"albedo","time":"2024-01-05 03:05:05","pity":2},
    {"type":"character","code":"301","id":"amber","time":"2024-01-05 03:06:05","pity":3},
    {"type":"weapon","code":"301","id":"cool_steel","time":"2024-01-05 03:07:05","pity":1},
    {"type":"character","code":"301","id":"albedo","time":"2024-01-05 03:07:05","pity":3}]}}"#;

/// The same samples the format-specific tests read, plus a multi-game export.
pub(crate) fn samples() -> [(&'static str, String); 6] {
    let db = temp_db("damage-source");
    for file in [UIGF3, SRGF] {
        import(&db, file).unwrap();
    }
    let row = files::row("1", "Cool Steel", 3, files::SECOND);
    [
        ("UIGF2", UIGF2.into()),
        ("UIGF3", UIGF3.into()),
        ("UIGF4", files::file_of("other", files::UID, &json!([row]))),
        ("SRGF", SRGF.into()),
        ("Paimon", PAIMON.into()),
        (
            "Wishtory",
            export(&db, ExportFormat::Uigf4, None, None).unwrap().0,
        ),
    ]
}

#[test]
fn imports_native_paimon_backup_and_roundtrips_the_wish_collections() {
    let from = temp_db("native-paimon-a");
    let imported = import(&from, PAIMON).unwrap();
    assert_eq!(
        (imported.accounts, imported.added, imported.skipped),
        (1, 5, 0)
    );
    let rows = from.pulls_for("hk4e", "800000009").unwrap();
    assert_eq!(
        rows.iter().map(|p| p.rank_type).collect::<Vec<_>>(),
        vec![3, 5, 4, 3, 5],
        "pulls sharing a timestamp keep the order of the backup"
    );
    assert_eq!(rows[1].name, "Albedo");
    assert_eq!(import(&from, PAIMON).unwrap().added, 0);

    // Every number of the collection comes back as Paimon.moe counts it.
    let out = exported(&from, ExportFormat::Paimon, Game::Hk4e, "800000009");
    let source: Value = serde_json::from_str(PAIMON).unwrap();
    assert_eq!(out["wish-uid"], "800000009");
    assert_eq!(
        out["wish-counter-character-event"],
        source["wish-counter-character-event"]
    );

    let to = temp_db("native-paimon-b");
    assert_eq!(import(&to, &out.to_string()).unwrap().added, 5);
    assert_eq!(to.pulls_for("hk4e", "800000009").unwrap().len(), 5);
}

#[test]
fn a_paimon_export_counts_pulls_since_the_last_five_and_four_star() {
    // 3★, 3★, 5★, 3★ gives the 5★ a pity of 3 and leaves the counters at 1 and 4.
    let db = temp_db("paimon-counters");
    let at = |id: &str, rank: u8, item: &str, second: u32| {
        let mut p = pull(id, "301", rank);
        (p.item_id, p.name) = (item.into(), String::new());
        p.time = format!("2024-01-01 10:00:{second:02}");
        p
    };
    db.merge(
        "hk4e",
        "800000001",
        8,
        &[
            at("1", 3, "11301", 1),
            at("2", 3, "11301", 2),
            at("3", 5, "10000003", 3),
            at("4", 3, "11301", 4),
        ],
    )
    .unwrap();
    let out = exported(&db, ExportFormat::Paimon, Game::Hk4e, "800000001");
    let wish = &out["wish-counter-character-event"];
    assert_eq!(wish["pulls"][2]["pity"], 3);
    assert_eq!(
        (&wish["total"], &wish["legendary"], &wish["rare"]),
        (&json!(4), &json!(1), &json!(4))
    );
}

#[test]
fn native_paimon_import_and_live_refresh_do_not_duplicate_same_pull() {
    let db = temp_db("paimon-live");
    let source = r#"{"wish-uid":"800000009","locale":"en-us",
      "wish-counter-character-event":{"pulls":[
        {"type":"character","code":"301","id":"jean","time":"2024-01-05 03:04:05","pity":78}]}}"#;
    assert_eq!(import(&db, source).unwrap().added, 1);

    let mut refreshed = pull("1665723900010000001", "301", 5);
    refreshed.item_id.clear(); // The live HoYoverse record omits this field.
    refreshed.time = "2024-01-05 03:04:05".into();
    assert_eq!(db.merge("hk4e", "800000009", 8, &[refreshed]).unwrap(), 0);
    let rows = db.pulls_for("hk4e", "800000009").unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, "1665723900010000001", "the real id wins");
}

#[test]
fn a_paimon_file_then_a_sync_then_the_same_file_again_saves_every_pull_once() {
    // For a game that runs in Japanese, with pulls on the second character banner.
    let db = temp_db("paimon-sync-paimon");
    let file = r#"{"wish-uid":"800000009","locale":"ja",
      "wish-counter-character-event":{"pulls":[
        {"type":"weapon","code":"301","id":"cool_steel","time":"2024-01-05 03:04:05","pity":1},
        {"type":"weapon","code":"301","id":"cool_steel","time":"2024-01-05 03:04:05","pity":1},
        {"type":"character","code":"301","id":"jean","time":"2024-01-05 03:04:05","pity":3},
        {"type":"character","id":"amber","time":"2024-01-05 03:05:05","pity":4}]}}"#;
    assert_eq!(import(&db, file).unwrap().added, 4);
    let live = |n: u32, name: &str, rank: u8, wish: &str, time: &str| {
        let mut p = pull(&format!("17043950450000000{n:02}"), wish, rank);
        (p.item_id, p.name, p.lang) = (String::new(), name.into(), "ja-jp".into());
        p.time = time.into();
        p
    };
    let sync = [
        live(5, "冷刃", 3, "301", "2024-01-06 03:04:05"),
        live(4, "アンバー", 4, "400", "2024-01-05 03:05:05"),
        live(3, "ジン", 5, "301", "2024-01-05 03:04:05"),
        live(2, "冷刃", 3, "301", "2024-01-05 03:04:05"),
        live(1, "冷刃", 3, "301", "2024-01-05 03:04:05"),
    ];
    assert_eq!(db.merge("hk4e", "800000009", 8, &sync).unwrap(), 1);
    assert_eq!(import(&db, file).unwrap().added, 0);
    assert_eq!(db.merge("hk4e", "800000009", 8, &sync).unwrap(), 0);
    let ids: Vec<String> = db
        .pulls_for("hk4e", "800000009")
        .unwrap()
        .into_iter()
        .map(|p| p.id)
        .collect();
    let expected: Vec<String> = sync.iter().rev().map(|p| p.id.clone()).collect();
    assert_eq!(ids, expected);
}

#[test]
fn paimon_export_maps_english_api_item_names_to_native_keys() {
    let db = temp_db("paimon-api-name-export");
    db.merge("hk4e", "800000001", 8, &[pull("987654321", "301", 5)])
        .unwrap();
    let out = exported(&db, ExportFormat::Paimon, Game::Hk4e, "800000001");
    let row = &out["wish-counter-character-event"]["pulls"][0];
    assert_eq!(row["id"], "jean");
    assert_eq!(row["type"], "character");
}

#[test]
fn an_unknown_item_of_a_paimon_file_is_saved_with_the_rarity_its_counters_show() {
    // Leaving the row out would make every later pity one too small.
    let db = temp_db("paimon-unknown");
    let source = r#"{"wish-uid":"800000010","wish-counter-character-event":{"pulls":[
      {"type":"weapon","code":"301","id":"cool_steel","time":"2024-01-05 03:04:01","pity":1},
      {"type":"weapon","code":"301","id":"cool_steel","time":"2024-01-05 03:04:02","pity":1},
      {"type":"character","code":"301","id":"brand_new_five_star","time":"2024-01-05 03:04:03","pity":3},
      {"type":"weapon","code":"301","id":"cool_steel","time":"2024-01-05 03:04:04","pity":1},
      {"type":"character","code":"301","id":"jean","time":"2024-01-05 03:04:05","pity":2}]}}"#;
    let result = import(&db, source).unwrap();
    assert_eq!((result.added, result.skipped), (5, 0));
    assert_eq!(result.warnings.len(), 1);
    assert!(
        result.warnings[0].contains("Brand New Five Star"),
        "{:?}",
        result.warnings
    );
    let rows = db.pulls_for("hk4e", "800000010").unwrap();
    assert_eq!(
        rows.iter().map(|p| p.rank_type).collect::<Vec<_>>(),
        [3, 3, 5, 3, 5]
    );
    // It goes back to Paimon.moe under the key it came with, and the counters stay right.
    let out = exported(&db, ExportFormat::Paimon, Game::Hk4e, "800000010");
    let pulls = &out["wish-counter-character-event"]["pulls"];
    assert_eq!(pulls[2]["id"], "brand_new_five_star");
    assert_eq!(pulls[4]["pity"], 2);
}

#[test]
fn an_item_paimon_moe_cannot_name_does_not_stop_the_export() {
    let db = temp_db("paimon-unmappable");
    let mut odd = pull("1", "301", 4);
    (odd.item_id, odd.name) = (String::new(), "Something Nobody Knows".into());
    odd.time = "2024-01-01 09:00:00".into();
    db.merge("hk4e", "800000001", 8, &[odd.clone(), pull("2", "301", 5)])
        .unwrap();
    let (text, summary) = export(
        &db,
        ExportFormat::Paimon,
        Some(Game::Hk4e),
        Some("800000001"),
    )
    .unwrap();
    assert_eq!(
        (summary.pulls, summary.left_out),
        (1, 1),
        "the person is told"
    );
    let out: Value = serde_json::from_str(&text).unwrap();
    let wish = &out["wish-counter-character-event"];
    assert_eq!(wish["pulls"].as_array().unwrap().len(), 1);
    assert_eq!(wish["pulls"][0]["pity"], 2, "the pull before it is counted");

    let empty = temp_db("paimon-unmappable-only");
    empty.merge("hk4e", "800000001", 8, &[odd]).unwrap();
    assert!(export(&empty, ExportFormat::Paimon, None, None).is_err());
}

#[test]
fn a_newer_catalog_maps_new_paimon_keys_for_import_and_export() {
    let catalog = Catalog::parse_and_validate(br#"{"schema_version":1,"catalog_version":2,"generated_at":"2026-10-24T00:00:00Z","items":[{"game":"hk4e","id":"10000077","name":"Future Blade","aliases":[],"rarity":5,"kind":"weapon","traits":{},"paimon_key":"future_blade"}]}"#).unwrap();
    let db = temp_db_with("paimon-live-catalog", Arc::new(catalog));
    let source = r#"{"wish-uid":"800000011","wish-counter-standard":{"pulls":[{"type":"weapon","code":"200","id":"future_blade","time":"2024-01-05 03:04:05","pity":1}]}}"#;
    let summary = import(&db, source).unwrap();
    assert_eq!((summary.added, summary.warnings.len()), (1, 0));
    let row = &db.pulls_for("hk4e", "800000011").unwrap()[0];
    assert_eq!((row.name.as_str(), row.rank_type), ("Future Blade", 5));
    let out = exported(&db, ExportFormat::Paimon, Game::Hk4e, "800000011");
    assert_eq!(
        out["wish-counter-standard"]["pulls"][0]["id"],
        "future_blade"
    );
}

#[test]
fn native_paimon_catalog_covers_missing_weapon_keys_from_real_backup() {
    // These keys were found in a real Paimon.moe backup. Keep a small, identifier-only fixture here so future
    // catalog edits don't silently drop them.
    let keys = [
        ("sharpshooters_oath", 3, "weapon"),
        ("dragons_bane", 4, "weapon"),
        ("lions_roar", 4, "weapon"),
        ("flower-wreathed_feathers", 4, "weapon"),
        ("moonweavers_dawn", 4, "weapon"),
        ("amos_bow", 5, "weapon"),
        ("primordial_jade_winged-spear", 5, "weapon"),
        ("the_dockhands_assistant", 4, "weapon"),
        ("astral_vultures_crimson_plumage", 5, "weapon"),
        ("cranes_echoing_call", 5, "weapon"),
        ("kaguras_verity", 5, "weapon"),
        ("key_of_khaj-nisut", 5, "weapon"),
        ("mouuns_moon", 4, "weapon"),
        ("nocturnes_curtain_call", 5, "weapon"),
        ("sacrificers_staff", 4, "weapon"),
        ("xiphos_moonlight", 4, "weapon"),
    ];
    for (id, rarity, kind) in keys {
        assert_eq!(
            crate::paimon_items::lookup(id).map(|(_, r, k)| (r, k)),
            Some((rarity, kind)),
            "{id}"
        );
    }
}

#[test]
fn a_paimon_account_without_a_valid_uid_is_reported_and_the_others_are_read() {
    let db = temp_db("paimon-accounts");
    let row = r#"{"pulls":[{"type":"character","code":"301","id":"jean","time":"2024-01-05 03:04:05","pity":1}]}"#;
    let source = format!(
        r#"{{"accounts":"main,alt,old","wish-uid":"abc","wish-counter-character-event":{row},
          "alt-wish-uid":"600000001","alt-wish-counter-character-event":{row},"old-wish-uid":"700000001"}}"#
    );
    let summary = import(&db, &source).unwrap();
    assert_eq!(
        (summary.accounts, summary.added, summary.skipped),
        (1, 1, 1)
    );
    assert!(summary.warnings[0].contains("no valid UID"));
    let accounts = db.list_accounts().unwrap();
    assert_eq!(accounts.len(), 1);
    assert_eq!(
        (accounts[0].uid.as_str(), accounts[0].timezone),
        ("600000001", -5)
    );
}

// ---- Zenless ----

#[test]
fn uigf4_preserves_zenless_channel_types_and_item_data() {
    let db = temp_db("nap-roundtrip");
    let source = r#"{"info":{"export_timestamp":1700000000,"export_app":"fixture","export_app_version":"1","version":"v4.2"},
      "nap":[{"uid":"1000000012","timezone":8,"lang":"en-us","list":[
        {"gacha_id":"2001","gacha_type":"2","item_id":"1181","count":"1","time":"2024-01-05 03:04:05","name":"Grace","item_type":"Agent","rank_type":"4","id":"1234567890123456789"},
        {"gacha_id":"3001","gacha_type":"5","item_id":"2001","count":"1","time":"2024-01-05 03:05:05","name":"Bangboo","item_type":"Bangboo","rank_type":"3","id":"1234567890123456790"}]}]}"#;
    assert_eq!(import(&db, source).unwrap().added, 2);
    let stored = db.pulls_for("nap", "1000000012").unwrap();
    assert_eq!((stored[0].rank_type, stored[1].rank_type), (5, 4));
    let encoded = exported(&db, ExportFormat::Uigf4, Game::Nap, "1000000012");
    let rows = encoded["nap"][0]["list"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["gacha_type"], "2");
    assert_eq!(rows[1]["gacha_type"], "5");
    assert_eq!(rows[0]["id"], "1234567890123456789");
    assert_eq!(
        (rows[0]["rank_type"].as_str(), rows[1]["rank_type"].as_str()),
        (Some("4"), Some("3")),
        "Zenless counts its ranks 2, 3, 4"
    );
}

#[test]
fn zenless_files_on_either_rank_scale_give_the_same_ranks() {
    // Anby (1011) is A-rank, Soldier 11 (1041) S-rank, 12001 a B-rank W-Engine nobody has to know.
    let rows = |ranks: [&str; 2]| {
        let row = |id: &str, item: &str, name: &str, rank: &str| {
            json!({"gacha_id": "1", "gacha_type": "2", "item_id": item, "name": name, "rank_type": rank,
                   "time": format!("2024-08-05 03:04:0{id}"), "id": id})
        };
        json!([
            row("1", "1011", "Anby", ranks[0]),
            row("2", "1041", "Soldier 11", ranks[1])
        ])
    };
    for (tag, ranks) in [("low", ["3", "4"]), ("high", ["4", "5"])] {
        let db = temp_db(&format!("nap-scale-{tag}"));
        import(&db, &v4("nap", "1000000012", &rows(ranks))).unwrap();
        let found: Vec<u8> = db
            .pulls_for("nap", "1000000012")
            .unwrap()
            .iter()
            .map(|p| p.rank_type)
            .collect();
        assert_eq!(found, [4, 5], "{tag}");
    }
    // One list of the second scale without an S-rank: the catalog decides.
    let db = temp_db("nap-scale-one");
    let one = json!([{"gacha_id": "1", "gacha_type": "2", "item_id": "1011", "name": "Anby", "rank_type": "4",
                      "time": "2024-08-05 03:04:05", "id": "1"}]);
    import(&db, &v4("nap", "1000000012", &one)).unwrap();
    assert_eq!(db.pulls_for("nap", "1000000012").unwrap()[0].rank_type, 4);
}

#[test]
fn rescreening_and_reverberation_survive_an_export_and_import_of_our_own_file() {
    let nap = |id: &str, gacha_type: &str| {
        json!({"gacha_id": "x", "gacha_type": gacha_type, "item_id": "1401", "count": "1", "name": "Alice",
               "time": format!("2026-08-20 03:00:0{id}"), "item_type": "Agent", "rank_type": "4", "id": id})
    };
    let db = temp_db("nap-rerun-source");
    // A raw 102 / 103 (as a tool that kept the channel numbers would write) is accepted too.
    let source = json!([nap("1", "2"), nap("2", "102"), nap("3", "103")]);
    import(&db, &v4("nap", "1000000012", &source)).unwrap();
    assert_eq!(wish_types(&db, "nap", "1000000012"), ["2", "102", "103"]);

    // The export stays valid UIGF 4 (only 1, 2, 3, 5) and carries the real channel on the side.
    let text = exported(&db, ExportFormat::Uigf4, Game::Nap, "1000000012");
    let rows = text["nap"][0]["list"].as_array().unwrap();
    let types: Vec<_> = rows
        .iter()
        .map(|r| r["gacha_type"].as_str().unwrap())
        .collect();
    assert_eq!(types, ["2", "2", "3"]);
    assert!(rows[0].get("wishtory_gacha_type").is_none());
    assert_eq!(rows[1]["wishtory_gacha_type"], "102");
    assert_eq!(rows[2]["wishtory_gacha_type"], "103");

    // Importing that file again restores the channels exactly.
    let again = temp_db("nap-rerun-restore");
    import(&again, &text.to_string()).unwrap();
    assert_eq!(wish_types(&again, "nap", "1000000012"), ["2", "102", "103"]);
}

#[test]
fn a_file_from_another_tool_stays_on_the_ordinary_channels() {
    // Without the extra field there is nothing to tell Rescreening from the Exclusive Channel,
    // and a mismatching hint is ignored.
    let db = temp_db("nap-rerun-foreign");
    let source = json!([
        {"gacha_id":"x","gacha_type":"2","item_id":"1","count":"1","time":"2026-08-20 03:00:00","name":"A","item_type":"Agent","rank_type":"3","id":"1"},
        {"gacha_id":"x","gacha_type":"3","wishtory_gacha_type":"102","item_id":"1","count":"1","time":"2026-08-20 03:00:01","name":"B","item_type":"W-Engine","rank_type":"3","id":"2"}]);
    import(&db, &v4("nap", "1000000012", &source)).unwrap();
    assert_eq!(wish_types(&db, "nap", "1000000012"), ["2", "3"]);
}

// ---- Times, zones and languages ----

#[test]
fn a_time_with_a_zone_is_converted_and_one_without_is_the_servers() {
    let db = temp_db("times");
    let row = |id: &str, time: &str| json!({"id": id, "time": time, "rank_type": "3", "gacha_type": "301", "name": "Slingshot"});
    let rows = json!([
        row("1", "2024-01-05T03:04:05Z"),
        row("2", "2024-01-05 03:04:05+08:00"),
        row("3", "2024-1-5 3:04:05"),
        row("4", "2024-01-05"),
        row("5", "1/5/24"),
        row("6", "2024-13-45 03:04:05"),
    ]);
    let summary = import(&db, &v4("hk4e", "600000001", &rows)).unwrap();
    assert_eq!(
        (summary.added, summary.skipped, summary.warnings.len()),
        (3, 3, 1)
    );
    let times: Vec<(String, String)> = db
        .pulls_for("hk4e", "600000001")
        .unwrap()
        .into_iter()
        .map(|p| (p.id, p.time))
        .collect();
    let of = |id: &str| times.iter().find(|(i, _)| i == id).unwrap().1.clone();
    // 600000001 plays in America, five hours behind UTC.
    assert_eq!(of("1"), "2024-01-04 22:04:05");
    assert_eq!(of("2"), "2024-01-04 14:04:05");
    assert_eq!(of("3"), "2024-01-05 03:04:05");
}

#[test]
fn a_file_without_a_time_zone_uses_the_account_then_the_region_of_the_uid() {
    // Zenless UIDs name their region too.
    let rows = json!([{"gacha_id": "1", "gacha_type": "2", "item_id": "1041", "rank_type": "4", "name": "",
                       "time": "2024-08-05 03:04:05", "id": "1"}]);
    for (uid, zone) in [
        ("1000000012", -5),
        ("1500000012", 1),
        ("1300000012", 8),
        ("1700000012", 8),
        ("10000012", 8),
    ] {
        let db = temp_db(&format!("zone-{uid}"));
        import(&db, &v4("nap", uid, &rows)).unwrap();
        assert_eq!(db.list_accounts().unwrap()[0].timezone, zone, "{uid}");
    }
    // What the server said about this account is not forgotten.
    let db = temp_db("zone-known");
    db.merge("nap", "1000000012", 8, &[pull("9", "2", 5)])
        .unwrap();
    import(&db, &v4("nap", "1000000012", &rows)).unwrap();
    assert_eq!(db.list_accounts().unwrap()[0].timezone, 8);
}

#[test]
fn only_time_zones_that_exist_are_taken_from_a_file() {
    let stated_zone = |about: Value| {
        let text = about.to_string();
        let about = part::Part::of_file(&text).unwrap();
        import::stated_zone(&about.fields(&import::ABOUT))
    };
    assert_eq!(stated_zone(json!({"timezone": "-5"})), Some(-5));
    assert_eq!(stated_zone(json!({"region_time_zone": 1})), Some(1));
    assert_eq!(stated_zone(json!({})), None);
    // Out-of-range and wrapped-around values are ignored instead of being truncated.
    assert_eq!(stated_zone(json!({"timezone": 4_294_967_304_i64})), None);
    assert_eq!(stated_zone(json!({"timezone": 99})), None);
    assert_eq!(stated_zone(json!({"timezone": "-13"})), None);
    assert_eq!(stated_zone(json!({"timezone": 14})), Some(14));
    assert_eq!(Game::Hk4e.server_zone("600000001"), -5);
    assert_eq!(Game::Hkrpg.server_zone("700000001"), 1);
    assert_eq!(Game::Hk4e.server_zone("800000001"), 8);
    assert_eq!(Game::Hk4e.server_zone("1800000001"), 8);
}

#[test]
fn languages_are_mapped_into_the_uigf_list() {
    assert_eq!(normalize_lang("EN_US"), "en-us");
    assert_eq!(normalize_lang("en"), "en-us");
    assert_eq!(normalize_lang("ja"), "ja-jp");
    assert_eq!(normalize_lang("klingon"), "en-us");
}

// ---- What a file may leave out ----

#[test]
fn v4_import_fills_name_kind_and_rank_from_the_item_id() {
    // UIGF v4 makes name, item_type and rank_type optional.
    let db = temp_db("v4-optional");
    let row = |id: &str, item: &str| json!({"gacha_type": "301", "uigf_gacha_type": "301", "item_id": item, "time": "2024-01-05 03:04:05", "id": id});
    let rows = json!([
        row("1", "10000003"),
        row("2", "11301"),
        row("3", "10999999")
    ]);
    let summary = import(&db, &v4("hk4e", "800000001", &rows)).unwrap();
    assert_eq!(
        (summary.accounts, summary.added, summary.skipped),
        (1, 3, 0)
    );
    assert!(
        summary.warnings[0].contains("how rare the item is: 10999999"),
        "{:?}",
        summary.warnings
    );
    let found = db.pulls_for("hk4e", "800000001").unwrap();
    assert_eq!(
        (
            found[0].name.as_str(),
            found[0].item_type.as_str(),
            found[0].rank_type
        ),
        ("Jean", "Character", 5)
    );
    assert_eq!(
        (
            found[1].name.as_str(),
            found[1].item_type.as_str(),
            found[1].rank_type
        ),
        ("Cool Steel", "Weapon", 3)
    );
}

#[test]
fn v4_import_reads_numbers_where_text_belongs() {
    let db = temp_db("v4-numbers");
    let file = r#"{"info":{"export_timestamp":"1700000000","export_app":"x","export_app_version":"1","version":"v4.2"},
      "hkrpg":[{"uid":700000005,"timezone":"1","list":[
        {"gacha_id":1,"gacha_type":11,"item_id":1003,"time":"2024-1-5 3:04:05","id":100,"rank_type":5}]}]}"#;
    let s = import(&db, file).unwrap();
    assert_eq!((s.accounts, s.added, s.skipped), (1, 1, 0));
    let rows = db.pulls_for("hkrpg", "700000005").unwrap();
    assert_eq!(rows[0].time, "2024-01-05 03:04:05");
    assert_eq!(rows[0].name, "Himeko");
    assert_eq!(db.list_accounts().unwrap()[0].timezone, 1);
}

#[test]
fn a_file_whose_rows_are_all_skipped_leaves_no_account() {
    let db = temp_db("all-skipped");
    let rows = json!([{"gacha_type": "301", "time": "yesterday", "id": "1"}]);
    let summary = import(&db, &v4("hk4e", "800000001", &rows)).unwrap();
    assert_eq!(
        (summary.accounts, summary.added, summary.skipped),
        (0, 0, 1)
    );
    assert!(db.list_accounts().unwrap().is_empty());
}

#[test]
fn accounts_with_an_impossible_uid_are_left_out() {
    let rows = json!([{"gacha_type": "301", "item_id": "10000003", "time": "2024-01-05 03:04:05", "id": "1"}]);
    for uid in [
        "1",
        "12345678901234",
        "8000000a1",
        "0",
        "-80000001",
        "../8000001",
    ] {
        let db = temp_db("bad-uid");
        let summary = import(&db, &v4("hk4e", uid, &rows)).unwrap();
        assert_eq!((summary.accounts, summary.skipped), (0, 1), "{uid}");
        assert!(summary.warnings[0].contains("8 to 10 digits"), "{uid}");
        assert!(db.list_accounts().unwrap().is_empty(), "{uid}");
    }
}

// ---- What an export says ----

#[test]
fn uigf4_export_only_contains_games_with_data_and_valid_types() {
    let a = temp_db("shape");
    a.merge("hkrpg", "100000001", 8, &[pull("5", "11", 4)])
        .unwrap();
    let v: Value =
        serde_json::from_str(&export(&a, ExportFormat::Uigf4, None, None).unwrap().0).unwrap();
    assert!(v.get("hk4e").is_none() && v.get("nap").is_none());
    let acc = &v["hkrpg"][0];
    assert!(acc["uid"].is_u64() && acc["timezone"].is_i64());
    assert_eq!(acc["lang"], "en-us");
    assert!(
        v["info"]["export_timestamp"].is_i64()
            && v["info"]["version"].as_str().unwrap().starts_with("v4.")
    );
    assert!(acc["list"][0]["gacha_id"].is_string() && acc["list"][0]["id"].is_string());
}

#[test]
fn a_genshin_export_carries_the_item_id_the_game_never_sends() {
    let db = temp_db("item-ids");
    let mut live = pull("1", "301", 5);
    live.item_id.clear();
    let mut translated = pull("2", "301", 5);
    (translated.item_id, translated.name) = (String::new(), "ディルック".into());
    db.merge("hk4e", "800000001", 8, &[live, translated])
        .unwrap();
    for format in [ExportFormat::Uigf4, ExportFormat::Uigf3] {
        let out = exported(&db, format, Game::Hk4e, "800000001");
        let list = if format == ExportFormat::Uigf4 {
            &out["hk4e"][0]["list"]
        } else {
            &out["list"]
        };
        assert_eq!(list[0]["item_id"], "10000003");
        assert_eq!(list[1]["item_id"], "10000016");
    }
}

#[test]
fn an_empty_history_says_what_to_do_first() {
    let db = temp_db("nothing");
    let text = export(&db, ExportFormat::Uigf4, None, None)
        .unwrap_err()
        .to_string();
    assert!(text.contains("nothing to export yet"), "{text}");
}

#[test]
fn a_legacy_uid_returns_intact_in_wishtory_but_is_not_a_paimon_account() {
    let db = temp_db("legacy-uid");
    for uid in ["old-7", "000000009"] {
        db.merge("hk4e", uid, 8, &[pull("1", "301", 5)]).unwrap();
    }
    let copy = export_backup(&db, &Catalog::bundled()).unwrap();
    let restored = temp_db("restored-legacy-uid");
    let first = import(&restored, &copy).unwrap();
    assert_eq!((first.added, first.skipped), (2, 0));
    assert_eq!(import(&restored, &copy).unwrap().added, 0);
    for uid in ["old-7", "000000009"] {
        assert_eq!(files::names(&restored, uid), ["Jean"]);
        assert!(export(&db, ExportFormat::Paimon, None, Some(uid)).is_err());
    }
}

#[test]
fn paimon_counts_wishes_it_has_no_place_for() {
    let db = temp_db("unsupported-wish");
    db.merge(
        "hk4e",
        "800000001",
        8,
        &[pull("1", "301", 5), pull("2", "999", 5)],
    )
    .unwrap();
    let (_, summary) = export(&db, ExportFormat::Paimon, None, None).unwrap();
    assert_eq!((summary.pulls, summary.left_out), (1, 1));
}

#[test]
fn too_many_accounts_for_one_game_still_export_individually() {
    let db = temp_db("export-accounts");
    let accounts = (0..=1_000)
        .map(|n| crate::db::AccountPulls {
            game: Game::Hk4e,
            uid: format!("{}", 800_000_001 + n),
            tz: 8,
            pulls: vec![pull("1", "301", 5)],
        })
        .collect::<Vec<_>>();
    assert_eq!(db.merge_many(&accounts).unwrap(), accounts.len());
    assert!(export(&db, ExportFormat::Uigf4, None, None).is_err());
    assert_eq!(
        export(&db, ExportFormat::Uigf4, None, Some("800000001"))
            .unwrap()
            .1
            .pulls,
        1
    );
}

mod claims;
mod clocks;
mod copies;
mod files;
mod limits;
mod messages;
mod text;
