//! The file reader and the database writer share one decision about saving.
use crate::error::AppError;
use serde::Serialize;
use std::{
    cell::Cell,
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};
use tokio_util::sync::CancellationToken;

/// Bytes read from the file, then rows encountered (including rows later skipped).
/// Once saving begins, wait for the command's result. Cancel can no longer win.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum ImportProgress {
    Reading { id: u32, bytes: u64, rows: usize },
    Saving { id: u32, rows: usize },
}

enum Decision {
    Stop,
    Save,
}

/// Only this small part is shared with the page's cancellation request.
#[derive(Default)]
pub(crate) struct Control {
    pub id: u32,
    decision: OnceLock<Decision>,
    stopped: CancellationToken,
}

impl Control {
    pub fn new(id: u32) -> Self {
        Self {
            id,
            ..Self::default()
        }
    }

    pub fn stop(&self) -> bool {
        if self.decision.set(Decision::Stop).is_err() {
            return false;
        }
        self.stopped.cancel();
        true
    }

    pub async fn stopped(&self) {
        self.stopped.cancelled().await;
    }

    pub fn check(&self) -> Result<(), AppError> {
        if matches!(self.decision.get(), Some(Decision::Stop)) {
            return Err(AppError::Cancelled);
        }
        Ok(())
    }
}

/// Only the blocking reader updates counts. A second pass (checking clocks or
/// rereading indexed accounts) never counts the same bytes or rows twice.
#[derive(Default)]
pub(crate) struct Progress {
    pub control: Arc<Control>,
    emit: Option<Box<dyn Fn(ImportProgress) + Send>>,
    bytes: Cell<u64>,
    rows: Cell<usize>,
    last: Cell<Option<Instant>>,
}

impl Progress {
    pub fn new(control: Arc<Control>, emit: impl Fn(ImportProgress) + Send + 'static) -> Self {
        Self {
            control,
            emit: Some(Box::new(emit)),
            ..Self::default()
        }
    }

    pub fn report(&self) -> Result<(), AppError> {
        self.control.check()?;
        if let Some(emit) = &self.emit {
            self.last.set(Some(Instant::now()));
            emit(ImportProgress::Reading {
                id: self.control.id,
                bytes: self.bytes.get(),
                rows: self.rows.get(),
            });
        }
        self.control.check()
    }

    fn due(&self) -> bool {
        self.last
            .get()
            .is_some_and(|at| at.elapsed() >= Duration::from_millis(100))
    }

    pub fn bytes(&self, n: usize) -> Result<(), AppError> {
        self.bytes.set(self.bytes.get() + n as u64);
        if self.due() {
            self.report()?;
        }
        self.control.check()
    }

    pub fn rows(&self, n: usize) -> Result<(), AppError> {
        let before = self.rows.get();
        self.rows.set(before + n);
        if before == 0 || self.due() {
            self.report()?;
        }
        self.control.check()
    }

    /// The first irreversible step is making the safety copy. Stop and save
    /// compete for the same decision before either can promise an outcome.
    pub fn saving(&self) -> Result<(), AppError> {
        self.report()?;
        self.control
            .decision
            .set(Decision::Save)
            .map_err(|_| AppError::Cancelled)?;
        if let Some(emit) = &self.emit {
            emit(ImportProgress::Saving {
                id: self.control.id,
                rows: self.rows.get(),
            });
        }
        Ok(())
    }
}
