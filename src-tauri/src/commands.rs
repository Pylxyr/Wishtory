//! Every command of the interface, each one a call to [`App`]; the ones that need a file ask for it first. Arguments
//! arrive from JavaScript in camelCase (Tauri maps them to these `snake_case` names). The types are the ones of the
//! contract, `src/lib/backend/types.gen.ts`, which `npm run types:gen` writes from the Rust types.
//!
//! Every command is `async`: Tauri runs the others on the thread that draws the window, where a slow disk would freeze
//! it.

use crate::{backup::Changed, dialogs, window};
use std::{path::PathBuf, sync::Arc};
use tauri::{AppHandle, State, WebviewWindow, async_runtime, ipc::Channel};
use tokio::sync::OnceCell;
use wishtory_core::{
    about::{self, About},
    app::{App, Emit, RefreshEvent},
    cloud::{CloudBackup, CloudStatus},
    contract::{self, BannerList, CatalogHistoryEntry, GameCatalog, GameMeta, LogEntry},
    db::{SafetyCopy, UpgradeNotice},
    error::{ApiError, AppError, ErrorCode},
    impact::AffectedPull,
    insights::{HistoryTable, Insights, PoolPity, PoolStars, PullPlan},
    logging,
    models::{Account, Game, GameInstall, GameLocations, Pool},
    ops::releases::{ApplyResult, CatalogCheck, CatalogReview, CatalogStatus},
    place::Place,
    uigf::{ExportFormat, ImportSummary},
    update::{self, AppUpdate},
};

/// The opened app, or the reason it could not open.
pub struct Shell {
    place: Result<Place, ApiError>,
    app: OnceCell<Result<App, ApiError>>,
}

impl Shell {
    pub fn new(place: Result<Place, AppError>) -> Self {
        Self {
            place: place.map_err(Into::into),
            app: OnceCell::new(),
        }
    }

    /// Opens the saved history on the first call; the others wait for it. A large history that a new version has to
    /// convert first takes a moment, and the window is drawn meanwhile.
    pub async fn app(&self) -> Result<&App, ApiError> {
        let place = self.place.clone();
        let open = move || Ok(App::open(place?.data())?);
        self.app
            .get_or_init(async || match async_runtime::spawn_blocking(open).await {
                Ok(opened) => opened,
                Err(_) => Err(ApiError {
                    code: ErrorCode::Other,
                    message: "Wishtory could not open its data. Start it again. If that does not help, the file \
                              last-crash.txt in its data folder says what happened."
                        .into(),
                }),
            })
            .await
            .as_ref()
            .map_err(Clone::clone)
    }
}

type Reply<T> = Result<T, ApiError>;

/// The page has something to show. Shows the window, which was hidden until now, in `background` (`#rrggbb`): a web
/// view draws nothing while it is hidden, so the page itself is there only a moment after the window.
#[tauri::command]
pub async fn window_ready(app: AppHandle, background: Option<String>) -> Reply<()> {
    if let Some(color) = background.and_then(|color| color.parse().ok()) {
        window::paint(&app, color);
    }
    window::show(&app);
    Ok(())
}

/// Why Wishtory could not open its data, if it could not. The window shows it instead of a blank page.
#[tauri::command]
pub async fn startup_error(shell: State<'_, Shell>) -> Reply<Option<ApiError>> {
    Ok(shell.app().await.err())
}

// ---- Accounts ----

#[tauri::command]
pub async fn list_accounts(shell: State<'_, Shell>) -> Reply<Vec<Account>> {
    Ok(shell.app().await?.list_accounts().await?)
}

#[tauri::command]
pub async fn set_account_nickname(
    shell: State<'_, Shell>,
    game: Game,
    uid: String,
    nickname: String,
) -> Reply<()> {
    Ok(shell
        .app()
        .await?
        .set_account_nickname(game, uid, nickname)
        .await?)
}

#[tauri::command]
pub async fn delete_account(shell: State<'_, Shell>, game: Game, uid: String) -> Reply<()> {
    Ok(shell.app().await?.delete_account(game, uid).await?)
}

/// Returns how many pulls were removed.
#[tauri::command]
pub async fn clear_all_history(shell: State<'_, Shell>) -> Reply<usize> {
    Ok(shell.app().await?.clear_all_history().await?)
}

#[tauri::command]
pub async fn list_safety_copies(shell: State<'_, Shell>) -> Reply<Vec<SafetyCopy>> {
    Ok(shell.app().await?.list_safety_copies().await?)
}

#[tauri::command]
pub async fn restore_safety_copy(
    shell: State<'_, Shell>,
    changed: State<'_, Changed>,
    id: String,
) -> Reply<()> {
    shell.app().await?.restore_safety_copy(id).await?;
    changed.tell();
    Ok(())
}

/// Shows the folder of the safety copies in the file manager.
#[tauri::command]
pub async fn open_safety_folder(shell: State<'_, Shell>) -> Reply<()> {
    Ok(shell.app().await?.open_safety_folder().await?)
}

#[tauri::command]
pub async fn get_upgrade_notice(shell: State<'_, Shell>) -> Reply<Option<UpgradeNotice>> {
    Ok(shell.app().await?.upgrade_notice().await?)
}

#[tauri::command]
pub async fn dismiss_upgrade_notice(shell: State<'_, Shell>) -> Reply<()> {
    Ok(shell.app().await?.dismiss_upgrade_notice().await?)
}

// ---- What the saved pulls say ----

#[tauri::command]
pub async fn get_pity(shell: State<'_, Shell>, game: Game, uid: String) -> Reply<Vec<PoolPity>> {
    Ok(shell.app().await?.pity(game, uid).await?)
}

#[tauri::command]
pub async fn get_pool_stars(
    shell: State<'_, Shell>,
    game: Game,
    uid: String,
    pool: Pool,
    rank: u8,
) -> Reply<PoolStars> {
    Ok(shell.app().await?.pool_stars(game, uid, pool, rank).await?)
}

#[tauri::command]
pub async fn get_history(shell: State<'_, Shell>, game: Game, uid: String) -> Reply<HistoryTable> {
    Ok(shell.app().await?.history(game, uid).await?)
}

#[tauri::command]
pub async fn get_insights(shell: State<'_, Shell>, game: Game, uid: String) -> Reply<Insights> {
    Ok(shell.app().await?.insights(game, uid).await?)
}

#[tauri::command]
pub async fn plan_pulls(
    shell: State<'_, Shell>,
    game: Game,
    uid: String,
    pool: Pool,
    copies: u32,
) -> Reply<PullPlan> {
    Ok(shell
        .app()
        .await?
        .plan_pulls(game, uid, pool, copies)
        .await?)
}

// ---- Refresh ----

/// Reads the saved history link of the game and reports through `on_event`; the last event is always `finished`,
/// `failed` or `cancelled`.
#[tauri::command]
pub async fn refresh_from_game(
    shell: State<'_, Shell>,
    changed: State<'_, Changed>,
    game: Game,
    full: bool,
    on_event: Channel<RefreshEvent>,
) -> Reply<()> {
    let emit = emitter(on_event);
    match shell.app().await {
        Ok(app) => app.refresh_from_game(game, full, emit).await,
        Err(error) => emit(RefreshEvent::Failed { error }),
    }
    changed.tell();
    Ok(())
}

/// The same with a link the person pasted.
#[tauri::command]
pub async fn fetch_history(
    shell: State<'_, Shell>,
    changed: State<'_, Changed>,
    game: Game,
    url: String,
    full: bool,
    on_event: Channel<RefreshEvent>,
) -> Reply<()> {
    let emit = emitter(on_event);
    match shell.app().await {
        Ok(app) => app.fetch_history(game, &url, full, emit).await,
        Err(error) => emit(RefreshEvent::Failed { error }),
    }
    changed.tell();
    Ok(())
}

fn emitter(channel: Channel<RefreshEvent>) -> Emit {
    Arc::new(move |event| {
        let _ = channel.send(event);
    })
}

#[tauri::command]
pub async fn cancel_refresh(shell: State<'_, Shell>) -> Reply<()> {
    shell.app().await?.cancel_refresh();
    Ok(())
}

// ---- Games on this PC ----

#[tauri::command]
pub async fn discover_games(shell: State<'_, Shell>) -> Reply<Vec<GameInstall>> {
    Ok(shell.app().await?.discover_games().await?)
}

#[tauri::command]
pub async fn get_game_locations(shell: State<'_, Shell>) -> Reply<GameLocations> {
    Ok(shell.app().await?.game_locations().await?)
}

#[tauri::command]
pub async fn set_game_locations(
    shell: State<'_, Shell>,
    locations: Vec<String>,
) -> Reply<GameLocations> {
    Ok(shell.app().await?.set_game_locations(locations).await?)
}

// ---- Game catalog ----

#[tauri::command]
pub async fn get_catalog(shell: State<'_, Shell>) -> Reply<GameCatalog> {
    Ok(shell.app().await?.catalog())
}

#[tauri::command]
pub async fn get_banners(shell: State<'_, Shell>) -> Reply<BannerList> {
    Ok(shell.app().await?.banners())
}

#[tauri::command]
pub async fn get_catalog_status(shell: State<'_, Shell>) -> Reply<CatalogStatus> {
    Ok(shell.app().await?.catalog_status().await?)
}

#[tauri::command]
pub async fn check_catalog(shell: State<'_, Shell>, force: bool) -> Reply<CatalogCheck> {
    Ok(shell.app().await?.check_catalog(force).await?)
}

#[tauri::command]
pub async fn get_catalog_review(shell: State<'_, Shell>) -> Reply<Option<CatalogReview>> {
    Ok(shell.app().await?.catalog_review().await?)
}

#[tauri::command]
pub async fn get_impact_page(
    shell: State<'_, Shell>,
    game: Game,
    uid: String,
    offset: usize,
    limit: usize,
) -> Reply<Vec<AffectedPull>> {
    Ok(shell
        .app()
        .await?
        .impact_page(game, &uid, offset, limit)
        .await?)
}

#[tauri::command]
pub async fn apply_catalog(
    shell: State<'_, Shell>,
    version: u64,
    fingerprint: String,
) -> Reply<ApplyResult> {
    Ok(shell
        .app()
        .await?
        .apply_catalog(version, &fingerprint)
        .await?)
}

#[tauri::command]
pub async fn dismiss_catalog(shell: State<'_, Shell>) -> Reply<()> {
    shell.app().await?.dismiss_catalog();
    Ok(())
}

#[tauri::command]
pub async fn get_catalog_history(shell: State<'_, Shell>) -> Reply<Vec<CatalogHistoryEntry>> {
    Ok(shell.app().await?.catalog_history())
}

#[tauri::command]
pub async fn set_catalog_auto_apply(shell: State<'_, Shell>, enabled: bool) -> Reply<bool> {
    Ok(shell.app().await?.set_catalog_auto_apply(enabled)?)
}

// ---- Import and export ----

/// Asks for a file and imports it. Null when the person closed the dialog.
#[tauri::command]
pub async fn import_file(
    shell: State<'_, Shell>,
    changed: State<'_, Changed>,
    window: WebviewWindow,
) -> Reply<Option<ImportSummary>> {
    let app = shell.app().await?;
    let Some(path) = dialogs::history_to_import(&window).await else {
        return Ok(None);
    };
    let summary = app.import_file(utf8(path)?).await?;
    changed.tell();
    Ok(Some(summary))
}

/// Asks where to save the export and writes it. False when the person closed the dialog. `game` and `uid` select one
/// account, or both null for everything.
#[tauri::command]
pub async fn export_file(
    shell: State<'_, Shell>,
    window: WebviewWindow,
    format: ExportFormat,
    game: Option<Game>,
    uid: Option<String>,
) -> Reply<bool> {
    let app = shell.app().await?;
    let Some(path) = dialogs::place_for_export(&window, format).await else {
        return Ok(false);
    };
    app.export_file(utf8(path)?, format, game, uid).await?;
    Ok(true)
}

fn utf8(path: PathBuf) -> Reply<String> {
    path.into_os_string().into_string().map_err(|_| ApiError {
        code: ErrorCode::File,
        message: "Wishtory cannot use a file name with these characters. Rename the file or choose another folder."
            .into(),
    })
}

// ---- Cloud backup ----

#[tauri::command]
pub async fn cloud_status(shell: State<'_, Shell>) -> Reply<CloudStatus> {
    Ok(shell.app().await?.cloud_status())
}

#[tauri::command]
pub async fn cloud_sign_in(
    shell: State<'_, Shell>,
    changed: State<'_, Changed>,
    passphrase: String,
) -> Reply<CloudStatus> {
    let status = shell.app().await?.cloud_sign_in(passphrase).await?;
    changed.tell(); // whatever waited for the sign-in
    Ok(status)
}

/// Stops what the cloud backup is doing: a sign-in that waits for the browser, a backup, a restore.
#[tauri::command]
pub async fn cloud_cancel(shell: State<'_, Shell>) -> Reply<()> {
    shell.app().await?.cloud_cancel();
    Ok(())
}

/// The same, under the name it had when only a sign-in could be stopped.
#[tauri::command]
pub async fn cloud_cancel_sign_in(shell: State<'_, Shell>) -> Reply<()> {
    cloud_cancel(shell).await
}

/// Checks the passphrase against the newest backup and saves it. With `start_over` it begins a new set of backups
/// instead; the old ones stay.
#[tauri::command]
pub async fn cloud_set_passphrase(
    shell: State<'_, Shell>,
    changed: State<'_, Changed>,
    passphrase: String,
    start_over: bool,
) -> Reply<CloudStatus> {
    let app = shell.app().await?;
    let status = app.cloud_set_passphrase(passphrase, start_over).await?;
    changed.tell(); // a new set has no backup yet
    Ok(status)
}

/// Disconnects from Google. With `delete_backups` the person is asked first, in a dialog the page has no part in.
/// When the answer is no nothing changes: the status that is returned is the one from before, not `signed_out`.
#[tauri::command]
pub async fn cloud_sign_out(
    shell: State<'_, Shell>,
    window: WebviewWindow,
    delete_backups: bool,
) -> Reply<CloudStatus> {
    let app = shell.app().await?;
    let mut delete = false;
    if delete_backups {
        let backups = app.cloud_list_backups().await?;
        delete = !backups.is_empty();
        let account = app.cloud_status().account;
        if delete && !dialogs::may_delete_backups(&window, account.as_deref(), &backups).await {
            return Ok(app.cloud_status());
        }
    }
    Ok(app.cloud_sign_out(delete).await?)
}

#[tauri::command]
pub async fn cloud_set_auto_backup(
    shell: State<'_, Shell>,
    changed: State<'_, Changed>,
    enabled: bool,
) -> Reply<CloudStatus> {
    let status = shell.app().await?.cloud_set_auto_backup(enabled)?;
    changed.tell();
    Ok(status)
}

#[tauri::command]
pub async fn cloud_backup_now(shell: State<'_, Shell>) -> Reply<CloudBackup> {
    Ok(shell.app().await?.cloud_backup_now().await?)
}

#[tauri::command]
pub async fn cloud_backup_if_due(shell: State<'_, Shell>) -> Reply<Option<CloudBackup>> {
    Ok(shell.app().await?.cloud_backup_if_due().await?)
}

#[tauri::command]
pub async fn cloud_list_backups(shell: State<'_, Shell>) -> Reply<Vec<CloudBackup>> {
    Ok(shell.app().await?.cloud_list_backups().await?)
}

#[tauri::command]
pub async fn cloud_restore(
    shell: State<'_, Shell>,
    changed: State<'_, Changed>,
    id: String,
    passphrase: Option<String>,
) -> Reply<ImportSummary> {
    let summary = shell.app().await?.cloud_restore(id, passphrase).await?;
    changed.tell();
    Ok(summary)
}

// ---- Calls that need no open database ----

#[tauri::command(async)]
pub fn game_meta() -> Vec<GameMeta> {
    contract::game_meta()
}

#[tauri::command(async)]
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

#[tauri::command(async)]
pub fn set_logging_enabled(enabled: bool) {
    logging::set_logging_enabled(enabled);
}

#[tauri::command(async)]
pub fn get_logs() -> Vec<LogEntry> {
    logging::get_logs().into_iter().map(Into::into).collect()
}

#[tauri::command(async)]
pub fn clear_logs() {
    logging::clear_logs();
}

#[cfg(test)]
mod tests {
    #[test]
    fn no_command_runs_on_the_thread_that_draws_the_window() {
        let source = include_str!("commands.rs");
        let commands: Vec<&str> = source.split("\n#[tauri::command").skip(1).collect();
        assert!(commands.len() > 40, "{}", commands.len());
        for command in commands {
            let (attribute, rest) = command.split_once('\n').unwrap();
            let signature = rest.lines().find(|l| l.starts_with("pub ")).unwrap();
            assert!(
                attribute == "(async)]" || signature.starts_with("pub async fn "),
                "{signature}"
            );
        }
    }
}
