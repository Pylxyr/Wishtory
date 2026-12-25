//! Wish histories as files: UIGF v4.x import and export, the older UIGF v2/v3 (Genshin) and SRGF v1.0 (Star Rail),
//! and Paimon.moe's own backup. Text in, text out: where the files lie is `ops.rs`' business.

mod coverage;
mod export;
mod import;
mod paimon;
#[cfg(test)]
mod tests;

pub use export::{export, export_backup};
pub use import::import;

use crate::{
    clock,
    db::Saved,
    identity::Names,
    models::{Game, shared_wish_type},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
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
    /// Pulls the file does not have, because Paimon.moe does not know their item. Always 0 in the other formats.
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

const YEAR: i64 = 365 * 86_400;

/// Whether a pull can have been made at this time. The first of the three games opened in September 2020. The clock of
/// this PC may be years behind, so the day the game catalog was made counts as well: every build brings one, and it is
/// only ever replaced by a newer one.
fn is_possible(time: &str, names: &Names) -> bool {
    let made = clock::read(&names.catalog().generated_at, 0).and_then(|time| clock::parse(&time));
    let latest = clock::utc_now().max(made.unwrap_or(0)) + YEAR;
    time >= "2020-01-01 00:00:00" && clock::parse(time).is_some_and(|at| at <= latest)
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
            "the game's own history of the same moment is complete and does not have them.",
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

/// The text of a field that some tools write as a number.
fn text_of(row: &Value, key: &str) -> String {
    match row.get(key) {
        Some(Value::String(s)) => s.trim().to_owned(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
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
