//! Game catalog releases: check, review, apply. A release changes how saved pulls are read, so one that would change
//! what the person sees waits until they have looked at it.

use crate::{
    catalog::{
        BannerStore, CatalogStore, ChangeScope, CheckOutcome, Components, HttpSource, ReleaseStore,
        Severity, Source, StagedRelease,
    },
    contract::{CatalogHistoryEntry, ChangeEntry, CheckStatus, changes},
    db::Db,
    error::AppError,
    identity::Names,
    impact::{self, AccountImpact, AffectedPull, Data, Impact, MAX_LISTED},
    logging::Level,
    models::Game,
    rules::RulesStore,
};
use serde::Serialize;
use std::sync::{Arc, PoisonError};

/// Cheap to clone; everything a catalog operation needs. `auto_apply` is the person's setting
/// as it was when the operation started.
#[derive(Clone)]
pub struct CatalogCtx {
    pub db: Db,
    pub release: Arc<ReleaseStore>,
    pub catalog: Arc<CatalogStore>,
    pub banners: Arc<BannerStore>,
    pub rules: Arc<RulesStore>,
    pub auto_apply: bool,
}

/// A release that is downloaded and verified but not applied.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct WaitingRelease {
    pub version: u64,
    pub generated_at: String,
    pub major: u32,
    pub minor: u32,
    pub info: u32,
    /// "Not now" was chosen: no start-up notice, but the Settings badge stays.
    pub dismissed: bool,
    pub affected_pulls: u64,
    pub affected_accounts: u32,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CatalogStatus {
    /// The one catalog version.
    pub version: u64,
    pub components: Components,
    pub generated_at: String,
    /// Unix seconds of the last check; null when never checked.
    pub last_check: Option<u64>,
    pub auto_apply: bool,
    pub waiting: Option<WaitingRelease>,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CatalogCheck {
    pub status: CheckStatus,
    /// Set for `NotReady`: which part is not published yet.
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CatalogReview {
    pub version: u64,
    pub current_version: u64,
    pub generated_at: String,
    /// Major first.
    pub changes: Vec<ChangeEntry>,
    /// Pass it back to `apply_catalog`: it says which analysis the person looked at.
    pub fingerprint: String,
    pub accounts: Vec<AccountImpact>,
    pub total_affected: u64,
    pub not_listed: u64,
    pub dismissed: bool,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ApplyResult {
    pub applied: bool,
    /// The saved pulls or the waiting release changed since the review; nothing was applied and
    /// a fresh review is ready.
    pub stale: bool,
}

/// The impact of the staged release on the saved pulls, reused while nothing has changed.
async fn impact_for(
    ctx: &CatalogCtx,
    staged: &Arc<StagedRelease>,
) -> Result<Arc<Impact>, AppError> {
    let (ctx, staged) = (ctx.clone(), staged.clone());
    let db = ctx.db.clone();
    db.run(move |db| {
        let (current, waiting) = (
            ctx.release.current().manifest_version,
            staged.manifest.manifest_version,
        );
        let fingerprint = impact::fingerprint(db, current, waiting)?;
        let kept = || {
            ctx.release
                .impact
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
        };
        if let Some(memo) = kept().clone().filter(|m| m.fingerprint == fingerprint) {
            return Ok(memo);
        }
        let computed = Arc::new(impact::compute(
            db,
            Data {
                version: current,
                names: &db.names(),
                banners: &ctx.banners.current(),
                rules: &ctx.rules.current(),
            },
            Data {
                version: waiting,
                names: &Names::new(staged.catalog.clone()),
                banners: &staged.banners,
                rules: &staged.rules,
            },
            &staged.manifest.changes,
            MAX_LISTED,
        )?);
        *kept() = Some(computed.clone());
        Ok(computed)
    })
    .await
}

pub async fn status(ctx: &CatalogCtx) -> Result<CatalogStatus, AppError> {
    let current = ctx.release.current();
    let waiting = match ctx.release.staged() {
        Some(staged) => {
            let impact = impact_for(ctx, &staged).await?;
            let (major, minor, info) = staged.manifest.counts();
            Some(WaitingRelease {
                version: staged.manifest.manifest_version,
                generated_at: staged.manifest.generated_at.clone(),
                major,
                minor,
                info,
                dismissed: ctx.release.dismissed() == Some(staged.manifest.manifest_version),
                affected_pulls: impact.total_affected,
                affected_accounts: impact.affected_accounts(),
            })
        }
        None => None,
    };
    Ok(CatalogStatus {
        version: current.manifest_version,
        components: current.components,
        generated_at: current.generated_at.clone(),
        last_check: ctx.release.last_check(),
        auto_apply: ctx.auto_apply,
        waiting,
    })
}

/// Asks for a newer release. A complete one is downloaded and verified but not installed. When
/// it would change no saved pull and the setting allows, it is applied; otherwise it waits for
/// the person. `force` skips the once-a-day gate (the Check for updates button).
pub async fn check(ctx: &CatalogCtx, force: bool) -> Result<CatalogCheck, AppError> {
    check_with(ctx, &HttpSource::published(), force).await
}

async fn check_with(
    ctx: &CatalogCtx,
    source: &impl Source,
    force: bool,
) -> Result<CatalogCheck, AppError> {
    let outcome = ctx
        .release
        .check(source, force)
        .await
        .inspect_err(|e| wlog!(Level::Warn, "catalog check failed: {e}"))?;
    wlog!(Level::Debug, "catalog check: {}", outcome.status());
    let mut check = CatalogCheck {
        status: outcome.status().into(),
        message: None,
    };
    match &outcome {
        CheckOutcome::Busy => return Ok(check),
        CheckOutcome::NotReady(why) => {
            wlog!(Level::Info, "catalog release not ready: {why}");
            check.message = Some(why.clone());
        }
        _ => {}
    }
    // Whatever the check found, a release staged earlier (even before a restart) is looked at.
    if let Some(staged) = ctx.release.staged() {
        let impact = impact_for(ctx, &staged).await?;
        let applies_itself =
            impact.total_affected == 0 && ctx.auto_apply && !changes_pity_rules(&staged);
        check.status = if applies_itself && apply_staged(ctx, &staged, &impact, true).await? {
            CheckStatus::Applied
        } else {
            CheckStatus::NeedsReview
        };
    }
    Ok(check)
}

/// A major change to the pity rules (hard or soft pity, the 50/50 odds) changes what the Pity page
/// tells a person about every account even when no saved pull is placed differently, so such a
/// release always waits for a person, whatever the automatic-update setting says. So does one with a change
/// this version cannot read, since that may be such a change.
fn changes_pity_rules(staged: &StagedRelease) -> bool {
    let manifest = &staged.manifest;
    manifest.unread_changes > 0
        || manifest
            .changes
            .iter()
            .any(|c| c.scope == ChangeScope::Rules && c.severity == Severity::Major)
}

/// Installs the staged release and looks again at the items the old catalog did not know. If any step fails the
/// previous release stays in use. Returns false, with nothing changed, when the saved pulls are no longer the ones
/// `impact` was worked out from.
async fn apply_staged(
    ctx: &CatalogCtx,
    staged: &Arc<StagedRelease>,
    impact: &Arc<Impact>,
    automatic: bool,
) -> Result<bool, AppError> {
    let (c, st, seen) = (ctx.clone(), staged.clone(), impact.clone());
    let applied = ctx
        .db
        .run(move |db| {
            if impact::fingerprint(db, seen.current_version, seen.staged_version)?
                != seen.fingerprint
            {
                return Ok(false);
            }
            let previous = db.names().catalog().clone();
            let replaced = c
                .release
                .install(&st, &c.catalog, &c.banners, &c.rules)
                .map_err(AppError::Message)?;
            if let Err(e) = db.use_catalog(st.catalog.clone()) {
                c.release.revert(replaced, &c.catalog, &c.banners, &c.rules);
                db.use_catalog(previous)?;
                return Err(e);
            }
            Ok(true)
        })
        .await
        .inspect_err(|e| wlog!(Level::Warn, "applying the catalog release failed: {e}"))?;
    if applied {
        wlog!(
            Level::Info,
            "applied catalog release {}",
            staged.manifest.manifest_version
        );
        ctx.release.finish(staged, automatic, impact.total_affected);
    }
    Ok(applied)
}

/// The change log and the affected pulls of the waiting release, for the review page.
pub async fn review(ctx: &CatalogCtx) -> Result<Option<CatalogReview>, AppError> {
    let Some(staged) = ctx.release.staged() else {
        return Ok(None);
    };
    let impact = impact_for(ctx, &staged).await?;
    let mut entries = staged.manifest.changes.clone();
    entries.sort_by(|a, b| a.severity.cmp(&b.severity).then_with(|| a.id.cmp(&b.id)));
    Ok(Some(CatalogReview {
        version: staged.manifest.manifest_version,
        current_version: impact.current_version,
        generated_at: staged.manifest.generated_at.clone(),
        changes: changes(&entries),
        fingerprint: impact.fingerprint.clone(),
        accounts: impact.accounts.clone(),
        total_affected: impact.total_affected,
        not_listed: impact.not_listed,
        dismissed: ctx.release.dismissed() == Some(staged.manifest.manifest_version),
    }))
}

/// One page of the affected pulls of one account.
pub async fn impact_page(
    ctx: &CatalogCtx,
    game: Game,
    uid: &str,
    offset: usize,
    limit: usize,
) -> Result<Vec<AffectedPull>, AppError> {
    let Some(staged) = ctx.release.staged() else {
        return Ok(Vec::new());
    };
    let impact = impact_for(ctx, &staged).await?;
    Ok(impact.page(game, uid, offset, limit.min(200)))
}

/// Applies the waiting release after the person confirmed. `version` and `fingerprint` are of the review they saw:
/// when the saved pulls or the waiting release changed since, nothing is applied and `stale` is set.
pub async fn apply(
    ctx: &CatalogCtx,
    version: u64,
    fingerprint: &str,
) -> Result<ApplyResult, AppError> {
    let staged = ctx.release.staged().ok_or_else(|| {
        AppError::Message("There is no game data update waiting. Check for updates again.".into())
    })?;
    let impact = impact_for(ctx, &staged).await?;
    let reviewed = version == staged.manifest.manifest_version && fingerprint == impact.fingerprint;
    let applied = reviewed && apply_staged(ctx, &staged, &impact, false).await?;
    Ok(ApplyResult {
        applied,
        stale: !applied,
    })
}

/// "Not now": keeps the release staged and stops the start-up notice for it.
pub fn dismiss(ctx: &CatalogCtx) {
    if let Some(staged) = ctx.release.staged() {
        ctx.release.dismiss(staged.manifest.manifest_version);
    }
}

pub fn history(ctx: &CatalogCtx) -> Vec<CatalogHistoryEntry> {
    ctx.release.history().into_iter().map(Into::into).collect()
}

#[cfg(test)]
mod tests;
