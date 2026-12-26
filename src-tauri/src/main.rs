// Wishtory: SAFETY MODEL
// -----------------------------------------------------------------------------
// The rules live in `wishtory-core` (see the header of its lib.rs) and are the same for every UI:
// game files are only read, never written; nothing attaches to the game; no account or wish data is
// ever sent anywhere except, encrypted, to the person's own Google Drive when they switch backup on.
// This shell only forwards calls from the window to `wishtory_core::app` and opens file dialogs.
// -----------------------------------------------------------------------------
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;

use tauri::Manager;
use wishtory_core::app::{App, default_data_dir};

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
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // Opening can fail (for example a second copy is running). The window still starts and
            // shows that message, instead of the app vanishing.
            let opened = default_data_dir().and_then(|dir| App::open(&dir));
            app.manage(commands::Shell::new(opened));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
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
            commands::answer_gap,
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
            commands::get_last_import,
            commands::undo_import,
            commands::export_file,
            commands::cloud_status,
            commands::cloud_sign_in,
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
        .build(tauri::generate_context!())
        .expect("error while running Wishtory")
        .run(|app, event| {
            // The process ends without closing anything after this.
            if matches!(event, tauri::RunEvent::Exit) {
                app.state::<commands::Shell>().close();
            }
        });
}
