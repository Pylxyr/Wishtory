//! Where this copy of Wishtory keeps its things.
//!
//! An installed Wishtory uses the folders the system has for that, the same ones since the first release. A copy with
//! a data folder of its own keeps everything in it, and nothing it does reaches the installed one: not the history, not
//! the saved sign-in, and it can run at the same time. That is what a debug build does, and any build when
//! [`DATA_DIR`] names a folder.

use crate::error::AppError;
use ring::digest::{SHA256, digest};
use std::{
    env,
    ffi::OsString,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf, absolute},
};

/// The identifier of Wishtory's data folder and of its entries in the system's password storage. It has not changed
/// since the first release, so a person's saved history, cached catalog and settings are found again after every
/// update.
pub const APP_ID: &str = "app.wishtory.desktop";
/// The environment variable that names another data folder.
pub const DATA_DIR: &str = "WISHTORY_DATA_DIR";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    data: PathBuf,
    /// What tells a folder of its own from every other one; `None` for the installed Wishtory.
    own: Option<String>,
}

impl Place {
    /// The place of the running app.
    pub fn find() -> Result<Self, AppError> {
        let debug = cfg!(debug_assertions);
        Self::pick(env::var_os(DATA_DIR), debug, dirs::data_dir())
    }

    /// `usual` is where the system keeps the data of apps.
    fn pick(
        wanted: Option<OsString>,
        debug: bool,
        usual: Option<PathBuf>,
    ) -> Result<Self, AppError> {
        let wanted = wanted.filter(|wanted| !wanted.is_empty());
        // Whoever named a folder gets it, whatever the system knows.
        let usual = usual.or_else(|| wanted.is_some().then(PathBuf::new));
        let usual = usual.ok_or_else(|| {
            AppError::Io("Could not find a place to keep Wishtory's data.".into())
        })?;
        Ok(Self::choose(wanted, debug, &usual.join(APP_ID)))
    }

    fn choose(wanted: Option<OsString>, debug: bool, installed: &Path) -> Self {
        let data = match wanted {
            // Never the installed folder instead: whoever set this counts on it. A folder that cannot be used is
            // reported when the history is opened.
            Some(wanted) => absolute(&wanted).unwrap_or_else(|_| wanted.into()),
            None if debug => installed.with_file_name(format!("{APP_ID}.dev")),
            None => installed.to_path_buf(),
        };
        Self::compared(&data, installed)
    }

    /// The place whose data folder is `data`.
    pub fn of(data: &Path) -> Self {
        let installed = dirs::data_dir().unwrap_or_default().join(APP_ID);
        Self::compared(data, &installed)
    }

    fn compared(data: &Path, installed: &Path) -> Self {
        // Two spellings of one folder are one place.
        let same = |path: &Path| fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let _ = fs::create_dir_all(data);
        let folder = same(data);
        let own = (folder != same(installed)).then(|| {
            let hash = digest(&SHA256, folder.as_os_str().as_encoded_bytes());
            // A part of a D-Bus name must not begin with a digit.
            hash.as_ref()[..6]
                .iter()
                .fold(String::from("x"), |mut id, byte| {
                    let _ = write!(id, "{byte:02x}");
                    id
                })
        });
        Self {
            data: data.to_path_buf(),
            own,
        }
    }

    /// The history, the settings, the saved game data and the safety copies.
    pub fn data(&self) -> &Path {
        &self.data
    }

    /// Whether this is not the place of the installed Wishtory.
    pub fn is_separate(&self) -> bool {
        self.own.is_some()
    }

    /// What the system knows this copy by: the entries in its password storage, and the sign that it already runs.
    pub fn id(&self) -> String {
        match &self.own {
            Some(own) => format!("{APP_ID}.{own}"),
            None => APP_ID.into(),
        }
    }

    /// Pictures, which can all be downloaded again: `%LOCALAPPDATA%\app.wishtory.desktop\pictures` on Windows and
    /// `~/.cache/app.wishtory.desktop/pictures` on Linux.
    pub fn pictures(&self) -> PathBuf {
        let root = if self.is_separate() {
            self.data.clone()
        } else {
            dirs::cache_dir().unwrap_or_else(env::temp_dir).join(APP_ID)
        };
        root.join("pictures")
    }

    /// What the window keeps for itself: its size and place, and the web view's data. `None` stands for the folders
    /// the system has for that.
    pub fn window(&self) -> Option<PathBuf> {
        self.is_separate().then(|| self.data.join("window"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsutil::testkit::Scratch;

    fn choose(wanted: Option<&Path>, debug: bool, installed: &Path) -> Place {
        Place::choose(wanted.map(Into::into), debug, installed)
    }

    #[test]
    fn an_installed_wishtory_finds_what_it_always_had() {
        let system = Scratch::new("place-installed");
        let installed = system.join(APP_ID);
        for place in [
            choose(None, false, &installed),
            // Named on purpose, in another spelling and by a debug build: still the same data, sign-in and all.
            choose(
                Some(&system.join("a").join("..").join(APP_ID)),
                false,
                &installed,
            ),
            choose(Some(&installed), true, &installed),
        ] {
            assert_eq!(place.id(), "app.wishtory.desktop");
            assert_eq!(place.window(), None);
            assert!(!place.is_separate() && !place.pictures().starts_with(place.data()));
        }
        assert_eq!(choose(None, false, &installed).data(), installed);
        // Set to nothing is not set.
        let system = Some(system.to_path_buf());
        let place = Place::pick(Some(OsString::new()), false, system).unwrap();
        assert_eq!(place.data(), installed);
        assert!(!place.is_separate());
    }

    #[test]
    fn a_folder_of_its_own_holds_everything_and_is_told_from_every_other() {
        let system = Scratch::new("place-own");
        let installed = system.join(APP_ID);
        let places = [
            choose(None, true, &installed),
            choose(Some(&system.join("test one")), false, &installed),
            choose(Some(&system.join("test two")), true, &installed),
        ];
        assert_eq!(
            places[0].data(),
            system.join("app.wishtory.desktop.dev"),
            "a debug build"
        );
        assert_eq!(places[1].data(), system.join("test one"));
        for place in &places {
            assert!(place.is_separate());
            for inside in [place.pictures(), place.window().unwrap()] {
                assert!(inside.starts_with(place.data()), "{}", inside.display());
            }
            // Part of a name on the session bus, which allows no other characters.
            let own = place.id();
            let own = own.strip_prefix("app.wishtory.desktop.x").unwrap();
            assert!(own.bytes().all(|b| b.is_ascii_hexdigit()), "{own}");
        }
        assert_ne!(places[0].id(), places[1].id());
        assert_ne!(places[1].id(), places[2].id());
        assert_eq!(Place::of(places[1].data()), places[1], "opened again");
        assert!(!installed.exists(), "nobody touched the installed one");
    }

    /// The system has no folder for the data of apps, as on Linux without a home folder.
    #[test]
    fn a_named_folder_needs_no_folder_of_the_system() {
        let own = Scratch::new("place-no-system");
        let place = Place::pick(Some(own.as_os_str().into()), false, None).unwrap();
        assert_eq!(place.data(), &*own);
        assert!(place.is_separate());
        for wanted in [None, Some(OsString::new())] {
            let error = Place::pick(wanted, false, None).unwrap_err().to_string();
            assert!(error.contains("Could not find a place"), "{error}");
        }
    }

    #[test]
    fn a_folder_that_cannot_be_used_is_never_replaced_by_the_installed_one() {
        let system = Scratch::new("place-unusable");
        let installed = system.join(APP_ID);
        let blocked = system.file("a file", "").join("folder");
        let place = choose(Some(&blocked), false, &installed);
        assert_eq!(place.data(), blocked);
        assert!(place.is_separate());
        assert!(!installed.exists());
    }
}
