//! Signed releases and a source to serve them from, for the tests of this folder and of the operations.

use super::*;
use crate::{
    net::{Cause, NetError},
    rules::RuleSet,
};
use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use ring::signature::{Ed25519KeyPair, KeyPair};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

/// Any document as JSON, to change one thing in it.
pub fn json(document: &impl serde::Serialize) -> serde_json::Value {
    serde_json::to_value(document).unwrap()
}

fn sign_document(document: &impl serde::Serialize) -> Vec<u8> {
    sign(&serde_json::to_vec(document).unwrap())
}

pub fn keypair() -> Ed25519KeyPair {
    Ed25519KeyPair::from_seed_unchecked(&[7u8; 32]).unwrap()
}

pub fn public_key() -> Vec<u8> {
    keypair().public_key().as_ref().to_vec()
}

/// A signed envelope of the bundled catalog stamped with `version`. Tests sign with the test key
/// above so they never depend on the real signing key (which is rotated from time to time).
pub fn sign_catalog(version: u64) -> Vec<u8> {
    let mut catalog = Catalog::bundled();
    catalog.catalog_version = version;
    sign_document(&catalog)
}

pub fn sign(payload: &[u8]) -> Vec<u8> {
    serde_json::json!({
        "payload": BASE64.encode(payload),
        "signature": BASE64.encode(keypair().sign(payload).as_ref()),
    })
    .to_string()
    .into_bytes()
}

/// A signed release at the given versions (bundled data with new version numbers).
pub fn envelopes(manifest: u64, catalog: u64, banners: u64, rules: u64) -> Envelopes {
    let mut c = Catalog::bundled();
    c.catalog_version = catalog;
    let mut b = BannerSet::bundled();
    b.banners_version = banners;
    let mut r = RuleSet::bundled();
    r.rules_version = rules;
    envelopes_of(manifest, c, b, r)
}

/// A signed release made of exactly these documents (their versions are what it names).
#[allow(
    clippy::needless_pass_by_value,
    reason = "a test helper that callers build values for"
)]
pub fn envelopes_of(manifest: u64, c: Catalog, b: BannerSet, r: RuleSet) -> Envelopes {
    let changes = vec![ChangeEntry {
        id: "banners:window:hk4e:x".into(),
        scope: ChangeScope::Banners,
        game: "hk4e".into(),
        ids: vec!["x".into()],
        summary: "The dates of a banner changed.".into(),
        severity: Severity::Major,
        note: None,
    }];
    envelopes_with_changes(manifest, c, b, r, changes)
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "a test helper that callers build values for"
)]
pub fn envelopes_with_changes(
    manifest: u64,
    c: Catalog,
    b: BannerSet,
    r: RuleSet,
    changes: Vec<ChangeEntry>,
) -> Envelopes {
    let (catalog, banners, rules) = (c.catalog_version, b.banners_version, r.rules_version);
    let m = Manifest {
        schema_version: 1,
        manifest_version: manifest,
        generated_at: "2026-11-01T00:00:00Z".into(),
        components: Components {
            catalog,
            banners,
            rules,
        },
        changes,
        unread_changes: 0,
    };
    Envelopes {
        manifest: sign_document(&m),
        catalog: sign_document(&c),
        banners: sign_document(&b),
        rules: sign_document(&r),
    }
}

/// The same release with one more change, of a kind this version does not know.
pub fn with_an_unknown_change(e: &Envelopes) -> Envelopes {
    let envelope: serde_json::Value = serde_json::from_slice(&e.manifest).unwrap();
    let payload = BASE64
        .decode(envelope["payload"].as_str().unwrap())
        .unwrap();
    let mut manifest: serde_json::Value = serde_json::from_slice(&payload).unwrap();
    let mut change = manifest["changes"][0].clone();
    change["id"] = "of-a-later-format".into();
    change["scope"] = "events".into();
    manifest["changes"].as_array_mut().unwrap().push(change);
    Envelopes {
        manifest: sign_document(&manifest),
        ..e.clone()
    }
}

/// A source with fixed answers that remembers what was asked.
#[derive(Default)]
pub struct Fake {
    pub files: Mutex<HashMap<String, Option<Vec<u8>>>>,
    pub asked: Mutex<Vec<String>>,
    pub offline: AtomicBool,
}

impl Fake {
    pub fn publish(&self, e: &Envelopes) {
        let mut files = self.files.lock().unwrap();
        files.insert("manifest".into(), Some(e.manifest.clone()));
        files.insert("catalog".into(), Some(e.catalog.clone()));
        files.insert("banners".into(), Some(e.banners.clone()));
        files.insert("rules".into(), Some(e.rules.clone()));
    }
    pub fn remove(&self, asset: &str) {
        self.files.lock().unwrap().insert(asset.into(), None);
    }
    pub fn put(&self, asset: &str, bytes: Vec<u8>) {
        self.files.lock().unwrap().insert(asset.into(), Some(bytes));
    }
}

impl Source for Fake {
    fn get(
        &self,
        asset: &str,
        _max: usize,
    ) -> impl Future<Output = Result<Vec<u8>, SourceError>> + Send {
        self.asked.lock().unwrap().push(asset.to_string());
        let answer = if self.offline.load(Ordering::Relaxed) {
            Err(SourceError::Failed(NetError::new(Cause::Connect)))
        } else {
            match self.files.lock().unwrap().get(asset) {
                Some(Some(bytes)) => Ok(bytes.clone()),
                _ => Err(SourceError::NotFound),
            }
        };
        async move { answer }
    }
}

pub fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wishtory-release-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The bundled release is version 1 here, so any signed release above it is "newer".
pub fn open(dir: &Path) -> Feeds {
    open_with_banners(dir, BannerSet::bundled())
}

pub fn open_with_banners(dir: &Path, banners: BannerSet) -> Feeds {
    let mut manifest = Manifest::bundled();
    manifest.manifest_version = 1;
    let mut catalog = Catalog::bundled();
    catalog.catalog_version = 1;
    let mut banners = banners;
    banners.banners_version = 1;
    let mut rules = RuleSet::bundled();
    rules.rules_version = 1;
    manifest.components = Components {
        catalog: 1,
        banners: 1,
        rules: 1,
    };
    ReleaseStore::open_with(dir, Some(public_key()), manifest, catalog, banners, rules)
}

pub fn versions(f: &Feeds) -> (u64, u64, u64, u64) {
    (
        f.release.current().manifest_version,
        f.catalog.current().catalog_version,
        f.banners.current().banners_version,
        f.rules.current().rules_version,
    )
}

pub fn run<T>(f: impl Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(f)
}
