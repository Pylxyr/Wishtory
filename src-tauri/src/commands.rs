//! Every command of the interface, each one a call to [`App`] and nothing more. Arguments arrive from JavaScript in
//! camelCase (Tauri maps them to these `snake_case` names). The types are the ones of the contract,
//! `src/lib/backend/types.gen.ts`, which `npm run types:gen` writes from the Rust types.

use std::sync::Arc;
use tauri::{State, ipc::Channel};
use wishtory_core::{
    about::{self, About},
    app::{App, Emit, RefreshEvent},
    contract::{
        self, BannerList, CatalogHistoryEntry, CloudBackup, CloudStatus, GameCatalog, GameMeta,
        LogEntry,
    },
    db::{LastImport, Missing, SafetyCopy, UpgradeNotice},
    error::{ApiError, AppError},
    impact::AffectedPull,
    insights::{HistoryTable, Insights, PoolPity, PoolStars, PullPlan},
    logging,
    models::{Account, Game, GameInstall, GameLocations, Pool},
    ops::releases::{ApplyResult, CatalogCheck, CatalogReview, CatalogStatus},
    uigf::{ExportFormat, ExportSummary, ImportSummary},
    update::{self, AppUpdate},
};

/// The opened app, or the reason it could not open.
pub struct Shell(Result<App, ApiError>);

impl Shell {
    pub fn new(opened: Result<App, AppError>) -> Self {
        Self(opened.map_err(Into::into))
    }

    fn app(&self) -> Result<&App, ApiError> {
        self.0.as_ref().map_err(Clone::clone)
    }

    /// For the end of the app.
    pub fn close(&self) {
        if let Ok(app) = &self.0 {
            app.close();
        }
    }
}

type Reply<T> = Result<T, ApiError>;

/// Why Wishtory could not open its data, if it could not. The window shows it instead of a blank page.
#[tauri::command]
pub async fn startup_error(shell: State<'_, Shell>) -> Reply<Option<ApiError>> {
    Ok(shell.app().err())
}

// ---- Accounts ----

#[tauri::command]
pub async fn list_accounts(shell: State<'_, Shell>) -> Reply<Vec<Account>> {
    Ok(shell.app()?.list_accounts().await?)
}

#[tauri::command]
pub async fn set_account_nickname(
    shell: State<'_, Shell>,
    game: Game,
    uid: String,
    nickname: String,
) -> Reply<()> {
    Ok(shell
        .app()?
        .set_account_nickname(game, uid, nickname)
        .await?)
}

#[tauri::command]
pub async fn delete_account(shell: State<'_, Shell>, game: Game, uid: String) -> Reply<()> {
    Ok(shell.app()?.delete_account(game, uid).await?)
}

/// Returns how many pulls were removed.
#[tauri::command]
pub async fn clear_all_history(shell: State<'_, Shell>) -> Reply<usize> {
    Ok(shell.app()?.clear_all_history().await?)
}

#[tauri::command]
pub async fn list_safety_copies(shell: State<'_, Shell>) -> Reply<Vec<SafetyCopy>> {
    Ok(shell.app()?.list_safety_copies().await?)
}

#[tauri::command]
pub async fn restore_safety_copy(shell: State<'_, Shell>, id: String) -> Reply<()> {
    Ok(shell.app()?.restore_safety_copy(id).await?)
}

/// Shows the folder of the safety copies in the file manager.
#[tauri::command]
pub async fn open_safety_folder(shell: State<'_, Shell>) -> Reply<()> {
    Ok(shell.app()?.open_safety_folder().await?)
}

#[tauri::command]
pub async fn get_upgrade_notice(shell: State<'_, Shell>) -> Reply<Option<UpgradeNotice>> {
    Ok(shell.app()?.upgrade_notice().await?)
}

#[tauri::command]
pub async fn dismiss_upgrade_notice(shell: State<'_, Shell>) -> Reply<()> {
    Ok(shell.app()?.dismiss_upgrade_notice().await?)
}

// ---- What the saved pulls say ----

#[tauri::command]
pub async fn get_pity(shell: State<'_, Shell>, game: Game, uid: String) -> Reply<Vec<PoolPity>> {
    Ok(shell.app()?.pity(game, uid).await?)
}

/// `from` and `to` are those of the gap. `missing` null takes the answer back.
#[tauri::command]
pub async fn answer_gap(
    shell: State<'_, Shell>,
    game: Game,
    uid: String,
    from: Option<String>,
    to: String,
    missing: Option<Missing>,
) -> Reply<()> {
    let gap = (from, to);
    Ok(shell.app()?.answer_gap(game, uid, gap, missing).await?)
}

#[tauri::command]
pub async fn get_pool_stars(
    shell: State<'_, Shell>,
    game: Game,
    uid: String,
    pool: Pool,
    rank: u8,
) -> Reply<PoolStars> {
    Ok(shell.app()?.pool_stars(game, uid, pool, rank).await?)
}

#[tauri::command]
pub async fn get_history(shell: State<'_, Shell>, game: Game, uid: String) -> Reply<HistoryTable> {
    Ok(shell.app()?.history(game, uid).await?)
}

#[tauri::command]
pub async fn get_insights(shell: State<'_, Shell>, game: Game, uid: String) -> Reply<Insights> {
    Ok(shell.app()?.insights(game, uid).await?)
}

#[tauri::command]
pub async fn plan_pulls(
    shell: State<'_, Shell>,
    game: Game,
    uid: String,
    pool: Pool,
    copies: u32,
) -> Reply<PullPlan> {
    Ok(shell.app()?.plan_pulls(game, uid, pool, copies).await?)
}

// ---- Refresh ----

/// Reads the saved history link of the game and reports through `on_event`; the last event is always `finished`,
/// `failed` or `cancelled`.
#[tauri::command]
pub async fn refresh_from_game(
    shell: State<'_, Shell>,
    game: Game,
    full: bool,
    on_event: Channel<RefreshEvent>,
) -> Reply<()> {
    let emit = emitter(on_event);
    match shell.app() {
        Ok(app) => app.refresh_from_game(game, full, emit).await,
        Err(error) => emit(RefreshEvent::Failed { error }),
    }
    Ok(())
}

/// The same with a link the person pasted.
#[tauri::command]
pub async fn fetch_history(
    shell: State<'_, Shell>,
    game: Game,
    url: String,
    full: bool,
    on_event: Channel<RefreshEvent>,
) -> Reply<()> {
    let emit = emitter(on_event);
    match shell.app() {
        Ok(app) => app.fetch_history(game, &url, full, emit).await,
        Err(error) => emit(RefreshEvent::Failed { error }),
    }
    Ok(())
}

fn emitter(channel: Channel<RefreshEvent>) -> Emit {
    Arc::new(move |event| {
        let _ = channel.send(event);
    })
}

#[tauri::command]
pub async fn cancel_refresh(shell: State<'_, Shell>) -> Reply<()> {
    shell.app()?.cancel_refresh();
    Ok(())
}

// ---- Games on this PC ----

#[tauri::command]
pub async fn discover_games(shell: State<'_, Shell>) -> Reply<Vec<GameInstall>> {
    Ok(shell.app()?.discover_games().await?)
}

#[tauri::command]
pub async fn get_game_locations(shell: State<'_, Shell>) -> Reply<GameLocations> {
    Ok(shell.app()?.game_locations().await?)
}

#[tauri::command]
pub async fn set_game_locations(
    shell: State<'_, Shell>,
    locations: Vec<String>,
) -> Reply<GameLocations> {
    Ok(shell.app()?.set_game_locations(locations).await?)
}

// ---- Game catalog ----

#[tauri::command]
pub async fn get_catalog(shell: State<'_, Shell>) -> Reply<GameCatalog> {
    Ok(shell.app()?.catalog())
}

#[tauri::command]
pub async fn get_banners(shell: State<'_, Shell>, game: Game, timezone: i32) -> Reply<BannerList> {
    Ok(shell.app()?.banners(game, timezone))
}

#[tauri::command]
pub async fn get_catalog_status(shell: State<'_, Shell>) -> Reply<CatalogStatus> {
    Ok(shell.app()?.catalog_status().await?)
}

#[tauri::command]
pub async fn check_catalog(shell: State<'_, Shell>, force: bool) -> Reply<CatalogCheck> {
    Ok(shell.app()?.check_catalog(force).await?)
}

#[tauri::command]
pub async fn get_catalog_review(shell: State<'_, Shell>) -> Reply<Option<CatalogReview>> {
    Ok(shell.app()?.catalog_review().await?)
}

#[tauri::command]
pub async fn get_impact_page(
    shell: State<'_, Shell>,
    game: Game,
    uid: String,
    offset: usize,
    limit: usize,
) -> Reply<Vec<AffectedPull>> {
    Ok(shell.app()?.impact_page(game, &uid, offset, limit).await?)
}

#[tauri::command]
pub async fn apply_catalog(
    shell: State<'_, Shell>,
    version: u64,
    fingerprint: String,
) -> Reply<ApplyResult> {
    Ok(shell.app()?.apply_catalog(version, &fingerprint).await?)
}

#[tauri::command]
pub async fn dismiss_catalog(shell: State<'_, Shell>) -> Reply<()> {
    shell.app()?.dismiss_catalog();
    Ok(())
}

#[tauri::command]
pub async fn get_catalog_history(shell: State<'_, Shell>) -> Reply<Vec<CatalogHistoryEntry>> {
    Ok(shell.app()?.catalog_history())
}

#[tauri::command]
pub async fn set_catalog_auto_apply(shell: State<'_, Shell>, enabled: bool) -> Reply<bool> {
    Ok(shell.app()?.set_catalog_auto_apply(enabled)?)
}

// ---- Import and export ----

#[tauri::command]
pub async fn import_file(shell: State<'_, Shell>, path: String) -> Reply<ImportSummary> {
    Ok(shell.app()?.import_file(path).await?)
}

/// The last import, while it can still be undone.
#[tauri::command]
pub async fn get_last_import(shell: State<'_, Shell>) -> Reply<Option<LastImport>> {
    Ok(shell.app()?.last_import().await?)
}

/// `id` is the safety copy that the import named.
#[tauri::command]
pub async fn undo_import(shell: State<'_, Shell>, id: String) -> Reply<()> {
    Ok(shell.app()?.undo_import(id).await?)
}

/// `game` and `uid` select one account, or both null for everything.
#[tauri::command]
pub async fn export_file(
    shell: State<'_, Shell>,
    path: String,
    format: ExportFormat,
    game: Option<Game>,
    uid: Option<String>,
) -> Reply<ExportSummary> {
    Ok(shell.app()?.export_file(path, format, game, uid).await?)
}

// ---- Cloud backup ----

#[tauri::command]
pub async fn cloud_status(shell: State<'_, Shell>) -> Reply<CloudStatus> {
    Ok(shell.app()?.cloud_status())
}

#[tauri::command]
pub async fn cloud_sign_in(shell: State<'_, Shell>, passphrase: String) -> Reply<CloudStatus> {
    Ok(shell.app()?.cloud_sign_in(passphrase).await?)
}

#[tauri::command]
pub async fn cloud_cancel_sign_in(shell: State<'_, Shell>) -> Reply<()> {
    shell.app()?.cloud_cancel_sign_in();
    Ok(())
}

#[tauri::command]
pub async fn cloud_sign_out(shell: State<'_, Shell>, delete_backups: bool) -> Reply<CloudStatus> {
    Ok(shell.app()?.cloud_sign_out(delete_backups).await?)
}

#[tauri::command]
pub async fn cloud_set_auto_backup(shell: State<'_, Shell>, enabled: bool) -> Reply<CloudStatus> {
    Ok(shell.app()?.cloud_set_auto_backup(enabled)?)
}

#[tauri::command]
pub async fn cloud_backup_now(shell: State<'_, Shell>) -> Reply<CloudBackup> {
    Ok(shell.app()?.cloud_backup_now().await?)
}

#[tauri::command]
pub async fn cloud_backup_if_due(shell: State<'_, Shell>) -> Reply<Option<CloudBackup>> {
    Ok(shell.app()?.cloud_backup_if_due().await?)
}

#[tauri::command]
pub async fn cloud_list_backups(shell: State<'_, Shell>) -> Reply<Vec<CloudBackup>> {
    Ok(shell.app()?.cloud_list_backups().await?)
}

#[tauri::command]
pub async fn cloud_restore(
    shell: State<'_, Shell>,
    id: String,
    passphrase: Option<String>,
) -> Reply<ImportSummary> {
    Ok(shell.app()?.cloud_restore(id, passphrase).await?)
}

// ---- Calls that need no open database ----

#[tauri::command]
pub fn game_meta() -> Vec<GameMeta> {
    contract::game_meta()
}

#[tauri::command]
pub fn get_about() -> About {
    about::get_about()
}

/// Opens one of the links Wishtory shows. Anything outside the fixed list is refused.
#[tauri::command(async)]
pub fn open_external(url: &str) -> Reply<()> {
    Ok(about::open_external(url)?)
}

#[tauri::command]
pub async fn check_app_update() -> Reply<AppUpdate> {
    Ok(update::check_app_update().await?)
}

#[tauri::command]
pub fn set_logging_enabled(enabled: bool) {
    logging::set_logging_enabled(enabled);
}

#[tauri::command(async)]
pub fn get_logs() -> Vec<LogEntry> {
    logging::get_logs().into_iter().map(Into::into).collect()
}

#[tauri::command]
pub fn clear_logs() {
    logging::clear_logs();
}
