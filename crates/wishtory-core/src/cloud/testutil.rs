//! A stand-in for Google's token and Drive endpoints. Nothing in the tests talks to Google.

use crate::net::{
    Backoff,
    testserver::{Answer, Seen, TestServer},
};
use serde_json::{Value, json};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

/// Three tries without noticeable pauses.
pub const QUICK: Backoff = Backoff {
    tries: 3,
    first: Duration::from_millis(1),
    longest: Duration::from_millis(5),
};

#[derive(Clone)]
pub struct FakeFile {
    pub id: String,
    pub name: String,
    pub created: String,
    pub data: Vec<u8>,
    pub properties: Value,
}

impl FakeFile {
    fn json(&self) -> Value {
        let mut file = json!({
            "id": self.id, "name": self.name, "size": self.data.len().to_string(), "createdTime": self.created,
        });
        if !self.properties.is_null() {
            file["appProperties"] = self.properties.clone();
        }
        file
    }
}

/// What does not work today.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    None,
    /// Asking for the files is refused.
    NoLists,
    /// Every upload is answered with this status.
    UploadsFail(u16),
    /// Uploads are stored and never answered.
    UploadsHang,
}

pub struct FakeState {
    pub files: Vec<FakeFile>,
    next: u32,
    pub token_calls: u32,
    pub uploads: u32,
    pub revoked: Vec<String>,
    /// Answer token refreshes with `invalid_grant`.
    pub refresh_invalid: bool,
    /// Answer the next Drive call with 401.
    pub reject_next_drive_call: bool,
    pub trouble: Trouble,
    /// The code the sign-in page handed out; exchanging any other one fails.
    pub code: Option<String>,
    /// Drive's clock. Every file is stored a second later than the one before.
    pub now: jiff::Timestamp,
    /// Whose account it is. `None`: the answer does not say.
    pub email: Option<String>,
}

impl Default for FakeState {
    fn default() -> Self {
        Self {
            files: Vec::new(),
            next: 0,
            token_calls: 0,
            uploads: 0,
            revoked: Vec::new(),
            refresh_invalid: false,
            reject_next_drive_call: false,
            trouble: Trouble::None,
            code: None,
            now: "2026-11-09T04:00:00Z".parse().unwrap(),
            email: Some("me@example.com".into()),
        }
    }
}

impl FakeState {
    /// Puts a file there as if somebody had uploaded it.
    pub fn store(&mut self, name: &str, data: Vec<u8>, properties: Value) -> FakeFile {
        self.next += 1;
        self.now += jiff::SignedDuration::from_secs(1);
        let file = FakeFile {
            id: format!("FILE{:06}ABCD", self.next),
            name: name.into(),
            created: self.now.strftime("%Y-%m-%dT%H:%M:%S.000Z").to_string(),
            data,
            properties,
        };
        self.files.push(file.clone());
        file
    }
}

pub struct FakeGoogle {
    server: TestServer,
    pub state: Arc<Mutex<FakeState>>,
}

impl FakeGoogle {
    pub async fn start() -> FakeGoogle {
        let state = Arc::new(Mutex::new(FakeState::default()));
        let shared = state.clone();
        let server =
            TestServer::start(move |request, _| answer(request, &mut shared.lock().unwrap())).await;
        FakeGoogle { server, state }
    }
    pub fn url(&self) -> &str {
        &self.server.url
    }
    pub fn requests(&self) -> usize {
        self.server.count()
    }
}

fn find(hay: &[u8], needle: &[u8], from: usize) -> usize {
    hay[from..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| p + from)
        .unwrap()
}

fn answer(request: &Seen, state: &mut FakeState) -> Answer {
    let ok = |value: &Value| Answer::ok(value.to_string());
    let path = request.path();
    let drive = path.starts_with("/drive/") || path.starts_with("/upload/");
    let known_token = request
        .header("authorization")
        .is_some_and(|a| a.starts_with("Bearer AT"));
    if drive && (std::mem::take(&mut state.reject_next_drive_call) || !known_token) {
        return Answer::new(401, "{}");
    }
    let file_id = path.strip_prefix("/drive/v3/files/");
    match (request.method.as_str(), path, file_id) {
        ("POST", "/token", _) => {
            state.token_calls += 1;
            let token = format!("AT{}", state.token_calls);
            if request.form("grant_type").as_deref() == Some("authorization_code") {
                if request.form("code") != state.code {
                    return Answer::new(400, r#"{"error":"invalid_request"}"#);
                }
                return ok(&json!({
                    "access_token": token, "expires_in": 3599, "refresh_token": "RT-NEW", "scope": super::oauth::SCOPE,
                }));
            }
            if state.refresh_invalid {
                return Answer::new(400, r#"{"error":"invalid_grant"}"#);
            }
            ok(&json!({ "access_token": token, "expires_in": 3599 }))
        }
        ("POST", "/revoke", _) => {
            state.revoked.push(request.form("token").unwrap());
            Answer::ok("{}")
        }
        ("GET", "/drive/v3/about", _) => ok(&state.email.as_ref().map_or_else(
            || json!({ "user": {} }),
            |email| json!({ "user": { "emailAddress": email } }),
        )),
        ("GET", "/drive/v3/files", _) if state.trouble == Trouble::NoLists => {
            Answer::new(404, "{}")
        }
        ("GET", "/drive/v3/files", _) => {
            let mut files = state.files.clone();
            files.sort_by(|a, b| b.created.cmp(&a.created));
            ok(&json!({ "files": files.iter().map(FakeFile::json).collect::<Vec<_>>() }))
        }
        ("GET", _, Some(id)) if request.query("alt").as_deref() == Some("media") => state
            .files
            .iter()
            .find(|f| f.id == id)
            .map_or_else(|| Answer::new(404, "{}"), |f| Answer::ok(f.data.clone())),
        ("DELETE", _, Some(id)) => {
            state.files.retain(|f| f.id != id);
            Answer::new(204, "")
        }
        ("POST", "/upload/drive/v3/files", _) => {
            if let Trouble::UploadsFail(status) = state.trouble {
                return Answer::new(status, "{}");
            }
            let body = &request.body;
            let boundary = request
                .header("content-type")
                .and_then(|c| c.split("boundary=").nth(1))
                .unwrap();
            let delimiter = format!("\r\n--{boundary}");
            let meta_at = find(body, b"\r\n\r\n", 0) + 4;
            let meta_end = find(body, delimiter.as_bytes(), meta_at);
            let meta: Value = serde_json::from_slice(&body[meta_at..meta_end]).unwrap();
            assert_eq!(meta["parents"][0], "appDataFolder");
            // Drive's limits for these: a text of at most 124 bytes, its name included.
            for (name, value) in meta["appProperties"].as_object().unwrap() {
                assert!(name.len() + value.as_str().unwrap().len() <= 124, "{name}");
            }
            let data_at = find(body, b"\r\n\r\n", meta_end) + 4;
            let data_end = find(body, format!("{delimiter}--").as_bytes(), data_at);
            state.uploads += 1;
            let file = state.store(
                meta["name"].as_str().unwrap(),
                body[data_at..data_end].to_vec(),
                meta["appProperties"].clone(),
            );
            if state.trouble == Trouble::UploadsHang {
                return ok(&file.json()).after(Duration::from_secs(600));
            }
            ok(&file.json())
        }
        _ => Answer::new(404, "{}"),
    }
}
