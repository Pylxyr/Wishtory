//! Finding the history link in a game's cache.
//! SAFETY: READ-ONLY. The game's Chromium cache file (`data_2`) is opened for reading only, with full share flags so
//! a running game is never blocked. The link carries a login key, so the file is never copied and the link never
//! leaves the memory of this process except in the request to the game's own server.

use crate::{discover, error::AppError, fetch, fsutil, models::Game};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::LazyLock,
};
use url::Url;

/// The most of a cache file that is read. `data_2` is a Chromium block file of 1 KiB blocks. It grows from
/// 8 KiB to at most 8,192 + 64,896 x 1,024 bytes (about 63.4 MiB) before the cache starts a second file
/// (`kBlockHeaderSize` = 8192 and `kMaxBlocks` = (`kBlockHeaderSize` - 80) * 8 in Chromium's
/// `net/disk_cache/blockfile/disk_format_base.h`). 64 MiB therefore never cuts a genuine cache short, and a
/// corrupt, replaced or hostile file cannot make the read, and the scan over it, grow without bound.
const MAX_CACHE_BYTES: u64 = 64 * 1024 * 1024;

/// Reads at most `limit` bytes of a cache file (read-only, see `fsutil`).
fn read_cache(path: &Path, limit: u64) -> std::io::Result<Vec<u8>> {
    fsutil::read_shared_head(path, limit)
}

/// A game update starts a new cache folder and leaves the old ones behind. Links in those have expired.
const MAX_CACHES_PER_INSTALL: usize = 3;

/// The history links in the caches of every install of a game, best guess first. A pure cache read; the caller finds
/// out which of them still works by trying one after the other while a link is refused.
///
/// The newest link of each install comes before the second one of any: with a global and a Chinese install, or two
/// copies of the game, a cache full of expired links must not keep the other install from being tried.
pub fn extract_all(game: Game) -> Result<Vec<String>, AppError> {
    let dirs = discover::find_data_dirs(game)?;
    if dirs.is_empty() {
        return Err(AppError::GameNotFound(game.display()));
    }
    let (links, read_error) = links_in(game, &dirs);
    match (links.is_empty(), read_error) {
        (false, _) => Ok(links),
        (true, Some(e)) => Err(e.into()),
        (true, None) => Err(AppError::HistoryPageNotOpened),
    }
}

/// The links of these installs in the order to try them, and why a cache could not be read when none could.
fn links_in(game: Game, dirs: &[PathBuf]) -> (Vec<String>, Option<io::Error>) {
    let mut read_any = false;
    let mut read_error = None;
    let mut installs: Vec<(std::time::SystemTime, std::vec::IntoIter<String>)> = Vec::new();
    for dir in dirs {
        let mut links = Vec::new();
        let mut newest = std::time::UNIX_EPOCH;
        for (changed, cache) in data_2_candidates(dir)
            .into_iter()
            .take(MAX_CACHES_PER_INSTALL)
        {
            match read_cache(&cache, MAX_CACHE_BYTES) {
                Ok(bytes) => {
                    read_any = true;
                    let found = find_history_urls(game, &bytes);
                    if links.is_empty() && !found.is_empty() {
                        newest = changed;
                    }
                    links.extend(found);
                }
                Err(e) => read_error = Some(e),
            }
        }
        installs.push((newest, links.into_iter()));
    }
    installs.sort_by_key(|(newest, _)| std::cmp::Reverse(*newest));
    let mut ordered = Vec::new();
    loop {
        let before = ordered.len();
        ordered.extend(installs.iter_mut().filter_map(|(_, links)| links.next()));
        if ordered.len() == before {
            break;
        }
    }
    let mut seen = std::collections::HashSet::new();
    ordered.retain(|link| seen.insert(authkey_of(link)));
    (ordered, read_error.filter(|_| !read_any))
}

fn authkey_of(link: &str) -> Option<String> {
    let url = Url::parse(link).ok()?;
    url.query_pairs()
        .find(|(name, _)| name == "authkey")
        .map(|(_, key)| key.into_owned())
}

/// `webCaches/<version>/Cache/Cache_Data/data_2` files with the time they last changed, newest first.
fn data_2_candidates(data_dir: &Path) -> Vec<(std::time::SystemTime, PathBuf)> {
    let mut caches: Vec<_> = fs::read_dir(data_dir.join("webCaches"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path().join("Cache").join("Cache_Data").join("data_2"))
        .filter(|p| p.is_file())
        .map(|p| {
            let changed = fs::metadata(&p).and_then(|m| m.modified());
            (changed.unwrap_or(std::time::UNIX_EPOCH), p)
        })
        .collect();
    caches.sort_by_key(|(changed, _)| std::cmp::Reverse(*changed));
    caches
}

/// Heuristic scan: the cache stores request URLs as plain ASCII. Returns every history link of
/// this game, last occurrence in the file first, one per distinct authkey.
/// The file position is only a hint for recency (the cache reuses blocks), so callers should be
/// ready to try the next candidate when one has expired.
fn find_history_urls(game: Game, bytes: &[u8]) -> Vec<String> {
    static LINK: LazyLock<regex::bytes::Regex> = LazyLock::new(|| {
        regex::bytes::Regex::new(r"https://[\x21-\x7e]+").expect("the pattern is valid")
    });
    let mut seen: Vec<String> = Vec::new();
    let mut out: Vec<String> = Vec::new();
    for m in LINK.find_iter(bytes).collect::<Vec<_>>().into_iter().rev() {
        let Ok(text) = std::str::from_utf8(m.as_bytes()) else {
            continue;
        };
        // The cache also holds what other sites were given: trackers and helper pages pass such links on.
        if fetch::is_history_link(game, text)
            && let Some(key) = authkey_of(text)
            && !seen.contains(&key)
        {
            seen.push(key);
            out.push(text.to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsutil::testkit::Scratch;

    fn blob(parts: &[&str]) -> Vec<u8> {
        let mut b = vec![0u8, 1, 2, 0xff];
        for p in parts {
            b.extend_from_slice(p.as_bytes());
            b.extend_from_slice(&[0, 0, 0, 7]);
        }
        b
    }

    #[test]
    fn the_read_limit_covers_a_full_block_file_but_is_still_a_limit() {
        // 8 KiB header + the most blocks a block file holds, at 1 KiB each.
        let full_block_file = 8192 + 64_896 * 1024;
        assert!(MAX_CACHE_BYTES >= full_block_file);
        assert!(MAX_CACHE_BYTES <= 2 * full_block_file);
    }

    #[test]
    fn a_cache_file_is_read_only_up_to_the_limit() {
        let near = "https://gs.hoyoverse.com/x?authkey=NEAR&game_biz=hk4e_global";
        let far = "https://gs.hoyoverse.com/x?authkey=FAR&game_biz=hk4e_global";
        let mut data = blob(&[near]);
        let cut = data.len() as u64 + 16;
        data.extend(std::iter::repeat_n(0u8, 4096));
        data.extend_from_slice(far.as_bytes());
        let dir = Scratch::new("cache-limit");
        let path = dir.file("data_2", &data);
        let whole = read_cache(&path, u64::MAX).unwrap();
        assert_eq!(find_history_urls(Game::Hk4e, &whole).len(), 2);
        let head = read_cache(&path, cut).unwrap();
        assert_eq!(head.len() as u64, cut);
        assert_eq!(find_history_urls(Game::Hk4e, &head), vec![near.to_string()]);
    }

    /// An install whose cache for `version` last changed `age` seconds ago and holds these links, newest last.
    fn cache(dir: &Scratch, install: &str, version: &str, age: u64, keys: &[&str]) -> PathBuf {
        let links: Vec<String> = keys
            .iter()
            .map(|key| format!("https://gs.hoyoverse.com/x?authkey={key}&game_biz=hk4e_global"))
            .collect();
        let parts: Vec<&str> = links.iter().map(String::as_str).collect();
        let file = dir.file(
            &format!("{install}/webCaches/{version}/Cache/Cache_Data/data_2"),
            blob(&parts),
        );
        let changed = std::time::SystemTime::now() - std::time::Duration::from_secs(age);
        fs::File::options()
            .write(true)
            .open(file)
            .unwrap()
            .set_modified(changed)
            .unwrap();
        dir.join(install)
    }

    fn keys(links: &[String]) -> Vec<String> {
        links.iter().filter_map(|link| authkey_of(link)).collect()
    }

    #[test]
    fn every_install_gets_its_turn_before_a_second_link_of_the_first() {
        let dir = Scratch::new("installs");
        let global = cache(
            &dir,
            "global",
            "2.30",
            10,
            &["old4", "old3", "old2", "old1"],
        );
        cache(&dir, "global", "2.29", 5_000, &["ancient"]);
        let chinese = cache(&dir, "cn", "2.30", 60, &["old", "works"]);
        let empty = cache(&dir, "empty", "2.30", 1, &[]);
        let (links, error) = links_in(
            Game::Hk4e,
            &[empty, chinese, global, dir.join("no-such-install")],
        );
        assert_eq!(
            keys(&links),
            ["old1", "works", "old2", "old", "old3", "old4", "ancient"]
        );
        assert!(error.is_none());
    }

    #[test]
    fn a_link_in_two_caches_is_tried_once() {
        let dir = Scratch::new("twice");
        let one = cache(&dir, "one", "2.30", 10, &["b", "same"]);
        let two = cache(&dir, "two", "2.30", 20, &["c", "same"]);
        let (links, _) = links_in(Game::Hk4e, &[one, two]);
        assert_eq!(keys(&links), ["same", "b", "c"]);
        let (none, error) = links_in(Game::Nap, &[dir.join("one")]);
        assert!(none.is_empty() && error.is_none());
    }

    #[test]
    fn a_link_of_another_site_is_not_taken_for_a_history_link() {
        // Trackers and helper sites pass such links on, so they can stand in the cache behind the real one.
        let real = "https://gs.hoyoverse.com/x?authkey=GOOD&game_biz=hk4e_global";
        let data = blob(&[
            real,
            "https://track.example/x?authkey=BAD&game_biz=hk4e_global",
            "https://hoyoverse.com.example/x?authkey=BAD2&game_biz=hk4e_global",
            "https://track.example/?to=https://gs.hoyoverse.com/x?authkey=BAD3&game_biz=hk4e_global",
        ]);
        assert_eq!(find_history_urls(Game::Hk4e, &data), [real]);
    }

    #[test]
    fn finds_newest_first_dedupes_and_filters_other_games() {
        let a = "https://gs.hoyoverse.com/genshin/event/index.html?authkey_ver=1&authkey=AAA%2B&game_biz=hk4e_global#/log";
        let b =
            "https://gs.hoyoverse.com/genshin/event/index.html?authkey=BBB&game_biz=hk4e_global";
        let sr = "https://hkrpg.hoyoverse.com/x?authkey=ZZZ&game_biz=hkrpg_global";
        let nap = "https://zzz.hoyoverse.com/x?authkey=NAP&game_biz=nap_global";
        let no_key = "https://gs.hoyoverse.com/x?game_biz=hk4e_global";
        let data = blob(&[a, no_key, sr, nap, b, a]);
        let urls = find_history_urls(Game::Hk4e, &data);
        assert_eq!(urls, vec![a.to_string(), b.to_string()]);
        assert_eq!(find_history_urls(Game::Hkrpg, &data), vec![sr.to_string()]);
        assert_eq!(find_history_urls(Game::Nap, &data), vec![nap.to_string()]);
    }
}
