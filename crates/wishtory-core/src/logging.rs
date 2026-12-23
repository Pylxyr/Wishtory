//! Opt-in, in-memory diagnostics log.
//!
//! * Off by default. While off, `wlog!` is a single relaxed atomic load: its format arguments are
//!   never evaluated and nothing is stored.
//! * Entries live only in a bounded ring buffer. The one thing written to the disk is the last crash (see
//!   [`record_crashes`]), because nothing in memory survives one.
//! * Never log history links or authkeys. Messages are also scrubbed defensively in `push`: secrets are cut out, and
//!   account numbers are shortened to their last three digits, so a copied log can be posted in public.

use crate::fsutil;
use serde::Serialize;
use std::{
    collections::VecDeque,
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

/// Parameters whose values are never kept: the game's authkey, and the OAuth values of cloud backup
/// (`token=` also covers `access_token=` and `refresh_token=`).
const SECRET_PARAMS: [&str; 6] = [
    "authkey=",
    "token=",
    "code=",
    "code_verifier=",
    "client_secret=",
    "passphrase=",
];

/// Replaces the value of any secret parameter, in case a message ever carries a link or a form body, and shortens
/// account numbers.
fn scrub(message: &str) -> String {
    let text = SECRET_PARAMS
        .iter()
        .fold(message.to_string(), |text, key| scrub_param(&text, key));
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

fn scrub_param(message: &str, key: &str) -> String {
    let lower = message.to_ascii_lowercase(); // same byte offsets as `message`
    let mut out = String::with_capacity(message.len());
    let mut at = 0;
    while let Some(found) = lower[at..].find(key) {
        let value_start = at + found + key.len();
        out.push_str(&message[at..value_start]);
        out.push_str("<redacted>");
        let rest = &message[value_start..];
        at = value_start
            + rest
                .find(|c: char| c == '&' || c.is_whitespace() || c == '"' || c == '\'')
                .unwrap_or(rest.len());
    }
    out.push_str(&message[at..]);
    out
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
    let before = std::panic::take_hook();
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
        before(info);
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

    #[test]
    fn game_and_cloud_secrets_are_redacted() {
        let line = "GET https://x.example/h?authkey=AAA%2B&game_biz=hk4e&code=4/0Abc&state=S \
                    refresh_token=1//RT access_token=ya29.AT client_secret=GOCSPX-x passphrase=hunter2 done";
        let out = scrub(line);
        for secret in ["AAA", "4/0Abc", "1//RT", "ya29.AT", "GOCSPX-x", "hunter2"] {
            assert!(!out.contains(secret), "{secret} leaked: {out}");
        }
        // Everything around the secrets survives.
        assert!(out.contains("game_biz=hk4e") && out.contains("state=S") && out.ends_with("done"));
    }

    #[test]
    fn text_without_secrets_is_unchanged() {
        let line = "cloud: backup uploaded (51234 bytes), status 200 OK";
        assert_eq!(scrub(line), line);
    }

    #[test]
    fn account_numbers_are_shortened_and_other_numbers_are_not() {
        assert_eq!(
            scrub("hk4e 812345678: item 10000002, pull 1790000000000000123, nap 1300123456"),
            "hk4e …678: item 10000002, pull 1790000000000000123, nap …456"
        );
        assert_eq!(scrub("812345678"), "…678");
    }

    #[test]
    fn a_crash_is_written_down_without_what_it_must_not_hold() {
        let dir = Scratch::new("crash");
        record_crashes(&dir);
        let crashed = std::thread::spawn(|| {
            panic!("no page for 812345678 at https://x.example/log?authkey=SECRET&page=1")
        })
        .join();
        assert!(crashed.is_err());
        let text = last_crash(&dir.join("last-crash.txt")).unwrap();
        assert!(text.contains("logging.rs:"), "{text}");
        assert!(text.contains(env!("CARGO_PKG_VERSION")), "{text}");
        assert!(
            !text.contains("SECRET") && !text.contains("812345678"),
            "{text}"
        );
    }
}
