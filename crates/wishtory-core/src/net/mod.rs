//! The one place the app reaches the internet from.
//!
//! * One client for everything ([`http`]), so connections are reused. It speaks HTTPS only, uses the system's
//!   proxy settings and asks for compressed answers. When it cannot connect any more a new one takes its place,
//!   because the proxy may have changed.
//! * One request, one bounded answer ([`Http::exchange`]), given up on when the server goes silent.
//! * One way to try again ([`retry`]): growing pauses, `Retry-After`, and a token that stops it at once.
//! * One error ([`NetError`]) that names the cause and never an address. A history address carries a login key.
//!
//! TLS is rustls with the `ring` provider (the same library the signatures and the backup encryption use), which
//! has to be installed once per process before the first client is built.

#[cfg(test)]
pub(crate) mod testserver;

use crate::{clock, error::AppError};
pub use reqwest::RequestBuilder;
use reqwest::header;
use std::{
    error::Error,
    fmt, io,
    sync::{Arc, LazyLock, Once, PoisonError, RwLock},
    time::{Duration, Instant},
};
use tokio::time::{sleep, timeout};
pub use tokio_util::sync::CancellationToken;
use url::Url;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// A server that sends nothing for this long is given up on. A slow but steady download is not. (reqwest has such
/// a limit too, but starts it when the request does, which would cut every upload short that takes longer.)
const SILENCE_TIMEOUT: Duration = Duration::from_secs(20);
/// How long a client is used at least, however many connections fail.
const RENEWED_AFTER: Duration = Duration::from_secs(1);
/// No upload is expected to be slower than this many bytes a second (half a megabit).
const SLOWEST_UPLOAD: usize = 64 * 1024;
/// Error pages are only read to find out why; nobody needs more than this of one.
const MAX_ERROR_BODY: usize = 64 * 1024;

static TLS: Once = Once::new();

/// Installs the `ring` provider for rustls. Safe to call from anywhere, any number of times.
fn install_tls() {
    TLS.call_once(|| {
        // An error only means another provider was installed first, which is fine.
        // rustls 0.23.48 deprecated this constructor because `ring` has no post-quantum key exchange. The app uses
        // `ring` on purpose (one crypto library, no C build), so it stays until moving to aws-lc-rs is decided on its own.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

/// Wishtory's user agent, HTTPS only.
fn client_builder() -> reqwest::ClientBuilder {
    install_tls();
    reqwest::Client::builder()
        .user_agent(concat!("Wishtory/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .connect_timeout(CONNECT_TIMEOUT)
}

/// The app's way to the internet. Cheap to clone: every copy uses the same connections.
#[derive(Clone)]
pub struct Http(Arc<Shared>);

struct Shared {
    build: Box<dyn Fn() -> Result<reqwest::Client, NetError> + Send + Sync>,
    current: RwLock<Current>,
    /// The least time between two clients.
    renewed_after: Duration,
}

struct Current {
    /// Building fails when the system offers no certificates to check servers with. That is reported by every
    /// request instead of stopping the app, which works offline.
    client: Result<reqwest::Client, NetError>,
    built: Instant,
}

/// The app's one HTTP client.
pub fn http() -> &'static Http {
    static SHARED: LazyLock<Http> =
        LazyLock::new(|| Http::build(RENEWED_AFTER, || finish(client_builder())));
    &SHARED
}

fn finish(builder: reqwest::ClientBuilder) -> Result<reqwest::Client, NetError> {
    let builder = builder.redirect(reqwest::redirect::Policy::custom(|attempt| {
        if redirect_allowed(attempt.previous(), attempt.url()) {
            attempt.follow()
        } else {
            attempt.stop() // the 3xx answer itself is returned, and is not a success
        }
    }));
    Ok(builder.build()?)
}

impl Http {
    fn build(
        renewed_after: Duration,
        build: impl Fn() -> Result<reqwest::Client, NetError> + Send + Sync + 'static,
    ) -> Self {
        let current = Current {
            client: build(),
            built: Instant::now(),
        };
        Self(Arc::new(Shared {
            build: Box::new(build),
            current: RwLock::new(current),
            renewed_after,
        }))
    }

    /// For a server on this machine: plain HTTP, past any proxy, otherwise the same client.
    #[cfg(test)]
    pub(crate) fn for_tests() -> Self {
        Self::build(RENEWED_AFTER, || {
            finish(client_builder().https_only(false).no_proxy())
        })
    }

    /// Makes a new client after a connection that could not be made. The proxy is read when a client is made, and the
    /// person may have switched a VPN or a proxy program on or off since. The certificates are read again too.
    async fn renew(&self) {
        let shared = self.0.clone();
        let renewed = tokio::task::spawn_blocking(move || {
            {
                // Many requests fail together when the connection is gone. One new client is enough for all.
                let mut current = shared
                    .current
                    .write()
                    .unwrap_or_else(PoisonError::into_inner);
                if current.built.elapsed() < shared.renewed_after {
                    return;
                }
                current.built = Instant::now();
            }
            if let Ok(client) = (shared.build)() {
                let mut current = shared
                    .current
                    .write()
                    .unwrap_or_else(PoisonError::into_inner);
                current.client = Ok(client);
            }
        });
        let _ = renewed.await;
    }

    fn request(&self, method: reqwest::Method, url: &str) -> Result<RequestBuilder, NetError> {
        let current = self
            .0
            .current
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        let client = current.client.as_ref().map_err(Clone::clone)?;
        Ok(client.request(method, url))
    }
    pub fn get(&self, url: &str) -> Result<RequestBuilder, NetError> {
        self.request(reqwest::Method::GET, url)
    }
    pub fn post(&self, url: &str) -> Result<RequestBuilder, NetError> {
        self.request(reqwest::Method::POST, url)
    }
    pub fn delete(&self, url: &str) -> Result<RequestBuilder, NetError> {
        self.request(reqwest::Method::DELETE, url)
    }

    /// Downloads one public file, trying again as `backoff` says.
    pub async fn download(
        &self,
        url: &str,
        limits: Limits,
        backoff: Backoff,
    ) -> Result<Vec<u8>, NetError> {
        retry(
            backoff,
            &CancellationToken::new(),
            |_| {},
            || async { Ok(self.exchange(self.get(url)?, limits).await?.success()?) },
        )
        .await
    }

    /// Sends one request and reads its whole answer, never more than `limits` allow.
    pub async fn exchange(
        &self,
        request: RequestBuilder,
        limits: Limits,
    ) -> Result<Reply, NetError> {
        let sent = timeout(limits.begin, request.timeout(limits.total).send()).await;
        match sent {
            Ok(Ok(response)) => read_reply(response, limits).await,
            Ok(Err(e)) => {
                if e.is_connect() {
                    self.renew().await;
                }
                Err(e.into())
            }
            Err(_) => Err(NetError::new(Cause::Timeout)),
        }
    }
}

/// Redirects are refused, because a history address carries a login key and a backup request a token. The one
/// exception is a request that began at GitHub: release files are answered with a redirect to GitHub's own file
/// hosts (`release-assets.githubusercontent.com`, formerly `objects.githubusercontent.com`). It is followed only
/// over HTTPS and only to GitHub-owned hosts.
fn redirect_allowed(previous: &[Url], target: &Url) -> bool {
    let from_github = previous
        .first()
        .and_then(Url::host_str)
        .is_some_and(|host| matches!(host, "github.com" | "api.github.com"));
    from_github
        && previous.len() <= 5
        && target.scheme() == "https"
        && target.host_str().is_some_and(|host| {
            matches!(host, "github.com" | "api.github.com")
                || host.ends_with(".githubusercontent.com")
        })
}

/// What one answer may cost.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Counted after decompression, so a small compressed answer cannot unpack into a huge one.
    max_bytes: usize,
    /// For the whole request, from connecting to the last byte.
    total: Duration,
    /// Until the answer begins.
    begin: Duration,
}

impl Limits {
    pub const fn new(max_bytes: usize, total: Duration) -> Self {
        Self {
            max_bytes,
            total,
            begin: SILENCE_TIMEOUT,
        }
    }
    /// For a request with a body of `sent` bytes: the server answers once it has all of it. The time follows the size,
    /// so that a server that never answers is not waited for as long as the largest upload would take.
    pub const fn upload(max_bytes: usize, sent: usize) -> Self {
        let total = Duration::from_secs(60 + (sent / SLOWEST_UPLOAD) as u64);
        Self {
            max_bytes,
            total,
            begin: total,
        }
    }
}

/// The whole answer to one request, whatever its status.
#[derive(Debug)]
pub struct Reply {
    pub status: u16,
    /// How long the server asked to be left alone.
    pub retry_after: Option<Duration>,
    /// When the server sent it, by its own clock, in seconds of UTC.
    pub sent: Option<i64>,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }
    pub fn is_missing(&self) -> bool {
        self.status == 404
    }

    /// The body of a 2xx answer; any other status is an error.
    pub fn success(self) -> Result<Vec<u8>, NetError> {
        if self.is_success() {
            Ok(self.body)
        } else {
            Err(self.refused())
        }
    }

    /// The error for an answer that is not a success.
    pub fn refused(&self) -> NetError {
        NetError {
            retry_after: self.retry_after,
            ..NetError::new(Cause::Status(self.status))
        }
    }

    /// The body of a 2xx answer, read as JSON.
    pub fn json<T: serde::de::DeserializeOwned>(self) -> Result<T, NetError> {
        serde_json::from_slice(&self.success()?).map_err(|_| NetError::new(Cause::Unreadable))
    }
}

async fn read_reply(mut response: reqwest::Response, limits: Limits) -> Result<Reply, NetError> {
    let status = response.status();
    let said = |name| response.headers().get(name)?.to_str().ok();
    let retry_after = said(header::RETRY_AFTER)
        .and_then(|value| parse_retry_after(value, jiff::Timestamp::now()));
    let sent = said(header::DATE).and_then(clock::from_http);
    // An error page is only read as far as it helps, and one that breaks off does not matter: the status
    // already says what happened.
    let (max_bytes, wanted) = if status.is_success() {
        (limits.max_bytes, true)
    } else {
        (limits.max_bytes.min(MAX_ERROR_BODY), false)
    };
    let too_large = |bytes: u64| wanted && bytes > max_bytes as u64;
    if response.content_length().is_some_and(too_large) {
        return Err(NetError::new(Cause::TooLarge));
    }
    let mut body = Vec::new();
    loop {
        let chunk = match timeout(SILENCE_TIMEOUT, response.chunk()).await {
            Ok(Ok(Some(chunk))) => chunk,
            Ok(Ok(None)) => break,
            _ if !wanted => break,
            Ok(Err(e)) => return Err(e.into()),
            Err(_) => return Err(NetError::new(Cause::Timeout)),
        };
        if body.len() + chunk.len() > max_bytes {
            if wanted {
                return Err(NetError::new(Cause::TooLarge));
            }
            break;
        }
        body.extend_from_slice(&chunk);
    }
    Ok(Reply {
        status: status.as_u16(),
        retry_after,
        sent,
        body,
    })
}

/// `Retry-After` is a number of seconds or a date.
fn parse_retry_after(value: &str, now: jiff::Timestamp) -> Option<Duration> {
    let value = value.trim();
    if let Ok(seconds) = value.parse() {
        return Some(Duration::from_secs(seconds));
    }
    let until = jiff::fmt::rfc2822::parse(value).ok()?.timestamp();
    // A date that has passed means: now is fine.
    Some(Duration::try_from(until.duration_since(now)).unwrap_or_default())
}

// ---------------------------------------------------------------------------------------------
// Trying again
// ---------------------------------------------------------------------------------------------

/// How often to try, and how long to wait in between. Every pause is twice the one before, or what the server
/// asked for if that is longer.
#[derive(Clone, Copy, Debug)]
pub struct Backoff {
    /// Attempts in all, the first one included.
    pub tries: u32,
    pub first: Duration,
    /// No pause is longer. A server that asks for more is not waited for: the error is returned at once.
    pub longest: Duration,
}

impl Backoff {
    /// Pages of the wish history: a person is watching, and giving up loses the pages already read.
    pub const HISTORY: Backoff = Backoff {
        tries: 6,
        first: Duration::from_secs(1),
        longest: Duration::from_secs(60),
    };
    /// Checks and backups that run by themselves and get another chance later anyway.
    pub const BACKGROUND: Backoff = Backoff {
        tries: 3,
        first: Duration::from_secs(1),
        longest: Duration::from_secs(15),
    };
    /// One picture among many on a page.
    pub const PICTURE: Backoff = Backoff {
        tries: 2,
        first: Duration::from_millis(500),
        longest: Duration::from_secs(5),
    };

    /// How long to wait after `failed` attempts; `None` means stop trying.
    fn pause(&self, failed: u32, asked: Option<Duration>) -> Option<Duration> {
        if failed >= self.tries {
            return None;
        }
        let own = self
            .first
            .saturating_mul(2u32.saturating_pow(failed.saturating_sub(1)))
            .min(self.longest);
        let wait = asked.map_or(own, |asked| asked.max(own));
        (wait <= self.longest).then_some(wait)
    }
}

/// Why an attempt did not work.
#[derive(Debug)]
pub enum Failure<E> {
    /// Tried again when the cause is one that passes (see [`NetError::may_pass`]).
    Net(NetError),
    /// The server answered and trying again would not change it (an expired link, for example).
    Final(E),
}

impl<E> From<NetError> for Failure<E> {
    fn from(e: NetError) -> Self {
        Self::Net(e)
    }
}

/// A pause that is about to start, for a status line.
#[derive(Debug)]
pub struct Pause<'a> {
    pub because: &'a NetError,
    pub wait: Duration,
    /// The attempt that follows, counted from 1.
    pub next_try: u32,
    pub tries: u32,
}

/// Runs `attempt` until it works, fails for good, or `backoff` is used up. `stop` ends it at once, in the middle
/// of a request or of a pause, with [`Cause::Cancelled`].
pub async fn retry<T, E, F, Fut>(
    backoff: Backoff,
    stop: &CancellationToken,
    mut waiting: impl FnMut(&Pause<'_>),
    mut attempt: F,
) -> Result<T, E>
where
    E: From<NetError>,
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T, Failure<E>>>,
{
    let cancelled = || E::from(NetError::new(Cause::Cancelled));
    let mut failed = 0;
    loop {
        let outcome = tokio::select! {
            biased;
            () = stop.cancelled() => return Err(cancelled()),
            outcome = attempt() => outcome,
        };
        let error = match outcome {
            Ok(value) => return Ok(value),
            Err(Failure::Final(e)) => return Err(e),
            Err(Failure::Net(e)) => e,
        };
        failed += 1;
        let wait = if error.may_pass() {
            backoff.pause(failed, error.retry_after)
        } else {
            None
        };
        let Some(wait) = wait else {
            return Err(error.into());
        };
        waiting(&Pause {
            because: &error,
            wait,
            next_try: failed + 1,
            tries: backoff.tries,
        });
        tokio::select! {
            () = stop.cancelled() => return Err(cancelled()),
            () = sleep(wait) => {}
        }
    }
}

// ---------------------------------------------------------------------------------------------
// What went wrong
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    /// The name could not be looked up: usually no internet connection.
    NoSuchHost,
    /// No connection to the server.
    Connect,
    /// The server's certificate was not accepted.
    Certificate,
    Timeout,
    /// The connection broke off before the whole answer was there.
    Dropped,
    TooLarge,
    /// The answer is not what this kind of request returns.
    Unreadable,
    /// Any HTTP status that is not a success.
    Status(u16),
    Cancelled,
    Other,
}

/// A failed request. The text names the cause in plain words and is safe to show and to log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetError {
    pub cause: Cause,
    pub retry_after: Option<Duration>,
    /// The system's own words for it ("Connection refused"), when they are safe to repeat.
    detail: Option<String>,
}

impl NetError {
    pub fn new(cause: Cause) -> Self {
        Self {
            cause,
            retry_after: None,
            detail: None,
        }
    }

    /// The server asks for fewer requests, in whatever way it says so: an HTTP status, or a code in the answer.
    pub fn slow_down(retry_after: Option<Duration>) -> Self {
        Self {
            retry_after,
            ..Self::new(Cause::Status(429))
        }
    }

    /// Whether the same request may well work a moment later.
    pub fn may_pass(&self) -> bool {
        match self.cause {
            Cause::NoSuchHost | Cause::Connect | Cause::Timeout | Cause::Dropped => true,
            Cause::Status(status) => matches!(status, 408 | 429 | 500 | 502..=599),
            _ => false,
        }
    }
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.cause {
            Cause::NoSuchHost => f.write_str("the server's name could not be looked up")?,
            Cause::Connect => f.write_str("no connection to the server")?,
            Cause::Certificate => f.write_str("the server's certificate was not accepted")?,
            Cause::Timeout => f.write_str("the server took too long to answer")?,
            Cause::Dropped => f.write_str("the connection was dropped")?,
            Cause::TooLarge => f.write_str("the answer is larger than expected")?,
            Cause::Unreadable => f.write_str("the server's answer could not be read")?,
            Cause::Status(429) => f.write_str("the server asked for fewer requests")?,
            Cause::Status(status) => write!(f, "the server answered with HTTP {status}")?,
            Cause::Cancelled => f.write_str("it was stopped")?,
            Cause::Other => f.write_str("the request failed")?,
        }
        match &self.detail {
            Some(detail) => write!(f, " ({detail})"),
            None => Ok(()),
        }
    }
}

impl Error for NetError {}

impl From<reqwest::Error> for NetError {
    fn from(e: reqwest::Error) -> Self {
        // The address goes first: reqwest prints it, and for a history request it holds the login key.
        let e = e.without_url();
        let (mut lookup, mut certificate) = (false, false);
        let mut root = String::new();
        let mut link: Option<&(dyn Error + 'static)> = Some(&e);
        while let Some(current) = link {
            root = current.to_string();
            lookup |= root.starts_with("dns error");
            certificate |= current.is::<rustls::Error>()
                || current
                    .downcast_ref::<io::Error>()
                    .and_then(io::Error::get_ref)
                    .and_then(|inner| inner.downcast_ref::<rustls::Error>())
                    .is_some();
            link = current.source();
        }
        let cause = if e.is_timeout() {
            Cause::Timeout
        } else if certificate {
            Cause::Certificate
        } else if lookup {
            Cause::NoSuchHost
        } else if e.is_connect() {
            Cause::Connect
        } else if e.is_builder() || e.is_redirect() {
            Cause::Other
        } else {
            Cause::Dropped
        };
        Self {
            detail: safe_detail(&root),
            ..Self::new(cause)
        }
    }
}

/// The innermost error is the system's or the TLS library's. It names no address today; anything that looks like
/// one is left out all the same.
fn safe_detail(text: &str) -> Option<String> {
    let safe = !text.is_empty()
        && text.len() <= 160
        && !text.contains("://")
        && !text.contains(['?', '&', '=', '\n'])
        && !text.to_ascii_lowercase().contains("authkey");
    safe.then(|| text.to_string())
}

impl From<NetError> for AppError {
    fn from(e: NetError) -> Self {
        match e.cause {
            Cause::Status(429) => Self::RateLimited,
            Cause::Status(status) => Self::Api(format!("HTTP {status}")),
            Cause::Cancelled => Self::Message("Stopped.".into()),
            _ => Self::Network(e.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        testserver::{Answer, TestServer},
        *,
    };
    use std::{
        cell::RefCell,
        sync::atomic::{AtomicUsize, Ordering},
    };

    const LIMITS: Limits = Limits::new(1000, Duration::from_secs(5));
    const QUICK: Backoff = Backoff {
        tries: 3,
        first: Duration::from_millis(1),
        longest: Duration::from_millis(20),
    };
    /// Stands for a history link: whatever goes wrong, this must not be in the message.
    const SECRET: &str = "/log?authkey=SECRETKEY&game_biz=hk4e_global";

    async fn get(server: &TestServer, path: &str) -> Result<Vec<u8>, NetError> {
        Http::for_tests()
            .download(&format!("{}{path}", server.url), LIMITS, QUICK)
            .await
    }

    #[tokio::test]
    async fn a_dropped_connection_and_a_busy_server_are_tried_again() {
        let server = TestServer::start(|_, n| match n {
            0 => Answer::ok("complete").cut_after(3),
            1 => Answer::new(503, "busy"),
            _ => Answer::ok("complete"),
        })
        .await;
        assert_eq!(get(&server, "/a").await.unwrap(), b"complete");
        assert_eq!(server.count(), 3);
    }

    #[tokio::test]
    async fn an_answer_that_will_not_change_is_not_asked_for_again() {
        let server = TestServer::start(|_, _| Answer::new(404, "")).await;
        let error = get(&server, "/a").await.unwrap_err();
        assert_eq!(error.cause, Cause::Status(404));
        assert_eq!(server.count(), 1);
    }

    #[tokio::test]
    async fn a_reply_is_never_read_past_its_limit() {
        // Announced as too large, and compressed so that only unpacking it shows the size.
        let packed = miniz_oxide::deflate::compress_to_vec(&vec![0u8; 100_000], 9);
        assert!(packed.len() < LIMITS.max_bytes);
        let mut gzip = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 255];
        gzip.extend_from_slice(&packed);
        gzip.extend_from_slice(&[0; 8]);
        let server = TestServer::start(move |r, _| match r.path() {
            "/large" => Answer::ok(vec![b'x'; 1001]),
            "/packed" => Answer::ok(gzip.clone()).header("Content-Encoding", "gzip"),
            _ => Answer::ok(vec![b'x'; 1000]),
        })
        .await;
        assert_eq!(get(&server, "/fits").await.unwrap().len(), 1000);
        for path in ["/large", "/packed"] {
            let error = get(&server, path).await.unwrap_err();
            assert_eq!(error.cause, Cause::TooLarge, "{path}: {error}");
        }
        assert!(
            server.seen()[0]
                .header("accept-encoding")
                .is_some_and(|v| v.contains("gzip"))
        );
    }

    #[tokio::test]
    async fn an_error_names_its_cause_and_never_the_address() {
        // A port nobody listens on.
        let closed = {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            format!("http://{}", listener.local_addr().unwrap())
        };
        let server = TestServer::start(|_, _| Answer::ok("late").cut_after(1)).await;
        let slow =
            TestServer::start(|_, _| Answer::ok("late").after(Duration::from_secs(30))).await;
        let plain_http_refused = Http::build(RENEWED_AFTER, || finish(client_builder()));
        let http = Http::for_tests();
        let hurried = Limits::new(1000, Duration::from_millis(100));
        let cases = [
            (&http, &closed, LIMITS, Cause::Connect),
            (&http, &server.url, LIMITS, Cause::Dropped),
            (&http, &slow.url, hurried, Cause::Timeout),
            (&plain_http_refused, &server.url, LIMITS, Cause::Other),
        ];
        for (http, base, limits, cause) in cases {
            let error = http
                .download(&format!("{base}{SECRET}"), limits, QUICK)
                .await
                .unwrap_err();
            assert_eq!(error.cause, cause, "{error}");
            for text in [
                error.to_string(),
                format!("{error:?}"),
                AppError::from(error).to_string(),
            ] {
                assert!(!text.contains("SECRETKEY"), "{text}");
                assert!(!text.contains("127.0.0.1"), "{text}");
            }
        }
    }

    #[test]
    fn an_upload_gets_the_time_its_size_needs_and_not_more() {
        let hour = Duration::from_hours(1);
        let megabytes = |n: usize| Limits::upload(1000, n * 1024 * 1024).total;
        // An ordinary backup that gets no answer is given up on soon.
        assert!(megabytes(1) < Duration::from_mins(2));
        // The largest one still gets through on a slow line (half a megabit a second).
        assert!(megabytes(64) > Duration::from_secs(64 * 1024 / 64) && megabytes(64) < hour);
        assert_eq!(Limits::upload(1000, 0).begin, Limits::upload(1000, 0).total);
    }

    #[tokio::test]
    async fn connections_are_reused() {
        let server = TestServer::start(|_, _| Answer::ok("a")).await;
        let http = Http::for_tests();
        for _ in 0..4 {
            http.download(&server.url, LIMITS, QUICK).await.unwrap();
        }
        assert_eq!(server.count(), 4);
        assert_eq!(server.connections(), 1);
    }

    #[tokio::test]
    async fn a_proxy_that_was_switched_off_is_noticed() {
        // The first client was made while a proxy program ran, which is gone now; so is its port.
        let gone = {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            format!("http://{}", listener.local_addr().unwrap())
        };
        let server = TestServer::start(|_, _| Answer::ok("a")).await;
        let made = Arc::new(AtomicUsize::new(0));
        let http = Http::build(Duration::ZERO, {
            let made = made.clone();
            move || {
                let builder = client_builder().https_only(false).no_proxy();
                finish(match made.fetch_add(1, Ordering::SeqCst) {
                    0 => builder.proxy(reqwest::Proxy::all(&gone).unwrap()),
                    _ => builder,
                })
            }
        });
        // A copy made before, like the one every part of the app holds.
        let copy = http.clone();
        let answer = http.download(&server.url, LIMITS, QUICK).await;
        assert_eq!(answer.unwrap(), b"a");
        copy.download(&server.url, LIMITS, QUICK).await.unwrap();
        assert_eq!(made.load(Ordering::SeqCst), 2, "one that works is kept");
    }

    #[tokio::test]
    async fn a_redirect_is_returned_and_not_followed() {
        let server = TestServer::start(|r, _| match r.path() {
            "/start" => Answer::new(302, "").header("Location", "/elsewhere"),
            _ => Answer::ok("followed"),
        })
        .await;
        let error = get(&server, "/start").await.unwrap_err();
        assert_eq!(error.cause, Cause::Status(302));
        assert_eq!(server.count(), 1);
    }

    #[test]
    fn only_github_may_redirect_and_only_to_its_own_hosts() {
        let url = |text: &str| Url::parse(text).unwrap();
        let release = url("https://github.com/Pylxyr/Wishtory/releases/download/x/catalog.json");
        for target in [
            "https://github.com/a",
            "https://objects.githubusercontent.com/a",
            "https://release-assets.githubusercontent.com/a?sig=1",
        ] {
            assert!(
                redirect_allowed(std::slice::from_ref(&release), &url(target)),
                "{target}"
            );
            for start in [
                "https://public-operation-hk4e-sg.hoyoverse.com/gacha_info/api/getGachaLog",
                "https://enka.network/ui/a.png",
                "https://raw.githubusercontent.com/a.png",
                "https://www.googleapis.com/drive/v3/files",
            ] {
                assert!(!redirect_allowed(&[url(start)], &url(target)), "{start}");
            }
        }
        for target in [
            "http://github.com/a",
            "https://github.com.evil.example/a",
            "https://evilgithubusercontent.com/a",
            "https://example.com/a",
        ] {
            assert!(
                !redirect_allowed(std::slice::from_ref(&release), &url(target)),
                "{target}"
            );
        }
        let circles = vec![release.clone(); 6];
        assert!(!redirect_allowed(&circles, &release));
    }

    #[test]
    fn retry_after_is_seconds_or_a_date() {
        let now = "2026-12-22T10:00:00Z".parse().unwrap();
        let read = |text| parse_retry_after(text, now);
        assert_eq!(read(" 7 "), Some(Duration::from_secs(7)));
        assert_eq!(
            read("Tue, 22 Dec 2026 10:00:30 GMT"),
            Some(Duration::from_secs(30))
        );
        assert_eq!(read("Tue, 22 Dec 2026 09:00:00 GMT"), Some(Duration::ZERO));
        assert_eq!(read("soon"), None);
        assert_eq!(read("-5"), None);
    }

    /// Fails with `errors` one after the other, then succeeds; returns the pauses that were announced.
    async fn pauses(
        backoff: Backoff,
        errors: Vec<NetError>,
    ) -> (Result<u32, NetError>, Vec<Duration>, u32) {
        let mut announced = Vec::new();
        let (errors, calls) = (RefCell::new(errors.into_iter()), RefCell::new(0));
        let result = retry(
            backoff,
            &CancellationToken::new(),
            |pause| announced.push(pause.wait),
            || {
                *calls.borrow_mut() += 1;
                let next = errors.borrow_mut().next();
                async move { next.map_or(Ok(7), |e| Err(Failure::Net(e))) }
            },
        )
        .await;
        (result, announced, calls.into_inner())
    }

    #[tokio::test(start_paused = true)]
    async fn pauses_grow_and_follow_the_server() {
        let seconds = |list: &[u64]| list.iter().map(|s| Duration::from_secs(*s)).collect();
        let dropped = || NetError::new(Cause::Dropped);
        let backoff = Backoff {
            tries: 6,
            first: Duration::from_secs(1),
            longest: Duration::from_secs(10),
        };
        let started = tokio::time::Instant::now();
        let (result, waits, _) = pauses(backoff, vec![dropped(); 5]).await;
        assert_eq!((result, waits), (Ok(7), seconds(&[1, 2, 4, 8, 10])));
        assert_eq!(started.elapsed().as_secs(), 25, "the pauses were waited");
        // The attempts are counted: a sixth failure is the last.
        let (result, waits, calls) = pauses(backoff, vec![dropped(); 9]).await;
        assert_eq!((result, waits.len(), calls), (Err(dropped()), 5, 6));
        // The server's own wish wins when it is longer, and ends the matter when it is too long.
        let asked = |s| NetError::slow_down(Some(Duration::from_secs(s)));
        let (result, waits, _) = pauses(backoff, vec![asked(6), asked(1)]).await;
        assert_eq!((result, waits), (Ok(7), seconds(&[6, 2])));
        let (result, waits, _) = pauses(backoff, vec![asked(11)]).await;
        assert_eq!((result, waits), (Err(asked(11)), vec![]));
    }

    #[tokio::test]
    async fn stopping_works_before_during_and_between_attempts() {
        let server = TestServer::start(|r, _| match r.path() {
            "/hangs" => Answer::ok("a").after(Duration::from_secs(60)),
            _ => Answer::new(429, "").header("Retry-After", "50"),
        })
        .await;
        let http = Http::for_tests();
        let run = async |path: &str, stop: &CancellationToken| {
            let mut waited = 0;
            let result: Result<Vec<u8>, NetError> = retry(
                Backoff::HISTORY,
                stop,
                |_| waited += 1,
                || async {
                    let request = http.get(&format!("{}{path}", server.url))?;
                    Ok(http.exchange(request, LIMITS).await?.success()?)
                },
            )
            .await;
            assert_eq!(result.unwrap_err().cause, Cause::Cancelled, "{path}");
            waited
        };
        let started = Instant::now();
        // Stopped before anybody listened: still stopped, and nothing was sent.
        let stopped = CancellationToken::new();
        stopped.cancel();
        assert_eq!(run("/busy", &stopped).await, 0);
        assert_eq!(server.count(), 0);
        for (path, pauses) in [("/hangs", 0), ("/busy", 1)] {
            let stop = CancellationToken::new();
            let soon = stop.clone();
            tokio::spawn(async move {
                sleep(Duration::from_millis(100)).await;
                soon.cancel();
            });
            assert_eq!(run(path, &stop).await, pauses, "{path}");
        }
        assert!(started.elapsed() < Duration::from_secs(10));
    }
}
