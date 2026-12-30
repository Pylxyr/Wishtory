//! Which catalog item a record means. Records arrive with a `HoYoverse` item id, with a Paimon.moe key, or with
//! nothing but a name in whatever language the game ran in. Everything the app says about a pull (its picture, a
//! lost 50/50, whether two copies are the same pull) hangs on the item id, so it is worked out once, when a record
//! is saved, and tried again for the unknown ones whenever the catalog changes.

use crate::{
    catalog::{Catalog, CatalogItem},
    models::{Game, Kind, Pull},
    paimon_items,
};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, LazyLock},
};

/// Every Genshin item's names in the other game languages; see `scripts/item-names.mjs`.
const GENSHIN_NAMES: &str = include_str!("identity/genshin_names.tsv");

static TRANSLATED: LazyLock<HashMap<String, Vec<&'static str>>> = LazyLock::new(|| {
    let mut names: HashMap<String, Vec<&'static str>> = HashMap::new();
    for line in GENSHIN_NAMES.lines() {
        let mut cells = line.split('\t');
        let Some(id) = cells.next() else { continue };
        for name in cells {
            let ids = names.entry(fold(name)).or_default();
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    names
});

/// The items whose names in all these languages are known.
static KNOWN_IN_EVERY_LANGUAGE: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    let lines = GENSHIN_NAMES.lines();
    lines.filter_map(|line| line.split('\t').next()).collect()
});

/// The letters and digits of a name in lower case, so `Amos’ Bow`, `Amos' Bow` and `amos_bow` compare equal. Letters
/// of every script count: dropping them would make unrelated Japanese names equal.
pub fn fold(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// [`Kind::as_str`], or the word itself when it is in another language.
fn kind_word(word: &str) -> String {
    Kind::parse(word).map_or_else(|| word.trim().to_owned(), |kind| kind.as_str().to_owned())
}

/// What is stored about an item.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Item {
    /// The catalog id; for an item the catalog does not know, whatever id the record had, or nothing.
    pub item_id: String,
    pub name: String,
    /// [`Kind::as_str`], or the record's own word when it is not one the app knows.
    pub kind: String,
    /// 5, 4 or 3 in every game, and 0 as long as nobody knows it.
    pub rank: u8,
    pub rank_from: RankFrom,
    /// The language `name` is in, as the record had it.
    pub lang: String,
}

/// Who said how rare an item is. The word of an earlier one replaces that of a later one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RankFrom {
    /// The game or the catalog.
    Game = 0,
    /// A file, of an item the catalog does not know.
    File = 1,
    /// Nobody: it was worked out from the counters in a Paimon.moe file.
    Counters = 2,
    /// Nobody yet. The rank is 0.
    Nobody = 3,
}

impl RankFrom {
    pub fn read(stored: u8) -> Self {
        match stored {
            0 => Self::Game,
            1 => Self::File,
            2 => Self::Counters,
            _ => Self::Nobody,
        }
    }
}

/// See [`Names::number_beside_the_name`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Number {
    /// It is one of an item with this name, or there is nothing to compare.
    Fits,
    /// Nobody knows the name, and the item with this number could have it.
    Unproven,
    OfAnother,
}

/// The catalog, indexed for finding the item a record means.
#[derive(Debug)]
pub struct Names {
    catalog: Arc<Catalog>,
    by_id: HashMap<Game, HashMap<String, usize>>,
    by_name: HashMap<Game, HashMap<String, Vec<usize>>>,
}

impl Names {
    pub fn new(catalog: Arc<Catalog>) -> Self {
        let mut by_id: HashMap<Game, HashMap<String, usize>> = HashMap::new();
        let mut by_name: HashMap<Game, HashMap<String, Vec<usize>>> = HashMap::new();
        for (at, item) in catalog.items.iter().enumerate() {
            let Some(game) = Game::parse(&item.game) else {
                continue;
            };
            by_id.entry(game).or_default().insert(item.id.clone(), at);
            let names = by_name.entry(game).or_default();
            for name in std::iter::once(&item.name).chain(&item.aliases) {
                let found = names.entry(fold(name)).or_default();
                if !found.contains(&at) {
                    found.push(at);
                }
            }
        }
        Self {
            catalog,
            by_id,
            by_name,
        }
    }

    pub fn catalog(&self) -> &Arc<Catalog> {
        &self.catalog
    }

    pub fn get(&self, game: Game, item_id: &str) -> Option<&CatalogItem> {
        self.catalog
            .items
            .get(*self.by_id.get(&game)?.get(item_id)?)
    }

    /// Whether every name a source can have for an item is known, so that one nobody knows is the name of another. The
    /// names in other languages come with the app and only for Genshin. An item that a later catalog adds has its
    /// English one alone.
    pub fn has_every_name_of(&self, game: Game, item_id: &str) -> bool {
        game == Game::Hk4e
            && self.get(game, item_id).is_some()
            && KNOWN_IN_EVERY_LANGUAGE.contains(item_id)
    }

    /// Of several items that share a name, the first of the record's kind and then of its rarity. Where a record says
    /// nothing of its kind it is not a Bangboo: those came to the catalog last, and until then the name meant the other.
    fn by_name(&self, game: Game, name: &str, rank: u8, kind: &str) -> Option<&CatalogItem> {
        let wanted = Kind::parse(kind);
        self.all_by_name(game, name).into_iter().min_by_key(|item| {
            let own = Kind::parse(&item.kind);
            let other_kind = match wanted {
                Some(wanted) => own != Some(wanted),
                None => own == Some(Kind::Bangboo),
            };
            (other_kind, item.rarity != rank)
        })
    }

    /// Every item with this name.
    fn all_by_name(&self, game: Game, name: &str) -> Vec<&CatalogItem> {
        let key = fold(name);
        if key.is_empty() {
            return Vec::new();
        }
        if let Some(found) = self.by_name.get(&game).and_then(|names| names.get(&key)) {
            return found
                .iter()
                .filter_map(|at| self.catalog.items.get(*at))
                .collect();
        }
        // Star Rail and Zenless send an item id with every record, so only Genshin needs its names translated.
        let translated = TRANSLATED.get(&key).filter(|_| game == Game::Hk4e);
        let ids = translated.into_iter().flatten();
        ids.filter_map(|id| self.get(game, id)).collect()
    }

    /// What the item number of an old record is worth beside its name. Older versions kept the name, kind and rarity of
    /// the source that came first and only filled in an empty number, and two files that both count their pulls from 1
    /// gave them the number of another pull. Where the two do not fit, the name is right.
    ///
    /// Only Genshin has records without a number, and only of its items every name is known.
    pub fn number_beside_the_name(&self, game: Game, pull: &Pull) -> Number {
        let item_id = stated_id(&pull.item_id);
        if item_id.is_empty() || fold(&pull.name).is_empty() {
            return Number::Fits;
        }
        let named = self.all_by_name(game, &pull.name);
        let numbered = self.find(game, item_id, "", 0, "");
        let is_genshin = game == Game::Hk4e;
        match numbered {
            Some(item) if named.iter().any(|named| named.id == item.id) => Number::Fits,
            // A new character of Star Rail or Zenless can have the name of an old one: the number tells them apart.
            None if !is_genshin => Number::Fits,
            _ if !named.is_empty() => Number::OfAnother,
            _ if !is_genshin => Number::Fits,
            Some(item) => {
                let kind = Kind::parse(&pull.item_type);
                let is_another = pull.rank_type != item.rarity
                    || kind.is_some_and(|kind| Kind::parse(&item.kind) != Some(kind));
                if is_another {
                    Number::OfAnother
                } else {
                    Number::Unproven
                }
            }
            None => Number::Unproven,
        }
    }

    /// The item a record means, or `None` when the catalog does not know it (yet). `kind` is the record's own word
    /// for it, or "".
    pub fn find(
        &self,
        game: Game,
        item_id: &str,
        name: &str,
        rank: u8,
        kind: &str,
    ) -> Option<&CatalogItem> {
        let item_id = stated_id(item_id);
        if let Some(item) = self.get(game, item_id) {
            return Some(item);
        }
        if !item_id.is_empty() {
            if item_id.bytes().all(|b| b.is_ascii_digit()) {
                return None; // an id newer than the catalog; its name must not pick another item
            }
            if game == Game::Hk4e {
                let slug = item_id.to_ascii_lowercase();
                if let Some(item) = self.catalog.item_by_paimon_key(&slug).or_else(|| {
                    let (english, rarity, _) = paimon_items::lookup(&slug)?;
                    self.by_name(game, english, rarity, kind)
                }) {
                    return Some(item);
                }
            }
        }
        self.by_name(game, name, rank, kind)
    }

    /// What to store for the item of a record. A record of the game's own history is right about its rarity; in a
    /// file the catalog knows better.
    pub fn describe(&self, game: Game, pull: &Pull, rank_from: RankFrom) -> Item {
        let stated = Some(pull.rank_type).filter(|rank| (3..=5).contains(rank));
        let found = self.find(
            game,
            &pull.item_id,
            &pull.name,
            pull.rank_type,
            &pull.item_type,
        );
        if let Some(item) = found {
            let of_the_game = stated.filter(|_| rank_from == RankFrom::Game);
            return Item {
                rank: of_the_game.unwrap_or(item.rarity),
                ..known(item)
            };
        }
        Item {
            item_id: stated_id(&pull.item_id).into(),
            name: pull.name.trim().into(),
            kind: kind_word(&pull.item_type),
            rank: stated.unwrap_or(0),
            rank_from: stated.map_or(RankFrom::Nobody, |_| rank_from),
            lang: pull.lang.trim().into(),
        }
    }

    /// What the catalog says now about an item that is stored already; `None` when it has nothing to add. The rank is
    /// the game's own word unless it is from somewhere else.
    pub fn identify(&self, game: Game, item: &Item) -> Option<Item> {
        let found = self.find(game, &item.item_id, &item.name, item.rank, &item.kind)?;
        let mut better = known(found);
        if item.rank_from == RankFrom::Game {
            better.rank = item.rank;
        }
        (better != *item).then_some(better)
    }
}

/// A catalog item as it is stored.
pub fn known(item: &CatalogItem) -> Item {
    Item {
        item_id: item.id.clone(),
        name: item.name.clone(),
        kind: kind_word(&item.kind),
        rank: item.rarity,
        rank_from: RankFrom::Game,
        lang: "en-us".into(),
    }
}

/// The id a record gives its item, without the zeros some tools write for "none".
fn stated_id(item_id: &str) -> &str {
    let item_id = item_id.trim();
    if item_id.bytes().all(|b| b == b'0') {
        ""
    } else {
        item_id
    }
}

fn numeric(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|c| c.is_ascii_digit())
}

/// Use the first ranked item of this account that matches by `same_item`.
/// A numbered item can borrow a rank by name only from an item without a
/// number. A match on the same number is already in the id index.
pub(crate) fn ranks_of<'a>(items: impl Iterator<Item = &'a Item> + Clone) -> Vec<Option<u8>> {
    if items.clone().all(|item| item.rank > 0) {
        return items.map(|item| Some(item.rank)).collect();
    }
    let mut by_id = HashMap::new();
    let mut by_name = HashMap::new();
    for (at, item) in items.clone().enumerate().filter(|(_, item)| item.rank > 0) {
        let found = (at, item.rank);
        if !item.item_id.is_empty() {
            by_id.entry(item.item_id.as_str()).or_insert(found);
        }
        let name = fold(&item.name);
        if !name.is_empty() {
            let (_, unnumbered) = by_name.entry(name).or_insert((found, None));
            if !numeric(&item.item_id) {
                unnumbered.get_or_insert(found);
            }
        }
    }
    items
        .map(|item| {
            if item.rank > 0 || (by_id.is_empty() && by_name.is_empty()) {
                return (item.rank > 0).then_some(item.rank);
            }
            let id = by_id.get(item.item_id.as_str()).copied();
            let name = by_name
                .get(&fold(&item.name))
                .and_then(|(first, unnumbered)| {
                    if numeric(&item.item_id) {
                        *unnumbered
                    } else {
                        Some(*first)
                    }
                });
            id.into_iter().chain(name).min().map(|(_, rank)| rank)
        })
        .collect()
}

/// Resolve one item against a list. For the entire account use `ranks_of`.
pub fn rank_among<'a>(item: &Item, others: impl IntoIterator<Item = &'a Item>) -> Option<u8> {
    if item.rank > 0 {
        return Some(item.rank);
    }
    let mut others = others.into_iter();
    let known = others.find(|other| other.rank > 0 && same_item(other, item));
    known.map(|other| other.rank)
}

/// Whether two stored items are one item. Without an id on both sides the names decide.
pub fn same_item(a: &Item, b: &Item) -> bool {
    if !a.item_id.is_empty() && a.item_id == b.item_id {
        return true;
    }
    let name = fold(&a.name);
    can_be_one_item(a, b) && !name.is_empty() && name == fold(&b.name)
}

/// Whether nothing shows that two stored items are different ones. Only two numbers of the game do: a source can have a
/// name of its own for an item the catalog does not know.
pub fn can_be_one_item(a: &Item, b: &Item) -> bool {
    a.item_id == b.item_id || !numeric(&a.item_id) || !numeric(&b.item_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> Names {
        Names::new(Arc::new(Catalog::bundled()))
    }

    #[test]
    fn missing_rarities_use_the_first_compatible_id_or_name() {
        let item = |id: &str, name: &str, rank| Item {
            item_id: id.into(),
            name: name.into(),
            rank,
            rank_from: RankFrom::File,
            kind: String::new(),
            lang: String::new(),
        };
        let items = [
            item("11", "雪", 5),
            item("key", "雪", 4),
            item("12", "Snow", 3),
            item("12", "雪", 0), // first compatible name precedes the matching id
            item("13", "Snow", 0), // a different number rules out the name
            item("", "雪", 0),
            item("11", "", 0),
            item("", "", 0),
        ];
        assert_eq!(
            ranks_of(items.iter()),
            [
                Some(5),
                Some(4),
                Some(3),
                Some(4),
                None,
                Some(5),
                Some(5),
                None
            ]
        );
    }

    fn id(game: Game, item_id: &str, name: &str, rank: u8) -> Option<String> {
        names()
            .find(game, item_id, name, rank, "")
            .map(|i| i.id.clone())
    }

    #[test]
    fn ids_names_aliases_paimon_keys_and_translations_find_the_same_item() {
        for (item_id, name) in [
            ("10000016", ""),
            ("", "Diluc"),
            ("diluc", ""),
            ("", "ディルック"),
            ("", "迪卢克"),
            ("", "Дилюк"),
        ] {
            assert_eq!(
                id(Game::Hk4e, item_id, name, 5).as_deref(),
                Some("10000016"),
                "{item_id} {name}"
            );
        }
        assert_eq!(id(Game::Hk4e, "", "Amos’ Bow", 5).as_deref(), Some("15502"));
        assert_eq!(
            id(Game::Hk4e, "10999999", "Diluc", 5),
            None,
            "an unknown id is not guessed from its name"
        );
        assert_eq!(id(Game::Hkrpg, "", "ディルック", 5), None);
        assert_eq!(id(Game::Hk4e, "", "", 5), None);
        assert_eq!(id(Game::Hk4e, "", "・", 5), None);
    }

    #[test]
    fn the_two_robins_are_told_apart_by_their_number_and_without_one_by_their_kind() {
        let robin = |item_id: &str, item_type: &str| {
            let pull = Pull {
                id: String::new(),
                game: Game::Nap.as_str().into(),
                uid: String::new(),
                gacha_type: String::new(),
                gacha_id: String::new(),
                item_id: item_id.into(),
                name: "Robin".into(),
                item_type: item_type.into(),
                rank_type: 5,
                time: String::new(),
                lang: String::new(),
                count: 1,
            };
            names().describe(Game::Nap, &pull, RankFrom::File).item_id
        };
        assert_eq!(robin("54016", ""), "54016");
        assert_eq!(robin("1661", ""), "1661");
        assert_eq!(robin("", "Bangboo"), "54016");
        assert_eq!(robin("", "Agents"), "1661");
        // As it was read before the catalog had the Bangboo.
        assert_eq!(robin("", ""), "1661");
    }

    #[test]
    fn a_translation_shared_by_two_items_is_settled_by_the_records_rarity() {
        assert_eq!(id(Game::Hk4e, "", "懸黎千鈞", 4).as_deref(), Some("15435"));
        assert_eq!(id(Game::Hk4e, "", "懸黎千鈞", 5).as_deref(), Some("15505"));
    }

    #[test]
    fn every_item_in_the_table_has_a_name_in_the_languages_that_can_be_told_apart() {
        // The others write some names as English does, and these are not in the table.
        let is_in = |name: &str, letters: std::ops::RangeInclusive<char>| {
            name.chars().any(|c| letters.contains(&c))
        };
        for line in GENSHIN_NAMES.lines() {
            for letters in [
                '\u{400}'..='\u{4ff}',
                '\u{ac00}'..='\u{d7a3}',
                '一'..='\u{9fff}',
            ] {
                assert!(is_in(line, letters.clone()), "{letters:?}: {line}");
            }
        }
    }

    #[test]
    fn every_translated_name_leads_to_its_own_item() {
        let names = names();
        let mut checked = 0;
        for line in GENSHIN_NAMES.lines() {
            let mut cells = line.split('\t');
            let id = cells.next().unwrap();
            let item = names
                .get(Game::Hk4e, id)
                .unwrap_or_else(|| panic!("{id} is not in the catalog"));
            for name in cells {
                let found = names.find(Game::Hk4e, "", name, item.rarity, "").unwrap();
                assert_eq!(found.id, id, "{name}");
                checked += 1;
            }
        }
        assert!(checked > 3000, "only {checked} names");
    }
}
