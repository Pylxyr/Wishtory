//! One feed: the copy in use, and the signed copies kept on disk.

use super::feed::{Feed, max_envelope_bytes, open_envelope};
use crate::fsutil::write_atomic;
use std::{
    cmp::Reverse,
    io,
    path::{Path, PathBuf},
    sync::{Arc, PoisonError, RwLock},
};

/// The current copy of one feed plus its on-disk cache of verified envelopes. It never downloads
/// by itself: a release (see `ReleaseStore`) decides which copy of each feed is current.
pub struct FeedStore<F: Feed> {
    current: RwLock<Arc<F>>,
    cache_dir: PathBuf,
}

/// Cached envelopes are named `<version>.json`.
fn cache_dir<F: Feed>(app_data: &Path) -> PathBuf {
    app_data.join(format!("{}-cache", F::ASSET))
}

pub(super) fn read_limited(path: &Path, max: usize) -> Option<Vec<u8>> {
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > max as u64 {
        return None;
    }
    std::fs::read(path).ok()
}

fn read_cached<F: Feed>(path: &Path, version: u64, key: Option<&[u8]>) -> Option<F> {
    let envelope = read_limited(path, max_envelope_bytes::<F>())?;
    open_envelope::<F>(&envelope, key)
        .ok()
        .filter(|document| document.version() == version)
}

/// The versions kept on disk that still verify, newest first. Each is only read when it is asked for.
pub(super) fn cached<F: Feed>(app_data: &Path, key: Option<&[u8]>) -> impl Iterator<Item = F> {
    let mut files: Vec<(u64, PathBuf)> = std::fs::read_dir(cache_dir::<F>(app_data))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            Some((version_of(&path)?, path))
        })
        .collect();
    files.sort_by_key(|(version, _)| Reverse(*version));
    files
        .into_iter()
        .filter_map(move |(version, path)| read_cached(&path, version, key))
}

fn version_of(path: &Path) -> Option<u64> {
    path.file_name()?
        .to_str()?
        .strip_suffix(".json")?
        .parse()
        .ok()
}

/// Deletes the cached versions of `F` that are not in `keep`, and files that an interrupted write left.
pub(super) fn prune<F: Feed>(app_data: &Path, keep: &[u64]) {
    let files = std::fs::read_dir(cache_dir::<F>(app_data));
    for entry in files.into_iter().flatten().flatten() {
        let path = entry.path();
        let outdated = match version_of(&path) {
            Some(version) => !keep.contains(&version),
            None => entry.file_name().to_string_lossy().contains(".tmp"),
        };
        if outdated {
            let _ = std::fs::remove_file(path);
        }
    }
}

impl<F: Feed> FeedStore<F> {
    /// The copy bundled in this app.
    #[cfg(test)]
    pub fn open(app_data: &Path) -> Self {
        Self::new(app_data, F::bundled())
    }

    pub(super) fn new(app_data: &Path, current: F) -> Self {
        Self {
            current: RwLock::new(Arc::new(current)),
            cache_dir: cache_dir::<F>(app_data),
        }
    }

    /// The copy a release names: the signed copy on disk with exactly `version`, or the bundled one when that is
    /// its version. The signed one goes first, because the number in a bundled file is set by hand: a build between
    /// two releases can carry the number of a published file and other contents. `None` when neither exists, so
    /// a release that cannot be loaded whole is never loaded in part.
    pub(super) fn open_exact(
        app_data: &Path,
        version: u64,
        bundled: &F,
        key: Option<&[u8]>,
    ) -> Option<Self> {
        let path = cache_dir::<F>(app_data).join(format!("{version}.json"));
        let named = read_cached(&path, version, key)
            .or_else(|| (bundled.version() == version).then(|| bundled.clone()))?;
        Some(Self::new(app_data, named))
    }

    /// Cheap: callers share one immutable copy.
    pub fn current(&self) -> Arc<F> {
        self.current
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(super) fn set_current(&self, document: Arc<F>) {
        *self.current.write().unwrap_or_else(PoisonError::into_inner) = document;
    }

    pub(super) fn cache_file(&self, version: u64) -> PathBuf {
        self.cache_dir.join(format!("{version}.json"))
    }

    /// Keeps a downloaded and verified envelope on disk without using it. It replaces whatever is there under the
    /// same number: a damaged file, or one that was published again with a correction.
    pub(super) fn cache(&self, version: u64, envelope: &[u8]) -> io::Result<()> {
        let file = self.cache_file(version);
        if read_limited(&file, envelope.len()).is_some_and(|kept| kept == envelope) {
            return Ok(());
        }
        std::fs::create_dir_all(&self.cache_dir)?;
        write_atomic(&file, envelope)
    }
}

#[cfg(test)]
mod tests {
    use super::{super::testkit, *};
    use crate::{
        catalog::{Catalog, CatalogStore},
        fsutil::testkit::Scratch,
    };
    use std::fs;

    fn folder(dir: &Scratch) -> PathBuf {
        let folder = cache_dir::<Catalog>(dir);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn cached_copies_are_tried_newest_first_and_bad_ones_are_passed_over() {
        let dir = Scratch::new("cached");
        let key = testkit::public_key();
        let versions = || -> Vec<u64> {
            cached::<Catalog>(&dir, Some(&key))
                .map(|c| c.catalog_version)
                .collect()
        };
        assert!(versions().is_empty());
        let folder = folder(&dir);
        fs::write(folder.join("2.json"), testkit::sign_catalog(2)).unwrap();
        fs::write(folder.join("10.json"), testkit::sign_catalog(10)).unwrap();
        fs::write(folder.join("11.json"), b"damaged newest copy").unwrap();
        fs::write(folder.join("12.json"), testkit::sign_catalog(3)).unwrap();
        fs::write(folder.join("notes.txt"), b"ignored").unwrap();
        assert_eq!(versions(), [10, 2]);
    }

    #[test]
    fn a_release_loads_the_named_version_or_nothing() {
        let dir = Scratch::new("named");
        let folder = folder(&dir);
        let key = testkit::public_key();
        fs::write(folder.join("2.json"), testkit::sign_catalog(2)).unwrap();
        let mut bundled = Catalog::bundled();
        bundled.catalog_version = 1;
        let named = |version| CatalogStore::open_exact(&dir, version, &bundled, Some(&key));
        assert_eq!(named(2).unwrap().current().catalog_version, 2);
        // The bundled copy serves its own version; any other version must be on disk.
        assert_eq!(named(1).unwrap().current().catalog_version, 1);
        assert!(named(3).is_none());
        fs::write(folder.join("2.json"), b"tampered").unwrap();
        assert!(named(2).is_none());
    }

    #[test]
    fn the_signed_copy_wins_over_a_bundled_one_with_the_same_number() {
        let dir = Scratch::new("same-number");
        let folder = folder(&dir);
        let mut bundled = Catalog::bundled();
        bundled.catalog_version = 2;
        bundled.items.truncate(5);
        fs::write(folder.join("2.json"), testkit::sign_catalog(2)).unwrap();
        let key = testkit::public_key();
        let named = || CatalogStore::open_exact(&dir, 2, &bundled, Some(&key)).unwrap();
        assert!(named().current().items.len() > 5);
        // Damaged, it is no better than nothing.
        fs::write(folder.join("2.json"), b"damaged").unwrap();
        assert_eq!(named().current().items.len(), 5);
    }

    #[test]
    fn a_downloaded_copy_replaces_a_different_one_with_the_same_number() {
        let dir = Scratch::new("replace");
        let store = CatalogStore::open(&dir);
        let folder = folder(&dir);
        for kept in [b"partial".to_vec(), testkit::sign_catalog(7)] {
            fs::write(folder.join("7.json"), kept).unwrap();
            store.cache(7, b"the file as published last").unwrap();
            assert_eq!(
                fs::read(folder.join("7.json")).unwrap(),
                b"the file as published last"
            );
        }
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
    }

    #[test]
    fn pruning_keeps_what_it_is_told_to_and_files_that_are_not_ours() {
        let dir = Scratch::new("prune");
        let folder = folder(&dir);
        for name in [
            "1.json",
            "2.json",
            "3.json",
            ".4-99.tmp",
            "3.json.tmp-99-1",
            "notes.txt",
        ] {
            fs::write(folder.join(name), b"x").unwrap();
        }
        prune::<Catalog>(&dir, &[2, 3]);
        let mut left: Vec<_> = fs::read_dir(&folder)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(left, ["2.json", "3.json", "notes.txt"]);
    }
}
