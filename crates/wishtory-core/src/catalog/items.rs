//! The items of the three games: ids, names, rarities and traits.

use super::{
    feed::{Feed, Rows, is_text, read_document, read_entries},
    store::FeedStore,
};
use crate::logging::Level;
use serde::{Deserialize, Deserializer, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fmt,
    sync::OnceLock,
};

const MAX_ITEMS: usize = 20_000;
const MAX_ALIASES: usize = 32;
const MAX_NAME: usize = 160;

pub type CatalogStore = FeedStore<Catalog>;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CatalogItem {
    pub game: String,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub rarity: u8,
    pub kind: String,
    /// "element", "path" and "specialty" of a character, as lowercase words. A trait or a value this version
    /// does not know is kept as it is, and nothing may rely on knowing every one: games add new ones.
    #[serde(default, deserialize_with = "read_traits")]
    pub traits: BTreeMap<String, String>,
    #[serde(default)]
    pub paimon_key: Option<String>,
}

/// Keeps the traits that are a plain word. A later version may give one another shape, and that must not cost the
/// item its name.
fn read_traits<'de, D: Deserializer<'de>>(from: D) -> Result<BTreeMap<String, String>, D::Error> {
    let is_word = |text: &str| {
        (1..=40).contains(&text.len())
            && text
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
    };
    let mut traits = read_entries::<_, String>(from)?;
    traits.retain(|key, value| is_word(key) && is_word(value));
    Ok(traits.into_iter().take(16).collect())
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Catalog {
    pub schema_version: u32,
    pub catalog_version: u64,
    pub generated_at: String,
    pub items: Vec<CatalogItem>,
    #[serde(skip)]
    lookup: Lookup,
}

#[derive(Deserialize)]
struct Document {
    catalog_version: u64,
    generated_at: String,
    items: Rows<CatalogItem>,
}

/// Hash indexes over `items`, built on first use (a catalog can hold thousands of items and is
/// searched once per imported or exported pull).
#[derive(Debug)]
struct CatalogIndex {
    by_paimon_key: HashMap<String, usize>,
    /// game -> normalized name or alias -> position of the first item that carries it.
    by_name: HashMap<String, HashMap<String, usize>>,
}

#[derive(Default)]
struct Lookup(OnceLock<CatalogIndex>);

impl Clone for Lookup {
    fn clone(&self) -> Self {
        Self::default()
    }
}
/// The index is derived data, so it never makes two otherwise equal catalogs differ.
impl PartialEq for Lookup {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
impl Eq for Lookup {}
impl fmt::Debug for Lookup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Lookup")
    }
}

impl CatalogItem {
    fn is_usable(&self) -> bool {
        let kinds: &[&str] = match self.game.as_str() {
            "hk4e" => &["character", "weapon"],
            "hkrpg" => &["character", "light_cone"],
            "nap" => &["character", "weapon", "bangboo"],
            _ => &[],
        };
        kinds.contains(&self.kind.as_str())
            && is_text(&self.id, 80)
            && is_text(&self.name, MAX_NAME)
            && (1..=5).contains(&self.rarity)
    }

    /// Drops the extras that cannot be used, so that they do not cost the item its name and rarity.
    fn tidy(&mut self) {
        self.aliases.retain(|alias| is_text(alias, MAX_NAME));
        self.aliases.truncate(MAX_ALIASES);
        self.paimon_key = self
            .paimon_key
            .take()
            .filter(|key| self.game == "hk4e" && is_text(key, 100));
    }
}

impl Catalog {
    pub fn bundled() -> Self {
        Self::parse_and_validate(include_bytes!("../../../../catalog/catalog.json"))
            .expect("bundled game catalog must validate")
    }

    pub fn parse_and_validate(bytes: &[u8]) -> Result<Self, String> {
        let document: Document = read_document::<Self, _>(bytes)?;
        let mut seen = HashSet::new();
        let (mut items, left_out) = document
            .items
            .keep(|item| item.is_usable() && seen.insert((item.game.clone(), item.id.clone())));
        if items.is_empty() || items.len() > MAX_ITEMS {
            return Err("the item list is empty or too long".into());
        }
        items.iter_mut().for_each(CatalogItem::tidy);
        if left_out > 0 {
            wlog!(
                Level::Warn,
                "{left_out} items of the item list cannot be used by this version"
            );
        }
        Ok(Self {
            schema_version: 1,
            catalog_version: document.catalog_version,
            generated_at: document.generated_at,
            items,
            lookup: Lookup::default(),
        })
    }

    fn index(&self) -> &CatalogIndex {
        self.lookup.0.get_or_init(|| {
            let mut by_paimon_key = HashMap::new();
            let mut by_name = HashMap::<String, HashMap<String, usize>>::new();
            for (position, item) in self.items.iter().enumerate() {
                if item.game == "hk4e"
                    && let Some(key) = &item.paimon_key
                {
                    by_paimon_key.entry(key.clone()).or_insert(position);
                }
                let names = by_name.entry(item.game.clone()).or_default();
                for name in std::iter::once(&item.name).chain(&item.aliases) {
                    names.entry(normalize_name(name)).or_insert(position);
                }
            }
            CatalogIndex {
                by_paimon_key,
                by_name,
            }
        })
    }

    pub fn item_by_paimon_key(&self, key: &str) -> Option<&CatalogItem> {
        self.items.get(*self.index().by_paimon_key.get(key)?)
    }

    pub fn item_by_english_name(&self, game: &str, name: &str) -> Option<&CatalogItem> {
        let position = *self.index().by_name.get(game)?.get(&normalize_name(name))?;
        self.items.get(position)
    }
}

impl Feed for Catalog {
    const LABEL: &'static str = "item list";
    const ASSET: &'static str = "catalog";
    const MAX_BYTES: usize = 8 * 1024 * 1024;
    fn bundled() -> Self {
        Catalog::bundled()
    }
    fn parse_and_validate(bytes: &[u8]) -> Result<Self, String> {
        Catalog::parse_and_validate(bytes)
    }
    fn version(&self) -> u64 {
        self.catalog_version
    }
}

fn normalize_name(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == ' ' || *c == '-')
        .flat_map(char::to_lowercase)
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn sample() -> Value {
        json!({"schema_version": 1, "catalog_version": 1, "generated_at": "2026-10-24T00:00:00Z", "items": [
            {"game": "hk4e", "id": "10000002", "name": "Kamisato Ayaka", "aliases": ["Ayaka"], "rarity": 5,
             "kind": "character", "traits": {"element": "cryo"}, "paimon_key": "kamisato_ayaka"},
            {"game": "hkrpg", "id": "1001", "name": "March 7th", "aliases": [], "rarity": 4,
             "kind": "character", "traits": {"element": "ice", "path": "preservation"}},
            {"game": "nap", "id": "1011", "name": "Anby", "aliases": [], "rarity": 4,
             "kind": "character", "traits": {"element": "electric", "specialty": "stun"}}]})
    }

    fn parse(document: &Value) -> Result<Catalog, String> {
        Catalog::parse_and_validate(document.to_string().as_bytes())
    }

    /// The sample with one change made to its first item.
    fn with_first(change: impl Fn(&mut Value)) -> Catalog {
        let mut document = sample();
        change(&mut document["items"][0]);
        parse(&document).unwrap()
    }

    #[test]
    fn reads_the_items_of_every_game() {
        let catalog = parse(&sample()).unwrap();
        assert_eq!((catalog.catalog_version, catalog.items.len()), (1, 3));
        assert_eq!(catalog.items[1].traits["path"], "preservation");
    }

    #[test]
    fn a_new_element_path_or_field_does_not_cost_the_catalog() {
        // What the next version of a game may bring, and the next version of this format.
        let mut document = sample();
        document["made_by"] = json!({"tool": 3});
        let items = document["items"].as_array_mut().unwrap();
        items[0]["traits"]["element"] = "aether".into();
        items[0]["traits"]["region"] = "snezhnaya".into();
        items[1]["traits"]["path"] = "finality".into();
        items[2]["traits"]["skills"] = json!(["a", "b"]);
        items[2]["released"] = "2026-12-01".into();
        let catalog = parse(&document).unwrap();
        assert_eq!(catalog.items.len(), 3);
        assert_eq!(catalog.items[0].traits["element"], "aether");
        assert_eq!(catalog.items[1].traits["path"], "finality");
        assert_eq!(
            catalog.items[2].traits.keys().collect::<Vec<_>>(),
            ["element", "specialty"]
        );
        // Without traits a character still has its name and its rarity.
        let catalog = with_first(|item| item["traits"] = json!({}));
        assert_eq!(catalog.items[0].name, "Kamisato Ayaka");
    }

    #[test]
    fn a_trait_is_a_short_plain_word_or_nothing() {
        for bad in ["", "Cryo", "a b", "<b>", "\u{202e}", &"x".repeat(41)] {
            let catalog = with_first(|item| item["traits"]["element"] = bad.into());
            assert!(catalog.items[0].traits.is_empty(), "{bad}");
        }
    }

    #[test]
    fn a_row_that_cannot_be_used_is_left_out_and_the_others_stay() {
        type Change = fn(&mut Value);
        let bad: [(&str, Change); 10] = [
            ("another game", |i| i["game"] = "bh3".into()),
            ("another kind", |i| i["kind"] = "light_cone".into()),
            ("an unknown kind", |i| i["kind"] = "vehicle".into()),
            ("a rarity out of range", |i| i["rarity"] = 9.into()),
            ("a rarity that is no number", |i| i["rarity"] = "5".into()),
            ("no name", |i| i["name"] = " ".into()),
            ("a name that is too long", |i| {
                i["name"] = "x".repeat(161).into();
            }),
            ("a line break in the name", |i| i["name"] = "a\nb".into()),
            ("no id", |i| {
                i.as_object_mut().unwrap().remove("id");
            }),
            ("not an item at all", |i| *i = json!([1, 2])),
        ];
        for (what, change) in bad {
            let catalog = with_first(change);
            let left: Vec<_> = catalog.items.iter().map(|i| i.id.as_str()).collect();
            assert_eq!(left, ["1001", "1011"], "{what}");
        }
        // The first of two rows with one id counts.
        let catalog = with_first(|item| {
            item["game"] = "hkrpg".into();
            item["id"] = "1001".into();
        });
        assert_eq!(catalog.items.len(), 2);
        assert_eq!(catalog.items[0].name, "Kamisato Ayaka");
        // Extras that cannot be used are dropped on their own.
        let catalog = with_first(|item| {
            item["aliases"] = json!(["Ayaka", " ", "x".repeat(161)]);
            item["paimon_key"] = " ".into();
        });
        assert_eq!(catalog.items[0].aliases, ["Ayaka"]);
        assert_eq!(catalog.items[0].paimon_key, None);
    }

    #[test]
    fn a_catalog_without_a_single_usable_item_is_refused() {
        for items in [json!([]), json!([{"id": "1"}]), json!("none"), Value::Null] {
            let mut document = sample();
            document["items"] = items;
            assert!(parse(&document).is_err());
        }
    }

    #[test]
    fn the_bundled_catalog_is_complete() {
        // Nothing published by this project may lean on rows being skipped.
        let rows: Value =
            serde_json::from_slice(include_bytes!("../../../../catalog/catalog.json")).unwrap();
        let catalog = Catalog::bundled();
        assert_eq!(catalog.items.len(), rows["items"].as_array().unwrap().len());
        for item in catalog.items.iter().filter(|i| i.kind == "character") {
            let wanted: &[&str] = match item.game.as_str() {
                "hk4e" => &["element"],
                "hkrpg" => &["element", "path"],
                _ => &["element", "specialty"],
            };
            for name in wanted {
                assert!(item.traits.contains_key(*name), "{} {name}", item.id);
            }
        }
    }

    #[test]
    fn lookups_use_the_first_matching_item_like_the_old_linear_scan() {
        let catalog = parse(&sample()).unwrap();
        let by_name = |game: &str, name: &str| {
            catalog
                .item_by_english_name(game, name)
                .map(|i| i.id.as_str())
        };
        assert_eq!(
            catalog
                .item_by_paimon_key("kamisato_ayaka")
                .map(|i| i.id.as_str()),
            Some("10000002")
        );
        assert!(catalog.item_by_paimon_key("nobody").is_none());
        for name in ["Kamisato Ayaka", "ayaka", "  KAMISATO   ayaka "] {
            assert_eq!(by_name("hk4e", name), Some("10000002"), "{name}");
        }
        assert!(by_name("hkrpg", "Ayaka").is_none());
        assert_eq!(by_name("hkrpg", "march 7th"), Some("1001"));
        // The derived index never affects equality or cloning.
        let copy = catalog.clone();
        assert_eq!(copy, catalog);
        assert!(copy.item_by_english_name("nap", "Anby").is_some());
    }
}
