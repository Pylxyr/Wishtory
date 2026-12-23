//! Writing UIGF and SRGF files, and the nicknames a cloud backup carries on top.

use super::{ExportFormat, normalize_lang, paimon};
use crate::{
    catalog::Catalog,
    clock,
    db::Db,
    error::AppError,
    models::{Account, Game, Pull, is_rerun_gacha_type, shared_wish_type},
};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};

const APP_NAME: &str = "Wishtory";
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const UIGF_VERSION: &str = "v4.2";

/// Writes the chosen accounts (all when `game` and `uid` are `None`). Every format but UIGF v4 holds exactly one.
pub fn export(
    db: &Db,
    format: ExportFormat,
    game: Option<Game>,
    uid: Option<&str>,
) -> Result<String, AppError> {
    let mut accounts = db.list_accounts()?;
    accounts.retain(|a| game.is_none_or(|g| g == a.game) && uid.is_none_or(|u| u == a.uid));
    if accounts.is_empty() {
        return Err(AppError::Format(
            "there is nothing to export yet. Refresh a game or import a file first".into(),
        ));
    }
    let only = |wanted: Game, name: &str| match accounts.as_slice() {
        [account] if account.game == wanted => Ok(account),
        _ => Err(AppError::Format(format!(
            "{name} holds exactly one {} account. Choose one, then export again",
            wanted.display()
        ))),
    };
    match format {
        ExportFormat::Uigf4 => uigf4(db, &accounts),
        ExportFormat::Uigf3 => uigf3(db, only(Game::Hk4e, "UIGF v3")?),
        ExportFormat::Srgf1 => srgf1(db, only(Game::Hkrpg, "SRGF")?),
        ExportFormat::Paimon => paimon::write(db, only(Game::Hk4e, "A Paimon.moe file")?),
    }
}

fn uigf4(db: &Db, accounts: &[Account]) -> Result<String, AppError> {
    let mut root = Map::new();
    root.insert(
        "info".into(),
        json!({
            "export_timestamp": clock::utc_now(), "export_app": APP_NAME,
            "export_app_version": APP_VERSION, "version": UIGF_VERSION
        }),
    );
    let mut by_game = BTreeMap::<&str, Vec<Value>>::new();
    for account in accounts {
        let pulls = db.pulls_for(account.game.as_str(), &account.uid)?;
        let list: Vec<Value> = pulls.iter().map(|p| row(account.game, p)).collect();
        let uid = account
            .uid
            .parse::<u64>()
            .map_or_else(|_| Value::from(account.uid.clone()), Value::from);
        by_game.entry(account.game.as_str()).or_default().push(
            json!({ "uid": uid, "timezone": account.timezone, "lang": lang_of(&pulls), "list": list }),
        );
    }
    for (game, entries) in by_game {
        root.insert(game.into(), Value::Array(entries));
    }
    Ok(serde_json::to_string_pretty(&Value::Object(root))?)
}

fn uigf3(db: &Db, account: &Account) -> Result<String, AppError> {
    let pulls = db.pulls_for(account.game.as_str(), &account.uid)?;
    let now = clock::utc_now();
    let info = json!({
        "uid": account.uid, "lang": lang_of(&pulls), "export_time": clock::format(now), "export_timestamp": now,
        "export_app": APP_NAME, "export_app_version": APP_VERSION,
        "uigf_version": "v3.0", "region_time_zone": account.timezone
    });
    let list: Vec<Value> = pulls.iter().map(|p| row(account.game, p)).collect();
    Ok(serde_json::to_string_pretty(
        &json!({ "info": info, "list": list }),
    )?)
}

fn srgf1(db: &Db, account: &Account) -> Result<String, AppError> {
    let pulls = db.pulls_for(account.game.as_str(), &account.uid)?;
    let info = json!({
        "uid": account.uid, "lang": lang_of(&pulls), "region_time_zone": account.timezone,
        "export_timestamp": clock::utc_now(),
        "export_app": APP_NAME, "export_app_version": APP_VERSION, "srgf_version": "v1.0"
    });
    let list: Vec<Value> = pulls.iter().map(|p| row(account.game, p)).collect();
    Ok(serde_json::to_string_pretty(
        &json!({ "info": info, "list": list }),
    )?)
}

fn row(game: Game, pull: &Pull) -> Value {
    let shared = shared_wish_type(game.as_str(), &pull.gacha_type);
    // An unknown item may only have the key another tool gave it, which is not a HoYoverse id.
    let is_id = pull.item_id.bytes().all(|b| b.is_ascii_digit());
    // The other games write 3, 4 and 5; Zenless calls the same ranks 2, 3 and 4.
    let rank = if game == Game::Nap {
        pull.rank_type.saturating_sub(1)
    } else {
        pull.rank_type
    };
    let mut row = json!({
        "gacha_type": if game == Game::Nap { shared } else { pull.gacha_type.as_str() },
        "item_id": if is_id { pull.item_id.as_str() } else { "" }, "count": pull.count.to_string(),
        "time": pull.time, "name": pull.name, "item_type": pull.item_type,
        "rank_type": rank.to_string(), "id": pull.id
    });
    let mut add = |key: &str, value: &str| {
        if let Some(fields) = row.as_object_mut() {
            fields.insert(key.into(), Value::from(value));
        }
    };
    if game == Game::Hk4e {
        add("uigf_gacha_type", shared);
    } else {
        add("gacha_id", &pull.gacha_id);
        if is_rerun_gacha_type(game.as_str(), &pull.gacha_type) {
            // Other tools ignore this; Wishtory uses it to restore the channel on import.
            add("wishtory_gacha_type", &pull.gacha_type);
        }
    }
    row
}

/// The language most of the names are in: English for every item the catalog knows.
fn lang_of(pulls: &[Pull]) -> String {
    let mut counts = HashMap::<&str, usize>::new();
    for pull in pulls.iter().filter(|p| !p.lang.is_empty()) {
        *counts.entry(&pull.lang).or_default() += 1;
    }
    counts
        .into_iter()
        .max_by_key(|(lang, count)| (*count, *lang))
        .map_or_else(|| "en-us".into(), |(lang, _)| normalize_lang(lang))
}

/// The key under which a cloud backup keeps what UIGF has no place for. Only Wishtory reads it (the backup is
/// encrypted for it alone); every standard export stays plain UIGF.
pub const BACKUP_SECTION: &str = "wishtory";

/// More than any real set of accounts; a backup that claims more is read no further.
const MAX_BACKUP_NICKNAMES: usize = 500;

/// The UIGF v4 export plus a `wishtory` section holding the nicknames, for cloud backups. The catalog is the one the
/// history was saved with, so the argument only remains for the callers in `cloud`.
pub fn export_backup(db: &Db, _catalog: &Catalog) -> Result<String, AppError> {
    let text = export(db, ExportFormat::Uigf4, None, None)?;
    let nicknames: Vec<Value> = db
        .list_accounts()?
        .into_iter()
        .filter(|a| !a.nickname.is_empty())
        .map(|a| json!({ "game": a.game.as_str(), "uid": a.uid, "nickname": a.nickname }))
        .collect();
    if nicknames.is_empty() {
        return Ok(text);
    }
    let mut root: Map<String, Value> = serde_json::from_str(&text)?;
    root.insert(BACKUP_SECTION.into(), json!({ "nicknames": nicknames }));
    Ok(serde_json::to_string_pretty(&Value::Object(root))?)
}

#[derive(Deserialize)]
struct BackupExtras {
    #[serde(default)]
    wishtory: Option<BackupSection>,
}

#[derive(Deserialize)]
struct BackupSection {
    #[serde(default)]
    nicknames: Vec<BackupNickname>,
}

#[derive(Deserialize)]
struct BackupNickname {
    game: String,
    uid: String,
    nickname: String,
}

/// Applies the `wishtory` section of a restored backup and returns how many nicknames it set. A nickname only
/// goes to a saved account that has none, so a restore never replaces what the person chose here, and each is
/// checked like any other. Text that is not a backup, or has no such section, is not an error.
pub fn restore_backup_extras(db: &Db, text: &str) -> Result<usize, AppError> {
    let Ok(BackupExtras {
        wishtory: Some(section),
    }) = serde_json::from_str::<BackupExtras>(text)
    else {
        return Ok(0);
    };
    let mut applied = 0;
    for n in section.nicknames.into_iter().take(MAX_BACKUP_NICKNAMES) {
        if let Some(game) = Game::parse(&n.game)
            && db.fill_nickname(game, &n.uid, &n.nickname)?
        {
            applied += 1;
        }
    }
    Ok(applied)
}
