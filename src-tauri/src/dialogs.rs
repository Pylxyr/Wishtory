//! What the person is asked outside the page. The page never names a file on this PC: it asks for one, and what the
//! person picks here is all that is read or written. Nor can it delete what cannot be brought back.

use std::path::PathBuf;
use tauri::WebviewWindow;
#[cfg(windows)]
use tauri::async_runtime;
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder, FilePath};
#[cfg(not(windows))]
use tauri_plugin_dialog::{MessageDialogButtons, MessageDialogKind};
use tokio::sync::oneshot;
use wishtory_core::{cloud::CloudBackup, uigf::ExportFormat};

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

/// Whether all `backups` in the Google Drive of `account` may be deleted. Closing the dialog means no, and on Windows
/// so does Enter: whoever presses it once too often keeps the backups.
pub async fn may_delete_backups(
    window: &WebviewWindow,
    account: Option<&str>,
    backups: &[CloudBackup],
) -> bool {
    let others = backups
        .iter()
        .any(|b| !b.this_device && !b.device.is_empty());
    confirm(window, deleting(account, backups.len(), others)).await
}

/// `delete` is the button that says yes. The other one says "Cancel".
struct Question {
    heading: String,
    message: String,
    delete: String,
}

fn deleting(account: Option<&str>, backups: usize, others: bool) -> Question {
    let drive = account.map_or_else(
        || "your Google Drive".into(),
        |account| format!("the Google Drive of {account}"),
    );
    let (heading, lost, delete) = if backups == 1 {
        (
            "Delete the only backup?".into(),
            format!("It is the only backup in {drive}, and it cannot be brought back."),
            "Delete the backup".into(),
        )
    } else {
        let others = if others {
            ", including the ones from your other PCs"
        } else {
            ""
        };
        (
            format!("Delete {backups} backups?"),
            format!("These are all the backups in {drive}{others}. They cannot be brought back."),
            format!("Delete {backups} backups"),
        )
    };
    let stays =
        "Wishtory then disconnects from this Google account. The history saved on this PC stays.";
    Question {
        heading,
        message: format!("{lost}\n\n{stays}"),
        delete,
    }
}

#[cfg(windows)]
async fn confirm(window: &WebviewWindow, question: Question) -> bool {
    let Ok(owner) = window.hwnd() else {
        return false;
    };
    let owner = owner.0 as isize;
    async_runtime::spawn_blocking(move || task_dialog::confirm(owner, &question))
        .await
        .unwrap_or_default()
}

/// The dialog of Windows itself. The dialog plugin opens the same one, but there Enter always presses the first
/// button, which is the one that deletes; and with the two changed over, Escape would delete.
#[cfg(windows)]
mod task_dialog {
    use super::Question;
    use std::ptr;
    use windows_sys::Win32::UI::{
        Controls::{
            TASKDIALOG_BUTTON, TASKDIALOGCONFIG, TASKDIALOGCONFIG_0, TD_WARNING_ICON,
            TDF_ALLOW_DIALOG_CANCELLATION, TDF_POSITION_RELATIVE_TO_WINDOW, TDF_SIZE_TO_CONTENT,
            TaskDialogIndirect,
        },
        WindowsAndMessaging::IDCANCEL,
    };

    /// Any number that Windows does not use for a button of its own.
    const DELETE: i32 = 1000;

    /// Waits for the answer, so not on the thread that draws the window `owner`.
    pub fn confirm(owner: isize, question: &Question) -> bool {
        let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain([0]).collect() };
        let title = wide("Wishtory");
        let heading = wide(&question.heading);
        let message = wide(&question.message);
        let (delete, cancel) = (wide(&question.delete), wide("Cancel"));
        let buttons =
            [(DELETE, &delete), (IDCANCEL, &cancel)].map(|(id, text)| TASKDIALOG_BUTTON {
                nButtonID: id,
                pszButtonText: text.as_ptr(),
            });
        let config = TASKDIALOGCONFIG {
            cbSize: size_of::<TASKDIALOGCONFIG>().try_into().unwrap_or_default(),
            hwndParent: owner as _,
            dwFlags: TDF_ALLOW_DIALOG_CANCELLATION
                | TDF_POSITION_RELATIVE_TO_WINDOW
                | TDF_SIZE_TO_CONTENT,
            pszWindowTitle: title.as_ptr(),
            Anonymous1: TASKDIALOGCONFIG_0 {
                pszMainIcon: TD_WARNING_ICON,
            },
            pszMainInstruction: heading.as_ptr(),
            pszContent: message.as_ptr(),
            cButtons: buttons.len().try_into().unwrap_or_default(),
            pButtons: buttons.as_ptr(),
            nDefaultButton: IDCANCEL,
            ..Default::default()
        };
        let mut pressed = 0;
        // SAFETY: every text ends in a zero and, like the buttons, lives until the call is over. Windows checks the
        // owner itself and refuses one that is gone.
        let shown = unsafe {
            TaskDialogIndirect(
                &raw const config,
                &raw mut pressed,
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        shown == 0 && pressed == DELETE
    }
}

#[cfg(not(windows))]
async fn confirm(window: &WebviewWindow, question: Question) -> bool {
    let (answer, answered) = oneshot::channel();
    window
        .dialog()
        .message(question.message)
        .title(question.heading)
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(
            question.delete,
            "Cancel".into(),
        ))
        .parent(window)
        .show(move |yes| {
            let _ = answer.send(yes);
        });
    answered.await.unwrap_or_default()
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
    fn the_question_names_the_account_and_what_is_lost() {
        let account = Some("name@example.com");
        let Question {
            heading,
            message,
            delete,
        } = deleting(account, 12, true);
        assert_eq!(heading, "Delete 12 backups?");
        assert_eq!(
            message,
            "These are all the backups in the Google Drive of name@example.com, including the ones from your other PCs. \
             They cannot be brought back.\n\nWishtory then disconnects from this Google account. The history saved on \
             this PC stays."
        );
        assert_eq!(delete, "Delete 12 backups");
        // Nothing is said about other PCs when there are none.
        let only_here = deleting(account, 12, false);
        assert!(!only_here.message.contains("other PCs"));

        let one = deleting(None, 1, false);
        assert_eq!(one.heading, "Delete the only backup?");
        let start = "It is the only backup in your Google Drive, and it cannot be brought back.";
        assert!(one.message.starts_with(start), "{}", one.message);
        assert_eq!(one.delete, "Delete the backup");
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
