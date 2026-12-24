//! Opt-in, in-memory diagnostics log.
//!
//! * Off by default. While off, `wlog!` is a single relaxed atomic load: its format arguments are
//!   never evaluated and nothing is stored.
//! * Entries live only in a bounded ring buffer. The one thing written to the disk is the last crash (see
//!   [`record_crashes`]), because nothing in memory survives one.
//! * Never log history links or authkeys. Messages are also scrubbed defensively in `push`: links, secrets, email
//!   addresses and the name of the home folder are cut out, and account numbers are shortened to their last three
//!   digits, so a copied log can be posted in public.

use crate::fsutil;
use regex::Regex;
use serde::Serialize;
use std::{
    backtrace::{Backtrace, BacktraceStatus},
    borrow::Cow,
    collections::VecDeque,
    io::{self, Write as _},
    path::{Path, PathBuf},
    sync::{
        LazyLock, Mutex, MutexGuard, OnceLock, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};

const CAPACITY: usize = 1000;
const MAX_MESSAGE_CHARS: usize = 600;

#[derive(Clone, Copy)]
pub enum Level {
    /// Fine detail. The interface has three levels, so it is shown as information.
    Debug,
    Info,
    Warn,
    Error,
}

impl Level {
    fn as_str(self) -> &'static str {
        match self {
            Level::Debug | Level::Info => "info",
            Level::Warn => "warn",
            Level::Error => "error",
        }
    }
}

#[derive(Clone, Serialize)]
pub struct LogEntry {
    pub seq: u64,
    pub time: String,
    pub level: &'static str,
    pub source: String,
    pub message: String,
}

static ENABLED: AtomicBool = AtomicBool::new(false);
static SEQ: AtomicU64 = AtomicU64::new(1);
static BUFFER: LazyLock<Mutex<VecDeque<LogEntry>>> =
    LazyLock::new(|| Mutex::new(VecDeque::with_capacity(CAPACITY)));
/// Where the last crash is written down.
static CRASH_FILE: OnceLock<PathBuf> = OnceLock::new();

fn buffer() -> MutexGuard<'static, VecDeque<LogEntry>> {
    BUFFER.lock().unwrap_or_else(PoisonError::into_inner)
}

#[inline]
pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// What a message must not hold, each with what is written in its place. Nothing in the app logs any of it on purpose;
/// an error text from the system or a library may.
static CUTS: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
    // `name=value`, also inside a link that was encoded once more, `"name":"value"` and `name: "value"`.
    const SEPARATOR: &str = r#"\\?["']?\s*(?::|=|%3D)\s*"#;
    const QUOTED: &str = r#"(?:\\"[^"]*"?|"(?:[^"\\]|\\.)*"?)"#;
    const PLAIN: &str = r#"(?:[^\s&"',;%<]|%[^2]|%2[^6])+"#;
    // The game's login key, and what Google's sign-in uses.
    const NAME: &str = "(?:^|[^a-z])(?:[a-z_]*(?:authkey|client_secret|verifier|token)|code)";
    let cut = |pattern: &str, instead: &'static str| {
        let regex = Regex::new(&format!("(?i){pattern}")).expect("the pattern is valid");
        (regex, instead)
    };
    let mut cuts = vec![
        // A link as a whole: the login key is one part of it, and the others name the person's account.
        cut(
            r#"[a-z][a-z0-9+.-]*(?:://|%3A%2F%2F)[^\s"'<>()`]+"#,
            "<link>",
        ),
        // Without quotes nobody can tell where a passphrase ends, so the rest of the line goes.
        cut(
            &format!(r"(passphrase{SEPARATOR}(?:Some\()?)(?:{QUOTED}|[^<\n][^\n]*)"),
            "$1<removed>",
        ),
        cut(
            &format!(r"({NAME}{SEPARATOR}(?:Some\()?){QUOTED}"),
            "$1<removed>",
        ),
        cut(
            &format!(r#"({NAME}\\?["']?\s*(?:=|%3D)\s*){PLAIN}"#),
            "$1<removed>",
        ),
        cut(r#"(bearer\s+)[^\s"'<]+"#, "$1<removed>"),
        cut(r"[\w.+%-]+@[\w-]+(?:\.[\w-]+)+", "<email>"),
        // Folders carry the name of the person on both systems, and so does a drive that Linux connected.
        cut(
            r#"([\\/](?:users|home|media)[\\/]+)[^\\/\n"':;,()<>]+"#,
            "$1<name>",
        ),
    ];
    // The home folder can also be somewhere else. Either slash, and any number of them, stands for its own.
    if let Some(home) = dirs::home_dir().filter(|home| home.components().count() > 1) {
        let home = regex::escape(&home.to_string_lossy()).replace(r"\\", r"[\\/]+");
        cuts.insert(0, cut(&home, "~"));
    }
    cuts
});

/// The message without links, secrets, email addresses and names of people, and with account numbers shortened.
fn scrub(message: &str) -> String {
    let text = CUTS
        .iter()
        .fold(message.to_string(), |text, (cut, instead)| {
            match cut.replace_all(&text, *instead) {
                Cow::Borrowed(_) => text,
                Cow::Owned(changed) => changed,
            }
        });
    shorten_uids(&text)
}

/// Every number of 9 or 10 digits, the length of an account number in all three games, keeps its last three digits.
/// Item ids (at most 8 digits) and pull ids (19) stay readable.
fn shorten_uids(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(|c: char| c.is_ascii_digit()) {
        let digits = rest[start..]
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len() - start);
        let (number, after) = (&rest[start..start + digits], &rest[start + digits..]);
        out.push_str(&rest[..start]);
        if matches!(digits, 9 | 10) {
            out.push('…');
            out.push_str(&number[digits - 3..]);
        } else {
            out.push_str(number);
        }
        rest = after;
    }
    out + rest
}

fn cleaned(message: &str) -> String {
    let message = scrub(message);
    match message.char_indices().nth(MAX_MESSAGE_CHARS) {
        Some((end, _)) => message[..end].to_string() + "…",
        None => message,
    }
}

pub fn push(level: Level, source: &str, message: &str) {
    let entry = LogEntry {
        seq: SEQ.fetch_add(1, Ordering::Relaxed),
        time: jiff::ZonedDateTime::now()
            .strftime("%Y-%m-%d %H:%M:%S%.3f")
            .to_string(),
        level: level.as_str(),
        source: source.trim_start_matches("wishtory::").to_string(),
        message: cleaned(message),
    };
    let mut entries = buffer();
    if entries.len() >= CAPACITY {
        entries.pop_front();
    }
    entries.push_back(entry);
}

/// `wlog!(Level::Info, "fetched {n} pulls")`. Arguments are only evaluated when logging is on.
macro_rules! wlog {
    ($level:expr, $($arg:tt)*) => {
        if $crate::logging::enabled() {
            $crate::logging::push($level, module_path!(), &format!($($arg)*));
        }
    };
}

pub fn set_logging_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::Relaxed);
    if enabled {
        wlog!(
            Level::Info,
            "Logging is on (kept in memory, last {CAPACITY} lines)"
        );
        if let Some(crash) = CRASH_FILE.get().and_then(|path| last_crash(path)) {
            wlog!(Level::Error, "The last crash: {crash}");
        }
    } else {
        clear_logs(); // nothing lingers once switched off
    }
}

pub fn get_logs() -> Vec<LogEntry> {
    if enabled() {
        buffer().iter().cloned().collect()
    } else {
        Vec::new()
    }
}

pub fn clear_logs() {
    buffer().clear();
}

/// Writes every crash to `last-crash.txt` in Wishtory's data folder: when, which version, where in the code and the
/// message, scrubbed like a log line. It replaces the one before it, is never sent anywhere, and is shown at the top
/// of the log the next time logging is switched on.
pub fn record_crashes(dir: &Path) {
    let path = dir.join("last-crash.txt");
    if CRASH_FILE.set(path.clone()).is_err() {
        return; // already installed
    }
    std::panic::set_hook(Box::new(move |info| {
        let place = info
            .location()
            .map_or_else(String::new, |at| format!(" at {}:{}", at.file(), at.line()));
        let message = info.payload_as_str().unwrap_or("no message");
        let text = cleaned(&format!(
            "Wishtory {} stopped{place}: {message}",
            env!("CARGO_PKG_VERSION")
        ));
        let line = format!(
            "{} {text}\n",
            jiff::Timestamp::now().strftime("%Y-%m-%dT%H:%M:%SZ")
        );
        let _ = fsutil::write_atomic(&path, line.as_bytes());
        wlog!(Level::Error, "{text}");
        // In the place of Rust's own message, which would hold everything that was cut out here. Many Linux desktops
        // keep what an app writes to its error output.
        let trace = Backtrace::capture(); // empty unless RUST_BACKTRACE is set
        let trace = match trace.status() {
            BacktraceStatus::Captured => format!("stack backtrace:\n{trace}"),
            _ => String::new(),
        };
        let _ = io::stderr().write_all(format!("{line}{trace}").as_bytes());
    }));
}

fn last_crash(path: &Path) -> Option<String> {
    let bytes = fsutil::read_shared_head(path, 4096).ok()?;
    let text = String::from_utf8_lossy(&bytes).trim().to_string();
    (!text.is_empty()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::{last_crash, record_crashes, scrub};
    use crate::fsutil::testkit::Scratch;
    use std::{env, path::Path, process::Command};

    #[test]
    fn a_link_goes_as_a_whole() {
        for link in [
            "https://x.example/log?authkey=AAA%2B&game_biz=hk4e#/log",
            "HTTPS://x.example/log?authkey=AAA",
            "http://127.0.0.1:4711/?code=AAA&state=S",
            "https%3A%2F%2Fx.example%2Flog%3Fauthkey%3DAAA%26a%3Db",
            "file:///C:/Users/Jane/AAA.json",
        ] {
            assert_eq!(
                scrub(&format!("no answer from {link} yet")),
                "no answer from <link> yet"
            );
            assert_eq!(
                scrub(&format!("({link}): \"{link}\"")),
                "(<link>): \"<link>\""
            );
        }
    }

    #[test]
    fn secrets_are_cut_out_however_they_are_written() {
        for (line, cleaned) in [
            ("a=1&authkey=AAA%2B&b=2", "a=1&authkey=<removed>&b=2"),
            (
                "a%3D1%26authkey%3DAAA%26b%3D2",
                "a%3D1%26authkey%3D<removed>%26b%3D2",
            ),
            (
                r#"{"authkey":"AAA","a":1}"#,
                r#"{"authkey":<removed>,"a":1}"#,
            ),
            (
                r#"{\"authkey\":\"AAA\",\"a\":1}"#,
                r#"{\"authkey\":<removed>,\"a\":1}"#,
            ),
            (
                "code=4/0Abc&state=S refresh_token=1//RT access_token=ya29.AT client_secret=GOCSPX-x",
                "code=<removed>&state=S refresh_token=<removed> access_token=<removed> client_secret=<removed>",
            ),
            (
                r#"Token { access_token: "ya29.AT", expires: 3 }"#,
                "Token { access_token: <removed>, expires: 3 }",
            ),
            (
                "Authorization: Bearer ya29.AT done",
                "Authorization: Bearer <removed> done",
            ),
            // Passphrases have spaces, quotes and anything else in them.
            (
                r#"passphrase: "horse battery \" staple", b"#,
                "passphrase: <removed>, b",
            ),
            (
                r#"passphrase: Some("horse battery"), b"#,
                "passphrase: Some(<removed>), b",
            ),
            (
                "passphrase=horse battery & staple\nnext",
                "passphrase=<removed>\nnext",
            ),
        ] {
            assert_eq!(scrub(line), cleaned, "{line}");
        }
    }

    #[test]
    fn email_addresses_and_the_name_in_a_path_are_cut_out() {
        for (line, cleaned) in [
            (
                "signed in as jane.doe+x@mail.example.com.",
                "signed in as <email>.",
            ),
            (
                r"C:\Users\Jane Doe\AppData\Roaming\a.json: denied",
                r"C:\Users\<name>\AppData\Roaming\a.json: denied",
            ),
            (
                r#""C:\\Users\\Jane Doe\\AppData" and D:/users/jane/x"#,
                r#""C:\\Users\\<name>\\AppData" and D:/users/<name>/x"#,
            ),
            (
                "/home/jane/.local/share/a.db: denied",
                "/home/<name>/.local/share/a.db: denied",
            ),
            ("/var/home/jane: denied", "/var/home/<name>: denied"),
            ("/run/media/jane/Games/a", "/run/media/<name>/Games/a"),
        ] {
            assert_eq!(scrub(line), cleaned, "{line}");
        }
        // A home folder in an unusual place.
        let home = dirs::home_dir().unwrap().join("x");
        assert!(
            !scrub(&home.display().to_string()).contains(home.parent().unwrap().to_str().unwrap())
        );
    }

    #[test]
    fn text_without_secrets_is_unchanged() {
        for line in [
            "cloud: backup uploaded (51234 bytes), status 200 OK",
            "retcode=-101, code: 5, no passphrase is saved, the authkey is too old",
            "settings: /usr/share/a.json at crates/wishtory-core/src/logging.rs:12",
        ] {
            assert_eq!(scrub(line), line);
        }
    }

    #[test]
    fn account_numbers_are_shortened_and_other_numbers_are_not() {
        assert_eq!(
            scrub("hk4e 812345678: item 10000002, pull 1790000000000000123, nap 1300123456"),
            "hk4e …678: item 10000002, pull 1790000000000000123, nap …456"
        );
        assert_eq!(scrub("812345678"), "…678");
    }

    /// Where [`crash`] writes its note.
    const CRASH_DIR: &str = "WISHTORY_TEST_CRASH_DIR";

    #[test]
    fn a_crash_is_written_down_without_what_it_must_not_hold() {
        // In a process of its own, because the error output counts too: many Linux desktops keep it.
        let dir = Scratch::new("crash");
        let ended = Command::new(env::current_exe().unwrap())
            .args([
                "--exact",
                "--ignored",
                "--nocapture",
                "logging::tests::crash",
            ])
            .env(CRASH_DIR, &*dir)
            .env("RUST_BACKTRACE", "1")
            .output()
            .unwrap();
        let note = last_crash(&dir.join("last-crash.txt")).unwrap();
        let errors = String::from_utf8_lossy(&ended.stderr);
        for text in [note.as_str(), &errors] {
            assert!(text.contains("logging.rs:"), "{text}");
            assert!(text.contains(env!("CARGO_PKG_VERSION")), "{text}");
            assert!(text.contains("no page for …678 at <link>"), "{text}");
            assert!(!text.contains("SECRET"), "{text}");
        }
        assert!(
            errors.contains("backtrace"),
            "asked for with RUST_BACKTRACE: {errors}"
        );
    }

    #[test]
    #[ignore = "started by the test above, in a process of its own"]
    fn crash() {
        record_crashes(Path::new(&env::var_os(CRASH_DIR).unwrap()));
        let crashed = std::thread::spawn(|| {
            panic!("no page for 812345678 at https://x.example/log?authkey=SECRET&page=1")
        })
        .join();
        assert!(crashed.is_err());
    }
}
