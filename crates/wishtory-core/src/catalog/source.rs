//! Where published documents come from.

use crate::net::{Backoff, Cause, Http, Limits, NetError, http};
use std::time::Duration;

/// Every signed feed is published on this rolling release as `<asset>.envelope.json` (see
/// `.github/workflows/catalog-release.yml`). Copies named `catalog.json` and `banners.json` are
/// published too for app versions up to 0.0.2, which asked for those names.
const PUBLISHED_AT: &str = "https://github.com/Pylxyr/Wishtory/releases/download/catalog-v1";
/// For one file, which is a few hundred kilobytes.
const FILE_TIMEOUT: Duration = Duration::from_mins(2);

/// Why a download did not produce a document.
#[derive(Debug, PartialEq, Eq)]
pub enum SourceError {
    /// The server has no such file (a component the manifest names is not published yet).
    NotFound,
    Failed(NetError),
}

/// Where signed envelopes come from. A request names a published asset and nothing else, so no
/// request can carry anything about the person's saved history. Tests supply their own source.
pub trait Source: Send + Sync {
    fn get(
        &self,
        asset: &str,
        max_bytes: usize,
    ) -> impl Future<Output = Result<Vec<u8>, SourceError>> + Send;
}

/// The repository's own release assets over HTTPS.
pub struct HttpSource {
    http: Http,
    base: String,
    backoff: Backoff,
}

impl HttpSource {
    pub fn published() -> Self {
        Self {
            http: http().clone(),
            base: PUBLISHED_AT.into(),
            backoff: Backoff::BACKGROUND,
        }
    }

    fn url(&self, asset: &str) -> String {
        format!("{}/{asset}.envelope.json", self.base)
    }
}

impl Source for HttpSource {
    async fn get(&self, asset: &str, max_bytes: usize) -> Result<Vec<u8>, SourceError> {
        self.http
            .download(
                &self.url(asset),
                Limits::new(max_bytes, FILE_TIMEOUT),
                self.backoff,
            )
            .await
            .map_err(|e| match e.cause {
                Cause::Status(404) => SourceError::NotFound,
                _ => SourceError::Failed(e),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        catalog::{
            CheckStatus,
            testkit::{envelopes, open},
        },
        fsutil::testkit::Scratch,
        net::testserver::{Answer, TestServer},
    };

    fn source(server: &TestServer) -> HttpSource {
        HttpSource {
            http: Http::for_tests(),
            base: format!("{}/catalog-v1", server.url),
            backoff: Backoff {
                tries: 2,
                first: Duration::from_millis(1),
                longest: Duration::from_millis(5),
            },
        }
    }

    #[test]
    fn requests_are_plain_fixed_public_urls() {
        // Regression: the app asked for catalog.json / banners.json while the workflow only
        // uploads <name>.envelope.json, so every update check ended in a 404.
        for asset in ["manifest", "catalog", "banners", "rules"] {
            let url = url::Url::parse(&HttpSource::published().url(asset)).unwrap();
            assert_eq!(url.scheme(), "https");
            assert_eq!(url.host_str(), Some("github.com"));
            assert_eq!((url.query(), url.fragment()), (None, None));
            assert_eq!(
                url.path(),
                format!("/Pylxyr/Wishtory/releases/download/catalog-v1/{asset}.envelope.json")
            );
        }
    }

    #[tokio::test]
    async fn the_four_files_of_a_release_are_fetched_at_the_same_time() {
        let release = envelopes(2, 5, 6, 3);
        let server = TestServer::start(move |seen, _| {
            let body = match seen.path().rsplit('/').next().unwrap() {
                "manifest.envelope.json" => &release.manifest,
                "catalog.envelope.json" => &release.catalog,
                "banners.envelope.json" => &release.banners,
                "rules.envelope.json" => &release.rules,
                other => panic!("{other}"),
            };
            Answer::ok(body.clone()).together(4)
        })
        .await;
        let dir = Scratch::new("parallel");
        let started = std::time::Instant::now();
        let outcome = open(&dir)
            .release
            .check(&source(&server), true)
            .await
            .unwrap();
        assert_eq!(outcome.status(), CheckStatus::Staged);
        assert_eq!(server.count(), 4);
        // The server holds back every answer until all four have been asked for, or for ten seconds.
        assert!(started.elapsed() < Duration::from_secs(9));
    }

    #[tokio::test]
    async fn a_missing_file_a_large_one_and_a_bad_moment_are_told_apart() {
        let server = TestServer::start(|seen, n| match seen.path() {
            "/catalog-v1/missing.envelope.json" => Answer::new(404, "none"),
            "/catalog-v1/large.envelope.json" => Answer::ok(vec![b'x'; 200]),
            _ if n < 3 => Answer::new(503, "busy"),
            _ => Answer::ok("fine"),
        })
        .await;
        let source = source(&server);
        assert_eq!(source.get("missing", 100).await, Err(SourceError::NotFound));
        let Err(SourceError::Failed(large)) = source.get("large", 100).await else {
            panic!("a file above the limit was read");
        };
        assert_eq!(large.cause, Cause::TooLarge);
        assert_eq!(source.get("rules", 100).await, Ok(b"fine".to_vec()));
    }
}
