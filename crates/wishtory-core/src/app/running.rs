//! One refresh at a time, and what stops it.

use crate::error::AppError;
use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};
use tokio_util::sync::CancellationToken;

/// The interface sends "refresh" and "cancel" as two calls, which may arrive in the wrong order when they are this
/// close together.
const SWAPPED: Duration = Duration::from_secs(1);

#[derive(Default)]
struct State {
    running: Option<CancellationToken>,
    ended: Option<Instant>,
    /// A cancel that found nothing to stop.
    early_cancel: Option<Instant>,
}

#[derive(Default)]
pub struct Running(Mutex<State>);

/// Held while a refresh runs.
pub struct Turn<'a> {
    running: &'a Running,
    pub cancel: CancellationToken,
}

impl Running {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn begin(&self) -> Result<Turn<'_>, AppError> {
        let mut state = self.state();
        if state.running.is_some() {
            return Err(AppError::Message(
                "Another refresh is still running. Wait until it has finished, or cancel it first."
                    .into(),
            ));
        }
        let cancel = CancellationToken::new();
        if recent(state.early_cancel.take()) {
            cancel.cancel();
        }
        state.running = Some(cancel.clone());
        Ok(Turn {
            running: self,
            cancel,
        })
    }

    /// Stops the refresh that runs. Returns whether there was one.
    pub fn stop(&self) -> bool {
        let state = self.state();
        state.running.as_ref().is_some_and(|running| {
            running.cancel();
            true
        })
    }

    /// Stops the refresh that runs, or the one that is about to begin.
    pub fn cancel(&self) {
        if self.stop() {
            return;
        }
        let mut state = self.state();
        // Right after the end of a refresh the cancel was meant for that one.
        state.early_cancel = (!recent(state.ended)).then(Instant::now);
    }
}

fn recent(moment: Option<Instant>) -> bool {
    moment.is_some_and(|at| at.elapsed() < SWAPPED)
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        let mut state = self.running.state();
        state.running = None;
        state.ended = Some(Instant::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_refresh_waits_for_the_first() {
        let running = Running::default();
        let first = running.begin().unwrap();
        let text = running.begin().err().unwrap().to_string();
        assert!(text.contains("still running"), "{text}");
        // The one that was refused changes nothing about the one that runs.
        assert!(!first.cancel.is_cancelled());
        running.cancel();
        assert!(first.cancel.is_cancelled());
        assert!(running.begin().is_err(), "it is still ending");
        drop(first);
        assert!(!running.begin().unwrap().cancel.is_cancelled());
    }

    #[test]
    fn a_cancel_that_arrives_first_still_counts_once() {
        let running = Running::default();
        running.cancel();
        assert!(running.begin().unwrap().cancel.is_cancelled());
        assert!(!running.begin().unwrap().cancel.is_cancelled());
        // One that arrives just after the end was meant for the refresh that ended.
        running.cancel();
        assert!(!running.begin().unwrap().cancel.is_cancelled());
        // And one from long ago for none.
        let long_ago = Instant::now().checked_sub(SWAPPED * 2);
        running.state().early_cancel = long_ago;
        assert!(!running.begin().unwrap().cancel.is_cancelled());
    }
}
