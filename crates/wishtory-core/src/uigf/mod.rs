//! Wish histories as files: UIGF v4.x import and export, the older UIGF v2/v3 (Genshin) and SRGF v1.0 (Star Rail),
//! and Paimon.moe's own backup. Text in, text out: where the files lie is `ops.rs`' business.

mod export;
mod import;
mod paimon;
#[cfg(test)]
mod tests;

pub use export::{export, export_backup, restore_backup_extras};
pub use import::import;
pub use paimon::stable_id as paimon_stable_id;

use serde::{Deserialize, Serialize};
use serde_json::Value;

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
