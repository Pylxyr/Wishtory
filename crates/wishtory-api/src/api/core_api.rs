//! The calls the UI makes. One opaque [`WishtoryCore`] handle holds the open database and
//! the cached feeds; a few app-level helpers are free functions.

use super::{
    error::ApiError,
    types::{
        AboutInfo, Account, AffectedPull, AppUpdate, ApplyResult, BannerList, BannerPity,
        BannerStars, CatalogCheck, CatalogHistoryEntry, CatalogReview, CatalogStatus, CloudBackup,
        CloudStatus, FetchSummary, GameCatalog, GameId, GameInstall, GameLocations, GameMeta,
        HistoryPull, ImportSummary, LogEntry,
    },
};
use std::{path::PathBuf, sync::Arc};
use wishtory_core::{Core, about, logging, models::Game, ops, update};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RefreshEventKind {
    /// `message` holds a short, link-free status line ("Downloading Character Event: page 2…").
    Progress,
    /// `summary` is set.
    Finished,
    /// `error` is set.
    Failed,
}

/// What a refresh reports while it runs. The stream always ends with `Finished` or `Failed`.
#[derive(Debug, Clone, serde::Serialize)]
pub struct RefreshEvent {
    pub kind: RefreshEventKind,
    pub message: String,
    pub summary: Option<FetchSummary>,
    pub error: Option<ApiError>,
}

fn event(
    kind: RefreshEventKind,
    message: String,
    summary: Option<FetchSummary>,
    error: Option<ApiError>,
) -> RefreshEvent {
    RefreshEvent {
        kind,
        message,
        summary,
        error,
    }
}

/// Where a refresh sends its events. The Tauri shell forwards them to the window.
pub type Emit = Arc<dyn Fn(RefreshEvent) + Send + Sync>;

/// The event for a refresh that could not even start (the data folder did not open).
pub fn failed_event(error: ApiError) -> RefreshEvent {
    event(
        RefreshEventKind::Failed,
        error.message.clone(),
        None,
        Some(error),
    )
}

pub struct WishtoryCore {
    inner: Arc<Core>,
}

impl WishtoryCore {
    /// Opens (creating if needed) Wishtory's data. `data_dir` is for tests; `None` uses the same
    /// folder every earlier release used, so saved history carries over.
    #[allow(
        clippy::unused_async,
        clippy::unused_async_trait_impl,
        reason = "the shell opens it from an async setup"
    )]
    pub async fn open(data_dir: Option<String>) -> Result<WishtoryCore, ApiError> {
        let dir = match data_dir {
            Some(d) => PathBuf::from(d),
            None => wishtory_core::default_data_dir()?,
        };
        Ok(WishtoryCore {
            inner: Arc::new(Core::open(&dir)?),
        })
    }

    pub async fn discover_games(&self) -> Result<Vec<GameInstall>, ApiError> {
        Ok(self
            .inner
            .discover_games()
            .await?
            .into_iter()
            .map(Into::into)
            .collect())
    }
    pub async fn get_game_locations(&self) -> Result<GameLocations, ApiError> {
        Ok(self.inner.get_game_locations().await?.into())
    }
    pub async fn set_game_locations(
        &self,
        locations: Vec<String>,
    ) -> Result<GameLocations, ApiError> {
        Ok(self.inner.set_game_locations(locations).await?.into())
    }

    /// Read-only: finds the history link the game already cached, then downloads.
    /// `full` downloads everything the server still keeps instead of stopping at what is saved.
    pub async fn refresh_from_game(&self, game: GameId, full: bool, events: Emit) {
        let progress = progress_sink(&events);
        let result = self
            .inner
            .refresh_from_game(game.into(), full, progress)
            .await;
        finish(&events, result);
    }

    /// Same, with a link the person pasted.
    pub async fn fetch_history(&self, game: GameId, url: String, full: bool, events: Emit) {
        let progress = progress_sink(&events);
        let result = self
            .inner
            .fetch_history(game.into(), url, full, progress)
            .await;
        finish(&events, result);
    }

    pub async fn list_accounts(&self) -> Result<Vec<Account>, ApiError> {
        Ok(self
            .inner
            .list_accounts()
            .await?
            .into_iter()
            .filter_map(Account::from_core)
            .collect())
    }
    pub async fn delete_account(&self, game: GameId, uid: String) -> Result<(), ApiError> {
        Ok(self.inner.delete_account(game.into(), uid).await?)
    }
    /// Names an account; an empty `nickname` clears it. The core refuses more than 40 characters and any control
    /// or invisible character, with a message meant to be shown as it is.
    pub async fn set_account_nickname(
        &self,
        game: GameId,
        uid: String,
        nickname: String,
    ) -> Result<(), ApiError> {
        Ok(self
            .inner
            .set_account_nickname(game.into(), uid, nickname)
            .await?)
    }
    /// Returns how many pulls were removed.
    pub async fn clear_all_history(&self) -> Result<i64, ApiError> {
        Ok(crate::convert::wide(self.inner.clear_all_history().await?))
    }

    /// Newest first. `banner` is one of the keys from [`game_meta`], or `None` for every banner.
    /// `min_rank` of 4 leaves out the 3★ pulls and 5 keeps only the 5★ ones.
    pub async fn get_history(
        &self,
        game: GameId,
        uid: String,
        banner: Option<String>,
        min_rank: Option<u8>,
    ) -> Result<Vec<HistoryPull>, ApiError> {
        Ok(self
            .inner
            .get_history(game.into(), uid, banner, min_rank)
            .await?
            .into_iter()
            .map(Into::into)
            .collect())
    }
    pub async fn get_pity(&self, game: GameId, uid: String) -> Result<Vec<BannerPity>, ApiError> {
        Ok(self
            .inner
            .get_pity(game.into(), uid)
            .await?
            .into_iter()
            .map(Into::into)
            .collect())
    }

    /// Every 5★ (`rank` 5) or 4★ (`rank` 4) pull of one banner, oldest first. `get_pity` only carries
    /// the newest ones.
    pub async fn get_banner_pulls(
        &self,
        game: GameId,
        uid: String,
        banner: String,
        rank: u8,
    ) -> Result<BannerStars, ApiError> {
        Ok(self
            .inner
            .get_banner_pulls(game.into(), uid, banner, rank)
            .await?
            .into())
    }

    pub async fn get_catalog(&self) -> Result<GameCatalog, ApiError> {
        let catalog = self.inner.get_catalog().await?;
        Ok(GameCatalog::from(&*catalog))
    }
    pub async fn get_banners(&self) -> Result<BannerList, ApiError> {
        let banners = self.inner.get_banners().await?;
        Ok(BannerList::from(&*banners))
    }
    // ---- Game catalog: one version, checked, reviewed and applied as a whole ----

    pub async fn get_catalog_status(&self) -> Result<CatalogStatus, ApiError> {
        Ok(self.inner.get_catalog_status().await?.into())
    }
    /// Asks for a newer release. One that changes no saved pull is applied by itself (when the
    /// setting allows); any other waits for `apply_catalog`. `force` skips the once-a-day gate.
    pub async fn check_catalog(&self, force: bool) -> Result<CatalogCheck, ApiError> {
        Ok(self.inner.check_catalog(force).await?.into())
    }
    pub async fn get_catalog_review(&self) -> Result<Option<CatalogReview>, ApiError> {
        Ok(self.inner.get_catalog_review().await?.map(Into::into))
    }
    /// A page of the saved pulls of one account that the waiting release would read differently.
    pub async fn get_impact_page(
        &self,
        game: GameId,
        uid: String,
        offset: i64,
        limit: i64,
    ) -> Result<Vec<AffectedPull>, ApiError> {
        let pulls = self
            .inner
            .get_impact_page(
                game.into(),
                uid,
                usize::try_from(offset.max(0)).unwrap_or(usize::MAX),
                usize::try_from(limit.clamp(0, 200)).unwrap_or(200),
            )
            .await?;
        Ok(pulls
            .into_iter()
            .filter_map(AffectedPull::from_core)
            .collect())
    }
    /// Applies the waiting release. `version` and `fingerprint` come from the review the person
    /// saw; if the saved pulls changed since, nothing is applied and `stale` is set.
    pub async fn apply_catalog(
        &self,
        version: i64,
        fingerprint: String,
    ) -> Result<ApplyResult, ApiError> {
        Ok(self
            .inner
            .apply_catalog(Some((
                u64::try_from(version.max(0)).unwrap_or(0),
                fingerprint,
            )))
            .await?
            .into())
    }
    /// "Not now": keeps the release waiting but stops the start-up notice for it.
    pub async fn dismiss_catalog(&self) -> Result<(), ApiError> {
        Ok(self.inner.dismiss_catalog().await?)
    }
    pub async fn get_catalog_history(&self) -> Result<Vec<CatalogHistoryEntry>, ApiError> {
        Ok(self
            .inner
            .get_catalog_history()
            .await?
            .into_iter()
            .map(Into::into)
            .collect())
    }
    pub fn set_catalog_auto_apply(&self, enabled: bool) -> Result<bool, ApiError> {
        Ok(self.inner.set_catalog_auto_apply(enabled)?)
    }

    // ---- Cloud backup: the person's own Google Drive, encrypted on this PC ----

    pub fn cloud_status(&self) -> CloudStatus {
        self.inner.cloud_status()
    }
    /// Opens Google's sign-in page in the browser and waits (up to five minutes) for the person to
    /// finish. `passphrase` encrypts every backup and is kept in the system's credential store.
    pub async fn cloud_sign_in(&self, passphrase: String) -> Result<CloudStatus, ApiError> {
        Ok(self.inner.cloud_sign_in(passphrase).await?)
    }
    /// Changes the saved passphrase. It must open the newest backup, unless `start_over` begins a new set of
    /// backups with it; the old backups stay either way.
    pub async fn cloud_set_passphrase(
        &self,
        passphrase: String,
        start_over: bool,
    ) -> Result<CloudStatus, ApiError> {
        Ok(self
            .inner
            .cloud_set_passphrase(passphrase, start_over)
            .await?)
    }
    /// Gives up a sign-in that is waiting for the browser.
    pub fn cloud_cancel_sign_in(&self) {
        self.inner.cloud_cancel_sign_in();
    }
    /// Disconnects from Google. `delete_backups` also deletes the backup files from Drive first.
    pub async fn cloud_sign_out(&self, delete_backups: bool) -> Result<CloudStatus, ApiError> {
        Ok(self.inner.cloud_sign_out(delete_backups).await?)
    }
    pub fn cloud_set_auto_backup(&self, enabled: bool) -> Result<CloudStatus, ApiError> {
        Ok(self.inner.cloud_set_auto_backup(enabled)?)
    }
    pub async fn cloud_backup_now(&self) -> Result<CloudBackup, ApiError> {
        Ok(self.inner.cloud_backup_now().await?)
    }
    /// The automatic backup: runs only if switched on, and pulls were saved since the last one or it is over a day old.
    pub async fn cloud_backup_if_due(&self) -> Result<Option<CloudBackup>, ApiError> {
        Ok(self.inner.cloud_backup_if_due().await?)
    }
    /// Newest first.
    pub async fn cloud_list_backups(&self) -> Result<Vec<CloudBackup>, ApiError> {
        Ok(self.inner.cloud_list_backups().await?)
    }
    /// Merges a backup into the saved history. `passphrase` is only for a backup made under a
    /// different passphrase than the one saved on this PC.
    pub async fn cloud_restore(
        &self,
        id: String,
        passphrase: Option<String>,
    ) -> Result<ImportSummary, ApiError> {
        Ok(self.inner.cloud_restore(id, passphrase).await?.into())
    }

    pub async fn import_file(&self, path: String) -> Result<ImportSummary, ApiError> {
        Ok(self.inner.import_file(path).await?.into())
    }
    /// `format` is one of the ids the Import / Export page offers; `game` and `uid` select one
    /// account, or both `None` for everything.
    pub async fn export_file(
        &self,
        path: String,
        format: String,
        game: Option<GameId>,
        uid: Option<String>,
    ) -> Result<(), ApiError> {
        Ok(self
            .inner
            .export_file(path, format, game.map(Game::from), uid)
            .await?)
    }
}

fn progress_sink(events: &Emit) -> wishtory_core::Progress {
    let events = events.clone();
    Arc::new(move |line: String| {
        events(event(RefreshEventKind::Progress, line, None, None));
    })
}

fn finish(events: &Emit, result: Result<ops::FetchSummary, wishtory_core::error::AppError>) {
    let event = match result.map_err(ApiError::from).and_then(|s| {
        FetchSummary::from_core(s).ok_or_else(|| ApiError {
            code: super::error::ErrorCode::Other,
            message: "The history belongs to a game this version does not know.".into(),
        })
    }) {
        Ok(summary) => event(
            RefreshEventKind::Finished,
            String::new(),
            Some(summary),
            None,
        ),
        Err(e) => event(RefreshEventKind::Failed, e.message.clone(), None, Some(e)),
    };
    events(event);
}

// ---- App-level helpers that need no open database ----

/// Static per-game naming (the History banner filter), kept in Rust so the UI holds no copy.
pub fn game_meta() -> Vec<GameMeta> {
    ops::get_game_meta()
        .into_iter()
        .filter_map(GameMeta::from_core)
        .collect()
}
pub fn get_about() -> AboutInfo {
    about::get_about().into()
}
/// Opens one of the links Wishtory shows. Anything outside the fixed allow-list is refused.
#[allow(
    clippy::needless_pass_by_value,
    reason = "the shell passes owned strings"
)]
pub fn open_external(url: String) -> Result<(), ApiError> {
    Ok(about::open_external(&url)?)
}
pub async fn check_app_update() -> Result<AppUpdate, ApiError> {
    Ok(update::check_app_update().await?.into())
}
pub fn set_logging_enabled(enabled: bool) {
    logging::set_logging_enabled(enabled);
}
pub fn get_logs() -> Vec<LogEntry> {
    logging::get_logs().into_iter().map(Into::into).collect()
}
pub fn clear_logs() {
    logging::clear_logs();
}
