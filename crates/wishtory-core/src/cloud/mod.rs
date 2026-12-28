//! Cloud backup to the person's own Google Drive: sign in once, then back up and restore.
//!
//! What this is built around, in order of importance:
//!
//! 1. **A backup is never lost quietly.** Every PC only ever tidies the backups it made itself, and never one that
//!    holds more pulls than all newer ones ([`retention`]). Nothing is uploaded under a passphrase that was not seen
//!    to open the newest backup. The passphrase saved on this PC may be the only copy, so it is only replaced by one
//!    that opened a backup, or when the person says so.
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
//!
//! **Stopping half-way.** The settings and the credential store are two places, and the app can be closed between two
//! saves. So whatever is about to change is first marked as unknown in the settings; then the next backup finds out by
//! itself what is true.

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
    ops,
    place::Place,
    schedule,
    settings::{CloudSettings, Doubt, SettingsStore, Uploaded},
    uigf::{self, ImportSummary},
};
use drive::{BackupFile, Drive, DriveError, Origin};
use oauth::{Access, Credentials, Endpoints, Loopback, OAuth, SignedIn, Tab, TokenError};
use secrets::{OsKeyring, PASSPHRASE, REFRESH_TOKEN, SecretStore};
use serde::Serialize;
use std::sync::{
    Arc, PoisonError,
    atomic::{AtomicU64, Ordering},
};
use tokio::sync::{Mutex, MutexGuard};
use vault::OpenError;
use zeroize::Zeroizing;

/// Check the actual sizes in both directions before an upload can displace an older backup.
fn check_backup_size(bytes: usize, limit: usize) -> Result<(), AppError> {
    if bytes > limit {
        return Err(AppError::Io(
            "This history is too large to restore from the cloud. Nothing was uploaded. Use Export all history to keep a local copy.".into(),
        ));
    }
    Ok(())
}

/// A backup file larger than this is refused (a full three-game history is a few MB at most).
const MAX_BACKUP_BYTES: usize = 64 * 1024 * 1024;
/// Without new pulls, the automatic backup looks again after this many seconds.
const AUTO_INTERVAL: i64 = 24 * 60 * 60;
/// A newest backup that cannot be read at all (made by a newer Wishtory, or damaged) says nothing about the
/// passphrase. Then the one before it is asked, up to this many.
const MAX_CHECKED: usize = 3;
/// Shown for an account that does not tell its address.
const UNNAMED_ACCOUNT: &str = "Google account";

/// `ready`: backups work. `expired`: Google ended the sign-in; the passphrase is kept, sign in again.
/// `passphrase_mismatch`: the newest backup does not open with the saved passphrase; nothing is uploaded until it is
/// settled. `passphrase_undecided`: at sign-in another passphrase was typed than the one saved on this PC, and no
/// backup could tell which is right; nothing is uploaded until the person chooses. `cloud_set_passphrase` with an empty
/// passphrase keeps the saved one, with `start_over` it takes the new one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum CloudState {
    SignedOut,
    Ready,
    Expired,
    PassphraseMismatch,
    PassphraseUndecided,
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
    NoBackup,
    /// There are backups, but none of the newest can be read at all. `newer`: because a later Wishtory made them.
    Unreadable {
        newer: bool,
    },
}

pub struct Cloud {
    parts: Option<Parts>,
    secrets: Arc<dyn SecretStore>,
    /// The short-lived Drive token, kept in memory only.
    access: Mutex<Option<Access>>,
    /// One backup, restore or sign-in at a time.
    busy: Mutex<()>,
    /// Stops what is running. It stays set once used, so a Cancel that comes while nothing is listening (the browser
    /// is just being opened) still counts.
    running: std::sync::Mutex<Option<CancellationToken>>,
    /// Counts how often pulls were saved, to notice when that happens during a backup.
    changes: AtomicU64,
    /// What this machine is recognized by.
    machine: String,
}

/// Held while something runs, so nothing else starts and Cancel knows what it means.
struct Running<'a> {
    cloud: &'a Cloud,
    stop: CancellationToken,
    _busy: MutexGuard<'a, ()>,
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        *self
            .cloud
            .running
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;
    }
}

impl Cloud {
    /// The real service. Without a Google client ID in this build it is present but unavailable.
    pub fn new(place: &Place) -> Self {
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
        let service = place.id();
        // A copy with a data folder of its own counts as another PC: the two must not tidy each other's backups.
        let machine = if place.is_separate() {
            format!("{} {service}", device::machine())
        } else {
            device::machine()
        };
        Self::with(parts, Arc::new(OsKeyring { service }), machine)
    }

    fn with(parts: Option<Parts>, secrets: Arc<dyn SecretStore>, machine: String) -> Self {
        Self {
            parts,
            secrets,
            access: Mutex::new(None),
            busy: Mutex::new(()),
            running: std::sync::Mutex::new(None),
            changes: AtomicU64::new(0),
            machine,
        }
    }

    fn begin(&self) -> Result<Running<'_>, AppError> {
        let busy = self.busy.try_lock().map_err(|_| {
            AppError::Message(
                "Another cloud backup operation is already running. Wait for it to finish.".into(),
            )
        })?;
        let stop = CancellationToken::new();
        *self.running.lock().unwrap_or_else(PoisonError::into_inner) = Some(stop.clone());
        Ok(Running {
            cloud: self,
            stop,
            _busy: busy,
        })
    }

    /// Stops what is running: a sign-in that waits for the browser, a backup, a restore. What was saved or uploaded
    /// before stays.
    pub fn cancel(&self) {
        let running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(stop) = running.as_ref() {
            stop.cancel();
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
        } else {
            match saved.doubt {
                Some(Doubt::Undecided) => CloudState::PassphraseUndecided,
                Some(Doubt::Refused(_)) => CloudState::PassphraseMismatch,
                None => CloudState::Ready,
            }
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

    /// Saves a passphrase as the one of the backups in `set`; `opens` is the backup it was seen to open.
    ///
    /// The settings must never vouch for a passphrase that is not (or no longer) there. So they first forget what they
    /// know: if the app stops before the end, the next backup tries whichever passphrase is saved then.
    async fn adopt(
        &self,
        settings: &SettingsStore,
        passphrase: Zeroizing<String>,
        opens: Option<String>,
        set: u32,
    ) -> Result<(), AppError> {
        settings.update_cloud(|c| {
            c.opens = None;
            c.doubt = None;
            // A set that has no backup yet would not be checked.
            c.set = c.set.min(set);
        })?;
        self.save_secret(PASSPHRASE, passphrase).await?;
        settings.update_cloud(|c| accept(c, opens, set))?;
        Ok(())
    }

    // ---- Signing in and out ----

    /// Opens Google's sign-in page in the browser, waits for the person to finish, and tries the passphrase on the
    /// newest backup. One that does not open it leaves the person signed in, in the state that asks for the right one.
    ///
    /// An empty `passphrase` means: the one saved on this PC. A different one only replaces it if it opens the newest
    /// backup, because the saved one may be the only copy. When no backup can tell, the person is asked
    /// ([`CloudState::PassphraseUndecided`]).
    pub async fn sign_in(
        &self,
        settings: &SettingsStore,
        passphrase: String,
    ) -> Result<CloudStatus, AppError> {
        let given = Zeroizing::new(passphrase);
        let parts = self.parts()?;
        let running = self.begin()?;
        // Also when the settings name no account: they may have been lost.
        let saved = self.secret(|s| s.get(PASSPHRASE)).await?;
        let given = match &saved {
            Some(saved) if given.is_empty() => saved.clone(),
            _ => given,
        };
        // A weak one is refused before anything is opened.
        vault::validate_passphrase(&given)?;

        let (signed, email, tab) = google_sign_in(parts, &running.stop).await?;
        // From here to the end the new sign-in is there but the settings still speak of the old one. Should the app
        // stop in between, it asks to sign in again instead of backing up to one account under the name of the other.
        let connected = async {
            settings.update_cloud(|c| c.expired = c.account.is_some())?;
            self.save_secret(REFRESH_TOKEN, signed.refresh_token).await
        }
        .await;
        tab.finish(connected.is_ok()).await;
        connected?;
        *self.access.lock().await = Some(signed.access);

        // A check that fails does not undo the sign-in: it is repeated before every upload.
        let checked = self.check(settings, &given).await;
        let differs = saved.as_ref().is_some_and(|saved| *saved != given);
        let kept = differs && matches!(checked, Ok((Verdict::Refused(_), _)));
        let undecided = differs && !kept && !matches!(checked, Ok((Verdict::Opens(_), _)));
        if (saved.is_none() || differs)
            && !kept
            && !undecided
            && let Err(e) = self.adopt(settings, given, None, 0).await
        {
            if saved.is_none() {
                // Both secrets or neither: a half-saved sign-in would fail later in confusing ways.
                *self.access.lock().await = None;
                let _ = self.secret(|s| s.delete(REFRESH_TOKEN)).await;
            }
            return Err(e);
        }
        let account = if email.is_empty() {
            UNNAMED_ACCOUNT.to_string()
        } else {
            email
        };
        settings.update_cloud(|c| {
            if c.account.as_ref() != Some(&account) {
                // Another account has other backups; nothing known about the last one holds.
                let unnamed =
                    [c.account.as_deref(), Some(&account)].contains(&Some(UNNAMED_ACCOUNT));
                let auto_backup = c.auto_backup && unnamed;
                *c = signed_out(c);
                // One that does not say its name is most likely the same one.
                c.auto_backup = auto_backup;
            }
            c.account = Some(account);
            c.expired = false;
            c.last_error = None;
            c.doubt.take_if(|doubt| *doubt == Doubt::Undecided);
            match &checked {
                _ if kept => {}
                _ if undecided => c.doubt = Some(Doubt::Undecided),
                Ok((Verdict::Refused(id), _)) => c.doubt = Some(Doubt::Refused(id.clone())),
                Ok((Verdict::Opens(id), set)) => accept(c, Some(id.clone()), *set),
                Ok((_, set)) => accept(c, None, *set),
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
                "You are signed in, but the passphrase you typed was not accepted, because it does not open your \
                 newest backup. Wishtory kept the passphrase that was saved on this PC."
                    .into(),
            ));
        }
        Ok(self.status(settings))
    }

    /// Changes the passphrase saved on this PC.
    ///
    /// Without `start_over` it must open the newest backup; an empty one means the one that is saved. With it, the
    /// backups there are stay as they are (the old passphrase still opens them) and the next backup begins a new set
    /// under this one. `start_over` is also the person's yes to give up the saved passphrase when no backup can tell
    /// which one is right.
    pub async fn set_passphrase(
        &self,
        settings: &SettingsStore,
        passphrase: String,
        start_over: bool,
    ) -> Result<CloudStatus, AppError> {
        let given = Zeroizing::new(passphrase);
        let parts = self.parts()?;
        require_ready(settings)?;
        let _running = self.begin()?;
        let saved = self.secret(|s| s.get(PASSPHRASE)).await?;
        let given = match &saved {
            Some(saved) if given.is_empty() && !start_over => saved.clone(),
            _ => given,
        };
        vault::validate_passphrase(&given)?;
        if start_over {
            let files = self.list(parts, settings).await?;
            let next = files.iter().map(BackupFile::set).max().map_or(0, |n| n + 1);
            settings.update_cloud(|c| c.pending = true)?;
            self.adopt(settings, given, None, next).await?;
            wlog!(Level::Info, "cloud: a new set of backups begins ({next})");
            return Ok(self.status(settings));
        }
        let (verdict, set) = self.check(settings, &given).await?;
        let differs = saved.is_some_and(|saved| saved != given);
        match verdict {
            Verdict::Refused(_) => {
                return Err(AppError::Message(
                    "That passphrase does not open your newest backup. Check it and try again, or start over with \
                     a new passphrase: your old backups stay, and the old passphrase still opens them."
                        .into(),
                ));
            }
            Verdict::Unreadable { newer } if differs => return Err(unreadable(newer)),
            Verdict::NoBackup if differs => {
                return Err(AppError::Message(
                    "Another passphrase is saved on this PC, and there is no backup in your Drive to try this one \
                     on, so nothing was changed. Keep the saved one, or start over with the new one."
                        .into(),
                ));
            }
            _ => self.adopt(settings, given, opened(verdict), set).await?,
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
        let _running = self.begin()?;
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
        let _running = self.begin()?;
        match self.back_up(db, catalog, settings).await? {
            Outcome::Uploaded(file) | Outcome::Unchanged(file) => {
                Ok(shown(file, self.own_id(settings).as_deref()))
            }
            Outcome::NoHistory => Err(AppError::Message(
                "There is no wish history to back up yet. Refresh from the game or import a file first."
                    .into(),
            )),
        }
    }

    /// Remembers that pulls were saved, so the next automatic backup does not wait for tomorrow.
    pub fn history_changed(&self, settings: &SettingsStore) {
        self.changes.fetch_add(1, Ordering::SeqCst);
        if let Err(e) = settings.update_cloud(|c| c.pending = c.account.is_some()) {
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
        let Ok(_running) = self.begin() else {
            return Ok(None);
        };
        match self.back_up(db, catalog, settings).await {
            Ok(Outcome::Uploaded(file)) => Ok(Some(shown(file, self.own_id(settings).as_deref()))),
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
        if settings.cloud().doubt == Some(Doubt::Undecided) {
            return Err(AppError::Message(
                "Nothing was uploaded, because the passphrase you typed at sign-in is not the one saved on this PC. \
                 Choose which one to use in Settings, then back up again."
                    .into(),
            ));
        }
        let changes = self.changes.load(Ordering::SeqCst);
        let outcome = self.back_up_history(db, catalog, settings).await?;
        // Only now that everything is in Drive, and not when more pulls were saved meanwhile. Asked under the lock of
        // the settings, so a save that comes right now is not overlooked.
        settings.update_cloud(|c| {
            if self.changes.load(Ordering::SeqCst) == changes {
                c.pending = false;
            }
        })?;
        Ok(outcome)
    }

    async fn back_up_history(
        &self,
        db: &Db,
        catalog: &CatalogStore,
        settings: &SettingsStore,
    ) -> Result<Outcome, AppError> {
        let parts = self.parts()?;
        let passphrase = self.passphrase().await?;
        let device = self.make_id(settings)?;
        let catalog = catalog.current();
        let history = db
            .run(move |db| {
                if db.list_accounts()?.is_empty() {
                    return Ok(None);
                }
                let text = Zeroizing::new(uigf::export_backup(db, &catalog)?);
                check_backup_size(text.len(), vault::MAX_UNPACKED_BYTES)?;
                let content = content::measure(&text)?;
                Ok(Some((text, content)))
            })
            .await?;
        let Some((text, content)) = history else {
            return Ok(Outcome::NoHistory);
        };

        let mut files = self.list(parts, settings).await?;
        let set = self.settle(parts, settings, &files, &passphrase).await?;
        let newest_here = files.iter().find(|f| {
            f.origin
                .as_ref()
                .is_some_and(|o| o.device == device && o.set == set)
        });
        let last = settings.cloud().uploaded;
        if let (Some(same), Some(last)) = (newest_here, last)
            && last.id == same.id
            && last.hash == content.hash
        {
            wlog!(
                Level::Info,
                "cloud: nothing changed since the newest backup"
            );
            backed_up(settings, None)?;
            return Ok(Outcome::Unchanged(same.clone()));
        }

        // Hashing the passphrase is deliberately slow and memory-hungry: not on the async runtime.
        let sealed = blocking(move || vault::seal(&passphrase, text.as_bytes())).await?;
        check_backup_size(sealed.len(), MAX_BACKUP_BYTES)?;
        let name = drive::backup_name(jiff::Timestamp::now());
        let origin = Origin {
            device: device.clone(),
            device_name: device::name(),
            set,
            pulls: Some(content.pulls),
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
        let uploaded = Uploaded {
            id: file.id.clone(),
            hash: content.hash,
        };
        backed_up(settings, Some(uploaded))?;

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
        let refused = match saved.doubt {
            Some(Doubt::Refused(id)) => Some(id),
            _ => None,
        };
        // Seen before, usually because this PC made it.
        if newest.is_some()
            && refused.is_none()
            && saved.set == in_use
            && saved.opens.as_deref() == newest
        {
            return Ok(in_use);
        }
        let verdict = match refused {
            Some(id) if newest == Some(id.as_str()) => Verdict::Refused(id),
            _ => self.judge(parts, settings, files, passphrase).await?,
        };
        match &verdict {
            Verdict::Refused(id) => {
                settings.update_cloud(|c| c.doubt = Some(Doubt::Refused(id.clone())))?;
                return Err(AppError::Message(
                    "Your newest backup does not open with the passphrase saved on this PC, so nothing was uploaded. \
                     Enter the right passphrase in Settings, or start over with a new one."
                        .into(),
                ));
            }
            // Uploading anyway could put a second passphrase among them, and nobody would notice.
            Verdict::Unreadable { newer } => return Err(unreadable(*newer)),
            Verdict::Opens(_) | Verdict::NoBackup => {}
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
        let mut verdict = Verdict::NoBackup;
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
                Err(e) => {
                    let newer = matches!(e, OpenError::Newer)
                        || matches!(verdict, Verdict::Unreadable { newer: true });
                    verdict = Verdict::Unreadable { newer };
                    let e = AppError::from(e);
                    wlog!(Level::Warn, "cloud: a backup could not be read: {e}");
                }
            }
        }
        Ok(verdict)
    }

    /// The backups in Drive, newest first.
    pub async fn list_backups(
        &self,
        settings: &SettingsStore,
    ) -> Result<Vec<CloudBackup>, AppError> {
        let parts = self.parts()?;
        require_ready(settings)?;
        let files = self.list(parts, settings).await?;
        let device = self.own_id(settings);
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
        let given = passphrase.map(Zeroizing::new);
        let parts = self.parts()?;
        require_ready(settings)?;
        let _running = self.begin()?;
        let passphrase = match given {
            Some(given) => given,
            None => self.passphrase().await?,
        };
        let sealed = self
            .call(settings, |token| {
                let id = &id;
                async move { parts.drive.download(&token, id, MAX_BACKUP_BYTES).await }
            })
            .await?;
        let mut plain = open_sealed(passphrase, sealed).await??;
        let text = String::from_utf8(std::mem::take(&mut *plain))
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

    /// The id of this PC, if it already made a backup.
    fn own_id(&self, settings: &SettingsStore) -> Option<String> {
        let saved = settings.cloud();
        saved
            .device
            .filter(|id| saved.machine.as_deref() == Some(&device::sign(id, &self.machine)))
    }

    /// The id of this PC, made when it is needed for the first time, or when the settings came here from another
    /// machine. It is saved before anything carries it.
    fn make_id(&self, settings: &SettingsStore) -> Result<String, AppError> {
        if let Some(id) = self.own_id(settings) {
            return Ok(id);
        }
        let id = oauth::random_token(12)?;
        let machine = device::sign(&id, &self.machine);
        settings.update_cloud(|c| {
            c.device = Some(id.clone());
            c.machine = Some(machine);
        })?;
        Ok(id)
    }

    /// Runs one Drive call with a fresh token, retrying once if Drive says the token is stale. Cancel stops it.
    async fn call<T, Fut: Future<Output = Result<T, DriveError>>>(
        &self,
        settings: &SettingsStore,
        op: impl Fn(Zeroizing<String>) -> Fut,
    ) -> Result<T, AppError> {
        let stop = self
            .running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .unwrap_or_default();
        for _ in 0..2 {
            let attempt = async {
                let token = self.access_token(settings).await?;
                Ok::<_, AppError>(op(token).await)
            };
            let done = tokio::select! {
                biased;
                () = stop.cancelled() => {
                    return Err(AppError::Message(
                        "This was stopped before it was done. You can start it again at any time.".into(),
                    ));
                }
                done = attempt => done?,
            };
            match done {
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
        .map_err(|_| AppError::Fault(""))?
}

/// The state without a Google account. The id of this PC stays, so its earlier backups are still its own.
fn signed_out(before: &mut CloudSettings) -> CloudSettings {
    CloudSettings {
        device: before.device.take(),
        machine: before.machine.take(),
        ..CloudSettings::default()
    }
}

/// The passphrase fits the backups of `set`; `opens` is the one it was tried on.
fn accept(c: &mut CloudSettings, opens: Option<String>, set: u32) {
    c.set = set;
    c.opens = opens;
    c.doubt = None;
    c.last_error = None;
}

fn opened(verdict: Verdict) -> Option<String> {
    match verdict {
        Verdict::Opens(id) => Some(id),
        Verdict::Refused(_) | Verdict::NoBackup | Verdict::Unreadable { .. } => None,
    }
}

/// Everything is in Drive. `uploaded` is the new backup, if there is one.
fn backed_up(settings: &SettingsStore, uploaded: Option<Uploaded>) -> Result<(), AppError> {
    settings.update_cloud(|c| {
        if let Some(uploaded) = uploaded {
            c.opens = Some(uploaded.id.clone());
            c.uploaded = Some(uploaded);
        }
        c.last_backup = Some(jiff::Timestamp::now().to_string());
        c.last_error = None;
    })?;
    Ok(())
}

/// There are backups, but none that could tell whether a passphrase is right.
fn unreadable(newer: bool) -> AppError {
    AppError::Message(
        if newer {
            "Your newest backups were made by a newer Wishtory than this one, so it cannot check the passphrase, and \
             nothing was uploaded. Update Wishtory on this PC, then try again."
        } else {
            "Your newest backups are damaged and cannot be read, so Wishtory cannot check the passphrase, and nothing \
             was uploaded. To go on, start over with a new passphrase in Settings. The old backups stay."
        }
        .into(),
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
