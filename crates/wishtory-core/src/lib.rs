// Wishtory core: SAFETY MODEL
// -----------------------------------------------------------------------------
// * Game files are accessed READ-ONLY, and only from Rust (discover.rs, authkey.rs).
// * We never attach to / inject into / talk to the game process.
// * We never write to game folders, never set proxies, never require admin rights.
// * Network traffic is the official HoYoverse history API (fetch.rs), the signed catalog, banner
//   list and pity rules (catalog.rs, rules.rs), a version check of this project's GitHub releases
//   (update.rs) and, from the app (not this crate), item pictures from enka.network and Paimon.moe's
//   GitHub repository. None of them is sent an account or wish data.
// * Cloud backup (cloud/) is OFF until the person signs in to Google. Then, and only then, wish
//   history is uploaded, encrypted on this PC with the person's passphrase, to the hidden app-data
//   folder of their own Google Drive. The Google sign-in and passphrase are kept in the operating
//   system's credential store, never in a file.
// -----------------------------------------------------------------------------
//! UI-agnostic core of Wishtory. A front end (the Tauri app, through `wishtory-api`) opens a
//! [`Core`] once and calls its methods; nothing in this crate knows about windows or toolkits.

#[macro_use]
pub mod logging;
pub mod about;
pub mod art;
pub mod authkey;
pub mod catalog;
pub mod cloud;
pub mod db;
pub mod discover;
pub mod error;
pub mod fetch;
pub mod fsutil;
pub mod impact;
pub mod models;
pub mod net;
pub mod nickname;
pub mod ops;
pub mod paimon_items;
pub mod pity;
pub mod rules;
pub mod schedule;
pub mod settings;
pub mod uigf;
pub mod update;
#[cfg(unix)]
mod wine;

use catalog::{BannerSet, BannerStore, Catalog, CatalogStore, ReleaseStore};
use db::Db;
use error::AppError;
use models::{Account, Game, GameInstall, GameLocations};
use pity::BannerPity;
use rules::RulesStore;
use settings::SettingsStore;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

/// The identifier of Wishtory's data folder. It has not changed since the first release, so a person's
/// saved history, cached catalog and settings are found again after every update.
pub const APP_ID: &str = "app.wishtory.desktop";

/// `%APPDATA%\app.wishtory.desktop` on Windows, `~/.local/share/app.wishtory.desktop` on Linux.
pub fn default_data_dir() -> Result<PathBuf, AppError> {
    dirs::data_dir()
        .map(|d| d.join(APP_ID))
        .ok_or_else(|| AppError::Io("Could not find a place to keep Wishtory's data.".into()))
}

/// `%LOCALAPPDATA%\app.wishtory.desktop\pictures` on Windows, `~/.cache/app.wishtory.desktop/pictures` on Linux.
/// Everything in it can be downloaded again.
pub fn default_art_dir() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join(APP_ID)
        .join("pictures")
}

/// Everything the app needs, opened once at start-up.
pub struct Core {
    pub db: Db,
    /// The release in use, a staged one and the catalog history.
    pub release: Arc<ReleaseStore>,
    pub catalog: Arc<CatalogStore>,
    pub banners: Arc<BannerStore>,
    pub rules: Arc<RulesStore>,
    pub settings: SettingsStore,
    pub cloud: cloud::Cloud,
    /// Held for as long as this copy of Wishtory runs: a second copy on the same data folder would race
    /// on the settings file and on cloud backups. The system releases it when the process ends, however.
    _instance_lock: std::fs::File,
}

/// Takes the exclusive lock on the data folder, or says that another copy of Wishtory has it. A file
/// system that cannot lock (some network shares) is not a reason to refuse to start.
fn lock_data_dir(dir: &Path) -> Result<std::fs::File, AppError> {
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("wishtory.lock"))?;
    match file.try_lock() {
        Err(std::fs::TryLockError::WouldBlock) => Err(AppError::Message(
            "Wishtory is already open. Close the other window first: two copies must not use the same data."
                .into(),
        )),
        Ok(()) | Err(std::fs::TryLockError::Error(_)) => Ok(file),
    }
}

/// Status lines while a refresh runs. Plain text only: never a link or authkey.
pub type Progress = Arc<dyn Fn(String) + Send + Sync>;

impl Core {
    pub fn open(dir: &Path) -> Result<Self, AppError> {
        std::fs::create_dir_all(dir)?;
        let instance_lock = lock_data_dir(dir)?;
        let feeds = ReleaseStore::open(dir);
        let db = Db::open(&dir.join("wishtory.db"))?;
        // Saved banners always belong to the banner list in use (this also repairs a crash
        // between a release becoming current and its banners being re-derived).
        db.ensure_derived(&format!(
            "banners:{}",
            feeds.banners.current().banners_version
        ))?;
        Ok(Self {
            db,
            release: Arc::new(feeds.release),
            catalog: Arc::new(feeds.catalog),
            banners: Arc::new(feeds.banners),
            rules: Arc::new(feeds.rules),
            settings: SettingsStore::open(dir),
            cloud: cloud::Cloud::new(),
            _instance_lock: instance_lock,
        })
    }

    pub async fn discover_games(&self) -> Result<Vec<GameInstall>, AppError> {
        ops::discover_games().await
    }
    pub async fn get_game_locations(&self) -> Result<GameLocations, AppError> {
        ops::get_game_locations(&self.settings).await
    }
    pub async fn set_game_locations(
        &self,
        locations: Vec<String>,
    ) -> Result<GameLocations, AppError> {
        ops::set_game_locations(&self.settings, locations).await
    }
    pub async fn fetch_history(
        &self,
        game: Game,
        url: String,
        full: bool,
        progress: Progress,
    ) -> Result<ops::FetchSummary, AppError> {
        let progress = move |m: String| progress(m);
        let summary =
            ops::fetch_history(&progress, &self.db, &self.banners, game, url, Some(full)).await?;
        self.note_saved(summary.added);
        Ok(summary)
    }
    pub async fn refresh_from_game(
        &self,
        game: Game,
        full: bool,
        progress: Progress,
    ) -> Result<ops::FetchSummary, AppError> {
        let progress = move |m: String| progress(m);
        let summary =
            ops::refresh_from_game(&progress, &self.db, &self.banners, game, Some(full)).await?;
        self.note_saved(summary.added);
        Ok(summary)
    }
    /// New pulls are worth a cloud backup before tomorrow.
    fn note_saved(&self, added: usize) {
        if added > 0 {
            self.cloud.history_changed(&self.settings);
        }
    }
    pub async fn list_accounts(&self) -> Result<Vec<Account>, AppError> {
        ops::list_accounts(&self.db).await
    }
    pub async fn delete_account(&self, game: Game, uid: String) -> Result<(), AppError> {
        ops::delete_account(&self.db, game, uid).await
    }
    /// Names an account; an empty `nickname` clears it. See [`nickname::clean_nickname`] for what is refused.
    pub async fn set_account_nickname(
        &self,
        game: Game,
        uid: String,
        nickname: String,
    ) -> Result<(), AppError> {
        ops::set_account_nickname(&self.db, game, uid, nickname).await
    }
    pub async fn clear_all_history(&self) -> Result<usize, AppError> {
        ops::clear_all_history(&self.db).await
    }
    pub async fn get_catalog(&self) -> Result<Arc<Catalog>, AppError> {
        ops::get_catalog(&self.catalog).await
    }
    pub async fn get_banners(&self) -> Result<Arc<BannerSet>, AppError> {
        ops::get_banners(&self.banners).await
    }
    fn catalog_ctx(&self) -> ops::CatalogCtx {
        ops::CatalogCtx {
            db: self.db.clone(),
            release: self.release.clone(),
            catalog: self.catalog.clone(),
            banners: self.banners.clone(),
            rules: self.rules.clone(),
            auto_apply: self.settings.catalog().auto_apply,
        }
    }
    pub async fn get_catalog_status(&self) -> Result<ops::CatalogStatus, AppError> {
        ops::get_catalog_status(&self.catalog_ctx()).await
    }
    pub async fn check_catalog(&self, force: bool) -> Result<ops::CatalogCheck, AppError> {
        ops::check_catalog(&self.catalog_ctx(), force).await
    }
    pub async fn get_catalog_review(&self) -> Result<Option<ops::CatalogReview>, AppError> {
        ops::get_catalog_review(&self.catalog_ctx()).await
    }
    pub async fn get_impact_page(
        &self,
        game: Game,
        uid: String,
        offset: usize,
        limit: usize,
    ) -> Result<Vec<impact::AffectedPull>, AppError> {
        ops::get_impact_page(&self.catalog_ctx(), game, uid, offset, limit).await
    }
    pub async fn apply_catalog(
        &self,
        reviewed: Option<(u64, String)>,
    ) -> Result<ops::ApplyResult, AppError> {
        ops::apply_catalog(&self.catalog_ctx(), reviewed).await
    }
    pub async fn dismiss_catalog(&self) -> Result<(), AppError> {
        ops::dismiss_catalog(&self.catalog_ctx()).await
    }
    pub async fn get_catalog_history(&self) -> Result<Vec<catalog::HistoryEntry>, AppError> {
        ops::get_catalog_history(&self.catalog_ctx()).await
    }
    pub fn catalog_auto_apply(&self) -> bool {
        self.settings.catalog().auto_apply
    }
    pub fn set_catalog_auto_apply(&self, enabled: bool) -> Result<bool, AppError> {
        Ok(self.settings.set_catalog_auto_apply(enabled)?.auto_apply)
    }
    pub async fn get_history(
        &self,
        game: Game,
        uid: String,
        banner: Option<String>,
        min_rank: Option<u8>,
    ) -> Result<Vec<ops::HistoryPull>, AppError> {
        ops::get_history(
            &self.db,
            &self.catalog,
            &self.banners,
            game,
            uid,
            banner,
            min_rank,
        )
        .await
    }
    pub async fn get_pity(&self, game: Game, uid: String) -> Result<Vec<BannerPity>, AppError> {
        ops::get_pity(&self.db, &self.banners, &self.rules, game, uid).await
    }
    pub async fn get_banner_pulls(
        &self,
        game: Game,
        uid: String,
        banner: String,
        rank: u8,
    ) -> Result<ops::BannerStars, AppError> {
        ops::get_banner_pulls(
            &self.db,
            &self.banners,
            &self.rules,
            game,
            uid,
            banner,
            rank,
        )
        .await
    }
    pub async fn import_file(&self, path: String) -> Result<uigf::ImportSummary, AppError> {
        let summary = ops::import_file(&self.db, &self.catalog, &self.banners, path).await?;
        self.note_saved(summary.added);
        Ok(summary)
    }
    pub async fn export_file(
        &self,
        path: String,
        format: String,
        game: Option<Game>,
        uid: Option<String>,
    ) -> Result<(), AppError> {
        ops::export_file(&self.db, &self.catalog, path, format, game, uid).await
    }

    // ---- Cloud backup (Google Drive app-data folder) ----

    pub fn cloud_status(&self) -> cloud::CloudStatus {
        self.cloud.status(&self.settings)
    }
    pub async fn cloud_sign_in(&self, passphrase: String) -> Result<cloud::CloudStatus, AppError> {
        self.cloud.sign_in(&self.settings, passphrase).await
    }
    pub fn cloud_cancel_sign_in(&self) {
        self.cloud.cancel_sign_in();
    }
    pub async fn cloud_sign_out(
        &self,
        delete_backups: bool,
    ) -> Result<cloud::CloudStatus, AppError> {
        self.cloud.sign_out(&self.settings, delete_backups).await
    }
    pub fn cloud_set_auto_backup(&self, enabled: bool) -> Result<cloud::CloudStatus, AppError> {
        self.cloud.set_auto_backup(&self.settings, enabled)
    }
    /// See [`cloud::Cloud::set_passphrase`].
    pub async fn cloud_set_passphrase(
        &self,
        passphrase: String,
        start_over: bool,
    ) -> Result<cloud::CloudStatus, AppError> {
        self.cloud
            .set_passphrase(&self.settings, passphrase, start_over)
            .await
    }
    pub async fn cloud_backup_now(&self) -> Result<cloud::CloudBackup, AppError> {
        self.cloud
            .backup_now(&self.db, &self.catalog, &self.settings)
            .await
    }
    pub async fn cloud_backup_if_due(&self) -> Result<Option<cloud::CloudBackup>, AppError> {
        self.cloud
            .backup_if_due(&self.db, &self.catalog, &self.settings)
            .await
    }
    pub async fn cloud_list_backups(&self) -> Result<Vec<cloud::CloudBackup>, AppError> {
        self.cloud.list_backups(&self.settings).await
    }
    pub async fn cloud_restore(
        &self,
        id: String,
        passphrase: Option<String>,
    ) -> Result<uigf::ImportSummary, AppError> {
        self.cloud
            .restore(
                &self.db,
                &self.catalog,
                &self.banners,
                &self.settings,
                id,
                passphrase,
            )
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_copy_on_the_same_data_folder_is_refused_until_the_first_closes() {
        let dir = std::env::temp_dir().join(format!("wishtory-lock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let first = Core::open(&dir).unwrap();
        match Core::open(&dir) {
            Err(AppError::Message(m)) => assert!(m.contains("already open"), "{m}"),
            Err(other) => panic!("{other:?}"),
            Ok(_) => panic!("a second copy was allowed"),
        }
        // Another data folder is no problem, and closing the first one frees the folder.
        let other_dir = dir.join("elsewhere");
        assert!(Core::open(&other_dir).is_ok());
        drop(first);
        assert!(Core::open(&dir).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
