//! When which banner ran and what it featured.

use super::{
    feed::{Feed, Rows, is_text, read_document},
    store::FeedStore,
};
use crate::logging::Level;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

const MAX_BANNERS: usize = 5_000;

pub type BannerStore = FeedStore<BannerSet>;

/// One banner event window. `start` and `end` are inclusive server-local clock times
/// (`YYYY-MM-DD HH:MM:SS`), the same clock the game uses for the `time` of each wish record, so
/// they can be compared with a pull's time directly.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BannerEntry {
    pub id: String,
    pub game: String,
    /// Banner key, matching `pity::banner_key` ("character", "weapon", "collab", ...).
    pub pool: String,
    pub name: String,
    /// `gacha_id` values the game reports for this banner (Star Rail and Zenless only).
    #[serde(default)]
    pub gacha_ids: Vec<String>,
    pub start: String,
    pub end: String,
    #[serde(default)]
    pub featured_5: Vec<String>,
    #[serde(default)]
    pub featured_4: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct BannerSet {
    pub schema_version: u32,
    pub banners_version: u64,
    pub generated_at: String,
    pub banners: Vec<BannerEntry>,
}

#[derive(Deserialize)]
struct Document {
    banners_version: u64,
    generated_at: String,
    banners: Rows<BannerEntry>,
}

pub(crate) fn is_clock(value: &str) -> bool {
    let b = value.as_bytes();
    if b.len() != 19 {
        return false;
    }
    let shape = b.iter().enumerate().all(|(i, c)| match i {
        4 | 7 => *c == b'-',
        10 => *c == b' ',
        13 | 16 => *c == b':',
        _ => c.is_ascii_digit(),
    });
    if !shape {
        return false;
    }
    let part = |range: std::ops::Range<usize>| value[range].parse::<u32>().ok();
    let (Some(year), Some(month), Some(day)) = (part(0..4), part(5..7), part(8..10)) else {
        return false;
    };
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days_in_month).contains(&day)
        && part(11..13).is_some_and(|h| h < 24)
        && part(14..16).is_some_and(|m| m < 60)
        && part(17..19).is_some_and(|s| s < 60)
}

impl BannerEntry {
    fn is_usable(&self) -> bool {
        let pools: &[&str] = match self.game.as_str() {
            "hk4e" | "nap" => &["character", "weapon"],
            "hkrpg" => &["character", "weapon", "collab", "collab_weapon"],
            _ => &[],
        };
        pools.contains(&self.pool.as_str())
            && is_text(&self.id, 80)
            && is_text(&self.name, 160)
            && is_clock(&self.start)
            && is_clock(&self.end)
            && self.start <= self.end
            && (1..=8).contains(&self.featured_5.len())
            && self.featured_4.len() <= 16
            && self.gacha_ids.len() <= 8
            && self
                .featured_5
                .iter()
                .chain(&self.featured_4)
                .chain(&self.gacha_ids)
                .all(|id| is_text(id, 80))
    }
}

impl BannerSet {
    pub fn bundled() -> Self {
        Self::parse_and_validate(include_bytes!("../../../../catalog/banners.json"))
            .expect("bundled banner list must validate")
    }

    pub fn parse_and_validate(bytes: &[u8]) -> Result<Self, String> {
        let document: Document = read_document::<Self, _>(bytes)?;
        let mut seen = HashSet::new();
        let (banners, left_out) = document
            .banners
            .keep(|banner| banner.is_usable() && seen.insert(banner.id.clone()));
        if banners.is_empty() || banners.len() > MAX_BANNERS {
            return Err("the banner list is empty or too long".into());
        }
        if left_out > 0 {
            wlog!(
                Level::Warn,
                "{left_out} banners of the banner list cannot be used by this version"
            );
        }
        Ok(Self {
            schema_version: 1,
            banners_version: document.banners_version,
            generated_at: document.generated_at,
            banners,
        })
    }
}

impl Feed for BannerSet {
    const LABEL: &'static str = "banner list";
    const ASSET: &'static str = "banners";
    const MAX_BYTES: usize = 2 * 1024 * 1024;
    fn bundled() -> Self {
        BannerSet::bundled()
    }
    fn parse_and_validate(bytes: &[u8]) -> Result<Self, String> {
        BannerSet::parse_and_validate(bytes)
    }
    fn version(&self) -> u64 {
        self.banners_version
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;
    use serde_json::{Value, json};

    fn sample() -> Value {
        json!({"schema_version": 1, "banners_version": 1, "generated_at": "2026-10-25T00:00:00Z", "banners": [
            {"id": "hk4e-character-a", "game": "hk4e", "pool": "character", "name": "Event A",
             "start": "2026-01-01 18:00:00", "end": "2026-01-21 17:59:59", "featured_5": ["10000002"]},
            {"id": "nap-character-b", "game": "nap", "pool": "character", "name": "Channel B",
             "gacha_ids": ["2001"], "start": "2026-01-01 12:00:00", "end": "2026-01-21 11:59:59",
             "featured_5": ["1011"], "featured_4": ["1021"]}]})
    }

    fn parse(document: &Value) -> Result<BannerSet, String> {
        BannerSet::parse_and_validate(document.to_string().as_bytes())
    }

    #[test]
    fn the_bundled_banner_list_is_complete_and_features_catalog_five_stars() {
        let rows: Value =
            serde_json::from_slice(include_bytes!("../../../../catalog/banners.json")).unwrap();
        let banners = BannerSet::bundled();
        let catalog = Catalog::bundled();
        assert_eq!(
            banners.banners.len(),
            rows["banners"].as_array().unwrap().len()
        );
        for banner in &banners.banners {
            for id in &banner.featured_5 {
                assert!(
                    catalog
                        .items
                        .iter()
                        .any(|i| i.game == banner.game && &i.id == id && i.rarity == 5),
                    "{} features unknown 5-star {id}",
                    banner.id
                );
            }
        }
    }

    #[test]
    fn a_banner_that_cannot_be_used_is_left_out_and_the_others_stay() {
        assert_eq!(parse(&sample()).unwrap().banners.len(), 2);
        for (field, value) in [
            ("start", json!("2026-02-01 18:00:00")),
            ("end", json!("2026-01-21 25:00:00")),
            ("featured_5", json!([])),
            ("featured_5", json!(["1", 2])),
            ("pool", json!("bangboo")),
            ("game", json!("other")),
            ("id", json!("")),
            ("name", json!("x".repeat(161))),
            ("gacha_ids", json!([" "])),
        ] {
            let mut document = sample();
            document["banners"][0][field] = value;
            let set = parse(&document).unwrap();
            let left: Vec<_> = set.banners.iter().map(|b| b.id.as_str()).collect();
            assert_eq!(left, ["nap-character-b"], "{field}");
        }
        let mut same_id = sample();
        same_id["banners"][1]["id"] = "hk4e-character-a".into();
        assert_eq!(parse(&same_id).unwrap().banners.len(), 1);
        let mut new_fields = sample();
        new_fields["banners"][0]["version"] = "6.3".into();
        new_fields["source"] = "a later format".into();
        assert_eq!(parse(&new_fields).unwrap().banners.len(), 2);
        let mut nothing = sample();
        nothing["banners"] = json!([{"id": "x"}]);
        assert!(parse(&nothing).is_err());
    }

    #[test]
    fn clock_strings_must_be_real_server_times() {
        assert!(is_clock("2026-10-25 18:00:00"));
        assert!(!is_clock("2026-10-25T18:00:00"));
        assert!(!is_clock("2026-13-25 18:00:00"));
        assert!(!is_clock("2026-10-25 24:00:00"));
        assert!(!is_clock("2026-10-25"));
        // A day the month does not have, and the leap-year rules (2024 and 2000 are leap years, 2026 and 1900 are not).
        for (clock, real) in [
            ("2026-02-31 00:00:00", false),
            ("2026-04-31 12:00:00", false),
            ("2026-02-29 00:00:00", false),
            ("1900-02-29 00:00:00", false),
            ("2026-00-10 00:00:00", false),
            ("2026-01-00 00:00:00", false),
            ("2024-02-29 00:00:00", true),
            ("2000-02-29 00:00:00", true),
            ("2026-02-28 23:59:59", true),
            ("2026-12-31 23:59:59", true),
        ] {
            assert_eq!(is_clock(clock), real, "{clock}");
        }
    }
}
