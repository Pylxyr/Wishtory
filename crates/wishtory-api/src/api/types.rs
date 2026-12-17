//! Plain data the UI receives. Conversions from the `wishtory-core` types live in `convert.rs`,
//! outside `api/`, so the UI only ever sees these definitions and the public API.
//! Counters that are `u64`/`usize` in the core are `i64` here, which the UI reads as a plain number.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameId {
    /// Genshin Impact (`hk4e` in saved records)
    Genshin,
    /// Honkai: Star Rail (`hkrpg`)
    StarRail,
    /// Zenless Zone Zero (`nap`)
    Zenless,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct GameInstall {
    pub game: GameId,
    pub found: bool,
    pub log_path: Option<String>,
    pub data_dir: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct DetectedPrefix {
    pub path: String,
    pub games: Vec<GameId>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct GameLocations {
    /// False on Windows, where nothing needs configuring.
    pub supported: bool,
    pub locations: Vec<String>,
    pub detected: Vec<DetectedPrefix>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Account {
    pub game: GameId,
    pub uid: String,
    pub nickname: String,
    /// Server UTC offset in hours.
    pub timezone: i32,
    pub pull_count: i64,
}

/// One saved pull with everything the History table needs, newest first from the backend.
#[derive(Debug, Clone, serde::Serialize)]
pub struct HistoryPull {
    pub id: String,
    pub gacha_type: String,
    pub gacha_id: String,
    pub item_id: String,
    pub name: String,
    pub item_type: String,
    /// `YYYY-MM-DD HH:MM:SS`, the account's server-local time.
    pub time: String,
    /// 3 / 4 / 5 for every game (Zenless B / A / S are mapped).
    pub rank: u8,
    /// Short pool name for the table, e.g. "Character".
    pub pool: String,
    /// Key of the History banner filter this pull belongs to (see `GameMeta`); empty if none.
    pub banner_key: String,
    /// "Event name · Featured A / Featured B"; `None` when the banner list cannot place the pull.
    pub banner_name: Option<String>,
    /// Pulls since the last 5★ (5★ rows) or last 4★/5★ (4★ rows) when this pull was made.
    pub pity: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PullOutcome {
    Win,
    Loss,
    Guaranteed,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct FiveStar {
    pub name: String,
    pub pity: u32,
    pub time: String,
    pub off_banner: Option<bool>,
    pub outcome: Option<PullOutcome>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct FourStar {
    pub name: String,
    pub pity: u32,
    pub time: String,
    /// A character or agent rather than a weapon, Light Cone or W-Engine.
    pub is_character: bool,
}

/// Pity state of one banner of one account. The numbers come from the Rust pity engine.
#[derive(Debug, Clone, serde::Serialize)]
pub struct BannerPity {
    pub banner: String,
    pub label: String,
    pub pity: u32,
    pub hard_pity: u32,
    pub soft_pity: Option<u32>,
    /// `Some(true)`: next 5★ is guaranteed featured. `None` when the banner tracks no result.
    pub guaranteed: Option<bool>,
    /// Percent chance a non-guaranteed 5★ is featured (50 / 75); `None` when no result is tracked.
    pub guarantee_odds: Option<u8>,
    pub total: u32,
    pub five_stars: u32,
    pub four_stars: u32,
    pub avg_five_pity: Option<f32>,
    pub avg_four_pity: Option<f32>,
    /// Oldest first.
    pub recent_fives: Vec<FiveStar>,
    /// Oldest first.
    pub recent_fours: Vec<FourStar>,
}

/// Every 5★ or 4★ pull of one banner, oldest first; only the list of the asked rank is filled.
#[derive(Debug, Clone, serde::Serialize)]
pub struct BannerStars {
    pub fives: Vec<FiveStar>,
    pub fours: Vec<FourStar>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct BannerFilter {
    pub key: String,
    pub label: String,
}

/// Static per-game naming the backend owns: the History banner filter, in display order.
#[derive(Debug, Clone, serde::Serialize)]
pub struct GameMeta {
    pub game: GameId,
    pub banners: Vec<BannerFilter>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct CatalogItem {
    pub game: String,
    pub id: String,
    pub name: String,
    pub aliases: Vec<String>,
    pub rarity: u8,
    pub kind: String,
    pub paimon_key: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct GameCatalog {
    pub catalog_version: i64,
    pub generated_at: String,
    pub items: Vec<CatalogItem>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct BannerEntry {
    pub id: String,
    pub game: GameId,
    pub pool: String,
    pub name: String,
    pub gacha_ids: Vec<String>,
    /// Server-local `YYYY-MM-DD HH:MM:SS`, inclusive.
    pub start: String,
    pub end: String,
    pub featured_5: Vec<String>,
    pub featured_4: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct BannerList {
    pub banners_version: i64,
    pub generated_at: String,
    pub banners: Vec<BannerEntry>,
}

/// What a "Check for updates" did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    UpToDate,
    AlreadyChecking,
    /// A newer release exists but is not completely published yet; nothing changed.
    NotReady,
    /// A release that changes no saved pull was applied.
    Applied,
    /// A release is downloaded and waits for the person's review.
    NeedsReview,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct CatalogCheck {
    pub status: CheckStatus,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeSeverity {
    Major,
    Minor,
    Info,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeScope {
    Items,
    Banners,
    Rules,
}

/// One line of a release's change log.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ChangeEntry {
    pub id: String,
    pub scope: ChangeScope,
    pub game: GameId,
    pub ids: Vec<String>,
    pub summary: String,
    pub severity: ChangeSeverity,
    pub note: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct CatalogComponents {
    pub catalog: i64,
    pub banners: i64,
    pub rules: i64,
}

/// A downloaded release that has not been applied.
#[derive(Debug, Clone, serde::Serialize)]
pub struct WaitingRelease {
    pub version: i64,
    pub generated_at: String,
    pub major: i64,
    pub minor: i64,
    pub info: i64,
    /// "Not now" was chosen: no start-up notice, but the Settings badge stays.
    pub dismissed: bool,
    pub affected_pulls: i64,
    pub affected_accounts: i64,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct CatalogStatus {
    /// The one catalog version.
    pub version: i64,
    pub components: CatalogComponents,
    pub generated_at: String,
    /// Unix seconds; `None` when it was never checked.
    pub last_check: Option<i64>,
    pub auto_apply: bool,
    pub waiting: Option<WaitingRelease>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ShownItem {
    pub name: String,
    pub rarity: i64,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ImpactReason {
    pub text: String,
    pub change_ids: Vec<String>,
}

/// A saved pull the waiting release would read differently.
#[derive(Debug, Clone, serde::Serialize)]
pub struct AffectedPull {
    pub game: GameId,
    pub uid: String,
    pub pull_id: String,
    /// Server-local `YYYY-MM-DD HH:MM:SS`.
    pub time: String,
    pub item_id: String,
    pub name: String,
    pub rank: i64,
    pub banner_before: Option<String>,
    pub banner_after: Option<String>,
    pub result_before: Option<PullOutcome>,
    pub result_after: Option<PullOutcome>,
    pub pity_before: Option<i64>,
    pub pity_after: Option<i64>,
    pub shown_before: ShownItem,
    pub shown_after: ShownItem,
    pub reasons: Vec<ImpactReason>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct AccountImpact {
    pub game: GameId,
    pub uid: String,
    pub nickname: String,
    pub pulls: i64,
    pub affected: i64,
    /// How many affected pulls can be listed (the rest are only counted).
    pub listed: i64,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct CatalogReview {
    pub version: i64,
    pub current_version: i64,
    pub generated_at: String,
    /// Major first.
    pub changes: Vec<ChangeEntry>,
    /// Pass it to `apply_catalog` so a change since this review is noticed.
    pub fingerprint: String,
    pub accounts: Vec<AccountImpact>,
    pub total_affected: i64,
    pub not_listed: i64,
    pub dismissed: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ApplyResult {
    pub applied: bool,
    /// The saved pulls or the waiting release changed since the review; a fresh one is ready.
    pub stale: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct CatalogHistoryEntry {
    pub version: i64,
    /// Unix seconds.
    pub applied_at: i64,
    pub automatic: bool,
    pub affected_pulls: i64,
    pub changes_total: i64,
    pub changes: Vec<ChangeEntry>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct FetchSummary {
    pub game: GameId,
    pub uid: String,
    pub fetched: i64,
    pub added: i64,
    /// Present when the download stopped early; the saved part is still usable.
    pub warning: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ImportSummary {
    pub format: String,
    pub accounts: i64,
    pub added: i64,
    pub skipped: i64,
}

/// What the Settings page shows about cloud backup (Google Drive).
#[derive(Debug, Clone, serde::Serialize)]
pub struct CloudStatus {
    /// False in builds made without a Google client ID: the section explains instead of offering it.
    pub available: bool,
    pub signed_in: bool,
    /// The connected Google account, for display.
    pub account: Option<String>,
    pub auto_backup: bool,
    /// When the last backup finished, RFC 3339.
    pub last_backup: Option<String>,
}

/// One backup file in the person's Drive.
#[derive(Debug, Clone, serde::Serialize)]
pub struct CloudBackup {
    pub id: String,
    /// When Drive stored it, RFC 3339.
    pub created: String,
    pub size: i64,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Credit {
    pub name: String,
    pub role: String,
    pub url: String,
    pub license: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct CreditGroup {
    pub title: String,
    pub note: String,
    pub credits: Vec<Credit>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct AboutInfo {
    pub name: String,
    pub version: String,
    pub description: String,
    pub copyright: String,
    pub license: String,
    pub disclaimers: Vec<String>,
    pub repository: String,
    pub releases: String,
    pub issues: String,
    pub groups: Vec<CreditGroup>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct AppUpdate {
    pub current: String,
    pub latest: String,
    pub available: bool,
    /// A release page of this project; the only kind of link Wishtory opens.
    pub url: String,
    pub prerelease: bool,
    pub published_at: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct LogEntry {
    pub seq: i64,
    pub time: String,
    pub level: String,
    pub source: String,
    pub message: String,
}
