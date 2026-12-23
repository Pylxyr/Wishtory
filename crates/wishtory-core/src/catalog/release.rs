//! Releases: check and stage, apply, history.

use super::{
    BannerSet, BannerStore, Catalog, CatalogStore, ChangeEntry, Manifest, Source, SourceError,
    feed::{Feed, max_envelope_bytes, open_envelope},
    store::{FeedStore, cached, prune, read_limited},
};
use crate::{
    error::AppError,
    fsutil::write_atomic,
    impact::Impact,
    logging::Level,
    rules::{RuleSet, RulesStore},
    schedule,
};
use serde::{Deserialize, Serialize};
use std::{
    fmt, io,
    mem::DropGuard,
    path::{Path, PathBuf},
    pin::pin,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};

const UPDATE_INTERVAL: i64 = 24 * 60 * 60;
/// After a check that brought no answer (offline, a timeout, a server error) or found a release that is only half
/// published, the next automatic check is due after this much, not after a whole day: a bad moment at launch should
/// not delay an update until tomorrow, and must still not be repeated on every launch.
const RETRY_INTERVAL: i64 = 60 * 60;

const STAGED_DIR: &str = "catalog-staged";
const HISTORY_FILE: &str = "catalog-history.json";
const DISMISSED_FILE: &str = "catalog-dismissed";
/// When the server was last asked, in Unix seconds.
const CHECK_FILE: &str = "manifest-last-check";
/// The same, and only there while the last check has to be repeated soon.
const RETRY_FILE: &str = "manifest-check-failed";
/// The release in use and the one before it, in case a file of the newer one gets damaged.
const RELEASES_KEPT: usize = 2;
const HISTORY_KEEP: usize = 20;
const HISTORY_CHANGES_KEPT: usize = 100;
const MAX_HISTORY_BYTES: usize = 8 * 1024 * 1024;

/// The four signed envelopes of one release, exactly as downloaded.
#[derive(Debug, Clone)]
pub struct Envelopes {
    pub manifest: Vec<u8>,
    pub catalog: Vec<u8>,
    pub banners: Vec<u8>,
    pub rules: Vec<u8>,
}

/// Picks one envelope out of a release.
type EnvelopePart = fn(&Envelopes) -> &[u8];

impl Envelopes {
    const FILES: [(&str, EnvelopePart); 4] = [
        ("manifest.envelope.json", |e| e.manifest.as_slice()),
        ("catalog.envelope.json", |e| e.catalog.as_slice()),
        ("banners.envelope.json", |e| e.banners.as_slice()),
        ("rules.envelope.json", |e| e.rules.as_slice()),
    ];
}

/// A release that was downloaded in full and verified, but is not in use.
#[derive(Debug)]
pub struct StagedRelease {
    pub manifest: Arc<Manifest>,
    pub catalog: Arc<Catalog>,
    pub banners: Arc<BannerSet>,
    pub rules: Arc<RuleSet>,
    pub envelopes: Envelopes,
}

/// What a check did.
#[derive(Debug)]
pub enum CheckOutcome {
    /// Another check was already running.
    Busy,
    /// The once-a-day gate said it is too early to ask the server.
    NotDue,
    /// The published release is not newer than the one in use.
    Current,
    /// The release is only partly published (a component is missing, older or newer than the manifest names).
    /// Nothing changed; a check within the hour tries again. The text is for the person.
    NotReady(String),
    /// A newer release is downloaded, verified and kept on disk, waiting to be applied.
    Staged(Arc<StagedRelease>),
}

/// How a check ended, as the UI is told. A closed set: a status nobody handles cannot be invented.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckStatus {
    UpToDate,
    AlreadyChecking,
    NotReady,
    /// Downloaded and kept, not yet applied or put up for review.
    Staged,
    Applied,
    NeedsReview,
}

impl fmt::Display for CheckStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            CheckStatus::UpToDate => "up-to-date",
            CheckStatus::AlreadyChecking => "already-checking",
            CheckStatus::NotReady => "not-ready",
            CheckStatus::Staged => "staged",
            CheckStatus::Applied => "applied",
            CheckStatus::NeedsReview => "needs-review",
        })
    }
}

impl CheckOutcome {
    pub fn status(&self) -> CheckStatus {
        match self {
            CheckOutcome::Busy => CheckStatus::AlreadyChecking,
            CheckOutcome::NotDue | CheckOutcome::Current => CheckStatus::UpToDate,
            CheckOutcome::NotReady(_) => CheckStatus::NotReady,
            CheckOutcome::Staged(_) => CheckStatus::Staged,
        }
    }
}

/// One applied release, kept for the catalog history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub manifest_version: u64,
    /// Unix seconds.
    pub applied_at: u64,
    /// `true` when nothing needed review and it was applied by itself.
    pub automatic: bool,
    pub affected_pulls: u64,
    /// The whole log has this many entries; `changes` holds the most important ones.
    pub changes_total: u32,
    pub changes: Vec<ChangeEntry>,
}

/// What `ReleaseStore::install` replaced, so a failed commit can put it back.
pub struct Applied {
    previous_manifest: Arc<Manifest>,
    previous_catalog: Arc<Catalog>,
    previous_banners: Arc<BannerSet>,
    previous_rules: Arc<RuleSet>,
    manifest_cache: PathBuf,
}

/// Everything `ReleaseStore::open` builds: the release logic and the three feeds it keeps in step.
pub struct Feeds {
    pub release: ReleaseStore,
    pub catalog: CatalogStore,
    pub banners: BannerStore,
    pub rules: RulesStore,
}

/// The current release (a manifest and the three feeds it names), a staged one, the catalog
/// history, and the checks that fetch newer releases. A release is only ever used whole: the
/// three feeds are opened at exactly the versions the current manifest names.
pub struct ReleaseStore {
    manifest: FeedStore<Manifest>,
    app_data: PathBuf,
    /// `None` checks signatures against the pinned key; tests use their own.
    key: Option<Vec<u8>>,
    checking: AtomicBool,
    staged: Mutex<Option<Arc<StagedRelease>>>,
    /// The impact of the staged release on the saved pulls, kept while nothing has changed.
    pub(crate) impact: Mutex<Option<Arc<Impact>>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn unix_now() -> i64 {
    jiff::Timestamp::now().as_second()
}

/// A number in a small file of its own. One that cannot be read counts as not there.
fn read_number<T: std::str::FromStr>(path: &Path) -> Option<T> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

impl ReleaseStore {
    /// Opens the release the newest usable cached manifest names, or the bundled one when that is newer or no
    /// cached release can be loaded whole.
    pub fn open(app_data: &Path) -> Feeds {
        Self::open_with(
            app_data,
            None,
            Manifest::bundled(),
            Catalog::bundled(),
            BannerSet::bundled(),
            RuleSet::bundled(),
        )
    }

    pub(super) fn open_with(
        app_data: &Path,
        key: Option<Vec<u8>>,
        bundled_manifest: Manifest,
        bundled_catalog: Catalog,
        bundled_banners: BannerSet,
        bundled_rules: RuleSet,
    ) -> Feeds {
        let sign = key.as_deref();
        let cached = cached::<Manifest>(app_data, sign)
            .take_while(|m| m.manifest_version >= bundled_manifest.manifest_version)
            .find_map(|m| {
                let parts = m.components;
                let catalog =
                    FeedStore::open_exact(app_data, parts.catalog, &bundled_catalog, sign);
                let banners =
                    FeedStore::open_exact(app_data, parts.banners, &bundled_banners, sign);
                let rules = FeedStore::open_exact(app_data, parts.rules, &bundled_rules, sign);
                if catalog.is_none() || banners.is_none() || rules.is_none() {
                    wlog!(
                        Level::Warn,
                        "game data {} cannot be loaded whole, trying the one before it",
                        m.manifest_version
                    );
                }
                Some((m, catalog?, banners?, rules?))
            });
        let (manifest, catalog, banners, rules) = cached.unwrap_or_else(|| {
            (
                bundled_manifest,
                FeedStore::new(app_data, bundled_catalog),
                FeedStore::new(app_data, bundled_banners),
                FeedStore::new(app_data, bundled_rules),
            )
        });
        Feeds {
            release: ReleaseStore {
                manifest: FeedStore::new(app_data, manifest),
                app_data: app_data.to_path_buf(),
                key,
                checking: AtomicBool::new(false),
                staged: Mutex::new(None),
                impact: Mutex::new(None),
            },
            catalog,
            banners,
            rules,
        }
    }

    /// The release in use.
    pub fn current(&self) -> Arc<Manifest> {
        self.manifest.current()
    }

    fn file(&self, name: &str) -> PathBuf {
        self.app_data.join(name)
    }

    /// Unix seconds of the last time the server was asked (a failed attempt counts).
    pub fn last_check(&self) -> Option<u64> {
        read_number(&self.file(CHECK_FILE))
    }

    fn check_due(&self) -> bool {
        match read_number(&self.file(RETRY_FILE)) {
            Some(failed) => schedule::due(Some(failed), unix_now(), RETRY_INTERVAL),
            None => schedule::due(
                read_number(&self.file(CHECK_FILE)),
                unix_now(),
                UPDATE_INTERVAL,
            ),
        }
    }

    /// Asks for a newer release and, when there is one, downloads and verifies the manifest and
    /// every component and keeps them on disk. Nothing in use changes. A release whose parts are
    /// missing, older or newer than the manifest names is "not ready": the next check tries again.
    /// `force` skips the once-a-day gate.
    pub async fn check(&self, source: &impl Source, force: bool) -> Result<CheckOutcome, AppError> {
        if self.checking.swap(true, Ordering::AcqRel) {
            return Ok(CheckOutcome::Busy);
        }
        // Clears the flag on every way out of this function, including `?` and a panic.
        let _checking = DropGuard::new(&self.checking, |flag| flag.store(false, Ordering::Release));
        if !force && !self.check_due() {
            return Ok(CheckOutcome::NotDue);
        }
        // Until this check has a good end, the next one is due within the hour. Written first, so that a start
        // without a connection, or an app that is closed meanwhile, does not ask again on every launch.
        let now = unix_now().to_string();
        let _ = std::fs::write(self.file(CHECK_FILE), &now);
        let _ = std::fs::write(self.file(RETRY_FILE), &now);
        let outcome = self.download_newer(source).await?;
        if matches!(outcome, CheckOutcome::Current | CheckOutcome::Staged(_)) {
            let _ = std::fs::remove_file(self.file(RETRY_FILE));
        }
        Ok(outcome)
    }

    async fn download_newer(&self, source: &impl Source) -> Result<CheckOutcome, AppError> {
        // All four at once, but the three large ones are given up as soon as the manifest says that nothing is new.
        let mut manifest = pin!(source.get(Manifest::ASSET, max_envelope_bytes::<Manifest>()));
        let mut parts = pin!(async {
            tokio::join!(
                source.get(Catalog::ASSET, max_envelope_bytes::<Catalog>()),
                source.get(BannerSet::ASSET, max_envelope_bytes::<BannerSet>()),
                source.get(RuleSet::ASSET, max_envelope_bytes::<RuleSet>()),
            )
        });
        let mut early = None;
        let manifest_bytes = tokio::select! {
            biased;
            bytes = &mut manifest => bytes,
            all = &mut parts => {
                early = Some(all);
                manifest.await
            }
        };
        let manifest_bytes = match manifest_bytes {
            Ok(bytes) => bytes,
            Err(SourceError::NotFound) => return Ok(not_ready("No game data is published yet.")),
            Err(SourceError::Failed(e)) => return Err(e.into()),
        };
        let manifest = self.open_file::<Manifest>(&manifest_bytes)?;
        let version = manifest.manifest_version;
        if version <= self.current().manifest_version {
            return Ok(CheckOutcome::Current);
        }
        if let Some(staged) = self.staged()
            && staged.manifest.manifest_version >= version
        {
            return Ok(CheckOutcome::Staged(staged));
        }
        let (catalog, banners, rules) = match early {
            Some(all) => all,
            None => parts.await,
        };
        let part = |label: &str, answer: Result<Vec<u8>, SourceError>| match answer {
            Ok(bytes) => Ok(bytes),
            Err(SourceError::NotFound) => {
                wlog!(
                    Level::Info,
                    "game data {version}: the {label} is not there yet"
                );
                Err(Problem::HalfPublished)
            }
            Err(SourceError::Failed(e)) => Err(Problem::Error(e.into())),
        };
        let complete = (|| {
            let envelopes = Envelopes {
                manifest: manifest_bytes,
                catalog: part(Catalog::LABEL, catalog)?,
                banners: part(BannerSet::LABEL, banners)?,
                rules: part(RuleSet::LABEL, rules)?,
            };
            self.verify_release(envelopes)
        })();
        let staged = match complete {
            Ok(staged) => Arc::new(staged),
            Err(Problem::HalfPublished) => {
                return Ok(not_ready(
                    "New game data is being published right now. Wishtory looks again within the hour.",
                ));
            }
            Err(Problem::Error(e)) => return Err(e),
        };
        self.write_staged(&staged.envelopes)?;
        *lock(&self.staged) = Some(staged.clone());
        *lock(&self.impact) = None;
        Ok(CheckOutcome::Staged(staged))
    }

    fn open_file<F: Feed>(&self, envelope: &[u8]) -> Result<F, AppError> {
        open_envelope(envelope, self.key.as_deref()).map_err(|why| {
            AppError::Message(format!(
                "The published game data could not be used: {why}. Nothing was changed, and Wishtory looks again \
                 within the hour. If this stays, look for a newer Wishtory."
            ))
        })
    }

    /// Verifies the signatures, contents and sizes of all four envelopes and that the three
    /// components are exactly the versions the manifest names.
    fn verify_release(&self, envelopes: Envelopes) -> Result<StagedRelease, Problem> {
        let manifest: Manifest = self.open_file(&envelopes.manifest)?;
        let catalog: Catalog = self.open_file(&envelopes.catalog)?;
        let banners: BannerSet = self.open_file(&envelopes.banners)?;
        let rules: RuleSet = self.open_file(&envelopes.rules)?;
        let named = manifest.components;
        for (label, have, want) in [
            (Catalog::LABEL, catalog.version(), named.catalog),
            (BannerSet::LABEL, banners.version(), named.banners),
            (RuleSet::LABEL, rules.version(), named.rules),
        ] {
            if have != want {
                wlog!(
                    Level::Info,
                    "game data {} names version {want} of the {label}, but {have} is published",
                    manifest.manifest_version
                );
                return Err(Problem::HalfPublished);
            }
        }
        Ok(StagedRelease {
            manifest: Arc::new(manifest),
            catalog: Arc::new(catalog),
            banners: Arc::new(banners),
            rules: Arc::new(rules),
            envelopes,
        })
    }

    fn write_staged(&self, envelopes: &Envelopes) -> io::Result<()> {
        let dir = self.file(STAGED_DIR);
        let temp = self.file(&format!("{STAGED_DIR}.tmp"));
        let _ = std::fs::remove_dir_all(&temp);
        std::fs::create_dir_all(&temp)?;
        for (name, part) in Envelopes::FILES {
            write_atomic(&temp.join(name), part(envelopes))?;
        }
        // A newer release replaces an older staged one. A crash between these two steps leaves
        // nothing staged, which the next check puts right.
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::rename(&temp, &dir).inspect_err(|_| {
            let _ = std::fs::remove_dir_all(&temp);
        })
    }

    /// The staged release, loaded from disk and verified again the first time it is used in this
    /// run. A copy that fails verification, is not newer than the release in use, or no longer
    /// has all its parts is dropped.
    pub fn staged(&self) -> Option<Arc<StagedRelease>> {
        let mut memo = lock(&self.staged);
        if !self.file(STAGED_DIR).join(Envelopes::FILES[0].0).is_file() {
            *memo = None;
            return None;
        }
        let is_newer = |staged: &StagedRelease| {
            staged.manifest.manifest_version > self.current().manifest_version
        };
        if let Some(staged) = memo.as_ref().filter(|staged| is_newer(staged)) {
            return Some(staged.clone());
        }
        *memo = self.load_staged().filter(is_newer).map(Arc::new);
        let staged = memo.clone();
        drop(memo);
        if staged.is_none() {
            self.drop_staged();
        }
        staged
    }

    fn load_staged(&self) -> Option<StagedRelease> {
        let read =
            |at: usize, max| read_limited(&self.file(STAGED_DIR).join(Envelopes::FILES[at].0), max);
        let envelopes = Envelopes {
            manifest: read(0, max_envelope_bytes::<Manifest>())?,
            catalog: read(1, max_envelope_bytes::<Catalog>())?,
            banners: read(2, max_envelope_bytes::<BannerSet>())?,
            rules: read(3, max_envelope_bytes::<RuleSet>())?,
        };
        self.verify_release(envelopes).ok()
    }

    /// Forgets the staged release (a newer one replaced it, it was applied, or it failed to load).
    pub fn drop_staged(&self) {
        *lock(&self.staged) = None;
        *lock(&self.impact) = None;
        let _ = std::fs::remove_dir_all(self.file(STAGED_DIR));
        let _ = std::fs::remove_file(self.file(DISMISSED_FILE));
    }

    /// "Not now": the release stays staged but the start-up notice is not shown again for it.
    pub fn dismiss(&self, version: u64) {
        let _ = std::fs::write(self.file(DISMISSED_FILE), version.to_string());
    }

    pub fn dismissed(&self) -> Option<u64> {
        read_number(&self.file(DISMISSED_FILE))
    }

    /// Makes the staged release the one in use, all three feeds and the manifest together. Every
    /// file is kept before the manifest is, and the manifest is what makes the release current,
    /// so a crash at any point leaves either the old release or the new one, never a mix. The
    /// caller runs this inside the database transaction that re-derives saved banners and
    /// calls `revert` if that transaction then fails.
    pub fn install(
        &self,
        staged: &StagedRelease,
        catalog: &CatalogStore,
        banners: &BannerStore,
        rules: &RulesStore,
    ) -> Result<Applied, String> {
        let previous_manifest = self.current();
        let version = staged.manifest.manifest_version;
        if version <= previous_manifest.manifest_version {
            return Err("This game data is not newer than what is in use.".into());
        }
        (|| {
            catalog.cache(staged.catalog.version(), &staged.envelopes.catalog)?;
            banners.cache(staged.banners.version(), &staged.envelopes.banners)?;
            rules.cache(staged.rules.version(), &staged.envelopes.rules)?;
            self.manifest.cache(version, &staged.envelopes.manifest)
        })()
        .map_err(|e: io::Error| format!("The new game data could not be saved: {e}."))?;
        let applied = Applied {
            previous_manifest,
            previous_catalog: catalog.current(),
            previous_banners: banners.current(),
            previous_rules: rules.current(),
            manifest_cache: self.manifest.cache_file(version),
        };
        catalog.set_current(staged.catalog.clone());
        banners.set_current(staged.banners.clone());
        rules.set_current(staged.rules.clone());
        self.manifest.set_current(staged.manifest.clone());
        Ok(applied)
    }

    /// Puts the previous release back after `install` when the database could not follow.
    pub fn revert(
        &self,
        applied: Applied,
        catalog: &CatalogStore,
        banners: &BannerStore,
        rules: &RulesStore,
    ) {
        let _ = std::fs::remove_file(&applied.manifest_cache);
        catalog.set_current(applied.previous_catalog);
        banners.set_current(applied.previous_banners);
        rules.set_current(applied.previous_rules);
        self.manifest.set_current(applied.previous_manifest);
    }

    /// Records an applied release, removes it from staging and tidies up the ones it made obsolete.
    pub fn finish(&self, staged: &StagedRelease, automatic: bool, affected_pulls: u64) {
        let mut changes = staged.manifest.changes.clone();
        changes.sort_by(|a, b| a.severity.cmp(&b.severity).then_with(|| a.id.cmp(&b.id)));
        let entry = HistoryEntry {
            manifest_version: staged.manifest.manifest_version,
            applied_at: unix_now().unsigned_abs(),
            automatic,
            affected_pulls,
            changes_total: u32::try_from(changes.len()).unwrap_or(u32::MAX),
            changes: changes.into_iter().take(HISTORY_CHANGES_KEPT).collect(),
        };
        let mut history = self.history();
        history.insert(0, entry);
        history.truncate(HISTORY_KEEP);
        if let Ok(json) = serde_json::to_vec(&history) {
            let _ = write_atomic(&self.file(HISTORY_FILE), &json);
        }
        self.drop_staged();
        self.prune();
    }

    /// Keeps the files of the last releases on disk and deletes older ones.
    fn prune(&self) {
        let in_use = self.current().manifest_version;
        let kept: Vec<Manifest> = cached::<Manifest>(&self.app_data, self.key.as_deref())
            .skip_while(|m| m.manifest_version > in_use)
            .take(RELEASES_KEPT)
            .collect();
        let versions = |of: fn(&Manifest) -> u64| kept.iter().map(of).collect::<Vec<_>>();
        prune::<Manifest>(&self.app_data, &versions(|m| m.manifest_version));
        prune::<Catalog>(&self.app_data, &versions(|m| m.components.catalog));
        prune::<BannerSet>(&self.app_data, &versions(|m| m.components.banners));
        prune::<RuleSet>(&self.app_data, &versions(|m| m.components.rules));
    }

    /// Applied releases, newest first.
    pub fn history(&self) -> Vec<HistoryEntry> {
        read_limited(&self.file(HISTORY_FILE), MAX_HISTORY_BYTES)
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }
}

fn not_ready(text: &str) -> CheckOutcome {
    CheckOutcome::NotReady(text.into())
}

enum Problem {
    /// A part is missing, older or newer than the manifest names: try again later.
    HalfPublished,
    Error(AppError),
}

impl From<AppError> for Problem {
    fn from(e: AppError) -> Self {
        Self::Error(e)
    }
}

#[cfg(test)]
mod tests {
    use super::{super::testkit::*, *};
    use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
    use ring::signature::Ed25519KeyPair;

    #[test]
    fn a_check_stages_a_release_without_installing_it() {
        let dir = scratch("stage");
        let feeds = open(&dir);
        let source = Fake::default();
        source.publish(&envelopes(2, 5, 6, 3));
        let outcome = run(feeds.release.check(&source, true)).unwrap();
        assert_eq!(outcome.status(), CheckStatus::Staged);
        // The current data is untouched.
        assert_eq!(versions(&feeds), (1, 1, 1, 1));
        assert!(feeds.release.staged().is_some());
        // A request names only the four fixed files and nothing else.
        let mut asked = source.asked.lock().unwrap().clone();
        asked.sort();
        assert_eq!(asked, ["banners", "catalog", "manifest", "rules"]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_staged_release_survives_a_restart_and_is_verified_again() {
        let dir = scratch("restart");
        let source = Fake::default();
        source.publish(&envelopes(2, 5, 6, 3));
        {
            let feeds = open(&dir);
            run(feeds.release.check(&source, true)).unwrap();
            // The app is closed before the person decided anything.
        }
        let feeds = open(&dir);
        assert_eq!(versions(&feeds), (1, 1, 1, 1));
        assert_eq!(feeds.release.staged().unwrap().manifest.manifest_version, 2);
        // A staged copy that was changed on disk is dropped, and the data in use stays.
        let reopened = open(&dir);
        let file = dir.join(STAGED_DIR).join("catalog.envelope.json");
        let mut bytes = std::fs::read(&file).unwrap();
        let at = bytes.len() / 2;
        bytes[at] ^= 1;
        std::fs::write(&file, bytes).unwrap();
        assert!(reopened.release.staged().is_none());
        assert!(!dir.join(STAGED_DIR).exists());
        assert_eq!(versions(&reopened), (1, 1, 1, 1));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn tampered_manifests_and_components_are_rejected_and_nothing_is_staged() {
        let dir = scratch("tamper");
        let feeds = open(&dir);
        let good = envelopes(2, 5, 6, 3);
        // A manifest signed with another key.
        let other = Ed25519KeyPair::from_seed_unchecked(&[9u8; 32]).unwrap();
        let manifest_json: serde_json::Value = {
            let envelope: serde_json::Value = serde_json::from_slice(&good.manifest).unwrap();
            let payload = BASE64
                .decode(envelope["payload"].as_str().unwrap())
                .unwrap();
            serde_json::from_slice(&payload).unwrap()
        };
        let payload = manifest_json.to_string().into_bytes();
        let forged = serde_json::json!({
            "payload": BASE64.encode(&payload),
            "signature": BASE64.encode(other.sign(&payload).as_ref()),
        })
        .to_string()
        .into_bytes();
        let source = Fake::default();
        source.publish(&good);
        source.put("manifest", forged);
        assert!(run(feeds.release.check(&source, true)).is_err());
        // A component whose bytes changed after signing.
        source.publish(&good);
        let mut bad = good.rules.clone();
        let at = bad.len() / 2;
        bad[at] ^= 1;
        source.put("rules", bad);
        assert!(run(feeds.release.check(&source, true)).is_err());
        assert!(feeds.release.staged().is_none());
        assert!(!dir.join(STAGED_DIR).exists());
        assert_eq!(versions(&feeds), (1, 1, 1, 1));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_downgraded_or_repeated_manifest_changes_nothing() {
        let dir = scratch("downgrade");
        let feeds = open(&dir);
        let source = Fake::default();
        // A manifest equal to the release in use is not an update (lower ones are the same case).
        source.publish(&envelopes(1, 5, 6, 3));
        let outcome = run(feeds.release.check(&source, true)).unwrap();
        assert_eq!(outcome.status(), CheckStatus::UpToDate);
        assert!(feeds.release.staged().is_none());
        assert_eq!(versions(&feeds), (1, 1, 1, 1));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_partly_published_release_is_not_ready_and_keeps_the_current_data() {
        let dir = scratch("partial");
        let feeds = open(&dir);
        let source = Fake::default();
        // The manifest names components that are not all there yet.
        for missing in ["catalog", "banners", "rules"] {
            source.publish(&envelopes(2, 5, 6, 3));
            source.remove(missing);
            let outcome = run(feeds.release.check(&source, true)).unwrap();
            assert_eq!(outcome.status(), CheckStatus::NotReady, "{missing}");
            assert!(feeds.release.staged().is_none());
        }
        // A component older than the manifest names (the previous release's file).
        source.publish(&envelopes(2, 5, 6, 3));
        source.put("banners", envelopes(2, 5, 4, 3).banners);
        assert_eq!(
            run(feeds.release.check(&source, true)).unwrap().status(),
            CheckStatus::NotReady
        );
        // A component newer than the manifest names (the next release is half published).
        source.publish(&envelopes(2, 5, 6, 3));
        source.put("catalog", envelopes(3, 9, 6, 3).catalog);
        assert_eq!(
            run(feeds.release.check(&source, true)).unwrap().status(),
            CheckStatus::NotReady
        );
        // No manifest at all.
        source.remove("manifest");
        assert_eq!(
            run(feeds.release.check(&source, true)).unwrap().status(),
            CheckStatus::NotReady
        );
        assert!(feeds.release.staged().is_none());
        assert_eq!(versions(&feeds), (1, 1, 1, 1));
        // The next check, once it is complete, stages it.
        source.publish(&envelopes(2, 5, 6, 3));
        assert_eq!(
            run(feeds.release.check(&source, true)).unwrap().status(),
            CheckStatus::Staged
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_failed_download_changes_nothing_and_counts_as_a_check() {
        let dir = scratch("offline");
        let feeds = open(&dir);
        let source = Fake::default();
        source.offline.store(true, Ordering::Relaxed);
        assert!(run(feeds.release.check(&source, false)).is_err());
        assert!(feeds.release.last_check().is_some());
        // The once-a-day gate now holds; a forced check goes through.
        assert_eq!(
            run(feeds.release.check(&source, false)).unwrap().status(),
            CheckStatus::UpToDate
        );
        assert!(run(feeds.release.check(&source, true)).is_err());
        assert_eq!(versions(&feeds), (1, 1, 1, 1));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Pretends that the last check was `seconds` ago.
    fn age_the_last_check(dir: &Path, seconds: i64) {
        for file in [CHECK_FILE, RETRY_FILE] {
            if dir.join(file).exists() {
                std::fs::write(dir.join(file), (unix_now() - seconds).to_string()).unwrap();
            }
        }
    }

    #[test]
    fn a_check_without_a_good_end_is_repeated_after_an_hour_not_a_day() {
        type Trouble = fn(&Fake);
        let troubles: [(&str, Trouble); 4] = [
            ("no connection", |s| {
                s.offline.store(true, Ordering::Relaxed);
            }),
            ("a part is not there yet", |s| s.remove("rules")),
            ("a part is the one before", |s| {
                s.put("banners", envelopes(2, 5, 4, 3).banners);
            }),
            ("nothing is there yet", |s| s.remove("manifest")),
        ];
        for (what, trouble) in troubles {
            let dir = scratch("retry");
            let feeds = open(&dir);
            let source = Fake::default();
            source.publish(&envelopes(2, 5, 6, 3));
            trouble(&source);
            let _ = run(feeds.release.check(&source, false));
            assert!(feeds.release.last_check().is_some(), "{what}");
            // Just asked: not due again yet, also not after a restart.
            assert!(!feeds.release.check_due(), "{what}");
            assert!(!open(&dir).release.check_due(), "{what}");
            age_the_last_check(&dir, RETRY_INTERVAL + 1);
            assert!(feeds.release.check_due(), "{what}");
            // Once the release is there, the one-day rhythm is back.
            source.offline.store(false, Ordering::Relaxed);
            source.publish(&envelopes(2, 5, 6, 3));
            let outcome = run(feeds.release.check(&source, false)).unwrap();
            assert_eq!(outcome.status(), CheckStatus::Staged, "{what}");
            age_the_last_check(&dir, RETRY_INTERVAL + 1);
            assert!(!feeds.release.check_due(), "{what}");
            age_the_last_check(&dir, UPDATE_INTERVAL + 1);
            assert!(feeds.release.check_due(), "{what}");
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn a_check_while_the_clock_was_wrong_does_not_stop_the_next_ones() {
        let dir = scratch("clock");
        let feeds = open(&dir);
        let next_year = (unix_now() + 365 * 24 * 60 * 60).to_string();
        for file in [CHECK_FILE, RETRY_FILE] {
            std::fs::write(dir.join(file), &next_year).unwrap();
            assert!(feeds.release.check_due(), "{file}");
        }
        // A stamp that a crash left empty is no reason to wait either.
        std::fs::write(dir.join(CHECK_FILE), "").unwrap();
        std::fs::remove_file(dir.join(RETRY_FILE)).unwrap();
        assert!(feeds.release.check_due());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_failed_check_says_what_to_do_and_not_where_it_asked() {
        let dir = scratch("words");
        let feeds = open(&dir);
        let source = Fake::default();
        source.offline.store(true, Ordering::Relaxed);
        let error = run(feeds.release.check(&source, true)).unwrap_err();
        assert!(matches!(error, AppError::Network(_)), "{error}");
        source.offline.store(false, Ordering::Relaxed);
        source.publish(&envelopes(2, 5, 6, 3));
        source.put("rules", sign_catalog(3));
        let error = run(feeds.release.check(&source, true))
            .unwrap_err()
            .to_string();
        assert!(error.contains("Nothing was changed"), "{error}");
        assert!(!error.contains("http"), "{error}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_newer_release_replaces_a_staged_one() {
        let dir = scratch("replace");
        let feeds = open(&dir);
        let source = Fake::default();
        source.publish(&envelopes(2, 5, 6, 3));
        run(feeds.release.check(&source, true)).unwrap();
        source.publish(&envelopes(3, 7, 6, 3));
        run(feeds.release.check(&source, true)).unwrap();
        assert_eq!(feeds.release.staged().unwrap().manifest.manifest_version, 3);
        assert_eq!(
            std::fs::read_dir(dir.join(STAGED_DIR)).unwrap().count(),
            4,
            "one release on disk, not two"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    fn install(feeds: &Feeds) -> Applied {
        let staged = feeds.release.staged().unwrap();
        feeds
            .release
            .install(&staged, &feeds.catalog, &feeds.banners, &feeds.rules)
            .unwrap()
    }

    #[test]
    fn applying_installs_all_four_together_and_survives_a_restart() {
        let dir = scratch("apply");
        let feeds = open(&dir);
        let source = Fake::default();
        source.publish(&envelopes(2, 5, 6, 3));
        run(feeds.release.check(&source, true)).unwrap();
        let staged = feeds.release.staged().unwrap();
        install(&feeds);
        assert_eq!(versions(&feeds), (2, 5, 6, 3));
        feeds.release.finish(&staged, false, 4);
        assert!(feeds.release.staged().is_none());
        let history = feeds.release.history();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].manifest_version, 2);
        assert_eq!(history[0].affected_pulls, 4);
        assert!(!history[0].automatic);
        assert_eq!(history[0].changes_total, 1);
        assert_eq!(versions(&open(&dir)), (2, 5, 6, 3));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_crash_before_the_manifest_is_kept_leaves_the_previous_release() {
        let dir = scratch("crash-early");
        let feeds = open(&dir);
        let source = Fake::default();
        let e = envelopes(2, 5, 6, 3);
        source.publish(&e);
        run(feeds.release.check(&source, true)).unwrap();
        // The components reached the disk, then the app died before the manifest was kept.
        let staged = feeds.release.staged().unwrap();
        feeds.catalog.cache(5, &staged.envelopes.catalog).unwrap();
        feeds.banners.cache(6, &staged.envelopes.banners).unwrap();
        feeds.rules.cache(3, &staged.envelopes.rules).unwrap();
        assert_eq!(versions(&open(&dir)), (1, 1, 1, 1));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Publishes, downloads and applies one release.
    fn update_to(feeds: &Feeds, envelopes: &Envelopes) {
        let source = Fake::default();
        source.publish(envelopes);
        run(feeds.release.check(&source, true)).unwrap();
        let staged = feeds.release.staged().unwrap();
        install(feeds);
        feeds.release.finish(&staged, true, 0);
    }

    #[test]
    fn a_damaged_file_costs_one_release_and_not_all_of_them() {
        let dir = scratch("damaged");
        let feeds = open(&dir);
        update_to(&feeds, &envelopes(2, 5, 6, 3));
        update_to(&feeds, &envelopes(3, 7, 8, 3));
        assert_eq!(versions(&open(&dir)), (3, 7, 8, 3));
        // A component of the newest release is damaged: the one before it is whole, and used whole.
        std::fs::write(dir.join("banners-cache/8.json"), b"damaged").unwrap();
        let reopened = open(&dir);
        assert_eq!(versions(&reopened), (2, 5, 6, 3));
        // The next check brings the newest one back.
        update_to(&reopened, &envelopes(3, 7, 8, 3));
        assert_eq!(versions(&open(&dir)), (3, 7, 8, 3));
        // With no release left whole, the bundled one is used.
        for file in ["banners-cache/8.json", "banners-cache/6.json"] {
            std::fs::write(dir.join(file), b"damaged").unwrap();
        }
        assert_eq!(versions(&open(&dir)), (1, 1, 1, 1));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn files_of_older_releases_are_deleted() {
        let dir = scratch("tidy");
        let feeds = open(&dir);
        for n in 2..7 {
            update_to(&feeds, &envelopes(n, n + 10, 6, n));
        }
        let names = |folder: &str| {
            let mut names: Vec<_> = std::fs::read_dir(dir.join(folder))
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        };
        assert_eq!(names("manifest-cache"), ["5.json", "6.json"]);
        assert_eq!(names("catalog-cache"), ["15.json", "16.json"]);
        assert_eq!(names("banners-cache"), ["6.json"]);
        assert_eq!(names("rules-cache"), ["5.json", "6.json"]);
        assert_eq!(versions(&open(&dir)), (6, 16, 6, 6));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_component_published_again_under_its_number_is_the_one_used() {
        let dir = scratch("again");
        let feeds = open(&dir);
        update_to(&feeds, &envelopes(2, 5, 6, 3));
        let mut corrected = Catalog::bundled();
        corrected.catalog_version = 5;
        corrected.items[0].name = "Corrected".into();
        let (mut banners, mut rules) = (BannerSet::bundled(), RuleSet::bundled());
        banners.banners_version = 6;
        rules.rules_version = 3;
        update_to(&feeds, &envelopes_of(3, corrected, banners, rules));
        assert_eq!(open(&dir).catalog.current().items[0].name, "Corrected");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn nothing_new_does_not_wait_for_the_large_files() {
        /// The manifest answers at once, the other files never do.
        struct OnlyManifest(Vec<u8>);
        impl Source for OnlyManifest {
            async fn get(&self, asset: &str, _: usize) -> Result<Vec<u8>, SourceError> {
                if asset != "manifest" {
                    std::future::pending::<()>().await;
                }
                Ok(self.0.clone())
            }
        }
        let dir = scratch("nothing-new");
        let feeds = open(&dir);
        let source = OnlyManifest(envelopes(1, 5, 6, 3).manifest);
        let outcome = run(feeds.release.check(&source, true)).unwrap();
        assert_eq!(outcome.status(), CheckStatus::UpToDate);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_failed_commit_puts_the_previous_release_back() {
        let dir = scratch("revert");
        let feeds = open(&dir);
        let source = Fake::default();
        source.publish(&envelopes(2, 5, 6, 3));
        run(feeds.release.check(&source, true)).unwrap();
        let applied = install(&feeds);
        assert_eq!(versions(&feeds), (2, 5, 6, 3));
        feeds
            .release
            .revert(applied, &feeds.catalog, &feeds.banners, &feeds.rules);
        assert_eq!(versions(&feeds), (1, 1, 1, 1));
        assert_eq!(versions(&open(&dir)), (1, 1, 1, 1));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_release_that_is_not_newer_is_not_installed() {
        let dir = scratch("older");
        let feeds = open(&dir);
        let source = Fake::default();
        source.publish(&envelopes(2, 5, 6, 3));
        run(feeds.release.check(&source, true)).unwrap();
        let staged = feeds.release.staged().unwrap();
        install(&feeds);
        assert!(
            feeds
                .release
                .install(&staged, &feeds.catalog, &feeds.banners, &feeds.rules)
                .is_err()
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn not_now_is_remembered_until_the_staged_release_goes() {
        let dir = scratch("dismiss");
        let feeds = open(&dir);
        assert_eq!(feeds.release.dismissed(), None);
        feeds.release.dismiss(2);
        assert_eq!(open(&dir).release.dismissed(), Some(2));
        feeds.release.drop_staged();
        assert_eq!(feeds.release.dismissed(), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn history_keeps_the_latest_twenty_with_the_most_important_changes() {
        let dir = scratch("history");
        let feeds = open(&dir);
        let source = Fake::default();
        for n in 0..22u64 {
            source.publish(&envelopes(2 + n, 5, 6, 3));
            let staged = Arc::new(
                feeds
                    .release
                    .verify_release(envelopes(2 + n, 5, 6, 3))
                    .ok()
                    .unwrap(),
            );
            feeds.release.finish(&staged, true, 0);
        }
        let history = feeds.release.history();
        assert_eq!(history.len(), HISTORY_KEEP);
        assert_eq!(history[0].manifest_version, 23);
        assert!(history[0].automatic);
        let _ = std::fs::remove_dir_all(dir);
    }
}
