//! What a catalog release would do to the person's saved pulls, worked out on this PC.
//!
//! Every account is read twice, with the data in use and with the staged release, by the same [`Analysis`] every page
//! uses: the banner a pull was made on, its won / lost / guaranteed result, its pity number and the name shown for it.
//! Every pull where anything differs is listed with the reason and the change log entries behind it. Nothing is
//! written, and nothing here ever leaves the PC.

use crate::{
    analysis::{AnalysedPull, Analysis, GameData, Outcome},
    catalog::{BannerSet, ChangeEntry, ChangeScope, Severity},
    db::{Db, SavedAccount},
    error::AppError,
    identity::Names,
    models::{Account, Game},
    rules::RuleSet,
};
use ring::digest;
use serde::Serialize;

/// At most this many affected pulls are kept for listing, over all accounts together, shared out fairly
/// (see `fair_shares`): no account can use up the room another one needs. Pulls beyond it are still
/// counted, so the number the person sees is always the real one.
pub const MAX_LISTED: usize = 5_000;

/// The game data one side of the comparison reads.
#[derive(Clone, Copy)]
pub struct Data<'a> {
    pub version: u64,
    pub names: &'a Names,
    pub banners: &'a BannerSet,
    pub rules: &'a RuleSet,
}

impl<'a> Data<'a> {
    fn read(self, account: SavedAccount) -> Analysis {
        let data: GameData<'a> = GameData {
            names: self.names,
            banners: self.banners,
            rules: self.rules,
        };
        Analysis::new(account, data)
    }
}

/// What is shown for an item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "ShownItem"))]
pub struct Shown {
    pub name: String,
    pub rarity: u8,
}

/// Everything a release can change about one pull.
#[derive(Debug, PartialEq, Eq)]
struct Facts<'a> {
    /// Banner id and name.
    banner: Option<(&'a str, &'a str)>,
    result: Option<Outcome>,
    pity: Option<u32>,
    name: &'a str,
    rarity: u8,
}

impl<'a> Facts<'a> {
    fn of(analysis: &'a Analysis, pull: &AnalysedPull) -> Self {
        let item = &analysis.items[pull.item];
        Self {
            banner: pull.banner.map(|at| {
                let banner = &analysis.banners[at];
                (banner.id.as_str(), banner.name.as_str())
            }),
            result: pull.outcome,
            pity: pull.pity,
            name: &item.name,
            rarity: item.rank,
        }
    }

    fn shown(&self) -> Shown {
        Shown {
            name: self.name.into(),
            rarity: self.rarity,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "ImpactReason"))]
pub struct Reason {
    /// Plain language, for the review page.
    pub text: String,
    /// The change log entries behind it.
    pub change_ids: Vec<String>,
}

/// One saved pull that the release would read differently.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct AffectedPull {
    pub game: Game,
    pub uid: String,
    pub pull_id: String,
    pub time: String,
    pub item_id: String,
    pub name: String,
    pub rank: u8,
    pub banner_before: Option<String>,
    pub banner_after: Option<String>,
    pub result_before: Option<Outcome>,
    pub result_after: Option<Outcome>,
    pub pity_before: Option<u32>,
    pub pity_after: Option<u32>,
    pub shown_before: Shown,
    pub shown_after: Shown,
    pub reasons: Vec<Reason>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct AccountImpact {
    pub game: Game,
    pub uid: String,
    pub nickname: String,
    pub pulls: u64,
    pub affected: u64,
    /// How many of the affected pulls are kept in `Impact::pulls`.
    pub listed: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Impact {
    pub current_version: u64,
    pub staged_version: u64,
    /// Changes when the saved pulls or either release changes; Apply checks it.
    pub fingerprint: String,
    pub accounts: Vec<AccountImpact>,
    pub total_affected: u64,
    /// Affected pulls beyond the cap, counted but not listed.
    pub not_listed: u64,
    /// Account by account, oldest pull first.
    pub pulls: Vec<AffectedPull>,
}

/// What the comparison depends on, in short: the two release versions and the state of every account. Any write to an
/// account changes its stamp, so a pull that was only filled in is noticed as well as a new one.
pub fn fingerprint(db: &Db, current: u64, staged: u64) -> Result<String, AppError> {
    use std::fmt::Write;
    let text = format!("{current}>{staged}|{:?}", db.stamps()?);
    let hash = digest::digest(&digest::SHA256, text.as_bytes());
    Ok(hash.as_ref().iter().fold(String::new(), |mut hex, b| {
        let _ = write!(hex, "{b:02x}");
        hex
    }))
}

fn result_label(result: Option<Outcome>) -> &'static str {
    match result {
        Some(Outcome::Win) => "won",
        Some(Outcome::Loss) => "lost",
        Some(Outcome::Guaranteed) => "guaranteed",
        None => "not tracked",
    }
}

/// Change log entries of `scope` for `game` that name one of `ids`. A grouped entry names only
/// some of what it covers, so when nothing names the pull the entries of that scope and game that
/// can matter are given instead.
fn linked(changes: &[ChangeEntry], game: &str, scope: ChangeScope, ids: &[&str]) -> Vec<String> {
    let of_scope = || {
        changes
            .iter()
            .filter(move |c| c.game == game && c.scope == scope)
    };
    let named: Vec<String> = of_scope()
        .filter(|c| c.ids.iter().any(|id| ids.contains(&id.as_str())))
        .map(|c| c.id.clone())
        .collect();
    if !named.is_empty() {
        return named;
    }
    of_scope()
        .filter(|c| c.severity != Severity::Info)
        .map(|c| c.id.clone())
        .take(5)
        .collect()
}

fn reasons(
    pull: &AnalysedPull,
    item_id: &str,
    game: Game,
    before: &Facts<'_>,
    after: &Facts<'_>,
    changes: &[ChangeEntry],
) -> Vec<Reason> {
    let mut out = Vec::new();
    let game_id = game.as_str();
    let banner_ids: Vec<&str> = [before.banner, after.banner]
        .into_iter()
        .flatten()
        .map(|(id, _)| id)
        .collect();
    if before.banner != after.banner {
        let text = match (before.banner, after.banner) {
            (None, Some((_, to))) => {
                format!(
                    "The banner list now places this pull on “{to}”. Before, it could not be placed."
                )
            }
            (Some((_, from)), None) => format!(
                "The banner list no longer places this pull on a banner. It was on “{from}”."
            ),
            (Some((_, from)), Some((_, to))) => {
                format!("The banner list moves this pull from “{from}” to “{to}”.")
            }
            (None, None) => unreachable!("equal banners are not a difference"),
        };
        out.push(Reason {
            text,
            change_ids: linked(changes, game_id, ChangeScope::Banners, &banner_ids),
        });
    }
    if before.result != after.result {
        let key = pull.pool.map_or("", |pool| pool.as_str());
        let mut ids = banner_ids.clone();
        ids.push(item_id);
        let mut change_ids = linked(changes, game_id, ChangeScope::Rules, &[key, item_id]);
        for id in linked(changes, game_id, ChangeScope::Banners, &ids) {
            if !change_ids.contains(&id) {
                change_ids.push(id);
            }
        }
        out.push(Reason {
            text: format!(
                "Its result changes from {} to {}, because the featured items or the pity rules changed.",
                result_label(before.result),
                result_label(after.result)
            ),
            change_ids,
        });
    }
    if before.pity != after.pity {
        let show = |p: Option<u32>| p.map_or("none".to_string(), |p| p.to_string());
        out.push(Reason {
            text: format!(
                "Its pity number changes from {} to {}.",
                show(before.pity),
                show(after.pity)
            ),
            change_ids: linked(changes, game_id, ChangeScope::Rules, &[]),
        });
    }
    if before.name != after.name {
        out.push(Reason {
            text: format!(
                "Its name is shown as “{}” instead of “{}”.",
                after.name, before.name
            ),
            change_ids: linked(changes, game_id, ChangeScope::Items, &[item_id]),
        });
    }
    out
}

/// How many affected pulls each account may list when `cap` is shared out as evenly as possible: an
/// account that has fewer than an equal share gets all of its own, and what it leaves unused goes to
/// the others (max-min fairness). `wants[i]` is how many pulls account `i` has to list; the result has
/// one number per account, never above what it wants, and adds up to at most `cap`.
fn fair_shares(cap: usize, wants: &[u64]) -> Vec<usize> {
    let mut by_want: Vec<usize> = (0..wants.len()).collect();
    by_want.sort_by_key(|&i| wants[i]);
    let mut shares = vec![0; wants.len()];
    let mut left = cap;
    for (done, &i) in by_want.iter().enumerate() {
        let equal = left / (wants.len() - done);
        let share = usize::try_from(wants[i]).unwrap_or(usize::MAX).min(equal);
        shares[i] = share;
        left -= share;
    }
    shares
}

/// Compares every pull of one account under `now` and `next`: how many differ, and the first `quota`
/// of them (oldest first) with their explanations.
fn compare_account(
    account: SavedAccount,
    uid: &str,
    now: Data<'_>,
    next: Data<'_>,
    changes: &[ChangeEntry],
    quota: usize,
) -> (u64, Vec<AffectedPull>) {
    let game = account.game;
    let before = now.read(account.clone());
    let after = next.read(account);
    let mut affected = 0u64;
    let mut listed = Vec::new();
    for (was_pull, will_pull) in before.pulls.iter().zip(&after.pulls) {
        let (was, will) = (Facts::of(&before, was_pull), Facts::of(&after, will_pull));
        if was == will {
            continue;
        }
        affected += 1;
        if listed.len() >= quota {
            continue;
        }
        let item = &after.items[will_pull.item];
        listed.push(AffectedPull {
            game,
            uid: uid.into(),
            pull_id: will_pull.id.clone(),
            time: will_pull.time.clone(),
            item_id: item.item_id.clone(),
            name: item.name.clone(),
            rank: item.rank,
            banner_before: was.banner.map(|(_, name)| name.into()),
            banner_after: will.banner.map(|(_, name)| name.into()),
            result_before: was.result,
            result_after: will.result,
            pity_before: was.pity,
            pity_after: will.pity,
            shown_before: was.shown(),
            shown_after: will.shown(),
            reasons: reasons(will_pull, &item.item_id, game, &was, &will, changes),
        });
    }
    (affected, listed)
}

/// Compares every saved pull under `now` and `next`. `changes` is the staged release's change
/// log, used to explain each difference. At most `cap` affected pulls are listed over all accounts,
/// shared out fairly between them (see `fair_shares`); the rest are counted. Memory is bounded by the
/// largest account plus the cap, not by the whole history.
///
/// Each account is first listed with an equal share of the cap. Only when some account has more than
/// that, and another leaves room unused, is the first one worked out again with its larger share.
pub fn compute(
    db: &Db,
    now: Data<'_>,
    next: Data<'_>,
    changes: &[ChangeEntry],
    cap: usize,
) -> Result<Impact, AppError> {
    struct Row {
        account: Account,
        pulls: u64,
        affected: u64,
        listed: Vec<AffectedPull>,
    }
    // Taken before anything is read: a pull saved while this runs must make the result look out of date.
    let fingerprint = fingerprint(db, now.version, next.version)?;
    let known = db.list_accounts()?;
    let equal = cap / known.len().max(1);
    let mut rows = Vec::with_capacity(known.len());
    for account in known {
        let Some(saved) = db.load(account.game, &account.uid)? else {
            continue; // deleted while this runs
        };
        let pulls = saved.pulls.len() as u64;
        let (affected, listed) = compare_account(saved, &account.uid, now, next, changes, equal);
        rows.push(Row {
            account,
            pulls,
            affected,
            listed,
        });
    }
    let wants: Vec<u64> = rows.iter().map(|r| r.affected).collect();
    for (row, share) in rows.iter_mut().zip(fair_shares(cap, &wants)) {
        if share > row.listed.len()
            && let Some(saved) = db.load(row.account.game, &row.account.uid)?
        {
            row.listed = compare_account(saved, &row.account.uid, now, next, changes, share).1;
        }
    }
    let total: u64 = rows.iter().map(|r| r.affected).sum();
    let listed_count: u64 = rows.iter().map(|r| r.listed.len() as u64).sum();
    let mut accounts = Vec::with_capacity(rows.len());
    let mut pulls = Vec::new();
    for row in rows {
        accounts.push(AccountImpact {
            game: row.account.game,
            uid: row.account.uid,
            nickname: row.account.nickname,
            pulls: row.pulls,
            affected: row.affected,
            listed: row.listed.len() as u64,
        });
        pulls.extend(row.listed);
    }
    Ok(Impact {
        current_version: now.version,
        staged_version: next.version,
        fingerprint,
        accounts,
        total_affected: total,
        not_listed: total.saturating_sub(listed_count),
        pulls,
    })
}

impl Impact {
    /// A page of the affected pulls of one account.
    pub fn page(&self, game: Game, uid: &str, offset: usize, limit: usize) -> Vec<AffectedPull> {
        self.pulls
            .iter()
            .filter(|p| p.game == game && p.uid == uid)
            .skip(offset)
            .take(limit)
            .cloned()
            .collect()
    }

    pub fn affected_accounts(&self) -> u32 {
        u32::try_from(self.accounts.iter().filter(|a| a.affected > 0).count()).unwrap_or(u32::MAX)
    }
}

#[cfg(test)]
mod tests;
