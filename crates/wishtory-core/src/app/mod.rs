//! The one handle a front end holds: it opens the data folder once and answers every call of the interface. Nothing
//! here knows about windows or toolkits; the Tauri shell in `src-tauri` forwards to it.

mod analyses;
mod importing;
mod running;
#[cfg(test)]
mod tests;

pub use crate::import_progress::ImportProgress;
use crate::{
    about,
    analysis::GameData,
    catalog::{BannerStore, CatalogStore, ReleaseStore},
    clock,
    cloud::{Cloud, CloudBackup, CloudStatus},
    contract::{BannerList, CatalogHistoryEntry, GameCatalog},
    db::{Between, Db, LastImport, Missing, OUT_OF_DATE, SafetyCopy, UpgradeNotice},
    discover,
    error::{ApiError, AppError},
    fetch::RefreshProgress,
    impact::AffectedPull,
    insights::{Highlight, HistoryTable, Insights, PoolPity, PoolStars, PullPlan},
    logging::Level,
    models::{Account, Game, GameInstall, GameLocations, Pool},
    ops::{
        self,
        refresh::{Refresh, Refreshed},
        releases::{self, ApplyResult, CatalogCheck, CatalogCtx, CatalogReview, CatalogStatus},
    },
    place::Place,
    rules::RulesStore,
    settings::{self, SettingsStore},
    uigf::{ExportFormat, ExportSummary, ImportSummary},
};
use analyses::Analyses;
pub use importing::FileImport;
use running::Running;
use serde::Serialize;
use std::{
    future::poll_fn,
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
    pin::pin,
    sync::Arc,
    task::Poll,
    time::Duration,
};

/// How long a folder may take to say that it is there.
const FOLDER_ANSWERS: Duration = Duration::from_secs(10);

/// What a finished refresh did.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct FetchSummary {
    pub game: Game,
    pub uid: String,
    pub fetched: usize,
    pub added: usize,
    /// Rows that were removed because they repeated a pull. They came from a file, and the game's own complete history
    /// showed that they are none of their own.
    pub repeats_removed: usize,
    /// Present when something is missing; the saved part is still usable.
    pub warning: Option<String>,
    /// The 5★ among the added pulls, oldest first.
    pub highlights: Vec<Highlight>,
    /// The history as it was before, when the refresh changed or removed pulls that were saved. It is among the safety
    /// copies. Null after an ordinary refresh, which only adds pulls.
    pub safety_copy_id: Option<String>,
}

/// What a refresh reports while it runs. The last event is always `Finished`, `Failed` or `Cancelled`.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum RefreshEvent {
    /// `message` is a short status line without a link in it.
    Progress {
        message: String,
        progress: Option<RefreshProgress>,
    },
    Finished {
        summary: FetchSummary,
    },
    Failed {
        error: ApiError,
    },
    Cancelled,
}

/// Where a refresh sends its events.
pub type Emit = Arc<dyn Fn(RefreshEvent) + Send + Sync>;

/// Everything the app needs, opened once at start-up.
pub struct App {
    pub db: Db,
    /// The release in use, a staged one and the catalog history.
    release: Arc<ReleaseStore>,
    catalog: Arc<CatalogStore>,
    banners: Arc<BannerStore>,
    rules: Arc<RulesStore>,
    settings: SettingsStore,
    cloud: Cloud,
    analyses: Arc<Analyses>,
    running: Running,
    imports: importing::Imports,
    /// Held for as long as this copy of Wishtory runs: a second copy on the same data folder would race
    /// on the settings file and on cloud backups. The system releases it when the process ends, however.
    _instance_lock: std::fs::File,
}

/// The file of the saved history in the data folder.
const HISTORY: &str = "wishtory.db";

fn unusable(dir: &Path, e: &std::io::Error) -> AppError {
    AppError::Io(format!(
        "Wishtory cannot use the folder for your history, {} ({e}). Make sure it is a folder you can write to, then start Wishtory again.",
        dir.display()
    ))
}

/// Takes the exclusive lock on the data folder, or says that another copy of Wishtory has it. A file
/// system that cannot lock (some network shares) is not a reason to refuse to start.
fn lock_data_dir(dir: &Path) -> Result<std::fs::File, AppError> {
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("wishtory.lock"))
        .map_err(|e| unusable(dir, &e))?;
    match file.try_lock() {
        Err(std::fs::TryLockError::WouldBlock) => Err(AppError::Message(
            "Wishtory is already open. Close the other window first: two copies must not use the same data."
                .into(),
        )),
        Ok(()) | Err(std::fs::TryLockError::Error(_)) => Ok(file),
    }
}

impl App {
    /// For the window that says why the app did not open: the safety copy that can take the place of the saved history when
    /// its file is damaged. `None` when something else is wrong, and when no copy helps.
    ///
    /// # Errors
    /// When another copy of Wishtory has the data.
    pub fn copy_for_a_damaged_history(dir: &Path) -> Result<Option<SafetyCopy>, AppError> {
        if !dir.is_dir() {
            return Ok(None);
        }
        let _instance_lock = lock_data_dir(dir)?;
        Ok(Db::newest_copy_for(&dir.join(HISTORY)))
    }

    /// Puts that copy in the place of the damaged history, in one step, and keeps the damaged file in the folder of the
    /// copies. The app can be opened then.
    ///
    /// # Errors
    /// When nothing was changed, or when another program holds the damaged file: the next start finishes it then.
    pub fn replace_the_damaged_history(dir: &Path, id: &str) -> Result<(), AppError> {
        let _instance_lock = lock_data_dir(dir)?;
        Db::go_back(&dir.join(HISTORY), id)
    }

    /// Opens Wishtory's data in `dir`, creating it when there is none.
    pub fn open(dir: &Path) -> Result<Self, AppError> {
        std::fs::create_dir_all(dir).map_err(|e| unusable(dir, &e))?;
        let instance_lock = lock_data_dir(dir)?;
        let feeds = ReleaseStore::open(dir);
        let db = Db::open_with(&dir.join(HISTORY), feeds.catalog.current())?;
        Ok(Self {
            db,
            release: Arc::new(feeds.release),
            catalog: Arc::new(feeds.catalog),
            banners: Arc::new(feeds.banners),
            rules: Arc::new(feeds.rules),
            settings: SettingsStore::open(dir),
            cloud: Cloud::new(&Place::of(dir)),
            analyses: Arc::default(),
            running: Running::default(),
            imports: importing::Imports::default(),
            _instance_lock: instance_lock,
        })
    }

    /// For the end of the app: puts the whole history into its one file. Waits for an import that is being saved.
    pub fn close(&self) {
        if let Err(error) = self.db.write_back() {
            wlog!(
                Level::Warn,
                "The log of the history was not written back; the next start reads it: {error}"
            );
        }
    }

    // ---- Games on this PC ----

    pub async fn discover_games(&self) -> Result<Vec<GameInstall>, AppError> {
        self.db.run(|_| discover::discover_all()).await
    }

    /// Where games are searched for: the extra folders the person added and, on Linux, the Wine and
    /// Proton prefixes found automatically. `supported` is false on Windows.
    pub async fn game_locations(&self) -> Result<GameLocations, AppError> {
        let locations = self.settings.game_locations()?;
        self.db
            .run(|_| {
                Ok(GameLocations {
                    supported: settings::LOCATIONS_SUPPORTED,
                    locations,
                    detected: discover::detect_prefixes(),
                })
            })
            .await
    }

    pub async fn set_game_locations(
        &self,
        locations: Vec<String>,
    ) -> Result<GameLocations, AppError> {
        let new = self.settings.new_locations(&locations)?;
        let looked = self.db.run(move |_| settings::must_be_folders(&new));
        tokio::time::timeout(FOLDER_ANSWERS, looked)
            .await
            .map_err(|_| {
                AppError::Message(
                    "That folder does not answer. Check that its drive is connected, then add it again.".into(),
                )
            })??;
        self.settings.set_game_locations(&locations)?;
        self.game_locations().await
    }

    // ---- Refresh ----

    /// Read-only: finds the history link the game already cached, then downloads. `full` downloads everything the
    /// server still keeps instead of stopping where the saved history is complete.
    pub async fn refresh_from_game(&self, game: Game, full: bool, emit: Emit) {
        self.refresh(full, emit, async |refresh| refresh.from_game(game).await)
            .await;
    }

    /// The same with a link the person pasted.
    pub async fn fetch_history(&self, game: Game, url: &str, full: bool, emit: Emit) {
        self.refresh(full, emit, async |refresh| {
            refresh.from_link(game, url).await
        })
        .await;
    }

    /// Stops a refresh that is still downloading, or about to. Nothing of it is saved. Pulls that are being saved are
    /// saved.
    pub fn cancel_refresh(&self) {
        self.running.cancel();
    }

    async fn refresh(
        &self,
        full: bool,
        emit: Emit,
        work: impl AsyncFnOnce(Refresh<'_>) -> Result<Refreshed, AppError>,
    ) {
        let turn = match self.running.begin() {
            Ok(turn) => turn,
            Err(e) => return emit(RefreshEvent::Failed { error: e.into() }),
        };
        let report = |message: String, progress| emit(RefreshEvent::Progress { message, progress });
        let result = work(Refresh {
            db: &self.db,
            full,
            report: &report,
            cancel: &turn.cancel,
        })
        .await;
        let last = match result {
            Ok(done) => RefreshEvent::Finished {
                summary: self.summary(done).await,
            },
            Err(AppError::Cancelled) => RefreshEvent::Cancelled,
            Err(e) => RefreshEvent::Failed { error: e.into() },
        };
        drop(turn); // whoever hears the last event may begin the next one
        emit(last);
    }

    /// New pulls are worth a cloud backup before tomorrow.
    fn note_saved(&self, added: usize) {
        if added > 0 {
            self.cloud.history_changed(&self.settings);
        }
    }

    async fn summary(&self, done: Refreshed) -> FetchSummary {
        let added = done.added.len();
        self.note_saved(added);
        // The pulls are saved whatever happens here, so a problem only costs the list of new 5★.
        let highlights = if added == 0 {
            Vec::new()
        } else {
            let new = done.added;
            self.analysed(done.game, done.uid.clone(), move |analysis| {
                Ok(analysis.highlights(&new.iter().map(String::as_str).collect()))
            })
            .await
            .inspect_err(|e| wlog!(Level::Warn, "the new 5★ could not be listed: {e}"))
            .unwrap_or_default()
        };
        FetchSummary {
            game: done.game,
            uid: done.uid,
            fetched: done.fetched,
            added,
            repeats_removed: done.repeats_removed,
            warning: done.warning,
            highlights,
            safety_copy_id: done.safety_copy_id,
        }
    }

    // ---- Accounts ----

    pub async fn list_accounts(&self) -> Result<Vec<Account>, AppError> {
        self.db.run(Db::list_accounts).await
    }

    /// Deletes an account and its pulls, after making a safety copy.
    pub async fn delete_account(&self, game: Game, uid: String) -> Result<(), AppError> {
        self.db
            .run(move |db| {
                db.delete_account(game, &uid)?;
                wlog!(
                    Level::Info,
                    "{}: removed UID {uid} from Wishtory",
                    game.as_str()
                );
                Ok(())
            })
            .await
    }

    /// Names an account; an empty `nickname` clears it. See [`crate::nickname::clean_nickname`] for what is refused.
    pub async fn set_account_nickname(
        &self,
        game: Game,
        uid: String,
        nickname: String,
    ) -> Result<(), AppError> {
        self.db
            .run(move |db| {
                db.set_nickname(game, &uid, &nickname)?;
                // The nickname itself stays out of the log: it is the person's own words.
                let what = if nickname.trim().is_empty() {
                    "cleared"
                } else {
                    "changed"
                };
                wlog!(
                    Level::Info,
                    "{}: nickname {what} for UID {uid}",
                    game.as_str()
                );
                Ok(())
            })
            .await
    }

    /// Removes everything saved, after making a safety copy. Returns how many pulls there were.
    pub async fn clear_all_history(&self) -> Result<usize, AppError> {
        self.db
            .run(|db| {
                db.clear_all_history()
                    .inspect(|n| wlog!(Level::Info, "cleared all saved history ({n} pulls)"))
            })
            .await
            .inspect(|_| self.stop_reading_for_nothing())
    }

    /// What a refresh reads is not saved once the history it began with is gone.
    fn stop_reading_for_nothing(&self) {
        self.running.stop();
    }

    /// The last cloud backup holds another history now, too.
    fn history_was_replaced(&self) {
        self.stop_reading_for_nothing();
        self.cloud.history_changed(&self.settings);
    }

    /// Keeps all accounts on this PC, without changing Undo import or scheduling a cloud backup.
    pub async fn create_safety_copy(&self) -> Result<SafetyCopy, AppError> {
        answered(self.db.run_whole(Db::create_safety_copy)).await
    }

    /// Newest first.
    pub async fn list_safety_copies(&self) -> Result<Vec<SafetyCopy>, AppError> {
        self.db.run(|db| Ok(db.list_safety_copies())).await
    }

    /// Replaces the saved history with a safety copy. The history as it is now becomes a safety copy itself.
    pub async fn restore_safety_copy(&self, id: String) -> Result<(), AppError> {
        let restore = self.db.run_whole(move |db| {
            db.restore_safety_copy(&id)
                .inspect(|()| wlog!(Level::Info, "brought back the safety copy {id}"))
                .inspect_err(|e| wlog!(Level::Error, "the safety copy was not restored: {e}"))
        });
        answered(async {
            restore.await?;
            self.history_was_replaced();
            Ok(())
        })
        .await
    }

    /// Shows the folder of the safety copies in the file manager. Every copy is a file named after its id.
    pub async fn open_safety_folder(&self) -> Result<(), AppError> {
        self.db
            .run(|db| {
                let folder = db.safety_folder().ok_or_else(|| {
                    AppError::Message(
                        "There are no safety copies yet. Wishtory makes one before it imports, deletes or converts anything."
                            .into(),
                    )
                })?;
                about::open_folder(&folder).map_err(|e| {
                    AppError::Message(format!(
                        "Wishtory could not open the folder ({e}). Your safety copies are in {}.",
                        folder.display()
                    ))
                })
            })
            .await
    }

    /// What an upgrade did that the person has not dismissed yet.
    pub async fn upgrade_notice(&self) -> Result<Option<UpgradeNotice>, AppError> {
        self.db.run(Db::upgrade_notice).await
    }

    pub async fn dismiss_upgrade_notice(&self) -> Result<(), AppError> {
        self.db.run(Db::dismiss_upgrade_notice).await
    }

    // ---- What the saved pulls say ----

    /// Runs `view` on the analysis of an account, which is kept until its pulls or the game data change.
    async fn analysed<T: Send + 'static>(
        &self,
        game: Game,
        uid: String,
        view: impl FnOnce(&crate::analysis::Analysis) -> Result<T, AppError> + Send + 'static,
    ) -> Result<T, AppError> {
        let analyses = self.analyses.clone();
        let (banners, rules) = (self.banners.current(), self.rules.current());
        self.db
            .run(move |db| {
                let names = db.names();
                let data = GameData {
                    names: &names,
                    banners: &banners,
                    rules: &rules,
                };
                view(&*analyses.get(db, game, &uid, data)?)
            })
            .await
    }

    pub async fn pity(&self, game: Game, uid: String) -> Result<Vec<PoolPity>, AppError> {
        self.analysed(game, uid, |a| Ok(a.pity(clock::utc_now())))
            .await
    }

    /// Takes what the person says about one of the gaps in [`PoolPity`], named by its ends, for every pool of the account.
    /// `None` takes an earlier answer back.
    pub async fn answer_gap(
        &self,
        game: Game,
        uid: String,
        (from, to): (Option<String>, String),
        missing: Option<Missing>,
    ) -> Result<(), AppError> {
        let read = |time: &str| {
            clock::parse(time).ok_or_else(|| AppError::Message(OUT_OF_DATE.to_owned()))
        };
        let between = Between {
            from: from.as_deref().map(read).transpose()?,
            to: read(&to)?,
        };
        let Some(missing) = missing else {
            let work = move |db: &Db| db.take_back_answer(game, &uid, between);
            return self.db.run(work).await;
        };
        // Only what is asked can be answered: somebody may still look at counters from before the last refresh.
        let look = move |a: &crate::analysis::Analysis| Ok((a.stamp, a.gap(between)));
        let (seen, gap) = self.analysed(game, uid, look).await?;
        let gap = gap.ok_or_else(|| AppError::Message(OUT_OF_DATE.into()))?;
        if gap.missing == Some(missing) {
            return Ok(());
        }
        let work = move |db: &Db| db.answer(seen, between, missing);
        self.db.run(work).await
    }

    /// Every 5★ (`rank` 5) or 4★ (`rank` 4) of one pool, oldest first. [`App::pity`] only carries the newest ones.
    pub async fn pool_stars(
        &self,
        game: Game,
        uid: String,
        pool: Pool,
        rank: u8,
    ) -> Result<PoolStars, AppError> {
        self.analysed(game, uid, move |a| a.stars(pool, rank)).await
    }

    pub async fn history(&self, game: Game, uid: String) -> Result<HistoryTable, AppError> {
        self.analysed(game, uid, |a| Ok(a.history())).await
    }

    pub async fn insights(&self, game: Game, uid: String) -> Result<Insights, AppError> {
        self.analysed(game, uid, |a| Ok(a.insights(clock::utc_now())))
            .await
    }

    pub async fn plan_pulls(
        &self,
        game: Game,
        uid: String,
        pool: Pool,
        copies: u32,
    ) -> Result<PullPlan, AppError> {
        self.analysed(game, uid, move |a| a.plan(pool, copies))
            .await
    }

    // ---- Game catalog: one version, checked, reviewed and applied as a whole ----

    pub fn catalog(&self) -> GameCatalog {
        GameCatalog::from(&*self.catalog.current())
    }

    /// The banners of a game with the moments they open and close on a server in `timezone` (hours from UTC).
    pub fn banners(&self, game: Game, timezone: i32) -> BannerList {
        BannerList::new(&self.banners.current(), game, timezone)
    }

    fn releases(&self) -> CatalogCtx {
        CatalogCtx {
            db: self.db.clone(),
            release: self.release.clone(),
            catalog: self.catalog.clone(),
            banners: self.banners.clone(),
            rules: self.rules.clone(),
            auto_apply: self.settings.catalog().auto_apply,
        }
    }

    pub async fn catalog_status(&self) -> Result<CatalogStatus, AppError> {
        releases::status(&self.releases()).await
    }

    /// Asks for a newer release. One that changes no saved pull is applied by itself (when the
    /// setting allows); any other waits for [`App::apply_catalog`]. `force` skips the once-a-day gate.
    pub async fn check_catalog(&self, force: bool) -> Result<CatalogCheck, AppError> {
        releases::check(&self.releases(), force).await
    }

    pub async fn catalog_review(&self) -> Result<Option<CatalogReview>, AppError> {
        releases::review(&self.releases()).await
    }

    /// A page of the saved pulls of one account that the waiting release would read differently.
    pub async fn impact_page(
        &self,
        game: Game,
        uid: &str,
        offset: usize,
        limit: usize,
    ) -> Result<Vec<AffectedPull>, AppError> {
        releases::impact_page(&self.releases(), game, uid, offset, limit).await
    }

    /// Applies the waiting release. `version` and `fingerprint` come from the review the person
    /// saw; if the saved pulls changed since, nothing is applied and `stale` is set.
    pub async fn apply_catalog(
        &self,
        version: u64,
        fingerprint: &str,
    ) -> Result<ApplyResult, AppError> {
        releases::apply(&self.releases(), version, fingerprint).await
    }

    /// "Not now": keeps the release waiting but stops the start-up notice for it.
    pub fn dismiss_catalog(&self) {
        releases::dismiss(&self.releases());
    }

    pub fn catalog_history(&self) -> Vec<CatalogHistoryEntry> {
        releases::history(&self.releases())
    }

    pub fn set_catalog_auto_apply(&self, enabled: bool) -> Result<bool, AppError> {
        Ok(self.settings.set_catalog_auto_apply(enabled)?.auto_apply)
    }

    // ---- Import and export ----

    pub async fn import_file(&self, path: String) -> Result<ImportSummary, AppError> {
        self.begin_import()?.read(path, |_| {}).await
    }

    /// The last import, also one of a cloud backup, while it can be undone. That ends as soon as anything else is saved.
    pub async fn last_import(&self) -> Result<Option<LastImport>, AppError> {
        self.db.run(|db| Ok(db.last_import())).await
    }

    /// Brings back the history as it was before the last import, named by its safety copy. The history with the import in
    /// it becomes a safety copy itself.
    pub async fn undo_import(&self, id: String) -> Result<(), AppError> {
        let undo = self.db.run_whole(move |db| {
            db.undo_import(&id)
                .inspect(|()| wlog!(Level::Info, "undid an import with the safety copy {id}"))
                .inspect_err(|e| wlog!(Level::Error, "the import was not undone: {e}"))
        });
        answered(async {
            undo.await?;
            self.history_was_replaced();
            Ok(())
        })
        .await
    }

    /// `game` and `uid` select one account, or both `None` for everything.
    pub async fn export_file(
        &self,
        path: String,
        format: ExportFormat,
        game: Option<Game>,
        uid: Option<String>,
    ) -> Result<ExportSummary, AppError> {
        answered(ops::export_file(&self.db, path, format, game, uid)).await
    }

    // ---- Cloud backup: the person's own Google Drive, encrypted on this PC ----

    pub fn cloud_status(&self) -> CloudStatus {
        self.cloud.status(&self.settings)
    }

    /// See [`Cloud::sign_in`].
    pub async fn cloud_sign_in(&self, passphrase: String) -> Result<CloudStatus, AppError> {
        self.cloud.sign_in(&self.settings, passphrase).await
    }

    /// See [`Cloud::cancel`].
    pub fn cloud_cancel(&self) {
        self.cloud.cancel();
    }

    /// See [`Cloud::set_passphrase`].
    pub async fn cloud_set_passphrase(
        &self,
        passphrase: String,
        start_over: bool,
    ) -> Result<CloudStatus, AppError> {
        self.cloud
            .set_passphrase(&self.settings, passphrase, start_over)
            .await
    }

    /// Disconnects from Google. `delete_backups` also deletes the backup files from Drive first.
    pub async fn cloud_sign_out(&self, delete_backups: bool) -> Result<CloudStatus, AppError> {
        self.cloud.sign_out(&self.settings, delete_backups).await
    }

    pub fn cloud_set_auto_backup(&self, enabled: bool) -> Result<CloudStatus, AppError> {
        self.cloud.set_auto_backup(&self.settings, enabled)
    }

    /// Returns the newest backup of this PC when it already holds exactly what is saved.
    pub async fn cloud_backup_now(&self) -> Result<CloudBackup, AppError> {
        answered(
            self.cloud
                .backup_now(&self.db, &self.catalog, &self.settings),
        )
        .await
    }

    /// The automatic backup. See [`Cloud::backup_if_due`].
    pub async fn cloud_backup_if_due(&self) -> Result<Option<CloudBackup>, AppError> {
        answered(
            self.cloud
                .backup_if_due(&self.db, &self.catalog, &self.settings),
        )
        .await
    }

    /// Newest first.
    pub async fn cloud_list_backups(&self) -> Result<Vec<CloudBackup>, AppError> {
        self.cloud.list_backups(&self.settings).await
    }

    /// Merges a backup into the saved history. `passphrase` is only for a backup made under a
    /// different passphrase than the one saved on this PC.
    pub async fn cloud_restore(
        &self,
        id: String,
        passphrase: Option<String>,
    ) -> Result<ImportSummary, AppError> {
        answered(self.cloud.restore(
            &self.db,
            &self.catalog,
            &self.banners,
            &self.settings,
            id,
            passphrase,
        ))
        .await
    }
}

/// For the calls that read or write a whole history. A fault in the code between two waits would end the task of the call,
/// and the interface would wait for its answer for ever.
async fn answered<T>(work: impl Future<Output = Result<T, AppError>>) -> Result<T, AppError> {
    let mut work = pin!(work);
    poll_fn(|cx| {
        // After a fault it is never asked again, and what it held is given back.
        catch_unwind(AssertUnwindSafe(|| work.as_mut().poll(cx)))
            .unwrap_or_else(|_| Poll::Ready(Err(AppError::Fault(""))))
    })
    .await
}
