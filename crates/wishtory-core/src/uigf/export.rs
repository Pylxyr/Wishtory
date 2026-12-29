//! Writing UIGF and SRGF files, and the nicknames a cloud backup carries on top.

use super::{
    APP_NAME, ExportFormat, ExportSummary, MAX_IMPORT_BYTES, Possible, coverage,
    import::{MAX_ACCOUNTS, MAX_PULLS, TextCount},
    normalize_lang, paimon,
    part::{Part, clean},
};
use crate::{
    catalog::Catalog,
    clock,
    db::{Db, ExportSnapshot, Nickname, Note},
    error::AppError,
    models::{Account, Game, Pull, is_rerun_gacha_type, shared_wish_type},
    pull_id::MOST_IN_A_SECOND,
};
use serde::{Serialize, Serializer};
use serde_json::{Value, json, value::RawValue};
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
    db.with_export(|db, mut accounts| {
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
            ExportFormat::Uigf4 => uigf4(db, &accounts, false),
            ExportFormat::Uigf3 => uigf3(db, only(Game::Hk4e, "UIGF v3")?),
            ExportFormat::Srgf1 => srgf1(db, only(Game::Hkrpg, "SRGF")?),
            ExportFormat::Paimon => paimon::write(db, only(Game::Hk4e, "A Paimon.moe file")?),
        }
    })
}

type Exported = Result<(String, ExportSummary), AppError>;

/// An export is useful only if a fresh history can read it. Keep this independent
/// of the name of the writer. Possible copies need a place in the file too.
pub(super) fn cannot_restore(reason: &str) -> AppError {
    AppError::Io(format!(
        "Wishtory could not make a complete copy because {reason}. Choose “Make a safety copy” to keep all accounts and nicknames on this PC. You can still export other accounts separately."
    ))
}

fn check_pulls(pulls: &[Pull], lang: &str, times: Possible) -> Result<(), AppError> {
    if pulls.len() > MAX_PULLS {
        return Err(cannot_restore("one account has over 200,000 pulls"));
    }
    let mut text = TextCount::default();
    let mut counts = HashMap::new();
    // pulls_for orders by time. Only the shared pools of this second need counters.
    for second in pulls.chunk_by(|a, b| a.time == b.time) {
        counts.clear();
        for pull in second {
            if times.check(&pull.time).is_err() {
                return Err(cannot_restore("a pull has a date that cannot be restored"));
            }
            if pull.gacha_type.is_empty()
                || [
                    ("id", &pull.id),
                    ("gacha_type", &pull.gacha_type),
                    ("gacha_id", &pull.gacha_id),
                    ("item_id", &pull.item_id),
                    ("name", &pull.name),
                    ("item_type", &pull.item_type),
                    ("lang", &pull.lang),
                ]
                .into_iter()
                .any(|(key, raw)| clean(key, raw) != raw)
            {
                return Err(cannot_restore(
                    "a saved pull has a name or identifier that cannot be read back",
                ));
            }
            let count = counts
                .entry(shared_wish_type(&pull.game, &pull.gacha_type))
                .or_insert(0);
            *count += 1;
            if *count > MOST_IN_A_SECOND {
                return Err(cannot_restore("one wish has over 500 pulls in one second"));
            }
            // All normalized language tags have the same byte length, even
            // when a row inherits the account language on the way back.
            text.count_with_language(pull, lang)
                .map_err(|_| cannot_restore("one account has over 40 MB of pull text"))?;
        }
    }
    Ok(())
}

struct Rows {
    game: Game,
    lang: String,
    pulls: Vec<Pull>,
    notes: HashMap<String, Note>,
}

// Serialize one row at a time. Keeping a JSON tree of every account costs
// several times the size of even a large multi-account export.
impl Serialize for Rows {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.pulls.iter().map(|pull| {
            let note = self.notes.get(&pull.id).copied().unwrap_or_default();
            row(self.game, pull, &self.lang, note)
        }))
    }
}

#[derive(Serialize)]
struct Entry {
    #[serde(flatten)]
    fields: Value,
    list: Rows,
}

/// The pulls of an account as rows of a file, together with the fields that belong to all of them.
fn rows_of(
    db: &ExportSnapshot<'_>,
    account: &Account,
    summary: &mut ExportSummary,
) -> Result<Entry, AppError> {
    if account.uid.is_empty() || clean("uid", &account.uid) != account.uid {
        return Err(cannot_restore(
            "a saved UID is too long or contains unsupported characters",
        ));
    }
    if !clock::ZONES.contains(&account.timezone) {
        return Err(cannot_restore("an account has an invalid time zone"));
    }
    let game = account.game;
    let uid = &account.uid;
    let coverage = db.coverage(game, uid)?;
    let answers = db.answers(game, uid)?;
    if !coverage::fits(&coverage, &answers) {
        return Err(cannot_restore(
            "one account has too many history gaps or answers",
        ));
    }
    if account.pull_count > i64::try_from(MAX_PULLS).unwrap_or(i64::MAX) {
        return Err(cannot_restore("one account has over 200,000 pulls"));
    }
    let pulls = db.pulls_for(game.as_str(), uid)?;
    let lang = lang_of(&pulls);
    check_pulls(&pulls, &lang, Possible::new(&db.names, db.newest))?;
    let mut fields = json!({ "uid": uid, "lang": lang });
    coverage::write(&mut fields, &coverage, &pulls);
    coverage::write_answers(&mut fields, &answers);
    summary.pulls += pulls.len();
    let notes = db.notes_for(game, uid)?;
    Ok(Entry {
        fields,
        list: Rows {
            game,
            lang,
            pulls,
            notes,
        },
    })
}

/// Adds the fields of `more` to an object.
fn with(mut object: Value, more: Value) -> Value {
    if let (Some(fields), Value::Object(more)) = (object.as_object_mut(), more) {
        fields.extend(more);
    }
    object
}

#[derive(Serialize)]
struct History {
    info: Value,
    #[serde(flatten)]
    games: BTreeMap<&'static str, Vec<Entry>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    wishtory: Option<Value>,
}

fn uigf4<'a>(
    db: &ExportSnapshot<'_>,
    accounts: impl IntoIterator<Item = &'a Account>,
    backup: bool,
) -> Exported {
    let mut summary = ExportSummary::default();
    let mut games = BTreeMap::<_, Vec<Entry>>::new();
    let mut nicknames = Vec::new();
    for account in accounts {
        let entries = games.entry(account.game.as_str()).or_default();
        if entries.len() == MAX_ACCOUNTS {
            return Err(cannot_restore("there are over 1,000 accounts for one game"));
        }
        let mut entry = rows_of(db, account, &mut summary)?;
        // A number, unless that would not be the same UID any more.
        if let Ok(number) = account.uid.parse::<u64>()
            && number.to_string() == account.uid
        {
            entry.fields["uid"] = Value::from(number);
        }
        entry.fields["timezone"] = Value::from(account.timezone);
        entries.push(entry);
        if backup && !account.nickname.is_empty() {
            if nicknames.len() == MAX_BACKUP_NICKNAMES
                || clean("nickname", &account.nickname) != account.nickname
            {
                return Err(AppError::Io("The backup cannot restore all the nicknames. Check for unsupported characters or more than 500 nicknames. Choose “Make a safety copy” to keep all accounts and nicknames on this PC.".into()));
            }
            nicknames.push(json!({ "game": account.game.as_str(), "uid": account.uid, "nickname": account.nickname }));
        }
    }
    let history = History {
        info: json!({
            "export_timestamp": clock::utc_now(), "export_app": APP_NAME,
            "export_app_version": APP_VERSION, "version": UIGF_VERSION
        }),
        games,
        wishtory: (!nicknames.is_empty()).then(|| json!({ "nicknames": nicknames })),
    };
    if !backup {
        let text = serde_json::to_string_pretty(&history)?;
        // A newline and four spaces separate the comma from the next account.
        if !oversized_entry(&text, 5)? {
            return Ok((text, summary));
        }
    }
    // Leave room for the history rather than whitespace in the restore window.
    let text = serde_json::to_string(&history)?;
    if oversized_entry(&text, 0)? {
        return Err(cannot_restore("one account takes over 128 MB"));
    }
    Ok((text, summary))
}

/// Files larger than the ordinary window are indexed by account. Include
/// the comma and whitespace before each entry in the indexed reader's budget.
fn oversized_entry(text: &str, indent: u64) -> Result<bool, AppError> {
    if text.len() as u64 <= MAX_IMPORT_BYTES {
        return Ok(false);
    }
    let root: HashMap<&str, &RawValue> = serde_json::from_str(text)?;
    for game in Game::ALL {
        if let Some(list) = root.get(game.as_str()) {
            let entries: Vec<&RawValue> = serde_json::from_str(list.get())?;
            if entries
                .iter()
                .any(|entry| entry.get().len() as u64 + indent > MAX_IMPORT_BYTES)
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn uigf3(db: &ExportSnapshot<'_>, account: &Account) -> Exported {
    let now = clock::utc_now();
    one_account(
        db,
        account,
        json!({ "export_time": clock::format(now), "export_timestamp": now, "uigf_version": "v3.0" }),
    )
}

fn srgf1(db: &ExportSnapshot<'_>, account: &Account) -> Exported {
    one_account(
        db,
        account,
        json!({ "export_timestamp": clock::utc_now(), "srgf_version": "v1.0" }),
    )
}

fn one_account(db: &ExportSnapshot<'_>, account: &Account, format: Value) -> Exported {
    let mut summary = ExportSummary::default();
    let Entry { fields, list } = rows_of(db, account, &mut summary)?;
    let info = with(
        with(fields, format),
        json!({
            "region_time_zone": account.timezone,
            "export_app": APP_NAME, "export_app_version": APP_VERSION
        }),
    );
    let file = Entry {
        fields: json!({"info": info}),
        list,
    };
    let mut text = serde_json::to_string_pretty(&file)?;
    if text.len() as u64 > MAX_IMPORT_BYTES {
        drop(text);
        text = serde_json::to_string(&file)?;
        if text.len() as u64 > MAX_IMPORT_BYTES {
            return Err(cannot_restore("one account takes over 128 MB"));
        }
    }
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

/// The UIGF v4 export with nicknames for backups. The catalog comes from the same
/// snapshot as the rows. Keep the argument for existing callers.
pub fn export_backup(db: &Db, _catalog: &Catalog) -> Result<String, AppError> {
    backup_if_any(db)?.ok_or_else(|| AppError::Io("There is no history to back up yet.".into()))
}

pub(crate) fn backup_if_any(db: &Db) -> Result<Option<String>, AppError> {
    db.with_export(|read, accounts| {
        if accounts.is_empty() {
            return Ok(None);
        }
        uigf4(read, &accounts, true).map(|(text, _)| Some(text))
    })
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

#[test]
fn undo_between_accounts_keeps_the_whole_export_and_backup() {
    use super::tests::{import, temp_db};
    for backup in [false, true] {
        let db = temp_db("undo-between-accounts");
        let seed = json!({
            "info": {"version":"v4.2"},
            "hk4e": (1..=4).map(|n| json!({"uid":800_000_000+n, "timezone":8, "list":[
                {"gacha_type":"301","name":"Jean","time":"2024-02-01 10:00:00"}
            ]})).collect::<Vec<_>>(),
            "wishtory":{"nicknames":[{"game":"hk4e","uid":"800000004","nickname":"Lumine"}]}
        });
        let undo = import(&db, &seed.to_string())
            .unwrap()
            .safety_copy_id
            .unwrap();
        let (text, summary) = db
            .with_export(|read, accounts| {
                let during = accounts.iter().enumerate().map(|(n, account)| {
                    // Undo on a different connection after the first account has been gathered.
                    if n == 1 {
                        std::thread::scope(|scope| {
                            scope
                                .spawn(|| db.undo_import(&undo))
                                .join()
                                .unwrap()
                                .unwrap();
                        });
                    }
                    account
                });
                uigf4(read, during, backup)
            })
            .unwrap();
        assert!(db.list_accounts().unwrap().is_empty());
        let restored = temp_db("after-undo-between-accounts");
        let result = import(&restored, &text).unwrap();
        assert_eq!((result.accounts, result.added, result.skipped), (4, 4, 0));
        assert_eq!((summary.pulls, summary.left_out), (4, 0));
        let accounts = restored.list_accounts().unwrap();
        assert!(accounts.iter().all(|a| a.pull_count == 1));
        assert_eq!(accounts[3].nickname, if backup { "Lumine" } else { "" });
    }
}
