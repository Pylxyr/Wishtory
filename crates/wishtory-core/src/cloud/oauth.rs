//! Google sign-in for a desktop app: the OAuth 2.0 authorization-code flow with PKCE (RFC 7636) and
//! a loopback redirect (RFC 8252). Wishtory asks for exactly one permission, the Drive *app data*
//! folder: a hidden folder that only this app can read, and that cannot see any other Drive file.
//!
//! The sign-in page is opened in the person's own browser, so Wishtory never sees the Google
//! password. The redirect goes to a one-shot listener on `127.0.0.1` that checks the `Host` header
//! and a random `state`, so another web page cannot feed it a code.

use crate::{
    error::AppError,
    net::{Backoff, CancellationToken, Cause, Failure, Http, Limits, NetError, Reply, retry},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ring::{
    digest,
    rand::{SecureRandom, SystemRandom},
};
use serde::Deserialize;
use std::{
    io,
    net::SocketAddr,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    task::JoinSet,
};
use url::Url;
use zeroize::Zeroizing;

/// The only permission requested.
pub const SCOPE: &str = "https://www.googleapis.com/auth/drive.appdata";

/// How long the person has to finish signing in.
const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(300);
/// A browser sends every cookie it holds for 127.0.0.1 along, and other programs on this PC set those too: the
/// request can be far larger than what matters in it.
const MAX_REQUEST_BYTES: usize = 1024 * 1024;
/// A token answer is a few hundred bytes.
const ANSWER: Limits = Limits::new(64 * 1024, Duration::from_secs(60));
/// A browser that connects but never sends a request is dropped after this long. It is served on its own
/// task, so until then it holds a slot (see `MAX_CONNECTIONS`) but never holds up another connection.
const READ_TIMEOUT: Duration = Duration::from_secs(5);
/// Connections served at once. A browser opens a spare connection or two (speculative preconnects), so the
/// bound is generous; a connection beyond it is closed at once instead of queueing behind idle ones.
const MAX_CONNECTIONS: usize = 8;
/// After a failed `accept` (for example out of file handles) the listener waits this long, doubling after
/// every further failure up to the maximum, instead of retrying in a tight loop for the whole sign-in time.
const ACCEPT_BACKOFF_START: Duration = Duration::from_millis(50);
const ACCEPT_BACKOFF_MAX: Duration = Duration::from_secs(2);
/// Treat an access token as expired this long before it really is.
const EXPIRY_MARGIN: Duration = Duration::from_secs(60);
/// The longest an access token is believed to last. Google issues one hour; the figure arrives over the
/// network, and adding an absurd one to the clock would panic, so anything beyond a day counts as a day.
const MAX_TOKEN_LIFETIME: Duration = Duration::from_hours(24);

fn token_lifetime(expires_in: u64) -> Duration {
    Duration::from_secs(expires_in).min(MAX_TOKEN_LIFETIME)
}

pub struct Endpoints {
    pub auth: String,
    pub token: String,
    pub revoke: String,
}

impl Endpoints {
    pub fn google() -> Endpoints {
        Endpoints {
            auth: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token: "https://oauth2.googleapis.com/token".into(),
            revoke: "https://oauth2.googleapis.com/revoke".into(),
        }
    }
}

/// The app's OAuth client. Google's own guidance is that a desktop client secret is not confidential
/// (it ships inside every copy of the app); PKCE is what protects the exchange.
#[derive(Clone)]
pub struct Credentials {
    pub client_id: String,
    pub client_secret: String,
}

impl Credentials {
    /// Set when the app is built (`WISHTORY_GOOGLE_CLIENT_ID` and `WISHTORY_GOOGLE_CLIENT_SECRET`).
    /// Builds without them have no cloud backup.
    pub fn built_in() -> Option<Credentials> {
        let id = option_env!("WISHTORY_GOOGLE_CLIENT_ID")?.trim();
        let secret = option_env!("WISHTORY_GOOGLE_CLIENT_SECRET")?.trim();
        (!id.is_empty() && !secret.is_empty()).then(|| Credentials {
            client_id: id.into(),
            client_secret: secret.into(),
        })
    }
}

/// A short-lived token for calling Drive.
pub struct Access {
    pub token: Zeroizing<String>,
    expires_at: Instant,
}

impl Access {
    pub fn is_fresh(&self) -> bool {
        self.expires_at > Instant::now() + EXPIRY_MARGIN
    }
}

pub struct SignedIn {
    pub refresh_token: Zeroizing<String>,
    pub access: Access,
}

/// Why a token could not be refreshed.
#[derive(Debug)]
pub enum TokenError {
    /// Google no longer honours the refresh token (access removed, or the sign-in expired).
    Revoked,
    Failed(AppError),
}

impl From<AppError> for TokenError {
    fn from(e: AppError) -> Self {
        Self::Failed(e)
    }
}
impl From<NetError> for TokenError {
    fn from(e: NetError) -> Self {
        Self::Failed(e.into())
    }
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    expires_in: u64,
    refresh_token: Option<String>,
    scope: Option<String>,
}

#[derive(Deserialize)]
struct TokenErrorBody {
    error: Option<String>,
}

pub struct Pkce {
    pub verifier: Zeroizing<String>,
    pub challenge: String,
}

pub fn random_token(bytes: usize) -> Result<String, AppError> {
    let mut buf = vec![0u8; bytes];
    SystemRandom::new()
        .fill(&mut buf)
        .map_err(|_| AppError::Io("The system could not provide random numbers.".into()))?;
    Ok(URL_SAFE_NO_PAD.encode(buf))
}

pub fn challenge_for(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(digest::digest(&digest::SHA256, verifier.as_bytes()))
}

pub fn new_pkce() -> Result<Pkce, AppError> {
    let verifier = Zeroizing::new(random_token(48)?); // 64 characters; the RFC allows 43 to 128
    let challenge = challenge_for(&verifier);
    Ok(Pkce {
        verifier,
        challenge,
    })
}

pub struct OAuth {
    http: Http,
    endpoints: Endpoints,
    credentials: Credentials,
    backoff: Backoff,
}

impl OAuth {
    pub fn new(
        http: Http,
        endpoints: Endpoints,
        credentials: Credentials,
        backoff: Backoff,
    ) -> Self {
        Self {
            http,
            endpoints,
            credentials,
            backoff,
        }
    }

    async fn post(&self, url: &str, form: &[(&str, &str)]) -> Result<Reply, NetError> {
        self.http
            .exchange(self.http.post(url)?.form(form), ANSWER)
            .await
    }

    pub fn authorization_url(
        &self,
        redirect_uri: &str,
        challenge: &str,
        state: &str,
    ) -> Result<Url, AppError> {
        Url::parse_with_params(
            &self.endpoints.auth,
            [
                ("client_id", self.credentials.client_id.as_str()),
                ("redirect_uri", redirect_uri),
                ("response_type", "code"),
                ("scope", SCOPE),
                ("code_challenge", challenge),
                ("code_challenge_method", "S256"),
                ("state", state),
                // `offline` + `consent` make Google issue a refresh token every time.
                ("access_type", "offline"),
                ("prompt", "consent"),
            ],
        )
        .map_err(|e| AppError::Message(format!("Could not build the Google sign-in link: {e}")))
    }

    pub async fn exchange_code(
        &self,
        code: &str,
        verifier: &str,
        redirect_uri: &str,
    ) -> Result<SignedIn, AppError> {
        let form = [
            ("client_id", self.credentials.client_id.as_str()),
            ("client_secret", self.credentials.client_secret.as_str()),
            ("code", code),
            ("code_verifier", verifier),
            ("redirect_uri", redirect_uri),
            ("grant_type", "authorization_code"),
        ];
        // A code works once. It is only sent again when it certainly never arrived.
        let reply: Reply = retry(
            self.backoff,
            &CancellationToken::new(),
            |_| {},
            || async {
                self.post(&self.endpoints.token, &form)
                    .await
                    .map_err(|e| match e.cause {
                        Cause::NoSuchHost | Cause::Connect => Failure::Net(e),
                        _ => Failure::Final(e),
                    })
            },
        )
        .await?;
        if !reply.is_success() {
            return Err(AppError::Message(
                "Google did not accept the sign-in. Try again.".into(),
            ));
        }
        let body: TokenResponse = reply.json()?;
        if !body
            .scope
            .as_deref()
            .is_some_and(|granted| granted.split(' ').any(|s| s == SCOPE))
        {
            return Err(AppError::Message(
                "Google did not grant access to Wishtory's backup folder, so nothing was connected."
                    .into(),
            ));
        }
        let refresh_token = body.refresh_token.ok_or_else(|| {
            AppError::Message(
                "Google did not return a lasting sign-in. Remove Wishtory under your Google \
                 account's third-party access and try again."
                    .into(),
            )
        })?;
        Ok(SignedIn {
            refresh_token: Zeroizing::new(refresh_token),
            access: Access {
                token: Zeroizing::new(body.access_token),
                expires_at: Instant::now() + token_lifetime(body.expires_in),
            },
        })
    }

    pub async fn refresh(&self, refresh_token: &str) -> Result<Access, TokenError> {
        let form = [
            ("client_id", self.credentials.client_id.as_str()),
            ("client_secret", self.credentials.client_secret.as_str()),
            ("refresh_token", refresh_token),
            ("grant_type", "refresh_token"),
        ];
        let body: TokenResponse = retry(
            self.backoff,
            &CancellationToken::new(),
            |_| {},
            || async {
                let reply = self.post(&self.endpoints.token, &form).await?;
                if reply.is_success() {
                    return Ok(reply.json()?);
                }
                let error = serde_json::from_slice::<TokenErrorBody>(&reply.body)
                    .ok()
                    .and_then(|body| body.error);
                Err(if error.as_deref() == Some("invalid_grant") {
                    Failure::Final(TokenError::Revoked)
                } else {
                    reply.refused().into()
                })
            },
        )
        .await?;
        Ok(Access {
            token: Zeroizing::new(body.access_token),
            expires_at: Instant::now() + token_lifetime(body.expires_in),
        })
    }

    /// Tells Google to stop honouring a token. Best effort: the caller forgets the token either way.
    pub async fn revoke(&self, token: &str) -> Result<(), AppError> {
        self.post(&self.endpoints.revoke, &[("token", token)])
            .await?
            .success()?;
        Ok(())
    }
}

// ---- The one-shot loopback listener ----

pub struct Loopback {
    listener: TcpListener,
    port: u16,
}

#[derive(Debug, PartialEq, Eq)]
enum Callback {
    /// Not ours (wrong path, host or state): answered with an error page and ignored.
    Ignore,
    Code(String),
    Declined,
}

/// The browser tab that brought Google's answer. It is told how the sign-in ended only once that is known.
#[derive(Debug)]
pub struct Tab(TcpStream);

impl Tab {
    /// Shows the last page.
    pub async fn finish(mut self, connected: bool) {
        let page = if connected { PAGE_OK } else { PAGE_FAILED };
        let _ = respond(&mut self.0, "200 OK", page).await;
    }
}

/// The authorization code and the tab that brought it.
type Arrival = (String, Tab);

impl Loopback {
    pub async fn bind() -> Result<Loopback, AppError> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
        let port = listener.local_addr()?.port();
        Ok(Loopback { listener, port })
    }

    pub fn redirect_uri(&self) -> String {
        format!("http://127.0.0.1:{}/callback", self.port)
    }

    /// Waits for Google to send the browser back with the authorization code.
    pub async fn wait_for_code(self, state: &str) -> Result<Arrival, AppError> {
        self.wait_for_code_within(state, SIGN_IN_TIMEOUT).await
    }

    async fn wait_for_code_within(self, state: &str, limit: Duration) -> Result<Arrival, AppError> {
        tokio::time::timeout(limit, serve(&self.listener, self.port, state))
            .await
            .unwrap_or_else(|_| {
                Err(AppError::Message(
                    "Sign-in took too long and was stopped. Try again when you are ready.".into(),
                ))
            })
    }
}

/// Where connections come from: the real listener, or one that fails on purpose in a test.
trait Accept {
    fn accept(&self) -> impl Future<Output = io::Result<(TcpStream, SocketAddr)>> + Send;
}

impl Accept for TcpListener {
    fn accept(&self) -> impl Future<Output = io::Result<(TcpStream, SocketAddr)>> + Send {
        TcpListener::accept(self)
    }
}

fn next_backoff(current: Duration) -> Duration {
    (current * 2).min(ACCEPT_BACKOFF_MAX)
}

/// Serves connections side by side (at most `MAX_CONNECTIONS`) until one carries the answer. Dropping the
/// returned future drops every connection still open.
async fn serve(acceptor: &impl Accept, port: u16, state: &str) -> Result<Arrival, AppError> {
    let state: Arc<str> = state.into();
    let mut open: JoinSet<(Callback, TcpStream)> = JoinSet::new();
    let mut backoff = ACCEPT_BACKOFF_START;
    loop {
        tokio::select! {
            accepted = acceptor.accept() => if let Ok((stream, peer)) = accepted {
                backoff = ACCEPT_BACKOFF_START;
                if !peer.ip().is_loopback() || open.len() >= MAX_CONNECTIONS {
                    continue; // dropping the stream closes it
                }
                let state = Arc::clone(&state);
                open.spawn(async move { handle(stream, port, &state).await });
            } else {
                tokio::time::sleep(backoff).await;
                backoff = next_backoff(backoff);
            },
            Some(done) = open.join_next(), if !open.is_empty() => match done {
                Ok((Callback::Code(code), tab)) => return Ok((code, Tab(tab))),
                Ok((Callback::Declined, _)) => {
                    return Err(AppError::Message("Sign-in was cancelled.".into()));
                }
                Ok((Callback::Ignore, _)) | Err(_) => {}
            },
        }
    }
}

/// Reads one request and answers it, except the one with the code: that tab waits for [`Tab::finish`].
async fn handle(mut stream: TcpStream, port: u16, state: &str) -> (Callback, TcpStream) {
    let Some(request) = read_request(&mut stream).await else {
        return (Callback::Ignore, stream);
    };
    let outcome = parse_callback(&request, port, state);
    let page = match outcome {
        Callback::Code(_) => None,
        Callback::Declined => Some(("200 OK", PAGE_DECLINED)),
        Callback::Ignore => Some(("404 Not Found", PAGE_NOT_FOUND)),
    };
    if let Some((status, page)) = page {
        let _ = respond(&mut stream, status, page).await;
    }
    (outcome, stream)
}

async fn read_request(stream: &mut TcpStream) -> Option<String> {
    let mut buf = Vec::with_capacity(8 * 1024);
    let mut chunk = vec![0u8; 16 * 1024];
    let read = async {
        loop {
            let n = stream.read(&mut chunk).await.ok()?;
            if n == 0 {
                return None;
            }
            // The end of the headers may be split over two reads.
            let from = buf.len().saturating_sub(3);
            buf.extend_from_slice(&chunk[..n]);
            if buf[from..].windows(4).any(|w| w == b"\r\n\r\n") {
                return Some(());
            }
            if buf.len() > MAX_REQUEST_BYTES {
                return None;
            }
        }
    };
    tokio::time::timeout(READ_TIMEOUT, read).await.ok()??;
    // A cookie may hold any bytes. What is read here is plain text.
    Some(String::from_utf8_lossy(&buf).into_owned())
}

fn parse_callback(request: &str, port: u16, state: &str) -> Callback {
    let mut lines = request.split("\r\n");
    let mut first = lines.next().unwrap_or_default().split(' ');
    let (method, target, version) = (first.next(), first.next(), first.next());
    if method != Some("GET") || !version.is_some_and(|v| v.starts_with("HTTP/1.")) {
        return Callback::Ignore;
    }
    // A web page cannot make the browser send another Host to 127.0.0.1 (DNS rebinding).
    let host_ok = lines
        .take_while(|l| !l.is_empty())
        .filter_map(|l| l.split_once(':'))
        .any(|(name, value)| {
            name.eq_ignore_ascii_case("host") && value.trim() == format!("127.0.0.1:{port}")
        });
    if !host_ok {
        return Callback::Ignore;
    }
    let Some(url) = target.and_then(|t| Url::parse(&format!("http://127.0.0.1{t}")).ok()) else {
        return Callback::Ignore;
    };
    if url.path() != "/callback" {
        return Callback::Ignore;
    }
    let (mut code, mut error, mut got_state) = (None, None, None);
    for (k, v) in url.query_pairs() {
        match k.as_ref() {
            "code" => code = Some(v.into_owned()),
            "error" => error = Some(v.into_owned()),
            "state" => got_state = Some(v.into_owned()),
            _ => {}
        }
    }
    let state_ok = got_state.is_some_and(|s| same_secret(s.as_bytes(), state.as_bytes()));
    match (state_ok, code, error) {
        (true, Some(code), _) if !code.is_empty() => Callback::Code(code),
        (true, _, Some(_)) => Callback::Declined,
        _ => Callback::Ignore,
    }
}

/// Compares without stopping at the first difference.
fn same_secret(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

async fn respond(stream: &mut TcpStream, status: &str, body: &str) -> std::io::Result<()> {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\n\
         Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).await?;
    stream.write_all(body.as_bytes()).await?;
    stream.shutdown().await
}

const PAGE_OK: &str = concat!(
    "<!doctype html><meta charset=utf-8><title>Wishtory</title><style>",
    "body{font:16px system-ui,sans-serif;max-width:32rem;margin:15vh auto;padding:0 1rem;color:#1b1f27}",
    "</style><h1>Wishtory is connected</h1><p>You can close this tab and go back to the app.</p>"
);
const PAGE_DECLINED: &str = concat!(
    "<!doctype html><meta charset=utf-8><title>Wishtory</title><style>",
    "body{font:16px system-ui,sans-serif;max-width:32rem;margin:15vh auto;padding:0 1rem;color:#1b1f27}",
    "</style><h1>Nothing was connected</h1><p>You can close this tab.</p>"
);
const PAGE_FAILED: &str = concat!(
    "<!doctype html><meta charset=utf-8><title>Wishtory</title><style>",
    "body{font:16px system-ui,sans-serif;max-width:32rem;margin:15vh auto;padding:0 1rem;color:#1b1f27}",
    "</style><h1>Wishtory is not connected</h1><p>Something went wrong after Google's page. ",
    "Go back to the app: it says what happened. You can close this tab.</p>"
);
const PAGE_NOT_FOUND: &str =
    "<!doctype html><meta charset=utf-8><title>Not found</title><p>Not found.</p>";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        cloud::testutil::QUICK,
        net::testserver::{Answer, TestServer},
    };
    use tokio::task::JoinHandle;

    fn request(path: &str, host: &str) -> String {
        format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: test\r\n\r\n")
    }

    #[test]
    fn pkce_matches_the_rfc_7636_example() {
        assert_eq!(
            challenge_for("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        let p = new_pkce().unwrap();
        assert!((43..=128).contains(&p.verifier.len()));
        assert_eq!(p.challenge, challenge_for(&p.verifier));
        assert_ne!(new_pkce().unwrap().verifier, p.verifier);
    }

    #[test]
    fn the_authorization_link_asks_for_one_scope_with_pkce_and_state() {
        let oauth = OAuth::new(
            Http::for_tests(),
            Endpoints::google(),
            Credentials {
                client_id: "id".into(),
                client_secret: "secret".into(),
            },
            QUICK,
        );
        let url = oauth
            .authorization_url("http://127.0.0.1:5/callback", "CHAL", "STATE")
            .unwrap();
        assert_eq!(url.host_str(), Some("accounts.google.com"));
        let q: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
        assert_eq!(q["scope"], SCOPE);
        assert_eq!(q["code_challenge_method"], "S256");
        assert_eq!(q["code_challenge"], "CHAL");
        assert_eq!(q["state"], "STATE");
        assert!(!url.as_str().contains("secret"));
    }

    #[test]
    fn callback_accepts_only_the_right_host_path_and_state() {
        let ok = request("/callback?code=abc&state=S", "127.0.0.1:4000");
        assert!(matches!(parse_callback(&ok, 4000, "S"), Callback::Code(c) if c == "abc"));

        let declined = request("/callback?error=access_denied&state=S", "127.0.0.1:4000");
        assert!(matches!(
            parse_callback(&declined, 4000, "S"),
            Callback::Declined
        ));

        for bad in [
            request("/callback?code=abc&state=OTHER", "127.0.0.1:4000"),
            request("/callback?code=abc", "127.0.0.1:4000"),
            request("/callback?code=abc&state=S", "evil.example:4000"),
            request("/callback?code=abc&state=S", "127.0.0.1:4001"),
            request("/other?code=abc&state=S", "127.0.0.1:4000"),
            request("/callback?code=&state=S", "127.0.0.1:4000"),
            request("/callback?error=x&state=WRONG", "127.0.0.1:4000"),
            "POST /callback?code=abc&state=S HTTP/1.1\r\nHost: 127.0.0.1:4000\r\n\r\n".into(),
            "garbage".into(),
        ] {
            assert!(
                matches!(parse_callback(&bad, 4000, "S"), Callback::Ignore),
                "{bad:?}"
            );
        }
    }

    async fn send(port: u16, request: Vec<u8>) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        s.write_all(&request).await.unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).await.unwrap();
        out
    }

    async fn browser(port: u16, path: &str, host: &str) -> String {
        send(port, request(path, host).into_bytes()).await
    }

    type Waiting = JoinHandle<Result<Arrival, AppError>>;

    /// Google's redirect from start to end: the code reaches the app within two seconds, the app is done with it,
    /// and the tab gets its last page.
    async fn redirected(waiting: Waiting, port: u16) -> (String, String) {
        let host = format!("127.0.0.1:{port}");
        let tab =
            tokio::spawn(
                async move { browser(port, "/callback?code=good&state=STATE", &host).await },
            );
        let (code, open_tab) = tokio::time::timeout(Duration::from_secs(2), waiting)
            .await
            .expect("the redirect was held up")
            .unwrap()
            .unwrap();
        open_tab.finish(true).await;
        (code, tab.await.unwrap())
    }

    #[tokio::test]
    async fn the_listener_ignores_strays_and_returns_the_real_code() {
        let lb = Loopback::bind().await.unwrap();
        let port = lb.port;
        let waiting = tokio::spawn(lb.wait_for_code("STATE"));
        let host = format!("127.0.0.1:{port}");

        let stray = browser(port, "/favicon.ico", &host).await;
        assert!(stray.starts_with("HTTP/1.1 404"));
        let forged = browser(port, "/callback?code=evil&state=NOPE", &host).await;
        assert!(forged.starts_with("HTTP/1.1 404"));
        let (code, page) = redirected(waiting, port).await;
        assert_eq!(code, "good");
        assert!(page.starts_with("HTTP/1.1 200"));
        assert!(page.contains("Referrer-Policy: no-referrer"));
    }

    #[tokio::test]
    async fn the_browser_hears_that_it_worked_only_after_it_did() {
        for connected in [true, false] {
            let lb = Loopback::bind().await.unwrap();
            let port = lb.port;
            let waiting = tokio::spawn(lb.wait_for_code("STATE"));
            let host = format!("127.0.0.1:{port}");
            let tab = tokio::spawn(async move {
                browser(port, "/callback?code=good&state=STATE", &host).await
            });
            let (_, open_tab) = waiting.await.unwrap().unwrap();
            // The code is here, but it has not been exchanged yet: the tab must still be waiting.
            tokio::time::sleep(Duration::from_millis(50)).await;
            assert!(!tab.is_finished());
            open_tab.finish(connected).await;
            assert_eq!(
                tab.await.unwrap().contains("Wishtory is connected"),
                connected
            );
        }
    }

    #[tokio::test]
    async fn a_browser_full_of_cookies_can_still_sign_in() {
        let lb = Loopback::bind().await.unwrap();
        let port = lb.port;
        let waiting = tokio::spawn(lb.wait_for_code("STATE"));
        // Cookies are shared by every port of 127.0.0.1, and their bytes are anything.
        let mut request = format!(
            "GET /callback?code=good&state=STATE HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nCookie: a="
        )
        .into_bytes();
        request.extend(std::iter::repeat_n(b'x', 100_000));
        request.extend_from_slice(b"\xff\xfe\r\n\r\n");
        let tab = tokio::spawn(send(port, request));
        let (code, open_tab) = tokio::time::timeout(Duration::from_secs(5), waiting)
            .await
            .expect("the request was refused")
            .unwrap()
            .unwrap();
        assert_eq!(code, "good");
        open_tab.finish(true).await;
        assert!(tab.await.unwrap().starts_with("HTTP/1.1 200"));
    }

    #[tokio::test]
    async fn waiting_gives_up_after_the_limit() {
        let lb = Loopback::bind().await.unwrap();
        let err = lb
            .wait_for_code_within("S", Duration::from_millis(50))
            .await
            .unwrap_err();
        assert!(err.to_string().contains("too long"));
    }

    /// Connects and says nothing, like a browser's spare connection.
    async fn idle(port: u16) -> TcpStream {
        TcpStream::connect(("127.0.0.1", port)).await.unwrap()
    }

    #[tokio::test]
    async fn an_idle_connection_does_not_hold_up_the_redirect() {
        let lb = Loopback::bind().await.unwrap();
        let port = lb.port;
        let waiting = tokio::spawn(lb.wait_for_code("STATE"));
        // Served one at a time, this connection would block everything behind it for READ_TIMEOUT (5 s).
        let _idle = idle(port).await;
        assert_eq!(redirected(waiting, port).await.0, "good");
    }

    #[tokio::test]
    async fn connections_beyond_the_bound_are_closed_and_the_listener_recovers() {
        let lb = Loopback::bind().await.unwrap();
        let port = lb.port;
        let waiting = tokio::spawn(lb.wait_for_code("STATE"));
        let mut full = Vec::new();
        for _ in 0..MAX_CONNECTIONS {
            full.push(idle(port).await);
        }
        tokio::time::sleep(Duration::from_millis(100)).await; // let the listener accept them all
        let mut extra = idle(port).await;
        let mut byte = [0u8; 1];
        let closed = tokio::time::timeout(Duration::from_secs(2), extra.read(&mut byte))
            .await
            .expect("a connection over the bound was left open");
        assert!(matches!(closed, Ok(0) | Err(_)));
        // Once the idle ones are gone, their slots are free again and the real redirect is served.
        drop(full);
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(redirected(waiting, port).await.0, "good");
    }

    #[test]
    fn the_accept_backoff_doubles_up_to_its_maximum() {
        let mut wait = ACCEPT_BACKOFF_START;
        let mut seen = vec![wait];
        for _ in 0..10 {
            wait = next_backoff(wait);
            seen.push(wait);
        }
        assert_eq!(seen[1], ACCEPT_BACKOFF_START * 2);
        assert!(seen.windows(2).all(|w| w[1] >= w[0]));
        assert_eq!(*seen.last().unwrap(), ACCEPT_BACKOFF_MAX);
        assert!(seen.iter().all(|d| *d <= ACCEPT_BACKOFF_MAX));
    }

    /// A listener whose `accept` fails the first `failures` times, counting every attempt.
    struct Flaky {
        inner: TcpListener,
        failures: std::sync::atomic::AtomicUsize,
        attempts: std::sync::atomic::AtomicUsize,
    }

    impl Flaky {
        async fn new(failures: usize) -> Flaky {
            Flaky {
                inner: TcpListener::bind(("127.0.0.1", 0)).await.unwrap(),
                failures: failures.into(),
                attempts: 0.into(),
            }
        }
        fn port(&self) -> u16 {
            self.inner.local_addr().unwrap().port()
        }
    }

    impl Accept for Flaky {
        async fn accept(&self) -> io::Result<(TcpStream, SocketAddr)> {
            use std::sync::atomic::Ordering::SeqCst;
            self.attempts.fetch_add(1, SeqCst);
            if self
                .failures
                .try_update(SeqCst, SeqCst, |n| n.checked_sub(1))
                .is_ok()
            {
                return Err(io::Error::other("injected accept failure"));
            }
            self.inner.accept().await
        }
    }

    #[tokio::test]
    async fn a_failing_accept_backs_off_instead_of_spinning() {
        use std::sync::atomic::Ordering::SeqCst;
        let flaky = Flaky::new(usize::MAX).await;
        let gave_up = tokio::time::timeout(Duration::from_millis(600), serve(&flaky, 1, "S")).await;
        assert!(
            gave_up.is_err(),
            "serve returned although accept never worked"
        );
        // 50 + 100 + 200 + 400 ms of waiting: a handful of attempts, not thousands.
        let attempts = flaky.attempts.load(SeqCst);
        assert!(
            (2..=8).contains(&attempts),
            "{attempts} accept attempts in 600 ms"
        );
    }

    #[tokio::test]
    async fn the_code_still_arrives_after_accept_failures() {
        let flaky = Arc::new(Flaky::new(2).await);
        let port = flaky.port();
        let served = {
            let flaky = Arc::clone(&flaky);
            tokio::spawn(async move { serve(&*flaky, port, "STATE").await })
        };
        assert_eq!(redirected(served, port).await.0, "good");
    }

    fn oauth_at(server: &TestServer) -> OAuth {
        OAuth::new(
            Http::for_tests(),
            Endpoints {
                token: format!("{}/token", server.url),
                revoke: format!("{}/revoke", server.url),
                ..Endpoints::google()
            },
            Credentials {
                client_id: "the-id".into(),
                client_secret: "the-secret".into(),
            },
            QUICK,
        )
    }

    async fn answering(status: u16, body: &'static str) -> TestServer {
        TestServer::start(move |_, _| Answer::new(status, body)).await
    }

    #[tokio::test]
    async fn exchanges_a_code_and_requires_the_scope_and_a_refresh_token() {
        let server = answering(
            200,
            r#"{"access_token":"AT","expires_in":3599,"refresh_token":"RT","scope":"openid https://www.googleapis.com/auth/drive.appdata"}"#,
        )
        .await;
        let ok = oauth_at(&server)
            .exchange_code("CODE", "VERIFIER", "http://127.0.0.1:1/callback")
            .await
            .unwrap();
        assert_eq!(&**ok.refresh_token, "RT");
        assert!(ok.access.is_fresh());
        let sent = &server.seen()[0];
        assert_eq!(sent.form("code_verifier").unwrap(), "VERIFIER");
        assert_eq!(sent.form("grant_type").unwrap(), "authorization_code");

        for incomplete in [
            r#"{"access_token":"AT","expires_in":3599,"refresh_token":"RT","scope":"email"}"#,
            r#"{"access_token":"AT","expires_in":3599,"scope":"https://www.googleapis.com/auth/drive.appdata"}"#,
        ] {
            let server = answering(200, incomplete).await;
            assert!(
                oauth_at(&server)
                    .exchange_code("c", "v", "r")
                    .await
                    .is_err()
            );
        }
        // A code works once, so an exchange that may have arrived is not sent again.
        let server = answering(503, "").await;
        assert!(
            oauth_at(&server)
                .exchange_code("c", "v", "r")
                .await
                .is_err()
        );
        assert_eq!(server.count(), 1);
    }

    #[tokio::test]
    async fn an_absurd_token_lifetime_is_capped_instead_of_overflowing_the_clock() {
        // `Instant + Duration` panics past the clock's range, and the lifetime comes from the network.
        let server = answering(
            200,
            r#"{"access_token":"AT","expires_in":18446744073709551615,"refresh_token":"RT","scope":"https://www.googleapis.com/auth/drive.appdata"}"#,
        )
        .await;
        let oauth = oauth_at(&server);
        let signed_in = oauth.exchange_code("c", "v", "r").await.unwrap();
        assert!(signed_in.access.is_fresh());
        assert!(oauth.refresh("RT").await.unwrap().is_fresh());
        assert_eq!(token_lifetime(0), Duration::ZERO);
        assert_eq!(token_lifetime(3599), Duration::from_secs(3599));
        assert_eq!(token_lifetime(u64::MAX), MAX_TOKEN_LIFETIME);
    }

    #[tokio::test]
    async fn a_revoked_sign_in_and_a_server_in_trouble_are_told_apart() {
        let revoked = answering(
            400,
            r#"{"error":"invalid_grant","error_description":"Token has been expired or revoked."}"#,
        )
        .await;
        assert!(matches!(
            oauth_at(&revoked).refresh("RT").await,
            Err(TokenError::Revoked)
        ));
        assert_eq!(revoked.count(), 1);
        // Trouble that passes is tried again.
        let shaky = TestServer::start(|_, n| match n {
            0 => Answer::new(500, "{}"),
            _ => Answer::ok(r#"{"access_token":"NEW","expires_in":3599}"#),
        })
        .await;
        let access = oauth_at(&shaky).refresh("RT").await.unwrap();
        assert_eq!(&**access.token, "NEW");
        let down = answering(500, "{}").await;
        assert!(matches!(
            oauth_at(&down).refresh("RT").await,
            Err(TokenError::Failed(_))
        ));
    }
}
