//! Pity counters, 50/50 state and basic statistics, computed from stored pulls.
//!
//! Everything that changes with the games (hard and soft pity, the permanent pool, items that
//! were also featured, Zenless Custom Search) is data in `rules.rs`, not code here, so a rule
//! change ships as a signed update instead of an app release.
//!
//! Win/loss tracking ("odds") exists for the banners whose off-banner result is a permanent-pool
//! item: character banners (50/50) and weapon / Light Cone / W-Engine banners (75/25). A result
//! counts as a loss only when the 5-star is in the permanent pool; any other 5-star counts as
//! featured, including a non-selected weapon under Epitomized Path. Chronicled, Bangboo and the
//! Star Rail collaboration warps have no tracked result. A permanent-pool item that was itself a
//! rate-up item counts as featured: either because the signed banner list features it on the
//! banner the pull was made on, or (as a fallback that needs no banner list) because the rules
//! list a featured window for it.

use crate::{
    catalog::BannerEntry,
    models::{Game, Pull},
    rules::{GameRules, RuleSet},
};
use serde::Serialize;
use std::collections::HashMap;

/// Banners that only exist for part of the game's life stay hidden until they have a pull.
fn hidden_when_empty(key: &str) -> bool {
    key == "beginner"
        || key.starts_with("collab")
        // Zenless rerun channels exist only while a Rescreening / Reverberation period runs.
        || key == "rescreening"
        || key == "reverberation"
}

/// Lower-case, straight-apostrophe form so `Amos’ Bow` and `Amos' Bow` compare equal.
fn fold(name: &str) -> String {
    name.trim().replace('\u{2019}', "'").to_lowercase()
}

/// `HoYoverse`'s live history API frequently omits `item_id`, even when it provides a usable
/// localized `name`. Older records must still identify permanent-pool items by name.
fn is_standard_five(rules: &GameRules, banner: &str, pull: &Pull) -> bool {
    let pool = if banner == "weapon" {
        &rules.standard.weapon
    } else {
        &rules.standard.character
    };
    let name = fold(&pull.name);
    pool.ids
        .iter()
        .any(|id| id.eq_ignore_ascii_case(&pull.item_id))
        || pool.names.iter().any(|n| fold(n) == name)
}

/// True when a pull matches a featured window of the rules and was made inside its dates.
fn was_featured(rules: &GameRules, pull: &Pull) -> bool {
    let Some(day) = pull.time.get(..10) else {
        return false;
    };
    let name = fold(&pull.name);
    rules.featured_windows.iter().any(|w| {
        (w.id.eq_ignore_ascii_case(&pull.item_id) || fold(&w.name) == name)
            && w.from.as_str() <= day
            && day <= w.to.as_str()
    })
}

/// Zenless records carry `gacha_id` "0" and Genshin records none: neither identifies a banner.
fn has_gacha_id(pull: &Pull) -> bool {
    !pull.gacha_id.is_empty() && pull.gacha_id != "0"
}

/// Rerun channels sit in the banner list beside the live banners as ordinary `character` /
/// `weapon` entries, because the list's shape is fixed for the apps already installed. Their ids
/// end in `-rescreening` / `-reverberation` and that is how a pull of the channel finds its entry
/// (and how an Exclusive or W-Engine channel pull avoids matching one).
fn is_rerun_entry(b: &BannerEntry) -> bool {
    b.id.ends_with("-rescreening") || b.id.ends_with("-reverberation")
}

/// Whether a banner list entry belongs to the pity pool `key` (as returned by `banner_key`).
fn serves(b: &BannerEntry, key: &str) -> bool {
    match key {
        "rescreening" => b.pool == "character" && b.id.ends_with("-rescreening"),
        "reverberation" => b.pool == "weapon" && b.id.ends_with("-reverberation"),
        other => b.pool == other && !is_rerun_entry(b),
    }
}

/// The pity pool (`banner_key`) a banner list entry serves, if any; the inverse of `serves`.
fn pool_of(b: &BannerEntry) -> Option<&str> {
    if b.pool == "character" && b.id.ends_with("-rescreening") {
        Some("rescreening")
    } else if b.pool == "weapon" && b.id.ends_with("-reverberation") {
        Some("reverberation")
    } else if is_rerun_entry(b) {
        None
    } else {
        Some(b.pool.as_str())
    }
}

/// The banners of one pool: sorted by start, with the latest end seen so far, so the ones whose
/// window holds a time are found without looking at the rest of the list.
struct PoolRows<'a> {
    by_start: Vec<&'a BannerEntry>,
    latest_end: Vec<&'a str>,
    /// First entry (in list order) that lists the `gacha_id`.
    by_gacha_id: HashMap<&'a str, &'a BannerEntry>,
}

/// A banner list of one game, indexed by pity pool, so placing a pull costs a binary search and a
/// short walk instead of a scan of the whole list (about 300 rows).
pub struct BannerIndex<'a> {
    pools: HashMap<&'a str, PoolRows<'a>>,
}

impl<'a> BannerIndex<'a> {
    pub fn new(banners: &'a [BannerEntry], game: Game) -> Self {
        let mut groups: HashMap<&'a str, Vec<&'a BannerEntry>> = HashMap::new();
        for b in banners.iter().filter(|b| b.game == game.as_str()) {
            if let Some(pool) = pool_of(b) {
                groups.entry(pool).or_default().push(b);
            }
        }
        let pools = groups
            .into_iter()
            .map(|(pool, mut rows)| {
                let mut by_gacha_id = HashMap::new();
                for b in &rows {
                    for id in &b.gacha_ids {
                        by_gacha_id.entry(id.as_str()).or_insert(*b);
                    }
                }
                rows.sort_by(|a, b| a.start.cmp(&b.start));
                let mut latest = "";
                let latest_end = rows
                    .iter()
                    .map(|b| {
                        latest = latest.max(b.end.as_str());
                        latest
                    })
                    .collect();
                let rows = PoolRows {
                    by_start: rows,
                    latest_end,
                    by_gacha_id,
                };
                (pool, rows)
            })
            .collect();
        Self { pools }
    }

    /// Entries of pool `key` whose window holds `time`.
    fn live(&self, key: &str, time: &str) -> Vec<&'a BannerEntry> {
        let Some(rows) = self.pools.get(key) else {
            return Vec::new();
        };
        let started = rows.by_start.partition_point(|b| b.start.as_str() <= time);
        let mut live = Vec::new();
        for i in (0..started).rev() {
            if rows.latest_end[i] < time {
                break; // nothing at or before this one is still running
            }
            if time <= rows.by_start[i].end.as_str() {
                live.push(rows.by_start[i]);
            }
        }
        live.reverse();
        live
    }

    /// The banner event a pull was made on; see [`resolve_banner`].
    pub fn resolve(&self, game: Game, pull: &Pull) -> Option<&'a BannerEntry> {
        let pool = banner_key(game, &pull.gacha_type)?;
        let rows = self.pools.get(pool)?;
        if has_gacha_id(pull)
            && let Some(found) = rows.by_gacha_id.get(pull.gacha_id.as_str())
        {
            return Some(found);
        }
        match self.live(pool, pull.time.as_str()).as_slice() {
            [] => None,
            [only] => Some(*only),
            several => {
                let mut featured = several
                    .iter()
                    .filter(|b| b.featured_5.contains(&pull.item_id));
                let first = featured.next()?;
                if featured.next().is_some() {
                    None
                } else {
                    Some(*first)
                }
            }
        }
    }
}

/// The banner of every pull, in order. Star Rail and Zenless run concurrent banners under one pool
/// type, and only a featured 5★ can place a pull on one of them. Every pull that carries a
/// `gacha_id` shared with a placed pull joins that banner, so 3★ and 4★ pulls are labelled as soon
/// as any 5★ from the same banner is known. A `gacha_id` claimed by two different banners is
/// ignored.
pub fn resolve_banners<'a>(
    banners: &'a [BannerEntry],
    game: Game,
    pulls: &[Pull],
) -> Vec<Option<&'a BannerEntry>> {
    let index = BannerIndex::new(banners, game);
    let mut placed: Vec<Option<&'a BannerEntry>> =
        pulls.iter().map(|p| index.resolve(game, p)).collect();
    let mut learned: HashMap<&str, Option<&'a BannerEntry>> = HashMap::new();
    for (pull, found) in pulls.iter().zip(placed.iter().copied()) {
        let Some(found) = found else { continue };
        if !has_gacha_id(pull) {
            continue;
        }
        learned
            .entry(pull.gacha_id.as_str())
            .and_modify(|known| {
                if known.is_some_and(|k| k.id != found.id) {
                    *known = None;
                }
            })
            .or_insert(Some(found));
    }
    for (pull, slot) in pulls.iter().zip(placed.iter_mut()) {
        if slot.is_some() || !has_gacha_id(pull) {
            continue;
        }
        if let Some(Some(banner)) = learned.get(pull.gacha_id.as_str())
            && banner_key(game, &pull.gacha_type).is_some_and(|key| serves(banner, key))
        {
            *slot = Some(*banner);
        }
    }
    placed
}

/// True when the banner list shows this pull's 5★ as featured on the banner it was made on.
/// Pulls the list cannot place, and records without an `item_id`, never match.
fn listed_as_featured(index: &BannerIndex, game: Game, pull: &Pull) -> bool {
    !pull.item_id.is_empty()
        && index
            .resolve(game, pull)
            .is_some_and(|banner| banner.featured_5.contains(&pull.item_id))
}

/// True for a Zenless Exclusive Channel S-Rank agent, or a W-Engine Channel S-Rank engine, that
/// no live event features, once Custom Search exists: a lost 50/50 or 75/25, even when it is not
/// a Stable Channel item. An engine counts as featured while its agent is on a live banner. Needs
/// an `item_id` and at least one live agent event in the banner list; otherwise it cannot say.
fn lost_to_custom_search(
    rules: &GameRules,
    index: &BannerIndex,
    banner: &str,
    pull: &Pull,
) -> bool {
    let Some(search) = &rules.custom_search else {
        return false;
    };
    if !matches!(banner, "character" | "weapon")
        || pull.item_id.is_empty()
        || pull.time.as_str() < search.from.as_str()
    {
        return false;
    }
    // The live agent events: the index holds the game's ordinary character entries under "character".
    let live = index.live("character", pull.time.as_str());
    if live.is_empty() {
        return false;
    }
    let featured = |id: &str| live.iter().any(|b| b.featured_5.iter().any(|f| f == id));
    if banner == "character" {
        !featured(&pull.item_id)
    } else {
        search
            .engines
            .iter()
            .any(|e| e.engine == pull.item_id && !featured(&e.agent))
    }
}

/// History-page banner filter for one game: `(banner key, label)` in display order.
pub fn history_filters(game: Game) -> &'static [(&'static str, &'static str)] {
    match game {
        Game::Hk4e => &[
            ("character", "Character Event"),
            ("weapon", "Weapon Event"),
            ("standard", "Standard"),
            ("chronicled", "Chronicled"),
            ("beginner", "Beginners'"),
        ],
        Game::Hkrpg => &[
            ("character", "Character Warp"),
            ("weapon", "Light Cone Warp"),
            ("standard", "Stellar Warp"),
            ("collab", "Collaboration Warp"),
            ("collab_weapon", "Collaboration Light Cone Warp"),
            ("beginner", "Departure Warp"),
        ],
        Game::Nap => &[
            ("character", "Exclusive Channel"),
            ("weapon", "W-Engine Channel"),
            ("standard", "Standard Channel"),
            ("bangboo", "Bangboo Channel"),
            ("rescreening", "Exclusive Rescreening"),
            ("reverberation", "W-Engine Reverberation"),
        ],
    }
}

/// The average of `sum` over `count` pulls, for the pity figures on screen (small numbers: the cast
/// to the single-precision type the bridge uses loses nothing visible).
#[allow(
    clippy::cast_possible_truncation,
    reason = "an average of small whole numbers"
)]
fn mean(sum: u32, count: u32) -> f32 {
    (f64::from(sum) / f64::from(count)) as f32
}

/// Short pool name for the history table's "Wish" column.
#[allow(
    clippy::match_same_arms,
    reason = "one arm per game and pool documents each label on its own"
)]
pub fn pool_label(game: Game, gacha_type: &str) -> Option<&'static str> {
    Some(match (game, gacha_type) {
        (Game::Hk4e, "100") => "Beginners'",
        (Game::Hk4e, "200") => "Standard",
        (Game::Hk4e, "301" | "400") => "Character",
        (Game::Hk4e, "302") => "Weapon",
        (Game::Hk4e, "500") => "Chronicled",
        (Game::Hkrpg, "1") => "Stellar",
        (Game::Hkrpg, "2") => "Departure",
        (Game::Hkrpg, "11") => "Character",
        (Game::Hkrpg, "12") => "Light Cone",
        (Game::Hkrpg, "21") => "Collab Character",
        (Game::Hkrpg, "22") => "Collab Light Cone",
        (Game::Nap, "1") => "Standard",
        (Game::Nap, "2") => "Exclusive",
        (Game::Nap, "3") => "W-Engine",
        (Game::Nap, "5") => "Bangboo",
        (Game::Nap, "102") => "Rescreening",
        (Game::Nap, "103") => "Reverberation",
        _ => return None,
    })
}

/// The banner event a pull was made on, or `None` when the banner list cannot say for sure.
/// Star Rail and Zenless report a `gacha_id`; otherwise the pull's server-local time picks the
/// event window of the same banner type. Concurrent banners (two Genshin character banners) are
/// told apart only by a pull of a featured 5★; anything still ambiguous stays unresolved.
pub fn resolve_banner<'a>(
    banners: &'a [BannerEntry],
    game: Game,
    pull: &Pull,
) -> Option<&'a BannerEntry> {
    BannerIndex::new(banners, game).resolve(game, pull)
}

/// Every gacha type [`banner_key`] knows about, for any game.
pub const PITY_GACHA_TYPES: [&str; 16] = [
    "1", "2", "3", "5", "11", "12", "21", "22", "100", "102", "103", "200", "301", "302", "400",
    "500",
];

#[allow(
    clippy::match_same_arms,
    reason = "one arm per game and pool documents each rule on its own"
)]
pub fn banner_key(game: Game, gacha_type: &str) -> Option<&'static str> {
    Some(match (game, gacha_type) {
        (Game::Hk4e, "100") => "beginner",
        (Game::Hk4e, "200") => "standard",
        (Game::Hk4e, "301" | "400") => "character",
        (Game::Hk4e, "302") => "weapon",
        (Game::Hk4e, "500") => "chronicled",
        (Game::Hkrpg, "1") => "standard",
        (Game::Hkrpg, "2") => "beginner",
        (Game::Hkrpg, "11") => "character",
        (Game::Hkrpg, "12") => "weapon",
        // Collaboration warps keep their own pity, separate from the regular event warps.
        (Game::Hkrpg, "21") => "collab",
        (Game::Hkrpg, "22") => "collab_weapon",
        (Game::Nap, "1") => "standard",
        (Game::Nap, "2") => "character",
        (Game::Nap, "3") => "weapon",
        (Game::Nap, "5") => "bangboo",
        // Exclusive Rescreening and W-Engine Reverberation count their own searches, cumulative over
        // every period but independent of the Exclusive and W-Engine channels (official notice).
        // The history API reports their records with gacha_type 2 / 3, so Wishtory stores the
        // channel it asked for (102 / 103) instead; see `fetch::stored_gacha_type`.
        (Game::Nap, "102") => "rescreening",
        (Game::Nap, "103") => "reverberation",
        _ => return None,
    })
}

/// Keep stored/API rarity untouched (UIGF represents ZZZ as B/A/S = 2/3/4),
/// while presenting one consistent 3★/4★/5★ scale throughout Wishtory.
pub fn display_rank(game: Game, raw_rank: u8) -> u8 {
    if game == Game::Nap && (2..=4).contains(&raw_rank) {
        raw_rank + 1
    } else {
        raw_rank
    }
}

/// Where one pull sits in its pity pool: the counters INCLUDING this pull, before a reset.
struct Step {
    key: &'static str,
    /// Display rank (3 / 4 / 5 for every game).
    rank: u8,
    five: u32,
    four: u32,
}

/// One pass over the history that every pity figure is derived from.
struct Walk {
    /// Aligned with the pulls; `None` for a gacha type that belongs to no known pool.
    steps: Vec<Option<Step>>,
    /// Pulls since the last 5★ and since the last 4★/5★ after the final pull of every pool.
    open: HashMap<&'static str, (u32, u32)>,
}

/// Counts per pity pool. A 5★ resets both counters, a 4★ only the 4★ one. `pulls` must be
/// sorted oldest → newest (`Db::pulls_for` does this).
fn walk(game: Game, pulls: &[Pull]) -> Walk {
    let mut open: HashMap<&'static str, (u32, u32)> = HashMap::new();
    let steps = pulls
        .iter()
        .map(|p| {
            let key = banner_key(game, &p.gacha_type)?;
            let (five, four) = open.entry(key).or_insert((0, 0));
            *five += 1;
            *four += 1;
            let rank = display_rank(game, p.rank_type);
            let step = Step {
                key,
                rank,
                five: *five,
                four: *four,
            };
            match rank {
                5 => {
                    *five = 0;
                    *four = 0;
                }
                4 => *four = 0,
                _ => {}
            }
            Some(step)
        })
        .collect();
    Walk { steps, open }
}

/// Pity of every pull at the moment it was made, aligned with `pulls` (oldest → newest): pulls
/// since the last 5★ for a 5★, since the last 4★ or 5★ for a 4★, `None` for anything else.
pub fn pull_pities(game: Game, pulls: &[Pull]) -> Vec<Option<u32>> {
    walk(game, pulls)
        .steps
        .into_iter()
        .map(|step| {
            let step = step?;
            match step.rank {
                5 => Some(step.five),
                4 => Some(step.four),
                _ => None,
            }
        })
        .collect()
}

#[derive(Serialize)]
pub struct FiveStar {
    pub name: String,
    pub pity: u32,
    pub time: String,
    pub off_banner: Option<bool>,
    pub outcome: Option<String>,
}
#[derive(Serialize)]
pub struct FourStar {
    pub name: String,
    pub pity: u32,
    pub time: String,
    /// A character or agent rather than a weapon, Light Cone or W-Engine.
    pub is_character: bool,
}

#[derive(Serialize)]
pub struct BannerPity {
    pub banner: String,
    pub label: String,
    pub pity: u32,
    pub hard_pity: u32,
    pub soft_pity: Option<u32>,
    pub guaranteed: Option<bool>,
    /// Percent chance a non-guaranteed 5★ is featured (50 / 75); `None` when no result is tracked.
    pub guarantee_odds: Option<u8>,
    pub total: u32,
    pub five_stars: u32,
    pub four_stars: u32,
    pub avg_five_pity: Option<f32>,
    pub avg_four_pity: Option<f32>,
    pub recent_fives: Vec<FiveStar>,
    pub recent_fours: Vec<FourStar>,
}

/// `pulls` must be sorted oldest → newest (`Db::pulls_for` does this).
#[cfg(test)]
pub fn compute(game: Game, pulls: &[Pull]) -> Vec<BannerPity> {
    compute_with_banners(game, pulls, &[], &RuleSet::bundled())
}

/// How many of the newest 5★ and 4★ pulls of a banner the pity screen is sent. Everything older
/// is fetched on request (`ops::get_banner_pulls`), so a 5,000-pull account does not cross the
/// IPC boundary on every load.
pub const RECENT_FIVES_SENT: usize = 50;
pub const RECENT_FOURS_SENT: usize = 20;

/// Drops the oldest entries once the list is twice the wanted length, so memory stays bounded
/// while the walk goes on; the final trim is `keep_newest`.
fn bound<T>(list: &mut Vec<T>, keep: usize) {
    if list.len() >= keep * 2 {
        list.drain(..list.len() - keep);
    }
}

fn keep_newest<T>(list: &mut Vec<T>, keep: usize) {
    list.drain(..list.len().saturating_sub(keep));
}

/// Pity counters and win / loss state per banner. `banner_list` lets a permanent-pool item that
/// the signed list features on its banner count as featured instead of as a loss. Every 5★ and
/// 4★ of each banner is listed; see [`compute_for_display`] for the capped form the UI gets.
pub fn compute_with_banners(
    game: Game,
    pulls: &[Pull],
    banner_list: &[BannerEntry],
    rule_set: &RuleSet,
) -> Vec<BannerPity> {
    compute_banners(game, pulls, banner_list, rule_set, None)
}

/// Like [`compute_with_banners`], but `recent_fives` and `recent_fours` hold only the newest
/// ones; the counts and averages still cover the whole history.
pub fn compute_for_display(
    game: Game,
    pulls: &[Pull],
    banner_list: &[BannerEntry],
    rule_set: &RuleSet,
) -> Vec<BannerPity> {
    compute_banners(
        game,
        pulls,
        banner_list,
        rule_set,
        Some((RECENT_FIVES_SENT, RECENT_FOURS_SENT)),
    )
}

fn compute_banners(
    game: Game,
    pulls: &[Pull],
    banner_list: &[BannerEntry],
    rule_set: &RuleSet,
    caps: Option<(usize, usize)>,
) -> Vec<BannerPity> {
    let rules = rule_set.game(game);
    let index = BannerIndex::new(banner_list, game);
    let Walk { steps, open } = walk(game, pulls);
    rules
        .banners
        .iter()
        .filter_map(|b| {
            let (mut total, mut fives, mut fours, mut sum_five, mut sum_four) =
                (0u32, 0u32, 0u32, 0u32, 0u32);
            // Only infer guarantee state after observing a loss in the imported history.
            // A history may begin mid-stream, so the first featured pull is ambiguous.
            let mut guaranteed: Option<bool> = None;
            let mut recent_fives = Vec::new();
            let mut recent_fours = Vec::new();
            for (p, step) in pulls.iter().zip(&steps) {
                let Some(step) = step.as_ref().filter(|s| s.key == b.key) else {
                    continue;
                };
                total += 1;
                match step.rank {
                    4 => {
                        fours += 1;
                        sum_four += step.four;
                        recent_fours.push(FourStar {
                            name: p.name.clone(),
                            pity: step.four,
                            time: p.time.clone(),
                            is_character: matches!(p.item_type.as_str(), "Character" | "Agent"),
                        });
                        if let Some((_, keep)) = caps {
                            bound(&mut recent_fours, keep);
                        }
                    }
                    5 => {
                        fives += 1;
                        sum_five += step.five;
                        let is_standard = (is_standard_five(rules, &b.key, p)
                            && !was_featured(rules, p)
                            && !listed_as_featured(&index, game, p))
                            || lost_to_custom_search(rules, &index, &b.key, p);
                        let off = b.odds.map(|_| is_standard);
                        let outcome = if b.odds.is_none() {
                            None
                        } else if is_standard {
                            guaranteed = Some(true);
                            Some("loss".into())
                        } else if guaranteed == Some(true) {
                            guaranteed = Some(false);
                            Some("guaranteed".into())
                        } else if guaranteed == Some(false) {
                            Some("win".into())
                        } else {
                            // The record alone cannot distinguish a 50/50 win from a
                            // previously established guarantee (or Genshin Capturing Radiance).
                            // Either way, this featured pull consumes the previous state and
                            // leaves the next five-star at the featured-chance state. That lets
                            // later pulls in a partial history be classified accurately.
                            guaranteed = Some(false);
                            None
                        };
                        recent_fives.push(FiveStar {
                            name: p.name.clone(),
                            pity: step.five,
                            time: p.time.clone(),
                            off_banner: off,
                            outcome,
                        });
                        if let Some((keep, _)) = caps {
                            bound(&mut recent_fives, keep);
                        }
                    }
                    _ => {}
                }
            }
            if total == 0 && hidden_when_empty(&b.key) {
                return None;
            }
            if let Some((fives_kept, fours_kept)) = caps {
                keep_newest(&mut recent_fives, fives_kept);
                keep_newest(&mut recent_fours, fours_kept);
            }
            Some(BannerPity {
                banner: b.key.clone(),
                label: b.label.clone(),
                pity: open.get(b.key.as_str()).map_or(0, |(five, _)| *five),
                hard_pity: b.hard,
                soft_pity: b.soft,
                guaranteed,
                guarantee_odds: b.odds,
                total,
                five_stars: fives,
                four_stars: fours,
                avg_five_pity: (fives > 0).then(|| mean(sum_five, fives)),
                avg_four_pity: (fours > 0).then(|| mean(sum_four, fours)),
                recent_fives,
                recent_fours,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pull(game: &str, gt: &str, id: u32, rank: u8, item: &str) -> Pull {
        Pull {
            id: id.to_string(),
            game: game.into(),
            uid: "1".into(),
            gacha_type: gt.into(),
            gacha_id: String::new(),
            item_id: item.into(),
            name: "n".into(),
            item_type: "Character".into(),
            rank_type: rank,
            time: format!("2024-01-01 00:{:02}:{:02}", id / 60, id % 60),
            lang: "en".into(),
            count: 1,
        }
    }
    fn p(id: u32, rank: u8, item: &str) -> Pull {
        pull("hk4e", "301", id, rank, item)
    }
    fn find<'a>(r: &'a [BannerPity], key: &str) -> &'a BannerPity {
        r.iter().find(|b| b.banner == key).unwrap()
    }

    #[test]
    fn the_display_form_sends_only_the_newest_pulls_but_counts_them_all() {
        let pulls: Vec<Pull> = (1..=5000u32)
            .map(|i| p(i, if i % 3 == 0 { 5 } else { 4 }, "n"))
            .collect();
        let rules = RuleSet::bundled();
        let shown = compute_for_display(Game::Hk4e, &pulls, &[], &rules);
        let full = compute_with_banners(Game::Hk4e, &pulls, &[], &rules);
        let (s, f) = (find(&shown, "character"), find(&full, "character"));
        assert_eq!(u32::try_from(f.recent_fours.len()), Ok(f.four_stars));
        assert_eq!(s.recent_fours.len(), RECENT_FOURS_SENT);
        assert_eq!(s.recent_fives.len(), RECENT_FIVES_SENT);
        assert_eq!((s.four_stars, s.five_stars), (f.four_stars, f.five_stars));
        assert_eq!(s.avg_four_pity, f.avg_four_pity);
        // The ones kept are the newest, in the same order, with the same pity.
        let tail = &f.recent_fours[f.recent_fours.len() - RECENT_FOURS_SENT..];
        for (a, b) in s.recent_fours.iter().zip(tail) {
            assert_eq!((a.pity, &a.time), (b.pity, &b.time));
        }
        // Win / loss state is carried through the pulls that were dropped.
        let tail_fives = &f.recent_fives[f.recent_fives.len() - RECENT_FIVES_SENT..];
        for (a, b) in s.recent_fives.iter().zip(tail_fives) {
            assert_eq!(a.outcome, b.outcome);
        }
    }

    #[test]
    fn counts_pity_and_fifty_fifty() {
        // 3 pulls, a standard-pool 5* (loses 50/50), then 2 more pulls.
        let pulls = vec![
            p(1, 3, "a"),
            p(2, 4, "b"),
            p(3, 5, "10000003"),
            p(4, 3, "c"),
            p(5, 3, "d"),
        ];
        let r = compute(Game::Hk4e, &pulls);
        let c = find(&r, "character");
        assert_eq!((c.pity, c.total, c.five_stars, c.four_stars), (2, 5, 1, 1));
        assert_eq!(c.guaranteed, Some(true));
        assert_eq!(c.avg_five_pity, Some(3.0));
    }

    #[test]
    fn four_stars_say_whether_they_are_characters() {
        let mut weapon = p(2, 4, "w");
        weapon.item_type = "Weapon".into();
        let pulls = vec![p(1, 4, "c"), weapon];
        let r = compute(Game::Hk4e, &pulls);
        let fours = &find(&r, "character").recent_fours;
        assert_eq!(
            fours.iter().map(|f| f.is_character).collect::<Vec<_>>(),
            [true, false]
        );
    }

    #[test]
    fn winning_the_fifty_clears_the_guarantee() {
        let pulls = vec![
            p(1, 5, "10000003"),
            p(2, 3, "x"),
            p(3, 5, "10000099"),
            p(4, 5, "10000099"),
        ];
        let r = compute(Game::Hk4e, &pulls);
        let c = find(&r, "character");
        assert_eq!((c.pity, c.guaranteed), (0, Some(false)));
        assert_eq!(c.recent_fives[0].outcome.as_deref(), Some("loss")); // oldest first
        assert_eq!(c.recent_fives[1].outcome.as_deref(), Some("guaranteed"));
        assert_eq!(c.recent_fives[2].outcome.as_deref(), Some("win"));
    }

    #[test]
    fn permanent_items_pulled_while_featured_are_not_losses() {
        let at = |mut x: Pull, time: &str| {
            x.time = time.into();
            x
        };
        // Skyward Atlas (14501) was a rate-up weapon in version 1.2 (2020-12-23 to 2021-01-12).
        let weapon = |time: &str| at(pull("hk4e", "302", 1, 5, "14501"), time);
        let r = compute(Game::Hk4e, &[weapon("2021-01-05 12:00:00")]);
        let w = find(&r, "weapon");
        assert_eq!(
            (w.guaranteed, w.recent_fives[0].outcome.as_deref()),
            (Some(false), None)
        );
        let r = compute(Game::Hk4e, &[weapon("2024-01-05 12:00:00")]);
        let w = find(&r, "weapon");
        assert_eq!(w.recent_fives[0].outcome.as_deref(), Some("loss"));
        // Tighnari (10000069) headlined the 3.0 banner (2022-08-24 to 2022-09-09), before he
        // joined the permanent pool.
        let r = compute(
            Game::Hk4e,
            &[at(p(1, 5, "10000069"), "2022-09-01 12:00:00")],
        );
        let c = find(&r, "character");
        assert_eq!(
            (c.guaranteed, c.recent_fives[0].outcome.as_deref()),
            (Some(false), None)
        );
    }

    #[test]
    fn paimon_slug_standard_character_is_a_loss_not_a_featured_win() {
        let result = compute(Game::Hk4e, &[p(1, 5, "tighnari")]);
        let c = find(&result, "character");
        assert_eq!(c.guaranteed, Some(true));
        assert_eq!(c.recent_fives[0].outcome.as_deref(), Some("loss"));

        // Numeric ids: Tighnari (10000069) is permanent, Cyno (10000071) is a featured 5-star.
        let result = compute(Game::Hk4e, &[p(1, 5, "10000069")]);
        let c = find(&result, "character");
        assert_eq!(c.recent_fives[0].outcome.as_deref(), Some("loss"));
        let result = compute(Game::Hk4e, &[p(1, 5, "10000071")]);
        let c = find(&result, "character");
        assert_eq!(
            (c.guaranteed, c.recent_fives[0].outcome.as_deref()),
            (Some(false), None)
        );
    }

    #[test]
    fn missing_item_ids_use_live_history_names_for_genshin_and_star_rail_losses() {
        let mut diluc = p(1, 5, "");
        diluc.name = "Diluc".into();
        let genshin = compute(Game::Hk4e, &[diluc]);
        assert_eq!(
            find(&genshin, "character").recent_fives[0]
                .outcome
                .as_deref(),
            Some("loss")
        );

        let mut clara = pull("hkrpg", "11", 1, 5, "");
        clara.name = "Clara".into();
        let star_rail = compute(Game::Hkrpg, &[clara]);
        assert_eq!(
            find(&star_rail, "character").recent_fives[0]
                .outcome
                .as_deref(),
            Some("loss")
        );
    }

    #[test]
    fn incomplete_history_keeps_first_featured_outcome_unknown_but_knows_next_is_not_guaranteed() {
        let result = compute(Game::Hk4e, &[p(1, 5, "10000099")]);
        let c = find(&result, "character");
        assert_eq!(c.guaranteed, Some(false));
        assert_eq!(c.recent_fives[0].outcome, None);
    }

    #[test]
    fn genshin_classifies_outcomes_after_an_ambiguous_first_featured_pull() {
        let pulls = vec![
            p(1, 5, "10000099"), // unknown: may have been a guaranteed featured pull
            p(2, 5, "10000003"), // standard-pool loss
            p(3, 5, "10000099"), // guaranteed featured
            p(4, 5, "10000099"), // featured chance won
        ];
        let result = compute(Game::Hk4e, &pulls);
        let character = find(&result, "character");
        assert_eq!(
            character
                .recent_fives
                .iter()
                .map(|f| f.outcome.as_deref())
                .collect::<Vec<_>>(),
            vec![None, Some("loss"), Some("guaranteed"), Some("win")]
        );
    }

    #[test]
    fn second_character_banner_shares_pity_with_the_first() {
        let pulls = vec![
            pull("hk4e", "301", 1, 3, "a"),
            pull("hk4e", "400", 2, 3, "b"),
            pull("hk4e", "301", 3, 3, "c"),
        ];
        let r = compute(Game::Hk4e, &pulls);
        assert_eq!(
            (find(&r, "character").pity, find(&r, "character").total),
            (3, 3)
        );
    }

    #[test]
    fn empty_history_shows_banners_with_zero_and_hides_beginner() {
        let r = compute(Game::Hkrpg, &[]);
        assert!(r.iter().all(|b| b.banner != "beginner"));
        assert!(
            r.iter()
                .all(|b| b.pity == 0 && b.total == 0 && b.avg_five_pity.is_none())
        );
    }

    #[test]
    fn star_rail_classifies_outcomes_after_an_ambiguous_first_featured_pull() {
        let pulls = vec![
            pull("hkrpg", "11", 1, 5, "1201"), // unknown featured state
            pull("hkrpg", "11", 2, 5, "1003"), // Himeko: loss
            pull("hkrpg", "11", 3, 5, "1202"), // guaranteed featured
            pull("hkrpg", "11", 4, 5, "1203"), // featured chance won
            pull("hkrpg", "99", 5, 5, "1"),
        ];
        let r = compute(Game::Hkrpg, &pulls);
        let c = find(&r, "character");
        assert_eq!((c.five_stars, c.guaranteed), (4, Some(false)));
        assert_eq!(
            c.recent_fives
                .iter()
                .map(|f| f.outcome.as_deref())
                .collect::<Vec<_>>(),
            vec![None, Some("loss"), Some("guaranteed"), Some("win")]
        );
        assert_eq!(
            r.iter().map(|b| b.total).sum::<u32>(),
            4,
            "unknown gacha_type must not be counted"
        );
    }

    #[test]
    fn star_rail_collaboration_warps_have_their_own_pity() {
        assert_eq!(banner_key(Game::Hkrpg, "11"), Some("character"));
        assert_eq!(banner_key(Game::Hkrpg, "12"), Some("weapon"));
        assert_eq!(banner_key(Game::Hkrpg, "21"), Some("collab"));
        assert_eq!(banner_key(Game::Hkrpg, "22"), Some("collab_weapon"));

        let pulls = vec![
            pull("hkrpg", "11", 1, 3, "a"),
            pull("hkrpg", "21", 2, 3, "b"),
            pull("hkrpg", "21", 3, 5, "9001"),
            pull("hkrpg", "22", 4, 3, "c"),
            pull("hkrpg", "12", 5, 3, "d"),
        ];
        let r = compute(Game::Hkrpg, &pulls);
        assert_eq!(
            (find(&r, "character").pity, find(&r, "character").total),
            (1, 1)
        );
        let collab = find(&r, "collab");
        assert_eq!((collab.pity, collab.total, collab.five_stars), (0, 2, 1));
        assert_eq!(collab.guaranteed, None);
        assert_eq!(collab.recent_fives[0].outcome, None);
        assert_eq!(find(&r, "collab_weapon").total, 1);
        assert_eq!((find(&r, "weapon").pity, find(&r, "weapon").total), (1, 1));
    }

    #[test]
    fn collaboration_warps_are_hidden_until_used() {
        let r = compute(Game::Hkrpg, &[pull("hkrpg", "11", 1, 3, "a")]);
        assert!(r.iter().all(|b| !b.banner.starts_with("collab")));
    }

    fn weapon_outcomes(game: Game, gacha_type: &str, fives: &[&str]) -> Vec<Option<String>> {
        let pulls: Vec<Pull> = fives
            .iter()
            .enumerate()
            .map(|(i, item)| {
                pull(
                    game.as_str(),
                    gacha_type,
                    u32::try_from(i).unwrap() + 1,
                    5,
                    item,
                )
            })
            .collect();
        let r = compute(game, &pulls);
        find(&r, "weapon")
            .recent_fives
            .iter()
            .map(|f| f.outcome.clone())
            .collect()
    }

    #[test]
    fn genshin_weapon_banner_loses_only_to_the_standard_weapon_pool() {
        // Unknown first featured pull, standard Skyward Harp (loss), guaranteed featured,
        // then a featured pull that was not guaranteed. A featured weapon always counts as
        // a win, even when it is not the one selected on Epitomized Path.
        let outcomes = weapon_outcomes(Game::Hk4e, "302", &["14515", "15501", "14516", "14515"]);
        let expected: Vec<Option<String>> = vec![
            None,
            Some("loss".into()),
            Some("guaranteed".into()),
            Some("win".into()),
        ];
        assert_eq!(outcomes, expected);

        let r = compute(Game::Hk4e, &[pull("hk4e", "302", 1, 5, "12502")]);
        let w = find(&r, "weapon");
        assert_eq!((w.guaranteed, w.guarantee_odds), (Some(true), Some(75)));
        assert_eq!(w.recent_fives[0].off_banner, Some(true));
    }

    #[test]
    fn star_rail_light_cone_banner_tracks_standard_light_cones() {
        let outcomes = weapon_outcomes(Game::Hkrpg, "12", &["23013", "23020", "23021"]);
        let expected: Vec<Option<String>> = vec![
            Some("loss".into()),
            Some("guaranteed".into()),
            Some("win".into()),
        ];
        assert_eq!(outcomes, expected);
        let r = compute(Game::Hkrpg, &[pull("hkrpg", "12", 1, 5, "23013")]);
        assert_eq!(find(&r, "weapon").guarantee_odds, Some(75));
    }

    #[test]
    fn zenless_w_engine_channel_tracks_standard_w_engines() {
        let outcomes = weapon_outcomes(Game::Nap, "3", &["14102", "14999"]);
        let expected: Vec<Option<String>> = vec![Some("loss".into()), Some("guaranteed".into())];
        assert_eq!(outcomes, expected);
    }

    #[test]
    fn weapon_losses_are_recognized_by_name_when_item_id_is_missing() {
        let mut harp = pull("hk4e", "302", 1, 5, "");
        harp.name = "Amos\u{2019} Bow".into(); // typographic apostrophe
        let mut lc = pull("hkrpg", "12", 1, 5, "");
        lc.name = "time waits for no one".into();
        let mut engine = pull("nap", "3", 1, 4, "");
        engine.name = "Weeping Cradle".into();
        for (game, pull) in [(Game::Hk4e, harp), (Game::Hkrpg, lc), (Game::Nap, engine)] {
            let r = compute(game, &[pull]);
            assert_eq!(
                find(&r, "weapon").recent_fives[0].outcome.as_deref(),
                Some("loss")
            );
        }
    }

    #[test]
    fn a_standard_weapon_is_not_a_standard_character_loss() {
        // The permanent character list must not classify weapon ids, and vice versa.
        let r = compute(Game::Hk4e, &[pull("hk4e", "301", 1, 5, "15502")]);
        assert_eq!(
            find(&r, "character").recent_fives[0].outcome,
            None,
            "a weapon id on the character banner is not a standard character"
        );
        let r = compute(Game::Hk4e, &[pull("hk4e", "302", 1, 5, "10000003")]);
        assert_eq!(find(&r, "weapon").recent_fives[0].outcome, None);
    }

    #[test]
    fn genshin_mizuki_is_a_permanent_pool_loss() {
        let r = compute(Game::Hk4e, &[p(1, 5, "10000109")]);
        let c = find(&r, "character");
        assert_eq!(c.recent_fives[0].outcome.as_deref(), Some("loss"));
        assert_eq!(c.guaranteed, Some(true));
    }

    #[test]
    fn chronicled_and_bangboo_banners_track_no_result() {
        let r = compute(
            Game::Hk4e,
            &[
                pull("hk4e", "500", 1, 5, "10000003"),
                pull("hk4e", "500", 2, 5, "x"),
            ],
        );
        let chronicled = find(&r, "chronicled");
        assert_eq!(chronicled.guaranteed, None);
        assert_eq!(chronicled.guarantee_odds, None);
        assert!(chronicled.recent_fives.iter().all(|f| f.outcome.is_none()));

        let r = compute(Game::Nap, &[pull("nap", "5", 1, 4, "14102")]);
        let bangboo = find(&r, "bangboo");
        assert_eq!((bangboo.guaranteed, bangboo.guarantee_odds), (None, None));
        assert_eq!(bangboo.recent_fives[0].outcome, None);
    }

    #[test]
    fn zenless_exclusive_channel_tracks_off_banner_guarantee() {
        let pulls = vec![
            pull("nap", "2", 1, 4, "1181"), // ZZZ encodes S-rank as 4
            pull("nap", "2", 2, 2, "a"),    // B-rank
        ];
        let result = compute(Game::Nap, &pulls);
        let exclusive = find(&result, "character");
        assert_eq!(exclusive.guaranteed, Some(true));
        assert_eq!(exclusive.recent_fives[0].off_banner, Some(true));
        assert_eq!(exclusive.pity, 1);
    }

    #[test]
    fn zenless_featured_s_rank_clears_the_exclusive_guarantee() {
        let pulls = vec![
            pull("nap", "2", 1, 4, "1181"),
            pull("nap", "2", 2, 4, "1391"), // featured agent, not in the stable pool
        ];
        let result = compute(Game::Nap, &pulls);
        let exclusive = find(&result, "character");
        assert_eq!(exclusive.guaranteed, Some(false));
        assert_eq!(exclusive.recent_fives[1].off_banner, Some(false));
    }

    #[test]
    fn zenless_raw_ranks_count_s_and_a_ranks_as_five_and_four_stars() {
        let pulls = vec![
            pull("nap", "2", 1, 2, "b-rank"),
            pull("nap", "2", 2, 3, "a-rank"),
            pull("nap", "2", 3, 4, "s-rank"),
        ];
        let result = compute(Game::Nap, &pulls);
        let exclusive = find(&result, "character");
        assert_eq!((exclusive.five_stars, exclusive.four_stars), (1, 1));
        assert_eq!(exclusive.recent_fives[0].name, "n");
        assert_eq!(exclusive.pity, 0);
    }

    #[test]
    fn banner_analysis_reports_five_and_four_star_pull_averages_and_history() {
        let pulls = vec![
            p(1, 3, "one"),
            p(2, 4, "four"),
            p(3, 3, "three"),
            p(4, 5, "five"),
        ];
        let result = compute(Game::Hk4e, &pulls);
        let character = find(&result, "character");
        assert_eq!(character.avg_five_pity, Some(4.0));
        assert_eq!(character.avg_four_pity, Some(2.0));
        assert_eq!(character.recent_fives.len(), 1);
        assert_eq!(character.recent_fours.len(), 1);
        assert_eq!(character.recent_fours[0].name, "n");
    }

    fn event(
        id: &str,
        game: &str,
        pool: &str,
        start: &str,
        end: &str,
        featured: &[&str],
    ) -> BannerEntry {
        BannerEntry {
            id: id.into(),
            game: game.into(),
            pool: pool.into(),
            name: id.into(),
            gacha_ids: vec![],
            start: start.into(),
            end: end.into(),
            featured_5: featured.iter().map(ToString::to_string).collect(),
            featured_4: vec![],
        }
    }

    fn at(mut pull: Pull, time: &str) -> Pull {
        pull.time = time.into();
        pull
    }

    #[test]
    fn overlapping_and_long_windows_are_found_by_the_index() {
        // A long window that started early and still runs, with shorter ones inside and after it.
        let list = vec![
            event(
                "long",
                "hk4e",
                "character",
                "2024-01-01 00:00:00",
                "2024-12-31 23:59:59",
                &["a"],
            ),
            event(
                "early",
                "hk4e",
                "character",
                "2024-01-05 00:00:00",
                "2024-01-10 23:59:59",
                &["b"],
            ),
            event(
                "later",
                "hk4e",
                "character",
                "2024-03-01 00:00:00",
                "2024-03-20 23:59:59",
                &["c"],
            ),
            event(
                "other",
                "hk4e",
                "weapon",
                "2024-01-01 00:00:00",
                "2024-12-31 23:59:59",
                &["w"],
            ),
        ];
        let index = BannerIndex::new(&list, Game::Hk4e);
        let id = |time: &str, item: &str| {
            let mut pull = at(p(1, 5, item), time);
            pull.item_id = item.into();
            index.resolve(Game::Hk4e, &pull).map(|b| b.id.clone())
        };
        // Only the long window runs in February, so it is the one banner.
        assert_eq!(id("2024-02-10 12:00:00", "z").as_deref(), Some("long"));
        // Two windows run in early January; the featured 5★ tells them apart, anything else cannot.
        assert_eq!(id("2024-01-07 12:00:00", "b").as_deref(), Some("early"));
        assert_eq!(id("2024-01-07 12:00:00", "z"), None);
        // The long window is still found after the later ones have started and ended.
        assert_eq!(id("2024-06-01 00:00:00", "z").as_deref(), Some("long"));
        assert_eq!(id("2025-01-01 00:00:00", "z"), None);
        assert_eq!(id("2023-12-31 23:59:59", "z"), None);
    }

    /// `cargo test -p wishtory-core --release -- --ignored placing_twenty`: 20,000 pulls against 300 rows.
    #[test]
    #[ignore = "timing check, run by hand"]
    fn placing_twenty_thousand_pulls_is_fast() {
        let list: Vec<BannerEntry> = (0..300)
            .map(|i| {
                let day = i % 28 + 1;
                let month = i / 28 % 12 + 1;
                let year = 2020 + i / 336;
                event(
                    &format!("e{i}"),
                    "hk4e",
                    "character",
                    &format!("{year}-{month:02}-{day:02} 00:00:00"),
                    &format!("{year}-{month:02}-{day:02} 23:59:59"),
                    &["x"],
                )
            })
            .collect();
        let pulls: Vec<Pull> = (0..20_000u32)
            .map(|i| {
                at(
                    p(i + 1, 3, "n"),
                    &format!(
                        "{}-{:02}-{:02} 12:00:00",
                        2020 + i % 3,
                        i % 12 + 1,
                        i % 28 + 1
                    ),
                )
            })
            .collect();
        let started = std::time::Instant::now();
        let placed = resolve_banners(&list, Game::Hk4e, &pulls);
        let took = started.elapsed();
        println!(
            "placed {} of {} in {took:?}",
            placed.iter().flatten().count(),
            pulls.len()
        );
        assert!(took < std::time::Duration::from_millis(250), "{took:?}");
    }

    #[test]
    fn banner_is_resolved_from_the_server_local_event_window() {
        let list = vec![
            event(
                "a",
                "hk4e",
                "character",
                "2026-01-01 18:00:00",
                "2026-01-21 17:59:59",
                &["1"],
            ),
            event(
                "b",
                "hk4e",
                "character",
                "2026-01-21 18:00:00",
                "2026-02-10 17:59:59",
                &["2"],
            ),
            event(
                "w",
                "hk4e",
                "weapon",
                "2026-01-01 18:00:00",
                "2026-02-10 17:59:59",
                &["3"],
            ),
        ];
        let id = |pull: Pull| resolve_banner(&list, Game::Hk4e, &pull).map(|b| b.id.clone());
        assert_eq!(
            id(at(p(1, 3, "x"), "2026-01-21 17:59:59")),
            Some("a".into())
        );
        assert_eq!(
            id(at(p(1, 3, "x"), "2026-01-21 18:00:00")),
            Some("b".into())
        );
        assert_eq!(id(at(p(1, 3, "x"), "2025-12-31 23:59:59")), None);
        assert_eq!(id(at(p(1, 3, "x"), "2026-02-10 18:00:00")), None);
        // The weapon banner is a separate pool, and standard / chronicled pulls have no event.
        assert_eq!(
            id(at(pull("hk4e", "302", 1, 3, "x"), "2026-01-05 12:00:00")),
            Some("w".into())
        );
        assert_eq!(
            id(at(pull("hk4e", "200", 1, 3, "x"), "2026-01-05 12:00:00")),
            None
        );
        assert_eq!(
            id(at(pull("hk4e", "500", 1, 3, "x"), "2026-01-05 12:00:00")),
            None
        );
    }

    /// Zenless 3.4 runs three Exclusive Channels at once from 2027-01-01 (Sunbringer and Robin until
    /// 01-12, Alice until 01-12, Kafka until 01-21), the same for the W-Engine channels. The real list
    /// must tell them apart by featured 5-star, and leave the rest alone while they overlap.
    #[test]
    fn zenless_3_4_overlapping_channels_resolve_in_the_bundled_list() {
        let list = crate::catalog::BannerSet::bundled().banners;
        let id = |game_type: &str, rank: u8, item: &str, time: &str| {
            resolve_banner(
                &list,
                Game::Nap,
                &at(pull("nap", game_type, 1, rank, item), time),
            )
            .map(|b| b.id.clone())
        };
        let during = "2027-01-05 12:00:00";
        assert_eq!(
            id("2", 4, "1601", during).as_deref(),
            Some("nap-character-2026-12-02")
        );
        assert_eq!(
            id("2", 4, "1651", during).as_deref(),
            Some("nap-character-2027-01-01")
        );
        assert_eq!(
            id("2", 4, "1401", during).as_deref(),
            Some("nap-character-2027-01-01-alice")
        );
        assert_eq!(
            id("3", 4, "14165", during).as_deref(),
            Some("nap-weapon-2027-01-01")
        );
        assert_eq!(
            id("3", 4, "14140", during).as_deref(),
            Some("nap-weapon-2027-01-01-practiced-perfection")
        );
        // A pull of anything else cannot be told apart while three channels are open.
        assert_eq!(id("2", 2, "x", during), None);
        assert_eq!(id("3", 3, "x", during), None);
        // Before Kafka's channel opens, and after the others close, only one is open.
        assert_eq!(
            id("2", 2, "x", "2026-12-20 12:00:00").as_deref(),
            Some("nap-character-2026-12-02")
        );
        assert_eq!(
            id("2", 2, "x", "2027-01-15 12:00:00").as_deref(),
            Some("nap-character-2027-01-01")
        );
        assert_eq!(
            id("3", 3, "x", "2027-01-15 12:00:00").as_deref(),
            Some("nap-weapon-2027-01-01")
        );
        // The windows end where the game says: 14:59 server time on 01-12 and 01-21.
        assert_eq!(
            id("2", 4, "1401", "2027-01-12 14:59:59").as_deref(),
            Some("nap-character-2027-01-01-alice")
        );
        // One second later only Kafka's channel is left open, so a pull belongs to it.
        assert_eq!(
            id("2", 4, "1401", "2027-01-12 15:00:00").as_deref(),
            Some("nap-character-2027-01-01")
        );
        assert_eq!(
            id("2", 4, "1651", "2027-01-21 14:59:59").as_deref(),
            Some("nap-character-2027-01-01")
        );
        assert_eq!(id("2", 4, "1651", "2027-01-21 15:00:00"), None);
    }

    #[test]
    fn concurrent_banners_need_a_gacha_id_or_a_featured_five_star() {
        let mut first = event(
            "one",
            "nap",
            "character",
            "2026-01-01 12:00:00",
            "2026-01-21 11:59:59",
            &["10"],
        );
        first.gacha_ids = vec!["2001".into()];
        let mut second = event(
            "two",
            "nap",
            "character",
            "2026-01-01 12:00:00",
            "2026-01-21 11:59:59",
            &["20"],
        );
        second.gacha_ids = vec!["2002".into()];
        let list = vec![first, second];
        let id = |pull: Pull| resolve_banner(&list, Game::Nap, &pull).map(|b| b.id.clone());
        let base = || at(pull("nap", "2", 1, 2, "x"), "2026-01-05 12:00:00");
        // The pull's own gacha_id decides, even when no featured item is involved.
        let mut with_id = base();
        with_id.gacha_id = "2002".into();
        assert_eq!(id(with_id), Some("two".into()));
        // Without a gacha_id the two windows overlap: only a featured 5-star can tell them apart.
        assert_eq!(id(base()), None);
        assert_eq!(
            id(at(pull("nap", "2", 1, 4, "10"), "2026-01-05 12:00:00")),
            Some("one".into())
        );
        assert_eq!(
            id(at(pull("nap", "2", 1, 4, "20"), "2026-01-05 12:00:00")),
            Some("two".into())
        );
        // A gacha_id that no listed banner knows falls back to the time window.
        let mut unknown = at(pull("nap", "2", 1, 4, "20"), "2026-01-05 12:00:00");
        unknown.gacha_id = "9999".into();
        assert_eq!(id(unknown), Some("two".into()));
    }

    #[test]
    fn banner_list_makes_a_featured_permanent_pool_item_a_win() {
        let list = vec![event(
            "jean-rerun",
            "hk4e",
            "character",
            "2030-01-01 18:00:00",
            "2030-01-21 17:59:59",
            &["10000003"],
        )];
        let jean = |time: &str| at(p(1, 5, "10000003"), time);
        let outcome = |banner_list: &[BannerEntry], pull: Pull| {
            let r = compute_with_banners(Game::Hk4e, &[pull], banner_list, &RuleSet::bundled());
            let c = find(&r, "character");
            (
                c.recent_fives[0].outcome.clone(),
                c.recent_fives[0].off_banner,
            )
        };
        // Without the list a permanent-pool character is a loss; inside its listed window it is not.
        assert_eq!(
            outcome(&[], jean("2030-01-05 12:00:00")),
            (Some("loss".to_string()), Some(true))
        );
        assert_eq!(
            outcome(&list, jean("2030-01-05 12:00:00")),
            (None, Some(false))
        );
        // Outside the window, or for a record without an item_id, the usual rule still applies.
        assert_eq!(
            outcome(&list, jean("2030-02-05 12:00:00")).0,
            Some("loss".to_string())
        );
        let mut by_name = jean("2030-01-05 12:00:00");
        by_name.item_id = String::new();
        by_name.name = "Jean".into();
        assert_eq!(outcome(&list, by_name).0, Some("loss".to_string()));
    }

    #[test]
    fn banner_list_features_apply_to_weapon_banners_too() {
        let list = vec![event(
            "atlas-rerun",
            "hk4e",
            "weapon",
            "2030-01-01 18:00:00",
            "2030-01-21 17:59:59",
            &["14501"],
        )];
        let pulls = [
            at(pull("hk4e", "302", 1, 5, "14501"), "2030-01-05 12:00:00"),
            at(pull("hk4e", "302", 2, 5, "14501"), "2030-03-05 12:00:00"),
        ];
        let r = compute_with_banners(Game::Hk4e, &pulls, &list, &RuleSet::bundled());
        let fives = &find(&r, "weapon").recent_fives;
        assert_eq!(fives[0].outcome, None);
        assert_eq!(fives[1].outcome.as_deref(), Some("loss"));
    }

    #[test]
    fn a_known_five_star_places_every_pull_sharing_its_gacha_id() {
        let list = vec![
            event(
                "one",
                "nap",
                "character",
                "2026-01-01 12:00:00",
                "2026-01-21 11:59:59",
                &["10"],
            ),
            event(
                "two",
                "nap",
                "character",
                "2026-01-01 12:00:00",
                "2026-01-21 11:59:59",
                &["20"],
            ),
        ];
        let with = |id: u32, rank: u8, item: &str, gacha_id: &str| {
            let mut pull = at(pull("nap", "2", id, rank, item), "2026-01-05 12:00:00");
            pull.gacha_id = gacha_id.into();
            pull
        };
        let pulls = vec![
            with(1, 2, "x", "2001"),
            with(2, 2, "x", "2002"),
            with(3, 2, "x", "3000"),
            with(4, 4, "10", "2001"),
            with(5, 4, "20", "2002"),
        ];
        let ids: Vec<Option<String>> = resolve_banners(&list, Game::Nap, &pulls)
            .iter()
            .map(|b| b.map(|b| b.id.clone()))
            .collect();
        let expected: Vec<Option<String>> = vec![
            Some("one".into()),
            Some("two".into()),
            None,
            Some("one".into()),
            Some("two".into()),
        ];
        assert_eq!(ids, expected);
        // One gacha_id claimed by two different banners teaches nothing.
        let clash = vec![
            with(1, 4, "10", "2001"),
            with(2, 4, "20", "2001"),
            with(3, 2, "x", "2001"),
        ];
        let ids = resolve_banners(&list, Game::Nap, &clash);
        assert!(ids[2].is_none());
    }

    #[test]
    fn a_gacha_id_of_zero_never_identifies_a_banner() {
        let list = vec![
            event(
                "one",
                "nap",
                "character",
                "2026-01-01 12:00:00",
                "2026-01-21 11:59:59",
                &["10"],
            ),
            event(
                "two",
                "nap",
                "character",
                "2026-01-05 12:00:00",
                "2026-01-21 11:59:59",
                &["20"],
            ),
        ];
        let zero = |id: u32, item: &str, time: &str| {
            let mut pull = at(pull("nap", "2", id, 4, item), time);
            pull.gacha_id = "0".into();
            pull
        };
        // Only the featured 5-star pull is placed; the "0" it shares with the others teaches nothing.
        let pulls = vec![
            zero(1, "x", "2026-01-02 12:00:00"),
            zero(2, "10", "2026-01-06 12:00:00"),
            zero(3, "x", "2026-01-07 12:00:00"),
        ];
        let ids: Vec<Option<String>> = resolve_banners(&list, Game::Nap, &pulls)
            .iter()
            .map(|b| b.map(|b| b.id.clone()))
            .collect();
        let expected: Vec<Option<String>> = vec![Some("one".into()), Some("one".into()), None];
        assert_eq!(ids, expected);
    }

    #[test]
    fn outcomes_and_limits_follow_the_rules_data_not_code() {
        let pulls = [p(1, 5, "diluc"), p(2, 5, "hu_tao")];
        let r = compute_with_banners(Game::Hk4e, &pulls, &[], &RuleSet::bundled());
        let fives = &find(&r, "character").recent_fives;
        assert_eq!(fives[0].outcome.as_deref(), Some("loss"));
        assert_eq!(fives[1].outcome.as_deref(), Some("guaranteed"));
        assert_eq!(find(&r, "character").hard_pity, 90);

        // A rules update changes the result with no code change: here Diluc leaves the
        // permanent pool and the character banner's hard pity moves.
        let mut rules = RuleSet::bundled();
        rules.game_mut(Game::Hk4e).standard.character = crate::rules::ItemSet::default();
        rules.game_mut(Game::Hk4e).banners[0].hard = 50;
        let r = compute_with_banners(Game::Hk4e, &pulls, &[], &rules);
        assert_eq!(find(&r, "character").recent_fives[0].outcome, None);
        assert_eq!(find(&r, "character").hard_pity, 50);
    }

    #[test]
    fn per_pull_pity_and_the_banner_summary_come_from_one_walk() {
        let pulls: Vec<Pull> = (1..=25)
            .map(|i| {
                p(
                    i,
                    if i == 7 {
                        4
                    } else if i == 20 {
                        5
                    } else {
                        3
                    },
                    "x",
                )
            })
            .collect();
        let per_pull = pull_pities(Game::Hk4e, &pulls);
        assert_eq!(per_pull[6], Some(7), "4★ at pull 7");
        assert_eq!(per_pull[19], Some(20), "a 4★ does not reset the 5★ counter");
        assert_eq!(per_pull[0], None);
        let r = compute(Game::Hk4e, &pulls);
        let banner = find(&r, "character");
        assert_eq!(banner.recent_fours[0].pity, 7);
        assert_eq!(banner.recent_fives[0].pity, 20);
        assert_eq!(banner.pity, 5, "pulls since the 5★");
        // Unknown pools are skipped by both.
        let odd = [pull("hk4e", "999", 1, 5, "x")];
        assert_eq!(pull_pities(Game::Hk4e, &odd), vec![None]);
    }

    #[test]
    fn ui_names_exist_for_every_pool_the_api_reports() {
        for game in Game::ALL {
            for gacha_type in game.gacha_types() {
                assert!(pool_label(game, gacha_type).is_some(), "{gacha_type}");
                if let Some(key) = banner_key(game, gacha_type) {
                    assert!(
                        history_filters(game).iter().any(|(k, _)| *k == key),
                        "{key} has no history filter"
                    );
                }
            }
        }
    }

    #[test]
    fn rescreening_and_reverberation_count_their_own_pity_across_periods() {
        // Zenless reports S-Rank as raw rank 4 (B = 2). Official rule: each rerun channel keeps its
        // own count, cumulative over every period and unaffected by the other channels.
        let nap = |gt: &str, id: u32, raw: u8, time: &str| at(pull("nap", gt, id, raw, "x"), time);
        let mut pulls = vec![];
        for id in 1..=4 {
            pulls.push(nap("2", id, 2, "2026-01-22 12:00:00"));
        }
        for id in 5..=7 {
            pulls.push(nap("102", id, 2, "2026-01-23 12:00:00")); // first period
        }
        for id in 8..=9 {
            pulls.push(nap("102", id, 2, "2026-08-20 12:00:00")); // a later period
        }
        pulls.push(nap("102", 10, 4, "2026-08-20 12:30:00")); // S-Rank
        pulls.push(nap("103", 11, 2, "2026-08-20 13:00:00"));
        let r = compute(Game::Nap, &pulls);

        let exclusive = find(&r, "character");
        assert_eq!((exclusive.total, exclusive.pity), (4, 4));

        let rescreening = find(&r, "rescreening");
        assert_eq!(rescreening.label, "Exclusive Rescreening");
        assert_eq!(rescreening.total, 6);
        assert_eq!(rescreening.five_stars, 1);
        assert_eq!(
            rescreening.recent_fives[0].pity, 6,
            "the count carries over periods"
        );
        assert_eq!(rescreening.pity, 0, "an S-Rank starts the count again");
        assert_eq!(rescreening.hard_pity, 90);
        // No coin flip is tracked: the first S-Rank of a period is the player's own pick.
        assert_eq!(rescreening.recent_fives[0].off_banner, None);
        assert_eq!(rescreening.recent_fives[0].outcome, None);

        let reverberation = find(&r, "reverberation");
        assert_eq!((reverberation.total, reverberation.pity), (1, 1));
        assert_eq!(reverberation.hard_pity, 80);

        // Per-pull pity follows the same pools.
        let per_pull = pull_pities(Game::Nap, &pulls);
        assert_eq!(per_pull[9], Some(6));
    }

    #[test]
    fn rerun_channels_stay_hidden_until_they_have_a_pull() {
        let only_exclusive = [at(pull("nap", "2", 1, 2, "x"), "2026-01-22 12:00:00")];
        let keys: Vec<_> = compute(Game::Nap, &only_exclusive)
            .into_iter()
            .map(|b| b.banner)
            .collect();
        assert!(keys.contains(&"character".to_string()));
        assert!(!keys.contains(&"rescreening".to_string()));
        assert!(!keys.contains(&"reverberation".to_string()));
    }

    #[test]
    fn rerun_channel_pulls_find_their_own_banner_entries() {
        let window = ("2026-08-19 12:00:00", "2026-09-08 14:59:59");
        let list = vec![
            event(
                "nap-character-a",
                "nap",
                "character",
                window.0,
                window.1,
                &["1591"],
            ),
            event(
                "nap-character-2026-08-19-rescreening",
                "nap",
                "character",
                window.0,
                window.1,
                &["1481", "1411", "1201"],
            ),
            event(
                "nap-weapon-2026-08-19-reverberation",
                "nap",
                "weapon",
                window.0,
                window.1,
                &["14148"],
            ),
        ];
        let t = "2026-08-20 12:00:00";
        let id = |gt: &str| {
            resolve_banner(&list, Game::Nap, &at(pull("nap", gt, 1, 2, "x"), t))
                .map(|b| b.id.as_str())
        };
        // Two character entries are live, yet each channel finds exactly its own.
        assert_eq!(id("2"), Some("nap-character-a"));
        assert_eq!(id("102"), Some("nap-character-2026-08-19-rescreening"));
        assert_eq!(id("103"), Some("nap-weapon-2026-08-19-reverberation"));
        // The ordinary W-Engine channel has no entry of its own here and must not take the
        // Reverberation one.
        assert_eq!(id("3"), None);
    }

    #[test]
    fn a_rescreening_agent_is_not_featured_on_the_exclusive_channel() {
        // Custom Search: a limited S-Rank agent that no live Exclusive Channel features is a lost
        // 50/50. The agents of the Rescreening channel running at the same time are no exception.
        let window = ("2026-08-19 12:00:00", "2026-09-08 14:59:59");
        let list = vec![
            event(
                "nap-character-a",
                "nap",
                "character",
                window.0,
                window.1,
                &["1591"],
            ),
            event(
                "nap-character-2026-08-19-rescreening",
                "nap",
                "character",
                window.0,
                window.1,
                &["1481", "1411", "1201"],
            ),
        ];
        let dialyn = at(pull("nap", "2", 1, 4, "1481"), "2026-08-20 12:00:00");
        let r = compute_with_banners(Game::Nap, &[dialyn], &list, &RuleSet::bundled());
        let five = &find(&r, "character").recent_fives[0];
        assert_eq!(five.off_banner, Some(true));
        assert_eq!(five.outcome.as_deref(), Some("loss"));
    }
}
