use super::*;
use crate::{
    db::Download,
    net::testserver::{Answer, TestServer},
};
use std::sync::{Arc, Mutex};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

fn item(uid: &str, id: &str) -> Item {
    serde_json::from_value(serde_json::json!({ "uid": uid, "id": id })).unwrap()
}

fn page(ids: impl IntoIterator<Item = u64>) -> Vec<Item> {
    ids.into_iter()
        .map(|id| item("9", &id.to_string()))
        .collect()
}

#[test]
fn unreadable_rows_are_reported_in_the_summary() {
    assert_eq!(unreadable_note(0), None);
    assert_eq!(
        unreadable_note(1).as_deref(),
        Some("1 pull could not be read and was not saved.")
    );
    assert_eq!(
        unreadable_note(7).as_deref(),
        Some("7 pulls could not be read and were not saved.")
    );
}

#[test]
fn region_fallback_covers_all_games() {
    for (r, tz) in [
        ("os_usa", -5),
        ("os_euro", 1),
        ("os_asia", 8),
        ("os_cht", 8),
        ("prod_official_usa", -5),
        ("prod_official_eur", 1),
        ("prod_official_asia", 8),
        ("prod_gf_us", -5),
        ("prod_gf_eu", 1),
        ("prod_gf_jp", 8),
        ("cn_gf01", 8),
        ("", 8),
    ] {
        assert_eq!(tz_from_region(r), tz, "{r}");
    }
}

#[test]
fn only_hoyo_hosts_are_accepted() {
    assert!(is_hoyo_host("gs.hoyoverse.com"));
    assert!(is_hoyo_host("webstatic.mihoyo.com"));
    assert!(!is_hoyo_host("evilhoyoverse.com"));
    assert!(!is_hoyo_host("hoyoverse.com.evil.example"));
}

#[test]
fn zenless_requests_use_the_nap_history_api() {
    assert_eq!(
        api_base(Game::Nap, false),
        "https://public-operation-nap-sg.hoyoverse.com/common/gacha_record/api/getGachaLog"
    );
    assert_eq!(
        api_base(Game::Nap, true),
        "https://public-operation-nap.mihoyo.com/common/gacha_record/api/getGachaLog"
    );
    assert_eq!(
        gacha_params(Game::Nap, "5", None),
        vec![
            ("gacha_type", "5001".into()),
            ("real_gacha_type", "5".into()),
            ("init_log_gacha_type", "5001".into()),
            ("init_log_gacha_base_type", "5".into()),
        ]
    );
    assert_eq!(
        gacha_params(Game::Nap, "2", Some("2"))[0],
        ("gacha_type", "2001".into())
    );
    assert_eq!(
        gacha_params(Game::Hk4e, "301", None),
        vec![("gacha_type", "301".into())]
    );
    assert_eq!(
        gacha_params(Game::Hkrpg, "21", None),
        vec![("gacha_type", "21".into())]
    );
}

#[test]
fn every_wish_type_of_every_game_is_asked_for() {
    let asked = |game: Game| -> HashSet<&str> {
        game.pools().iter().map(|pool| pool.wish_types[0]).collect()
    };
    assert_eq!(
        asked(Game::Hk4e),
        ["100", "200", "301", "302", "500"].into()
    );
    assert_eq!(
        asked(Game::Hkrpg),
        ["1", "2", "11", "12", "21", "22"].into()
    );
    assert_eq!(asked(Game::Nap), ["1", "2", "3", "5", "102", "103"].into());
}

#[test]
fn auth_errors_are_recognised() {
    assert!(looks_like_auth_error(-101, ""));
    assert!(looks_like_auth_error(-1, "authkey timeout"));
    assert!(looks_like_auth_error(-1, "auth key time out"));
    assert!(!looks_like_auth_error(-110, "visit too frequently"));
}

#[test]
fn pagination_rejects_repeated_or_missing_cursors_instead_of_calling_them_complete() {
    // A short page can be one that was cut off.
    assert_eq!(
        next_cursor(&page((1..=19).rev()), "0").unwrap(),
        Some("1".into())
    );
    assert_eq!(next_cursor(&[], "1").unwrap(), None);
    assert_eq!(
        next_cursor(&page((20..=39).rev()), "0").unwrap(),
        Some("20".into())
    );
    assert!(next_cursor(&page((20..=39).rev()), "20").is_err());
    let mut nameless = page((20..=39).rev());
    nameless.last_mut().unwrap().id.clear();
    assert!(next_cursor(&nameless, "0").is_err());
}

#[test]
fn a_page_reaches_the_mark_even_when_the_marked_pull_is_gone() {
    assert!(reaches(&page([12, 10, 8]), "10"));
    assert!(reaches(&page([12, 8]), "10"));
    assert!(!reaches(&page([12, 11]), "10"));
    assert!(!reaches(&[], "10"), "an empty page proves nothing");
    assert!(!reaches(&page([3]), "not a number"));
}

#[test]
fn zenless_ranks_are_moved_to_the_scale_of_the_other_games() {
    for (game, reported, stored) in [
        (Game::Hk4e, "5", 5),
        (Game::Hk4e, "3", 3),
        (Game::Hk4e, "2", 0),
        (Game::Nap, "4", 5),
        (Game::Nap, "2", 3),
        (Game::Nap, "5", 0),
        (Game::Nap, "", 0),
        (Game::Nap, "255", 0),
    ] {
        assert_eq!(stored_rank(game, reported), stored, "{game:?} {reported}");
    }
}

fn pull(id: &str, gacha_type: &str) -> Pull {
    Pull {
        id: id.into(),
        game: "nap".into(),
        uid: "1".into(),
        gacha_type: gacha_type.into(),
        gacha_id: String::new(),
        item_id: String::new(),
        name: String::new(),
        item_type: String::new(),
        rank_type: 3,
        time: "2026-08-20 12:00:00".into(),
        lang: String::new(),
        count: 1,
    }
}

#[test]
fn rerun_channels_are_requested_like_the_games_own_history_page() {
    // Exclusive Rescreening (102) and W-Engine Reverberation (103): the pool goes in
    // real_gacha_type next to the base type, without the ordinary channels' internal ids.
    assert_eq!(
        gacha_params(Game::Nap, "102", None),
        vec![
            ("real_gacha_type", "102".into()),
            ("init_log_gacha_base_type", "2".into()),
        ]
    );
    assert_eq!(
        gacha_params(Game::Nap, "103", None),
        vec![
            ("real_gacha_type", "103".into()),
            ("init_log_gacha_base_type", "3".into()),
        ]
    );
    // The base type of the user's own link wins, whichever tab it came from.
    assert_eq!(
        gacha_params(Game::Nap, "102", Some("5"))[1],
        ("init_log_gacha_base_type", "5".into())
    );
    // The same numbers mean nothing for the other games.
    assert_eq!(
        gacha_params(Game::Hk4e, "102", Some("5")),
        vec![("gacha_type", "102".into())]
    );
    assert_eq!(rerun_base_channel(Game::Hkrpg, "102"), None);
}

#[test]
fn the_requested_channel_is_stored_not_the_reported_type() {
    // The API reports rerun records as gacha_type 2 / 3; the pity pool is the channel asked for.
    assert_eq!(stored_gacha_type(Game::Nap, "102", "2".into()), "102");
    assert_eq!(stored_gacha_type(Game::Nap, "103", "3".into()), "103");
    assert_eq!(stored_gacha_type(Game::Nap, "2", "2".into()), "2");
    // Genshin's second banner is reported as 400 under channel 301 and must stay 400.
    assert_eq!(stored_gacha_type(Game::Hk4e, "301", "400".into()), "400");
}

#[test]
fn a_rerun_channel_that_repeats_an_ordinary_one_is_not_trusted() {
    // Healthy: the rerun channel has records of its own.
    let mut pulls = vec![
        pull("1", "2"),
        pull("2", "2"),
        pull("3", "102"),
        pull("4", "103"),
    ];
    assert!(drop_unseparable_rerun_channels(Game::Nap, &mut pulls).is_empty());
    assert_eq!(pulls.len(), 4);

    // A server that ignored real_gacha_type answered 102 with the Exclusive history again.
    // Relabelling it would move every Exclusive pull into Rescreening, so it is dropped.
    let mut pulls = vec![
        pull("1", "2"),
        pull("2", "2"),
        pull("1", "102"),
        pull("2", "102"),
        pull("9", "103"),
    ];
    assert_eq!(
        drop_unseparable_rerun_channels(Game::Nap, &mut pulls),
        [("102", "Exclusive Rescreening")]
    );
    let kept: Vec<_> = pulls
        .iter()
        .map(|p| (p.id.as_str(), p.gacha_type.as_str()))
        .collect();
    assert_eq!(kept, [("1", "2"), ("2", "2"), ("9", "103")]);

    // Other games have no rerun channels, whatever their types look like.
    let mut pulls = vec![pull("1", "301"), pull("1", "102")];
    assert!(drop_unseparable_rerun_channels(Game::Hk4e, &mut pulls).is_empty());
    assert_eq!(pulls.len(), 2);
}

#[test]
fn a_link_has_to_be_of_hoyoverse_of_this_game_and_with_a_key() {
    let url = |host: &str, rest: &str| format!("https://{host}/log?{rest}");
    let good = url(
        "gs.hoyoverse.com",
        "authkey=k%2B&game_biz=hk4e_cn&region=cn_gf01&lang=ja",
    );
    let link = Link::parse(Game::Hk4e, &good).unwrap();
    assert!(link.cn);
    assert!(link.common.contains(&("lang", "en-us".into())));
    assert!(link.common.contains(&("authkey", "k+".into())));
    for (game, bad) in [
        (Game::Hkrpg, good.clone()),
        (Game::Hk4e, good.replace("https", "http")),
        (
            Game::Hk4e,
            url("evil.example", "authkey=k&game_biz=hk4e_global"),
        ),
        (Game::Hk4e, url("gs.hoyoverse.com", "game_biz=hk4e_global")),
        (Game::Hk4e, "no link".into()),
    ] {
        assert!(
            matches!(Link::parse(game, &bad), Err(AppError::InvalidUrl)),
            "{bad}"
        );
    }
}

// ---- Whole downloads, from a history server on this PC ----

impl Server {
    fn for_tests(base: String) -> Self {
        Self {
            http: Http::for_tests(),
            base,
            pause: Duration::ZERO,
            backoff: Backoff {
                first: Duration::from_millis(1),
                ..Backoff::HISTORY
            },
        }
    }
}

/// One pull of the pretend server: wish type, id, name.
type Record = (&'static str, u64, &'static str);

#[derive(Default)]
struct Pretend {
    /// Any order; every page is newest first.
    records: Vec<Record>,
    /// Query strings, as they came.
    asked: Vec<String>,
    /// Answered instead of the history: wish type and message.
    refuse: Vec<(&'static str, &'static str)>,
    /// Wish types something on the way answers for instead of the server.
    garbled: Vec<&'static str>,
    /// The record with this id does not say whose it is.
    unreadable: Option<u64>,
    /// Nor this one how rare its item is.
    without_rarity: Option<u64>,
    /// For so many answers about a wish, records with a lower id than this do not come.
    hides: Vec<(&'static str, usize, u64)>,
    /// After so many answers about a wish something is in the way.
    breaks: Option<(&'static str, usize)>,
    /// Another UID than that of the account, for this id.
    of_another: Option<(u64, &'static str)>,
    /// A wish type that is answered without a history, and without an error.
    without_data: Option<&'static str>,
    /// When the answers are sent, if not at [`DATE`].
    date: Option<&'static str>,
}

fn answer(pretend: &mut Pretend, query: &str) -> String {
    let url = Url::parse(&format!("http://x/?{query}")).unwrap();
    let q: HashMap<String, String> = url.query_pairs().into_owned().collect();
    let channel = ["real_gacha_type", "gacha_type"]
        .iter()
        .find_map(|name| q.get(*name))
        .unwrap()
        .as_str();
    pretend.asked.push(query.to_owned());
    if let Some((_, message)) = pretend.refuse.iter().find(|(wish, _)| *wish == channel) {
        return serde_json::json!({"retcode": -1, "message": message, "data": null}).to_string();
    }
    if pretend.without_data == Some(channel) {
        return r#"{"retcode": 0, "message": "OK", "data": null}"#.into();
    }
    if pretend.garbled.contains(&channel) {
        return "<html>Sign in to this network</html>".into();
    }
    if let Some((wish, answers)) = &mut pretend.breaks
        && *wish == channel
    {
        if *answers == 0 {
            return r#"{"retcode": -1, "message": "system busy", "data": null}"#.into();
        }
        *answers -= 1;
    }
    let mut from = 0;
    if let Some((_, answers, lowest)) = pretend.hides.iter_mut().find(|h| h.0 == channel)
        && *answers > 0
    {
        *answers -= 1;
        from = *lowest;
    }
    let end: u64 = q["end_id"].parse().unwrap();
    let mut found: Vec<&Record> = pretend
        .records
        .iter()
        .filter(|(wish, id, _)| {
            (*wish == channel || (*wish == "400" && channel == "301"))
                && (end == 0 || *id < end)
                && *id >= from
        })
        .collect();
    found.sort_by_key(|(_, id, _)| std::cmp::Reverse(*id));
    let list: Vec<serde_json::Value> = found
        .into_iter()
        .take(PAGE_SIZE)
        .map(|(wish, id, name)| {
            let rank = if pretend.without_rarity == Some(*id) { "x" } else { "3" };
            let of_another = pretend.of_another.filter(|(other, _)| other == id);
            let uid = of_another.map_or("800000009", |(_, uid)| uid);
            let uid = if pretend.unreadable == Some(*id) { "" } else { uid };
            serde_json::json!({
                "uid": uid, "gacha_type": wish, "item_id": "", "count": "1", "name": name, "lang": q["lang"],
                "item_type": "Weapon", "rank_type": rank, "id": id.to_string(),
                "time": clock::format(1_700_000_000 + i64::try_from(*id).unwrap())
            })
        })
        .collect();
    serde_json::json!({"retcode": 0, "message": "OK", "data": {"list": list, "region_time_zone": 8}}).to_string()
}

/// When every answer is sent: an hour after the first second a pull can have here.
const DATE: &str = "Tue, 14 Nov 2023 23:13:20 GMT";

async fn serve(pretend: Pretend) -> (Server, Arc<Mutex<Pretend>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/", listener.local_addr().unwrap());
    let shared = Arc::new(Mutex::new(pretend));
    let state = shared.clone();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let mut request = Vec::new();
            let mut buffer = [0u8; 4096];
            while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                match stream.read(&mut buffer).await {
                    Ok(n) if n > 0 => request.extend_from_slice(&buffer[..n]),
                    _ => break,
                }
            }
            let text = String::from_utf8_lossy(&request).into_owned();
            let query = text
                .split_whitespace()
                .nth(1)
                .and_then(|path| path.split_once('?'))
                .map_or("", |(_, query)| query)
                .to_owned();
            let body = answer(&mut state.lock().unwrap(), &query);
            let date = state.lock().unwrap().date.unwrap_or(DATE);
            let head = format!(
                "HTTP/1.1 200 OK\r\ndate: {date}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all((head + &body).as_bytes()).await;
        }
    });
    (Server::for_tests(base), shared)
}

const LINK: &str =
    "https://gs.hoyoverse.com/log?authkey=secretkey123&game_biz=hk4e_global&region=os_asia&lang=ja";

async fn read(server: &Server, marks: SyncMarks) -> Result<Fetched, AppError> {
    let still_kept = SyncMarks::new();
    read_knowing(server, Known { marks, still_kept }).await
}

async fn read_knowing(server: &Server, known: Known) -> Result<Fetched, AppError> {
    let link = Link::parse(Game::Hk4e, LINK).unwrap();
    read_all(server, Game::Hk4e, &link, &|_, _| {}, &|_, _| known.clone()).await
}

fn weapons(ids: std::ops::RangeInclusive<u64>) -> Vec<Record> {
    ids.map(|id| ("302", id, "Slingshot")).collect()
}

fn asked_of(state: &Arc<Mutex<Pretend>>, channel: &str) -> usize {
    let wanted = format!("gacha_type={channel}&");
    let state = state.lock().unwrap();
    state.asked.iter().filter(|q| q.contains(&wanted)).count()
}

#[tokio::test]
async fn a_download_reads_every_page_and_marks_how_far_each_wish_is_complete() {
    let mut records = weapons(1..=45);
    records.extend([("301", 100, "Slingshot"), ("400", 101, "Slingshot")]);
    let (server, state) = serve(Pretend {
        records,
        ..Pretend::default()
    })
    .await;
    let done = read(&server, SyncMarks::new()).await.unwrap();
    assert_eq!(
        (done.pulls.len(), done.timezone, done.uid.as_str()),
        (47, 8, "800000009")
    );
    assert_eq!(done.warning, None);
    assert_eq!(
        done.marks,
        SyncMarks::from([("302".into(), "45".into()), ("301".into(), "101".into())])
    );
    // Three pages with pulls, and one that shows that there are no more.
    assert_eq!(asked_of(&state, "302"), 4);
    assert!(
        state
            .lock()
            .unwrap()
            .asked
            .iter()
            .all(|q| q.contains("lang=en-us")),
        "names come in English whatever the game runs in"
    );

    // The next one stops at the page that reaches the mark.
    let again = read(&server, done.marks).await.unwrap();
    assert_eq!(again.pulls.len(), 22);
    assert_eq!(asked_of(&state, "302"), 5);
}

fn database(tag: &str) -> (std::path::PathBuf, Db) {
    let folder = std::env::temp_dir().join(format!("wishtory-fetch-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let db = Db::open(&folder.join("wishtory.db")).unwrap();
    (folder, db)
}

/// A refresh as the app does it. Returns the warning.
async fn refresh(server: &Server, db: &Db, full: bool) -> Option<String> {
    let link = Link::parse(Game::Hk4e, LINK).unwrap();
    let known = |uid: &str, now: i64| Known::of(db, (Game::Hk4e, uid), now, full);
    let fetched = read_all(server, Game::Hk4e, &link, &|_, _| {}, &known)
        .await
        .unwrap();
    let warning = fetched.warning.clone();
    let download = fetched.into_download(Game::Hk4e, db.begin_download());
    db.save_download(&download).unwrap();
    warning
}

fn saved(db: &Db) -> usize {
    db.pulls_for("hk4e", "800000009").unwrap().len()
}

#[tokio::test]
async fn a_page_that_is_too_short_is_not_the_end_of_the_list() {
    // The first answer has ten records, and the list goes on behind them.
    let (server, state) = serve(Pretend {
        records: weapons(1..=60),
        hides: vec![("302", 1, 51)],
        ..Pretend::default()
    })
    .await;
    let done = read(&server, SyncMarks::new()).await.unwrap();
    assert_eq!((done.pulls.len(), done.warning), (60, None));
    // Ten, twenty, twenty, ten, and the one with nothing on it.
    assert_eq!(asked_of(&state, "302"), 5);
}

#[tokio::test]
async fn a_list_that_ends_above_a_pull_it_must_have_is_read_again() {
    let (server, state) = serve(Pretend {
        records: weapons(1..=45),
        ..Pretend::default()
    })
    .await;
    let (folder, db) = database("short");
    assert_eq!(refresh(&server, &db, false).await, None);
    let mark = db.sync_marks(Game::Hk4e, "800000009").unwrap();
    // 115 pulls later the server shows only the ten newest, once.
    state.lock().unwrap().records = weapons(1..=160);
    state.lock().unwrap().hides = vec![("302", 2, 151)];
    assert_eq!(refresh(&server, &db, false).await, None);
    assert_eq!(saved(&db), 160);
    assert_ne!(db.sync_marks(Game::Hk4e, "800000009").unwrap(), mark);
    drop(db);
    let _ = std::fs::remove_dir_all(&folder);
}

#[tokio::test]
async fn a_list_that_stays_too_short_is_saved_and_not_called_complete() {
    for (tag, lowest, comes) in [("cut", 151, 10), ("empty", 1_000, 0)] {
        let mut records = weapons(1..=45);
        records.push(("301", 500, "Slingshot"));
        let (server, state) = serve(Pretend {
            records,
            ..Pretend::default()
        })
        .await;
        let (folder, db) = database(tag);
        assert_eq!(refresh(&server, &db, false).await, None);
        let mark = db.sync_marks(Game::Hk4e, "800000009").unwrap();
        state.lock().unwrap().records.extend(weapons(46..=160));
        state.lock().unwrap().hides = vec![("302", 100, lowest)];
        for full in [false, true] {
            let warning = refresh(&server, &db, full).await.unwrap();
            assert!(
                warning.starts_with("The server's list of Weapon Event Wish ended too early"),
                "{warning}"
            );
            assert_eq!(saved(&db), 46 + comes, "{tag}");
            assert_eq!(
                db.sync_marks(Game::Hk4e, "800000009").unwrap()["302"],
                mark["302"]
            );
        }
        // What it leaves out is there the next time, and nothing is left to say.
        state.lock().unwrap().hides.clear();
        assert_eq!(refresh(&server, &db, false).await, None);
        assert_eq!(saved(&db), 161, "{tag}");
        drop(db);
        let _ = std::fs::remove_dir_all(&folder);
    }
}

#[tokio::test]
async fn a_list_that_ends_where_the_server_has_forgotten_the_rest_is_complete() {
    let (server, state) = serve(Pretend {
        records: weapons(1..=45),
        ..Pretend::default()
    })
    .await;
    let (folder, db) = database("forgotten");
    assert_eq!(refresh(&server, &db, false).await, None);
    // Seven months later. By the clock of this PC everything here is years old, which must not matter.
    let later = 210 * 86_400;
    state.lock().unwrap().records = weapons(later..=later + 9);
    state.lock().unwrap().date = Some("Wed, 12 Jun 2024 23:13:20 GMT");
    assert_eq!(refresh(&server, &db, false).await, None);
    assert_eq!(saved(&db), 55);
    let mark = db.sync_marks(Game::Hk4e, "800000009").unwrap()["302"].clone();
    assert_eq!(mark, (later + 9).to_string());
    drop(db);
    let _ = std::fs::remove_dir_all(&folder);
}

#[tokio::test]
async fn what_came_before_a_wish_broke_off_is_saved() {
    let mut records = weapons(1..=60);
    records.push(("200", 100, "Slingshot"));
    let (server, state) = serve(Pretend {
        records,
        breaks: Some(("302", 2)),
        ..Pretend::default()
    })
    .await;
    let done = read(&server, SyncMarks::new()).await.unwrap();
    assert_eq!(done.pulls.len(), 41);
    assert_eq!(done.marks, SyncMarks::from([("200".into(), "100".into())]));
    // From the 21st pull on everything is there. That one is the last that came, so others of its second may be missing.
    assert_eq!(done.parts, [("302".to_owned(), 1_700_000_021)]);
    assert!(!done.empty.contains(&"302".to_owned()));
    let warning = done.warning.unwrap();
    assert!(
        warning.starts_with("Weapon Event Wish could be read only in part. "),
        "{warning}"
    );
    // The next one reads all of it.
    state.lock().unwrap().breaks = None;
    let (folder, db) = database("part");
    assert_eq!(refresh(&server, &db, false).await, None);
    assert_eq!(saved(&db), 61);
    drop(db);
    let _ = std::fs::remove_dir_all(&folder);
}

#[tokio::test]
async fn a_record_of_nobody_or_of_somebody_else_does_not_decide_whose_history_it_is() {
    // The newest record without a name, and one in the middle.
    for (id, other) in [(5, ""), (3, ""), (3, "800000001")] {
        let (server, _) = serve(Pretend {
            records: weapons(1..=5),
            of_another: Some((id, other)),
            ..Pretend::default()
        })
        .await;
        let done = read(&server, SyncMarks::new()).await.unwrap();
        let account = (done.uid.as_str(), done.pulls.len());
        assert_eq!(account, ("800000009", 4), "{id} {other}");
        assert!(done.marks.is_empty(), "the wish is not complete");
        assert_eq!(done.gaps.len(), 1);
        assert!(done.warning.unwrap().contains("1 pull could not be read"));
    }
}

#[tokio::test]
async fn an_answer_without_a_history_is_told_in_whole_sentences() {
    let (server, _) = serve(Pretend {
        records: weapons(1..=5),
        without_data: Some("301"),
        ..Pretend::default()
    })
    .await;
    let warning = read(&server, SyncMarks::new())
        .await
        .unwrap()
        .warning
        .unwrap();
    assert_eq!(
        warning,
        "Character Event Wish could not be read. The server returned an error: the answer had no history in it. Everything else was saved."
    );
}

#[tokio::test]
async fn pulls_known_only_from_a_file_do_not_end_a_download_early() {
    // The newest pulls came from a file, everything older is only on the server.
    let (server, _) = serve(Pretend {
        records: weapons(1..=60),
        ..Pretend::default()
    })
    .await;
    let (folder, db) = database("file");
    let download = async || {
        read(&server, db.sync_marks(Game::Hk4e, "800000009").unwrap())
            .await
            .unwrap()
    };
    let block = |pulls: Vec<Pull>| crate::db::AccountPulls {
        game: Game::Hk4e,
        uid: "800000009".into(),
        tz: 8,
        pulls,
    };
    let newest: Vec<Pull> = download().await.pulls.into_iter().take(30).collect();
    assert_eq!(db.merge_many(&[block(newest)]).unwrap(), 30);
    let first = download().await;
    let saved = db
        .save_download(&Download::of(&db, block(first.pulls), &first.marks))
        .unwrap();
    assert_eq!(saved.added.len(), 30);
    assert_eq!(db.pulls_for("hk4e", "800000009").unwrap().len(), 60);
    // Now it is complete, and only then a refresh is short.
    assert_eq!(download().await.pulls.len(), 20);
    drop(db);
    let _ = std::fs::remove_dir_all(&folder);
}

#[tokio::test]
async fn a_wish_that_fails_does_not_keep_the_others_out() {
    // The first one that is asked for.
    let mut records = weapons(1..=5);
    records.push(("200", 100, "Slingshot"));
    let (server, state) = serve(Pretend {
        records,
        refuse: vec![("301", "broken for secretkey123")],
        ..Pretend::default()
    })
    .await;
    let done = read(&server, SyncMarks::new()).await.unwrap();
    assert_eq!(done.pulls.len(), 6);
    let marks = [("302", "5"), ("200", "100")];
    assert_eq!(
        done.marks,
        marks.map(|(wish, id)| (wish.into(), id.into())).into()
    );
    // Neither is it taken for a wish without pulls.
    let mut empty = done.empty;
    empty.sort();
    assert_eq!(empty, ["100", "500"]);
    assert_eq!(asked_of(&state, "500"), 1);
    let warning = done.warning.unwrap();
    assert!(
        warning.starts_with("Character Event Wish could not be read. "),
        "{warning}"
    );
    assert!(warning.ends_with("Everything else was saved."), "{warning}");
    assert!(
        !warning.contains("secretkey123"),
        "the key stays out of every text"
    );
}

#[tokio::test]
async fn a_rerun_channel_is_not_read_when_the_ordinary_one_could_not_be() {
    // A server that takes 102 for the ordinary channel. Without that one, nobody would notice.
    let (server, _) = serve(Pretend {
        records: vec![("1", 5, "x"), ("102", 7, "x"), ("103", 9, "x")],
        refuse: vec![("2", "broken")],
        ..Pretend::default()
    })
    .await;
    let link = LINK.replace("hk4e", "nap");
    let link = Link::parse(Game::Nap, &link).unwrap();
    let done = read_all(&server, Game::Nap, &link, &|_, _| {}, &|_, _| {
        Known::default()
    })
    .await
    .unwrap();
    let mut saved: Vec<&str> = done.pulls.iter().map(|p| p.gacha_type.as_str()).collect();
    saved.sort_unstable();
    assert_eq!(saved, ["1", "103"]);
    let warning = done.warning.unwrap();
    assert!(
        warning.contains(" and Exclusive Rescreening could not be read. "),
        "{warning}"
    );
}

#[tokio::test]
async fn a_key_that_expires_half_way_ends_the_download_and_names_what_is_missing() {
    let (server, state) = serve(Pretend {
        records: vec![("301", 100, "Slingshot")],
        refuse: vec![("302", "authkey timeout"), ("200", "authkey timeout")],
        ..Pretend::default()
    })
    .await;
    let done = read(&server, SyncMarks::new()).await.unwrap();
    assert_eq!(done.pulls.len(), 1);
    let asked: Vec<usize> = ["301", "302", "200", "500", "100"]
        .map(|wish| asked_of(&state, wish))
        .into();
    // Twice for the first wish: a list ends with a page that has nothing on it.
    assert_eq!(asked.iter().sum::<usize>(), 3, "{asked:?}");
    let warning = done.warning.unwrap();
    for pool in &Game::Hk4e.pools()[1..] {
        assert!(warning.contains(pool.name), "{warning}");
    }
    assert!(warning.contains("link has expired"), "{warning}");
    assert!(done.empty.is_empty(), "nobody asked for the others");
}

#[tokio::test]
async fn a_connection_that_fails_for_two_wishes_in_a_row_ends_the_download() {
    let order: Vec<&str> = Game::Hk4e.pools().iter().map(|p| p.wish_types[0]).collect();
    let (server, state) = serve(Pretend {
        records: vec![(order[0], 100, "Slingshot"), (order[4], 200, "Slingshot")],
        garbled: order[1..4].to_vec(),
        ..Pretend::default()
    })
    .await;
    let done = read(&server, SyncMarks::new()).await.unwrap();
    assert_eq!(done.pulls.len(), 1);
    assert!(asked_of(&state, order[2]) > 0);
    assert_eq!(asked_of(&state, order[3]), 0);
    let warning = done.warning.unwrap();
    assert!(warning.contains("Network problem"), "{warning}");
    assert!(warning.contains(Game::Hk4e.pools()[4].name), "{warning}");
    // From the start: there is nothing to save, and no use in asking for the others.
    let asked = asked_of(&state, order[1]);
    state.lock().unwrap().garbled.clone_from(&order);
    assert!(matches!(
        read(&server, SyncMarks::new()).await,
        Err(AppError::Network(_))
    ));
    assert_eq!(asked_of(&state, order[1]), asked);
}

#[test]
fn the_servers_words_are_shown_without_the_key_and_not_at_any_length() {
    let link = "https://gs.hoyoverse.com/log?authkey=9fJ2kQ0zAa%2BkeyPart7%2F123%3D%3D&game_biz=hk4e_global";
    let link = Link::parse(Game::Hk4e, link).unwrap();
    let quoted = |words: &str| link.quote(words);
    for repeats in [
        "bad key 9fJ2kQ0zAa+keyPart7/123==",
        "bad key 9fJ2kQ0zAa%2BkeyPart7%2F123%3D%3D",
        "bad key 9fJ2kQ0zAa%2bkeyPart7/123==",
        "bad key 9fJ2kQ0zAa%252BkeyPart7%252F123%253D%253D",
        "bad key 9fJ2kQ0zAa&#43;keyPart7&#x2F;123==",
        "bad key 9fJ2kQ0zAa keyPart7/123==",
        "bad key 9fJ2kQ0zAa...",
        "bad key 9fJ2kQ0z...",
        "bad key ...J2kQ0zAa+ke",
    ] {
        assert_eq!(quoted(repeats), None, "{repeats}");
    }
    assert_eq!(quoted("system\n  busy "), Some("system busy".into()));
    assert_eq!(quoted(" "), None);
    let long = quoted(&"请求错误 ".repeat(1000)).unwrap();
    assert_eq!(long.chars().count(), 201);
    assert!(long.ends_with('…'));
}

#[tokio::test]
async fn an_error_that_repeats_the_key_is_shown_without_it() {
    let every_wish = ["301", "302", "200", "500", "100"];
    let (server, _) = serve(Pretend {
        refuse: every_wish
            .map(|wish| (wish, "broken for secretkey123"))
            .to_vec(),
        ..Pretend::default()
    })
    .await;
    let error = read(&server, SyncMarks::new()).await.err().unwrap();
    let text = error.to_string();
    assert!(!text.contains("secretkey123"), "{text}");
    assert!(text.contains("no details given (code -1)"), "{text}");
}

#[tokio::test]
async fn a_wish_with_an_unreadable_record_is_read_again_next_time() {
    let (server, _) = serve(Pretend {
        records: weapons(1..=5),
        unreadable: Some(3),
        ..Pretend::default()
    })
    .await;
    let done = read(&server, SyncMarks::new()).await.unwrap();
    assert_eq!(done.pulls.len(), 4);
    assert!(done.marks.is_empty());
    assert_eq!(
        done.gaps,
        [("302".to_owned(), 1_700_000_003)],
        "so that no counter runs across the place"
    );
    assert!(done.warning.unwrap().contains("1 pull could not be read"));
}

#[tokio::test]
async fn a_record_without_a_readable_rarity_is_saved_without_one() {
    let (server, _) = serve(Pretend {
        records: weapons(1..=5),
        without_rarity: Some(3),
        ..Pretend::default()
    })
    .await;
    let done = read(&server, SyncMarks::new()).await.unwrap();
    let ranks: Vec<u8> = done.pulls.iter().map(|pull| pull.rank_type).collect();
    assert_eq!(
        (ranks, done.gaps, done.warning),
        (vec![3, 3, 0, 3, 3], vec![], None)
    );
}

#[tokio::test]
async fn an_expired_link_is_reported_as_one() {
    let (server, _) = serve(Pretend {
        refuse: vec![("301", "authkey timeout")],
        ..Pretend::default()
    })
    .await;
    assert!(matches!(
        read(&server, SyncMarks::new()).await,
        Err(AppError::AuthExpired)
    ));
}

#[tokio::test]
async fn a_cancelled_download_returns_nothing() {
    let cancel = CancellationToken::new();
    cancel.cancel();
    let result = fetch_all(
        Game::Hk4e,
        LINK,
        &|_, _| {},
        &|_, _| Known::default(),
        &cancel,
    )
    .await;
    assert!(matches!(result, Err(AppError::Cancelled)));
}

#[tokio::test]
async fn a_download_can_be_stopped_while_it_runs() {
    let (server, state) = serve(Pretend {
        records: weapons(1..=200),
        ..Pretend::default()
    })
    .await;
    let link = Link::parse(Game::Hk4e, LINK).unwrap();
    let cancel = CancellationToken::new();
    let report = |message: String, _| {
        if message.ends_with(": 40 pulls read") {
            cancel.cancel();
        }
    };
    let known = |_: &str, _: i64| Known::default();
    let result = read_until_cancelled(&server, Game::Hk4e, &link, &report, &known, &cancel).await;
    assert!(matches!(result, Err(AppError::Cancelled)));
    let pages = asked_of(&state, "302");
    assert!((2..=3).contains(&pages), "{pages}");
    assert_eq!(asked_of(&state, "200"), 0);
}

#[tokio::test]
async fn progress_names_the_wish_and_counts_across_all_of_them() {
    let mut records = weapons(1..=5);
    records.push(("301", 100, "Slingshot"));
    let (server, _) = serve(Pretend {
        records,
        ..Pretend::default()
    })
    .await;
    let lines = Mutex::new(Vec::new());
    let link = Link::parse(Game::Hk4e, LINK).unwrap();
    let report = |message: String, progress: Option<RefreshProgress>| {
        assert!(!message.contains("secretkey123"));
        lines.lock().unwrap().push(progress.unwrap());
    };
    read_all(&server, Game::Hk4e, &link, &report, &|_, _| {
        Known::default()
    })
    .await
    .unwrap();
    let lines = lines.into_inner().unwrap();
    assert_eq!(
        (lines[0].pool_index, lines[0].pool_count, lines[0].pulls),
        (0, 5, 0)
    );
    let last = lines.last().unwrap();
    assert_eq!((last.pool_index, last.pulls), (4, 6));
    assert!(lines.is_sorted_by_key(|p| (p.pool_index, p.pulls)));
}

// ---- A bad connection ----

/// A history server that gets into trouble: `trouble` is asked first, with the number of requests before this one.
async fn troubled(
    records: Vec<Record>,
    trouble: impl Fn(usize) -> Option<Answer> + Send + Sync + 'static,
) -> (Server, TestServer) {
    let pretend = Mutex::new(Pretend {
        records,
        ..Pretend::default()
    });
    let running = TestServer::start(move |seen, before| {
        trouble(before).unwrap_or_else(|| {
            let (_, query) = seen.target.split_once('?').unwrap();
            Answer::ok(answer(&mut pretend.lock().unwrap(), query))
        })
    })
    .await;
    (Server::for_tests(format!("{}/", running.url)), running)
}

#[tokio::test]
async fn a_page_whose_connection_broke_off_is_asked_for_again() {
    // Of the 45 pulls of one wish, the second page is cut short twice and then answered with an error of the server.
    let (server, _running) = troubled(weapons(1..=45), |before| match before {
        3 | 4 => Some(Answer::ok("{\"retcode\": 0, \"data\"").cut_after(5)),
        5 => Some(Answer::new(502, "bad gateway")),
        _ => None,
    })
    .await;
    let done = read(&server, SyncMarks::new()).await.unwrap();
    assert_eq!((done.pulls.len(), done.warning), (45, None));
}

#[tokio::test]
async fn a_server_in_trouble_is_not_waited_for_as_long_for_every_wish() {
    let (server, running) = troubled(vec![], |_| Some(Answer::new(502, "bad gateway"))).await;
    let error = read(&server, SyncMarks::new()).await.err().unwrap();
    assert!(error.to_string().contains("HTTP 502"), "{error}");
    // Every wish is asked for: it may be the trouble of one alone.
    assert_eq!(running.count(), 6 + 4 * 3);
}

#[tokio::test]
async fn being_asked_to_slow_down_does_not_throw_away_what_was_read() {
    let slow_down = r#"{"retcode": -110, "message": "visit too frequently", "data": null}"#;
    let (server, running) = troubled(weapons(1..=45), move |before| match before {
        // Both ways the servers say it, more often than twice.
        3 | 4 | 6 => Some(Answer::ok(slow_down)),
        5 => Some(Answer::new(429, "")),
        _ => None,
    })
    .await;
    let lines = Mutex::new(Vec::new());
    let link = Link::parse(Game::Hk4e, LINK).unwrap();
    let report = |message: String, _| lines.lock().unwrap().push(message);
    let done = read_all(&server, Game::Hk4e, &link, &report, &|_, _| {
        Known::default()
    })
    .await
    .unwrap();
    assert_eq!((done.pulls.len(), done.warning), (45, None));
    assert_eq!(
        running.count(),
        5 + 3 + 4,
        "five wishes, three more pages (the last one is empty), four refusals"
    );
    let said = lines.into_inner().unwrap().join("\n");
    assert!(said.contains("asked Wishtory to slow down"), "{said}");
}

#[tokio::test]
async fn a_connection_that_stays_broken_ends_the_download_without_showing_the_link() {
    let (server, running) = troubled(weapons(1..=5), |_| Some(Answer::ok("x").cut_after(0))).await;
    let error = read(&server, SyncMarks::new()).await.err().unwrap();
    assert!(matches!(error, AppError::Network(_)), "{error}");
    let text = error.to_string();
    assert!(
        !text.contains("secretkey123") && !text.contains("http"),
        "{text}"
    );
    assert_eq!(running.count(), 6);
}
