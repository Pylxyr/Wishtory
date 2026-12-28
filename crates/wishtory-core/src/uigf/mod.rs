//! Wish histories as files: UIGF v4.x import and export, the older UIGF v2/v3 (Genshin) and SRGF v1.0 (Star Rail),
//! and Paimon.moe's own backup. Text in, text out: where the files lie is `ops.rs`' business.

mod coverage;
mod export;
mod import;
mod paimon;
mod part;
#[cfg(test)]
pub(crate) mod tests;

pub use export::{export, export_backup, is_counted};
pub use import::import;
#[cfg(test)]
pub(crate) use import::large::import_large;
pub(crate) use import::{
    large::{WINDOW as MAX_IMPORT_BYTES, read_large},
    read_text,
};

use crate::{
    analysis::Proof,
    clock,
    db::{Db, Saved},
    error::AppError,
    identity::{Item, Names},
    models::{Game, shared_wish_type},
};
use serde::{Deserialize, Serialize};
use std::{cmp::Ordering, collections::HashMap};

const LANGS: [&str; 15] = [
    "de-de", "en-us", "es-es", "fr-fr", "id-id", "it-it", "ja-jp", "ko-kr", "pt-pt", "ru-ru",
    "th-th", "tr-tr", "vi-vn", "zh-cn", "zh-tw",
];

/// What an export is written as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum ExportFormat {
    /// UIGF v4.x: every game, any selection of accounts.
    Uigf4,
    /// UIGF v3.0 (Genshin), exactly one account.
    Uigf3,
    /// SRGF v1.0 (Star Rail), exactly one account.
    Srgf1,
    /// Paimon.moe's local-data backup (Genshin), exactly one account.
    Paimon,
}

/// What a written file holds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ExportSummary {
    pub pulls: usize,
    /// Pulls the file does not have: Paimon.moe does not know their item, or they may be another pull once more, which its
    /// format cannot say. Always 0 in the other formats.
    pub left_out: usize,
}

#[derive(Debug, Clone, Default, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ImportSummary {
    pub format: String,
    /// Accounts of the file that had at least one usable pull.
    pub accounts: usize,
    pub added: usize,
    pub skipped: usize,
    /// What the person should know about pulls that were left out or could not be read in full.
    pub warnings: Vec<String>,
    /// The history as it was before; null when the file changed nothing. `undo_import` takes it as long as nothing else is
    /// saved after the import, and after that it is among the safety copies.
    pub safety_copy_id: Option<String>,
}

/// The name this app has in its own files.
const APP_NAME: &str = "Wishtory";

const DAY: i64 = 86_400;

/// Why a time in a file is not that of a pull.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Impossible {
    Never,
    NotYet,
}

/// The times that the pulls of a file can have.
#[derive(Debug, Clone, Copy)]
struct Possible {
    latest: i64,
}

impl Possible {
    /// The clock of this PC may be years behind, and nothing here can put it right. So every other moment counts too that
    /// has certainly come: the one the game catalog was made at (every build brings one, and it is only replaced by a
    /// newer one), the ones the servers of the games have named, and the one the file says it was written at.
    fn new(db: &Db, names: &Names, written: Option<i64>) -> Result<Self, AppError> {
        Ok(Self::at(
            names,
            written.into_iter().chain(db.newest_moment()?),
        ))
    }

    fn at(names: &Names, known: impl Iterator<Item = i64>) -> Self {
        let made = clock::read(&names.catalog().generated_at, 0);
        let made = made.and_then(|time| clock::parse(&time));
        let now = known.chain(made).fold(clock::utc_now(), i64::max);
        // The clocks of the servers differ, and so do those of two PCs.
        Self {
            latest: now.saturating_add(2 * DAY),
        }
    }

    /// The first of the three games opened in September 2020.
    fn check(self, time: &str) -> Result<(), Impossible> {
        let at = clock::parse(time).filter(|_| time >= "2020-01-01 00:00:00");
        match at {
            None => Err(Impossible::Never),
            Some(at) if at > self.latest => Err(Impossible::NotYet),
            Some(_) => Ok(()),
        }
    }
}

const NAMED_ITEMS: usize = 3;

/// Show a few distinct examples and how many other names the file had. Keep
/// long names intact in the history and shorten them only here.
fn item_examples<'a>(names: impl Iterator<Item = &'a str>, total: usize) -> String {
    let examples: Vec<_> = names
        .take(NAMED_ITEMS)
        .map(|name| {
            let mut chars = name.chars();
            let mut shown: String = chars.by_ref().take(48).collect();
            if chars.next().is_some() {
                shown.push('…');
            }
            // An older saved name may predate the file checks.
            crate::nickname::visible(&shown)
        })
        .collect();
    let mut names = examples.join(", ");
    if total > NAMED_ITEMS {
        names = format!("{names} and {} more", total - NAMED_ITEMS);
    }
    names
}

impl ImportSummary {
    /// Counts pulls that are not saved, and says why.
    fn leave_out(&mut self, count: usize, uid: &str, why: &str) {
        self.skipped += count;
        if count > 0 {
            self.warnings
                .push(format!("{} of UID {uid} left out: {why}", pulls(count)));
        }
    }

    /// The same for pulls with these times, which have not come yet.
    fn not_yet(&mut self, times: &[String], uid: &str) {
        if let Some(first) = times.iter().min() {
            let day = first.get(..10).unwrap_or(first);
            let why = format!(
                "dated {day} or later, and that has not come yet. If the clock of this PC is wrong, put it right and import the file again."
            );
            self.leave_out(times.len(), uid, &why);
        }
    }

    /// Says of which items nobody knows yet how rare they are.
    fn without_rarity(&mut self, items: &[(Item, usize)], uid: &str) {
        if items.is_empty() {
            return;
        }
        let count: usize = items.iter().map(|(_, pulls)| pulls).sum();
        let mut names: Vec<&str> = (items.iter())
            .map(|(item, _)| {
                [&item.name, &item.item_id]
                    .into_iter()
                    .find(|s| !s.is_empty())
            })
            .map(|name| name.map_or("an item without a name", String::as_str))
            .collect();
        names.sort_unstable();
        names.dedup();
        let names = item_examples(names.iter().copied(), names.len());
        self.warnings.push(format!(
            "{} of UID {uid} saved, but neither the file nor the game catalog says how rare the item is: {names}. The counters begin again after such a pull, until a refresh or a newer catalog says it.",
            pulls(count)
        ));
    }

    /// Says that pulls are missing where the saved ones show it.
    fn has_a_hole(&mut self, uid: &str, wish: &str, proof: Proof, last: &str) {
        self.warnings.push(match proof {
            Proof::TooLong { count, rank } => format!(
                "UID {uid} has {count} pulls of the {wish} in a row without a {rank}★, up to {last}. The game never gives that many, so pulls are missing there, and the counters begin again. A file that has them fills the gap."
            ),
            Proof::LostTwice => format!(
                "UID {uid} lost two 5★ of the {wish} in a row, the second one at {last}. After a lost one the game always gives the featured one, so pulls are missing between them, and the counters begin again. A file that has them fills the gap."
            ),
        });
    }

    /// Says that pulls may be of a channel that other apps have no number for.
    fn maybe_of_a_rerun(&mut self, uid: &str, count: usize) {
        if count > 0 {
            self.warnings.push(format!(
                "{} of UID {uid} may be from the Rescreening or Reverberation channel, which was open at the time. Files of other apps do not say so, and these channels have counters of their own. They were counted for the ordinary channel. A refresh puts right the ones the game still lists.",
                pulls(count)
            ));
        }
    }

    /// Says that an older version had left out pulls that its file still shows.
    fn brought_back(&mut self, count: usize, uid: &str) {
        if count > 0 {
            self.warnings.push(format!(
                "An older Wishtory had left out {} of UID {uid}, because another pull had the same id. The file still shows which items they were, so they are back.",
                pulls(count)
            ));
        }
    }

    /// Counts what became of the pulls of an account.
    fn saved(&mut self, uid: &str, saved: &Saved) {
        self.added += saved.added.len();
        self.leave_out(
            saved.listed_twice,
            uid,
            "the file has the same pull more than once. It was saved once.",
        );
        self.leave_out(
            saved.not_in_the_games_list,
            uid,
            "the game has told all pulls of the same moment, and these are not among them.",
        );
        self.leave_out(
            saved.contradicting,
            uid,
            "another item is already saved under the same id of the game. The saved one stays.",
        );
        self.leave_out(
            saved.too_many_in_a_second,
            uid,
            "no game lets anyone make that many pulls in one second.",
        );
        if saved.maybe_twice > 0 {
            self.warnings.push(format!(
                "{} of UID {uid} may be saved twice: for some seconds there are more pulls than one ten-pull has, and nothing shows which are copies. All of them were kept.",
                pulls(saved.maybe_twice)
            ));
        }
        if saved.doubts > 0 {
            self.warnings.push(format!(
                "{} of UID {uid} may be a pull that is saved already: no source has the whole ten-pull, so nothing shows it. They are kept and marked in the history, and count in no number until a source has all ten.",
                pulls(saved.doubts)
            ));
        }
    }
}

/// Whether a list has its newest pulls first, by which way most of its times go; `None` when nothing in it shows that.
/// Takes the wish and the time of each pull. The first and the last time of the list do not tell, because some tools
/// write one wish after the other. Where the wishes alone say nothing, the two wishes of one pool do together.
fn is_newest_first<'a>(
    game: Game,
    pulls: impl Iterator<Item = (&'a str, &'a str)>,
) -> Option<bool> {
    let (mut wishes, mut pools) = (HashMap::new(), HashMap::new());
    let (mut of_wishes, mut of_pools) = (0i64, 0i64);
    let step = |last: Option<&str>, time: &str| match last.map(|last| time.cmp(last)) {
        Some(Ordering::Greater) => 1,
        Some(Ordering::Less) => -1,
        Some(Ordering::Equal) | None => 0,
    };
    for (wish, time) in pulls {
        of_wishes += step(wishes.insert(wish, time), time);
        let pool = shared_wish_type(game.as_str(), wish);
        of_pools += step(pools.insert(pool, time), time);
    }
    match (of_wishes, of_pools).cmp(&(0, 0)) {
        Ordering::Less => Some(true),
        Ordering::Equal => None,
        Ordering::Greater => Some(false),
    }
}

/// UIGF restricts `lang` to a fixed list; map anything else onto it.
fn normalize_lang(lang: &str) -> String {
    let lang = lang.trim().to_ascii_lowercase().replace('_', "-");
    if LANGS.contains(&lang.as_str()) {
        return lang;
    }
    let prefix = lang.split('-').next().unwrap_or("");
    LANGS
        .iter()
        .find(|known| known.split('-').next() == Some(prefix))
        .map_or("en-us", |known| *known)
        .to_owned()
}

/// "1 pull" or "12 pulls".
fn pulls(count: usize) -> String {
    if count == 1 {
        "1 pull".into()
    } else {
        format!("{count} pulls")
    }
}
