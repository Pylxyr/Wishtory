//! Cloud backup to the person's own Google Drive: sign in once, then back up and restore.
//!
//! What this is built around, in order of importance:
//!
//! 1. **A backup is never lost quietly.** Every PC only ever tidies the backups it made itself, the backup with the
//!    most pulls always stays ([`retention`]), and nothing is uploaded with a passphrase that does not open the
//!    newest backup. An expired sign-in keeps the passphrase: it may be the only copy.
//! 2. **Privacy.** A backup is encrypted on this PC with a passphrase only the person knows
//!    ([`vault`]) before it is uploaded. Google, and anyone who gets into the Drive account, sees an
//!    opaque file and what [`drive::Origin`] says about it.
//! 3. **Least access.** The single permission requested is Drive's *app data* folder
//!    ([`oauth::SCOPE`]): a hidden folder only Wishtory can open. No other file in Drive is visible.
//! 4. **Secrets in the OS credential store** ([`secrets`]), never in a file.
//! 5. **Nothing happens unless asked.** Signing in, and backing up automatically, are opt-in.
//!
//! The backup contents are the same UIGF v4 file the Export page writes, so a backup can also be
//! read by other trackers once decrypted. Restoring merges into the existing history (the import
//! already skips what is stored), so it can never remove a pull.
//!
//! **Sets.** Backups that share a passphrase form a set, numbered from 0. Starting over with a new passphrase begins
//! the next number and leaves the older sets alone. The set with the highest number is the one in use, so every PC
//! notices the change by itself: the newest backup of that set no longer opens with the passphrase it has saved.

mod content;
mod device;
pub mod drive;
pub mod oauth;
mod retention;
pub mod secrets;
pub mod vault;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod testutil;

use crate::{
    about,
    catalog::{BannerStore, CatalogStore},
    db::Db,
    error::AppError,
    logging::Level,
    net::{self, Backoff, CancellationToken},
    ops, schedule,
    settings::{CloudSettings, SettingsStore},
    uigf::{self, ImportSummary},
};
use drive::{BackupFile, Drive, DriveError, Origin};
use oauth::{Access, Credentials, Endpoints, Loopback, OAuth, SignedIn, Tab, TokenError};
use secrets::{OsKeyring, PASSPHRASE, REFRESH_TOKEN, SecretStore};
use serde::Serialize;
use std::sync::{Arc, PoisonError};
use tokio::sync::Mutex;
use vault::OpenError;
use zeroize::Zeroizing;

/// A backup file larger than this is refused (a full three-game history is a few MB at most).
const MAX_BACKUP_BYTES: usize = 64 * 1024 * 1024;
/// Without new pulls, the automatic backup looks again after this many seconds.
const AUTO_INTERVAL: i64 = 24 * 60 * 60;
/// A newest backup that cannot be read at all (made by a newer Wishtory, or damaged) says nothing about the
/// passphrase. Then the one before it is asked, up to this many.
const MAX_CHECKED: usize = 3;

/// `ready`: backups work. `expired`: Google ended the sign-in; the passphrase is kept, sign in again.
/// `passphrase_mismatch`: the newest backup does not open with the saved passphrase; nothing is uploaded until it is
/// settled.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum CloudState {
    SignedOut,
    Ready,
    Expired,
    PassphraseMismatch,
}

/// `account` is the address of the Google account, or null when signed out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CloudStatus {
    /// False in builds made without a Google client ID.
    pub available: bool,
    pub state: CloudState,
    pub account: Option<String>,
    pub auto_backup: bool,
    /// When everything was last known to be backed up, RFC 3339.
    pub last_backup: Option<String>,
    /// Why the last automatic backup failed; null after a success.
    pub last_error: Option<String>,
}

/// One backup in Drive, as the interface shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CloudBackup {
    pub id: String,
    /// When Drive stored it, RFC 3339.
    pub created: String,
    pub size: u64,
    /// The name of the PC that made it; empty for backups that do not say.
    pub device: String,
    pub this_device: bool,
    /// Pulls inside; null when it does not say.
    pub pulls: Option<u64>,
}

fn shown(file: BackupFile, this_device: Option<&str>) -> CloudBackup {
    let origin = file.origin;
    CloudBackup {
        id: file.id,
        created: file.created,
        size: file.size,
        this_device: origin
            .as_ref()
            .is_some_and(|o| Some(o.device.as_str()) == this_device),
        pulls: origin.as_ref().and_then(|o| o.pulls),
        device: origin.map_or_default(|o| o.device_name),
    }
}

type OpenBrowser = Box<dyn Fn(&str) -> Result<(), String> + Send + Sync>;

struct Parts {
    oauth: OAuth,
    drive: Drive,
    open_browser: OpenBrowser,
}

/// What came of a backup.
#[derive(Debug)]
enum Outcome {
    Uploaded(BackupFile),
    /// The newest backup of this PC already holds exactly this.
    Unchanged(BackupFile),
    NoHistory,
}

/// What the newest readable backup says about a passphrase.
#[derive(Debug, PartialEq, Eq)]
enum Verdict {
    Opens(String),
    Refused(String),
    /// There is no backup to try it on.
    Untested,
}

pub struct Cloud {
    parts: Option<Parts>,
    secrets: Arc<dyn SecretStore>,
    /// The short-lived Drive token, kept in memory only.
    access: Mutex<Option<Access>>,
    /// One backup, restore or sign-in at a time.
    busy: Mutex<()>,
    /// Stops the sign-in that is running. It stays set once used, so a Cancel that comes while nothing is listening
    /// (the browser is just being opened) still counts.
    sign_in: std::sync::Mutex<Option<CancellationToken>>,
}

impl Cloud {
    /// The real service. Without a Google client ID in this build it is present but unavailable.
    pub fn new() -> Self {
        let parts = Credentials::built_in().map(|credentials| Parts {
            oauth: OAuth::new(
                net::http().clone(),
                Endpoints::google(),
                credentials,
                Backoff::BACKGROUND,
            ),
            drive: Drive::new(net::http().clone()),
            open_browser: Box::new(about::open_in_browser),
        });
        Self::with(parts, Arc::new(OsKeyring))
    }

    fn with(parts: Option<Parts>, secrets: Arc<dyn SecretStore>) -> Self {
        Self {
            parts,
            secrets,
            access: Mutex::new(None),
            busy: Mutex::new(()),
            sign_in: std::sync::Mutex::new(None),
        }
    }

    fn parts(&self) -> Result<&Parts, AppError> {
        self.parts.as_ref().ok_or_else(|| {
            AppError::Message(
                "This build of Wishtory was made without cloud backup. See docs/cloud-backup.md \
                 to build it with your own Google client ID."
                    .into(),
            )
        })
    }

    pub fn status(&self, settings: &SettingsStore) -> CloudStatus {
        let saved = settings.cloud();
        let state = if self.parts.is_none() || saved.account.is_none() {
            CloudState::SignedOut
        } else if saved.expired {
            CloudState::Expired
        } else if saved.mismatch.is_some() {
            CloudState::PassphraseMismatch
        } else {
            CloudState::Ready
        };
        CloudStatus {
            available: self.parts.is_some(),
            state,
            account: saved.account,
            auto_backup: saved.auto_backup,
            last_backup: saved.last_backup,
            last_error: saved.last_error,
        }
    }

    // ---- The credential store ----

    /// Runs one call to the system's credential store off the async threads: it may ask the person to unlock it, and
    /// until then every download would stand still.
    async fn secret<T: Send + 'static>(
        &self,
        call: impl FnOnce(&dyn SecretStore) -> Result<T, AppError> + Send + 'static,
    ) -> Result<T, AppError> {
        let store = self.secrets.clone();
        blocking(move || call(&*store)).await
    }

    async fn save_secret(
        &self,
        name: &'static str,
        value: Zeroizing<String>,
    ) -> Result<(), AppError> {
        self.secret(move |s| s.set(name, &value)).await
    }

    async fn passphrase(&self) -> Result<Zeroizing<String>, AppError> {
        self.secret(|s| s.get(PASSPHRASE)).await?.ok_or_else(|| {
            AppError::Message(
                "The backup passphrase is not saved on this PC. Set it in Settings, then try again."
                    .into(),
            )
        })
    }

    // ---- Signing in and out ----

    /// Opens Google's sign-in page in the browser, waits for the person to finish, and tries the passphrase on the
    /// newest backup. One that does not open it leaves the person signed in, in the state that asks for the right one.
    ///
    /// When signing in again, an empty `passphrase` means: the one still saved on this PC. A different one only
    /// replaces it if it opens the newest backup, because the saved one may be the only copy.
    pub async fn sign_in(
        &self,
        settings: &SettingsStore,
        passphrase: String,
    ) -> Result<CloudStatus, AppError> {
        let parts = self.parts()?;
        let _busy = self.busy.try_lock().map_err(|_| already_running())?;
        let before = settings.cloud();
        let saved = if before.account.is_some() {
            self.secret(|s| s.get(PASSPHRASE)).await?
        } else {
            None
        };
        let given = Zeroizing::new(passphrase);
        let given = match &saved {
            Some(saved) if given.is_empty() => saved.clone(),
            _ => given,
        };
        // A weak one is refused before anything is opened.
        vault::validate_passphrase(&given)?;

        let stop = CancellationToken::new();
        let set_stop = |token| {
            *self.sign_in.lock().unwrap_or_else(PoisonError::into_inner) = token;
        };
        set_stop(Some(stop.clone()));
        let arrived = google_sign_in(parts, &stop).await;
        set_stop(None);
        let (signed, email, tab) = arrived?;
        let connected = self.save_secret(REFRESH_TOKEN, signed.refresh_token).await;
        tab.finish(connected.is_ok()).await;
        connected?;
        *self.access.lock().await = Some(signed.access);

        // A check that fails does not undo the sign-in: it is repeated before every upload.
        let checked = self.check(settings, &given).await;
        let fits = matches!(checked, Ok((Verdict::Opens(_) | Verdict::Untested, _)));
        let kept = saved.as_ref().is_some_and(|saved| *saved != given) && !fits;
        if !kept && let Err(e) = self.save_secret(PASSPHRASE, given).await {
            if saved.is_none() {
                // Both secrets or neither: a half-saved sign-in would fail later in confusing ways.
                *self.access.lock().await = None;
                let _ = self.secret(|s| s.delete(REFRESH_TOKEN)).await;
            }
            return Err(e);
        }
        let account = if email.is_empty() {
            "Google account".to_string()
        } else {
            email
        };
        settings.update_cloud(|c| {
            if c.account.as_ref() != Some(&account) {
                // Another account has other backups; nothing known about the last one holds.
                *c = signed_out(c);
            }
            c.account = Some(account);
            c.expired = false;
            c.last_error = None;
            match &checked {
                _ if kept => {}
                Ok((Verdict::Refused(id), _)) => c.mismatch = Some(id.clone()),
                Ok((Verdict::Opens(id), set)) => accept(c, Some(id.clone()), *set),
                Ok((Verdict::Untested, set)) => accept(c, None, *set),
                Err(_) => {}
            }
        })?;
        wlog!(Level::Info, "cloud: signed in");
        if let Err(e) = &checked {
            wlog!(
                Level::Warn,
                "cloud: the passphrase could not be tried yet: {e}"
            );
        }
        if kept {
            return Err(AppError::Message(
                "You are signed in again, but the passphrase you typed was not accepted, because it did not open your \
                 newest backup. Wishtory kept the passphrase that was saved on this PC."
                    .into(),
            ));
        }
        Ok(self.status(settings))
    }

    /// Gives up a sign-in that is waiting for the browser.
    pub fn cancel_sign_in(&self) {
        let running = self.sign_in.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(stop) = running.as_ref() {
            stop.cancel();
        }
    }

    /// Changes the passphrase saved on this PC.
    ///
    /// Without `start_over` it must open the newest backup. With it, the backups there are stay as they are (the old
    /// passphrase still opens them) and the next backup begins a new set under this one.
    pub async fn set_passphrase(
        &self,
        settings: &SettingsStore,
        passphrase: String,
        start_over: bool,
    ) -> Result<CloudStatus, AppError> {
        let parts = self.parts()?;
        require_ready(settings)?;
        let passphrase = Zeroizing::new(passphrase);
        vault::validate_passphrase(&passphrase)?;
        let _busy = self.busy.try_lock().map_err(|_| already_running())?;
        if start_over {
            let files = self.list(parts, settings).await?;
            let next = files.iter().map(BackupFile::set).max().map_or(0, |n| n + 1);
            self.save_secret(PASSPHRASE, passphrase).await?;
            settings.update_cloud(|c| {
                accept(c, None, next);
                c.pending = true;
            })?;
            wlog!(Level::Info, "cloud: a new set of backups begins ({next})");
        } else {
            let (verdict, set) = self.check(settings, &passphrase).await?;
            if let Verdict::Refused(_) = verdict {
                return Err(AppError::Message(
                    "That passphrase does not open your newest backup. Check it and try again, or start over with \
                     a new passphrase: your old backups stay, and the old passphrase still opens them."
                        .into(),
                ));
            }
            self.save_secret(PASSPHRASE, passphrase).await?;
            settings.update_cloud(|c| accept(c, opened(verdict), set))?;
        }
        Ok(self.status(settings))
    }

    /// Disconnects Wishtory from Google. With `delete_backups` the backup files are deleted from
    /// Drive first. Either way the sign-in is revoked with Google and the secrets are removed from
    /// this PC.
    pub async fn sign_out(
        &self,
        settings: &SettingsStore,
        delete_backups: bool,
    ) -> Result<CloudStatus, AppError> {
        let _busy = self.busy.try_lock().map_err(|_| already_running())?;
        if let Some(parts) = &self.parts {
            if delete_backups {
                for file in self.list(parts, settings).await? {
                    self.delete(parts, settings, &file.id).await?;
                }
                wlog!(Level::Info, "cloud: backups deleted from Drive");
            }
            // A credential store that cannot be read must not keep the person signed in: the sign-in
            // simply cannot be revoked then, and the local state is forgotten below all the same.
            let token = self
                .secret(|s| s.get(REFRESH_TOKEN))
                .await
                .unwrap_or_else(|e| {
                    wlog!(Level::Warn, "cloud: could not read the saved sign-in: {e}");
                    None
                });
            if let Some(token) = token
                && let Err(e) = parts.oauth.revoke(&token).await
            {
                wlog!(Level::Warn, "cloud: could not revoke the sign-in: {e}");
            }
        }
        *self.access.lock().await = None;
        let forgotten = self
            .secret(|s| s.delete(REFRESH_TOKEN).and(s.delete(PASSPHRASE)))
            .await;
        settings.update_cloud(|c| *c = signed_out(c))?;
        forgotten?;
        wlog!(Level::Info, "cloud: signed out");
        Ok(self.status(settings))
    }

    pub fn set_auto_backup(
        &self,
        settings: &SettingsStore,
        enabled: bool,
    ) -> Result<CloudStatus, AppError> {
        require_signed_in(settings)?;
        settings.update_cloud(|c| {
            c.auto_backup = enabled;
            if !enabled {
                c.last_error = None;
            }
        })?;
        Ok(self.status(settings))
    }

    // ---- Backing up and restoring ----

    /// Backs up now. When nothing changed, nothing is uploaded and the backup that already holds it all is returned.
    pub async fn backup_now(
        &self,
        db: &Db,
        catalog: &CatalogStore,
        settings: &SettingsStore,
    ) -> Result<CloudBackup, AppError> {
        let _busy = self.busy.try_lock().map_err(|_| already_running())?;
        match self.back_up(db, catalog, settings).await? {
            Outcome::Uploaded(file) | Outcome::Unchanged(file) => {
                Ok(shown(file, settings.cloud().device.as_deref()))
            }
            Outcome::NoHistory => Err(AppError::Message(
                "There is no wish history to back up yet. Refresh from the game or import a file first."
                    .into(),
            )),
        }
    }

    /// Remembers that pulls were saved, so the next automatic backup does not wait for tomorrow.
    pub fn history_changed(&self, settings: &SettingsStore) {
        let saved = settings.cloud();
        if saved.account.is_some()
            && !saved.pending
            && let Err(e) = settings.update_cloud(|c| c.pending = true)
        {
            wlog!(Level::Warn, "cloud: settings could not be saved: {e}");
        }
    }

    /// Runs the automatic backup if it is switched on and either pulls were saved since the last one or the last one
    /// is over a day old. Quiet when there is nothing to do or another operation is running. Returns the new backup,
    /// if one was uploaded. A failure is also kept for the status, because nobody may be looking.
    pub async fn backup_if_due(
        &self,
        db: &Db,
        catalog: &CatalogStore,
        settings: &SettingsStore,
    ) -> Result<Option<CloudBackup>, AppError> {
        let saved = settings.cloud();
        if self.parts.is_none() || saved.account.is_none() || !saved.auto_backup || saved.expired {
            return Ok(None);
        }
        let last = saved
            .last_backup
            .and_then(|t| t.parse::<jiff::Timestamp>().ok())
            .map(jiff::Timestamp::as_second);
        let now = jiff::Timestamp::now().as_second();
        if !saved.pending && !schedule::due(last, now, AUTO_INTERVAL) {
            return Ok(None);
        }
        let Ok(_busy) = self.busy.try_lock() else {
            return Ok(None);
        };
        match self.back_up(db, catalog, settings).await {
            Ok(Outcome::Uploaded(file)) => {
                Ok(Some(shown(file, settings.cloud().device.as_deref())))
            }
            Ok(Outcome::Unchanged(_) | Outcome::NoHistory) => Ok(None),
            Err(e) => {
                wlog!(Level::Warn, "cloud: the automatic backup failed: {e}");
                let text = e.to_string();
                settings.update_cloud(|c| c.last_error = Some(text))?;
                Err(e)
            }
        }
    }

    async fn back_up(
        &self,
        db: &Db,
        catalog: &CatalogStore,
        settings: &SettingsStore,
    ) -> Result<Outcome, AppError> {
        require_ready(settings)?;
        // Cleared before the history is read, so pulls saved while this runs are noticed.
        let pending = settings.cloud().pending;
        if pending {
            settings.update_cloud(|c| c.pending = false)?;
        }
        let outcome = self.back_up_history(db, catalog, settings).await;
        if pending && outcome.is_err() {
            settings.update_cloud(|c| c.pending = true)?;
        }
        outcome
    }

    async fn back_up_history(
        &self,
        db: &Db,
        catalog: &CatalogStore,
        settings: &SettingsStore,
    ) -> Result<Outcome, AppError> {
        let parts = self.parts()?;
        let passphrase = self.passphrase().await?;
        let device = device_id(settings)?;
        let catalog = catalog.current();
        let history = db
            .run(move |db| {
                if db.list_accounts()?.is_empty() {
                    return Ok(None);
                }
                let text = Zeroizing::new(uigf::export_backup(db, &catalog)?);
                let content = content::measure(&text)?;
                Ok(Some((text, content)))
            })
            .await?;
        let Some((text, content)) = history else {
            return Ok(Outcome::NoHistory);
        };

        let mut files = self.list(parts, settings).await?;
        let set = self.settle(parts, settings, &files, &passphrase).await?;
        let newest_here = files
            .iter()
            .find(|f| {
                f.origin
                    .as_ref()
                    .is_some_and(|o| o.device == device && o.set == set)
            })
            .filter(|f| f.origin.as_ref().is_some_and(|o| o.hash == content.hash));
        if let Some(same) = newest_here {
            wlog!(
                Level::Info,
                "cloud: nothing changed since the newest backup"
            );
            backed_up(settings, None)?;
            return Ok(Outcome::Unchanged(same.clone()));
        }

        // Hashing the passphrase is deliberately slow and memory-hungry: not on the async runtime.
        let sealed = blocking(move || vault::seal(&passphrase, text.as_bytes())).await?;
        let name = drive::backup_name(jiff::Timestamp::now());
        let origin = Origin {
            device: device.clone(),
            device_name: device::name(),
            set,
            pulls: Some(content.pulls),
            hash: content.hash,
        };
        let file = self
            .call(settings, |token| {
                let (name, origin, sealed) = (&name, &origin, &sealed);
                async move { parts.drive.upload(&token, name, origin, sealed).await }
            })
            .await?;
        wlog!(
            Level::Info,
            "cloud: backup uploaded ({} bytes)",
            sealed.len()
        );
        backed_up(settings, Some(file.id.clone()))?;

        // Tidying must not fail a backup that already succeeded.
        files.insert(0, file.clone());
        for id in retention::removable(&files, &device, set) {
            if let Err(e) = self.delete(parts, settings, id).await {
                wlog!(Level::Warn, "cloud: could not remove an old backup: {e}");
            }
        }
        Ok(Outcome::Uploaded(file))
    }

    /// The set the next backup belongs to, once it is certain that the passphrase opens what is already there.
    async fn settle(
        &self,
        parts: &Parts,
        settings: &SettingsStore,
        files: &[BackupFile],
        passphrase: &Zeroizing<String>,
    ) -> Result<u32, AppError> {
        let saved = settings.cloud();
        let in_use = files.iter().map(BackupFile::set).max().unwrap_or(0);
        // This PC started over and has not uploaded yet.
        if saved.set > in_use {
            return Ok(saved.set);
        }
        let newest = files
            .iter()
            .find(|f| f.set() == in_use)
            .map(|f| f.id.as_str());
        if newest.is_some() && saved.set == in_use && saved.mismatch.is_none() {
            // Seen before, usually because this PC made it.
            if saved.opens.as_deref() == newest {
                return Ok(in_use);
            }
        }
        let verdict = if newest.is_some() && saved.mismatch.as_deref() == newest {
            Verdict::Refused(newest.unwrap_or_default().to_string())
        } else {
            self.judge(parts, settings, files, passphrase).await?
        };
        if let Verdict::Refused(id) = verdict {
            settings.update_cloud(|c| c.mismatch = Some(id))?;
            return Err(AppError::Message(
                "Your newest backup does not open with the passphrase saved on this PC, so nothing was uploaded. \
                 Enter the right passphrase in Settings, or start over with a new one."
                    .into(),
            ));
        }
        settings.update_cloud(|c| accept(c, opened(verdict), in_use))?;
        Ok(in_use)
    }

    /// Tries a passphrase on the newest backup in use. Also returns the number of the set in use.
    async fn check(
        &self,
        settings: &SettingsStore,
        passphrase: &Zeroizing<String>,
    ) -> Result<(Verdict, u32), AppError> {
        let parts = self.parts()?;
        let files = self.list(parts, settings).await?;
        let verdict = self.judge(parts, settings, &files, passphrase).await?;
        let set = files.iter().map(BackupFile::set).max().unwrap_or(0);
        Ok((verdict, set))
    }

    async fn judge(
        &self,
        parts: &Parts,
        settings: &SettingsStore,
        files: &[BackupFile],
        passphrase: &Zeroizing<String>,
    ) -> Result<Verdict, AppError> {
        let in_use = files.iter().map(BackupFile::set).max().unwrap_or(0);
        for file in files.iter().filter(|f| f.set() == in_use).take(MAX_CHECKED) {
            let sealed = self
                .call(settings, |token| async move {
                    parts
                        .drive
                        .download(&token, &file.id, MAX_BACKUP_BYTES)
                        .await
                })
                .await?;
            match open_sealed(passphrase.clone(), sealed).await? {
                Ok(_) => return Ok(Verdict::Opens(file.id.clone())),
                Err(OpenError::Refused) => return Ok(Verdict::Refused(file.id.clone())),
                Err(OpenError::Unreadable(e)) => {
                    wlog!(Level::Warn, "cloud: a backup could not be read: {e}");
                }
            }
        }
        Ok(Verdict::Untested)
    }

    /// The backups in Drive, newest first.
    pub async fn list_backups(
        &self,
        settings: &SettingsStore,
    ) -> Result<Vec<CloudBackup>, AppError> {
        let parts = self.parts()?;
        require_ready(settings)?;
        let files = self.list(parts, settings).await?;
        let device = settings.cloud().device;
        Ok(files
            .into_iter()
            .map(|f| shown(f, device.as_deref()))
            .collect())
    }

    /// Downloads, decrypts and merges a backup into the history. `passphrase` is only for a backup
    /// that was made under a different passphrase than the one saved on this PC.
    pub async fn restore(
        &self,
        db: &Db,
        catalog: &CatalogStore,
        banners: &BannerStore,
        settings: &SettingsStore,
        id: String,
        passphrase: Option<String>,
    ) -> Result<ImportSummary, AppError> {
        let parts = self.parts()?;
        require_ready(settings)?;
        let _busy = self.busy.try_lock().map_err(|_| already_running())?;
        let passphrase = match passphrase {
            Some(p) => Zeroizing::new(p),
            None => self.passphrase().await?,
        };
        let sealed = self
            .call(settings, |token| {
                let id = &id;
                async move { parts.drive.download(&token, id, MAX_BACKUP_BYTES).await }
            })
            .await?;
        let plain = open_sealed(passphrase, sealed).await??;
        let text = String::from_utf8(plain.to_vec())
            .map_err(|_| AppError::Format("the backup does not contain wish history".into()))?;
        let summary = ops::import_text(db, catalog, banners, text).await?;
        if summary.added > 0 {
            self.history_changed(settings);
        }
        wlog!(
            Level::Info,
            "cloud: backup restored ({} new)",
            summary.added
        );
        Ok(summary)
    }

    // ---- Calls to Google ----

    async fn list(
        &self,
        parts: &Parts,
        settings: &SettingsStore,
    ) -> Result<Vec<BackupFile>, AppError> {
        self.call(
            settings,
            |token| async move { parts.drive.list(&token).await },
        )
        .await
    }

    async fn delete(
        &self,
        parts: &Parts,
        settings: &SettingsStore,
        id: &str,
    ) -> Result<(), AppError> {
        self.call(settings, |token| async move {
            parts.drive.delete(&token, id).await
        })
        .await
    }

    async fn access_token(&self, settings: &SettingsStore) -> Result<Zeroizing<String>, AppError> {
        let parts = self.parts()?;
        let mut cached = self.access.lock().await;
        if let Some(access) = cached.as_ref().filter(|a| a.is_fresh()) {
            return Ok(access.token.clone());
        }
        let refreshed = match self.secret(|s| s.get(REFRESH_TOKEN)).await? {
            Some(refresh) => parts.oauth.refresh(&refresh).await,
            // The credential store was emptied: the same as a sign-in Google ended.
            None => Err(TokenError::Revoked),
        };
        match refreshed {
            Ok(access) => {
                let token = access.token.clone();
                *cached = Some(access);
                Ok(token)
            }
            Err(TokenError::Revoked) => {
                *cached = None;
                // Only the sign-in is over. The passphrase stays: it may be the only copy there is, and without it
                // no backup opens.
                if let Err(e) = self.secret(|s| s.delete(REFRESH_TOKEN)).await {
                    wlog!(Level::Warn, "cloud: could not remove the old sign-in: {e}");
                }
                settings.update_cloud(|c| c.expired = true)?;
                Err(expired())
            }
            Err(TokenError::Failed(e)) => Err(e),
        }
    }

    /// Runs one Drive call with a fresh token, retrying once if Drive says the token is stale.
    async fn call<T, Fut: Future<Output = Result<T, DriveError>>>(
        &self,
        settings: &SettingsStore,
        op: impl Fn(Zeroizing<String>) -> Fut,
    ) -> Result<T, AppError> {
        for _ in 0..2 {
            let token = self.access_token(settings).await?;
            match op(token).await {
                Ok(value) => return Ok(value),
                Err(DriveError::Unauthorized) => *self.access.lock().await = None,
                Err(DriveError::Failed(e)) => return Err(e),
            }
        }
        Err(AppError::Message(
            "Google Drive did not accept the sign-in. Try again, or disconnect and sign in again."
                .into(),
        ))
    }
}

impl Default for Cloud {
    fn default() -> Self {
        Self::new()
    }
}

/// From opening the browser to the tokens, which is what Cancel can stop. The browser tab still waits for its last page.
async fn google_sign_in(
    parts: &Parts,
    stop: &CancellationToken,
) -> Result<(SignedIn, String, Tab), AppError> {
    let cancelled = || AppError::Message("Sign-in was cancelled.".into());
    let loopback = Loopback::bind().await?;
    let redirect = loopback.redirect_uri();
    let pkce = oauth::new_pkce()?;
    let state = oauth::random_token(32)?;
    let url = parts
        .oauth
        .authorization_url(&redirect, &pkce.challenge, &state)?;
    if url.scheme() != "https" || url.host_str() != Some("accounts.google.com") {
        return Err(AppError::Message(
            "Refused to open an unexpected sign-in page.".into(),
        ));
    }
    (parts.open_browser)(url.as_str()).map_err(AppError::Message)?;
    wlog!(Level::Info, "cloud: waiting for Google sign-in");
    let (code, tab) = tokio::select! {
        biased;
        () = stop.cancelled() => return Err(cancelled()),
        arrival = loopback.wait_for_code(&state) => arrival?,
    };
    let exchange = async {
        let signed = parts
            .oauth
            .exchange_code(&code, &pkce.verifier, &redirect)
            .await?;
        match parts.drive.account_email(&signed.access.token).await {
            Ok(email) => Ok((signed, email)),
            Err(DriveError::Unauthorized) => Ok((signed, String::new())),
            Err(DriveError::Failed(e)) => Err(e),
        }
    };
    let signed = tokio::select! {
        biased;
        () = stop.cancelled() => Err(cancelled()),
        signed = exchange => signed,
    };
    match signed {
        Ok((signed, email)) => Ok((signed, email, tab)),
        Err(e) => {
            tab.finish(false).await;
            Err(e)
        }
    }
}

/// Decrypts off the async threads.
async fn open_sealed(
    passphrase: Zeroizing<String>,
    sealed: Vec<u8>,
) -> Result<Result<Zeroizing<Vec<u8>>, OpenError>, AppError> {
    blocking(move || Ok(vault::open(&passphrase, &sealed))).await
}

/// Runs slow or blocking work off the async threads.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|e| AppError::Io(format!("A background task failed: {e}")))?
}

/// This PC's id, made the first time it is needed.
fn device_id(settings: &SettingsStore) -> Result<String, AppError> {
    if let Some(id) = settings.cloud().device {
        return Ok(id);
    }
    let id = oauth::random_token(12)?;
    settings.update_cloud(|c| c.device = Some(id.clone()))?;
    Ok(id)
}

/// The state without a Google account. The id of this PC stays, so its earlier backups are still its own.
fn signed_out(before: &mut CloudSettings) -> CloudSettings {
    CloudSettings {
        device: before.device.take(),
        ..CloudSettings::default()
    }
}

/// The passphrase fits the backups of `set`; `opens` is the one it was tried on.
fn accept(c: &mut CloudSettings, opens: Option<String>, set: u32) {
    c.set = set;
    c.opens = opens;
    c.mismatch = None;
    c.last_error = None;
}

fn opened(verdict: Verdict) -> Option<String> {
    match verdict {
        Verdict::Opens(id) => Some(id),
        Verdict::Refused(_) | Verdict::Untested => None,
    }
}

/// Everything is in Drive. `uploaded` is the new backup, if there is one.
fn backed_up(settings: &SettingsStore, uploaded: Option<String>) -> Result<(), AppError> {
    settings.update_cloud(|c| {
        if uploaded.is_some() {
            c.opens = uploaded;
        }
        c.last_backup = Some(jiff::Timestamp::now().to_string());
        c.last_error = None;
    })?;
    Ok(())
}

fn already_running() -> AppError {
    AppError::Message(
        "Another cloud backup operation is already running. Wait for it to finish.".into(),
    )
}

fn expired() -> AppError {
    AppError::Message(
        "Your Google sign-in has ended. Sign in again to keep backing up. Your passphrase is still saved."
            .into(),
    )
}

fn require_signed_in(settings: &SettingsStore) -> Result<(), AppError> {
    if settings.cloud().account.is_some() {
        Ok(())
    } else {
        Err(AppError::Message("Sign in to Google first.".into()))
    }
}

/// Signed in, and the sign-in still works.
fn require_ready(settings: &SettingsStore) -> Result<(), AppError> {
    require_signed_in(settings)?;
    if settings.cloud().expired {
        Err(expired())
    } else {
        Ok(())
    }
}
