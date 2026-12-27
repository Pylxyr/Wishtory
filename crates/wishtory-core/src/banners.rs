//! Which banner a pull was made on, and whether its 5★ was the featured one.
//!
//! Banner times are written on the clock of the server a person plays on, like the times of their pulls, with two
//! exceptions. A Star Rail version opens everywhere at the same instant, and the list gives that instant in UTC+8. On
//! an American server it is still the evening before, so those times are moved to the account's own clock first, and
//! what the version replaces ends there with it. And the banners a game started with are listed from the evening of its
//! first day, but were open as soon as it was.

use crate::{
    catalog::{BannerEntry, BannerSet},
    clock,
    identity::{Item, fold},
    models::{Game, Pool, Pull},
    pull_id::Owner,
    rules::{self, FeaturedWindow, GameRules},
};
use std::collections::{HashMap, HashSet};

/// An end from this year on says that nobody has named one. The list has to give one all the same, because versions up to
/// 0.8.1 refuse a list without.
const NO_END: &str = "2099";

const DAY: i64 = 86_400;
const HOUR: i64 = 3_600;

/// A stretch of time on an account's server clock, both ends included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    start: i64,
    /// `None` when nobody has named one.
    end: Option<i64>,
}

impl Window {
    pub fn holds(self, at: i64) -> bool {
        self.start <= at && self.end.is_none_or(|end| at <= end)
    }
}

/// How far a moment given in UTC+8 has to be moved to stand on the account's clock.
fn from_utc8(zone: i32) -> i64 {
    (i64::from(zone) - 8) * HOUR
}

/// The day a game opened, in UTC+8.
fn first_day(game: &str) -> Option<&'static str> {
    match Game::parse(game)? {
        Game::Hk4e => Some("2020-09-28"),
        Game::Hkrpg => Some("2023-04-26"),
        Game::Nap => Some("2024-07-04"),
    }
}

/// Whether a banner opens with a version of Star Rail, which every server gets at the same moment.
fn opens_with_a_version(entry: &BannerEntry) -> bool {
    entry.game == "hkrpg" && entry.start.ends_with("11:00:00")
}

/// When the banners of a game are open, on the server's clock.
pub fn windows_of(banners: &[BannerEntry], game: Game, zone: i32) -> Vec<(&BannerEntry, Window)> {
    let of_game = banners.iter().filter(|b| b.game == game.as_str());
    let mut windows: Vec<_> = of_game
        .filter_map(|entry| Some((entry, window_of(entry, zone)?)))
        .collect();
    let versions: Vec<_> = windows
        .iter()
        .filter(|(entry, _)| opens_with_a_version(entry))
        .map(|(entry, window)| (entry.start.as_str(), window.start))
        .collect();
    for (entry, window) in &mut windows {
        // What ends before a version in the list does so on every server. In America the hour the list gives can be
        // later than that.
        let next = versions
            .iter()
            .filter(|(listed, _)| entry.end.as_str() < *listed);
        for (_, opens) in next {
            window.end = window.end.map(|end| end.min(opens - 1));
        }
    }
    windows
}

/// When a banner is open by its own times, on the server's clock.
fn window_of(entry: &BannerEntry, zone: i32) -> Option<Window> {
    let (start, end) = (clock::parse(&entry.start)?, clock::parse(&entry.end)?);
    let opened_with_the_game =
        first_day(&entry.game).filter(|day| entry.start.get(..10) == Some(*day));
    Some(Window {
        start: if let Some(day) = opened_with_the_game {
            // Nobody pulled earlier that day, so its first minute is early enough.
            clock::parse(&format!("{day} 00:00:00"))? + from_utc8(zone)
        } else if opens_with_a_version(entry) {
            start + from_utc8(zone)
        } else {
            start
        },
        end: if entry.end.as_str() >= NO_END {
            None
        } else if entry.game == "hkrpg" && entry.end.ends_with("10:59:59") {
            Some(end + from_utc8(zone))
        } else {
            Some(end)
        },
    })
}

/// The first and the last second in UTC in which a banner is open, for a page to show. `window` is on the clock of `zone`.
///
/// The list lets the first phase of a Genshin or Zenless version begin at 15:00 of the day before, where the last phase
/// ends. Pulls are looked up with that, so that none is between two windows. But the version opens at 11:00 in UTC+8.
pub fn open_in_utc(entry: &BannerEntry, window: Window, zone: i32) -> (i64, Option<i64>) {
    let utc = |at: i64| at - i64::from(zone) * HOUR;
    let opens_later = entry.game != "hkrpg" && entry.start.ends_with("15:00:00");
    let until_the_version = if opens_later {
        20 * HOUR + from_utc8(zone)
    } else {
        0
    };
    let start = window.start + until_the_version;
    (utc(start), window.end.map(utc))
}

/// The beginning of the day of a version, or the moment it really opened on this server if that was earlier: 11:00 in
/// UTC+8 is the evening before in America.
fn start_of(day: &str, zone: i32) -> Option<i64> {
    let start = clock::parse(&format!("{day} 00:00:00"))?;
    Some(start.min(start + 11 * HOUR + from_utc8(zone)))
}

/// The whole days of a featured window. It begins and ends with a version.
fn days_of(window: &FeaturedWindow, zone: i32) -> Option<Window> {
    Some(Window {
        start: start_of(&window.from, zone)?,
        end: Some(start_of(&window.to, zone)? + DAY - 1),
    })
}

/// Rerun channels sit in the banner list beside the live banners as ordinary `character` / `weapon` entries, because
/// the list's shape is fixed for the apps already installed. Their ids end in `-rescreening` / `-reverberation`.
pub fn pool_of(entry: &BannerEntry) -> Option<Pool> {
    match (
        entry.pool.as_str(),
        entry.id.ends_with("-rescreening"),
        entry.id.ends_with("-reverberation"),
    ) {
        ("character", true, _) => Some(Pool::Rescreening),
        ("weapon", _, true) => Some(Pool::Reverberation),
        (_, false, false) => Pool::parse(&entry.pool),
        _ => None,
    }
}

/// The banners of one pool, by start, with the latest end seen so far, so the ones that hold a time are found without
/// looking at the rest of the list.
#[derive(Default)]
struct PoolRows<'a> {
    rows: Vec<(Window, &'a BannerEntry)>,
    latest_end: Vec<i64>,
    /// First entry (in list order) that lists the `gacha_id`.
    by_gacha_id: HashMap<&'a str, &'a BannerEntry>,
    /// Every 5★ that one of them features.
    featured: HashSet<&'a str>,
}

/// The banner list of one game on one server's clock.
pub struct BannerIndex<'a> {
    pools: HashMap<Pool, PoolRows<'a>>,
}

/// What a banner is looked up by.
#[derive(Debug, Clone, Copy)]
pub struct Moment<'a> {
    pub pool: Pool,
    /// Server time; `None` when the record's time cannot be read, which no window then holds.
    pub at: Option<i64>,
    pub gacha_id: &'a str,
    /// The 5★ or other item that was pulled.
    pub item_id: &'a str,
}

impl Moment<'_> {
    /// Zenless records carry `gacha_id` "0" and Genshin records none: neither identifies a banner.
    fn has_gacha_id(&self) -> bool {
        !self.gacha_id.is_empty() && self.gacha_id != "0"
    }
}

impl<'a> BannerIndex<'a> {
    pub fn new(banners: &'a [BannerEntry], game: Game, zone: i32) -> Self {
        let mut pools: HashMap<Pool, PoolRows<'a>> = HashMap::new();
        for (entry, window) in windows_of(banners, game, zone) {
            let Some(pool) = pool_of(entry) else {
                continue;
            };
            let rows = pools.entry(pool).or_default();
            rows.rows.push((window, entry));
            rows.featured
                .extend(entry.featured_5.iter().map(String::as_str));
            for id in &entry.gacha_ids {
                rows.by_gacha_id.entry(id.as_str()).or_insert(entry);
            }
        }
        for rows in pools.values_mut() {
            rows.rows.sort_by_key(|(window, _)| window.start);
            let mut latest = i64::MIN;
            rows.latest_end = rows
                .rows
                .iter()
                .map(|(window, _)| {
                    latest = latest.max(window.end.unwrap_or(i64::MAX));
                    latest
                })
                .collect();
        }
        Self { pools }
    }

    /// When a pool that comes and goes is open. The two collaboration warps open together, and the list may name only
    /// the one with the characters.
    pub fn seasons(&self, pool: Pool) -> Vec<Window> {
        let listed = |pool| {
            let rows = self.pools.get(&pool);
            rows.into_iter().flat_map(|p| &p.rows).map(|(w, _)| *w)
        };
        let partner = (pool == Pool::CollabWeapon).then_some(Pool::Collab);
        listed(pool)
            .chain(partner.into_iter().flat_map(listed))
            .collect()
    }

    /// The banners of a pool that run at a moment, by start.
    pub fn live(&self, pool: Pool, at: Option<i64>) -> Vec<&'a BannerEntry> {
        let (Some(rows), Some(at)) = (self.pools.get(&pool), at) else {
            return Vec::new();
        };
        let started = rows.rows.partition_point(|(window, _)| window.start <= at);
        let mut live = Vec::new();
        for i in (0..started).rev() {
            if rows.latest_end[i] < at {
                break; // nothing at or before this one is still running
            }
            if rows.rows[i].0.holds(at) {
                live.push(rows.rows[i].1);
            }
        }
        live.reverse();
        live
    }

    /// The banner a pull was made on, or `None` when the list cannot say for sure. Star Rail and Zenless report a
    /// `gacha_id`; otherwise the time picks it. Concurrent banners are told apart only by a pull of a featured 5★.
    pub fn place(&self, pull: Moment<'_>) -> Option<&'a BannerEntry> {
        if pull.has_gacha_id()
            && let Some(found) = self.pools.get(&pull.pool)?.by_gacha_id.get(pull.gacha_id)
        {
            return Some(found);
        }
        match self.live(pull.pool, pull.at).as_slice() {
            [] => None,
            [only] => Some(only),
            several => {
                let mut featured = several.iter().filter(|b| features(b, pull.item_id));
                let first = featured.next()?;
                featured.next().is_none().then_some(*first)
            }
        }
    }

    /// The banner of every pull, in order. Every pull that carries a `gacha_id` shared with a placed pull joins that
    /// banner, so 3★ and 4★ pulls of Star Rail's concurrent banners are placed as soon as any 5★ from the same one is
    /// known. A `gacha_id` claimed by two different banners says nothing.
    pub fn place_all<'p>(
        &self,
        pulls: impl Iterator<Item = Option<Moment<'p>>> + Clone,
    ) -> Vec<Option<&'a BannerEntry>> {
        let mut placed: Vec<Option<&'a BannerEntry>> = pulls
            .clone()
            .map(|pull| pull.and_then(|pull| self.place(pull)))
            .collect();
        let mut learned: HashMap<&'p str, Option<&'a BannerEntry>> = HashMap::new();
        for (pull, found) in pulls.clone().zip(&placed) {
            let (Some(pull), Some(found)) = (pull.filter(Moment::has_gacha_id), found) else {
                continue;
            };
            learned
                .entry(pull.gacha_id)
                .and_modify(|known| {
                    if known.is_some_and(|k| k.id != found.id) {
                        *known = None;
                    }
                })
                .or_insert(Some(found));
        }
        for (pull, slot) in pulls.zip(&mut placed) {
            if slot.is_none()
                && let Some(pull) = pull.filter(Moment::has_gacha_id)
                && let Some(Some(banner)) = learned.get(pull.gacha_id)
                && pool_of(banner) == Some(pull.pool)
            {
                *slot = Some(banner);
            }
        }
        placed
    }
}

/// Whether a warp for another 5★ is open at the same time. In Star Rail each featured one has a warp of its own, and the
/// list has those of one phase together. The banners of the other games never feature what another one can give as lost.
fn has_a_warp_beside_it(item_id: &str, live: &[&BannerEntry]) -> bool {
    let warps = live.iter().filter(|banner| banner.game == "hkrpg");
    let mut featured = warps.flat_map(|banner| &banner.featured_5);
    featured.any(|other| other != item_id)
}

fn features(banner: &BannerEntry, item_id: &str) -> bool {
    !item_id.is_empty() && banner.featured_5.iter().any(|id| id == item_id)
}

/// The items a lost 50/50 can give in one kind of pool.
struct LossPool {
    ids: HashSet<String>,
    names: HashSet<String>,
}

impl LossPool {
    fn new(set: &crate::rules::ItemSet) -> Self {
        Self {
            ids: set.ids.iter().map(|id| id.to_ascii_lowercase()).collect(),
            names: set.names.iter().map(|name| fold(name)).collect(),
        }
    }

    fn holds(&self, item_id: &str, name: &str) -> bool {
        self.ids.contains(&item_id.to_ascii_lowercase()) || self.names.contains(&fold(name))
    }
}

/// How many pulls of a list were made while their banner was open, when its times are on the clock of `owner` and the
/// server is on the clock `of_the_server`.
pub fn in_their_time<'p>(
    banners: &BannerSet,
    owner: Owner<'_>,
    of_the_server: i32,
    pulls: impl Iterator<Item = (&'p Pull, &'p Item)> + Clone,
) -> usize {
    let index = BannerIndex::new(&banners.banners, owner.game, of_the_server);
    let judge = Judge::new(rules::BUNDLED.game(owner.game), &index, of_the_server);
    let to_the_server = i64::from(of_the_server - owner.zone) * HOUR;
    let moments = pulls.filter_map(|(pull, item)| {
        let moment = Moment {
            pool: owner.game.pool(&pull.gacha_type)?,
            at: clock::parse(&pull.time).map(|at| at + to_the_server),
            gacha_id: &pull.gacha_id,
            item_id: &item.item_id,
        };
        Some((moment, item.name.as_str()))
    });
    judge.in_their_time(moments)
}

/// Light Cones of characters that a version of Star Rail put into its permanent pool, and the day it opened. Nobody says
/// whether the Light Cones joined as well, so from then on one of them can be lost or won. They are not in `rules.json`,
/// because apps that are installed refuse a file with a field they do not know.
const MAY_HAVE_JOINED: [(&str, [&str; 3]); 2] = [
    ("2025-04-09", ["23001", "23009", "23011"]),
    ("2026-04-22", ["23030", "23018", "23007"]),
];

/// What the data says of a 5★ of a pool with a featured item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Featured,
    /// One that a lost 50/50 gives. The next one is the featured one for certain.
    Lost,
    /// The same as far as anybody knows: the list does not have the banner, or a rerun channel was open beside it.
    LooksLost,
    /// The featured one of its own warp, or a lost one of a warp that was open beside it. After a lost one it can only be
    /// the first.
    Either,
    /// One of the lists is behind.
    Unknown,
}

/// Tells a lost 5★ from a featured one, for one game and server.
pub struct Judge<'a> {
    zone: i32,
    index: &'a BannerIndex<'a>,
    characters: LossPool,
    weapons: LossPool,
    /// When an item of the loss pool was not in it: it was a rate-up item itself, or had not joined yet.
    featured_windows: Vec<(String, String, Window)>,
    /// From when limited Zenless agents and their W-Engines can be a loss too, and the agent of each W-Engine.
    custom_search: Option<(i64, HashMap<&'a str, &'a str>)>,
}

impl<'a> Judge<'a> {
    pub fn new(rules: &'a GameRules, index: &'a BannerIndex<'a>, zone: i32) -> Self {
        // The rules give whole days. Where the banner list knows the same banner, its exact hours count: a loss on the
        // evening after it closed is a loss.
        let listed = |id: &str, window: Window| {
            index
                .pools
                .values()
                .flat_map(|rows| &rows.rows)
                .any(|(exact, entry)| {
                    features(entry, id)
                        && (exact.start - window.start).abs() <= DAY
                        && (exact.end.zip(window.end)).is_some_and(|(a, b)| (a - b).abs() <= DAY)
                })
        };
        let featured_windows = rules
            .featured_windows
            .iter()
            .filter_map(|w| Some((w, days_of(w, zone)?)))
            .filter(|(w, window)| !listed(&w.id, *window))
            .map(|(w, window)| (w.id.clone(), fold(&w.name), window))
            .collect();
        Self {
            zone,
            index,
            characters: LossPool::new(&rules.standard.character),
            weapons: LossPool::new(&rules.standard.weapon),
            featured_windows,
            custom_search: rules.custom_search.as_ref().and_then(|search| {
                let engines = search
                    .engines
                    .iter()
                    .map(|e| (e.engine.as_str(), e.agent.as_str()))
                    .collect();
                Some((clock::parse(&search.from)?, engines))
            }),
        }
    }

    /// What this 5★ of a pool with a featured item was. `banner` is where the pull was placed, and `whose_warp` the 5★ that
    /// shows it by the `gacha_id`; see [`Self::whose_warps`].
    ///
    /// Unknown when the catalog does not know the item, or it is neither on the banner nor among those a lost 5★ gives.
    pub fn verdict(
        &self,
        pull: Moment<'_>,
        name: &str,
        banner: Option<&BannerEntry>,
        whose_warp: Option<&str>,
    ) -> Verdict {
        let live = self.index.live(pull.pool, pull.at);
        let is_featured = |b: &BannerEntry| features(b, pull.item_id);
        let loss_pool = if pull.pool.gives_weapons() {
            &self.weapons
        } else {
            &self.characters
        };
        let is_in_the_pool =
            loss_pool.holds(pull.item_id, name) && !self.was_out_of_the_pool(pull, name);
        if banner.map_or_else(|| live.iter().any(|b| is_featured(b)), is_featured) {
            let can_be_lost = is_in_the_pool || self.may_have_joined(pull);
            return if !can_be_lost || !has_a_warp_beside_it(pull.item_id, &live) {
                Verdict::Featured
            } else if whose_warp.is_some_and(|item| item != pull.item_id) {
                Verdict::Lost
            } else {
                Verdict::Either
            };
        }
        if is_in_the_pool {
            return if banner.is_none() && live.is_empty() {
                Verdict::LooksLost
            } else {
                Verdict::Lost
            };
        }
        if pull.item_id.is_empty() {
            return Verdict::Unknown;
        }
        // Zenless Custom Search lets players keep some limited agents, and their W-Engines, among the results of a lost
        // search. An engine counts as featured while its agent has a live banner. Any other agent whom no banner features
        // shows that a list is behind or the clock is wrong, and that promises nobody the next one.
        if let Some((from, engines)) = &self.custom_search
            && pull.at.is_none_or(|at| at >= *from)
            && let Some(agent) = match pull.pool {
                Pool::Character => Some(pull.item_id),
                Pool::Weapon => engines.get(pull.item_id).copied(),
                _ => None,
            }
        {
            let live = self.index.live(Pool::Character, pull.at);
            return if live.iter().any(|b| features(b, agent)) {
                Verdict::Featured
            } else if !live.is_empty() && engines.values().any(|offered| *offered == agent) {
                Verdict::Lost
            } else {
                Verdict::Unknown
            };
        }
        // No lost 5★ gives this item, so it was the featured one, unless the banner is known and says otherwise.
        if banner.is_none() && live.is_empty() && !self.may_have_joined(pull) {
            Verdict::Featured
        } else {
            Verdict::Unknown
        }
    }

    /// For every `gacha_id` that a limited 5★ was pulled with, this 5★. In Star Rail each of them has a warp of its own.
    pub fn whose_warps<'p>(
        &self,
        pulls: impl Iterator<Item = (Moment<'p>, &'p str)>,
    ) -> HashMap<&'p str, &'p str> {
        let mut shown: HashMap<&str, &str> = HashMap::new();
        for (pull, name) in pulls {
            if pull.has_gacha_id() && self.is_limited(pull, name) {
                shown.entry(pull.gacha_id).or_insert(pull.item_id);
            }
        }
        shown
    }

    /// Whether a lost 5★ may give this Light Cone of Star Rail.
    fn may_have_joined(&self, pull: Moment<'_>) -> bool {
        let cones = MAY_HAVE_JOINED
            .iter()
            .find(|(_, cones)| cones.contains(&pull.item_id));
        cones.is_some_and(|(day, _)| {
            let since = start_of(day, self.zone);
            pull.at.zip(since).is_none_or(|(at, since)| at >= since)
        })
    }

    /// What is left of a verdict when the 5★ can be from the rerun channel beside its own. Only the game tells the two
    /// apart. UIGF has no numbers for the rerun channels, so other tools write their pulls as ordinary ones.
    pub fn without_a_channel(&self, pull: Moment<'_>, verdict: Verdict) -> Verdict {
        let live = pull
            .pool
            .rerun()
            .map(|rerun| self.index.live(rerun, pull.at));
        match live.unwrap_or_default().as_slice() {
            [] => verdict,
            live if live.iter().any(|banner| features(banner, pull.item_id)) => Verdict::Unknown,
            _ if verdict == Verdict::Lost => Verdict::LooksLost,
            _ => verdict,
        }
    }

    /// How many pulls of a list were made while their banner was open. On a wrong clock there are fewer. A limited 5★
    /// shows which banner that is, and in Star Rail and Zenless it does so for every pull with the same `gacha_id`.
    fn in_their_time<'p>(
        &self,
        pulls: impl Iterator<Item = (Moment<'p>, &'p str)> + Clone,
    ) -> usize {
        let shown = self.whose_warps(pulls.clone());
        let is_right = |(pull, name): &(Moment<'p>, &'p str)| {
            let has_its_id = |banner: &BannerEntry| {
                pull.has_gacha_id() && banner.gacha_ids.iter().any(|id| id == pull.gacha_id)
            };
            let item = if self.is_limited(*pull, name) {
                Some(pull.item_id)
            } else {
                shown.get(pull.gacha_id).copied()
            };
            let live = self.index.live(pull.pool, pull.at);
            live.iter()
                .any(|banner| item.is_some_and(|item| features(banner, item)) || has_its_id(banner))
        };
        pulls.filter(is_right).count()
    }

    /// Whether a 5★ is one that only the banner gives that features it, whenever it was pulled.
    fn is_limited(&self, pull: Moment<'_>, name: &str) -> bool {
        // Clocks are compared with this, so the day must not depend on them.
        let is_near_custom_search =
            |(from, _): &(i64, _)| pull.at.is_none_or(|at| at + 2 * DAY >= *from);
        let rows = self.index.pools.get(&pull.pool);
        rows.is_some_and(|rows| rows.featured.contains(pull.item_id))
            && !self.characters.holds(pull.item_id, name)
            && !self.weapons.holds(pull.item_id, name)
            && !MAY_HAVE_JOINED
                .iter()
                .any(|(_, cones)| cones.contains(&pull.item_id))
            && !self
                .custom_search
                .as_ref()
                .is_some_and(is_near_custom_search)
    }

    fn was_out_of_the_pool(&self, pull: Moment<'_>, name: &str) -> bool {
        let Some(at) = pull.at else { return false };
        let name = fold(name);
        self.featured_windows.iter().any(|(id, known_as, window)| {
            (id == pull.item_id || *known_as == name) && window.holds(at)
        })
    }
}

#[cfg(test)]
mod tests;
