//! Conversions between `wishtory-core` types and the bridge types in `api::types`.

use crate::api::types::{
    AboutInfo, Account, AccountImpact, AffectedPull, AppUpdate, ApplyResult, BannerEntry,
    BannerFilter, BannerList, BannerPity, BannerStars, CatalogCheck, CatalogComponents,
    CatalogHistoryEntry, CatalogItem, CatalogReview, CatalogStatus, ChangeEntry, ChangeScope,
    ChangeSeverity, CheckStatus, CloudBackup, CloudStatus, Credit, CreditGroup, DetectedPrefix,
    FetchSummary, FiveStar, FourStar, GameCatalog, GameId, GameInstall, GameLocations, GameMeta,
    HistoryPull, ImpactReason, ImportSummary, LogEntry, PullOutcome, ShownItem, WaitingRelease,
};
use wishtory_core::{
    about::{About as CoreAbout, Credit as CoreCredit, CreditGroup as CoreCreditGroup},
    catalog::{
        BannerEntry as CoreBanner, BannerSet, Catalog, ChangeEntry as CoreChange,
        ChangeScope as CoreScope, CheckStatus as CoreCheckStatus, HistoryEntry as CoreHistory,
        Severity as CoreSeverity,
    },
    cloud::{BackupFile as CoreBackup, CloudStatus as CoreCloudStatus},
    impact::{
        AccountImpact as CoreAccountImpact, AffectedPull as CoreAffected, Shown as CoreShown,
    },
    logging::LogEntry as CoreLogEntry,
    models::{
        Account as CoreAccount, Game, GameInstall as CoreInstall, GameLocations as CoreLocations,
    },
    ops::{
        ApplyResult as CoreApply, CatalogCheck as CoreCheck, CatalogReview as CoreReview,
        CatalogStatus as CoreStatus, FetchSummary as CoreFetch, GameMeta as CoreGameMeta,
        HistoryPull as CoreHistoryPull,
    },
    pity::{BannerPity as CoreBannerPity, FiveStar as CoreFiveStar, FourStar as CoreFourStar},
    uigf::ImportSummary as CoreImport,
    update::AppUpdate as CoreAppUpdate,
};

impl From<Game> for GameId {
    fn from(g: Game) -> Self {
        match g {
            Game::Hk4e => GameId::Genshin,
            Game::Hkrpg => GameId::StarRail,
            Game::Nap => GameId::Zenless,
        }
    }
}

impl From<GameId> for Game {
    fn from(g: GameId) -> Self {
        match g {
            GameId::Genshin => Game::Hk4e,
            GameId::StarRail => Game::Hkrpg,
            GameId::Zenless => Game::Nap,
        }
    }
}

/// The core stores games as their short ids in records; `None` for a value this build does not know.
pub(crate) fn game_from_str(s: &str) -> Option<GameId> {
    Game::ALL
        .iter()
        .find(|g| g.as_str() == s)
        .map(|g| GameId::from(*g))
}

impl From<CoreInstall> for GameInstall {
    fn from(i: CoreInstall) -> Self {
        Self {
            game: i.game.into(),
            found: i.found,
            log_path: i.log_path,
            data_dir: i.data_dir,
        }
    }
}

impl From<CoreLocations> for GameLocations {
    fn from(l: CoreLocations) -> Self {
        Self {
            supported: l.supported,
            locations: l.locations,
            detected: l
                .detected
                .into_iter()
                .map(|d| DetectedPrefix {
                    path: d.path,
                    games: d.games.into_iter().map(GameId::from).collect(),
                })
                .collect(),
        }
    }
}

impl Account {
    /// `None` when the stored game is one this build does not know (such rows are dropped).
    pub(crate) fn from_core(a: CoreAccount) -> Option<Self> {
        Some(Self {
            game: game_from_str(&a.game)?,
            uid: a.uid,
            nickname: a.nickname,
            timezone: a.timezone,
            pull_count: a.pull_count,
        })
    }
}

impl From<CoreHistoryPull> for HistoryPull {
    fn from(h: CoreHistoryPull) -> Self {
        let banner_key = game_from_str(&h.pull.game)
            .and_then(|g| wishtory_core::pity::banner_key(g.into(), &h.pull.gacha_type))
            .unwrap_or_default()
            .to_string();
        Self {
            id: h.pull.id,
            gacha_type: h.pull.gacha_type,
            gacha_id: h.pull.gacha_id,
            item_id: h.pull.item_id,
            name: h.pull.name,
            item_type: h.pull.item_type,
            time: h.pull.time,
            rank: h.rank,
            banner_key,
            pool: h.pool,
            banner_name: h.banner_name,
            pity: h.pity,
        }
    }
}

impl From<CoreFiveStar> for FiveStar {
    fn from(f: CoreFiveStar) -> Self {
        Self {
            name: f.name,
            pity: f.pity,
            time: f.time,
            off_banner: f.off_banner,
            outcome: f.outcome.as_deref().and_then(|o| match o {
                "win" => Some(PullOutcome::Win),
                "loss" => Some(PullOutcome::Loss),
                "guaranteed" => Some(PullOutcome::Guaranteed),
                _ => None,
            }),
        }
    }
}

impl From<CoreFourStar> for FourStar {
    fn from(f: CoreFourStar) -> Self {
        Self {
            name: f.name,
            pity: f.pity,
            time: f.time,
            is_character: f.is_character,
        }
    }
}

impl From<wishtory_core::ops::BannerStars> for BannerStars {
    fn from(s: wishtory_core::ops::BannerStars) -> Self {
        Self {
            fives: s.fives.into_iter().map(Into::into).collect(),
            fours: s.fours.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<CoreBannerPity> for BannerPity {
    fn from(p: CoreBannerPity) -> Self {
        Self {
            banner: p.banner,
            label: p.label,
            pity: p.pity,
            hard_pity: p.hard_pity,
            soft_pity: p.soft_pity,
            guaranteed: p.guaranteed,
            guarantee_odds: p.guarantee_odds,
            total: p.total,
            five_stars: p.five_stars,
            four_stars: p.four_stars,
            avg_five_pity: p.avg_five_pity,
            avg_four_pity: p.avg_four_pity,
            recent_fives: p.recent_fives.into_iter().map(Into::into).collect(),
            recent_fours: p.recent_fours.into_iter().map(Into::into).collect(),
        }
    }
}

impl GameMeta {
    pub(crate) fn from_core(m: CoreGameMeta) -> Option<Self> {
        Some(Self {
            game: game_from_str(m.game)?,
            banners: m
                .banners
                .into_iter()
                .map(|b| BannerFilter {
                    key: b.key.to_string(),
                    label: b.label.to_string(),
                })
                .collect(),
        })
    }
}

impl From<&Catalog> for GameCatalog {
    fn from(c: &Catalog) -> Self {
        Self {
            catalog_version: wide(c.catalog_version),
            generated_at: c.generated_at.clone(),
            items: c
                .items
                .iter()
                .map(|i| CatalogItem {
                    game: i.game.clone(),
                    id: i.id.clone(),
                    name: i.name.clone(),
                    aliases: i.aliases.clone(),
                    rarity: i.rarity,
                    kind: i.kind.clone(),
                    paimon_key: i.paimon_key.clone(),
                })
                .collect(),
        }
    }
}

impl BannerEntry {
    fn from_core(b: &CoreBanner) -> Option<Self> {
        Some(Self {
            id: b.id.clone(),
            game: game_from_str(&b.game)?,
            pool: b.pool.clone(),
            name: b.name.clone(),
            gacha_ids: b.gacha_ids.clone(),
            start: b.start.clone(),
            end: b.end.clone(),
            featured_5: b.featured_5.clone(),
            featured_4: b.featured_4.clone(),
        })
    }
}

impl From<&BannerSet> for BannerList {
    fn from(s: &BannerSet) -> Self {
        Self {
            banners_version: wide(s.banners_version),
            generated_at: s.generated_at.clone(),
            banners: s
                .banners
                .iter()
                .filter_map(BannerEntry::from_core)
                .collect(),
        }
    }
}

fn outcome(text: Option<&str>) -> Option<PullOutcome> {
    match text? {
        "win" => Some(PullOutcome::Win),
        "loss" => Some(PullOutcome::Loss),
        "guaranteed" => Some(PullOutcome::Guaranteed),
        _ => None,
    }
}

impl ChangeEntry {
    /// `None` for a game this app does not know (a newer manifest than the app).
    fn from_core(c: &CoreChange) -> Option<Self> {
        Some(Self {
            id: c.id.clone(),
            scope: match c.scope {
                CoreScope::Items => ChangeScope::Items,
                CoreScope::Banners => ChangeScope::Banners,
                CoreScope::Rules => ChangeScope::Rules,
            },
            game: game_from_str(&c.game)?,
            ids: c.ids.clone(),
            summary: c.summary.clone(),
            severity: match c.severity {
                CoreSeverity::Major => ChangeSeverity::Major,
                CoreSeverity::Minor => ChangeSeverity::Minor,
                CoreSeverity::Info => ChangeSeverity::Info,
            },
            note: c.note.clone(),
        })
    }
}

impl From<CoreCheck> for CatalogCheck {
    fn from(c: CoreCheck) -> Self {
        Self {
            status: match c.status {
                CoreCheckStatus::UpToDate => CheckStatus::UpToDate,
                CoreCheckStatus::AlreadyChecking => CheckStatus::AlreadyChecking,
                CoreCheckStatus::NotReady => CheckStatus::NotReady,
                // Only reachable if a release was staged and then lost; it still waits for a person.
                CoreCheckStatus::Staged | CoreCheckStatus::NeedsReview => CheckStatus::NeedsReview,
                CoreCheckStatus::Applied => CheckStatus::Applied,
            },
            message: c.message,
        }
    }
}

impl From<CoreStatus> for CatalogStatus {
    fn from(s: CoreStatus) -> Self {
        Self {
            version: wide(s.version),
            components: CatalogComponents {
                catalog: wide(s.components.catalog),
                banners: wide(s.components.banners),
                rules: wide(s.components.rules),
            },
            generated_at: s.generated_at,
            last_check: s.last_check.map(wide),
            auto_apply: s.auto_apply,
            waiting: s.waiting.map(|w| WaitingRelease {
                version: wide(w.manifest_version),
                generated_at: w.generated_at,
                major: i64::from(w.major),
                minor: i64::from(w.minor),
                info: i64::from(w.info),
                dismissed: w.dismissed,
                affected_pulls: wide(w.affected_pulls),
                affected_accounts: i64::from(w.affected_accounts),
            }),
        }
    }
}

impl AccountImpact {
    fn from_core(a: CoreAccountImpact) -> Option<Self> {
        Some(Self {
            game: game_from_str(&a.game)?,
            uid: a.uid,
            nickname: a.nickname,
            pulls: wide(a.pulls),
            affected: wide(a.affected),
            listed: wide(a.listed),
        })
    }
}

impl From<CoreReview> for CatalogReview {
    fn from(r: CoreReview) -> Self {
        Self {
            version: wide(r.manifest_version),
            current_version: wide(r.current_version),
            generated_at: r.generated_at,
            changes: r
                .changes
                .iter()
                .filter_map(ChangeEntry::from_core)
                .collect(),
            fingerprint: r.fingerprint,
            accounts: r
                .accounts
                .into_iter()
                .filter_map(AccountImpact::from_core)
                .collect(),
            total_affected: wide(r.total_affected),
            not_listed: wide(r.not_listed),
            dismissed: r.dismissed,
        }
    }
}

fn shown(s: CoreShown) -> ShownItem {
    ShownItem {
        name: s.name,
        rarity: i64::from(s.rarity),
    }
}

impl AffectedPull {
    pub(crate) fn from_core(p: CoreAffected) -> Option<Self> {
        Some(Self {
            game: game_from_str(&p.game)?,
            uid: p.uid,
            pull_id: p.pull_id,
            time: p.time,
            item_id: p.item_id,
            name: p.name,
            rank: i64::from(p.rank),
            banner_before: p.banner_before,
            banner_after: p.banner_after,
            result_before: outcome(p.result_before.as_deref()),
            result_after: outcome(p.result_after.as_deref()),
            pity_before: p.pity_before.map(i64::from),
            pity_after: p.pity_after.map(i64::from),
            shown_before: shown(p.shown_before),
            shown_after: shown(p.shown_after),
            reasons: p
                .reasons
                .into_iter()
                .map(|r| ImpactReason {
                    text: r.text,
                    change_ids: r.change_ids,
                })
                .collect(),
        })
    }
}

impl From<CoreApply> for ApplyResult {
    fn from(a: CoreApply) -> Self {
        Self {
            applied: a.applied,
            stale: a.stale,
        }
    }
}

impl From<CoreHistory> for CatalogHistoryEntry {
    fn from(h: CoreHistory) -> Self {
        Self {
            version: wide(h.manifest_version),
            applied_at: wide(h.applied_at),
            automatic: h.automatic,
            affected_pulls: wide(h.affected_pulls),
            changes_total: i64::from(h.changes_total),
            changes: h
                .changes
                .iter()
                .filter_map(ChangeEntry::from_core)
                .collect(),
        }
    }
}

impl FetchSummary {
    pub(crate) fn from_core(f: CoreFetch) -> Option<Self> {
        Some(Self {
            game: game_from_str(&f.game)?,
            uid: f.uid,
            fetched: wide(f.fetched),
            added: wide(f.added),
            warning: f.warning,
        })
    }
}

impl From<CoreImport> for ImportSummary {
    fn from(i: CoreImport) -> Self {
        Self {
            format: i.format,
            accounts: wide(i.accounts),
            added: wide(i.added),
            skipped: wide(i.skipped),
        }
    }
}

impl From<CoreAbout> for AboutInfo {
    fn from(a: CoreAbout) -> Self {
        let credit = |c: &CoreCredit| Credit {
            name: c.name.into(),
            role: c.role.into(),
            url: c.url.into(),
            license: c.license.into(),
        };
        let group = |g: &CoreCreditGroup| CreditGroup {
            title: g.title.into(),
            note: g.note.into(),
            credits: g.credits.iter().map(credit).collect(),
        };
        Self {
            name: a.name.into(),
            version: a.version.into(),
            description: a.description.into(),
            copyright: a.copyright.into(),
            license: a.license.into(),
            disclaimers: a
                .disclaimers
                .iter()
                .map(std::string::ToString::to_string)
                .collect(),
            repository: a.repository.into(),
            releases: a.releases.into(),
            issues: a.issues.into(),
            groups: a.groups.iter().map(group).collect(),
        }
    }
}

impl From<CoreAppUpdate> for AppUpdate {
    fn from(u: CoreAppUpdate) -> Self {
        Self {
            current: u.current,
            latest: u.latest,
            available: u.available,
            url: u.url,
            prerelease: u.prerelease,
            published_at: u.published_at,
        }
    }
}

impl From<CoreLogEntry> for LogEntry {
    fn from(l: CoreLogEntry) -> Self {
        Self {
            seq: wide(l.seq),
            time: l.time,
            level: l.level.into(),
            source: l.source,
            message: l.message,
        }
    }
}

impl From<CoreCloudStatus> for CloudStatus {
    fn from(s: CoreCloudStatus) -> Self {
        Self {
            available: s.available,
            signed_in: s.signed_in,
            account: s.account,
            auto_backup: s.auto_backup,
            last_backup: s.last_backup,
        }
    }
}

impl From<CoreBackup> for CloudBackup {
    fn from(b: CoreBackup) -> Self {
        Self {
            id: b.id,
            created: b.created,
            size: i64::try_from(b.size).unwrap_or(i64::MAX),
        }
    }
}

/// Counts and versions are unsigned in the core and signed in the UI; none can really exceed `i64::MAX`.
pub(crate) fn wide(n: impl TryInto<i64>) -> i64 {
    n.try_into().unwrap_or(i64::MAX)
}
