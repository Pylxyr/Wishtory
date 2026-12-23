//! Tauri commands: each one forwards to `wishtory-api`, and the ones that need a file ask for it first. Arguments
//! arrive from JavaScript in camelCase (Tauri maps them to these `snake_case` names).
//!
//! Every command is `async`: Tauri runs the others on the thread that draws the window, where a slow disk or a locked
//! password store would freeze it.

use crate::{backup::Changed, dialogs};
use std::{path::PathBuf, sync::Arc};
use tauri::{State, WebviewWindow, async_runtime, ipc::Channel};
use tokio::sync::OnceCell;
use wishtory_api::api::{
    core_api::{self, Emit, RefreshEvent, WishtoryCore},
    error::{ApiError, ErrorCode},
    types::{
        AboutInfo, Account, AffectedPull, AppUpdate, ApplyResult, BannerList, BannerPity,
        BannerStars, CatalogCheck, CatalogHistoryEntry, CatalogReview, CatalogStatus, CloudBackup,
        CloudStatus, GameCatalog, GameId, GameInstall, GameLocations, GameMeta, HistoryPull,
        ImportSummary, LogEntry,
    },
};
use wishtory_core::uigf::ExportFormat;

/// The opened core, or the reason it could not open.
#[derive(Default)]
pub struct Shell(OnceCell<Result<WishtoryCore, ApiError>>);

impl Shell {
    /// Opens the saved history on the first call; the others wait for it. A large history that a new version has to
    /// convert first can take a while, and the window is drawn meanwhile.
    pub async fn core(&self) -> Result<&WishtoryCore, ApiError> {
        let open = || async_runtime::block_on(WishtoryCore::open(None));
        self.0
            .get_or_init(async || {
                async_runtime::spawn_blocking(open).await.unwrap_or_else(|_| {
                    Err(ApiError {
                        code: ErrorCode::Other,
                        message: "Wishtory could not open its data. Start it again; if that does not help, the file \
                                  last-crash.txt in its data folder says what happened."
                            .into(),
                    })
                })
            })
            .await
            .as_ref()
            .map_err(Clone::clone)
    }
}

/// Why Wishtory could not open its data, if it could not. The window shows it instead of a blank page.
#[tauri::command]
pub async fn startup_error(shell: State<'_, Shell>) -> Result<Option<ApiError>, ApiError> {
    Ok(shell.core().await.err())
}

/// The event for a refresh that could not even start.
fn failed(e: ApiError) -> RefreshEvent {
    core_api::failed_event(e)
}

#[tauri::command]
pub async fn discover_games(shell: State<'_, Shell>) -> Result<Vec<GameInstall>, ApiError> {
    shell.core().await?.discover_games().await
}

#[tauri::command]
pub async fn get_game_locations(shell: State<'_, Shell>) -> Result<GameLocations, ApiError> {
    shell.core().await?.get_game_locations().await
}

#[tauri::command]
pub async fn set_game_locations(
    shell: State<'_, Shell>,
    locations: Vec<String>,
) -> Result<GameLocations, ApiError> {
    shell.core().await?.set_game_locations(locations).await
}

#[tauri::command]
pub async fn list_accounts(shell: State<'_, Shell>) -> Result<Vec<Account>, ApiError> {
    shell.core().await?.list_accounts().await
}

#[tauri::command]
pub async fn set_account_nickname(
    shell: State<'_, Shell>,
    game: GameId,
    uid: String,
    nickname: String,
) -> Result<(), ApiError> {
    shell
        .core()
        .await?
        .set_account_nickname(game, uid, nickname)
        .await
}

#[tauri::command]
pub async fn delete_account(
    shell: State<'_, Shell>,
    game: GameId,
    uid: String,
) -> Result<(), ApiError> {
    shell.core().await?.delete_account(game, uid).await
}

#[tauri::command]
pub async fn clear_all_history(shell: State<'_, Shell>) -> Result<i64, ApiError> {
    shell.core().await?.clear_all_history().await
}

#[tauri::command]
pub async fn get_history(
    shell: State<'_, Shell>,
    game: GameId,
    uid: String,
    banner: Option<String>,
    min_rank: Option<u8>,
) -> Result<Vec<HistoryPull>, ApiError> {
    shell
        .core()
        .await?
        .get_history(game, uid, banner, min_rank)
        .await
}

#[tauri::command]
pub async fn get_pity(
    shell: State<'_, Shell>,
    game: GameId,
    uid: String,
) -> Result<Vec<BannerPity>, ApiError> {
    shell.core().await?.get_pity(game, uid).await
}

#[tauri::command]
pub async fn get_banner_pulls(
    shell: State<'_, Shell>,
    game: GameId,
    uid: String,
    banner: String,
    rank: u8,
) -> Result<BannerStars, ApiError> {
    shell
        .core()
        .await?
        .get_banner_pulls(game, uid, banner, rank)
        .await
}

#[tauri::command]
pub async fn get_catalog(shell: State<'_, Shell>) -> Result<GameCatalog, ApiError> {
    shell.core().await?.get_catalog().await
}

#[tauri::command]
pub async fn get_banners(shell: State<'_, Shell>) -> Result<BannerList, ApiError> {
    shell.core().await?.get_banners().await
}

#[tauri::command]
pub async fn get_catalog_status(shell: State<'_, Shell>) -> Result<CatalogStatus, ApiError> {
    shell.core().await?.get_catalog_status().await
}

#[tauri::command]
pub async fn check_catalog(shell: State<'_, Shell>, force: bool) -> Result<CatalogCheck, ApiError> {
    shell.core().await?.check_catalog(force).await
}

#[tauri::command]
pub async fn get_catalog_review(
    shell: State<'_, Shell>,
) -> Result<Option<CatalogReview>, ApiError> {
    shell.core().await?.get_catalog_review().await
}

#[tauri::command]
pub async fn get_impact_page(
    shell: State<'_, Shell>,
    game: GameId,
    uid: String,
    offset: i64,
    limit: i64,
) -> Result<Vec<AffectedPull>, ApiError> {
    shell
        .core()
        .await?
        .get_impact_page(game, uid, offset, limit)
        .await
}

#[tauri::command]
pub async fn apply_catalog(
    shell: State<'_, Shell>,
    version: i64,
    fingerprint: String,
) -> Result<ApplyResult, ApiError> {
    shell
        .core()
        .await?
        .apply_catalog(version, fingerprint)
        .await
}

#[tauri::command]
pub async fn dismiss_catalog(shell: State<'_, Shell>) -> Result<(), ApiError> {
    shell.core().await?.dismiss_catalog().await
}

#[tauri::command]
pub async fn get_catalog_history(
    shell: State<'_, Shell>,
) -> Result<Vec<CatalogHistoryEntry>, ApiError> {
    shell.core().await?.get_catalog_history().await
}

#[tauri::command]
pub async fn set_catalog_auto_apply(
    shell: State<'_, Shell>,
    enabled: bool,
) -> Result<bool, ApiError> {
    shell.core().await?.set_catalog_auto_apply(enabled)
}

#[tauri::command]
pub async fn cloud_sign_in(
    shell: State<'_, Shell>,
    passphrase: String,
) -> Result<CloudStatus, ApiError> {
    shell.core().await?.cloud_sign_in(passphrase).await
}

#[tauri::command]
pub async fn cloud_set_passphrase(
    shell: State<'_, Shell>,
    changed: State<'_, Changed>,
    passphrase: String,
    start_over: bool,
) -> Result<CloudStatus, ApiError> {
    let core = shell.core().await?;
    let status = core.cloud_set_passphrase(passphrase, start_over).await?;
    changed.tell(); // a new set has no backup yet
    Ok(status)
}

#[tauri::command]
pub async fn cloud_sign_out(
    shell: State<'_, Shell>,
    delete_backups: bool,
) -> Result<CloudStatus, ApiError> {
    shell.core().await?.cloud_sign_out(delete_backups).await
}

#[tauri::command]
pub async fn cloud_set_auto_backup(
    shell: State<'_, Shell>,
    changed: State<'_, Changed>,
    enabled: bool,
) -> Result<CloudStatus, ApiError> {
    let status = shell.core().await?.cloud_set_auto_backup(enabled)?;
    changed.tell();
    Ok(status)
}

#[tauri::command]
pub async fn cloud_backup_now(shell: State<'_, Shell>) -> Result<CloudBackup, ApiError> {
    shell.core().await?.cloud_backup_now().await
}

#[tauri::command]
pub async fn cloud_backup_if_due(shell: State<'_, Shell>) -> Result<Option<CloudBackup>, ApiError> {
    shell.core().await?.cloud_backup_if_due().await
}

#[tauri::command]
pub async fn cloud_list_backups(shell: State<'_, Shell>) -> Result<Vec<CloudBackup>, ApiError> {
    shell.core().await?.cloud_list_backups().await
}

#[tauri::command]
pub async fn cloud_restore(
    shell: State<'_, Shell>,
    id: String,
    passphrase: Option<String>,
) -> Result<ImportSummary, ApiError> {
    shell.core().await?.cloud_restore(id, passphrase).await
}

/// Asks for a file and imports it. Null when the person closed the dialog.
#[tauri::command]
pub async fn import_file(
    shell: State<'_, Shell>,
    changed: State<'_, Changed>,
    window: WebviewWindow,
) -> Result<Option<ImportSummary>, ApiError> {
    let core = shell.core().await?;
    let Some(path) = dialogs::history_to_import(&window).await else {
        return Ok(None);
    };
    let summary = core.import_file(utf8(path)?).await?;
    changed.tell();
    Ok(Some(summary))
}

/// Asks where to save the export and writes it. False when the person closed the dialog. `game` and `uid` select one
/// account, or both null for everything.
#[tauri::command]
pub async fn export_file(
    shell: State<'_, Shell>,
    window: WebviewWindow,
    format: String,
    game: Option<GameId>,
    uid: Option<String>,
) -> Result<bool, ApiError> {
    let core = shell.core().await?;
    let kind = ExportFormat::from_name(&format)?;
    let Some(path) = dialogs::place_for_export(&window, kind).await else {
        return Ok(false);
    };
    core.export_file(utf8(path)?, format, game, uid).await?;
    Ok(true)
}

fn utf8(path: PathBuf) -> Result<String, ApiError> {
    path.into_os_string().into_string().map_err(|_| ApiError {
        code: ErrorCode::File,
        message: "Wishtory cannot use a file name with these characters. Rename the file or choose another folder."
            .into(),
    })
}

#[tauri::command]
pub async fn cloud_status(shell: State<'_, Shell>) -> Result<CloudStatus, ApiError> {
    Ok(shell.core().await?.cloud_status())
}

#[tauri::command]
pub async fn cloud_cancel_sign_in(shell: State<'_, Shell>) -> Result<(), ApiError> {
    shell.core().await?.cloud_cancel_sign_in();
    Ok(())
}

/// Reads the saved history and reports progress through `on_event`; the last event is always
/// `finished` or `failed`.
#[tauri::command]
pub async fn refresh_from_game(
    shell: State<'_, Shell>,
    changed: State<'_, Changed>,
    game: GameId,
    full: bool,
    on_event: Channel<RefreshEvent>,
) -> Result<(), ApiError> {
    let emit = emitter(on_event);
    match shell.core().await {
        Ok(core) => core.refresh_from_game(game, full, emit).await,
        Err(e) => emit(failed(e)),
    }
    changed.tell();
    Ok(())
}

/// The same with a link the person pasted.
#[tauri::command]
pub async fn fetch_history(
    shell: State<'_, Shell>,
    changed: State<'_, Changed>,
    game: GameId,
    url: String,
    full: bool,
    on_event: Channel<RefreshEvent>,
) -> Result<(), ApiError> {
    let emit = emitter(on_event);
    match shell.core().await {
        Ok(core) => core.fetch_history(game, url, full, emit).await,
        Err(e) => emit(failed(e)),
    }
    changed.tell();
    Ok(())
}

fn emitter(channel: Channel<RefreshEvent>) -> Emit {
    Arc::new(move |event| {
        let _ = channel.send(event);
    })
}

// ---- Calls that need no open database ----

#[tauri::command(async)]
pub fn game_meta() -> Vec<GameMeta> {
    core_api::game_meta()
}

#[tauri::command(async)]
pub fn get_about() -> AboutInfo {
    core_api::get_about()
}

#[tauri::command(async)]
pub fn open_external(url: String) -> Result<(), ApiError> {
    core_api::open_external(url)
}

#[tauri::command]
pub async fn check_app_update() -> Result<AppUpdate, ApiError> {
    core_api::check_app_update().await
}

#[tauri::command(async)]
pub fn set_logging_enabled(enabled: bool) {
    core_api::set_logging_enabled(enabled);
}

#[tauri::command(async)]
pub fn get_logs() -> Vec<LogEntry> {
    core_api::get_logs()
}

#[tauri::command(async)]
pub fn clear_logs() {
    core_api::clear_logs();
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
