//! The games, their pools and the plain records everything else passes around.

use serde::{Deserialize, Serialize};

/// The interface knows a game as `genshin`, `star_rail` or `zenless`; files, the database and `HoYoverse` use the
/// code names [`Game::as_str`] returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "GameId"))]
pub enum Game {
    #[serde(rename = "genshin")]
    Hk4e,
    #[serde(rename = "star_rail")]
    Hkrpg,
    #[serde(rename = "zenless")]
    Nap,
}

/// A pity counter. Every wish type of a game belongs to exactly one pool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "PoolKey"))]
pub enum Pool {
    Character,
    Weapon,
    Standard,
    Chronicled,
    Beginner,
    Collab,
    CollabWeapon,
    Bangboo,
    Rescreening,
    Reverberation,
}

/// Everything the app calls a pool and the wish types that belong to it.
#[derive(Debug)]
pub struct PoolSpec {
    pub pool: Pool,
    /// The `gacha_type` numbers of the pool. The first is the one the history server is asked for.
    pub wish_types: &'static [&'static str],
    /// Full name: status lines and the History filter.
    pub name: &'static str,
    pub filter: &'static str,
    /// The name where there is little room, such as a table column.
    pub short: &'static str,
}

const fn spec(
    pool: Pool,
    wish_types: &'static [&'static str],
    name: &'static str,
    filter: &'static str,
    short: &'static str,
) -> PoolSpec {
    PoolSpec {
        pool,
        wish_types,
        name,
        filter,
        short,
    }
}

// The one table of pools, in display order. A new kind of wish is one line here plus its rule in
// `catalog/rules.json`.
const GENSHIN: [PoolSpec; 5] = [
    // 301 also returns 400, the second character banner.
    spec(
        Pool::Character,
        &["301", "400"],
        "Character Event Wish",
        "Character Event",
        "Character",
    ),
    spec(
        Pool::Weapon,
        &["302"],
        "Weapon Event Wish",
        "Weapon Event",
        "Weapon",
    ),
    spec(
        Pool::Standard,
        &["200"],
        "Standard Wish",
        "Standard",
        "Standard",
    ),
    spec(
        Pool::Chronicled,
        &["500"],
        "Chronicled Wish",
        "Chronicled",
        "Chronicled",
    ),
    spec(
        Pool::Beginner,
        &["100"],
        "Beginners' Wish",
        "Beginners'",
        "Beginners'",
    ),
];
const STAR_RAIL: [PoolSpec; 6] = [
    spec(
        Pool::Character,
        &["11"],
        "Character Event Warp",
        "Character Warp",
        "Character",
    ),
    spec(
        Pool::Weapon,
        &["12"],
        "Light Cone Event Warp",
        "Light Cone Warp",
        "Light Cone",
    ),
    spec(
        Pool::Standard,
        &["1"],
        "Stellar Warp",
        "Stellar Warp",
        "Stellar",
    ),
    // Collaboration warps (since Star Rail 3.4) keep their own pity, separate from the event warps.
    spec(
        Pool::Collab,
        &["21"],
        "Character Collaboration Warp",
        "Collaboration Warp",
        "Collab Character",
    ),
    spec(
        Pool::CollabWeapon,
        &["22"],
        "Light Cone Collaboration Warp",
        "Collaboration Light Cone Warp",
        "Collab Light Cone",
    ),
    spec(
        Pool::Beginner,
        &["2"],
        "Departure Warp",
        "Departure Warp",
        "Departure",
    ),
];
const ZENLESS: [PoolSpec; 6] = [
    spec(
        Pool::Character,
        &["2"],
        "Exclusive Channel",
        "Exclusive Channel",
        "Exclusive",
    ),
    spec(
        Pool::Weapon,
        &["3"],
        "W-Engine Channel",
        "W-Engine Channel",
        "W-Engine",
    ),
    spec(
        Pool::Standard,
        &["1"],
        "Standard Channel",
        "Standard Channel",
        "Standard",
    ),
    spec(
        Pool::Bangboo,
        &["5"],
        "Bangboo Channel",
        "Bangboo Channel",
        "Bangboo",
    ),
    // The selectable rerun channels (since Zenless 2.5) count their own searches, cumulative over every period but
    // independent of the Exclusive and W-Engine channels (official notice). The history server reports their records
    // as 2 and 3, so Wishtory stores the channel it asked for instead.
    spec(
        Pool::Rescreening,
        &["102"],
        "Exclusive Rescreening",
        "Exclusive Rescreening",
        "Rescreening",
    ),
    spec(
        Pool::Reverberation,
        &["103"],
        "W-Engine Reverberation",
        "W-Engine Reverberation",
        "Reverberation",
    ),
];

impl Game {
    pub const ALL: [Game; 3] = [Game::Hk4e, Game::Hkrpg, Game::Nap];

    pub fn as_str(self) -> &'static str {
        match self {
            Game::Hk4e => "hk4e",
            Game::Hkrpg => "hkrpg",
            Game::Nap => "nap",
        }
    }

    pub fn parse(code: &str) -> Option<Game> {
        Game::ALL.into_iter().find(|g| g.as_str() == code)
    }

    pub fn display(self) -> &'static str {
        match self {
            Game::Hk4e => "Genshin Impact",
            Game::Hkrpg => "Honkai: Star Rail",
            Game::Nap => "Zenless Zone Zero",
        }
    }

    /// The pools of this game, in display order.
    pub fn pools(self) -> &'static [PoolSpec] {
        match self {
            Game::Hk4e => &GENSHIN,
            Game::Hkrpg => &STAR_RAIL,
            Game::Nap => &ZENLESS,
        }
    }

    /// The pool a `gacha_type` belongs to; `None` for one this version does not know.
    pub fn pool_of(self, wish_type: &str) -> Option<&'static PoolSpec> {
        self.pools()
            .iter()
            .find(|p| p.wish_types.contains(&wish_type))
    }

    /// The pity counter a `gacha_type` belongs to.
    pub fn pool(self, wish_type: &str) -> Option<Pool> {
        self.pool_of(wish_type).map(|p| p.pool)
    }

    /// The clock of the server an account plays on, in hours from UTC, as its UID tells it. Everything before the
    /// last eight digits names the region: 6 and 7 are America and Europe in Genshin and Star Rail, 10 and 15 in
    /// Zenless (13 is Asia, 17 is Taiwan, Hong Kong and Macao; Chinese UIDs have eight digits). All others keep UTC+8.
    pub fn server_zone(self, uid: &str) -> i32 {
        let region = uid.len().checked_sub(8).and_then(|end| uid.get(..end));
        match (self, region) {
            (Game::Hk4e | Game::Hkrpg, Some("6")) | (Game::Nap, Some("10")) => -5,
            (Game::Hk4e | Game::Hkrpg, Some("7")) | (Game::Nap, Some("15")) => 1,
            _ => 8,
        }
    }

    /// How many pulls the Beginners' Wish or the Departure Warp has in all. It is gone after them.
    pub fn pulls_for_beginners(self) -> Option<usize> {
        match self {
            Game::Hk4e => Some(20),
            Game::Hkrpg => Some(50),
            Game::Nap => None,
        }
    }

    pub fn spec(self, pool: Pool) -> Option<&'static PoolSpec> {
        self.pools().iter().find(|p| p.pool == pool)
    }
}

impl Pool {
    /// The name used in `catalog/rules.json` and `catalog/banners.json`.
    pub fn as_str(self) -> &'static str {
        match self {
            Pool::Character => "character",
            Pool::Weapon => "weapon",
            Pool::Standard => "standard",
            Pool::Chronicled => "chronicled",
            Pool::Beginner => "beginner",
            Pool::Collab => "collab",
            Pool::CollabWeapon => "collab_weapon",
            Pool::Bangboo => "bangboo",
            Pool::Rescreening => "rescreening",
            Pool::Reverberation => "reverberation",
        }
    }

    pub fn parse(key: &str) -> Option<Pool> {
        [
            Pool::Character,
            Pool::Weapon,
            Pool::Standard,
            Pool::Chronicled,
            Pool::Beginner,
            Pool::Collab,
            Pool::CollabWeapon,
            Pool::Bangboo,
            Pool::Rescreening,
            Pool::Reverberation,
        ]
        .into_iter()
        .find(|p| p.as_str() == key)
    }

    /// Pools that are not open to everyone all the time. An empty one is shown only while the banner list says that it
    /// runs. The beginners' pools are never in that list: they are open to new players only, and nothing here can tell
    /// who is one.
    pub fn comes_and_goes(self) -> bool {
        matches!(
            self,
            Pool::Beginner
                | Pool::Collab
                | Pool::CollabWeapon
                | Pool::Rescreening
                | Pool::Reverberation
        )
    }

    /// Before this moment of the server's clock nobody could pull on it, so nothing is missing there. Only for pools whose
    /// first day is known. The first banner in the list is not that day: for some pools the list begins years later.
    ///
    /// The two collaboration warps of Star Rail opened on 11 July 2025. That day is inferred, so the one before is named.
    pub fn first_day(self) -> Option<&'static str> {
        matches!(self, Pool::Collab | Pool::CollabWeapon).then_some("2025-07-10 00:00:00")
    }

    /// The rerun channel that Zenless reports under the number of this one.
    pub fn rerun(self) -> Option<Pool> {
        match self {
            Pool::Character => Some(Pool::Rescreening),
            Pool::Weapon => Some(Pool::Reverberation),
            _ => None,
        }
    }

    /// Pools whose featured 5★ is a Light Cone, W-Engine or weapon.
    pub fn gives_weapons(self) -> bool {
        matches!(
            self,
            Pool::Weapon | Pool::CollabWeapon | Pool::Reverberation
        )
    }
}

/// A Light Cone or W-Engine is a "weapon".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "ItemKind"))]
pub enum Kind {
    Character,
    Weapon,
    Bangboo,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Character => "character",
            Kind::Weapon => "weapon",
            Kind::Bangboo => "bangboo",
        }
    }

    /// Reads the catalog's word, the stored one, or the English `item_type` of any of the games.
    pub fn parse(text: &str) -> Option<Kind> {
        match text.trim().to_lowercase().as_str() {
            "character" | "agent" | "agents" => Some(Kind::Character),
            "weapon" | "light cone" | "light_cone" | "w-engine" | "w-engines" => Some(Kind::Weapon),
            "bangboo" | "bangboos" => Some(Kind::Bangboo),
            _ => None,
        }
    }

    /// What the game itself calls this kind of item in English, as written to exported files.
    pub fn game_word(self, game: Game) -> &'static str {
        match (self, game) {
            (Kind::Character, Game::Nap) => "Agents",
            (Kind::Character, _) => "Character",
            (Kind::Weapon, Game::Hk4e) => "Weapon",
            (Kind::Weapon, Game::Hkrpg) => "Light Cone",
            (Kind::Weapon, Game::Nap) => "W-Engines",
            (Kind::Bangboo, _) => "Bangboo",
        }
    }
}

/// One pull as it is exchanged with the history server, files and the database. `rank_type` is 5, 4 or 3 in every
/// game here: Zenless files and its server call the same ranks 4, 3 and 2, which is translated where they are read
/// and written.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pull {
    pub id: String,
    pub game: String,
    pub uid: String,
    pub gacha_type: String,
    pub gacha_id: String,
    pub item_id: String,
    pub name: String,
    pub item_type: String,
    pub rank_type: u8,
    pub time: String,
    pub lang: String,
    pub count: u32,
}

/// Whether a wish type is one of the two ordinary Zenless channels whose number the files use for a rerun channel too.
pub fn has_a_rerun_channel(game: Game, gacha_type: &str) -> bool {
    game.pool(gacha_type).and_then(Pool::rerun).is_some() && game == Game::Nap
}

/// Zenless' selectable rerun channels (Exclusive Rescreening 102, W-Engine Reverberation 103).
/// Their records are stored under these numbers even though the history API reports them as the
/// ordinary Exclusive / W-Engine channel (2 / 3).
pub fn is_rerun_gacha_type(game: &str, gacha_type: &str) -> bool {
    game == "nap" && matches!(gacha_type, "102" | "103")
}

/// The wish type a record has in files of other tools: UIGF lists only 1, 2, 3 and 5 for Zenless, so Rescreening
/// (102) is "2" and Reverberation (103) is "3"; Genshin's second character banner (400) is the first one's 301.
/// Two copies of one pull always agree on this value, whatever tool they came from.
pub fn shared_wish_type<'a>(game: &str, gacha_type: &'a str) -> &'a str {
    match (game, gacha_type) {
        ("nap", "102") => "2",
        ("nap", "103") => "3",
        ("hk4e", "400") => "301",
        _ => gacha_type,
    }
}

/// Whether a text can be the UID of an account: 8 to 10 digits in all three games.
pub fn is_uid(text: &str) -> bool {
    (8..=10).contains(&text.len())
        && text.bytes().all(|b| b.is_ascii_digit())
        && !text.starts_with('0')
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Account {
    pub game: Game,
    pub uid: String,
    pub nickname: String,
    /// The server's clock, in hours from UTC.
    pub timezone: i32,
    pub pull_count: i64,
}

/// A Wine or Proton prefix that Wishtory found (Linux), and which games have written a log in it.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DetectedPrefix {
    pub path: String,
    pub games: Vec<Game>,
}

/// What the Settings page shows about where games are searched for. `supported` is false on
/// Windows, where the game's log is always in the user's profile and nothing needs configuring.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct GameLocations {
    pub supported: bool,
    pub locations: Vec<String>,
    pub detected: Vec<DetectedPrefix>,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct GameInstall {
    pub game: Game,
    pub found: bool,
    pub log_path: Option<String>,
    pub data_dir: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_pool_and_wish_type_is_named_once_per_game() {
        for game in Game::ALL {
            assert_eq!(Game::parse(game.as_str()), Some(game));
            let mut pools = HashSet::new();
            let mut types = HashSet::new();
            for spec in game.pools() {
                assert!(pools.insert(spec.pool), "{game:?} {:?}", spec.pool);
                assert_eq!(Pool::parse(spec.pool.as_str()), Some(spec.pool));
                // The part of a status line before its colon names the wish.
                assert!(!spec.name.contains(':') && !spec.short.is_empty());
                for wish_type in spec.wish_types {
                    assert!(types.insert(*wish_type), "{game:?} {wish_type}");
                    assert_eq!(game.pool(wish_type), Some(spec.pool));
                }
            }
        }
        assert_eq!(Game::Hk4e.pool("999"), None);
    }
}
