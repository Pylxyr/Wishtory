// Wishtory: SAFETY MODEL
// -----------------------------------------------------------------------------
// The rules live in `wishtory-core` (see the header of its lib.rs) and are the same for every UI:
// game files are only read, never written; nothing attaches to the game; no account or wish data is
// ever sent anywhere except, encrypted, to the person's own Google Drive when they switch backup on.
// This shell forwards calls from the window to `wishtory_core::app`, opens file dialogs, hands the window its
// pictures (art.rs) and wakes the automatic backup (backup.rs). The page itself reaches no remote server.
// -----------------------------------------------------------------------------
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod art;
mod backup;
mod commands;
mod dialogs;
mod window;

use tauri::{Manager, async_runtime};
use wishtory_core::{
    app::default_data_dir,
    art::{self as pictures, ArtCache},
    logging,
};

/// `WebKitGTK`'s DMABUF renderer can leave the window blank on NVIDIA's proprietary driver (common on
/// Wayland). Turn it off there, unless the person already chose a value themselves.
#[cfg(target_os = "linux")]
fn tune_webkit() {
    let nvidia = std::path::Path::new("/proc/driver/nvidia").exists();
    if nvidia && std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        // SAFETY: called first thing in `main`, before any thread exists.
        unsafe { std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1") };
    }
}

fn main() {
    #[cfg(target_os = "linux")]
    tune_webkit();
    if let Ok(dir) = default_data_dir() {
        logging::record_crashes(&dir);
    }
    tauri::Builder::default()
        // First, so that a second start ends before it opens anything.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            window::bring_to_front(app);
        }))
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(window::remembered())
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .register_asynchronous_uri_scheme_protocol(
            "art",
            art::scheme(ArtCache::open(&pictures::default_dir())),
        )
        .manage(commands::Shell::default())
        .manage(backup::Changed::default())
        .setup(|app| {
            let app = app.handle().clone();
            async_runtime::spawn(backup::keep_backed_up(app.clone()));
            async_runtime::spawn({
                let app = app.clone();
                async move {
                    // Opened while the window is still being made. Whoever asks next is told if it failed.
                    let _ = app.state::<commands::Shell>().app().await;
                }
            });
            async_runtime::spawn(async move {
                tokio::time::sleep(window::SHOWN_AT_LATEST).await;
                window::show(&app);
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::window_ready,
            commands::startup_error,
            commands::list_accounts,
            commands::set_account_nickname,
            commands::delete_account,
            commands::clear_all_history,
            commands::list_safety_copies,
            commands::restore_safety_copy,
            commands::open_safety_folder,
            commands::get_upgrade_notice,
            commands::dismiss_upgrade_notice,
            commands::get_pity,
            commands::get_pool_stars,
            commands::get_history,
            commands::get_insights,
            commands::plan_pulls,
            commands::refresh_from_game,
            commands::fetch_history,
            commands::cancel_refresh,
            commands::discover_games,
            commands::get_game_locations,
            commands::set_game_locations,
            commands::get_catalog,
            commands::get_banners,
            commands::get_catalog_status,
            commands::check_catalog,
            commands::get_catalog_review,
            commands::get_impact_page,
            commands::apply_catalog,
            commands::dismiss_catalog,
            commands::get_catalog_history,
            commands::set_catalog_auto_apply,
            commands::import_file,
            commands::export_file,
            commands::cloud_status,
            commands::cloud_sign_in,
            commands::cloud_set_passphrase,
            commands::cloud_cancel,
            commands::cloud_cancel_sign_in,
            commands::cloud_sign_out,
            commands::cloud_set_auto_backup,
            commands::cloud_backup_now,
            commands::cloud_backup_if_due,
            commands::cloud_list_backups,
            commands::cloud_restore,
            commands::game_meta,
            commands::get_about,
            commands::open_external,
            commands::check_app_update,
            commands::set_logging_enabled,
            commands::get_logs,
            commands::clear_logs,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Wishtory");
}
