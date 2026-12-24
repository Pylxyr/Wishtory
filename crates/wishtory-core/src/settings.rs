//! Small user settings kept next to the database (`settings.json` in the app data folder):
//! extra folders to search for game installs (which Linux needs because games run inside Wine
//! prefixes that can live anywhere), and the cloud backup switches.
//! SAFETY: the folders are only ever read (see wine.rs and discover.rs). Nothing secret is kept
//! here: the Google sign-in and the backup passphrase live in the operating system's credential store.

use crate::{error::AppError, fsutil, logging::Level};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, RwLock},
};

/// Whether the person can add folders to search: only where games run inside Wine prefixes.
pub const LOCATIONS_SUPPORTED: bool = cfg!(unix);

/// More than this is almost certainly a mistake, and every folder is searched on each refresh.
const MAX_LOCATIONS: usize = 16;
/// A settings file larger than this is not ours.
const MAX_FILE_BYTES: u64 = 64 * 1024;

/// What discovery reads. Set when the app starts and whenever the person changes the list.
static LOCATIONS: RwLock<Vec<PathBuf>> = RwLock::new(Vec::new());

/// The extra folders to search for game installs.
pub fn game_locations() -> Vec<PathBuf> {
    LOCATIONS.read().map_or_default(|l| l.clone())
}

fn publish(locations: &[PathBuf]) {
    if let Ok(mut current) = LOCATIONS.write() {
        *current = locations.to_vec();
    }
}

/// The non-secret cloud backup state. Fields later than 0.8.1 have defaults that fit a file it wrote.
#[derive(Clone, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CloudSettings {
    /// Back up by itself, while the app is open.
    pub auto_backup: bool,
    /// When everything was last known to be backed up, RFC 3339.
    pub last_backup: Option<String>,
    /// The Google account that is connected, for display.
    pub account: Option<String>,
    /// A random id for this PC. It is on every backup made here, and it outlives a sign-out.
    pub device: Option<String>,
    /// Which machine the id was made on (see `cloud/device.rs`). On another one it does not count.
    pub machine: Option<String>,
    /// The set of backups the saved passphrase belongs to. Starting over with a new passphrase begins the next one.
    pub set: u32,
    /// The newest backup the saved passphrase was seen to open.
    pub opens: Option<String>,
    /// Why the saved passphrase may be the wrong one. Nothing is uploaded while this is set.
    pub doubt: Option<Doubt>,
    /// The last backup made here.
    pub uploaded: Option<Uploaded>,
    /// Google ended the sign-in.
    pub expired: bool,
    /// Pulls were saved since the last backup.
    pub pending: bool,
    /// Why the last automatic backup failed.
    pub last_error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Doubt {
    /// The newest backup, which has this id, does not open with it.
    Refused(String),
    /// Another one was typed at sign-in, and no backup could tell which is right.
    Undecided,
}

/// A backup of this PC and a checksum of what is in it, to notice that nothing changed since.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Uploaded {
    pub id: String,
    pub hash: String,
}

/// How game data updates are applied.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogSettings {
    /// Apply a release by itself when it would change no saved pull. A release that would
    /// change any pull always waits for the person, whatever this says.
    #[serde(default = "yes")]
    pub auto_apply: bool,
}

fn yes() -> bool {
    true
}

impl Default for CatalogSettings {
    fn default() -> Self {
        Self { auto_apply: true }
    }
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct SettingsFile {
    #[serde(default)]
    game_locations: Vec<String>,
    #[serde(default)]
    cloud: CloudSettings,
    #[serde(default)]
    catalog: CatalogSettings,
}

/// Only this copy of Wishtory writes the file, so it is read once and remembered.
pub struct SettingsStore {
    path: PathBuf,
    /// `None` until the file could be read. Held while saving, so two saves cannot interleave.
    known: Mutex<Option<SettingsFile>>,
    #[cfg(test)]
    pub(crate) power: fsutil::testkit::Power,
}

impl SettingsStore {
    /// No file means defaults. One that is there but cannot be read right now (a virus scanner or a backup program may
    /// hold it for a moment) is never taken for that: it is read again when it is needed, and nothing is saved until
    /// then, because saving would replace what is in it.
    pub fn open(dir: &Path) -> Self {
        let store = Self {
            path: dir.join("settings.json"),
            known: Mutex::new(None),
            #[cfg(test)]
            power: fsutil::testkit::Power::default(),
        };
        if let Err(e) = store.read(|_| ()) {
            wlog!(Level::Warn, "settings: {e}");
        }
        store
    }

    fn load(&self) -> Result<SettingsFile, AppError> {
        let unreadable = |e: &dyn std::fmt::Display| {
            AppError::Io(format!(
                "Wishtory cannot read its settings, {} ({e}), so nothing was changed. Close programs that may be \
                 using this file, then try again.",
                self.path.display()
            ))
        };
        let file = match fsutil::read_shared_head(&self.path, MAX_FILE_BYTES + 1) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => SettingsFile::default(),
            Err(e) => return Err(unreadable(&e)),
            Ok(bytes) if bytes.len() as u64 > MAX_FILE_BYTES => {
                return Err(unreadable(&"it is far too large"));
            }
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(file) => file,
                // Edited by hand, or cut short. It will not get better, so Wishtory goes on without it, but the person
                // keeps what was in it.
                Err(e) => {
                    let copy = self.path.with_extension("json.damaged");
                    fs::write(&copy, &bytes).map_err(|e| unreadable(&e))?;
                    wlog!(
                        Level::Warn,
                        "settings: the file is damaged ({e}); it was kept as settings.json.damaged"
                    );
                    SettingsFile::default()
                }
            },
        };
        publish(&clean(&file.game_locations));
        Ok(file)
    }

    /// Runs `with` on the settings, reading them first if that did not work yet.
    fn with<T>(
        &self,
        with: impl FnOnce(&mut SettingsFile) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let mut known = self
            .known
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let file = match &mut *known {
            Some(file) => file,
            unknown => unknown.insert(self.load()?),
        };
        with(file)
    }

    fn read<T>(&self, pick: impl FnOnce(&SettingsFile) -> T) -> Result<T, AppError> {
        self.with(|file| Ok(pick(file)))
    }

    /// Changes the settings and saves them, if they did change. When saving fails, they stay as they were.
    fn update<T>(&self, change: impl FnOnce(&mut SettingsFile) -> T) -> Result<T, AppError> {
        self.with(|file| {
            let mut new = file.clone();
            let result = change(&mut new);
            if new != *file {
                #[cfg(test)]
                self.power.save()?;
                fsutil::write_atomic(&self.path, &serde_json::to_vec_pretty(&new)?)?;
                *file = new;
            }
            Ok(result)
        })
    }

    /// The cloud backup state. While the settings cannot be read it says so and names no account.
    pub fn cloud(&self) -> CloudSettings {
        self.read(|file| file.cloud.clone())
            .unwrap_or_else(|e| CloudSettings {
                last_error: Some(e.to_string()),
                ..CloudSettings::default()
            })
    }

    /// Changes the cloud backup state and saves it, if it did change; returns the new state.
    pub fn update_cloud(
        &self,
        change: impl FnOnce(&mut CloudSettings),
    ) -> Result<CloudSettings, AppError> {
        self.update(|file| {
            change(&mut file.cloud);
            file.cloud.clone()
        })
    }

    /// How game data updates are applied. While the settings cannot be read, only when the person says so.
    pub fn catalog(&self) -> CatalogSettings {
        self.read(|file| file.catalog.clone())
            .unwrap_or(CatalogSettings { auto_apply: false })
    }

    pub fn set_catalog_auto_apply(&self, auto_apply: bool) -> Result<CatalogSettings, AppError> {
        self.update(|file| {
            file.catalog.auto_apply = auto_apply;
            file.catalog.clone()
        })
    }

    /// The saved extra folders, as text for the interface.
    pub fn game_locations(&self) -> Result<Vec<String>, AppError> {
        self.read(|file| as_text(&clean(&file.game_locations)))
    }

    /// Those of `requested` that are not saved yet. The others may stay even if their disk is not there right now.
    pub fn new_locations(&self, requested: &[String]) -> Result<Vec<PathBuf>, AppError> {
        let saved = self.read(|file| clean(&file.game_locations))?;
        let mut new = clean(requested);
        new.retain(|path| !saved.contains(path));
        Ok(new)
    }

    /// Replaces the extra folders. Whether the new ones exist is for the caller to find out ([`must_be_folders`]): it
    /// can take long, and nothing else may wait for it.
    pub fn set_game_locations(&self, requested: &[String]) -> Result<Vec<String>, AppError> {
        // On Windows games are found without help. There, a look at a folder like `\\host\share` would sign in to
        // that host with the person's Windows account, so none may ever get this far.
        if !LOCATIONS_SUPPORTED {
            return Err(AppError::Message(
                "Wishtory finds your games by itself on Windows, so there are no folders to add."
                    .into(),
            ));
        }
        let wanted = clean(requested);
        let saved = self.update(|file| {
            file.game_locations = as_text(&wanted);
            file.game_locations.clone()
        })?;
        publish(&wanted);
        Ok(saved)
    }
}

/// Looks at folders the person wants to add. May take as long as a network drive takes to answer.
pub fn must_be_folders(paths: &[PathBuf]) -> Result<(), AppError> {
    if !LOCATIONS_SUPPORTED {
        return Ok(()); // see `set_game_locations`
    }
    match paths.iter().find(|path| !path.is_dir()) {
        None => Ok(()),
        Some(path) => Err(AppError::Message(format!(
            "{} is not an existing folder. Check it, then add it again.",
            path.display()
        ))),
    }
}

fn as_text(paths: &[PathBuf]) -> Vec<String> {
    paths
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}

/// Keeps absolute, non-empty paths once each (in order), at most `MAX_LOCATIONS`.
fn clean(raw: &[String]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for text in raw {
        let text = text.trim();
        if text.is_empty() || text.contains('\0') {
            continue;
        }
        let path = PathBuf::from(text);
        if path.is_absolute() && !out.contains(&path) && out.len() < MAX_LOCATIONS {
            out.push(path);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsutil::testkit::Scratch;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQ: AtomicU64 = AtomicU64::new(0);

    fn scratch() -> PathBuf {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("wishtory-settings-test-{}-{n}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[cfg(unix)]
    #[test]
    fn clean_keeps_absolute_paths_once_and_caps_the_list() {
        let many: Vec<String> = (0..40).map(|i| format!("/games/{i}")).collect();
        assert_eq!(clean(&many).len(), MAX_LOCATIONS);
        let cleaned = clean(&[
            " /a ".into(),
            "/a".into(),
            "relative/b".into(),
            String::new(),
            "/c\0d".into(),
            "/e".into(),
        ]);
        assert_eq!(cleaned, vec![PathBuf::from("/a"), PathBuf::from("/e")]);
    }

    #[cfg(unix)]
    #[test]
    fn folders_are_saved_and_only_existing_ones_can_be_added() {
        let dir = scratch();
        let folder = dir.join("Games");
        fs::create_dir_all(&folder).unwrap();
        let store = SettingsStore::open(&dir);
        assert!(store.game_locations().unwrap().is_empty());
        let wanted = [folder.to_string_lossy().into_owned()];
        assert_eq!(
            store.new_locations(&wanted).unwrap(),
            std::slice::from_ref(&folder)
        );
        let saved = store.set_game_locations(&wanted).unwrap();
        assert_eq!(saved, wanted);
        assert!(store.new_locations(&wanted).unwrap().is_empty());
        assert_eq!(game_locations(), vec![folder.clone()]);
        // A new store reads the same file back, as after a restart.
        let again = SettingsStore::open(&dir);
        assert_eq!(again.game_locations().unwrap(), saved);
        // Only folders that are there can be added. One that was saved earlier is not looked at again, so it stays
        // when its disk is not mounted.
        assert!(must_be_folders(&[folder]).is_ok());
        let error = must_be_folders(&["/definitely/not/here".into()]).unwrap_err();
        assert!(
            error.to_string().contains("not an existing folder"),
            "{error}"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn on_windows_no_folder_can_be_added() {
        // Looking at this one would sign in to the host with the person's Windows account.
        let dir = scratch();
        let store = SettingsStore::open(&dir);
        let share = [r"\\host\share".to_string()];
        assert!(store.set_game_locations(&share).is_err());
        assert!(store.game_locations().unwrap().is_empty());
        assert!(!dir.join("settings.json").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_sections_do_not_overwrite_each_other() {
        let dir = scratch();
        let store = SettingsStore::open(&dir);
        assert_eq!(store.cloud(), CloudSettings::default());
        store
            .update_cloud(|c| {
                c.auto_backup = true;
                c.account = Some("me@example.com".into());
            })
            .unwrap();
        store.set_catalog_auto_apply(false).unwrap();
        let again = SettingsStore::open(&dir);
        assert!(!again.catalog().auto_apply);
        assert!(again.cloud().auto_backup);
        assert_eq!(again.cloud().account.as_deref(), Some("me@example.com"));
        // An older settings file without a `cloud` section still loads.
        fs::write(dir.join("settings.json"), br#"{"game_locations":[]}"#).unwrap();
        assert_eq!(SettingsStore::open(&dir).cloud(), CloudSettings::default());
        let _ = fs::remove_dir_all(&dir);
    }

    /// Saved settings, and how the file looked then.
    fn saved(dir: &Path) -> Vec<u8> {
        let store = SettingsStore::open(dir);
        store
            .update_cloud(|c| {
                c.auto_backup = true;
                c.account = Some("me@example.com".into());
            })
            .unwrap();
        store.set_catalog_auto_apply(false).unwrap();
        fs::read(dir.join("settings.json")).unwrap()
    }

    /// Nothing may be saved while the settings are unknown, and as soon as they can be read they are all there again.
    fn refuses_to_save(store: &SettingsStore) {
        let error = store.update_cloud(|c| c.pending = true).unwrap_err();
        assert!(error.to_string().contains("try again"), "{error}");
        assert!(store.set_catalog_auto_apply(true).is_err());
        assert!(store.set_game_locations(&[]).is_err());
        assert!(store.game_locations().is_err());
        // Nobody knows whether the person switched this off.
        assert!(!store.catalog().auto_apply);
        assert!(store.cloud().last_error.is_some());
    }

    #[test]
    fn a_file_that_cannot_be_read_is_never_replaced() {
        let dir = Scratch::new("settings-unreadable");
        let path = dir.join("settings.json");
        let good = saved(&dir);
        let mut large = good.clone();
        large.resize(usize::try_from(MAX_FILE_BYTES + 1).unwrap(), b' ');
        fs::write(&path, &large).unwrap();
        let store = SettingsStore::open(&dir);
        refuses_to_save(&store);
        assert_eq!(fs::read(&path).unwrap(), large);
        fs::write(&path, &good).unwrap();
        assert_eq!(store.cloud().account.as_deref(), Some("me@example.com"));
        assert!(!store.catalog().auto_apply);
        assert!(store.update_cloud(|c| c.pending = true).is_ok());
    }

    /// What a virus scanner or a program that copies the folder does for a moment.
    #[cfg(windows)]
    #[test]
    fn a_file_another_program_holds_is_never_replaced() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = Scratch::new("settings-held");
        let path = dir.join("settings.json");
        let good = saved(&dir);
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&path)
            .unwrap();
        let store = SettingsStore::open(&dir);
        refuses_to_save(&store);
        drop(held);
        assert_eq!(fs::read(&path).unwrap(), good);
        assert_eq!(store.cloud().account.as_deref(), Some("me@example.com"));
    }

    #[test]
    fn once_read_the_settings_do_not_depend_on_the_file() {
        let dir = Scratch::new("settings-known");
        saved(&dir);
        let store = SettingsStore::open(&dir);
        fs::write(dir.join("settings.json"), b"").unwrap();
        store.update_cloud(|c| c.pending = true).unwrap();
        let again = SettingsStore::open(&dir).cloud();
        assert!(again.pending && again.auto_backup);
    }

    #[test]
    fn a_damaged_file_means_defaults() {
        let dir = Scratch::new("settings-damaged");
        fs::write(dir.join("settings.json"), b"{ not json").unwrap();
        let store = SettingsStore::open(&dir);
        assert_eq!(store.cloud(), CloudSettings::default());
        assert!(store.catalog().auto_apply);
    }

    #[test]
    fn saving_over_a_damaged_file_keeps_a_copy_of_it() {
        let dir = scratch();
        fs::write(dir.join("settings.json"), b"{ not json").unwrap();
        let store = SettingsStore::open(&dir);
        store.set_catalog_auto_apply(true).unwrap();
        assert_eq!(
            fs::read(dir.join("settings.json.damaged")).unwrap(),
            b"{ not json"
        );
        assert!(store.catalog().auto_apply);
        // A healthy file is never copied.
        let healthy = scratch();
        let store = SettingsStore::open(&healthy);
        store.set_catalog_auto_apply(true).unwrap();
        store.set_catalog_auto_apply(false).unwrap();
        assert!(!healthy.join("settings.json.damaged").exists());
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&healthy);
    }

    #[test]
    fn no_temporary_file_is_left_behind() {
        let dir = scratch();
        let store = SettingsStore::open(&dir);
        store.set_catalog_auto_apply(false).unwrap();
        let names: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["settings.json".to_string()]);
        let _ = fs::remove_dir_all(&dir);
    }
}
