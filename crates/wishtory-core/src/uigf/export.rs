//! Writing UIGF and SRGF files, and the nicknames a cloud backup carries on top.

use super::{APP_NAME, ExportFormat, ExportSummary, coverage, normalize_lang, paimon, part::Part};
use crate::{
    catalog::Catalog,
    clock,
    db::{Db, Nickname, Note},
    error::AppError,
    models::{Account, Game, Pull, is_rerun_gacha_type, shared_wish_type},
};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const UIGF_VERSION: &str = "v4.2";
/// What our own fields say about a rarity that no source has stated, about an id that looks rounded and is not, and about
/// a pull that may be another one once more.
pub const RANK_IS_WORKED_OUT: &str = "worked out";
pub const ID_IS_WHOLE: &str = "whole";
pub const MAYBE_TWICE: &str = "maybe twice";
pub const IS_PROVEN: &str = "proven";

/// Whether a row of our own file counts as a pull, and is not one that may be another pull once more.
pub fn is_counted(row: &Value) -> bool {
    row.get("wishtory_pull")
        .is_none_or(|said| said != MAYBE_TWICE)
}

/// Writes the chosen accounts (all when `game` and `uid` are `None`), and says what the file holds. Every format but
/// UIGF v4 holds exactly one account.
pub fn export(
    db: &Db,
    format: ExportFormat,
    game: Option<Game>,
    uid: Option<&str>,
) -> Result<(String, ExportSummary), AppError> {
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

type Exported = Result<(String, ExportSummary), AppError>;

/// The pulls of an account as rows of a file, together with the fields that belong to all of them.
fn rows_of(
    db: &Db,
    account: &Account,
    summary: &mut ExportSummary,
) -> Result<(Value, Value), AppError> {
    // Read before the pulls: when a refresh finishes in between, the file promises too little and not too much.
    let coverage = db.coverage(account.game, &account.uid)?;
    let answers = db.answers(account.game, &account.uid)?;
    let pulls = db.pulls_for(account.game.as_str(), &account.uid)?;
    let lang = lang_of(&pulls);
    let mut fields = json!({ "uid": account.uid, "lang": lang });
    coverage::write(&mut fields, &coverage, &pulls);
    coverage::write_answers(&mut fields, &answers);
    summary.pulls += pulls.len();
    let notes = db.notes_for(account.game, &account.uid)?;
    let note_of = |pull: &Pull| notes.get(&pull.id).copied().unwrap_or_default();
    let list: Vec<Value> = pulls
        .iter()
        .map(|pull| row(account.game, pull, &lang, note_of(pull)))
        .collect();
    Ok((fields, Value::Array(list)))
}

/// Adds the fields of `more` to an object.
fn with(mut object: Value, more: Value) -> Value {
    if let (Some(fields), Value::Object(more)) = (object.as_object_mut(), more) {
        fields.extend(more);
    }
    object
}

fn uigf4(db: &Db, accounts: &[Account]) -> Exported {
    let mut summary = ExportSummary::default();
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
        let (fields, list) = rows_of(db, account, &mut summary)?;
        // A number, unless that would not be the same UID any more.
        let uid = account
            .uid
            .parse::<u64>()
            .ok()
            .filter(|number| number.to_string() == account.uid)
            .map_or_else(|| Value::from(account.uid.clone()), Value::from);
        by_game.entry(account.game.as_str()).or_default().push(with(
            fields,
            json!({ "uid": uid, "timezone": account.timezone, "list": list }),
        ));
    }
    for (game, entries) in by_game {
        root.insert(game.into(), Value::Array(entries));
    }
    Ok((serde_json::to_string_pretty(&Value::Object(root))?, summary))
}

fn uigf3(db: &Db, account: &Account) -> Exported {
    let now = clock::utc_now();
    one_account(
        db,
        account,
        json!({ "export_time": clock::format(now), "export_timestamp": now, "uigf_version": "v3.0" }),
    )
}

fn srgf1(db: &Db, account: &Account) -> Exported {
    one_account(
        db,
        account,
        json!({ "export_timestamp": clock::utc_now(), "srgf_version": "v1.0" }),
    )
}

fn one_account(db: &Db, account: &Account, format: Value) -> Exported {
    let mut summary = ExportSummary::default();
    let (fields, list) = rows_of(db, account, &mut summary)?;
    let info = with(
        with(fields, format),
        json!({
            "region_time_zone": account.timezone,
            "export_app": APP_NAME, "export_app_version": APP_VERSION
        }),
    );
    let text = serde_json::to_string_pretty(&json!({ "info": info, "list": list }))?;
    Ok((text, summary))
}

fn row(game: Game, pull: &Pull, account_lang: &str, note: Note) -> Value {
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
        "time": pull.time, "name": pull.name, "item_type": pull.item_type, "id": pull.id
    });
    let mut add = |key: &str, value: &str| {
        if let Some(fields) = row.as_object_mut() {
            fields.insert(key.into(), Value::from(value));
        }
    };
    // Not when nobody knows it: every format can do without it.
    if rank > 0 {
        add("rank_type", &rank.to_string());
    }
    // Other tools ignore the fields of our own; an import of our own file is then the same history again.
    if !is_id {
        add("wishtory_item_id", &pull.item_id);
    }
    if !pull.lang.is_empty() && normalize_lang(&pull.lang) != account_lang {
        add("wishtory_lang", &pull.lang);
    }
    if note.rank_is_worked_out {
        add("wishtory_rank", RANK_IS_WORKED_OUT);
    }
    if note.id_is_whole {
        add("wishtory_id", ID_IS_WHOLE);
    }
    if note.maybe_twice {
        add("wishtory_pull", MAYBE_TWICE);
    } else if note.is_proven {
        add("wishtory_pull", IS_PROVEN);
    }
    if game == Game::Hk4e {
        add("uigf_gacha_type", shared);
    } else {
        add("gacha_id", &pull.gacha_id);
        // The channel as the game has it, where the number above can mean two.
        if note.channel_is_known || is_rerun_gacha_type(game.as_str(), &pull.gacha_type) {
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
    let (text, _) = export(db, ExportFormat::Uigf4, None, None)?;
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

/// The nicknames in the `wishtory` section of a backup. A file without one, or with something else in its place, has none.
pub fn nicknames_in(section: Option<Part<'_>>) -> Vec<Nickname> {
    let list = section.and_then(|section| section.fields(&["nicknames"]).get("nicknames"));
    let rows = list.map(|list| list.items(MAX_BACKUP_NICKNAMES).0);
    let read: Option<Vec<_>> = (rows.into_iter().flatten())
        .map(|row| {
            let row = row.fields(&["game", "uid", "nickname"]);
            let text = |name| row.get(name).and_then(Part::string);
            Some((text("game")?, text("uid")?, text("nickname")?))
        })
        .collect();
    let known = read.into_iter().flatten().filter_map(|(game, uid, name)| {
        let uid = super::part::clean("uid", &uid);
        let name = super::part::clean("nickname", &name);
        if uid.is_empty() || name.is_empty() {
            return None;
        }
        Some(Nickname {
            game: Game::parse(&game)?,
            uid: uid.into(),
            nickname: name.into(),
        })
    });
    known.collect()
}
