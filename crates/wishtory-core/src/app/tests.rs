use super::*;
use crate::{
    analysis::Outcome,
    db::{AccountPulls, SyncMarks},
    models::Pull,
};
use std::path::PathBuf;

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
        let saved = app.db.save_download(&block, &SyncMarks::new()).unwrap();
        Refreshed {
            game: Game::Hk4e,
            uid: UID.into(),
            fetched: block.pulls.len(),
            added: saved.added,
            warning: None,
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
