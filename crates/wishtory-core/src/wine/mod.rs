//! Wine and Proton support (Linux): finding the prefixes the games run in, and turning the Windows
//! paths a game writes into its log back into real files.
//! SAFETY: READ-ONLY, like the rest of discovery. This module lists folders, reads symbolic links
//! and looks at metadata. It never creates, changes or deletes anything and never starts Wine.

mod search;
pub use search::all_prefixes;

use std::{
    fs,
    path::{Path, PathBuf},
};

/// A Wine prefix: the folder that holds `drive_c`, `dosdevices` and the registry files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prefix {
    pub root: PathBuf,
}

impl Prefix {
    /// `…/drive_c/users/<name>/AppData/LocalLow` for every Wine user that has one. The `Public`
    /// profile is skipped; games write their logs into the profile of the user that runs them.
    pub fn locallow_dirs(&self) -> Vec<PathBuf> {
        let Ok(users) = fs::read_dir(self.root.join("drive_c").join("users")) else {
            return vec![];
        };
        let mut found: Vec<PathBuf> = users
            .flatten()
            .filter(|u| {
                !u.file_name()
                    .to_string_lossy()
                    .eq_ignore_ascii_case("public")
            })
            .filter_map(|u| {
                let app_data = ci_join(&u.path(), "AppData")?;
                ci_join(&app_data, "LocalLow")
            })
            .filter(|p| p.is_dir())
            .collect();
        found.sort();
        found
    }

    /// A Windows path as written in a game log (`C:/Program Files/…` or `Z:\home\…`) as the real
    /// file or folder on this machine. `None` when it does not exist here. Case differences are
    /// forgiven, because Windows paths are case-insensitive and Linux ones are not.
    pub fn resolve(&self, windows_path: &str) -> Option<PathBuf> {
        let (drive, rest) = split_drive(windows_path)?;
        let mut current = self.drive_root(drive)?;
        for part in rest
            .split(['/', '\\'])
            .filter(|p| !p.is_empty() && *p != ".")
        {
            if part == ".." {
                return None; // a log never needs it, and refusing keeps the lookup inside the drive
            }
            current = ci_join(&current, part)?;
        }
        Some(current)
    }

    /// The real folder a drive letter points to, through the prefix's `dosdevices` links. Links are
    /// usually relative (`c: -> ../drive_c`), so the folder is returned in its canonical form.
    fn drive_root(&self, letter: char) -> Option<PathBuf> {
        let letter = letter.to_ascii_lowercase();
        let devices = self.root.join("dosdevices");
        // `join` with an absolute link target replaces `devices`, which is what is wanted.
        let linked = fs::read_link(devices.join(format!("{letter}:")))
            .ok()
            .map(|target| devices.join(target));
        // Wine always maps C: to drive_c and Z: to the Unix root, even when the link is missing.
        let fallback = match letter {
            'c' => Some(self.root.join("drive_c")),
            'z' => Some(PathBuf::from("/")),
            _ => None,
        };
        [linked, fallback]
            .into_iter()
            .flatten()
            .filter_map(|base| base.canonicalize().ok())
            .find(|base| base.is_dir())
    }
}

/// `C:/x/y` → (`C`, `/x/y`).
fn split_drive(path: &str) -> Option<(char, &str)> {
    let mut chars = path.chars();
    let letter = chars.next().filter(char::is_ascii_alphabetic)?;
    (chars.next()? == ':').then(|| (letter, &path[2..]))
}

/// `dir/name`, matching an existing entry whose name differs only in case when there is no exact one.
fn ci_join(dir: &Path, name: &str) -> Option<PathBuf> {
    let exact = dir.join(name);
    if exact.exists() {
        return Some(exact);
    }
    let wanted = name.to_lowercase();
    let mut matches: Vec<PathBuf> = fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().to_lowercase() == wanted)
        .map(|e| e.path())
        .collect();
    matches.sort();
    matches.into_iter().next()
}

/// The prefix that `dir` is, or that sits in it: Proton keeps its prefix in a `pfx` folder.
fn prefix_at(dir: &Path) -> Option<Prefix> {
    [dir.to_path_buf(), dir.join("pfx")]
        .into_iter()
        .find(|candidate| candidate.join("drive_c").is_dir())
        .map(|root| Prefix { root })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::fsutil::testkit::Scratch;

    pub(crate) fn make_prefix(root: &Path) -> Prefix {
        fs::create_dir_all(root.join("drive_c").join("users")).unwrap();
        fs::create_dir_all(root.join("dosdevices")).unwrap();
        std::os::unix::fs::symlink("../drive_c", root.join("dosdevices").join("c:")).unwrap();
        Prefix {
            root: root.to_path_buf(),
        }
    }

    #[test]
    fn splits_a_drive_letter() {
        assert_eq!(split_drive("C:/a/b"), Some(('C', "/a/b")));
        assert_eq!(split_drive("z:\\home"), Some(('z', "\\home")));
        assert_eq!(split_drive("/home/a"), None);
        assert_eq!(split_drive("1:/a"), None);
        assert_eq!(split_drive("C"), None);
        assert_eq!(split_drive(""), None);
    }

    #[test]
    fn local_low_is_found_for_every_user_except_public() {
        let s = Scratch::new("wine");
        let prefix = make_prefix(&s.dir("p"));
        s.dir("p/drive_c/users/steamuser/AppData/LocalLow");
        s.dir("p/drive_c/users/Public/AppData/LocalLow");
        s.dir("p/drive_c/users/other/appdata/locallow"); // lower-case spelling
        s.dir("p/drive_c/users/nolow/AppData/Local");
        let dirs = prefix.locallow_dirs();
        assert_eq!(dirs.len(), 2);
        assert!(
            dirs.iter()
                .any(|d| d.to_string_lossy().contains("steamuser"))
        );
        assert!(dirs.iter().any(|d| d.to_string_lossy().contains("other")));
    }

    #[test]
    fn resolves_c_drive_paths_ignoring_case() {
        let s = Scratch::new("wine");
        let prefix = make_prefix(&s.dir("p"));
        let real =
            s.dir("p/drive_c/Program Files/Genshin Impact/Genshin Impact game/GenshinImpact_Data");
        assert_eq!(
            prefix
                .resolve("C:/Program Files/Genshin Impact/Genshin Impact game/GenshinImpact_Data"),
            Some(real.clone())
        );
        assert_eq!(
            prefix.resolve(
                "c:\\program files\\GENSHIN IMPACT\\genshin impact game\\genshinimpact_data"
            ),
            Some(real)
        );
        assert_eq!(
            prefix.resolve("C:/Program Files/Nope/GenshinImpact_Data"),
            None
        );
    }

    #[test]
    fn c_resolves_even_without_a_dosdevices_link() {
        let s = Scratch::new("wine");
        let root = s.dir("p");
        fs::create_dir_all(root.join("drive_c").join("Games")).unwrap();
        let prefix = Prefix { root: root.clone() };
        assert_eq!(
            prefix.resolve("C:/Games"),
            Some(root.join("drive_c").join("Games"))
        );
    }

    #[test]
    fn other_drives_follow_the_dosdevices_links() {
        let s = Scratch::new("wine");
        let prefix = make_prefix(&s.dir("p"));
        let disk = s.dir("mnt/games");
        let game = s.dir("mnt/games/HoYo/Star Rail Game/StarRail_Data");
        std::os::unix::fs::symlink(&disk, prefix.root.join("dosdevices").join("d:")).unwrap();
        assert_eq!(
            prefix.resolve("D:/HoYo/Star Rail Game/StarRail_Data"),
            Some(game)
        );
        assert_eq!(
            prefix.resolve("E:/HoYo"),
            None,
            "an unmapped drive has no folder"
        );
    }

    #[test]
    fn z_maps_to_the_unix_root_and_real_paths_resolve_through_it() {
        let s = Scratch::new("wine");
        let prefix = make_prefix(&s.dir("p"));
        std::os::unix::fs::symlink("/", prefix.root.join("dosdevices").join("z:")).unwrap();
        let game = s.dir("home/me/Games/ZenlessZoneZero Game/ZenlessZoneZero_Data");
        let as_log = format!("Z:{}", game.display()); // Z:/tmp/…/ZenlessZoneZero_Data
        assert_eq!(prefix.resolve(&as_log), Some(game));
    }

    #[test]
    fn parent_components_are_refused() {
        let s = Scratch::new("wine");
        let prefix = make_prefix(&s.dir("p"));
        s.dir("p/drive_c/a");
        assert_eq!(prefix.resolve("C:/a/../a"), None);
        assert_eq!(prefix.resolve("C:/../../etc"), None);
        assert!(prefix.resolve("C:/a/./").is_some());
    }
}
