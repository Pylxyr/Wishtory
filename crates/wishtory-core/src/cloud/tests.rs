//! Cloud backup from sign-in to restore, against the stand-in for Google.

use super::{
    secrets::MemoryStore,
    testutil::{FakeGoogle, QUICK, Trouble},
    *,
};
use crate::{fsutil::testkit::Scratch, models::Pull, net::Http};
use serde_json::Value;
use std::{
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, Instant},
};

mod damaged;
mod safety;

const PASS: &str = "correct horse battery";
const OTHER_PASS: &str = "another passphrase";

fn pull(n: u32) -> Pull {
    Pull {
        id: format!("17000000000000{n:05}"),
        game: "hk4e".into(),
        uid: "100000001".into(),
        gacha_type: "301".into(),
        gacha_id: String::new(),
        item_id: "10000089".into(),
        name: "Furina".into(),
        item_type: "Character".into(),
        rank_type: 5,
        time: crate::clock::format(
            crate::clock::parse("2024-03-01 10:00:00").unwrap() + i64::from(n) * 60,
        ),
        lang: "en-us".into(),
        count: 1,
    }
}

/// One PC: its own database, settings and credential store, and a Google shared with the others.
struct Pc {
    cloud: Cloud,
    secrets: Arc<MemoryStore>,
    db: Db,
    catalog: CatalogStore,
    banners: BannerStore,
    settings: SettingsStore,
    dir: Scratch,
}

/// What the person does in the browser. `None` closes the window without answering.
type InBrowser = fn(state: &str, code: &str) -> String;
const AGREES: InBrowser = |state, code| format!("code={code}&state={state}");

impl Pc {
    /// Not signed in yet.
    fn new(google: &Arc<FakeGoogle>) -> Pc {
        Self::with_browser(google, Some(AGREES))
    }

    fn with_browser(google: &Arc<FakeGoogle>, person: Option<InBrowser>) -> Pc {
        let oauth = OAuth::new(
            Http::for_tests(),
            Endpoints {
                token: format!("{}/token", google.url()),
                revoke: format!("{}/revoke", google.url()),
                ..Endpoints::google()
            },
            Credentials {
                client_id: "id".into(),
                client_secret: "secret".into(),
            },
            QUICK,
        );
        let state = google.state.clone();
        let open_browser = move |url: &str| {
            let url = url::Url::parse(url).unwrap();
            let get = |name: &str| {
                let (_, value) = url.query_pairs().find(|(k, _)| k == name).unwrap();
                value.into_owned()
            };
            if let Some(person) = person {
                state.lock().unwrap().code = Some("CODE-1".into());
                let back = format!(
                    "{}?{}",
                    get("redirect_uri"),
                    person(&get("state"), "CODE-1")
                );
                tokio::spawn(async move { reqwest::Client::new().get(back).send().await });
            }
            Ok(())
        };
        let secrets = Arc::new(MemoryStore::default());
        let dir = Scratch::new("cloud");
        let mut settings = SettingsStore::open(&dir);
        settings.power = secrets.power.clone();
        Pc {
            cloud: Cloud::with(
                Some(Parts {
                    oauth,
                    drive: Drive::at(google.url(), QUICK),
                    open_browser: Box::new(open_browser),
                }),
                secrets.clone(),
                dir.to_string_lossy().into_owned(),
            ),
            secrets,
            db: Db::open(&dir.join("wishtory.db")).unwrap(),
            catalog: CatalogStore::open(&dir),
            banners: BannerStore::open(&dir),
            settings,
            dir,
        }
    }

    /// Signed in with `PASS`, as after an update from an earlier release.
    fn signed_in(google: &Arc<FakeGoogle>) -> Pc {
        let pc = Self::new(google);
        pc.secrets.set(REFRESH_TOKEN, "RT").unwrap();
        pc.secrets.set(PASSPHRASE, PASS).unwrap();
        pc.settings
            .update_cloud(|c| c.account = Some("me@example.com".into()))
            .unwrap();
        pc
    }

    fn save_pulls(&self, numbers: std::ops::Range<u32>) {
        let pulls: Vec<Pull> = numbers.map(pull).collect();
        self.db.merge("hk4e", "100000001", 8, &pulls).unwrap();
        self.cloud.history_changed(&self.settings);
    }
    fn pulls(&self) -> usize {
        self.db.pulls_for("hk4e", "100000001").unwrap().len()
    }
    async fn back_up(&self) -> Result<CloudBackup, AppError> {
        self.cloud
            .backup_now(&self.db, &self.catalog, &self.settings)
            .await
    }
    async fn back_up_if_due(&self) -> Result<Option<CloudBackup>, AppError> {
        self.cloud
            .backup_if_due(&self.db, &self.catalog, &self.settings)
            .await
    }
    async fn restore(&self, id: &str, passphrase: Option<&str>) -> Result<usize, AppError> {
        self.cloud
            .restore(
                &self.db,
                &self.catalog,
                &self.banners,
                &self.settings,
                id.into(),
                passphrase.map(Into::into),
            )
            .await
            .map(|s| s.added)
    }
    fn state(&self) -> CloudState {
        self.cloud.status(&self.settings).state
    }
    fn saved_passphrase(&self) -> Option<String> {
        self.secrets.get(PASSPHRASE).unwrap().map(|p| p.to_string())
    }
}

async fn google() -> Arc<FakeGoogle> {
    Arc::new(FakeGoogle::start().await)
}

fn uploads(google: &FakeGoogle) -> u32 {
    google.state.lock().unwrap().uploads
}
fn stored(google: &FakeGoogle) -> Vec<String> {
    let state = google.state.lock().unwrap();
    state.files.iter().map(|f| f.id.clone()).collect()
}

// ---- Backing up and restoring ----

#[tokio::test]
async fn a_backup_is_encrypted_and_restores_into_a_fresh_install() {
    let google = google().await;
    let pc = Pc::signed_in(&google);
    pc.save_pulls(1..3);
    let backup = pc.back_up().await.unwrap();
    assert_eq!((backup.pulls, backup.this_device), (Some(2), true));

    // What Google holds is opaque: no names, no UID.
    let file = google.state.lock().unwrap().files[0].clone();
    assert_eq!(&file.data[..4], b"WSHB");
    for secret in ["Furina", "100000001"] {
        let in_data = file
            .data
            .windows(secret.len())
            .any(|w| w == secret.as_bytes());
        assert!(!in_data, "{secret}");
        assert!(!file.properties.to_string().contains(secret), "{secret}");
    }
    assert!(pc.settings.cloud().last_backup.is_some());

    // A second PC with the same Google account and passphrase.
    let other = Pc::signed_in(&google);
    let list = other.cloud.list_backups(&other.settings).await.unwrap();
    assert_eq!(list.len(), 1);
    assert!(!list[0].this_device);
    assert_eq!(list[0].device, device::name());
    assert_eq!(other.restore(&backup.id, None).await.unwrap(), 2);
    assert_eq!(other.pulls(), 2);
    // Restoring again changes nothing.
    assert_eq!(other.restore(&backup.id, None).await.unwrap(), 0);
}

#[tokio::test]
async fn small_backups_of_a_second_pc_never_push_out_the_full_one() {
    let google = google().await;
    let full = Pc::signed_in(&google);
    full.save_pulls(1..500);
    let full_backup = full.back_up().await.unwrap();
    let small = Pc::signed_in(&google);
    for n in 1..12 {
        small.save_pulls(1000 + n..1001 + n);
        small.back_up().await.unwrap();
    }
    assert!(stored(&google).contains(&full_backup.id));
    // Within its own backups the second PC tidies up: the newest five stay (all are from one day).
    assert_eq!(stored(&google).len(), 1 + 5);
}

#[tokio::test]
async fn backups_of_older_releases_are_read_and_never_deleted() {
    let google = google().await;
    let plain = br#"{"info":{"export_timestamp":1,"version":"v4.2"},"hk4e":[{"uid":"100000001","timezone":8,"lang":"en-us",
        "list":[{"uigf_gacha_type":"301","gacha_type":"301","item_id":"10000089","count":"1","time":"2024-03-01 10:00:00",
        "name":"Furina","item_type":"Character","rank_type":"5","id":"1700000000000000001"}]}]}"#;
    let sealed = vault::seal(PASS, plain).unwrap();
    let mut old = Vec::new();
    for _ in 0..8 {
        let mut state = google.state.lock().unwrap();
        old.push(
            state
                .store(
                    "wishtory-backup-20261101T000000Z.wshb",
                    sealed.clone(),
                    Value::Null,
                )
                .id,
        );
    }
    let pc = Pc::signed_in(&google);
    pc.save_pulls(5..8);
    for n in 10..18 {
        pc.save_pulls(n..n + 1);
        pc.back_up().await.unwrap();
    }
    let left = stored(&google);
    assert!(old.iter().all(|id| left.contains(id)));
    let list = pc.cloud.list_backups(&pc.settings).await.unwrap();
    let shown = list.iter().find(|b| b.id == old[0]).unwrap();
    assert_eq!(
        (shown.device.as_str(), shown.this_device, shown.pulls),
        ("", false, None)
    );
    assert_eq!(pc.restore(&old[0], None).await.unwrap(), 1);
}

/// A backup file as 0.8.1 made it (passphrase [`PASS`]). The history in it came from a Paimon.moe file and from a game
/// in Japanese, so 0.8.1 had stored three of its seven pulls twice: ten rows.
const STORED_TWICE: &[u8] = include_bytes!("testdata/0.8.1-stored-twice.wshb");

#[tokio::test]
async fn a_backup_of_0_8_1_with_pulls_stored_twice_restores_every_pull_once() {
    let google = google().await;
    let old = google.state.lock().unwrap().store(
        "wishtory-backup-20261220T000000Z.wshb",
        STORED_TWICE.to_vec(),
        Value::Null,
    );
    let pc = Pc::signed_in(&google);
    assert_eq!(pc.restore(&old.id, None).await.unwrap(), 7);
    let account = pc.db.list_accounts().unwrap().swap_remove(0);
    assert_eq!(account.pull_count, 7);
    let pulls = pc.db.pulls_for("hk4e", &account.uid).unwrap();
    let notes = pc.db.notes_for(account.game, &account.uid).unwrap();
    let counts = |p: &&Pull| !notes.get(&p.id).is_some_and(|note| note.maybe_twice);
    let mut found: Vec<(&str, &str)> = pulls
        .iter()
        .filter(counts)
        .map(|p| (p.time.as_str(), p.item_id.as_str()))
        .collect();
    found.sort_unstable();
    let (albedo, jean, cool_steel) = ("10000038", "10000003", "11301");
    assert_eq!(
        found,
        [
            // Older than the game's own history: only the file knew them. The sword came twice in one ten-pull.
            ("2023-01-05 03:04:05", albedo),
            ("2023-01-05 03:04:05", cool_steel),
            ("2023-01-05 03:04:05", cool_steel),
            // In both.
            ("2024-01-05 03:04:05", jean),
            ("2024-01-05 03:04:05", cool_steel),
            ("2024-01-05 03:04:05", cool_steel),
            // Only from the game.
            ("2024-02-05 03:04:05", cool_steel),
        ]
    );
    // The three second rows are of a ten-pull that neither source has whole. They could be pulls of their own, so they
    // are kept, but marked and counted nowhere.
    assert_eq!(pulls.len(), 7 + 3);
    assert_eq!(account.nickname, "Lumine");
    // Restoring once more, or a backup made from it, changes nothing.
    assert_eq!(pc.restore(&old.id, None).await.unwrap(), 0);
    let new = pc.back_up().await.unwrap();
    assert_eq!(new.pulls, Some(7));
    let empty = Pc::signed_in(&google);
    assert_eq!(empty.restore(&new.id, None).await.unwrap(), 7);
}

#[tokio::test]
async fn an_unchanged_history_is_not_uploaded_again() {
    let google = google().await;
    let pc = Pc::signed_in(&google);
    pc.save_pulls(1..3);
    let first = pc.back_up().await.unwrap();
    pc.settings.update_cloud(|c| c.last_backup = None).unwrap();
    let again = pc.back_up().await.unwrap();
    assert_eq!((first.id, uploads(&google)), (again.id, 1));
    assert!(pc.settings.cloud().last_backup.is_some());
    // Someone deleted it in Drive: then the same history is uploaded again.
    google.state.lock().unwrap().files.clear();
    pc.back_up().await.unwrap();
    assert_eq!(uploads(&google), 2);
    pc.save_pulls(3..4);
    pc.back_up().await.unwrap();
    assert_eq!(uploads(&google), 3);
}

#[tokio::test]
async fn a_wrong_passphrase_cannot_restore() {
    let google = google().await;
    let pc = Pc::signed_in(&google);
    pc.save_pulls(1..3);
    let backup = pc.back_up().await.unwrap();
    let error = pc.restore(&backup.id, Some(OTHER_PASS)).await.unwrap_err();
    assert!(error.to_string().contains("passphrase"), "{error}");
    // The saved passphrase still works.
    assert!(pc.restore(&backup.id, None).await.is_ok());
}

#[tokio::test]
async fn with_no_history_there_is_nothing_to_back_up() {
    let google = google().await;
    let pc = Pc::signed_in(&google);
    let error = pc.back_up().await.unwrap_err();
    assert!(error.to_string().contains("no wish history"), "{error}");
    pc.cloud.set_auto_backup(&pc.settings, true).unwrap();
    assert!(pc.back_up_if_due().await.unwrap().is_none());
    assert_eq!(pc.cloud.status(&pc.settings).last_error, None);
    assert_eq!(uploads(&google), 0);
}

#[tokio::test]
async fn a_stale_token_is_refreshed_once_and_the_call_retried() {
    let google = google().await;
    let pc = Pc::signed_in(&google);
    pc.save_pulls(1..3);
    google.state.lock().unwrap().reject_next_drive_call = true;
    pc.back_up().await.unwrap();
    // One refresh for the first token, one after the 401.
    assert_eq!(google.state.lock().unwrap().token_calls, 2);
}

// ---- The automatic backup ----

#[tokio::test]
async fn the_automatic_backup_is_opt_in_and_follows_new_pulls() {
    let google = google().await;
    let pc = Pc::signed_in(&google);
    pc.save_pulls(1..3);
    assert!(pc.back_up_if_due().await.unwrap().is_none(), "off");
    pc.cloud.set_auto_backup(&pc.settings, true).unwrap();
    assert!(pc.back_up_if_due().await.unwrap().is_some());
    let asked = google.requests();
    assert!(pc.back_up_if_due().await.unwrap().is_none());
    assert_eq!(google.requests(), asked, "not due: Google is not asked");
    // The day's refresh brings new pulls: they do not wait for tomorrow.
    pc.save_pulls(3..5);
    let backup = pc.back_up_if_due().await.unwrap().unwrap();
    assert_eq!(backup.pulls, Some(4));
    // A day later it looks again, and finds nothing new.
    let ago = jiff::Timestamp::now() - jiff::SignedDuration::from_hours(25);
    pc.settings
        .update_cloud(|c| c.last_backup = Some(ago.to_string()))
        .unwrap();
    assert!(pc.back_up_if_due().await.unwrap().is_none());
    assert_eq!(uploads(&google), 2);
    assert_ne!(pc.settings.cloud().last_backup, Some(ago.to_string()));
}

#[tokio::test]
async fn a_failed_automatic_backup_says_why_until_one_works() {
    let google = google().await;
    let pc = Pc::signed_in(&google);
    pc.save_pulls(1..3);
    pc.cloud.set_auto_backup(&pc.settings, true).unwrap();
    google.state.lock().unwrap().trouble = Trouble::UploadsFail(503);
    assert!(pc.back_up_if_due().await.is_err());
    let status = pc.cloud.status(&pc.settings);
    assert!(status.last_error.unwrap().contains("503"));
    assert_eq!(status.last_backup, None);
    // The next attempt does not wait a day, and a success clears the message.
    google.state.lock().unwrap().trouble = Trouble::None;
    assert!(pc.back_up_if_due().await.unwrap().is_some());
    assert_eq!(pc.cloud.status(&pc.settings).last_error, None);
}

// ---- An expired sign-in ----

#[tokio::test]
async fn an_expired_sign_in_keeps_the_passphrase_and_continues_after_signing_in_again() {
    let google = google().await;
    let pc = Pc::signed_in(&google);
    pc.save_pulls(1..3);
    pc.back_up().await.unwrap();
    pc.cloud.set_auto_backup(&pc.settings, true).unwrap();
    pc.save_pulls(3..4);
    *pc.cloud.access.lock().await = None;
    google.state.lock().unwrap().refresh_invalid = true;

    let error = pc.back_up_if_due().await.unwrap_err();
    assert!(error.to_string().contains("Sign in again"), "{error}");
    let status = pc.cloud.status(&pc.settings);
    assert_eq!(status.state, CloudState::Expired);
    assert!(status.auto_backup && status.last_backup.is_some());
    assert_eq!(status.account.as_deref(), Some("me@example.com"));
    assert!(status.last_error.is_some());
    assert_eq!(pc.saved_passphrase().as_deref(), Some(PASS));
    assert!(pc.secrets.get(REFRESH_TOKEN).unwrap().is_none());
    // Until then Google is left alone.
    let asked = google.requests();
    assert!(pc.back_up_if_due().await.unwrap().is_none());
    assert!(pc.back_up().await.is_err());
    assert_eq!(google.requests(), asked);

    google.state.lock().unwrap().refresh_invalid = false;
    let status = pc.cloud.sign_in(&pc.settings, String::new()).await.unwrap();
    assert_eq!(status.state, CloudState::Ready);
    assert!(status.auto_backup && status.last_error.is_none());
    let backup = pc.back_up_if_due().await.unwrap().unwrap();
    assert_eq!(backup.pulls, Some(3));
    assert_eq!(pc.restore(&backup.id, None).await.unwrap(), 0);
}

#[tokio::test]
async fn a_typing_mistake_while_signing_in_again_does_not_replace_the_saved_passphrase() {
    let google = google().await;
    let pc = Pc::signed_in(&google);
    pc.save_pulls(1..3);
    pc.back_up().await.unwrap();
    pc.settings.update_cloud(|c| c.expired = true).unwrap();
    let error = pc
        .cloud
        .sign_in(&pc.settings, OTHER_PASS.into())
        .await
        .unwrap_err();
    assert!(error.to_string().contains("kept the passphrase"), "{error}");
    assert_eq!(pc.saved_passphrase().as_deref(), Some(PASS));
    assert_eq!(pc.state(), CloudState::Ready);
}

// ---- Passphrases on several PCs ----

#[tokio::test]
async fn a_different_passphrase_on_a_second_pc_is_noticed_before_anything_is_uploaded() {
    let google = google().await;
    let first = Pc::signed_in(&google);
    first.save_pulls(1..100);
    first.back_up().await.unwrap();

    let second = Pc::new(&google);
    let status = second
        .cloud
        .sign_in(&second.settings, OTHER_PASS.into())
        .await
        .unwrap();
    assert_eq!(status.state, CloudState::PassphraseMismatch);
    second.save_pulls(200..203);
    let error = second.back_up().await.unwrap_err();
    assert!(
        error.to_string().contains("nothing was uploaded"),
        "{error}"
    );
    assert_eq!(uploads(&google), 1);

    // A second guess is checked too; the right one settles it.
    assert!(
        second
            .cloud
            .set_passphrase(&second.settings, "yet another guess".into(), false)
            .await
            .is_err()
    );
    assert_eq!(second.state(), CloudState::PassphraseMismatch);
    let status = second
        .cloud
        .set_passphrase(&second.settings, PASS.into(), false)
        .await
        .unwrap();
    assert_eq!(status.state, CloudState::Ready);
    second.back_up().await.unwrap();
    assert_eq!(uploads(&google), 2);
    // The first PC goes on without a question: it can open what the second one made.
    first.save_pulls(100..101);
    first.back_up().await.unwrap();
}

#[tokio::test]
async fn an_unchecked_passphrase_is_checked_before_the_first_upload() {
    // Two PCs of an earlier release, which never compared their passphrases.
    let google = google().await;
    let first = Pc::signed_in(&google);
    first.save_pulls(1..100);
    first.back_up().await.unwrap();
    let second = Pc::signed_in(&google);
    second.secrets.set(PASSPHRASE, OTHER_PASS).unwrap();
    second.save_pulls(200..203);
    second
        .cloud
        .set_auto_backup(&second.settings, true)
        .unwrap();
    assert!(second.back_up_if_due().await.is_err());
    assert_eq!(second.state(), CloudState::PassphraseMismatch);
    assert_eq!(uploads(&google), 1);
}

#[tokio::test]
async fn starting_over_keeps_the_old_backups_and_every_pc_notices() {
    let google = google().await;
    let first = Pc::signed_in(&google);
    first.save_pulls(1..100);
    let old = first.back_up().await.unwrap();

    let second = Pc::new(&google);
    second
        .cloud
        .sign_in(&second.settings, OTHER_PASS.into())
        .await
        .unwrap();
    second.save_pulls(200..203);
    let status = second
        .cloud
        .set_passphrase(&second.settings, OTHER_PASS.into(), true)
        .await
        .unwrap();
    assert_eq!(status.state, CloudState::Ready);
    // A backup the first PC makes meanwhile, still under the old passphrase, does not confuse it.
    first.save_pulls(100..101);
    first.back_up().await.unwrap();
    for n in 210..220 {
        second.save_pulls(n..n + 1);
        second.back_up().await.unwrap();
    }
    assert!(stored(&google).contains(&old.id));
    assert_eq!(second.restore(&old.id, Some(PASS)).await.unwrap(), 99);

    // The first PC now has the outdated passphrase, and stops until it has the new one.
    first.save_pulls(101..102);
    assert!(first.back_up().await.is_err());
    assert_eq!(first.state(), CloudState::PassphraseMismatch);
    first
        .cloud
        .set_passphrase(&first.settings, OTHER_PASS.into(), false)
        .await
        .unwrap();
    first.back_up().await.unwrap();
    // So does a third PC that signs in for the first time.
    let third = Pc::new(&google);
    let sign_in = |p: &str| third.cloud.sign_in(&third.settings, p.into());
    assert_eq!(
        sign_in(PASS).await.unwrap().state,
        CloudState::PassphraseMismatch
    );
}

#[tokio::test]
async fn an_unreadable_newest_backup_does_not_count_as_a_wrong_passphrase() {
    let google = google().await;
    let pc = Pc::signed_in(&google);
    pc.save_pulls(1..3);
    pc.back_up().await.unwrap();
    let mut newer = google.state.lock().unwrap().files[0].data.clone();
    newer[4] = 99; // a format of a later Wishtory
    google
        .state
        .lock()
        .unwrap()
        .store("wishtory-backup-x.wshb", newer, Value::Null);
    pc.save_pulls(3..4);
    pc.back_up().await.unwrap();
    assert_eq!(pc.state(), CloudState::Ready);
}

// ---- Signing in and out ----

#[tokio::test]
async fn a_whole_sign_in_from_the_browser_to_the_first_backup() {
    let google = google().await;
    let pc = Pc::new(&google);
    assert_eq!(pc.state(), CloudState::SignedOut);
    assert!(pc.back_up().await.is_err());
    let status = pc.cloud.sign_in(&pc.settings, PASS.into()).await.unwrap();
    assert_eq!(status.state, CloudState::Ready);
    assert_eq!(status.account.as_deref(), Some("me@example.com"));
    assert!(
        !status.auto_backup,
        "backing up by itself is a separate yes"
    );
    assert_eq!(&**pc.secrets.get(REFRESH_TOKEN).unwrap().unwrap(), "RT-NEW");
    assert_eq!(pc.saved_passphrase().as_deref(), Some(PASS));
    pc.save_pulls(1..3);
    assert!(pc.back_up().await.is_ok());
}

#[tokio::test]
async fn a_sign_in_that_fails_leaves_nothing_behind() {
    let google = google().await;
    let outcomes: [(InBrowser, &str); 2] = [
        (
            |state, _| format!("error=access_denied&state={state}"),
            "cancelled",
        ),
        (
            |state, _| format!("code=WRONG&state={state}"),
            "did not accept",
        ),
    ];
    for (person, message) in outcomes {
        let pc = Pc::with_browser(&google, Some(person));
        let error = pc
            .cloud
            .sign_in(&pc.settings, PASS.into())
            .await
            .unwrap_err();
        assert!(error.to_string().contains(message), "{error}");
        assert!(pc.secrets.is_empty());
        assert_eq!(pc.state(), CloudState::SignedOut);
    }
}

#[tokio::test]
async fn cancel_counts_even_while_the_browser_is_only_being_opened() {
    let google = google().await;
    let mut pc = Pc::with_browser(&google, None);
    // The person presses Cancel before anything waits for the browser.
    let opening = Arc::new(std::sync::Barrier::new(2));
    let pressed = opening.clone();
    pc.cloud.parts.as_mut().unwrap().open_browser = Box::new(move |_| {
        pressed.wait();
        pressed.wait();
        Ok(())
    });
    let pc = Arc::new(pc);
    let person = std::thread::spawn({
        let pc = pc.clone();
        move || {
            opening.wait();
            pc.cloud.cancel();
            opening.wait();
        }
    });
    let started = Instant::now();
    let error = pc
        .cloud
        .sign_in(&pc.settings, PASS.into())
        .await
        .unwrap_err();
    person.join().unwrap();
    assert!(error.to_string().contains("cancelled"), "{error}");
    assert!(started.elapsed() < Duration::from_secs(5));
    // Pressing it again later does not stop the next sign-in.
    pc.cloud.cancel();
    assert!(pc.cloud.running.lock().unwrap().is_none());
}

#[tokio::test]
async fn a_weak_passphrase_is_refused_before_the_browser_opens() {
    let google = google().await;
    let pc = Pc::with_browser(&google, None);
    let error = pc
        .cloud
        .sign_in(&pc.settings, "short".into())
        .await
        .unwrap_err();
    assert!(error.to_string().contains("at least"), "{error}");
}

#[tokio::test]
async fn signing_out_revokes_and_can_delete_the_backups() {
    let google = google().await;
    let pc = Pc::signed_in(&google);
    pc.save_pulls(1..3);
    pc.back_up().await.unwrap();
    pc.cloud.set_auto_backup(&pc.settings, true).unwrap();
    let device = pc.settings.cloud().device;
    let status = pc.cloud.sign_out(&pc.settings, false).await.unwrap();
    assert_eq!(status.state, CloudState::SignedOut);
    assert!(!status.auto_backup && status.last_backup.is_none());
    assert!(pc.secrets.is_empty());
    assert_eq!(stored(&google).len(), 1);
    assert_eq!(google.state.lock().unwrap().revoked, ["RT"]);
    // Signed in again, this is still the same PC.
    assert!(device.is_some());
    assert_eq!(pc.settings.cloud().device, device);

    pc.cloud.sign_in(&pc.settings, PASS.into()).await.unwrap();
    pc.cloud.sign_out(&pc.settings, true).await.unwrap();
    assert!(stored(&google).is_empty());
    assert!(pc.secrets.is_empty());
}

#[tokio::test]
async fn signing_out_still_works_when_the_credential_store_cannot_be_read() {
    let google = google().await;
    let pc = Pc::signed_in(&google);
    pc.secrets.fail_reads(true);
    let status = pc.cloud.sign_out(&pc.settings, false).await.unwrap();
    assert_eq!(status.state, CloudState::SignedOut);
    // Nothing could be revoked without the token, but the person is signed out on this PC.
    assert!(google.state.lock().unwrap().revoked.is_empty());
    pc.secrets.fail_reads(false);
    assert!(pc.secrets.is_empty());
}

#[tokio::test]
async fn a_slow_credential_store_does_not_hold_up_anything_else() {
    // The system may be asking the person to unlock it. This test has a single async thread.
    let google = google().await;
    let pc = Pc::signed_in(&google);
    pc.save_pulls(1..3);
    let others = Arc::new(AtomicUsize::new(0));
    pc.secrets.answer_while(others.clone());
    let backup = pc.back_up();
    tokio::pin!(backup);
    loop {
        tokio::select! {
            done = &mut backup => { done.unwrap(); break; }
            () = tokio::time::sleep(Duration::from_millis(5)) => {
                others.fetch_add(1, Ordering::SeqCst);
            }
        }
    }
    assert!(!pc.secrets.held_up_others());
}

#[tokio::test]
async fn without_a_google_client_id_nothing_runs() {
    let google = google().await;
    let mut pc = Pc::signed_in(&google);
    pc.cloud.parts = None;
    let status = pc.cloud.status(&pc.settings);
    assert!(!status.available);
    assert_eq!(status.state, CloudState::SignedOut);
    assert!(pc.cloud.sign_in(&pc.settings, PASS.into()).await.is_err());
    assert!(pc.back_up().await.is_err());
    assert!(pc.back_up_if_due().await.unwrap().is_none());
    assert_eq!(google.requests(), 0);
}

#[tokio::test]
async fn a_history_that_cannot_return_leaves_the_previous_backup_alone() {
    let google = google().await;
    let pc = Pc::signed_in(&google);
    pc.save_pulls(1..3);
    let first = pc.back_up().await.unwrap();
    pc.db.merge("hk4e", "old-7 ", 8, &[pull(3)]).unwrap();
    assert!(pc.back_up().await.is_err());
    assert_eq!(uploads(&google), 1);
    assert_eq!(stored(&google), std::slice::from_ref(&first.id));
    let other = Pc::signed_in(&google);
    assert_eq!(other.restore(&first.id, None).await.unwrap(), 2);
}

#[test]
fn a_backup_has_to_fit_both_restore_limits() {
    for limit in [vault::MAX_UNPACKED_BYTES, MAX_BACKUP_BYTES] {
        check_backup_size(limit, limit).unwrap();
        let message = check_backup_size(limit + 1, limit).unwrap_err().to_string();
        assert!(message.contains("Export all history"), "{message}");
    }
}
