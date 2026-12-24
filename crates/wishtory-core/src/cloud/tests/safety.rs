//! What must hold whatever happens: no backup goes that was the only one of its pulls, no upload under a passphrase
//! nobody checked, and no only copy of a passphrase replaced. Also when the app stops half-way.

use super::*;
use std::collections::{BTreeMap, BTreeSet};

/// What release 0.8.1 does after each of its uploads: everything it takes for a backup goes after the fifth newest.
fn tidy_like_0_8_1(google: &FakeGoogle) {
    let mut state = google.state.lock().unwrap();
    let mut seen: Vec<(String, String)> = state
        .files
        .iter()
        .filter(|f| f.name.starts_with("wishtory-backup-"))
        .map(|f| (f.created.clone(), f.id.clone()))
        .collect();
    seen.sort();
    seen.reverse();
    let gone: Vec<String> = seen.into_iter().skip(5).map(|(_, id)| id).collect();
    state.files.retain(|f| !gone.contains(&f.id));
}

/// A backup as 0.8.1 stores it: its own name, and nothing about where it comes from.
fn store_like_0_8_1(google: &FakeGoogle, passphrase: &str) -> String {
    let plain = br#"{"info":{"export_timestamp":1,"version":"v4.2"},"hk4e":[{"uid":"100000001","timezone":8,"lang":"en-us",
        "list":[{"uigf_gacha_type":"301","gacha_type":"301","item_id":"10000089","count":"1","time":"2024-03-01 10:00:00",
        "name":"Furina","item_type":"Character","rank_type":"5","id":"1700000000000000001"}]}]}"#;
    let sealed = vault::seal(passphrase, plain).unwrap();
    let mut state = google.state.lock().unwrap();
    let name = "wishtory-backup-20261101T000000Z.wshb";
    state.store(name, sealed, Value::Null).id
}

impl Pc {
    /// The database was reset, damaged or cleared; settings and passphrase are still there.
    fn lose_history(&mut self) {
        let fresh = format!("fresh-{}.db", self.pulls());
        self.db = Db::open(&self.dir.join(&fresh)).unwrap();
    }

    /// The app is started again, with whatever the last run left behind.
    fn restart(&mut self) {
        self.secrets.power.lasts(None);
        self.cloud.access = Mutex::new(None);
        self.settings = SettingsStore::open(&self.dir);
        self.settings.power = self.secrets.power.clone();
    }

    async fn sign_in(&self, passphrase: &str) -> Result<CloudStatus, AppError> {
        self.cloud.sign_in(&self.settings, passphrase.into()).await
    }
    async fn set_passphrase(&self, passphrase: &str, start_over: bool) -> Result<(), AppError> {
        self.cloud
            .set_passphrase(&self.settings, passphrase.into(), start_over)
            .await
            .map(|_| ())
    }
}

/// Which of `passphrases` opens each backup, by the set the backup says it belongs to.
fn openers(
    google: &FakeGoogle,
    passphrases: &[&'static str],
) -> BTreeMap<String, BTreeSet<&'static str>> {
    let files = google.state.lock().unwrap().files.clone();
    let mut sets: BTreeMap<String, BTreeSet<&'static str>> = BTreeMap::new();
    for file in files {
        let set = file.properties["set"].as_str().unwrap_or("0").to_string();
        let opener = passphrases
            .iter()
            .find(|p| vault::open(p, &file.data).is_ok())
            .unwrap();
        sets.entry(set).or_default().insert(opener);
    }
    sets
}

// ---- Which backups go ----

#[tokio::test]
async fn a_pc_that_lost_its_history_keeps_its_last_full_backup() {
    // The other PC has more pulls, of another account: "the most pulls of all" would not save this one.
    let google = google().await;
    let other = Pc::signed_in(&google);
    other.save_pulls(1..500);
    other.back_up().await.unwrap();
    let mut pc = Pc::signed_in(&google);
    pc.save_pulls(1000..1200);
    let full = pc.back_up().await.unwrap();
    pc.lose_history();
    for n in 2000..2010 {
        pc.save_pulls(n..n + 1);
        pc.back_up().await.unwrap();
    }
    assert!(stored(&google).contains(&full.id));
    assert_eq!(pc.restore(&full.id, None).await.unwrap(), 200);
    // With everything back in the history, the full one has done its work and may go.
    for n in 2010..2016 {
        pc.save_pulls(n..n + 1);
        pc.back_up().await.unwrap();
    }
    assert!(!stored(&google).contains(&full.id));
}

#[tokio::test]
async fn a_daily_backup_thins_out_over_the_weeks_and_months() {
    let google = google().await;
    let pc = Pc::signed_in(&google);
    google.state.lock().unwrap().now = "2026-09-20T10:00:00Z".parse().unwrap();
    for day in 0..60 {
        pc.save_pulls(day..day + 1);
        pc.back_up().await.unwrap();
        let mut state = google.state.lock().unwrap();
        state.now += jiff::SignedDuration::from_hours(24);
    }
    let mut days: Vec<String> = {
        let state = google.state.lock().unwrap();
        state.files.iter().map(|f| f.created[..10].into()).collect()
    };
    days.sort();
    assert_eq!(
        days,
        [
            // The last day of a month, of a week, and the newest five.
            "2026-09-30",
            "2026-10-31",
            "2026-11-01",
            "2026-11-08",
            "2026-11-14",
            "2026-11-15",
            "2026-11-16",
            "2026-11-17",
            "2026-11-18",
        ]
    );
}

#[tokio::test]
async fn a_pc_with_release_0_8_1_cannot_delete_the_new_backups() {
    let google = google().await;
    let old = store_like_0_8_1(&google, PASS);
    let pc = Pc::signed_in(&google);
    pc.save_pulls(5..100);
    let full = pc.back_up().await.unwrap();
    // The other PC, not updated yet, backs up every day.
    for _ in 0..10 {
        store_like_0_8_1(&google, PASS);
        tidy_like_0_8_1(&google);
    }
    assert!(stored(&google).contains(&full.id));
    assert!(!stored(&google).contains(&old));
    // Here both kinds are listed, and both restore.
    let list = pc.cloud.list_backups(&pc.settings).await.unwrap();
    assert_eq!(list.len(), 1 + 5);
    assert_eq!(pc.restore(&list[0].id, None).await.unwrap(), 1);
    assert_eq!(pc.restore(&full.id, None).await.unwrap(), 0);
}

// ---- What is not checked is not uploaded ----

#[tokio::test]
async fn nothing_is_uploaded_when_no_backup_can_be_read() {
    let google = google().await;
    let pc = Pc::signed_in(&google);
    pc.save_pulls(1..3);
    pc.back_up().await.unwrap();
    // Three backups of a later Wishtory with another passphrase: this one cannot tell.
    for _ in 0..3 {
        let mut newer = vault::seal(OTHER_PASS, b"{}").unwrap();
        newer[4] = 99;
        let mut state = google.state.lock().unwrap();
        state.store("wishtory-backup-x.wshb", newer, Value::Null);
    }
    pc.save_pulls(3..4);
    let error = pc.back_up().await.unwrap_err().to_string();
    assert_eq!(uploads(&google), 1);
    assert!(
        error.contains("newer Wishtory") && error.contains("Update"),
        "{error}"
    );
    // The passphrase is not to blame, so nobody is asked for it.
    assert_eq!(pc.state(), CloudState::Ready);
}

// ---- The saved passphrase may be the only copy ----

#[tokio::test]
async fn another_account_without_backups_does_not_cost_the_saved_passphrase() {
    let google = google().await;
    let pc = Pc::signed_in(&google);
    google.state.lock().unwrap().email = Some("other@example.com".into());
    let status = pc.sign_in(OTHER_PASS).await.unwrap();
    assert_eq!(pc.saved_passphrase().as_deref(), Some(PASS));
    assert_eq!(status.state, CloudState::PassphraseUndecided);
    assert_eq!(status.account.as_deref(), Some("other@example.com"));

    // Nothing is uploaded under a passphrase the person may not know any more.
    pc.save_pulls(1..3);
    let error = pc.back_up().await.unwrap_err().to_string();
    assert!(error.contains("Choose which one"), "{error}");
    assert_eq!(uploads(&google), 0);
    // An empty one means: the saved one.
    pc.set_passphrase("", false).await.unwrap();
    assert_eq!(pc.state(), CloudState::Ready);
    pc.back_up().await.unwrap();
    assert_eq!(openers(&google, &[PASS])["0"], BTreeSet::from([PASS]));
}

#[tokio::test]
async fn the_person_can_choose_the_new_passphrase_for_another_account() {
    let google = google().await;
    let pc = Pc::signed_in(&google);
    google.state.lock().unwrap().email = Some("other@example.com".into());
    pc.sign_in(OTHER_PASS).await.unwrap();
    pc.set_passphrase(OTHER_PASS, true).await.unwrap();
    assert_eq!(pc.state(), CloudState::Ready);
    pc.save_pulls(1..3);
    pc.back_up().await.unwrap();
    assert_eq!(
        openers(&google, &[OTHER_PASS])["0"],
        BTreeSet::from([OTHER_PASS])
    );
}

#[tokio::test]
async fn a_passphrase_that_could_not_be_tried_is_asked_for_again() {
    let google = google().await;
    let pc = Pc::signed_in(&google);
    pc.save_pulls(1..3);
    pc.back_up().await.unwrap();
    let other = Pc::signed_in(&google);
    other.secrets.set(PASSPHRASE, OTHER_PASS).unwrap();
    // The connection breaks between the sign-in and the check.
    google.state.lock().unwrap().trouble = Trouble::NoLists;
    let status = other.sign_in(PASS).await.unwrap();
    assert_eq!(status.state, CloudState::PassphraseUndecided);
    assert_eq!(other.saved_passphrase().as_deref(), Some(OTHER_PASS));
    google.state.lock().unwrap().trouble = Trouble::None;
    other.set_passphrase(PASS, false).await.unwrap();
    assert_eq!(other.state(), CloudState::Ready);
    assert_eq!(other.saved_passphrase().as_deref(), Some(PASS));
}

#[tokio::test]
async fn lost_settings_and_a_typing_mistake_do_not_cost_the_saved_passphrase() {
    let google = google().await;
    let mut pc = Pc::signed_in(&google);
    pc.save_pulls(1..3);
    pc.back_up().await.unwrap();
    std::fs::remove_file(pc.dir.join("settings.json")).unwrap();
    pc.restart();
    assert_eq!(pc.state(), CloudState::SignedOut);
    let _ = pc.sign_in(OTHER_PASS).await;
    assert_eq!(pc.saved_passphrase().as_deref(), Some(PASS));
}

#[tokio::test]
async fn changing_the_passphrase_without_any_backup_asks_first() {
    let google = google().await;
    let pc = Pc::signed_in(&google);
    assert!(pc.set_passphrase(OTHER_PASS, false).await.is_err());
    assert_eq!(pc.saved_passphrase().as_deref(), Some(PASS));
    // Starting over is the explicit yes.
    pc.set_passphrase(OTHER_PASS, true).await.unwrap();
    assert_eq!(pc.saved_passphrase().as_deref(), Some(OTHER_PASS));
    pc.save_pulls(1..3);
    pc.back_up().await.unwrap();
}

// ---- The app stops between two saves ----

/// Runs `action` once with every number of saves that still get through, starts the app again and goes on backing
/// up. `check` gets the PC before that, to see what the action left behind.
async fn stop_anywhere(
    prepare: impl AsyncFn(&Arc<FakeGoogle>) -> Pc,
    action: impl AsyncFn(&Pc),
    check: impl AsyncFn(&Pc, usize),
) {
    for saves in 0.. {
        let google = google().await;
        let mut pc = prepare(&google).await;
        pc.secrets.power.lasts(Some(saves));
        action(&pc).await;
        let finished = !pc.secrets.power.is_out();
        pc.restart();
        check(&pc, saves).await;
        for n in 5000..5003 {
            pc.save_pulls(n..n + 1);
            let _ = pc.back_up().await;
        }
        for (set, passphrases) in openers(&google, &[PASS, OTHER_PASS]) {
            assert_eq!(
                passphrases.len(),
                1,
                "after {saves} saves: set {set} needs {passphrases:?}"
            );
        }
        if finished {
            assert!(saves > 1, "the action saves nothing");
            return;
        }
    }
}

#[tokio::test]
async fn starting_over_can_stop_at_any_moment() {
    stop_anywhere(
        async |google| {
            let pc = Pc::signed_in(google);
            pc.save_pulls(1..100);
            pc.back_up().await.unwrap();
            pc
        },
        async |pc| {
            let _ = pc.set_passphrase(OTHER_PASS, true).await;
        },
        async |_, _| {},
    )
    .await;
}

#[tokio::test]
async fn entering_the_right_passphrase_can_stop_at_any_moment() {
    stop_anywhere(
        async |google| {
            let other = Pc::signed_in(google);
            other.save_pulls(1..100);
            other.back_up().await.unwrap();
            let pc = Pc::new(google);
            pc.sign_in(OTHER_PASS).await.unwrap();
            assert_eq!(pc.state(), CloudState::PassphraseMismatch);
            pc
        },
        async |pc| {
            let _ = pc.set_passphrase(PASS, false).await;
        },
        async |pc, saves| {
            // Whatever was saved, the right passphrase still settles it.
            pc.set_passphrase(PASS, false).await.unwrap();
            assert_eq!(pc.state(), CloudState::Ready, "after {saves} saves");
            pc.save_pulls(200..201);
            pc.back_up().await.unwrap();
        },
    )
    .await;
}

#[tokio::test]
async fn signing_in_to_another_account_can_stop_at_any_moment() {
    stop_anywhere(
        async |google| {
            // The settings still speak of an account whose newest backup the saved passphrase opened.
            let pc = Pc::signed_in(google);
            pc.settings
                .update_cloud(|c| {
                    c.set = 3;
                    c.opens = Some("ELSEWHERE".into());
                    c.last_backup = Some("2026-11-01T00:00:00Z".into());
                })
                .unwrap();
            let other = Pc::signed_in(google);
            other.secrets.set(PASSPHRASE, OTHER_PASS).unwrap();
            other.save_pulls(1..100);
            other.back_up().await.unwrap();
            google.state.lock().unwrap().email = Some("other@example.com".into());
            pc
        },
        async |pc| {
            let _ = pc.sign_in(OTHER_PASS).await;
        },
        async |pc, saves| {
            let status = pc.cloud.status(&pc.settings);
            let new_account = status.account.as_deref() == Some("other@example.com");
            let new_token = pc.secrets.get(REFRESH_TOKEN).unwrap().unwrap().as_str() == "RT-NEW";
            assert!(
                new_account == new_token || status.state == CloudState::Expired,
                "after {saves} saves the new sign-in works under the name of the old account"
            );
        },
    )
    .await;
}

#[tokio::test]
async fn signing_out_can_stop_at_any_moment() {
    stop_anywhere(
        async |google| {
            let pc = Pc::signed_in(google);
            pc.save_pulls(1..3);
            pc.back_up().await.unwrap();
            pc
        },
        async |pc| {
            let _ = pc.cloud.sign_out(&pc.settings, false).await;
        },
        async |pc, saves| {
            // Doing it again finishes it.
            pc.cloud.sign_out(&pc.settings, false).await.unwrap();
            assert!(pc.secrets.is_empty(), "after {saves} saves");
            assert_eq!(pc.state(), CloudState::SignedOut, "after {saves} saves");
        },
    )
    .await;
}

#[tokio::test]
async fn a_backup_can_stop_at_any_moment() {
    stop_anywhere(
        async |google| {
            let pc = Pc::signed_in(google);
            pc.save_pulls(1..100);
            pc
        },
        async |pc| {
            let _ = pc.back_up().await;
        },
        async |pc, saves| {
            // At worst the same history is uploaded once more.
            pc.cloud.set_auto_backup(&pc.settings, true).unwrap();
            let _ = pc.back_up_if_due().await;
            let ids = pc.cloud.list_backups(&pc.settings).await.unwrap();
            assert!((1..=2).contains(&ids.len()), "after {saves} saves: {ids:?}");
        },
    )
    .await;
}

// ---- Smaller promises ----

#[tokio::test]
async fn a_copied_data_folder_does_not_make_two_pcs_one() {
    let google = google().await;
    let pc = Pc::signed_in(&google);
    pc.save_pulls(1..100);
    let own = pc.back_up().await.unwrap();
    // A second PC starts with a copy of the first one's data folder.
    let mut copy = Pc::signed_in(&google);
    std::fs::copy(pc.dir.join("settings.json"), copy.dir.join("settings.json")).unwrap();
    copy.settings = SettingsStore::open(&copy.dir);
    assert_eq!(copy.settings.cloud().device, pc.settings.cloud().device);
    let list = copy.cloud.list_backups(&copy.settings).await.unwrap();
    assert!(!list[0].this_device);
    copy.save_pulls(200..203);
    assert!(copy.back_up().await.unwrap().this_device);
    let (first, second) = (pc.settings.cloud(), copy.settings.cloud());
    assert!(first.device.is_some() && second.device.is_some());
    assert_ne!(first.device, second.device);
    // Neither tidies what the other made, and each keeps its id from now on.
    for n in 300..310 {
        copy.save_pulls(n..n + 1);
        copy.back_up().await.unwrap();
    }
    assert!(stored(&google).contains(&own.id));
    assert_eq!(copy.settings.cloud().device, second.device);
}

#[tokio::test]
async fn a_backup_that_gets_no_answer_can_be_stopped() {
    let google = google().await;
    let pc = Pc::signed_in(&google);
    pc.save_pulls(1..3);
    google.state.lock().unwrap().trouble = Trouble::UploadsHang;
    let started = Instant::now();
    let person = async {
        while uploads(&google) == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        pc.cloud.cancel();
    };
    let (outcome, ()) = tokio::join!(pc.back_up(), person);
    let error = outcome.unwrap_err().to_string();
    assert!(error.contains("stopped"), "{error}");
    assert!(started.elapsed() < Duration::from_secs(5));
    // The next one runs, and the pulls are still due.
    google.state.lock().unwrap().trouble = Trouble::None;
    assert!(pc.settings.cloud().pending);
    pc.back_up().await.unwrap();
}

#[tokio::test]
async fn an_app_closed_during_an_upload_tries_again_when_it_starts() {
    let google = google().await;
    let mut pc = Pc::signed_in(&google);
    pc.cloud.set_auto_backup(&pc.settings, true).unwrap();
    pc.save_pulls(1..3);
    pc.back_up_if_due().await.unwrap().unwrap();
    pc.save_pulls(3..5);
    google.state.lock().unwrap().trouble = Trouble::UploadsHang;
    let closed = tokio::time::timeout(Duration::from_secs(1), pc.back_up_if_due()).await;
    assert!(closed.is_err());
    assert_eq!(uploads(&google), 2);
    {
        let mut state = google.state.lock().unwrap();
        state.trouble = Trouble::None;
        // It never arrived.
        state.files.pop();
    }
    pc.restart();
    let backup = pc.back_up_if_due().await.unwrap().expect("a backup is due");
    assert_eq!(backup.pulls, Some(4));
}

#[tokio::test]
async fn pulls_saved_during_an_upload_are_not_forgotten() {
    let google = google().await;
    let pc = Pc::signed_in(&google);
    pc.cloud.set_auto_backup(&pc.settings, true).unwrap();
    pc.save_pulls(1..3);
    let backup = pc.back_up_if_due();
    tokio::pin!(backup);
    let mut saved = false;
    let first = loop {
        tokio::select! {
            biased;
            done = &mut backup => break done.unwrap().unwrap(),
            () = tokio::time::sleep(Duration::from_millis(1)) => {
                // Google was asked, so the history was already read.
                if !saved && google.requests() > 0 {
                    saved = true;
                    pc.save_pulls(3..5);
                }
            }
        }
    };
    assert!(saved);
    assert_eq!(first.pulls, Some(2));
    let second = pc.back_up_if_due().await.unwrap().expect("still due");
    assert_eq!(second.pulls, Some(4));
}

#[tokio::test]
async fn the_open_label_says_only_what_the_privacy_page_lists() {
    let google = google().await;
    let pc = Pc::signed_in(&google);
    pc.save_pulls(1..3);
    pc.back_up().await.unwrap();
    let state = google.state.lock().unwrap();
    let mut label: Vec<&String> = state.files[0]
        .properties
        .as_object()
        .unwrap()
        .keys()
        .collect();
    label.sort();
    assert_eq!(label, ["device", "device_name", "pulls", "set"]);
}

#[tokio::test]
async fn an_account_that_does_not_say_its_address_keeps_the_automatic_backup() {
    let google = google().await;
    let pc = Pc::signed_in(&google);
    pc.save_pulls(1..3);
    pc.back_up().await.unwrap();
    pc.cloud.set_auto_backup(&pc.settings, true).unwrap();
    for (email, shown) in [
        (None, "Google account"),
        (Some("me@example.com"), "me@example.com"),
    ] {
        google.state.lock().unwrap().email = email.map(Into::into);
        let status = pc.sign_in("").await.unwrap();
        assert_eq!(status.account.as_deref(), Some(shown));
        assert!(status.auto_backup, "{email:?}");
    }
    // An account known to be another one starts with the switch off.
    google.state.lock().unwrap().email = Some("other@example.com".into());
    assert!(!pc.sign_in("").await.unwrap().auto_backup);
}
