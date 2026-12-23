//! The two file dialogs. The page never names a file on this PC: it asks for one, and what the person picks here is
//! all that is read or written.

use std::path::PathBuf;
use tauri::WebviewWindow;
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder, FilePath};
use tokio::sync::oneshot;
use wishtory_core::uigf::ExportFormat;

/// `None` when the person closed the dialog.
pub async fn history_to_import(window: &WebviewWindow) -> Option<PathBuf> {
    ask(window, "Choose a wish history file", |dialog, answer| {
        dialog.pick_file(answer);
    })
    .await
}

/// Where the export goes. The dialog has asked before an existing file is replaced.
pub async fn place_for_export(window: &WebviewWindow, format: ExportFormat) -> Option<PathBuf> {
    let name = suggested_name(format);
    ask(window, "Save your wish history", |dialog, answer| {
        dialog.set_file_name(name).save_file(answer);
    })
    .await
    .map(with_ending)
}

async fn ask(
    window: &WebviewWindow,
    title: &str,
    open: impl FnOnce(FileDialogBuilder<tauri::Wry>, Box<dyn FnOnce(Option<FilePath>) + Send>),
) -> Option<PathBuf> {
    let (answer, answered) = oneshot::channel();
    let dialog = window
        .dialog()
        .file()
        .set_parent(window)
        .set_title(title)
        // Every format Wishtory reads and writes is JSON.
        .add_filter("Wish history (JSON)", &["json"]);
    open(
        dialog,
        Box::new(move |file| {
            let _ = answer.send(file);
        }),
    );
    answered.await.ok()??.into_path().ok()
}

fn suggested_name(format: ExportFormat) -> &'static str {
    match format {
        ExportFormat::Uigf4 => "uigf-v4.2.json",
        ExportFormat::Uigf3 => "uigf-v3.0.json",
        ExportFormat::Srgf1 => "srgf-v1.0.json",
        ExportFormat::Paimon => "paimon-moe-wishes.json",
    }
}

/// Not every dialog adds the ending to a name typed without one. It is only added where that does not replace a file
/// nobody was asked about.
fn with_ending(path: PathBuf) -> PathBuf {
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("json"))
    {
        return path;
    }
    let mut named = path.clone().into_os_string();
    named.push(".json");
    let named = PathBuf::from(named);
    if named.exists() { path } else { named }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ending_is_added_but_never_onto_an_existing_file() {
        let dir = std::env::temp_dir().join(format!("wishtory-ending-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (typed, saved) in [
            ("a.json", "a.json"),
            ("a.JSON", "a.JSON"),
            ("a", "a.json"),
            ("wishes v4.2", "wishes v4.2.json"),
        ] {
            assert_eq!(with_ending(dir.join(typed)), dir.join(saved));
        }
        std::fs::write(dir.join("taken.json"), "{}").unwrap();
        assert_eq!(with_ending(dir.join("taken")), dir.join("taken"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
