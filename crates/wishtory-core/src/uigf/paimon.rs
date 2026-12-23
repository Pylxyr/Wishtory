//! Paimon.moe's own backup, both ways. Its records name items by a key of its own (`cool_steel`), carry no id, and
//! count three numbers per wish: `legendary` and `rare` are the pulls since the last 5★ and the last 4★, and `pity` on
//! a 5★ or 4★ is what that counter had reached. A 5★ does not start the 4★ counter again.

use super::{
    ImportSummary, import::ReadFile, import::zone_of, normalize_lang, pulls as count_pulls, text_of,
};
use crate::{
    clock,
    db::{AccountPulls, Db},
    error::AppError,
    identity::Names,
    logging::Level,
    models::{Account, Game, Kind, Pull, is_uid},
    paimon_items,
};
use serde_json::{Map, Value, json};
use std::collections::HashMap;

/// Paimon.moe's name of each wish, and the wish types it holds.
const COLLECTIONS: [(&str, &[&str]); 5] = [
    ("beginners", &["100"]),
    ("standard", &["200"]),
    ("character-event", &["301", "400"]),
    ("weapon-event", &["302"]),
    ("chronicled", &["500"]),
];

pub fn is_backup(root: &Value) -> bool {
    root.as_object().is_some_and(|fields| {
        fields
            .keys()
            .any(|key| key == "wish-uid" || key.starts_with("wish-counter-"))
    })
}

/// The id a pull from a backup is stored under. Pulls of one second share everything but the last three digits, which
/// count them, so ids sort in the order of the backup.
pub fn stable_id(uid: &str, collection: &str, time: &str, seq: u32) -> String {
    let source = format!("{uid}\0{collection}\0{time}");
    let hash = source.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    (1_000_000_000_000_000_000_u64
        + (hash % 7_000_000_000_000_000u64) * 1_000
        + u64::from(seq.min(999)))
    .to_string()
}

pub fn read(db: &Db, root: &Value) -> Result<ReadFile, AppError> {
    let mut file = ReadFile {
        summary: ImportSummary {
            format: "Paimon.moe local data".into(),
            ..ImportSummary::default()
        },
        ..ReadFile::default()
    };
    // The first account has no name in front of its keys; the others do.
    let mut accounts = vec![String::new()];
    accounts.extend(
        text_of(root, "accounts")
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty() && *name != "main")
            .map(|name| format!("{name}-")),
    );
    let mut found = false;
    for prefix in accounts {
        let uid = text_of(root, &format!("{prefix}wish-uid"));
        let holds_pulls = COLLECTIONS
            .iter()
            .any(|(name, _)| root.get(format!("{prefix}wish-counter-{name}")).is_some());
        if !holds_pulls {
            continue;
        }
        found = true;
        if !is_uid(&uid) {
            let who = prefix.trim_end_matches('-');
            file.summary.skipped += rows_of(root, &prefix)
                .map(|(_, rows)| rows.len())
                .sum::<usize>();
            file.summary.warnings.push(format!(
                "The Paimon.moe account{} was left out: it has no valid UID. Set the UID in Paimon.moe, export again and import that file.",
                if who.is_empty() { String::new() } else { format!(" \"{who}\"") }
            ));
            continue;
        }
        let account = read_account(db, &mut file.summary, root, &prefix, uid)?;
        file.keep(account);
    }
    if !found {
        return Err(AppError::Format("it contains no wish history".into()));
    }
    Ok(file)
}

/// The rows of every wish of an account, oldest first.
fn rows_of<'a>(
    root: &'a Value,
    prefix: &str,
) -> impl Iterator<
    Item = (
        &'static (&'static str, &'static [&'static str]),
        Vec<&'a Value>,
    ),
> {
    COLLECTIONS.iter().filter_map(move |collection| {
        let rows = root
            .get(format!("{prefix}wish-counter-{}", collection.0))?
            .get("pulls")?
            .as_array()?;
        let mut rows: Vec<&Value> = rows.iter().collect();
        // Backups are oldest first. One that is not is read back to front, so the order the pulls were made in is
        // the order they are stored in.
        let at = |row: Option<&&Value>| row.and_then(|r| clock::read(&text_of(r, "time"), 8));
        if at(rows.first()) > at(rows.last()) {
            rows.reverse();
        }
        Some((collection, rows))
    })
}

fn read_account(
    db: &Db,
    summary: &mut ImportSummary,
    root: &Value,
    prefix: &str,
    uid: String,
) -> Result<AccountPulls, AppError> {
    let names = db.names();
    let zone = zone_of(db, Game::Hk4e, &uid, None)?;
    let lang = normalize_lang(&text_of(root, "locale"));
    let mut pulls = Vec::new();
    let mut unreadable = 0;
    let mut unknown: Vec<String> = Vec::new();
    for ((collection, types), rows) in rows_of(root, prefix) {
        let ranks = ranks(&rows, &names);
        let mut same_second = HashMap::<String, u32>::new();
        for (row, rank) in rows.into_iter().zip(ranks) {
            let key = text_of(row, "id");
            let Some(time) = clock::read(&text_of(row, "time"), zone).filter(|_| !key.is_empty())
            else {
                unreadable += 1;
                continue;
            };
            let known = names.find(Game::Hk4e, &key, "", 0);
            let kind = known
                .map(|item| item.kind.clone())
                .or_else(|| paimon_items::lookup(&key).map(|(_, _, kind)| kind.to_owned()))
                .unwrap_or_else(|| text_of(row, "type"));
            let name = known
                .map(|item| item.name.clone())
                .or_else(|| paimon_items::lookup(&key).map(|(name, _, _)| name.to_owned()))
                .unwrap_or_else(|| {
                    let name = readable(&key);
                    if !unknown.contains(&name) {
                        unknown.push(name.clone());
                    }
                    name
                });
            let code = text_of(row, "code");
            let seq = same_second
                .entry(time.clone())
                .and_modify(|n| *n += 1)
                .or_insert(0);
            pulls.push(Pull {
                id: stable_id(&uid, collection, &time, *seq),
                game: Game::Hk4e.as_str().into(),
                uid: uid.clone(),
                gacha_type: if types.contains(&code.as_str()) {
                    code
                } else {
                    types[0].into()
                },
                gacha_id: String::new(),
                item_id: key,
                name,
                item_type: Kind::parse(&kind)
                    .map_or(kind.as_str(), |kind| kind.game_word(Game::Hk4e))
                    .into(),
                rank_type: rank,
                time,
                lang: lang.clone(),
                count: 1,
            });
        }
    }
    summary.skipped += unreadable;
    if unreadable > 0 {
        summary.warnings.push(format!(
            "{} of UID {uid} left out: no item, or a time that cannot be read.",
            count_pulls(unreadable)
        ));
    }
    if !unknown.is_empty() {
        summary.warnings.push(format!(
            "The game catalog does not know {} yet. The pulls were saved with the rarity that fits the counters in the file, and get their picture once a catalog update knows them.",
            unknown.join(", ")
        ));
    }
    Ok(AccountPulls {
        game: Game::Hk4e,
        uid,
        tz: zone,
        pulls,
    })
}

/// `brand_new_sword` as "Brand New Sword", until the catalog has the real name.
fn readable(key: &str) -> String {
    key.split('_')
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut letters = word.chars();
            letters
                .next()
                .map_or_default(|first| first.to_uppercase().chain(letters).collect::<String>())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The rarity of every row of one wish. Dropping a row with an item nobody knows would shift every counter after it,
/// so its rarity is read off the counters: the next 5★ or 4★ says how many pulls ago the last one was, and the row
/// itself says what its own counter had reached.
fn ranks(rows: &[&Value], names: &Names) -> Vec<u8> {
    let known: Vec<Option<u8>> = rows
        .iter()
        .map(|row| {
            let key = text_of(row, "id");
            names
                .find(Game::Hk4e, &key, "", 0)
                .map(|item| item.rarity)
                .or_else(|| paimon_items::lookup(&key).map(|(_, rarity, _)| rarity))
        })
        .collect();
    let pity = |at: usize| text_of(rows[at], "pity").parse::<usize>().ok();
    // Positions a later 5★ or 4★ of a known item points back to.
    let mut pointed: HashMap<usize, u8> = HashMap::new();
    for (at, rank) in known.iter().enumerate() {
        if let (Some(rank @ 4..=5), Some(pity)) = (rank, pity(at))
            && let Some(last) = at.checked_sub(pity)
            // Only when no known item of that rank lies in between does the count reach back to it.
            && !known[last + 1..at].contains(&Some(*rank))
        {
            pointed.entry(last).or_insert(*rank);
        }
    }
    let (mut since_five, mut since_four) = (0usize, 0usize);
    known
        .iter()
        .enumerate()
        .map(|(at, rank)| {
            since_five += 1;
            since_four += 1;
            let rank = rank
                .or_else(|| pointed.get(&at).copied())
                .unwrap_or_else(|| {
                    let pity = pity(at).unwrap_or(0);
                    // Only a 5★ can come after more than 11 pulls without a 4★. Otherwise the counter that fits decides;
                    // an item new enough to be unknown is never a 3★, and most are 4★.
                    if pity > 11 || (pity == since_five && pity != since_four && pity > 1) {
                        5
                    } else {
                        4
                    }
                });
            match rank {
                5 => since_five = 0,
                4 => since_four = 0,
                _ => {}
            }
            rank
        })
        .collect()
}

pub fn write(db: &Db, account: &Account) -> Result<String, AppError> {
    let names = db.names();
    let pulls = db.pulls_for(Game::Hk4e.as_str(), &account.uid)?;
    let mut root = Map::new();
    root.insert("wish-uid".into(), Value::from(account.uid.clone()));
    let mut left_out = 0usize;
    for (collection, types) in COLLECTIONS {
        let (mut legendary, mut rare) = (0u32, 0u32);
        let mut list = Vec::new();
        for pull in pulls
            .iter()
            .filter(|p| types.contains(&p.gacha_type.as_str()))
        {
            legendary += 1;
            rare += 1;
            let pity = match pull.rank_type {
                5 => std::mem::take(&mut legendary),
                4 => std::mem::take(&mut rare),
                _ => 1,
            };
            let Some((key, kind)) = key_of(&names, pull) else {
                // The counters above still count it, so the pity of the pulls around it stays right.
                left_out += 1;
                continue;
            };
            list.push(json!({
                "type": kind, "code": pull.gacha_type, "id": key, "time": pull.time, "pity": pity
            }));
        }
        if !list.is_empty() {
            root.insert(
                format!("wish-counter-{collection}"),
                json!({ "total": list.len(), "legendary": legendary, "rare": rare, "pulls": list }),
            );
        }
    }
    if left_out > 0 {
        wlog!(
            Level::Warn,
            "Paimon.moe export of UID {}: {} left out, because Paimon.moe has no key for the item",
            account.uid,
            count_pulls(left_out)
        );
    }
    if root.len() == 1 {
        return Err(AppError::Format(
            "there is nothing to export: none of the saved pulls is of an item Paimon.moe knows"
                .into(),
        ));
    }
    Ok(serde_json::to_string_pretty(&Value::Object(root))?)
}

/// Paimon.moe's key and kind of an item.
fn key_of(names: &Names, pull: &Pull) -> Option<(String, &'static str)> {
    let known = names.get(Game::Hk4e, &pull.item_id);
    if let Some(item) = known
        && let Some(key) = &item.paimon_key
    {
        return Some((key.clone(), Kind::parse(&item.kind)?.as_str()));
    }
    if let Some((_, _, kind)) = paimon_items::lookup(&pull.item_id) {
        return Some((pull.item_id.clone(), kind));
    }
    if let Some((key, _, _, kind)) = paimon_items::lookup_by_english_name(&pull.name) {
        return Some((key, kind));
    }
    // A key from a Paimon.moe file that this version could not look up goes back as it came.
    let is_key = known.is_none()
        && !pull.item_id.is_empty()
        && !pull.item_id.bytes().all(|b| b.is_ascii_digit());
    is_key
        .then(|| Some((pull.item_id.clone(), Kind::parse(&pull.item_type)?.as_str())))
        .flatten()
}
