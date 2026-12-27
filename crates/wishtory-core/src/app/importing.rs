//! One file picker and import at a time. Only the native side sees the path.
use super::{App, AppError, ImportProgress, ImportSummary, answered, ops};
use crate::import_progress::{Control, Progress};
use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

#[derive(Default)]
pub(super) struct Imports {
    state: Mutex<State>,
    worker: Arc<tokio::sync::Mutex<()>>,
}

#[derive(Default)]
struct State {
    next: u32,
    active: Option<Arc<Control>>,
}

impl Imports {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Reserve the import before asking for the file. Closing the dialog releases it.
pub struct FileImport<'a> {
    app: &'a App,
    control: Arc<Control>,
}

impl App {
    pub fn begin_import(&self) -> Result<FileImport<'_>, AppError> {
        let mut state = self.imports.state();
        if state.active.is_some() {
            return Err(AppError::Message(
                "Another file is still being imported. Wait for it to finish or cancel it first."
                    .into(),
            ));
        }
        state.next = state.next.wrapping_add(1);
        let control = Arc::new(Control::new(state.next));
        state.active = Some(control.clone());
        Ok(FileImport { app: self, control })
    }

    /// False for a late click, including one that arrives during the next import.
    pub fn cancel_import(&self, id: u32) -> bool {
        self.imports
            .state()
            .active
            .as_ref()
            .is_some_and(|job| job.id == id && job.stop())
    }
}

impl Drop for FileImport<'_> {
    fn drop(&mut self) {
        // Dropping an awaiting task does not by itself stop a blocking worker.
        self.control.stop();
        self.app.imports.state().active = None;
    }
}

impl FileImport<'_> {
    pub async fn read(
        self,
        path: String,
        emit: impl Fn(ImportProgress) + Send + 'static,
    ) -> Result<ImportSummary, AppError> {
        answered(async {
            let progress = Progress::new(self.control.clone(), emit);
            progress.report()?;
            let app = self.app;
            // A system read, a database lock or a single JSON value may not return promptly.
            // Stop can still close the commit gate immediately. Give rollback time to finish
            // normally, and serialize a retry behind any remaining cleanup on the worker.
            let permit = tokio::select! {
                () = self.control.stopped() => return Err(AppError::Cancelled),
                permit = app.imports.worker.clone().lock_owned() => permit,
            };
            let work = ops::read_file(&app.db, &app.banners, path, progress, Some(permit));
            tokio::pin!(work);
            let result = tokio::select! {
                result = &mut work => result,
                () = self.control.stopped() => {
                    let _ = tokio::time::timeout(Duration::from_millis(500), work).await;
                    return Err(AppError::Cancelled);
                }
            };
            self.control.check()?;
            let summary = result?;
            app.note_saved(summary.added);
            Ok(summary)
        })
        .await
    }
}
