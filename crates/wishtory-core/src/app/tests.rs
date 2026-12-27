use super::*;
use crate::{
    analysis::Outcome,
    db::{AccountPulls, Download, SyncMarks},
    models::Pull,
};
use std::{path::PathBuf, sync::Mutex};

struct Folder(PathBuf);

impl Folder {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!("wishtory-app-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn pull(id: &str, rank: u8, name: &str) -> Pull {
    Pull {
        id: id.into(),
        game: "hk4e".into(),
        uid: "800000001".into(),
        gacha_type: "301".into(),
        gacha_id: String::new(),
        item_id: String::new(),
        name: name.into(),
        item_type: "Character".into(),
        rank_type: rank,
        time: "2026-11-10 12:00:00".into(),
        lang: String::new(),
        count: 1,
    }
}

const UID: &str = "800000001";

#[test]
fn a_second_copy_on_the_same_data_is_refused() {
    let folder = Folder::new("lock");
    let first = App::open(&folder.0).unwrap();
    let text = App::open(&folder.0).err().unwrap().to_string();
    assert!(text.contains("already open"), "{text}");
    drop(first);
    App::open(&folder.0).unwrap();
}

#[test]
fn a_damaged_history_is_replaced_before_the_app_can_open() {
    let folder = Folder::new("way-back");
    assert!(
        App::copy_for_a_damaged_history(&folder.0)
            .unwrap()
            .is_none()
    );
    let app = App::open(&folder.0).unwrap();
    let block = AccountPulls {
        game: Game::Hk4e,
        uid: UID.into(),
        tz: 8,
        pulls: vec![pull("1762743600000000001", 3, "Cool Steel")],
    };
    let download = Download::of(&app.db, block, &SyncMarks::new());
    app.db.save_download(&download).unwrap();
    app.db.clear_all_history().unwrap();
    // Not while the app has the history open.
    let text = App::copy_for_a_damaged_history(&folder.0)
        .unwrap_err()
        .to_string();
    assert!(text.contains("already open"), "{text}");
    drop(app);
    std::fs::write(
        folder.0.join("wishtory.db"),
        "a history until the disk failed",
    )
    .unwrap();
    assert!(App::open(&folder.0).is_err());
    let copy = App::copy_for_a_damaged_history(&folder.0).unwrap().unwrap();
    assert_eq!(copy.pulls, Some(1));
    App::replace_the_damaged_history(&folder.0, &copy.id).unwrap();
    let app = App::open(&folder.0).unwrap();
    assert_eq!(app.db.list_accounts().unwrap()[0].uid, UID);
}

#[tokio::test]
async fn the_folder_of_the_safety_copies_is_only_opened_when_there_is_one() {
    let folder = Folder::new("no-copies");
    let app = App::open(&folder.0).unwrap();
    let text = app.open_safety_folder().await.unwrap_err().to_string();
    assert!(text.contains("no safety copies yet"), "{text}");
    assert_eq!(app.upgrade_notice().await.unwrap(), None);
    app.dismiss_upgrade_notice().await.unwrap();
}

#[tokio::test]
async fn a_japanese_history_from_an_older_version_has_ids_and_results_right_after_the_upgrade() {
    // No refresh, no import, only opening the app.
    let folder = Folder::new("japanese");
    std::fs::create_dir_all(&folder.0).unwrap();
    let conn = rusqlite::Connection::open(folder.0.join("wishtory.db")).unwrap();
    conn.execute_batch(
        "CREATE TABLE accounts (game TEXT NOT NULL, uid TEXT NOT NULL, nickname TEXT NOT NULL DEFAULT '',
            timezone INTEGER NOT NULL DEFAULT 8, PRIMARY KEY (game, uid));
         CREATE TABLE pulls (id TEXT NOT NULL, game TEXT NOT NULL, uid TEXT NOT NULL, gacha_type TEXT NOT NULL,
            gacha_id TEXT NOT NULL DEFAULT '', item_id TEXT NOT NULL DEFAULT '', name TEXT NOT NULL DEFAULT '',
            item_type TEXT NOT NULL DEFAULT '', rank_type INTEGER NOT NULL, time TEXT NOT NULL,
            lang TEXT NOT NULL DEFAULT '', count INTEGER NOT NULL DEFAULT 1, PRIMARY KEY (game, uid, id));
         INSERT INTO accounts VALUES ('hk4e', '800000001', '', 8);
         INSERT INTO pulls VALUES
            ('1', 'hk4e', '800000001', '301', '', '', 'ディルック', 'キャラクター', 5, '2026-11-10 12:00:00', 'ja-jp', 1),
            ('2', 'hk4e', '800000001', '301', '', '', '冷刃', '武器', 3, '2026-11-10 12:01:00', 'ja-jp', 1),
            ('3', 'hk4e', '800000001', '302', '', '', '天空の刃', '武器', 5, '2026-11-10 12:02:00', 'ja-jp', 1);
         PRAGMA user_version = 5;",
    )
    .unwrap();
    drop(conn);

    let app = App::open(&folder.0).unwrap();
    let table = app.history(Game::Hk4e, UID.into()).await.unwrap();
    let shown: Vec<(&str, &str, Option<Outcome>)> = (0..3)
        .rev()
        .map(|at| {
            let item = &table.items[table.item[at] as usize];
            (item.item_id.as_str(), item.name.as_str(), table.outcome[at])
        })
        .collect();
    assert_eq!(
        shown,
        [
            ("10000016", "Diluc", Some(Outcome::Loss)),
            ("11301", "Cool Steel", None),
            ("11502", "Skyward Blade", Some(Outcome::Loss)),
        ]
    );
    let pity = app.pity(Game::Hk4e, UID.into()).await.unwrap();
    assert_eq!(pity[0].recent_fives[0].item_id, "10000016");
    assert_eq!(pity[0].guaranteed, Some(true));
}

#[tokio::test]
async fn an_analysis_is_kept_until_its_account_changes() {
    let folder = Folder::new("kept");
    let app = App::open(&folder.0).unwrap();
    app.db
        .merge("hk4e", UID, 8, &[pull("1", 5, "Jean")])
        .unwrap();
    app.db
        .merge("hk4e", "800000002", 8, &[pull("1", 3, "Slingshot")])
        .unwrap();
    let analysis = |uid: &'static str| {
        let (banners, rules) = (app.banners.current(), app.rules.current());
        let names = app.db.names();
        let data = GameData {
            names: &names,
            banners: &banners,
            rules: &rules,
        };
        app.analyses.get(&app.db, Game::Hk4e, uid, data).unwrap()
    };
    let first = analysis(UID);
    let other = analysis("800000002");
    assert!(Arc::ptr_eq(&first, &analysis(UID)));
    app.db
        .merge("hk4e", UID, 8, &[pull("2", 3, "Slingshot")])
        .unwrap();
    let second = analysis(UID);
    assert!(!Arc::ptr_eq(&first, &second));
    assert_eq!(second.pulls.len(), 2);
    assert!(
        Arc::ptr_eq(&other, &analysis("800000002")),
        "the other account did not change"
    );
    // A nickname changes nothing that is counted.
    app.db.set_nickname(Game::Hk4e, UID, "Lumine").unwrap();
    assert!(Arc::ptr_eq(&second, &analysis(UID)));
}

#[tokio::test]
async fn an_account_that_is_gone_is_said_to_be_gone() {
    let folder = Folder::new("gone");
    let app = App::open(&folder.0).unwrap();
    app.db
        .merge("hk4e", UID, 8, &[pull("1", 5, "Jean")])
        .unwrap();
    assert_eq!(app.pity(Game::Hk4e, UID.into()).await.unwrap()[0].total, 1);
    app.delete_account(Game::Hk4e, UID.into()).await.unwrap();
    let text = app
        .pity(Game::Hk4e, UID.into())
        .await
        .unwrap_err()
        .to_string();
    assert!(text.contains("no longer saved"), "{text}");
    // Until its safety copy brings it back.
    let copies = app.list_safety_copies().await.unwrap();
    app.restore_safety_copy(copies[0].id.clone()).await.unwrap();
    assert_eq!(app.pity(Game::Hk4e, UID.into()).await.unwrap()[0].total, 1);
}

#[tokio::test]
async fn a_finished_refresh_names_the_new_five_stars() {
    let folder = Folder::new("summary");
    let app = App::open(&folder.0).unwrap();
    let save = |pulls: Vec<Pull>| {
        let block = AccountPulls {
            game: Game::Hk4e,
            uid: UID.into(),
            tz: 8,
            pulls,
        };
        let fetched = block.pulls.len();
        let download = Download::of(&app.db, block, &SyncMarks::new());
        let saved = app.db.save_download(&download).unwrap();
        Refreshed {
            game: Game::Hk4e,
            uid: UID.into(),
            fetched,
            added: saved.added,
            repeats_removed: saved.repeats_removed,
            warning: None,
            safety_copy_id: saved.safety_copy_id,
        }
    };
    let first = save(vec![pull("1", 5, "Jean")]);
    assert_eq!(app.summary(first).await.highlights.len(), 1);
    let second = save(vec![pull("2", 5, "Diluc"), pull("1", 5, "Jean")]);
    let summary = app.summary(second).await;
    assert_eq!((summary.fetched, summary.added), (2, 1));
    let names: Vec<&str> = summary.highlights.iter().map(|h| h.name.as_str()).collect();
    assert_eq!(names, ["Diluc"]);
    let none = save(vec![pull("1", 5, "Jean")]);
    assert!(app.summary(none).await.highlights.is_empty());
}

#[tokio::test]
async fn a_refresh_ends_with_one_final_event() {
    let folder = Folder::new("events");
    let app = Arc::new(App::open(&folder.0).unwrap());
    let run = async |url: &str, cancel: bool| {
        let events: Arc<Mutex<Vec<serde_json::Value>>> = Arc::default();
        let seen = events.clone();
        let stopper = app.clone();
        let emit: Emit = Arc::new(move |event| {
            if cancel {
                stopper.cancel_refresh(); // as soon as it says anything
            }
            seen.lock()
                .unwrap()
                .push(serde_json::to_value(event).unwrap());
        });
        app.fetch_history(Game::Hk4e, url, false, emit).await;
        Arc::into_inner(events).unwrap().into_inner().unwrap()
    };
    let events = run("https://example.com/?authkey=secretkey123", false).await;
    let last = events.last().unwrap();
    assert_eq!(last["kind"], "failed");
    assert_eq!(last["error"]["code"], "invalid_url");
    let link = "https://gs.hoyoverse.com/log?authkey=secretkey123&game_biz=hk4e_global";
    let events = run(link, true).await;
    assert_eq!(events.last().unwrap()["kind"], "cancelled");
    assert_eq!(events.iter().filter(|e| e["kind"] != "progress").count(), 1);
    assert!(!format!("{events:?}").contains("secretkey123"));
    assert!(app.list_accounts().await.unwrap().is_empty());
}

fn kinds(events: &Mutex<Vec<serde_json::Value>>) -> Vec<String> {
    let events = events.lock().unwrap();
    events
        .iter()
        .map(|e| e["kind"].as_str().unwrap().to_owned())
        .collect()
}

fn listener() -> (Emit, Arc<Mutex<Vec<serde_json::Value>>>) {
    let events: Arc<Mutex<Vec<serde_json::Value>>> = Arc::default();
    let seen = events.clone();
    let emit: Emit = Arc::new(move |event| {
        seen.lock()
            .unwrap()
            .push(serde_json::to_value(event).unwrap());
    });
    (emit, events)
}

/// A refresh that reads until it is stopped.
async fn endless(refresh: Refresh<'_>) -> Result<Refreshed, AppError> {
    refresh.cancel.cancelled().await;
    Err(AppError::Cancelled)
}

#[tokio::test]
async fn a_second_refresh_is_refused_while_one_runs() {
    let folder = Folder::new("one-at-a-time");
    let app = App::open(&folder.0).unwrap();
    let ((first, of_first), (second, of_second)) = (listener(), listener());
    let link = "https://gs.hoyoverse.com/log?authkey=secretkey123&game_biz=hk4e_global";
    tokio::join!(app.refresh(false, first, endless), async {
        app.fetch_history(Game::Hk4e, link, false, second).await;
        assert_eq!(kinds(&of_second), ["failed"]);
        assert!(kinds(&of_first).is_empty(), "it goes on");
        app.cancel_refresh();
    });
    assert_eq!(kinds(&of_first), ["cancelled"]);
    let text = of_second.lock().unwrap()[0]["error"]["message"].to_string();
    assert!(text.contains("still running"), "{text}");
    // Now there is room again.
    let (third, of_third) = listener();
    app.fetch_history(Game::Hk4e, "no link", false, third).await;
    assert_eq!(
        of_third.lock().unwrap().last().unwrap()["error"]["code"],
        "invalid_url"
    );
}

#[tokio::test]
async fn a_cancel_that_overtakes_its_refresh_stops_it() {
    let folder = Folder::new("overtaken");
    let app = App::open(&folder.0).unwrap();
    app.cancel_refresh();
    let (emit, events) = listener();
    let link = "https://gs.hoyoverse.com/log?authkey=secretkey123&game_biz=hk4e_global";
    app.fetch_history(Game::Hk4e, link, false, emit).await;
    assert_eq!(kinds(&events).last().unwrap(), "cancelled");
}

#[tokio::test]
async fn taking_the_history_away_ends_a_refresh() {
    let folder = Folder::new("ends");
    let app = App::open(&folder.0).unwrap();
    app.db
        .merge("hk4e", UID, 8, &[pull("1", 5, "Jean")])
        .unwrap();
    for restore in [false, true] {
        let (emit, events) = listener();
        tokio::join!(app.refresh(false, emit, endless), async {
            if restore {
                let copies = app.list_safety_copies().await.unwrap();
                app.restore_safety_copy(copies[0].id.clone()).await.unwrap();
            } else {
                app.clear_all_history().await.unwrap();
            }
        });
        assert_eq!(kinds(&events), ["cancelled"], "{restore}");
    }
    assert_eq!(app.pity(Game::Hk4e, UID.into()).await.unwrap()[0].total, 1);
}

#[tokio::test]
async fn a_banner_opens_at_the_moment_it_opens_on_the_accounts_server() {
    let folder = Folder::new("moments");
    let app = App::open(&folder.0).unwrap();
    let of = |game, zone, id: &str| {
        let list = app.banners(game, zone).banners;
        assert!(list.iter().all(|b| b.game == game));
        let found = list.into_iter().find(|b| b.id == id).unwrap();
        (found.start, found.end)
    };
    let text = |start: &str, end: &str| (start.to_owned(), Some(end.to_owned()));
    // Version 4.8 of Star Rail opened everywhere at 11:00 in Asia. Its first half ends at noon of every server.
    let first = "hkrpg-character-version-4-8-phase-i";
    for (zone, end) in [
        (8, "2027-01-13T03:59:59Z"),
        (1, "2027-01-13T10:59:59Z"),
        (-5, "2027-01-13T16:59:59Z"),
    ] {
        assert_eq!(
            of(Game::Hkrpg, zone, first),
            text("2026-12-23T03:00:00Z", end)
        );
    }
    // Every other banner follows the server's own clock.
    let second = "hk4e-character-2026-11-24";
    assert_eq!(
        of(Game::Hk4e, 8, second),
        text("2026-11-24T10:00:00Z", "2026-12-15T06:59:59Z")
    );
    assert_eq!(
        of(Game::Hk4e, -5, second),
        text("2026-11-24T23:00:00Z", "2026-12-15T19:59:59Z")
    );
    // Nobody has named an end of the collaborations. The list has to give one, because 0.8.1 reads it too.
    assert_eq!(
        of(Game::Hkrpg, 8, "hkrpg-collab-version-4-4"),
        ("2026-07-24T04:00:00Z".to_owned(), None)
    );
}

#[tokio::test]
async fn newer_game_data_is_used_at_once() {
    let folder = Folder::new("versions");
    let app = App::open(&folder.0).unwrap();
    app.db
        .merge("hk4e", UID, 8, &[pull("1", 5, "Jean")])
        .unwrap();
    let names = app.db.names();
    let get = |names: &crate::identity::Names,
               banners: &crate::catalog::BannerSet,
               rules: &crate::rules::RuleSet| {
        let data = GameData {
            names,
            banners,
            rules,
        };
        app.analyses.get(&app.db, Game::Hk4e, UID, data).unwrap()
    };
    let (mut banners, mut rules) = (
        (*app.banners.current()).clone(),
        (*app.rules.current()).clone(),
    );
    let first = get(&names, &banners, &rules);
    assert!(Arc::ptr_eq(&first, &get(&names, &banners, &rules)));
    // The guarantee moves with new rules, and a new banner list or catalog is looked at as well.
    rules.rules_version += 1;
    rules.game_mut(Game::Hk4e).banners[0].hard = 80;
    let of_rules = get(&names, &banners, &rules);
    assert_eq!(of_rules.pity(clock::utc_now())[0].hard_pity, 80);
    banners.banners_version += 1;
    let of_banners = get(&names, &banners, &rules);
    assert!(!Arc::ptr_eq(&of_rules, &of_banners));
    let mut catalog = (**names.catalog()).clone();
    catalog.catalog_version += 1;
    let jean = catalog.items.iter_mut().find(|i| i.name == "Jean").unwrap();
    jean.name = "Jean Gunnhildr".into();
    let newer = crate::identity::Names::new(Arc::new(catalog));
    let of_catalog = get(&newer, &banners, &rules);
    assert_eq!(of_catalog.items[0].name, "Jean Gunnhildr");
}

#[tokio::test]
async fn the_person_explains_a_gap_of_a_counter() {
    let folder = Folder::new("answer");
    let app = App::open(&folder.0).unwrap();
    // Two standard pulls half a year and more apart, as one tool has them.
    let row = |id: &str, time: &str| {
        serde_json::json!({ "gacha_type": "200", "item_id": "", "name": "Cool Steel", "rank_type": "3",
            "item_type": "Weapon", "id": id, "time": time, "count": "1" })
    };
    let file = serde_json::json!({
        "info": { "version": "v4.0", "export_app": "Another", "export_timestamp": 1 },
        "hk4e": [{ "uid": UID, "timezone": 8, "lang": "en-us", "list": [
            row("1704700000000000001", "2024-01-08 12:00:00"),
            row("1733800000000000001", "2024-12-10 12:00:00"),
        ] }]
    });
    let path = folder.0.join("file.json");
    std::fs::write(&path, file.to_string()).unwrap();
    app.import_file(path.display().to_string()).await.unwrap();
    let standard = async || {
        let pools = app.pity(Game::Hk4e, UID.into()).await.unwrap();
        pools
            .into_iter()
            .find(|p| p.pool == Pool::Standard)
            .unwrap()
    };
    let before = standard().await;
    assert_eq!((before.pity, before.at_least), (1, true));
    let gaps: Vec<_> = (before.gaps.iter())
        .map(|gap| (gap.from.as_deref(), gap.to.as_str(), gap.missing))
        .collect();
    let between = ("2024-01-08 12:00:01", "2024-12-10 11:59:59");
    assert_eq!(
        gaps,
        [
            (None, "2024-01-08 11:59:59", None),
            (Some(between.0), between.1, None)
        ]
    );
    let say = async |from: Option<&str>, to: &str, missing| {
        let gap = (from.map(str::to_owned), to.to_owned());
        app.answer_gap(Game::Hk4e, UID.into(), gap, missing).await
    };
    let nothing = Some(Missing::Nothing);
    say(Some(between.0), between.1, nothing).await.unwrap();
    say(Some(between.0), between.1, nothing).await.unwrap();
    let after = standard().await;
    assert_eq!((after.pity, after.at_least), (2, true));
    assert_eq!(after.gaps[1].missing, nothing);
    say(None, "2024-01-08 11:59:59", nothing).await.unwrap();
    assert!(!standard().await.at_least);
    say(Some(between.0), between.1, None).await.unwrap();
    assert_eq!(standard().await.pity, 1);
    // A time nobody is asked about.
    for to in ["2024-02-01 00:00:00", "soon"] {
        let error = say(None, to, nothing).await.unwrap_err().to_string();
        assert!(error.contains("saved meanwhile"), "{error}");
    }
}

#[tokio::test]
async fn pulls_that_were_not_there_before_make_a_cloud_backup_due() {
    let folder = Folder::new("backup-due");
    let app = App::open(&folder.0).unwrap();
    app.settings
        .update_cloud(|c| c.account = Some("me@example.com".into()))
        .unwrap();
    let file = folder.0.join("history.json");
    let uigf = serde_json::json!({
        "info": {"export_timestamp": 0, "export_app": "x", "export_app_version": "1", "version": "v4.0"},
        "hk4e": [{"uid": UID, "timezone": 8, "lang": "en-us", "list": [{
            "uigf_gacha_type": "301", "gacha_type": "301", "item_id": "10000016", "count": "1",
            "time": "2026-11-10 12:00:00", "name": "Diluc", "item_type": "Character", "rank_type": "5",
            "id": "1700000000000000001"
        }]}]
    });
    std::fs::write(&file, uigf.to_string()).unwrap();
    let path = file.to_str().unwrap();
    let due = || app.settings.cloud().pending;
    assert!(!due());
    assert_eq!(app.import_file(path.into()).await.unwrap().added, 1);
    assert!(due());
    // The same file again adds nothing.
    app.settings.update_cloud(|c| c.pending = false).unwrap();
    assert_eq!(app.import_file(path.into()).await.unwrap().added, 0);
    assert!(!due());
    // A safety copy that is brought back.
    app.clear_all_history().await.unwrap();
    let copies = app.list_safety_copies().await.unwrap();
    app.restore_safety_copy(copies[0].id.clone()).await.unwrap();
    assert!(due());
}

#[test]
fn a_data_folder_that_cannot_be_used_is_named_with_what_to_do() {
    let folder = Folder::new("no-folder");
    std::fs::create_dir_all(&folder.0).unwrap();
    let in_the_way = folder.0.join("a-file");
    std::fs::write(&in_the_way, "").unwrap();
    let error = App::open(&in_the_way).err().unwrap().to_string();
    assert!(
        error.contains(in_the_way.to_str().unwrap()) && error.contains("start Wishtory again"),
        "{error}"
    );
}

#[tokio::test]
async fn a_call_that_fails_in_the_code_still_gets_an_answer() {
    let folder = Folder::new("answered");
    let app = App::open(&folder.0).unwrap();
    // While it holds the turn of the cloud, and after it has waited once.
    let work = async {
        let _turn = app.running.begin().unwrap();
        tokio::task::yield_now().await;
        if folder.0.exists() {
            panic!("on purpose");
        }
        Ok(())
    };
    let error = answered(work).await.unwrap_err().to_string();
    assert!(error.contains("last-crash.txt"), "{error}");
    assert!(!error.contains("on purpose"), "{error}");
    app.running.begin().unwrap();
    assert_eq!(answered(async { Ok(1) }).await.unwrap(), 1);
}
