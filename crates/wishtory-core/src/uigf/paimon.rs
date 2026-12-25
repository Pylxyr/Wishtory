//! Paimon.moe's own backup, both ways. Its records name items by a key of its own (`cool_steel`), carry no id, and
//! count three numbers per wish: `legendary` and `rare` are the pulls since the last 5★ and the last 4★, and `pity` on
//! a 5★ or 4★ is what that counter had reached. A 5★ does not start the 4★ counter again.

use super::{
    ExportSummary, ImportSummary, Impossible, Possible,
    import::{ReadFile, agreement, server_zone},
    is_newest_first, normalize_lang, text_of,
};
use crate::{
    catalog::BannerSet,
    clock,
    db::{AccountPulls, Db, FileAccount},
    error::AppError,
    identity::Names,
    models::{Account, Game, Kind, Pull, is_uid},
    paimon_items,
    pull_id::Owner,
};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

/// Paimon.moe's name of each wish, and the wish types it holds.
const COLLECTIONS: [Collection; 5] = [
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

pub fn read(db: &Db, banners: &BannerSet, root: &Value) -> Result<ReadFile, AppError> {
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
            let wishes = rows_of(root, &prefix);
            file.summary.skipped += wishes.iter().map(|(_, rows)| rows.len()).sum::<usize>();
            file.summary.warnings.push(format!(
                "The Paimon.moe account{} was left out: it has no valid UID. Set the UID in Paimon.moe, export again and import that file.",
                if who.is_empty() { String::new() } else { format!(" \"{who}\"") }
            ));
            continue;
        }
        let account = read_account((db, banners), &mut file.summary, root, &prefix, uid)?;
        file.keep(account);
    }
    if !found {
        return Err(AppError::Format("it contains no wish history".into()));
    }
    Ok(file)
}

type Collection = (&'static str, &'static [&'static str]);
type RowsOfAWish<'a> = (&'static Collection, Vec<&'a Value>);

/// The rows of every wish of an account, oldest first.
fn rows_of<'a>(root: &'a Value, prefix: &str) -> Vec<RowsOfAWish<'a>> {
    let mut wishes: Vec<_> = COLLECTIONS
        .iter()
        .filter_map(|collection| {
            let rows = root
                .get(format!("{prefix}wish-counter-{}", collection.0))?
                .get("pulls")?
                .as_array()?;
            Some((collection, rows.iter().collect::<Vec<_>>()))
        })
        .collect();
    // Paimon.moe writes the oldest first, also where all pulls are of one second and nothing else shows it. A backup
    // somebody has turned round is read back to front, so the order the pulls were made in is the order they are stored in.
    let times: Vec<(&str, String)> = wishes
        .iter()
        .flat_map(|((wish, _), rows)| rows.iter().map(|row| (*wish, *row)))
        .filter_map(|(wish, row)| Some((wish, clock::read(&text_of(row, "time"), 8)?)))
        .collect();
    let times = times.iter().map(|(wish, time)| (*wish, time.as_str()));
    if is_newest_first(Game::Hk4e, times) == Some(true) {
        for (_, rows) in &mut wishes {
            rows.reverse();
        }
    }
    wishes
}

/// The pulls of one account of a backup, read on one clock.
#[derive(Default)]
struct Reading {
    pulls: Vec<Pull>,
    /// The places of the pulls whose rarity follows from the counters only.
    worked_out: HashSet<usize>,
    unreadable: usize,
    /// The times of the pulls that are dated in the future.
    not_yet: Vec<String>,
    unknown: Vec<String>,
}

fn read_account(
    (db, banners): (&Db, &BannerSet),
    summary: &mut ImportSummary,
    root: &Value,
    prefix: &str,
    uid: String,
) -> Result<FileAccount, AppError> {
    // The file does not name its clock. Paimon.moe takes the times as the game shows them.
    let file_zone = server_zone(db, Game::Hk4e, &uid)?;
    let zone = db.timezone_of(Game::Hk4e, &uid)?.unwrap_or(file_zone);
    // The format does not say when a file was written.
    let possible = Possible::new(db, &db.names(), None)?;
    let read_on = |zones| read_pulls(db, root, prefix, &uid, zones, possible);
    let mut read = read_on((file_zone, zone));
    let mut shows_the_servers_clock = false;
    if file_zone != zone {
        let as_saved = read_on((zone, zone));
        let owner = Owner {
            game: Game::Hk4e,
            uid: &uid,
            zone,
        };
        let agreement =
            |read: &Reading| agreement(db, banners, owner, file_zone, read.pulls.iter());
        let (saved, servers) = (agreement(&as_saved)?, agreement(&read)?);
        if saved > servers {
            read = as_saved;
            // Unless a banner was only open on the clock they are saved with. Then the times of the file are on that one.
            shows_the_servers_clock = saved.with_banners <= servers.with_banners;
        }
    }
    summary.leave_out(
        read.unreadable,
        &uid,
        "no item, or a time that cannot be read or cannot be right.",
    );
    summary.not_yet(&read.not_yet, &uid);
    if !read.unknown.is_empty() {
        summary.warnings.push(format!(
            "The game catalog does not know {} yet. The pulls were saved with the rarity that fits the counters in the file, and get their picture once a catalog update knows them.",
            read.unknown.join(", ")
        ));
    }
    Ok(FileAccount {
        is_in_order: true,
        worked_out: read.worked_out,
        shows_the_servers_clock,
        maybe_twice: HashSet::new(),
        proven: HashSet::new(),
        ..FileAccount::of(AccountPulls {
            game: Game::Hk4e,
            uid,
            tz: zone,
            pulls: read.pulls,
        })
    })
}

/// Reads the pulls with their times moved from the first clock to the second.
fn read_pulls(
    db: &Db,
    root: &Value,
    prefix: &str,
    uid: &str,
    (file_zone, zone): (i32, i32),
    possible: Possible,
) -> Reading {
    let names = db.names();
    let lang = normalize_lang(&text_of(root, "locale"));
    let mut read = Reading::default();
    for ((_, types), rows) in rows_of(root, prefix) {
        let ranks = ranks(&rows, &names);
        for (row, (rank, is_worked_out)) in rows.into_iter().zip(ranks) {
            let key = text_of(row, "id");
            let time = clock::read_on(&text_of(row, "time"), file_zone, zone);
            let Some(time) = time.filter(|_| !key.is_empty()) else {
                read.unreadable += 1;
                continue;
            };
            match possible.check(&time) {
                Ok(()) => {}
                Err(Impossible::Never) => {
                    read.unreadable += 1;
                    continue;
                }
                Err(Impossible::NotYet) => {
                    read.not_yet.push(time);
                    continue;
                }
            }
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
                    if !read.unknown.contains(&name) {
                        read.unknown.push(name.clone());
                    }
                    name
                });
            let code = text_of(row, "code");
            if is_worked_out {
                read.worked_out.insert(read.pulls.len());
            }
            read.pulls.push(Pull {
                id: String::new(), // it gets one by its place when it is saved
                game: Game::Hk4e.as_str().into(),
                uid: uid.into(),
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
    read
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
/// itself says what its own counter had reached. `true` for those.
fn ranks(rows: &[&Value], names: &Names) -> Vec<(u8, bool)> {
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
        .map(|(at, known)| {
            since_five += 1;
            since_four += 1;
            let rank = known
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
            (rank, known.is_none())
        })
        .collect()
}

pub fn write(db: &Db, account: &Account) -> Result<(String, ExportSummary), AppError> {
    let names = db.names();
    let mut pulls = db.pulls_for(Game::Hk4e.as_str(), &account.uid)?;
    let mut summary = ExportSummary::default();
    // The format has no field for a pull that may be another one once more. It would be one in the counters there, and
    // one here when the file is read again.
    let notes = db.notes_for(Game::Hk4e, &account.uid)?;
    let all = pulls.len();
    pulls.retain(|pull| !notes.get(&pull.id).is_some_and(|note| note.maybe_twice));
    summary.left_out += all - pulls.len();
    // Nor has it one for the clock: every reader takes the times for those of the server.
    let server = server_zone(db, Game::Hk4e, &account.uid)?;
    for pull in &mut pulls {
        if let Some(time) = clock::read_on(&pull.time, account.timezone, server) {
            pull.time = time;
        }
    }
    let mut root = Map::new();
    root.insert("wish-uid".into(), Value::from(account.uid.clone()));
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
                summary.left_out += 1;
                continue;
            };
            list.push(json!({
                "type": kind, "code": pull.gacha_type, "id": key, "time": pull.time, "pity": pity
            }));
        }
        summary.pulls += list.len();
        if !list.is_empty() {
            root.insert(
                format!("wish-counter-{collection}"),
                json!({ "total": list.len(), "legendary": legendary, "rare": rare, "pulls": list }),
            );
        }
    }
    if root.len() == 1 {
        return Err(AppError::Format(
            "there is nothing to export: none of the saved pulls is of an item Paimon.moe knows"
                .into(),
        ));
    }
    Ok((serde_json::to_string_pretty(&Value::Object(root))?, summary))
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
