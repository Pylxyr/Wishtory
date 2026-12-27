//! The app's two ways of touching files: reading a game's files without getting in its way, and writing one of
//! Wishtory's own files or an export in one step.
//!
//! SAFETY: a game file is opened for reading only and with every sharing flag, so a running game is never blocked.
//! It is never copied anywhere: the cache that holds the history link also holds the login key in it, and a copy in
//! a temporary folder could be read by others or be left behind.

use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

/// Reads a whole file, also while a game has it open for writing.
pub fn read_shared(path: &Path) -> io::Result<Vec<u8>> {
    read_shared_head(path, u64::MAX)
}

/// Like `read_shared`, but reads at most the first `max_bytes` (a huge log whose interesting
/// lines are all near the start does not have to be loaded whole).
pub fn read_shared_head(path: &Path, max_bytes: u64) -> io::Result<Vec<u8>> {
    let mut options = fs::OpenOptions::new();
    options.read(true); // never write
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(0x1 | 0x2 | 0x4); // FILE_SHARE_READ | WRITE | DELETE
    }
    let mut buffer = Vec::new();
    options
        .open(path)?
        .take(max_bytes)
        .read_to_end(&mut buffer)?;
    Ok(buffer)
}

/// Writes a file in one step: a temporary file next to it, flushed to the disk, then a rename. Whatever interrupts it
/// (a crash, a power cut, a full disk), the file is either the old or the new one. Only its owner can read it: an
/// export or the settings hold account numbers, and sharing them is up to the owner.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    replace(path, bytes, true)
}

/// The same for a file that can be made again: it is not waited for until it is on the disk, so a power cut may leave
/// an empty one. Whoever reads it has to check it.
pub fn write_replaceable(path: &Path, bytes: &[u8]) -> io::Result<()> {
    replace(path, bytes, false)
}

fn replace(path: &Path, bytes: &[u8], flush: bool) -> io::Result<()> {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let mut name = path
        .file_name()
        .ok_or(io::ErrorKind::InvalidInput)?
        .to_os_string();
    name.push(format!(
        ".tmp-{}-{}",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let tmp = path.with_file_name(name);
    let written = (|| {
        // Left by an earlier process that had the same number and was stopped half-way.
        let _ = fs::remove_file(&tmp);
        // `create_new` never follows a link somebody else put there.
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut out = options.open(&tmp)?;
        out.write_all(bytes)?;
        if flush {
            out.sync_all()?;
        }
        drop(out);
        fs::rename(&tmp, path)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    // The rename itself is only safe from a power cut once the folder is on the disk too. Windows has no such call
    // and does not need it.
    #[cfg(unix)]
    if flush
        && written.is_ok()
        && let Some(folder) = path.parent()
        && let Ok(folder) = fs::File::open(folder)
    {
        let _ = folder.sync_all();
    }
    written
}

#[cfg(test)]
pub(crate) mod testkit {
    use std::{
        ops::Deref,
        path::{Path, PathBuf},
        sync::{
            Arc, Mutex,
            atomic::{AtomicU64, Ordering},
        },
    };

    /// The power of a test's PC. Everything the PC saves asks it first, so a test can let the app stop between any
    /// two saves: nothing after that one reaches the disk or the credential store.
    #[derive(Clone, Default)]
    pub struct Power(Arc<Mutex<Option<usize>>>);

    impl Power {
        /// It goes out after this many more saves; `None` means it stays on.
        pub fn lasts(&self, saves: Option<usize>) {
            *self.0.lock().unwrap() = saves;
        }
        /// Whether one more save gets through.
        pub fn save(&self) -> std::io::Result<()> {
            match &mut *self.0.lock().unwrap() {
                None => Ok(()),
                Some(0) => Err(std::io::Error::other("the power is out")),
                Some(left) => {
                    *left -= 1;
                    Ok(())
                }
            }
        }
        /// Whether a save was lost.
        pub fn is_out(&self) -> bool {
            *self.0.lock().unwrap() == Some(0)
        }
    }

    /// An empty folder of one test, deleted with the value.
    pub struct Scratch(PathBuf);

    impl Scratch {
        pub fn new(name: &str) -> Self {
            static SEQ: AtomicU64 = AtomicU64::new(0);
            let dir = std::env::temp_dir().join(format!(
                "wishtory-{name}-{}-{}",
                std::process::id(),
                SEQ.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
        /// A folder inside, created with everything above it. (Only the tests about Wine need one.)
        #[cfg(unix)]
        pub fn dir(&self, path: &str) -> PathBuf {
            let dir = self.0.join(path);
            std::fs::create_dir_all(&dir).unwrap();
            dir
        }
        /// A file inside, created with everything above it.
        pub fn file(&self, path: &str, contents: impl AsRef<[u8]>) -> PathBuf {
            let file = self.0.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, contents).unwrap();
            file
        }
        /// The names of the files directly inside, sorted.
        pub fn names(&self) -> Vec<String> {
            let mut names: Vec<String> = std::fs::read_dir(&self.0)
                .unwrap()
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        }
    }
    impl Deref for Scratch {
        type Target = Path;
        fn deref(&self) -> &Path {
            &self.0
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{testkit::Scratch, *};

    #[test]
    fn head_reads_stop_at_the_limit() {
        let dir = Scratch::new("head");
        let path = dir.join("a.bin");
        fs::write(&path, b"0123456789").unwrap();
        assert_eq!(read_shared_head(&path, 4).unwrap(), b"0123");
        assert_eq!(read_shared_head(&path, 100).unwrap(), b"0123456789");
        assert_eq!(read_shared(&path).unwrap(), b"0123456789");
        assert!(read_shared(&dir.join("missing")).is_err());
    }

    #[test]
    fn a_file_is_replaced_whole_and_nothing_else_is_left() {
        let dir = Scratch::new("atomic");
        let path = dir.join("settings.json");
        write_atomic(&path, b"one").unwrap();
        write_atomic(&path, b"two").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two");
        assert_eq!(dir.names(), ["settings.json"]);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "for its owner only");
        }
        // A failed write changes nothing: here the target is a folder, which no rename replaces.
        let folder = dir.join("folder");
        fs::create_dir_all(folder.join("inside")).unwrap();
        assert!(write_atomic(&folder, b"three").is_err());
        assert_eq!(dir.names(), ["folder", "settings.json"]);
    }
}
