//! What the person is asked outside the page. The page never names a file on this PC: it asks for one, and what the
//! person picks here is all that is read or written. Nor can it delete what cannot be brought back.

use std::path::PathBuf;
use tauri::WebviewWindow;
use tauri_plugin_dialog::{
    DialogExt, FileDialogBuilder, FilePath, MessageDialogButtons, MessageDialogKind,
};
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

/// Whether all `count` backups in Google Drive may be deleted. Closing the dialog means no.
pub async fn may_delete_backups(window: &WebviewWindow, count: usize) -> bool {
    let (answer, answered) = oneshot::channel();
    let (message, delete) = deleting(count);
    window
        .dialog()
        .message(message)
        .title("Delete cloud backups")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(
            delete,
            "Cancel".into(),
        ))
        .parent(window)
        .show(move |yes| {
            let _ = answer.send(yes);
        });
    answered.await.unwrap_or_default()
}

/// The question, and the button that says yes.
fn deleting(count: usize) -> (String, String) {
    let (what, button) = if count == 1 {
        (
            "The one backup in your Google Drive will be deleted. It cannot be brought back."
                .into(),
            "Delete the backup".into(),
        )
    } else {
        (
            format!(
                "All {count} backups in your Google Drive will be deleted, also those of your other PCs. They cannot \
                 be brought back."
            ),
            format!("Delete {count} backups"),
        )
    };
    let stays =
        "The history saved on this PC stays. Wishtory disconnects from your Google account.";
    (format!("{what}\n\n{stays}"), button)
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
    fn the_question_says_how_many_backups_go() {
        let (message, button) = deleting(12);
        assert!(message.starts_with("All 12 backups in your Google Drive will be deleted, also"));
        assert_eq!(button, "Delete 12 backups");
        let (message, button) = deleting(1);
        assert!(
            message.starts_with("The one backup in your Google Drive will be deleted. It cannot")
        );
        assert_eq!(button, "Delete the backup");
    }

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
