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

/// Paimon.moe key -> position of the first item with it, built on first use: a file is looked up pull by pull.
#[derive(Default)]
struct Lookup(OnceLock<HashMap<String, usize>>);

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

    fn by_paimon_key(&self) -> &HashMap<String, usize> {
        self.lookup.0.get_or_init(|| {
            let mut positions = HashMap::new();
            for (position, item) in self.items.iter().enumerate() {
                if item.game == "hk4e"
                    && let Some(key) = &item.paimon_key
                {
                    positions.entry(key.clone()).or_insert(position);
                }
            }
            positions
        })
    }

    pub fn item_by_paimon_key(&self, key: &str) -> Option<&CatalogItem> {
        self.items.get(*self.by_paimon_key().get(key)?)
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
    fn an_item_is_found_by_its_paimon_key() {
        let catalog = parse(&sample()).unwrap();
        let found =
            |catalog: &Catalog, key: &str| Some(catalog.item_by_paimon_key(key)?.id.clone());
        assert_eq!(
            found(&catalog, "kamisato_ayaka").as_deref(),
            Some("10000002")
        );
        assert_eq!(found(&catalog, "nobody"), None);
        // What was built for looking up never affects equality or cloning.
        let copy = catalog.clone();
        assert_eq!(copy, catalog);
        assert_eq!(found(&copy, "kamisato_ayaka").as_deref(), Some("10000002"));
    }
}
