//! When the automatic cloud backup runs. Whether one is wanted and due is for the core to decide; nothing happens
//! unless the person switched it on.

use crate::commands::Shell;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tokio::{sync::Notify, time::timeout};

/// Somebody who refreshes three games one after the other gets one backup, not three.
const SETTLE: Duration = Duration::from_secs(45);
/// For a window that stays open for days, and for a backup that failed.
const LOOK_AGAIN: Duration = Duration::from_hours(1);

/// Told after everything that can make a backup due.
#[derive(Default)]
pub struct Changed(Notify);

impl Changed {
    pub fn tell(&self) {
        self.0.notify_one();
    }

    /// Returns when it is time to ask for a backup: some time after a change, or else every hour.
    async fn settled(&self) {
        if timeout(LOOK_AGAIN, self.0.notified()).await.is_ok() {
            while timeout(SETTLE, self.0.notified()).await.is_ok() {}
        }
    }
}

/// Runs for as long as the app does.
pub async fn keep_backed_up(app: AppHandle) {
    let (changed, shell) = (app.state::<Changed>(), app.state::<Shell>());
    loop {
        changed.settled().await;
        if let Ok(core) = shell.core().await {
            // Nobody is waiting for this. A failure is kept for the backup page.
            let _ = core.cloud_backup_if_due().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tokio::time::{Instant, sleep};

    #[tokio::test(start_paused = true)]
    async fn a_backup_follows_a_change_and_is_looked_for_every_hour() {
        let changed = Arc::new(Changed::default());
        let started = Instant::now();
        // Three games, one after the other, are one change.
        tokio::spawn({
            let changed = changed.clone();
            async move {
                for _ in 0..3 {
                    sleep(Duration::from_secs(30)).await;
                    changed.tell();
                }
            }
        });
        changed.settled().await;
        assert_eq!(started.elapsed(), Duration::from_secs(3 * 30) + SETTLE);
        let then = Instant::now();
        changed.settled().await;
        assert_eq!(then.elapsed(), LOOK_AGAIN);
        // Told while a backup was running, when nobody listened.
        changed.tell();
        let then = Instant::now();
        changed.settled().await;
        assert_eq!(then.elapsed(), SETTLE);
    }
}
