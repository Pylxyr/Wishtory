//! The shapes the interface gets where they differ from the ones used inside: signed feeds name a game "hk4e" where
//! the interface says "genshin", and carry fields it does not need. Every other type of the contract
//! (`src/lib/backend/types.gen.ts`) is described where it is made. `contract/typescript.rs` writes that file.

#[cfg(test)]
mod typescript;

use crate::{
    banners, catalog, clock, cloud, logging,
    models::{Game, Pool},
};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct PoolInfo {
    pub key: Pool,
    pub label: &'static str,
}

/// The pools of a game in display order, so the interface keeps no list of its own.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct GameMeta {
    pub game: Game,
    pub pools: Vec<PoolInfo>,
}

pub fn game_meta() -> Vec<GameMeta> {
    Game::ALL
        .into_iter()
        .map(|game| GameMeta {
            game,
            pools: game
                .pools()
                .iter()
                .map(|spec| PoolInfo {
                    key: spec.pool,
                    label: spec.filter,
                })
                .collect(),
        })
        .collect()
}

/// `game` is the feed's own code, as in the item's picture paths.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CatalogItem {
    pub game: String,
    pub id: String,
    pub name: String,
    pub aliases: Vec<String>,
    pub rarity: u8,
    pub kind: String,
    pub paimon_key: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct GameCatalog {
    pub catalog_version: u64,
    pub generated_at: String,
    pub items: Vec<CatalogItem>,
}

impl From<&catalog::Catalog> for GameCatalog {
    fn from(c: &catalog::Catalog) -> Self {
        let item = |i: &catalog::CatalogItem| CatalogItem {
            game: i.game.clone(),
            id: i.id.clone(),
            name: i.name.clone(),
            aliases: i.aliases.clone(),
            rarity: i.rarity,
            kind: i.kind.clone(),
            paimon_key: i.paimon_key.clone(),
        };
        Self {
            catalog_version: c.catalog_version,
            generated_at: c.generated_at.clone(),
            items: c.items.iter().map(item).collect(),
        }
    }
}

/// `start` and `end` are the first and the last second the banner is open, for the server `get_banners` was asked about
/// and in UTC, like `2026-12-22T09:36:00Z`. Every rule about server clocks is applied already.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BannerEntry {
    pub id: String,
    pub game: Game,
    pub pool: Pool,
    pub name: String,
    pub gacha_ids: Vec<String>,
    pub start: String,
    /// null when nobody has named an end, as for the collaborations of Star Rail: say nothing about one then.
    pub end: Option<String>,
    pub featured_5: Vec<String>,
    pub featured_4: Vec<String>,
}

/// The banners of one game.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BannerList {
    pub banners_version: u64,
    pub generated_at: String,
    pub banners: Vec<BannerEntry>,
}

impl BannerEntry {
    /// `None` for a game or pool a newer list has and this version does not know.
    fn new(b: &catalog::BannerEntry, (start, end): (i64, Option<i64>)) -> Option<Self> {
        let moment = |at: i64| clock::format(at).replace(' ', "T") + "Z";
        Some(Self {
            id: b.id.clone(),
            game: Game::parse(&b.game)?,
            pool: banners::pool_of(b)?,
            name: b.name.clone(),
            gacha_ids: b.gacha_ids.clone(),
            start: moment(start),
            end: end.map(moment),
            featured_5: b.featured_5.clone(),
            featured_4: b.featured_4.clone(),
        })
    }
}

impl BannerList {
    /// The banners of one game as a server in `timezone` (hours from UTC) runs them.
    pub fn new(set: &catalog::BannerSet, game: Game, timezone: i32) -> Self {
        let of_game = banners::windows_of(&set.banners, game, timezone);
        Self {
            banners_version: set.banners_version,
            generated_at: set.generated_at.clone(),
            banners: of_game
                .into_iter()
                .filter_map(|(b, window)| {
                    BannerEntry::new(b, banners::open_in_utc(b, window, timezone))
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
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

impl From<catalog::CheckStatus> for CheckStatus {
    fn from(status: catalog::CheckStatus) -> Self {
        match status {
            catalog::CheckStatus::UpToDate => Self::UpToDate,
            catalog::CheckStatus::AlreadyChecking => Self::AlreadyChecking,
            catalog::CheckStatus::NotReady => Self::NotReady,
            // Only reachable if a release was staged and then lost; it still waits for a person.
            catalog::CheckStatus::Staged | catalog::CheckStatus::NeedsReview => Self::NeedsReview,
            catalog::CheckStatus::Applied => Self::Applied,
        }
    }
}

/// One line of a release's change log.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ChangeEntry {
    pub id: String,
    pub scope: catalog::ChangeScope,
    pub game: Game,
    pub ids: Vec<String>,
    pub summary: String,
    pub severity: catalog::Severity,
    pub note: Option<String>,
}

/// The change log, without the lines about a game this version does not know.
pub fn changes(entries: &[catalog::ChangeEntry]) -> Vec<ChangeEntry> {
    entries
        .iter()
        .filter_map(|c| {
            Some(ChangeEntry {
                id: c.id.clone(),
                scope: c.scope,
                game: Game::parse(&c.game)?,
                ids: c.ids.clone(),
                summary: c.summary.clone(),
                severity: c.severity,
                note: c.note.clone(),
            })
        })
        .collect()
}

/// A release that was applied. `applied_at` is in Unix seconds.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CatalogHistoryEntry {
    pub version: u64,
    pub applied_at: u64,
    pub automatic: bool,
    pub affected_pulls: u64,
    pub changes_total: u32,
    pub changes: Vec<ChangeEntry>,
}

impl From<catalog::HistoryEntry> for CatalogHistoryEntry {
    fn from(h: catalog::HistoryEntry) -> Self {
        Self {
            version: h.manifest_version,
            applied_at: h.applied_at,
            automatic: h.automatic,
            affected_pulls: h.affected_pulls,
            changes_total: h.changes_total,
            changes: changes(&h.changes),
        }
    }
}

// ---- Cloud backup ----
// The network and cloud work gives `cloud` these shapes itself. Until then the fields it does not know yet have the
// value that means "not known".

/// `ready`: backups work. `expired`: Google ended the sign-in; the passphrase is kept, sign in again.
/// `passphrase_mismatch`: the newest backup does not open with the saved passphrase; nothing is uploaded until it is
/// settled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum CloudState {
    SignedOut,
    Ready,
    Expired,
    PassphraseMismatch,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CloudStatus {
    /// False in builds made without a Google client id.
    pub available: bool,
    pub state: CloudState,
    pub account: Option<String>,
    pub auto_backup: bool,
    pub last_backup: Option<String>,
    /// Why the last automatic backup failed; null after a success.
    pub last_error: Option<String>,
}

impl From<cloud::CloudStatus> for CloudStatus {
    fn from(s: cloud::CloudStatus) -> Self {
        Self {
            available: s.available,
            state: if s.signed_in {
                CloudState::Ready
            } else {
                CloudState::SignedOut
            },
            account: s.account,
            auto_backup: s.auto_backup,
            last_backup: s.last_backup,
            last_error: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CloudBackup {
    pub id: String,
    pub created: String,
    pub size: u64,
    /// Name of the PC that made it, "" for backups made before devices were recorded.
    pub device: String,
    pub this_device: bool,
    /// Pulls inside; null when it was not recorded.
    pub pulls: Option<u64>,
}

impl From<cloud::BackupFile> for CloudBackup {
    fn from(b: cloud::BackupFile) -> Self {
        Self {
            id: b.id,
            created: b.created,
            size: b.size,
            device: String::new(),
            this_device: false,
            pulls: None,
        }
    }
}

// ---- Log ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum LogLevel {
    Info,
    Warn,
    Error,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct LogEntry {
    pub seq: u64,
    pub time: String,
    pub level: LogLevel,
    pub source: String,
    pub message: String,
}

impl From<logging::LogEntry> for LogEntry {
    fn from(l: logging::LogEntry) -> Self {
        Self {
            seq: l.seq,
            time: l.time,
            // Debug lines are shown as information: the page has three levels.
            level: match l.level.to_ascii_lowercase().as_str() {
                "error" => LogLevel::Error,
                "warn" => LogLevel::Warn,
                _ => LogLevel::Info,
            },
            source: l.source,
            message: l.message,
        }
    }
}
