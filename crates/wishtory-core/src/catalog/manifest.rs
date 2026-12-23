//! The manifest: which documents make up one catalog release, and what changed in it.

use super::feed::{Feed, Rows, is_text, read_document};
use crate::logging::Level;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

const MAX_CHANGES: usize = 2_000;
const MAX_CHANGE_IDS: usize = 100;
const GAME_IDS: [&str; 3] = ["hk4e", "hkrpg", "nap"];

/// How much a change can matter for saved pulls, by the fixed rules of `scripts/changelog.mjs`. Ordered from most to
/// least important.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "ChangeSeverity"))]
pub enum Severity {
    Major,
    Minor,
    Info,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum ChangeScope {
    Items,
    Banners,
    Rules,
}

/// One line of the change log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeEntry {
    pub id: String,
    pub scope: ChangeScope,
    pub game: String,
    /// Item ids, banner ids or pity rule keys the change concerns (at most 100).
    pub ids: Vec<String>,
    /// Plain language, shown to the person as written.
    pub summary: String,
    pub severity: Severity,
    /// A maintainer's note from `catalog/changes.json`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// The exact feed versions that make up one catalog release.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "CatalogComponents"))]
pub struct Components {
    pub catalog: u64,
    pub banners: u64,
    pub rules: u64,
}

/// A signed description of a complete catalog release (`manifest.envelope.json`). Older apps never
/// ask for it; they keep reading the three feeds it names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Manifest {
    pub schema_version: u32,
    /// The one version the person sees.
    pub manifest_version: u64,
    pub generated_at: String,
    pub components: Components,
    pub changes: Vec<ChangeEntry>,
    /// How many changes this version could not read. Such a release is never applied without asking, because
    /// one of them may be a change of the pity rules.
    #[serde(skip)]
    pub unread_changes: usize,
}

#[derive(Deserialize)]
struct Document {
    manifest_version: u64,
    generated_at: String,
    components: Components,
    changes: Rows<ChangeEntry>,
}

impl ChangeEntry {
    fn is_usable(&self) -> bool {
        // Longer texts are cut off by the publisher, so these limits count letters like it does.
        let fits = |text: &str, max: usize| is_text(text, max * 4) && text.chars().count() <= max;
        fits(&self.id, 120)
            && fits(&self.summary, 400)
            && GAME_IDS.contains(&self.game.as_str())
            && self.ids.len() <= MAX_CHANGE_IDS
            && self.ids.iter().all(|id| fits(id, 160))
            && self.note.as_deref().is_none_or(|note| fits(note, 500))
    }
}

impl Manifest {
    pub fn bundled() -> Self {
        Self::parse_and_validate(include_bytes!("../../../../catalog/manifest.json"))
            .expect("bundled manifest must validate")
    }

    pub fn parse_and_validate(bytes: &[u8]) -> Result<Self, String> {
        let document: Document = read_document::<Self, _>(bytes)?;
        let c = document.components;
        if c.catalog == 0 || c.banners == 0 || c.rules == 0 {
            return Err("the manifest does not name a version of every part".into());
        }
        let mut seen = HashSet::new();
        let (changes, unread_changes) = document
            .changes
            .keep(|change| change.is_usable() && seen.insert(change.id.clone()));
        if changes.len() > MAX_CHANGES {
            return Err("the manifest lists too many changes".into());
        }
        if unread_changes > 0 {
            wlog!(
                Level::Warn,
                "{unread_changes} changes in the manifest cannot be read by this version"
            );
        }
        Ok(Self {
            schema_version: 1,
            manifest_version: document.manifest_version,
            generated_at: document.generated_at,
            components: c,
            changes,
            unread_changes,
        })
    }

    /// How many entries are major, minor and info.
    pub fn counts(&self) -> (u32, u32, u32) {
        let count = |s: Severity| {
            u32::try_from(self.changes.iter().filter(|c| c.severity == s).count())
                .unwrap_or(u32::MAX)
        };
        (
            count(Severity::Major),
            count(Severity::Minor),
            count(Severity::Info),
        )
    }
}

impl Feed for Manifest {
    const LABEL: &'static str = "manifest";
    const ASSET: &'static str = "manifest";
    const MAX_BYTES: usize = 2 * 1024 * 1024;
    fn bundled() -> Self {
        Manifest::bundled()
    }
    fn parse_and_validate(bytes: &[u8]) -> Result<Self, String> {
        Manifest::parse_and_validate(bytes)
    }
    fn version(&self) -> u64 {
        self.manifest_version
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        catalog::{BannerSet, Catalog},
        rules::RuleSet,
    };
    use serde_json::{Value, json};

    fn sample(change: impl Fn(&mut Value)) -> Result<Manifest, String> {
        let mut document = json!({
            "schema_version": 1, "manifest_version": 2, "generated_at": "2026-11-01T00:00:00Z",
            "components": {"catalog": 1, "banners": 1, "rules": 1},
            "changes": [{"id": "a", "scope": "items", "game": "hk4e", "ids": ["1"],
                "summary": "s", "severity": "info"}]
        });
        change(&mut document);
        Manifest::parse_and_validate(document.to_string().as_bytes())
    }

    #[test]
    fn the_bundled_manifest_names_the_bundled_feeds() {
        let m = Manifest::bundled();
        assert_eq!(m.components.catalog, Catalog::bundled().catalog_version);
        assert_eq!(m.components.banners, BannerSet::bundled().banners_version);
        assert_eq!(m.components.rules, RuleSet::bundled().rules_version);
        assert_eq!(m.unread_changes, 0);
    }

    #[test]
    fn what_makes_a_release_is_required() {
        assert!(sample(|_| {}).is_ok());
        assert!(sample(|v| v["components"]["rules"] = 0.into()).is_err());
        assert!(sample(|v| v["components"]["rules"] = Value::Null).is_err());
        assert!(sample(|v| v["changes"] = Value::Null).is_err());
        let many = |v: &mut Value| {
            v["changes"] = (0..2001)
                .map(|i| {
                    json!({"id": format!("c{i}"), "scope": "rules", "game": "nap",
                        "ids": [], "summary": "s", "severity": "info"})
                })
                .collect();
        };
        assert!(sample(many).is_err());
        // A later format may name more parts and say more about each change.
        let later = sample(|v| {
            v["expires"] = "2027-01-01".into();
            v["components"]["art"] = 3.into();
            v["changes"][0]["link"] = "x".into();
        });
        assert_eq!(later.unwrap().changes.len(), 1);
    }

    #[test]
    fn a_change_that_cannot_be_read_is_counted_and_the_others_stay() {
        for (field, value) in [
            ("severity", json!("urgent")),
            ("scope", json!("events")),
            ("game", json!("other")),
            ("summary", json!("")),
            ("summary", json!("x".repeat(401))),
            ("note", json!("x".repeat(501))),
            ("ids", json!(vec!["1"; 101])),
            ("id", json!("a")),
        ] {
            let manifest = sample(|v| {
                let mut second = v["changes"][0].clone();
                second["id"] = "b".into();
                second[field] = value.clone();
                v["changes"].as_array_mut().unwrap().push(second);
            })
            .unwrap();
            assert_eq!(
                (manifest.changes.len(), manifest.unread_changes),
                (1, 1),
                "{field} {value}"
            );
        }
        // Accented and Chinese letters take more bytes, not more room.
        assert_eq!(
            sample(|v| v["changes"][0]["summary"] = "抽".repeat(400).into())
                .unwrap()
                .unread_changes,
            0
        );
    }
}
