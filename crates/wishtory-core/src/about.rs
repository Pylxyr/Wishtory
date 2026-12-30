//! About screen data and the one place that may open a link in the browser.
//!
//! The credits live here so the About page, the list of links the app may open and the README
//! stay in step: only URLs listed below, and release pages of this project, can be opened.

use crate::error::AppError;
use serde::Serialize;
#[cfg(any(windows, test))]
use std::ffi::OsString;
#[cfg(not(windows))]
use std::process::Stdio;
use std::{ffi::OsStr, io, path::Path, process::Command};

pub const REPOSITORY: &str = "https://github.com/Pylxyr/Wishtory";
pub const RELEASES: &str = "https://github.com/Pylxyr/Wishtory/releases";
const ISSUES: &str = "https://github.com/Pylxyr/Wishtory/issues";

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Credit {
    pub name: &'static str,
    pub role: &'static str,
    pub url: &'static str,
    /// Licence of software and fonts; empty for data sources and references.
    pub license: &'static str,
}

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CreditGroup {
    pub title: &'static str,
    pub note: &'static str,
    pub credits: &'static [Credit],
}

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "AboutInfo"))]
pub struct About {
    pub name: &'static str,
    pub version: &'static str,
    pub description: &'static str,
    pub copyright: &'static str,
    pub license: &'static str,
    pub disclaimers: &'static [&'static str],
    pub repository: &'static str,
    pub releases: &'static str,
    pub issues: &'static str,
    pub groups: &'static [CreditGroup],
}

const fn credit(
    name: &'static str,
    role: &'static str,
    url: &'static str,
    license: &'static str,
) -> Credit {
    Credit {
        name,
        role,
        url,
        license,
    }
}

const GROUPS: &[CreditGroup] = &[
    CreditGroup {
        title: "The games",
        note: "The games, their names, characters, pictures and app icons belong to HoYoverse / COGNOSPHERE. Wishtory shows them so that you can tell the games apart. They are not covered by Wishtory's license.",
        credits: &[
            credit(
                "Genshin Impact",
                "Official site.",
                "https://genshin.hoyoverse.com/",
                "",
            ),
            credit(
                "Honkai: Star Rail",
                "Official site.",
                "https://hsr.hoyoverse.com/",
                "",
            ),
            credit(
                "Zenless Zone Zero",
                "Official site.",
                "https://zenless.hoyoverse.com/",
                "",
            ),
        ],
    },
    CreditGroup {
        title: "Data and references",
        note: "Wishtory relies on these independent projects and references for compatibility and verification.",
        credits: &[
            credit(
                "EnkaNetwork API documentation and game stores",
                "Item IDs, names, rarities and character traits behind the game catalog, and most pictures. Pictures load from enka.network once and are then kept on your PC.",
                "https://github.com/EnkaNetwork/API-docs/tree/master/store",
                "",
            ),
            credit(
                "Paimon.moe",
                "Its Genshin backup format and item keys are supported, and its documented read-only cache lookup showed how to find the history link.",
                "https://paimon.moe/",
                "",
            ),
            credit(
                "Paimon.moe open-source repository",
                "Pictures of Genshin characters and weapons that Enka has none of yet. They load from GitHub once and are then kept on your PC.",
                "https://github.com/MadeBaruna/paimon-moe",
                "MIT",
            ),
            credit(
                "UIGF",
                "The interchange format used to move wish histories between compatible tools. Its dictionary (MIT) gives the game's numbers of Zenless's Bangboo.",
                "https://uigf.org/",
                "",
            ),
            credit(
                "HoYoverse's wiki (HoYoWiki)",
                "Names, ranks and pictures of Zenless's Bangboo, and larger pictures of its agents and W-Engines. Pictures load from HoYoverse once and are then kept on your PC.",
                "https://wiki.hoyolab.com/",
                "",
            ),
        ],
    },
    CreditGroup {
        title: "Banner schedule cross-checks",
        note: "Banner windows, titles and featured items were checked against these community trackers and the game wikis below. They are references; Wishtory does not use them at run time.",
        credits: &[
            credit(
                "Banner History",
                "Genshin Impact phase and banner schedule.",
                "https://bannerhistory.app/",
                "",
            ),
            credit(
                "GachaTracker",
                "Genshin Impact banner archive with every banner's own title.",
                "https://gachatracker.app/",
                "",
            ),
        ],
    },
    CreditGroup {
        title: "Game wikis",
        note: "The community wikis for each game, used to check banner dates, featured items and game terms. They are references; Wishtory does not use them at run time.",
        credits: &[
            credit(
                "Genshin Impact Wiki (Fandom)",
                "Event wish durations and server times.",
                "https://genshin-impact.fandom.com/",
                "",
            ),
            credit(
                "Honkai: Star Rail Wiki (Fandom)",
                "Warp banner windows, featured characters and Light Cones, and game terms.",
                "https://honkai-star-rail.fandom.com/",
                "",
            ),
            credit(
                "Zenless Zone Zero Wiki (Fandom)",
                "Channel history, Exclusive Rescreening and Custom Search details.",
                "https://zenless-zone-zero.fandom.com/",
                "",
            ),
        ],
    },
    CreditGroup {
        title: "Built with",
        note: "Open-source software and fonts shipped inside Wishtory. The full list of libraries and their licences is in the source repository.",
        credits: &[
            credit(
                "Tauri",
                "Desktop shell: the window, its link to the Rust core, and the installer.",
                "https://tauri.app/",
                "Apache-2.0 OR MIT",
            ),
            credit(
                "Svelte",
                "Interface framework.",
                "https://svelte.dev/",
                "MIT",
            ),
            credit(
                "Rust",
                "Core: game-file discovery, history download, pity maths and storage.",
                "https://www.rust-lang.org/",
                "Apache-2.0 OR MIT",
            ),
            credit(
                "SQLite",
                "Local wish database.",
                "https://sqlite.org/",
                "Public domain",
            ),
            credit(
                "Onest (Fontsource)",
                "Text font.",
                "https://fontsource.org/fonts/onest",
                "OFL-1.1",
            ),
            credit(
                "Philosopher (Fontsource)",
                "Headings of Genshin Impact.",
                "https://fontsource.org/fonts/philosopher",
                "OFL-1.1",
            ),
            credit(
                "Josefin Sans (Fontsource)",
                "Headings of Honkai: Star Rail.",
                "https://fontsource.org/fonts/josefin-sans",
                "OFL-1.1",
            ),
            credit(
                "Dela Gothic One (Fontsource)",
                "Headings of Zenless Zone Zero.",
                "https://fontsource.org/fonts/dela-gothic-one",
                "OFL-1.1",
            ),
        ],
    },
];

pub fn get_about() -> About {
    About {
        name: "Wishtory",
        version: env!("CARGO_PKG_VERSION"),
        description: "Track your wish history, pity and 50/50 results for Genshin Impact, Honkai: Star Rail and Zenless Zone Zero.",
        copyright: "© 2026 Wishtory contributors",
        license: "MIT License",
        disclaimers: &[
            "Wishtory is an unofficial fan project. It is not affiliated with or endorsed by HoYoverse / COGNOSPHERE, or by any of the projects credited here.",
            "No tool can offer a 100% guarantee. HoYoverse can change its terms of service or its detection at any time, and nothing here can promise how the publisher will treat any third-party tool. Use Wishtory at your own risk.",
            "Genshin Impact, Honkai: Star Rail and Zenless Zone Zero, and their names, characters and images, belong to their owners.",
            "Soft-pity ranges are community estimates, because the games do not publish them.",
        ],
        repository: REPOSITORY,
        releases: RELEASES,
        issues: ISSUES,
        groups: GROUPS,
    }
}

/// The part of a release-page link after `releases/`: plain path segments only. No `..` / `.`,
/// `\`, `%`, `?` or `#`, so a browser cannot normalise the link onto another repository.
fn is_release_subpath(rest: &str) -> bool {
    rest.split('/').all(|segment| {
        segment != "."
            && segment != ".."
            && segment
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'+' | b'~'))
    })
}

/// Only links the app ships, and release pages of this project, may be opened.
fn is_allowed(url: &str) -> bool {
    if url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return false;
    }
    [REPOSITORY, RELEASES, ISSUES].contains(&url)
        || url
            .strip_prefix(RELEASES)
            .and_then(|rest| rest.strip_prefix('/'))
            .is_some_and(is_release_subpath)
        || GROUPS
            .iter()
            .flat_map(|group| group.credits)
            .any(|credit| credit.url == url)
}

pub fn open_external(url: &str) -> Result<(), AppError> {
    if !is_allowed(url) {
        return Err(AppError::Message(
            "Wishtory only opens the links it shows.".into(),
        ));
    }
    open_in_browser(url).map_err(AppError::Message)
}

pub(crate) fn open_in_browser(url: &str) -> Result<(), String> {
    open(url.as_ref())
        .map_err(|e| format!("Your browser could not be opened ({e}). {OPENER_ADVICE}"))
}

/// Shows one of Wishtory's own folders in the file manager.
pub(crate) fn open_folder(folder: &Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Explorer reports failure even when it worked, so only its start counts.
        Command::new("explorer")
            .raw_arg(quoted(folder))
            .spawn()
            .map(drop)
    }
    #[cfg(not(windows))]
    open(folder.as_os_str())
}

/// Explorer splits what it is given at commas as well, unless it is in quotes. A path on Windows cannot hold any.
#[cfg(any(windows, test))]
fn quoted(folder: &Path) -> OsString {
    let mut quoted = OsString::from("\"");
    quoted.push(folder);
    quoted.push("\"");
    quoted
}

#[cfg(windows)]
const OPENER_ADVICE: &str = "Open your browser once by hand, then try again.";
#[cfg(not(windows))]
const OPENER_ADVICE: &str = "Install xdg-utils, then try again.";

/// Hands a checked address to the system's default program. It is one argument, never parsed by a shell.
#[cfg(windows)]
fn open(target: &OsStr) -> io::Result<()> {
    Command::new("rundll32")
        .arg("url.dll,FileProtocolHandler")
        .arg(target)
        .spawn()
        .map(drop)
}

/// `xdg-open` knows the default program on every Linux desktop; `gio` is there where it is not.
#[cfg(not(windows))]
fn open(target: &OsStr) -> io::Result<()> {
    let start = |program: &str, prefix: &[&str]| {
        Command::new(program)
            .args(prefix)
            .arg(target)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
    };
    let mut child = match start("xdg-open", &[]) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => start("gio", &["open"]),
        started => started,
    }?;
    // Reaped when it exits, so that it does not linger as a zombie process.
    std::thread::spawn(move || child.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_comma_in_a_folder_does_not_end_it_for_explorer() {
        assert_eq!(
            quoted(Path::new(r"C:\Users\Jane, Doe\backups")),
            r#""C:\Users\Jane, Doe\backups""#
        );
    }

    #[test]
    fn the_description_is_written_for_players() {
        let about = get_about();
        assert_ne!(about.description, env!("CARGO_PKG_DESCRIPTION"));
        for game in ["Genshin Impact", "Honkai: Star Rail", "Zenless Zone Zero"] {
            assert!(about.description.contains(game));
        }
    }

    #[test]
    fn opens_only_listed_links_and_release_pages_of_this_project() {
        for link in [
            REPOSITORY,
            RELEASES,
            ISSUES,
            "https://github.com/Pylxyr/Wishtory/releases/",
            "https://github.com/Pylxyr/Wishtory/releases/tag/v0.1.0",
            "https://github.com/Pylxyr/Wishtory/releases/tag/v1.2.3-rc.1+b5",
            "https://genshin.hoyoverse.com/",
            "https://hsr.hoyoverse.com/",
            "https://zenless.hoyoverse.com/",
            "https://uigf.org/",
            "https://paimon.moe/",
            "https://github.com/MadeBaruna/paimon-moe",
            "https://genshin-impact.fandom.com/",
            "https://honkai-star-rail.fandom.com/",
            "https://zenless-zone-zero.fandom.com/",
        ] {
            assert!(is_allowed(link), "{link}");
        }
        for link in [
            "",
            "https://uigf.org",
            "http://github.com/Pylxyr/Wishtory",
            "https://github.com/Pylxyr/Wishtory-evil",
            "https://github.com/Pylxyr/Wishtory/releasesx",
            "https://github.com/Pylxyr/Wishtory/releases/../../../evil/repo",
            "https://github.com/Pylxyr/Wishtory/releases/tag/%2e%2e/x",
            "https://github.com/Pylxyr/Wishtory/releases/\\..\\..\\evil",
            "https://github.com/Pylxyr/Wishtory/releases/tag/v1?next=https://evil.example",
            "https://github.com/Pylxyr/Wishtory/releases/tag/v1#frag",
            "https://github.com/Pylxyr/Wishtory/releases/tag/v1\n",
            "file:///C:/Windows/System32/calc.exe",
        ] {
            assert!(!is_allowed(link), "{link:?}");
        }
    }
}
