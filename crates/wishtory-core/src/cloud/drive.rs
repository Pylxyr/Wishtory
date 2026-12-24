//! The few Google Drive calls Wishtory makes, all against the hidden *app data* folder
//! (`spaces=appDataFolder`). That folder belongs to this app alone: it holds only Wishtory's own
//! backup files and Wishtory cannot see anything else in the person's Drive.

use super::{device, oauth::random_token};
use crate::{
    error::AppError,
    net::{
        Backoff, CancellationToken, Failure, Http, Limits, NetError, Reply, RequestBuilder, retry,
    },
};
use serde::Deserialize;
use serde_json::json;
use std::{collections::BTreeMap, time::Duration};

const API: &str = "https://www.googleapis.com/drive/v3";
const UPLOAD: &str = "https://www.googleapis.com/upload/drive/v3/files";
/// The name of a new backup. It must not begin like an [`OLD_PREFIX`] one: releases up to 0.8.1 delete everything with
/// that name except the newest five, whoever made it, and one PC may still run such a release.
const NAME_PREFIX: &str = "wishtory-history-";
/// The backups of those releases. They are listed and restored like the others.
const OLD_PREFIX: &str = "wishtory-backup-";
const NAME_SUFFIX: &str = ".wshb";
/// Pages of 1,000 files.
const MAX_LIST_PAGES: usize = 5;
const FILE_FIELDS: &str = "id,name,size,createdTime,appProperties";

/// A short question about files.
const ANSWER: Limits = Limits::new(8 * 1024 * 1024, Duration::from_secs(60));
/// Fetching a whole backup, also over a slow line. (A server that goes silent is given up on long before.)
const DOWNLOAD: Duration = Duration::from_mins(15);

/// Names of the properties a backup file carries. They are the only thing about a backup that is not encrypted.
mod property {
    pub const DEVICE: &str = "device";
    pub const DEVICE_NAME: &str = "device_name";
    pub const SET: &str = "set";
    pub const PULLS: &str = "pulls";
}

/// What a backup file says about itself. Drive keeps it next to the encrypted file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    /// The random id of the PC that made it.
    pub device: String,
    pub device_name: String,
    /// Counts up each time the person starts over with a new passphrase.
    pub set: u32,
    pub pulls: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupFile {
    pub id: String,
    /// When Drive stored it, as RFC 3339 text.
    pub created: String,
    pub size: u64,
    /// `None` for files of releases that did not say.
    pub origin: Option<Origin>,
}

impl BackupFile {
    /// The set of files without properties is the first one.
    pub fn set(&self) -> u32 {
        self.origin.as_ref().map_or(0, |o| o.set)
    }
}

#[derive(Debug)]
pub enum DriveError {
    /// The access token was rejected; refreshing it and trying once more is worth it.
    Unauthorized,
    Failed(AppError),
}

impl From<AppError> for DriveError {
    fn from(e: AppError) -> Self {
        Self::Failed(e)
    }
}
impl From<NetError> for DriveError {
    fn from(e: NetError) -> Self {
        Self::Failed(e.into())
    }
}

#[derive(Deserialize)]
struct FileList {
    #[serde(default)]
    files: Vec<RawFile>,
    #[serde(rename = "nextPageToken")]
    next_page_token: Option<String>,
}

#[derive(Deserialize)]
struct RawFile {
    id: String,
    name: String,
    /// Drive sends sizes as strings.
    size: Option<String>,
    #[serde(rename = "createdTime")]
    created_time: Option<String>,
    #[serde(default, rename = "appProperties")]
    properties: BTreeMap<String, String>,
}

impl RawFile {
    fn into_backup(self) -> Option<BackupFile> {
        let ours = [NAME_PREFIX, OLD_PREFIX]
            .iter()
            .any(|prefix| self.name.starts_with(prefix))
            && self.name.ends_with(NAME_SUFFIX);
        ours.then(|| BackupFile {
            origin: read_origin(&self.properties),
            id: self.id,
            created: self.created_time.unwrap_or_default(),
            size: self.size.and_then(|s| s.parse().ok()).unwrap_or(0),
        })
    }
}

/// `None` unless a PC and a set are named: such a file is nobody's and is never deleted.
fn read_origin(properties: &BTreeMap<String, String>) -> Option<Origin> {
    let get = |name| properties.get(name).map(String::as_str);
    Some(Origin {
        device: get(property::DEVICE).filter(|d| !d.is_empty())?.to_string(),
        device_name: device::clean_name(get(property::DEVICE_NAME).unwrap_or_default()),
        set: get(property::SET)?.parse().ok()?,
        pulls: get(property::PULLS).and_then(|p| p.parse().ok()),
    })
}

/// Backup file ids come from Drive and travel through the UI. Only the characters Drive uses are
/// accepted, so an id can never change the path of a request.
pub fn is_valid_id(id: &str) -> bool {
    (6..=128).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// `wishtory-history-20261109T041500Z.wshb`
pub fn backup_name(now: jiff::Timestamp) -> String {
    format!(
        "{NAME_PREFIX}{}{NAME_SUFFIX}",
        now.strftime("%Y%m%dT%H%M%SZ")
    )
}

pub struct Drive {
    http: Http,
    api: String,
    upload: String,
    backoff: Backoff,
}

impl Drive {
    pub fn new(http: Http) -> Self {
        Self {
            http,
            api: API.into(),
            upload: UPLOAD.into(),
            backoff: Backoff::BACKGROUND,
        }
    }

    #[cfg(test)]
    pub(crate) fn at(base: &str, backoff: Backoff) -> Self {
        Self {
            http: Http::for_tests(),
            api: format!("{base}/drive/v3"),
            upload: format!("{base}/upload/drive/v3/files"),
            backoff,
        }
    }

    /// Runs one request, trying again when the trouble is one that passes.
    async fn run(
        &self,
        limits: Limits,
        request: impl Fn() -> Result<RequestBuilder, NetError>,
    ) -> Result<Reply, DriveError> {
        retry(
            self.backoff,
            &CancellationToken::new(),
            |_| {},
            || async { judge(self.http.exchange(request()?, limits).await?) },
        )
        .await
    }

    /// The Google account's address, so the person can see which account is connected.
    pub async fn account_email(&self, token: &str) -> Result<String, DriveError> {
        #[derive(Deserialize)]
        struct About {
            user: Option<User>,
        }
        #[derive(Deserialize)]
        struct User {
            #[serde(rename = "emailAddress")]
            email: Option<String>,
        }
        let url = format!("{}/about", self.api);
        let reply = self
            .run(ANSWER, || {
                Ok(self
                    .http
                    .get(&url)?
                    .query(&[("fields", "user(emailAddress)")])
                    .bearer_auth(token))
            })
            .await?;
        let about: About = reply.json()?;
        Ok(about.user.and_then(|u| u.email).unwrap_or_default())
    }

    /// Newest first.
    pub async fn list(&self, token: &str) -> Result<Vec<BackupFile>, DriveError> {
        let url = format!("{}/files", self.api);
        let mut out = Vec::new();
        let mut page: Option<String> = None;
        for _ in 0..MAX_LIST_PAGES {
            let mut query = vec![
                ("spaces", "appDataFolder".to_string()),
                // The folder holds nothing but Wishtory's own files; their names are looked at here.
                ("q", "trashed = false".into()),
                ("orderBy", "createdTime desc".into()),
                ("pageSize", "1000".into()),
                ("fields", format!("nextPageToken,files({FILE_FIELDS})")),
            ];
            if let Some(p) = &page {
                query.push(("pageToken", p.clone()));
            }
            let reply = self
                .run(ANSWER, || {
                    Ok(self.http.get(&url)?.query(&query).bearer_auth(token))
                })
                .await?;
            let list: FileList = reply.json()?;
            out.extend(list.files.into_iter().filter_map(RawFile::into_backup));
            match list.next_page_token {
                Some(next) => page = Some(next),
                None => break,
            }
        }
        Ok(out)
    }

    /// A connection that breaks after Drive stored the file means it is stored twice. That costs a little space,
    /// while giving up would cost the backup.
    pub async fn upload(
        &self,
        token: &str,
        name: &str,
        origin: &Origin,
        bytes: &[u8],
    ) -> Result<BackupFile, DriveError> {
        let boundary = format!("wishtory{}", random_token(18)?.replace(['-', '_'], "x"));
        let mut properties = BTreeMap::from([
            (property::DEVICE, origin.device.clone()),
            (property::DEVICE_NAME, origin.device_name.clone()),
            (property::SET, origin.set.to_string()),
        ]);
        if let Some(pulls) = origin.pulls {
            properties.insert(property::PULLS, pulls.to_string());
        }
        let metadata = json!({
            "name": name,
            "parents": ["appDataFolder"],
            "mimeType": "application/octet-stream",
            "appProperties": properties,
        });
        let mut body = Vec::with_capacity(bytes.len() + 1024);
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{metadata}\r\n\
                 --{boundary}\r\nContent-Type: application/octet-stream\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(bytes);
        body.extend_from_slice(format!("\r\n--{boundary}--").as_bytes());
        let reply = self
            .run(Limits::upload(1 << 20, body.len()), || {
                Ok(self
                    .http
                    .post(&self.upload)?
                    .query(&[("uploadType", "multipart"), ("fields", FILE_FIELDS)])
                    .bearer_auth(token)
                    .header(
                        reqwest::header::CONTENT_TYPE,
                        format!("multipart/related; boundary={boundary}"),
                    )
                    .body(body.clone()))
            })
            .await?;
        let file: RawFile = reply.json()?;
        file.into_backup().ok_or_else(|| {
            DriveError::Failed(AppError::Api(
                "Google Drive stored the backup under an unexpected name".into(),
            ))
        })
    }

    pub async fn download(
        &self,
        token: &str,
        id: &str,
        max_bytes: usize,
    ) -> Result<Vec<u8>, DriveError> {
        check_id(id)?;
        let url = format!("{}/files/{id}", self.api);
        let reply = self
            .run(Limits::new(max_bytes, DOWNLOAD), || {
                Ok(self
                    .http
                    .get(&url)?
                    .query(&[("alt", "media")])
                    .bearer_auth(token))
            })
            .await?;
        if reply.is_missing() {
            return Err(
                AppError::Message("That backup no longer exists in your Drive.".into()).into(),
            );
        }
        Ok(reply.body)
    }

    /// Already gone is as good as deleted.
    pub async fn delete(&self, token: &str, id: &str) -> Result<(), DriveError> {
        check_id(id)?;
        let url = format!("{}/files/{id}", self.api);
        self.run(ANSWER, || Ok(self.http.delete(&url)?.bearer_auth(token)))
            .await
            .map(|_| ())
    }
}

fn check_id(id: &str) -> Result<(), DriveError> {
    if is_valid_id(id) {
        Ok(())
    } else {
        Err(AppError::Message("That is not a backup Wishtory can open.".into()).into())
    }
}

/// Sorts Drive's answers into: fine (or simply not there), worth another try, and final. Google's own text is not
/// shown: it may repeat parts of the request.
fn judge(reply: Reply) -> Result<Reply, Failure<DriveError>> {
    if reply.is_success() || reply.is_missing() {
        return Ok(reply);
    }
    let message = match (reply.status, forbidden_reason(&reply).as_deref()) {
        (401, _) => return Err(Failure::Final(DriveError::Unauthorized)),
        // Drive answers 403, not 429, to too many requests.
        (403, Some("userRateLimitExceeded" | "rateLimitExceeded" | "sharingRateLimitExceeded")) => {
            return Err(NetError::slow_down(reply.retry_after).into());
        }
        (403, Some("storageQuotaExceeded")) => {
            "Your Google Drive storage is full. Free some space in Google Drive, then back up again."
        }
        (403, Some("insufficientPermissions" | "insufficientFilePermissions" | "forbidden")) => {
            "Google Drive no longer lets Wishtory use its backup folder. Disconnect, then sign in to \
             Google again."
        }
        (403, _) => "Google Drive refused the request. Try again later.",
        _ => return Err(reply.refused().into()),
    };
    Err(Failure::Final(
        AppError::Message(message.to_string()).into(),
    ))
}

/// The first reason in Drive's error body.
fn forbidden_reason(reply: &Reply) -> Option<String> {
    let body: serde_json::Value = serde_json::from_slice(&reply.body).ok()?;
    Some(
        body.pointer("/error/errors/0/reason")?
            .as_str()?
            .to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        cloud::testutil::QUICK,
        net::testserver::{Answer, TestServer},
    };

    fn origin() -> Origin {
        Origin {
            device: "PC-ONE".into(),
            device_name: "furina-pc".into(),
            set: 2,
            pulls: Some(1234),
        }
    }

    #[test]
    fn ids_cannot_change_a_request_path() {
        assert!(is_valid_id("1AbC_dEf-GhIjK"));
        for bad in [
            "",
            "short",
            "../../files",
            "a/b/c/d/e/f",
            "id?x=1",
            "id with space",
            "ünïcode-id-12",
        ] {
            assert!(!is_valid_id(bad), "{bad:?}");
        }
    }

    #[test]
    fn names_are_stable_and_sortable() {
        let t = "2026-11-09T04:15:00Z".parse().unwrap();
        assert_eq!(backup_name(t), "wishtory-history-20261109T041500Z.wshb");
    }

    #[tokio::test]
    async fn lists_only_wishtory_backups_and_reads_what_they_say() {
        let server = TestServer::start(|_, _| {
            Answer::ok(
                r#"{"files":[
                {"id":"AAAAAAAAAA","name":"wishtory-history-20261109T041500Z.wshb","size":"1234","createdTime":"2026-11-09T04:15:01.000Z",
                 "appProperties":{"device":"PC-ONE","device_name":"furina-pc\n","set":"2","pulls":"1234","later":"x"}},
                {"id":"CCCCCCCCCC","name":"wishtory-backup-20261108T041500Z.wshb","size":"99","createdTime":"2026-11-08T04:15:01.000Z"},
                {"id":"DDDDDDDDDD","name":"wishtory-backup-20261107T041500Z.wshb","appProperties":{"device":"PC-ONE","set":"many"}},
                {"id":"BBBBBBBBBB","name":"something-else.txt","size":"5","createdTime":"2026-11-09T04:15:01.000Z"}]}"#,
            )
        })
        .await;
        let list = Drive::at(&server.url, QUICK).list("TOKEN").await.unwrap();
        assert_eq!(list.len(), 3);
        assert_eq!((list[0].id.as_str(), list[0].size), ("AAAAAAAAAA", 1234));
        assert_eq!(list[0].origin, Some(origin()));
        assert_eq!((list[1].set(), &list[1].origin), (0, &None));
        assert_eq!(list[2].origin, None, "an unreadable set belongs to nobody");
        let request = &server.seen()[0];
        assert_eq!(request.query("spaces").unwrap(), "appDataFolder");
        assert_eq!(request.header("authorization"), Some("Bearer TOKEN"));
    }

    #[tokio::test]
    async fn uploads_into_the_app_folder_as_multipart() {
        let server = TestServer::start(|_, n| match n {
            // The first try is cut off; the backup still arrives.
            0 => Answer::ok("{}").cut_after(1),
            _ => Answer::ok(
                r#"{"id":"CCCCCCCCCC","name":"wishtory-backup-20261109T041500Z.wshb","size":"3","createdTime":"2026-11-09T04:15:01.000Z",
                    "appProperties":{"device":"PC-ONE","device_name":"furina-pc","set":"2","pulls":"1234"}}"#,
            ),
        })
        .await;
        let file = Drive::at(&server.url, QUICK)
            .upload(
                "T",
                "wishtory-backup-20261109T041500Z.wshb",
                &origin(),
                &[1, 2, 3],
            )
            .await
            .unwrap();
        assert_eq!((file.id.as_str(), file.set()), ("CCCCCCCCCC", 2));
        let seen = server.seen();
        assert_eq!(seen.len(), 2);
        let request = &seen[1];
        let text = String::from_utf8_lossy(&request.body);
        assert!(
            request
                .header("content-type")
                .unwrap()
                .starts_with("multipart/related; boundary=")
        );
        assert!(text.contains(r#""parents":["appDataFolder"]"#), "{text}");
        assert!(text.contains(r#""pulls":"1234""#), "{text}");
        assert!(request.body.windows(3).any(|w| w == [1, 2, 3]));
    }

    #[tokio::test]
    async fn a_refusal_says_why() {
        let list = |status: u16, body: &'static str| async move {
            let server = TestServer::start(move |_, _| Answer::new(status, body)).await;
            let error = Drive::at(&server.url, QUICK).list("T").await.unwrap_err();
            (error, server.count())
        };
        assert!(matches!(
            list(401, "{}").await,
            (DriveError::Unauthorized, 1)
        ));
        let reason = |r: &str| -> &'static str {
            Box::leak(
                format!(r#"{{"error":{{"code":403,"errors":[{{"reason":"{r}"}}]}}}}"#)
                    .into_boxed_str(),
            )
        };
        let text = |e: DriveError| match e {
            DriveError::Failed(e) => e.to_string(),
            DriveError::Unauthorized => panic!("not a token problem"),
        };
        let (full, asked) = list(403, reason("storageQuotaExceeded")).await;
        assert!(text(full).contains("storage is full"));
        assert_eq!(asked, 1);
        // Too many requests is not a full Drive: it is tried again, and then says what it is.
        let (busy, asked) = list(403, reason("userRateLimitExceeded")).await;
        let busy = text(busy);
        assert!(
            busy.contains("slow down") && !busy.contains("storage"),
            "{busy}"
        );
        assert_eq!(asked, 3);
        for body in [reason("somethingNew"), "not json"] {
            let (other, _) = list(403, body).await;
            assert!(!text(other).contains("storage"));
        }
        let (broken, asked) = list(503, "").await;
        assert!(text(broken).contains("503"));
        assert_eq!(asked, 3);
    }

    #[tokio::test]
    async fn downloads_are_capped_and_ids_checked() {
        let server = TestServer::start(|_, _| Answer::ok(vec![7u8; 100])).await;
        let drive = Drive::at(&server.url, QUICK);
        assert!(drive.download("T", "AAAAAAAAAA", 10).await.is_err());
        let whole = drive.download("T", "AAAAAAAAAA", 1000).await.unwrap();
        assert_eq!(whole.len(), 100);
        // An id that is not an id never reaches the network.
        let before = server.count();
        assert!(drive.download("T", "../x", 10).await.is_err());
        assert!(drive.delete("T", "a/b/c/d/e/f").await.is_err());
        assert_eq!(server.count(), before);
    }

    #[tokio::test]
    async fn deleting_something_already_gone_is_fine_and_opening_it_is_not() {
        let server = TestServer::start(|_, _| Answer::new(404, "{}")).await;
        let drive = Drive::at(&server.url, QUICK);
        assert!(drive.delete("T", "AAAAAAAAAA").await.is_ok());
        assert!(drive.download("T", "AAAAAAAAAA", 10).await.is_err());
    }
}
