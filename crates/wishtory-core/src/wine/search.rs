//! Where the prefixes of a Linux desktop are.
//!
//! The launchers are asked first: most keep their prefixes in a place of their own or write down where one is.
//! After that the folders that usually hold games are searched level by level, so that a large folder on the way
//! cannot use up the search before a prefix right next to it was looked at.

use super::{Prefix, prefix_at};
use crate::fsutil::read_shared_head;
use regex::Regex;
use serde_json::Value;
use std::{
    collections::{HashSet, VecDeque},
    fs,
    path::{Path, PathBuf},
    sync::LazyLock,
};

/// What one search may cost, so that a huge or slow folder cannot stall discovery.
#[derive(Clone, Copy)]
struct Budget {
    /// Folders that are opened and listed.
    folders: usize,
    /// Names read from them.
    entries: usize,
}

const BUDGET: Budget = Budget {
    folders: 3_000,
    entries: 200_000,
};

/// A launcher's settings file is a few kilobytes.
const MAX_CONFIG_BYTES: u64 = 1024 * 1024;

/// Folders that are never worth descending into when looking for prefixes.
const SKIP: &[&str] = &[
    "drive_c",
    "dosdevices",
    "steamapps",
    "node_modules",
    "shadercache",
    "flatpak",
    "containers",
    "icons",
    "applications",
    "fonts",
    "themes",
    "trash",
    ".git",
];

/// Prefixes at `root` or at most `depth` folders below it, the ones closest to it first.
fn search(root: &Path, depth: usize, mut budget: Budget) -> Vec<Prefix> {
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    let mut waiting = VecDeque::from([(root.to_path_buf(), 0)]);
    while let Some((dir, level)) = waiting.pop_front() {
        if !seen.insert(dir.canonicalize().unwrap_or_else(|_| dir.clone())) {
            continue; // reached again through a link
        }
        if let Some(prefix) = prefix_at(&dir) {
            found.push(prefix);
            continue; // everything below a prefix is Windows files, not more prefixes
        }
        if level == depth || budget.folders == 0 {
            continue; // what was already listed is still looked at
        }
        budget.folders -= 1;
        waiting.extend(
            subfolders(&dir, &mut budget.entries)
                .into_iter()
                .map(|child| (child, level + 1)),
        );
    }
    found
}

/// The folders in `dir`, sorted, reading at most `entries` names.
fn subfolders(dir: &Path, entries: &mut usize) -> Vec<PathBuf> {
    let mut folders = Vec::new();
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        if *entries == 0 {
            break;
        }
        *entries -= 1;
        // The listing itself says what an entry is, so a folder full of files costs next to nothing.
        let is_folder = match entry.file_type() {
            Ok(kind) if kind.is_symlink() => entry.path().is_dir(),
            Ok(kind) => kind.is_dir(),
            Err(_) => false,
        };
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if is_folder && !SKIP.contains(&name.as_str()) {
            folders.push(entry.path());
        }
    }
    folders.sort();
    folders
}

/// The folders everything else is relative to.
#[derive(Default)]
struct Desktop {
    home: Option<PathBuf>,
    /// `$XDG_DATA_HOME`, when it is set.
    data: Option<PathBuf>,
    /// `$XDG_CONFIG_HOME`, when it is set.
    config: Option<PathBuf>,
    /// `$WINEPREFIX`.
    prefix: Option<PathBuf>,
}

impl Desktop {
    fn from_environment() -> Self {
        let path = |name: &str| {
            std::env::var_os(name)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        };
        Self {
            home: path("HOME"),
            data: path("XDG_DATA_HOME"),
            config: path("XDG_CONFIG_HOME"),
            prefix: path("WINEPREFIX"),
        }
    }
}

/// Places to look at, in the order they are looked at.
#[derive(Default)]
struct Places {
    /// A prefix, if it exists.
    exact: Vec<PathBuf>,
    /// Folders that hold one prefix per game.
    parents: Vec<PathBuf>,
    /// Folders to search, and how deep.
    roots: Vec<(PathBuf, usize)>,
}

/// Every prefix found: the folders the person added first, then `$WINEPREFIX`, the places of the known launchers,
/// and the folders that usually hold games. Each is listed once.
pub fn all_prefixes(extra: &[PathBuf]) -> Vec<Prefix> {
    prefixes(extra, &Desktop::from_environment(), BUDGET)
}

fn prefixes(extra: &[PathBuf], desktop: &Desktop, budget: Budget) -> Vec<Prefix> {
    let places = places(desktop);
    let added = extra.iter().flat_map(|root| search(root, 5, budget));
    let exact = places.exact.iter().filter_map(|dir| prefix_at(dir));
    let parents = places
        .parents
        .iter()
        .flat_map(|root| search(root, 1, budget));
    let searched = places
        .roots
        .iter()
        .flat_map(|(root, depth)| search(root, *depth, budget));
    let mut seen = HashSet::new();
    added
        .chain(exact)
        .chain(parents)
        .chain(searched)
        .filter(|prefix| {
            let root = &prefix.root;
            seen.insert(root.canonicalize().unwrap_or_else(|_| root.clone()))
        })
        .collect()
}

fn places(desktop: &Desktop) -> Places {
    let mut places = Places::default();
    places.exact.extend(desktop.prefix.clone());
    let Some(home) = &desktop.home else {
        return places;
    };
    places.exact.push(home.join(".wine"));

    // Each app has a data and a config folder: the shared ones, and its own when it was installed with Flatpak.
    let shared = (
        desktop
            .data
            .clone()
            .unwrap_or_else(|| home.join(".local/share")),
        desktop
            .config
            .clone()
            .unwrap_or_else(|| home.join(".config")),
    );
    let mut apps = subfolders(&home.join(".var/app"), &mut 2_000);
    apps.truncate(500);
    let mut folders = vec![shared.clone()];
    folders.extend(
        apps.iter()
            .map(|app| (app.join("data"), app.join("config"))),
    );
    for (data, config) in &folders {
        the_anime_game_launchers(data, &mut places);
        lutris(data, config, &mut places);
        heroic(config, &mut places);
        bottles(data, &mut places);
    }
    steam(home, &shared.0, &mut places);
    places.parents.extend(
        [
            "Games/Heroic/Prefixes",
            "Games/Heroic/Prefixes/default",
            "Faugus",
            ".PlayOnLinux/wineprefix",
            ".cxoffice",
        ]
        .map(|folder| home.join(folder)),
    );

    places.roots.push((home.join("Games"), 5));
    places
        .roots
        .extend(folders.into_iter().map(|(data, _)| (data, 5)));
    places
}

fn read_config(path: &Path) -> Option<String> {
    let bytes = read_shared_head(path, MAX_CONFIG_BYTES).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// The files in `dir` with this ending, sorted.
fn config_files(dir: &Path, ending: &str) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .take(2_000)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == ending))
        .collect();
    files.sort();
    files
}

/// Only a full path means anything outside the launcher that wrote it.
fn absolute(path: &str) -> Option<PathBuf> {
    Some(PathBuf::from(path)).filter(|path| path.is_absolute())
}

/// The launchers made for these three games keep one prefix each, and say in `config.json` when it is elsewhere.
fn the_anime_game_launchers(data: &Path, places: &mut Places) {
    for launcher in [
        "anime-game-launcher",
        "honkers-railway-launcher",
        "sleepy-launcher",
    ] {
        let folder = data.join(launcher);
        let config = read_config(&folder.join("config.json"))
            .and_then(|text| serde_json::from_str::<Value>(&text).ok());
        let named = config
            .as_ref()
            .and_then(|config| config.pointer("/game/wine/prefix")?.as_str())
            .and_then(absolute);
        places.exact.extend(named);
        places.exact.push(folder.join("prefix"));
    }
}

/// Lutris writes one file per game, with a line `prefix: /home/me/Games/genshin`.
fn lutris(data: &Path, config: &Path, places: &mut Places) {
    static PREFIX: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?m)^\s*prefix:\s*["']?(/[^"'\r\n]+?)["']?\s*$"#)
            .expect("the pattern is valid")
    });
    for folder in [data, config] {
        for file in config_files(&folder.join("lutris/games"), "yml") {
            let text = read_config(&file).unwrap_or_default();
            places
                .exact
                .extend(PREFIX.captures_iter(&text).map(|c| PathBuf::from(&c[1])));
        }
    }
}

/// Heroic notes the prefix of every game in `GamesConfig`, and the one for new games in `config.json`.
fn heroic(config: &Path, places: &mut Places) {
    fn named(value: &Value, places: &mut Places) {
        let Value::Object(fields) = value else { return };
        for (name, value) in fields {
            match (name.as_str(), value) {
                ("winePrefix", Value::String(path)) => places.exact.extend(absolute(path)),
                // The folder new prefixes are created in.
                ("defaultWinePrefix", Value::String(path)) => {
                    places.parents.extend(absolute(path));
                }
                _ => named(value, places),
            }
        }
    }
    let folder = config.join("heroic");
    let mut files = config_files(&folder.join("GamesConfig"), "json");
    files.push(folder.join("config.json"));
    for file in files {
        let value = read_config(&file).and_then(|text| serde_json::from_str(&text).ok());
        named(&value.unwrap_or_default(), places);
    }
}

/// Bottles can keep its bottles in another folder, named in `data.yml`.
fn bottles(data: &Path, places: &mut Places) {
    let folder = data.join("bottles");
    let text = read_config(&folder.join("data.yml")).unwrap_or_default();
    let custom = text
        .lines()
        .filter_map(|line| line.strip_prefix("custom_bottles_path:"))
        .filter_map(|path| absolute(path.trim().trim_matches(['"', '\''])));
    places.parents.extend(custom);
    places.parents.push(folder.join("bottles"));
}

/// Steam keeps a Proton prefix per game in every library folder, and lists the libraries in `libraryfolders.vdf`.
fn steam(home: &Path, data: &Path, places: &mut Places) {
    static LIBRARY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?m)^\s*"path"\s+"((?:[^"\\]|\\.)+)"\s*$"#).expect("the pattern is valid")
    });
    let installs = [
        data.join("Steam"),
        home.join(".steam/steam"),
        home.join(".steam/root"),
        home.join(".steam/debian-installation"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
        home.join("snap/steam/common/.local/share/Steam"),
    ];
    for install in installs {
        let mut libraries = vec![install.clone()];
        for list in ["steamapps/libraryfolders.vdf", "config/libraryfolders.vdf"] {
            let text = read_config(&install.join(list)).unwrap_or_default();
            libraries.extend(
                LIBRARY
                    .captures_iter(&text)
                    .filter_map(|c| absolute(&c[1].replace(r"\\", r"\"))),
            );
        }
        places
            .parents
            .extend(libraries.iter().map(|l| l.join("steamapps/compatdata")));
    }
}

#[cfg(test)]
mod tests {
    use super::{super::tests::make_prefix, *};
    use crate::fsutil::testkit::Scratch;

    fn desktop(dir: &Scratch) -> Desktop {
        Desktop {
            home: Some(dir.dir("home")),
            ..Desktop::default()
        }
    }

    /// The prefixes found, relative to the scratch folder.
    fn found(dir: &Scratch, extra: &[PathBuf]) -> Vec<String> {
        relative(dir, &prefixes(extra, &desktop(dir), BUDGET))
    }

    fn relative(dir: &Scratch, prefixes: &[Prefix]) -> Vec<String> {
        prefixes
            .iter()
            .map(|p| {
                let path = p.root.strip_prefix(&**dir).unwrap();
                path.to_string_lossy().into_owned()
            })
            .collect()
    }

    #[test]
    fn a_large_folder_does_not_hide_the_prefix_next_to_it() {
        let dir = Scratch::new("wide");
        // A folder that is looked at first and holds more folders than the whole search may open.
        for n in 0..60 {
            dir.dir(&format!("root/a-library/{n:02}/deeper"));
        }
        for n in 0..300 {
            dir.file(&format!("root/a-library/{n}.png"), "");
        }
        make_prefix(&dir.dir("root/b-game"));
        make_prefix(&dir.dir("root/c/game"));
        let budget = Budget {
            folders: 20,
            entries: 1_000,
        };
        assert_eq!(
            relative(&dir, &search(&dir.join("root"), 3, budget)),
            ["root/b-game", "root/c/game"]
        );
    }

    #[test]
    fn a_search_never_costs_more_than_its_budget() {
        let dir = Scratch::new("budget");
        for name in ["a", "b", "c"] {
            make_prefix(&dir.dir(name));
        }
        let within = |folders, entries| search(&dir, 1, Budget { folders, entries }).len();
        // Only two of the three names may be read; those two are still looked at.
        assert_eq!(within(5, 2), 2);
        assert_eq!(within(0, 100), 0);
        assert_eq!(within(1, 100), 3);
    }

    #[test]
    fn a_search_stops_at_its_depth_and_at_a_prefix() {
        let dir = Scratch::new("depth");
        make_prefix(&dir.dir("a/b/c/d/deep"));
        assert!(search(&dir, 3, BUDGET).is_empty());
        assert_eq!(search(&dir, 5, BUDGET).len(), 1);
        // Folders inside a prefix are never searched, even when they look like one.
        let outer = dir.dir("outer");
        make_prefix(&outer);
        make_prefix(&outer.join("drive_c/inner"));
        assert_eq!(search(&outer, 5, BUDGET).len(), 1);
        assert_eq!(search(&outer, 0, BUDGET).len(), 1);
    }

    #[test]
    fn links_that_lead_back_do_not_hang_the_search() {
        let dir = Scratch::new("loop");
        std::os::unix::fs::symlink(&*dir, dir.join("again")).unwrap();
        make_prefix(&dir.dir("p"));
        assert_eq!(search(&dir, 6, BUDGET).len(), 1);
    }

    #[test]
    fn folders_that_never_hold_a_prefix_are_skipped() {
        let dir = Scratch::new("skip");
        make_prefix(&dir.dir("share/Steam/steamapps/common/Proton/pfx"));
        make_prefix(&dir.dir("share/flatpak/x"));
        make_prefix(&dir.dir("share/real"));
        assert_eq!(
            relative(&dir, &search(&dir.join("share"), 5, BUDGET)),
            ["share/real"]
        );
    }

    #[test]
    fn every_launcher_is_found_where_it_keeps_its_prefixes() {
        for place in [
            "home/.wine",
            "home/Games/genshin-impact",
            "home/Games/Heroic/Prefixes/default/Honkai Star Rail",
            "home/Games/umu/umu-default",
            "home/Faugus/zenless",
            "home/.PlayOnLinux/wineprefix/genshin",
            "home/.cxoffice/Games",
            "home/.local/share/wineprefixes/genshin",
            "home/.local/share/anime-game-launcher/prefix",
            "home/.local/share/honkers-railway-launcher/prefix",
            "home/.local/share/sleepy-launcher/prefix",
            "home/.local/share/bottles/bottles/Games",
            "home/.local/share/some-launcher/compatibility/prefixes/hk4e/6.2",
            "home/.local/share/Steam/steamapps/compatdata/4021/pfx",
            "home/.steam/debian-installation/steamapps/compatdata/4021/pfx",
            "home/snap/steam/common/.local/share/Steam/steamapps/compatdata/4021/pfx",
            "home/.var/app/com.valvesoftware.Steam/.local/share/Steam/steamapps/compatdata/4021/pfx",
            "home/.var/app/com.usebottles.bottles/data/bottles/bottles/Games",
            "home/.var/app/moe.launcher.an-anime-game-launcher/data/anime-game-launcher/prefix",
            "home/.var/app/net.lutris.Lutris/data/games/genshin",
        ] {
            let dir = Scratch::new("launcher");
            make_prefix(&dir.dir(place));
            assert_eq!(found(&dir, &[]), [place]);
        }
    }

    #[test]
    fn a_prefix_on_another_disk_is_found_where_its_launcher_says_it_is() {
        // Each launcher writes down where a prefix is, in its own way.
        type Note = fn(&str) -> String;
        let notes: [(&str, Note); 8] = [
            ("home/.local/share/lutris/games/genshin-1.yml", |disk| {
                format!("game:\n  exe: /x/launcher.exe\n  prefix: {disk}/game\nwine: {{}}\n")
            }),
            ("home/.config/lutris/games/genshin-1.yml", |disk| {
                format!("game:\n  prefix: \"{disk}/game\"\n")
            }),
            ("home/.config/heroic/GamesConfig/abc.json", |disk| {
                format!(r#"{{"abc": {{"winePrefix": "{disk}/game"}}, "version": "v0"}}"#)
            }),
            (
                "home/.var/app/com.heroicgameslauncher.hgl/config/heroic/config.json",
                |disk| format!(r#"{{"defaultSettings": {{"defaultWinePrefix": "{disk}"}}}}"#),
            ),
            ("home/.local/share/sleepy-launcher/config.json", |disk| {
                format!(r#"{{"game": {{"wine": {{"prefix": "{disk}/game"}}}}}}"#)
            }),
            ("home/.local/share/bottles/data.yml", |disk| {
                format!("custom_bottles_path: {disk}\n")
            }),
            ("home/.steam/steam/steamapps/libraryfolders.vdf", |disk| {
                format!(
                    "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{disk}/library\"\n\t\t\"label\"\t\t\"\"\n\t}}\n}}\n"
                )
            }),
            (
                "home/.local/share/Steam/config/libraryfolders.vdf",
                |disk| {
                    format!(
                        "\"libraryfolders\" {{\n \"1\" {{\n \"path\" \"{disk}/library\"\n}} }}\n"
                    )
                },
            ),
        ];
        for (file, note) in notes {
            let dir = Scratch::new("elsewhere");
            let disk = dir.dir("mnt/disk");
            let place = if file.contains("libraryfolders") {
                "mnt/disk/library/steamapps/compatdata/4021/pfx"
            } else {
                "mnt/disk/game"
            };
            make_prefix(&dir.dir(place));
            assert!(found(&dir, &[]).is_empty(), "nothing points at it yet");
            dir.file(file, note(&disk.to_string_lossy()));
            assert_eq!(found(&dir, &[]), [place], "{file}");
        }
    }

    #[test]
    fn a_damaged_launcher_file_costs_nothing() {
        let dir = Scratch::new("damaged");
        make_prefix(&dir.dir("home/.wine"));
        dir.file("home/.config/heroic/config.json", b"{\"winePrefix\": \xff");
        dir.file(
            "home/.config/heroic/GamesConfig/a.json",
            r#"[{"winePrefix": 3}]"#,
        );
        dir.file(
            "home/.local/share/lutris/games/x.yml",
            "prefix: relative/path\n",
        );
        dir.file(
            "home/.local/share/bottles/data.yml",
            "custom_bottles_path:\n",
        );
        dir.file(
            "home/.steam/steam/steamapps/libraryfolders.vdf",
            "\"path\" \"",
        );
        assert_eq!(found(&dir, &[]), ["home/.wine"]);
    }

    #[test]
    fn folders_the_person_added_come_first_and_nothing_is_listed_twice() {
        let dir = Scratch::new("order");
        for place in ["home/.wine", "home/Games/genshin", "disk/one/two/game"] {
            make_prefix(&dir.dir(place));
        }
        std::os::unix::fs::symlink(dir.join("home/Games"), dir.join("home/.cxoffice")).unwrap();
        let mut desktop = desktop(&dir);
        desktop.prefix = Some(dir.join("home/.wine"));
        let all = prefixes(
            &[dir.join("disk"), dir.join("home/Games/genshin")],
            &desktop,
            BUDGET,
        );
        assert_eq!(
            relative(&dir, &all),
            ["disk/one/two/game", "home/Games/genshin", "home/.wine"]
        );
        assert!(prefixes(&[], &Desktop::default(), BUDGET).is_empty());
    }

    #[test]
    fn the_desktop_folders_can_be_moved() {
        let dir = Scratch::new("xdg");
        make_prefix(&dir.dir("data/anime-game-launcher/prefix"));
        make_prefix(&dir.dir("disk/game"));
        dir.file(
            "config/lutris/games/a.yml",
            format!("prefix: {}/game", dir.join("disk").display()),
        );
        let desktop = Desktop {
            data: Some(dir.join("data")),
            config: Some(dir.join("config")),
            ..desktop(&dir)
        };
        assert_eq!(
            relative(&dir, &prefixes(&[], &desktop, BUDGET)),
            ["data/anime-game-launcher/prefix", "disk/game"]
        );
    }
}
