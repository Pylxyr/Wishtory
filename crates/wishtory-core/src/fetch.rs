//! History download. The pasted or extracted link is only used to read parameters; requests always go to the official
//! API base chosen below (never to a host from the input), so the authkey cannot be redirected elsewhere (redirects
//! are disabled as well).

use crate::{
    clock,
    db::{AccountPulls, Db, Download, SyncMarks, Ticket},
    error::AppError,
    logging::Level,
    models::{Game, PoolSpec, Pull, is_uid, shared_wish_type},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};
use tokio::time::sleep;
use tokio_util::sync::CancellationToken;
use url::Url;

const PAGE_SIZE: usize = 20;
/// Hard stop per banner (100 000 pulls). Protects against a server that never ends the list.
const MAX_PAGES: u32 = 5_000;
/// Names are asked for in English whatever language the game runs in, so that every record says the same about an
/// item as every other source does.
const LANG: &str = "en-us";

/// Which wish a refresh is reading.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RefreshProgress {
    pub pool_label: String,
    /// Counted from 0.
    pub pool_index: usize,
    pub pool_count: usize,
    /// Pulls read so far, in all pools together.
    pub pulls: usize,
}

/// Receives short status lines and how far the download is. Never a link or authkey.
pub type Report<'a> = &'a (dyn Fn(String, Option<RefreshProgress>) + Send + Sync);

/// What is saved of the account behind the link.
#[derive(Debug, Clone, Default)]
pub struct Known {
    /// Up to which id each wish type is complete. A wish type without one is read as far as the server goes.
    pub marks: SyncMarks,
    /// The oldest saved id of each wish type that came from the server and that it must still have. A list that ends above
    /// it ended too early.
    pub still_kept: SyncMarks,
}

impl Known {
    /// For a download that begins at this moment, in seconds of UTC; a `full` one is read as far as the server goes.
    pub fn of(db: &Db, (game, uid): (Game, &str), now: i64, full: bool) -> Self {
        let marks = if full {
            SyncMarks::new()
        } else {
            db.sync_marks(game, uid).unwrap_or_default()
        };
        Self {
            marks,
            still_kept: db.still_kept(game, uid, now).unwrap_or_default(),
        }
    }
}

/// Asked once, with the UID and the present moment in seconds of UTC.
pub type AskKnown<'a> = &'a (dyn Fn(&str, i64) -> Known + Send + Sync);

pub struct Fetched {
    pub uid: String,
    pub timezone: i32,
    pub pulls: Vec<Pull>,
    /// The newest id of every wish type that was read to its end, or to where it was saved already.
    pub marks: SyncMarks,
    /// The wish types the server has nothing of.
    pub empty: Vec<String>,
    /// Where a record of a wish type could not be read, in seconds on the server's clock.
    pub gaps: Vec<(String, i64)>,
    /// The wish types that were read only in part: from now back to this moment, in seconds on the server's clock.
    pub parts: Vec<(String, i64)>,
    /// When the server gave its first answer, in seconds of UTC and by its own clock.
    pub read_at: i64,
    /// Set when something is missing.
    pub warning: Option<String>,
}

impl Fetched {
    /// Ready to be saved, for a download that began with this ticket.
    pub fn into_download(self, game: Game, began: Ticket) -> Download {
        Download {
            account: AccountPulls {
                game,
                uid: self.uid,
                tz: self.timezone,
                pulls: self.pulls,
            },
            marks: self.marks,
            empty: self.empty,
            gaps: self.gaps,
            parts: self.parts,
            read_at: self.read_at,
            began,
        }
    }
}

#[derive(Deserialize)]
struct Resp {
    retcode: i64,
    #[serde(default)]
    message: String,
    data: Option<Data>,
}
#[derive(Deserialize)]
struct Data {
    #[serde(default)]
    list: Vec<Item>,
    region_time_zone: Option<i32>,
}
#[derive(Deserialize)]
#[allow(
    clippy::struct_field_names,
    reason = "mirrors the field names of the history API"
)]
struct Item {
    #[serde(default)]
    uid: String,
    #[serde(default)]
    gacha_type: String,
    #[serde(default)]
    gacha_id: String,
    #[serde(default)]
    item_id: String,
    #[serde(default)]
    count: String,
    #[serde(default)]
    time: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    lang: String,
    #[serde(default)]
    item_type: String,
    #[serde(default)]
    rank_type: String,
    #[serde(default)]
    id: String,
}

fn api_base(game: Game, cn: bool) -> &'static str {
    match (game, cn) {
        (Game::Hk4e, false) => {
            "https://public-operation-hk4e-sg.hoyoverse.com/gacha_info/api/getGachaLog"
        }
        (Game::Hk4e, true) => "https://public-operation-hk4e.mihoyo.com/gacha_info/api/getGachaLog",
        (Game::Hkrpg, false) => {
            "https://public-operation-hkrpg-sg.hoyoverse.com/common/gacha_record/api/getGachaLog"
        }
        (Game::Hkrpg, true) => {
            "https://public-operation-hkrpg.mihoyo.com/common/gacha_record/api/getGachaLog"
        }
        (Game::Nap, false) => {
            "https://public-operation-nap-sg.hoyoverse.com/common/gacha_record/api/getGachaLog"
        }
        (Game::Nap, true) => {
            "https://public-operation-nap.mihoyo.com/common/gacha_record/api/getGachaLog"
        }
    }
}

/// The ordinary channel a Zenless rerun channel belongs to: Exclusive Rescreening (102) is the
/// agent channel's selectable rerun, W-Engine Reverberation (103) the W-Engine channel's.
fn rerun_base_channel(game: Game, channel: &str) -> Option<&str> {
    let base = shared_wish_type(game.as_str(), channel);
    (game == Game::Nap && base != channel).then_some(base)
}

/// The `gacha_type` to store for a record read from `channel`. The history API reports the rerun
/// channels' records with the ordinary channel's type (2 / 3), which would put Rescreening
/// searches into the Exclusive pity counter, so the channel that was asked for is stored instead.
fn stored_gacha_type(game: Game, channel: &str, reported: String) -> String {
    if rerun_base_channel(game, channel).is_some() || reported.is_empty() {
        channel.to_string()
    } else {
        reported
    }
}

/// The rank on the 3, 4, 5 scale every saved pull uses. Zenless numbers its B, A and S ranks 2, 3 and 4.
fn stored_rank(game: Game, reported: &str) -> Option<u8> {
    let rank: u8 = reported.parse().ok()?;
    let rank = if game == Game::Nap {
        rank.checked_add(1)?
    } else {
        rank
    };
    (3..=5).contains(&rank).then_some(rank)
}

/// ZZZ uses an internal channel id plus its normalized channel id. The endpoint
/// returns an empty list when only `real_gacha_type` is supplied.
///
/// The rerun channels (102 / 103) are requested the way the game's own history page asks for
/// them: `real_gacha_type` plus the `init_log_gacha_base_type` of the page the link came from
/// (falling back to the ordinary channel's number). Sending the internal `gacha_type` ids of the
/// ordinary channels with them makes the server ignore the request.
fn gacha_params(
    game: Game,
    channel: &str,
    url_base_type: Option<&str>,
) -> Vec<(&'static str, String)> {
    if let Some(base) = rerun_base_channel(game, channel) {
        return vec![
            ("real_gacha_type", channel.to_string()),
            (
                "init_log_gacha_base_type",
                url_base_type.unwrap_or(base).to_string(),
            ),
        ];
    }
    if game == Game::Nap {
        let internal = match channel {
            "1" => "1001",
            "2" => "2001",
            "3" => "3001",
            "5" => "5001",
            _ => channel,
        };
        vec![
            ("gacha_type", internal.to_string()),
            ("real_gacha_type", channel.to_string()),
            ("init_log_gacha_type", internal.to_string()),
            ("init_log_gacha_base_type", channel.to_string()),
        ]
    } else {
        vec![("gacha_type", channel.to_string())]
    }
}

fn is_hoyo_host(h: &str) -> bool {
    ["hoyoverse.com", "mihoyo.com"]
        .iter()
        .any(|d| h == *d || h.ends_with(&format!(".{d}")))
}

/// Fallback only: the API normally reports `region_time_zone` itself.
/// Covers the region names of all three games (`os_usa` / `prod_official_usa` / `prod_gf_us`, ...).
pub fn tz_from_region(region: &str) -> i32 {
    let r = region.to_ascii_lowercase();
    if r.ends_with("_usa") || r.ends_with("_us") {
        -5
    } else if r.ends_with("_euro") || r.ends_with("_eur") || r.ends_with("_eu") {
        1
    } else {
        8
    }
}

fn looks_like_auth_error(code: i64, message: &str) -> bool {
    // Servers word this differently ("authkey timeout", "auth key time out"), so ignore spacing.
    let squashed: String = message
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect();
    matches!(code, -100 | -101) || squashed.contains("authkey")
}

/// What a history link says. Its host decides nothing but whether the link is one at all.
struct Link {
    /// Parameters every request repeats.
    common: Vec<(&'static str, String)>,
    region: String,
    /// Whether the account plays on a server in mainland China.
    cn: bool,
    /// `init_log_gacha_base_type` of the page the game opened, if it had one.
    base_type: Option<String>,
}

impl Link {
    fn parse(game: Game, text: &str) -> Result<Self, AppError> {
        let url = Url::parse(text.trim()).map_err(|_| AppError::InvalidUrl)?;
        if url.scheme() != "https" || !url.host_str().is_some_and(is_hoyo_host) {
            return Err(AppError::InvalidUrl);
        }
        let mut p: HashMap<String, String> = url.query_pairs().into_owned().collect();
        let mut take = |key: &str| p.remove(key).filter(|v| !v.is_empty());
        let authkey = take("authkey").ok_or(AppError::InvalidUrl)?;
        let biz = take("game_biz").unwrap_or_default();
        if !biz.starts_with(game.as_str()) {
            return Err(AppError::InvalidUrl);
        }
        let region = take("region").unwrap_or_default();
        Ok(Self {
            cn: biz.ends_with("_cn"),
            base_type: take("init_log_gacha_base_type")
                .filter(|v| v.bytes().all(|b| b.is_ascii_digit())),
            common: vec![
                (
                    "authkey_ver",
                    take("authkey_ver").unwrap_or_else(|| "1".into()),
                ),
                ("sign_type", take("sign_type").unwrap_or_else(|| "2".into())),
                (
                    "auth_appid",
                    take("auth_appid").unwrap_or_else(|| "webview_gacha".into()),
                ),
                ("lang", LANG.into()),
                ("region", region.clone()),
                ("game_biz", biz),
                ("authkey", authkey),
            ],
            region,
        })
    }

    /// The server's own words as far as they may be shown: at a length somebody reads, and not at all when they
    /// repeat the key. A server that quotes the address does it in one encoding or another, but every encoding leaves
    /// letters and digits as they are, so the key is known by its runs of those.
    /// A part of a run is enough to know it by, because a server may shorten what it quotes.
    fn quote(&self, words: &str) -> Option<String> {
        const LONGEST: usize = 200;
        const TELLING: usize = 8;
        let runs = self
            .common
            .iter()
            .filter(|(name, _)| *name == "authkey")
            .flat_map(|(_, key)| key.split(|c: char| !c.is_ascii_alphanumeric()));
        let longest = runs.clone().map(str::len).max().unwrap_or(0);
        let repeats_key = runs
            .filter(|run| run.len() >= longest.clamp(1, TELLING))
            .flat_map(|run| {
                (0..=run.len().saturating_sub(TELLING))
                    .map(|at| run[at..].get(..TELLING).unwrap_or(run))
            })
            .any(|part| words.contains(part));
        let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
        if words.is_empty() || repeats_key {
            return None;
        }
        let mut shown: String = words.chars().take(LONGEST).collect();
        if shown.len() < words.len() {
            shown.push('…');
        }
        Some(shown)
    }
}

/// Where the history is asked for.
struct Server {
    client: reqwest::Client,
    base: String,
    /// Between two requests, to be polite to the API.
    pause: Duration,
}

impl Server {
    fn official(game: Game, cn: bool) -> Result<Self, AppError> {
        Ok(Self {
            client: crate::net::client_builder()
                .timeout(Duration::from_secs(20))
                .redirect(reqwest::redirect::Policy::none()) // the authkey must never follow a redirect
                .build()?,
            base: api_base(game, cn).into(),
            pause: Duration::from_millis(400),
        })
    }
}

/// Everything one history request needs besides the channel and the page.
struct Source<'a> {
    server: &'a Server,
    game: Game,
    link: &'a Link,
    report: Report<'a>,
    known: AskKnown<'a>,
}

/// Downloads the history behind a link. Dropped at once, with nothing returned, when `cancel` is triggered.
pub async fn fetch_all(
    game: Game,
    history_url: &str,
    report: Report<'_>,
    known: AskKnown<'_>,
    cancel: &CancellationToken,
) -> Result<Fetched, AppError> {
    if cancel.is_cancelled() {
        return Err(AppError::Cancelled); // before any request
    }
    let link = Link::parse(game, history_url)?;
    let server = Server::official(game, link.cn)?;
    read_until_cancelled(&server, game, &link, report, known, cancel).await
}

async fn read_until_cancelled(
    server: &Server,
    game: Game,
    link: &Link,
    report: Report<'_>,
    known: AskKnown<'_>,
    cancel: &CancellationToken,
) -> Result<Fetched, AppError> {
    cancel
        .run_until_cancelled(read_all(server, game, link, report, known))
        .await
        .unwrap_or(Err(AppError::Cancelled))
}

/// The wishes that could not be read to their end, by the reason.
#[derive(Default)]
struct Failures(Vec<Failure>);

struct Failure {
    error: AppError,
    missing: Vec<&'static PoolSpec>,
    in_part: Vec<&'static PoolSpec>,
}

impl Failures {
    fn add(&mut self, error: AppError) -> &mut Failure {
        let is_last = |last: &Failure| last.error.to_string() == error.to_string();
        if !self.0.last().is_some_and(is_last) {
            self.0.push(Failure {
                error,
                missing: Vec::new(),
                in_part: Vec::new(),
            });
        }
        let last = self.0.len() - 1;
        &mut self.0[last]
    }

    /// Why this wish is missing, or a part of it.
    fn of(&mut self, channel: &str) -> Option<&mut Failure> {
        let is_it = |wish: &&PoolSpec| wish.wish_types[0] == channel;
        self.0
            .iter_mut()
            .find(|failure| failure.missing.iter().chain(&failure.in_part).any(is_it))
    }

    /// Which wishes are missing, and why.
    fn notes(&self) -> impl Iterator<Item = String> {
        self.0.iter().map(|failure| {
            let what = match (&failure.missing[..], &failure.in_part[..]) {
                (missing, []) => format!("{} could not be read.", names_of(missing)),
                ([], part) => format!("{} could be read only in part.", names_of(part)),
                (missing, part) => format!(
                    "{} could not be read, and {} only in part.",
                    names_of(missing),
                    names_of(part)
                ),
            };
            let why = failure.error.to_string();
            let stop = if why.ends_with(['.', '!', '?', '…']) {
                ""
            } else {
                "."
            };
            format!("{what} {why}{stop}")
        })
    }
}

fn names_of(wishes: &[&PoolSpec]) -> String {
    let names: Vec<&str> = wishes.iter().map(|wish| wish.name).collect();
    match &names[..] {
        [first @ .., last] if !first.is_empty() => format!("{} and {last}", first.join(", ")),
        names => names.concat(),
    }
}

/// What the answers say about the account as a whole.
#[derive(Default)]
struct Answers {
    /// An authkey belongs to exactly one account, so the first record that names one names it for all.
    uid: Option<String>,
    timezone: Option<i32>,
    /// When the first of them came, in seconds of UTC.
    began: Option<i64>,
    known: Known,
}

/// A wish that was read, whole or not.
struct Reading {
    pool: &'static PoolSpec,
    step: Step,
    channel: Channel,
}

impl Reading {
    fn wish_type(&self) -> &'static str {
        self.pool.wish_types[0]
    }

    /// Whether the list ended although the server must have more: a pull that it once sent, and that is not old enough to
    /// be forgotten, did not come.
    fn ended_too_early(&self, known: &Known) -> bool {
        let kept = known.still_kept.get(self.wish_type());
        let kept = kept.and_then(|id| id.parse::<u64>().ok());
        matches!(self.channel.end, End::List)
            && kept.is_some_and(|kept| self.channel.oldest.is_none_or(|oldest| oldest > kept))
    }
}

async fn read_all(
    server: &Server,
    game: Game,
    link: &Link,
    report: Report<'_>,
    known: AskKnown<'_>,
) -> Result<Fetched, AppError> {
    let source = Source {
        server,
        game,
        link,
        report,
        known,
    };
    let mut answers = Answers::default();
    let mut readings: Vec<Reading> = Vec::new();
    let mut failures = Failures::default();
    // Whether the server answered when the wish before this one was read.
    let mut is_there = false;
    let pools = game.pools();
    for (done, pool) in pools.iter().enumerate() {
        let channel = pool.wish_types[0];
        // What came back for a rerun channel cannot be judged without the ordinary one; see
        // `drop_unseparable_rerun_channels`.
        if let Some(failure) = rerun_base_channel(game, channel).and_then(|base| failures.of(base))
        {
            failure.missing.push(pool);
            continue;
        }
        let step = Step {
            name: pool.name,
            index: done,
            before: readings.iter().map(|r| r.channel.pulls.len()).sum(),
        };
        source.say(&step, "starting", 0);
        let mut read = fetch_channel(&source, channel, &step, &mut answers).await;
        let pulls = read.pulls.len();
        // The other wishes are still read: one the server cannot answer for would keep them out every time.
        let no_use = if let Some(error) = read.end.take_error() {
            wlog!(
                Level::Warn,
                "{}: banner {channel} could not be read, or only {pulls} pull(s) of it: {error}",
                game.as_str()
            );
            source.say(&step, "could not be read", pulls);
            let no_use = match error {
                AppError::AuthExpired => true,
                // Without a connection, or while the server wants to be left alone, one wish more is one wait
                // more. After a wish that worked it is worth a second try.
                AppError::Network(_) | AppError::RateLimited => {
                    !std::mem::replace(&mut is_there, false)
                }
                _ => {
                    is_there = true;
                    false
                }
            };
            let failure = failures.add(error);
            if pulls == 0 {
                failure.missing.push(pool);
            } else {
                failure.in_part.push(pool);
            }
            if no_use {
                failure.missing.extend(&pools[done + 1..]);
            }
            no_use
        } else {
            is_there = true;
            source.say(&step, &format!("done, {}", count(pulls)), pulls);
            wlog!(
                Level::Debug,
                "{}: banner {channel} read ({pulls} pulls)",
                game.as_str()
            );
            false
        };
        readings.push(Reading {
            pool,
            step,
            channel: read,
        });
        if no_use {
            break;
        }
        if done + 1 < pools.len() {
            sleep(server.pause).await; // nothing follows the last one
        }
    }
    let cut_short = read_again_what_ended_too_early(&source, &mut readings, &mut answers).await;
    collect(game, link, answers, readings, (failures, cut_short))
}

/// Whether a list is as long as it has to be can be told only when the account is known, so this comes after all of
/// them. One that is too short is read a second time. Returns the wishes that were too short then as well.
async fn read_again_what_ended_too_early(
    source: &Source<'_>,
    readings: &mut Vec<Reading>,
    answers: &mut Answers,
) -> Vec<&'static PoolSpec> {
    let mut cut_short: Vec<&'static PoolSpec> = Vec::new();
    for reading in readings.iter_mut() {
        if !reading.ended_too_early(&answers.known) {
            continue;
        }
        let (wish_type, step) = (reading.wish_type(), &reading.step);
        wlog!(
            Level::Warn,
            "{}: the list of banner {wish_type} ended too early, reading it once more",
            source.game.as_str()
        );
        source.say(step, "the list ended too early, reading it once more", 0);
        sleep(source.server.pause).await;
        let again = fetch_channel(source, wish_type, step, answers).await;
        let first = std::mem::replace(&mut reading.channel, again);
        reading.channel.add_missing(first.pulls);
        if matches!(reading.channel.end, End::Error(_)) || reading.ended_too_early(&answers.known) {
            reading.channel.end = End::TooEarly;
            cut_short.push(reading.pool);
        }
    }
    // Without the whole list of the ordinary channel a rerun channel cannot be judged.
    let game = source.game;
    readings.retain(|reading| {
        let base = rerun_base_channel(game, reading.wish_type());
        let is_there = |wish_type| {
            let is_it = |wish: &&PoolSpec| wish.wish_types[0] == wish_type;
            !cut_short.iter().any(is_it)
        };
        let can_be_judged = base.is_none_or(is_there);
        if !can_be_judged && is_there(reading.wish_type()) {
            cut_short.push(reading.pool);
        }
        can_be_judged
    });
    cut_short
}

/// Puts the wishes together.
fn collect(
    game: Game,
    link: &Link,
    answers: Answers,
    readings: Vec<Reading>,
    (mut failures, cut_short): (Failures, Vec<&'static PoolSpec>),
) -> Result<Fetched, AppError> {
    let mut pulls: Vec<Pull> = Vec::new();
    let mut marks = SyncMarks::new();
    let mut empty: Vec<String> = Vec::new();
    let mut gaps: Vec<(String, i64)> = Vec::new();
    let mut parts: Vec<(String, i64)> = Vec::new();
    let mut unreadable = 0usize;
    for reading in readings {
        let wish_type = reading.wish_type();
        let read = reading.channel;
        unreadable += read.skipped;
        let is_whole = matches!(read.end, End::Mark | End::List);
        if is_whole || matches!(read.end, End::Error(_)) {
            gaps.extend(read.gaps.iter().map(|at| (wish_type.to_owned(), *at)));
        }
        match read.newest {
            // With a record missing the wish is not complete, so the next refresh reads it again.
            _ if read.skipped > 0 && is_whole => {}
            Some(id) if is_whole => {
                marks.insert(wish_type.to_owned(), id);
            }
            None if is_whole => empty.push(wish_type.to_owned()),
            _ => {}
        }
        if matches!(read.end, End::Error(_)) {
            let oldest = read
                .pulls
                .iter()
                .filter_map(|p| clock::parse(&p.time))
                .min();
            parts.extend(oldest.map(|at| (wish_type.to_owned(), at)));
        }
        pulls.extend(read.pulls);
    }
    // Things worth telling the person besides.
    let mut notes: Vec<String> = Vec::new();
    notes.extend(unreadable_note(unreadable));
    if !cut_short.is_empty() {
        notes.push(format!(
            "The server's list of {} ended too early, so pulls are missing there. The next refresh reads it again.",
            names_of(&cut_short)
        ));
    }
    for (channel, name) in drop_unseparable_rerun_channels(game, &mut pulls) {
        // Nothing is known about how far it is complete, so the mark of the last time stays.
        marks.remove(channel);
        gaps.retain(|(wish_type, _)| wish_type != channel);
        parts.retain(|(wish_type, _)| wish_type != channel);
        wlog!(
            Level::Warn,
            "{}: channel {channel} repeated another channel's records and was not saved",
            game.as_str()
        );
        notes.push(format!(
            "{name} could not be told apart from the ordinary channel, so it was not saved."
        ));
    }

    if !failures.0.is_empty() {
        if pulls.is_empty() {
            return Err(failures.0.swap_remove(0).error);
        }
        notes.extend(failures.notes());
        notes.push("Everything else was saved.".into());
    }

    let uid = answers
        .uid
        .filter(|_| !pulls.is_empty())
        .ok_or_else(|| AppError::Api("No pulls were returned for this account yet.".into()))?;
    Ok(Fetched {
        uid,
        timezone: answers
            .timezone
            .unwrap_or_else(|| tz_from_region(&link.region)),
        pulls,
        marks,
        empty,
        gaps,
        parts,
        read_at: answers.began.unwrap_or_else(clock::utc_now),
        warning: (!notes.is_empty()).then(|| notes.join(" ")),
    })
}

fn count(pulls: usize) -> String {
    match pulls {
        1 => "1 pull".into(),
        n => format!("{n} pulls"),
    }
}

/// The line for the refresh summary when the server sent rows that could not be stored.
fn unreadable_note(count: usize) -> Option<String> {
    match count {
        0 => None,
        1 => Some("1 pull could not be read and was not saved.".into()),
        n => Some(format!("{n} pulls could not be read and were not saved.")),
    }
}

/// The wish being read, for status lines.
struct Step {
    name: &'static str,
    index: usize,
    /// Pulls read in the wishes before it.
    before: usize,
}

impl Source<'_> {
    /// The part before the first colon in a status line names the wish.
    fn say(&self, step: &Step, message: &str, read: usize) {
        (self.report)(
            format!("{}: {message}", step.name),
            Some(RefreshProgress {
                pool_label: step.name.into(),
                pool_index: step.index,
                pool_count: self.game.pools().len(),
                pulls: step.before + read,
            }),
        );
    }
}

/// How the reading of a wish type ended.
enum End {
    /// Where everything older is saved already.
    Mark,
    /// Where the server has nothing more.
    List,
    /// There too, although it must have more.
    TooEarly,
    /// Before that. What came until then is worth saving all the same: by the next refresh the server may have forgotten
    /// it.
    Error(Option<AppError>),
}

impl End {
    fn take_error(&mut self) -> Option<AppError> {
        match self {
            End::Error(error) => error.take(),
            _ => None,
        }
    }
}

/// One wish type.
struct Channel {
    pulls: Vec<Pull>,
    /// `None` when the server has nothing for this wish type.
    newest: Option<String>,
    /// The oldest id that came.
    oldest: Option<u64>,
    /// Records that could not be read.
    skipped: usize,
    /// Their moments. For one without a time, that of the pull beside it.
    gaps: Vec<i64>,
    end: End,
}

impl Channel {
    /// Adds what an earlier reading had and this one has not.
    fn add_missing(&mut self, pulls: Vec<Pull>) {
        let here: HashSet<String> = self.pulls.iter().map(|pull| pull.id.clone()).collect();
        self.pulls
            .extend(pulls.into_iter().filter(|pull| !here.contains(&pull.id)));
    }
}

/// History arrives newest first. A finished download leaves a mark: the newest id up to which this wish type is
/// completely saved. The next one stops at the page that reaches the mark, so it costs one request per wish instead of
/// the whole history. Seeing saved pulls proves nothing by itself: they may come from a file that holds only the newest
/// ones.
async fn fetch_channel(
    source: &Source<'_>,
    channel: &str,
    step: &Step,
    answers: &mut Answers,
) -> Channel {
    let game = source.game;
    let mut read = Channel {
        pulls: Vec::new(),
        newest: None,
        oldest: None,
        skipped: 0,
        gaps: Vec::new(),
        end: End::List,
    };
    // Whether nothing of the list could be read so far, not even a time.
    let mut newest_is_unknown = false;
    let mut end_id = "0".to_string();
    for page in 1..=MAX_PAGES {
        let so_far = read.pulls.len();
        let say = |message: &str| source.say(step, message, so_far);
        let asked = request_page(source, channel, (page, &end_id), &say);
        let Page {
            list,
            timezone,
            sent,
        } = match asked.await {
            Ok(page) => page,
            Err(error) => {
                read.end = End::Error(Some(error));
                break;
            }
        };
        answers.timezone = answers.timezone.or(timezone);
        let now = sent.unwrap_or_else(clock::utc_now);
        answers.began.get_or_insert(now);
        if answers.uid.is_none()
            && let Some(named) = list.iter().find(|i| is_uid(&i.uid))
        {
            answers.known = (source.known)(&named.uid, now);
            answers.uid = Some(named.uid.clone());
        }
        let next = next_cursor(&list, &end_id);
        if read.newest.is_none() {
            read.newest = list
                .first()
                .map(|i| i.id.clone())
                .filter(|id| !id.is_empty());
        }
        let ids = list.iter().filter_map(|i| i.id.parse().ok());
        read.oldest = ids.chain(read.oldest).min();
        let mark = answers.known.marks.get(channel);
        let reached = mark.is_some_and(|mark| reaches(&list, mark));
        for it in list {
            let rank_type = stored_rank(game, &it.rank_type);
            let at = clock::parse(&it.time);
            // An unreadable rarity must not be stored as 3-star, and a pull of nobody, or of somebody else, not as one of
            // this account.
            let is_whole = !it.id.is_empty() && answers.uid.as_ref() == Some(&it.uid);
            let (Some(rank_type), Some(_), true) = (rank_type, at, is_whole) else {
                read.skipped += 1;
                match at.or_else(|| clock::parse(&read.pulls.last()?.time)) {
                    Some(at) => read.gaps.push(at),
                    None => newest_is_unknown = true,
                }
                continue;
            };
            if std::mem::take(&mut newest_is_unknown) {
                read.gaps.extend(at);
            }
            read.pulls.push(Pull {
                id: it.id,
                game: game.as_str().into(),
                uid: it.uid,
                gacha_type: stored_gacha_type(game, channel, it.gacha_type),
                gacha_id: it.gacha_id,
                item_id: it.item_id,
                name: it.name,
                item_type: it.item_type,
                rank_type,
                time: it.time,
                lang: it.lang,
                count: it.count.parse().unwrap_or(1),
            });
        }
        source.say(
            step,
            &format!("{} read", count(read.pulls.len())),
            read.pulls.len(),
        );
        if reached {
            source.say(step, "everything older is already saved", read.pulls.len());
            read.end = End::Mark;
            break;
        }
        end_id = match next {
            Ok(None) => break,
            Ok(Some(id)) if page < MAX_PAGES => id,
            Ok(Some(_)) => {
                read.end = End::Error(Some(AppError::Api(
                    "This wish exceeds the 100,000-pull safety limit and was not fully fetched."
                        .into(),
                )));
                break;
            }
            Err(error) => {
                read.end = End::Error(Some(error));
                break;
            }
        };
        sleep(source.server.pause).await; // be polite to the API
    }
    if read.skipped > 0 {
        wlog!(
            Level::Warn,
            "{}: {} pull(s) of banner {channel} were skipped (unreadable rarity, id, time or account)",
            game.as_str(),
            read.skipped
        );
    }
    read
}

/// Whether a page goes back to the mark or past it. Ids only grow, and the mark itself may be gone by now: the server
/// forgets old pulls.
fn reaches(page: &[Item], mark: &str) -> bool {
    let Ok(mark) = mark.parse::<u64>() else {
        return false;
    };
    page.iter()
        .any(|i| i.id.parse::<u64>().is_ok_and(|id| id <= mark))
}

/// Where the next page starts, or `None` after the last one. A page with fewer records than were asked for is not taken
/// for the last: only one with none is. That is one request more for a wish that is read to its end, and without it a page
/// that came too short would lose everything behind it.
fn next_cursor(page: &[Item], current: &str) -> Result<Option<String>, AppError> {
    let last = match page {
        [.., last] => &last.id,
        [] => return Ok(None),
    };
    if last.is_empty() {
        if page.len() < PAGE_SIZE {
            return Ok(None);
        }
        return Err(AppError::Api(
            "The server returned a full history page without a usable cursor.".into(),
        ));
    }
    if last == current {
        return Err(AppError::Api(
            "The server repeated a history page. Open the history in the game again, then refresh."
                .into(),
        ));
    }
    Ok(Some(last.clone()))
}

/// A rerun channel's records are only kept when none of them also came back from an ordinary
/// channel. A server that ignored the request's `real_gacha_type` would answer with the ordinary
/// channel's history again, and labelling that as Rescreening would silently corrupt both pity
/// counters. Returns the channels that were dropped, with their names.
fn drop_unseparable_rerun_channels(
    game: Game,
    pulls: &mut Vec<Pull>,
) -> Vec<(&'static str, &'static str)> {
    let ordinary: HashSet<String> = pulls
        .iter()
        .filter(|p| rerun_base_channel(game, &p.gacha_type).is_none())
        .map(|p| p.id.clone())
        .collect();
    let mut dropped = Vec::new();
    for pool in game.pools() {
        let channel = pool.wish_types[0];
        let repeats = rerun_base_channel(game, channel).is_some()
            && pulls
                .iter()
                .any(|p| p.gacha_type == channel && ordinary.contains(&p.id));
        if repeats {
            pulls.retain(|p| p.gacha_type != channel);
            dropped.push((channel, pool.name));
        }
    }
    dropped
}

struct Page {
    list: Vec<Item>,
    timezone: Option<i32>,
    /// When the server sent it, by its own clock, in seconds of UTC. That of this PC may be wrong.
    sent: Option<i64>,
}

async fn request_page(
    source: &Source<'_>,
    channel: &str,
    cursor: (u32, &str),
    say: &(dyn Fn(&str) + Send + Sync),
) -> Result<Page, AppError> {
    let (page, end_id) = cursor;
    let mut net_attempts = 0u32;
    let mut rate_attempts = 0u32;
    loop {
        let mut q = source.link.common.clone();
        q.extend(gacha_params(
            source.game,
            channel,
            source.link.base_type.as_deref(),
        ));
        q.push(("page", page.to_string()));
        q.push(("size", PAGE_SIZE.to_string()));
        q.push(("end_id", end_id.to_string()));

        let server = source.server;
        let resp = match server.client.get(&server.base).query(&q).send().await {
            Ok(r) if r.status().is_server_error() && net_attempts < 2 => {
                net_attempts += 1;
                say(&format!(
                    "the server had a problem, retrying ({net_attempts} of 2)…"
                ));
                sleep(Duration::from_millis(1000 * u64::from(net_attempts))).await;
                continue;
            }
            Ok(r) if r.status().is_server_error() => {
                return Err(AppError::Api(format!(
                    "the history server answered with HTTP {}",
                    r.status().as_u16()
                )));
            }
            Ok(r) if r.status().as_u16() == 429 && rate_attempts < 2 => {
                rate_attempts += 1;
                say(&format!(
                    "the server asked Wishtory to slow down, waiting to retry ({rate_attempts} of 2)…"
                ));
                sleep(Duration::from_millis(2500)).await;
                continue;
            }
            Ok(r) if r.status().as_u16() == 429 => return Err(AppError::RateLimited),
            Ok(r) => r,
            Err(e) if (e.is_timeout() || e.is_connect()) && net_attempts < 2 => {
                net_attempts += 1;
                say(&format!(
                    "connection problem, retrying ({net_attempts} of 2)…"
                ));
                sleep(Duration::from_millis(1000 * u64::from(net_attempts))).await;
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        let sent = resp.headers().get(reqwest::header::DATE);
        let sent = sent.and_then(|date| clock::from_http(date.to_str().ok()?));
        let body: Resp = resp.json().await.map_err(|_| {
            AppError::Network("the server sent a response Wishtory could not read".into())
        })?;
        match body.retcode {
            0 => {
                let d = body
                    .data
                    .ok_or_else(|| AppError::Api("the answer had no history in it".into()))?;
                return Ok(Page {
                    list: d.list,
                    timezone: d.region_time_zone,
                    sent,
                });
            }
            c if looks_like_auth_error(c, &body.message) => return Err(AppError::AuthExpired),
            -110 if rate_attempts < 2 => {
                rate_attempts += 1;
                say(&format!(
                    "the server asked Wishtory to slow down, waiting to retry ({rate_attempts} of 2)…"
                ));
                sleep(Duration::from_millis(2500)).await;
            }
            -110 => return Err(AppError::RateLimited),
            c => {
                let detail = source.link.quote(&body.message);
                let detail = detail.as_deref().unwrap_or("no details given");
                return Err(AppError::Api(format!(
                    "{detail} (code {c}). Wait a minute, then refresh again. If it keeps happening, reopen the history page in the game first."
                )));
            }
        }
    }
}

#[cfg(test)]
mod tests;
