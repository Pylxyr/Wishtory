//! Paimon.moe's own backup, both ways. Its records name items by a key of its own (`cool_steel`), carry no id, and
//! count three numbers per wish: `legendary` and `rare` are the pulls since the last 5★ and the last 4★, and `pity` on
//! a 5★ or 4★ is what that counter had reached. A 5★ does not start the 4★ counter again.

use super::{
    ExportSummary, Impossible, Possible,
    export::cannot_restore,
    import::{
        MAX_ACCOUNTS, ReadFile, TextCount, agreement, grouped, server_zone, too_many_accounts,
        what_is_saved,
    },
    is_newest_first, item_examples, normalize_lang,
    part::{Fields, Part, clean},
};
use crate::{
    catalog::BannerSet,
    clock,
    db::{AccountPulls, Db, ExportSnapshot, FileAccount},
    error::AppError,
    identity::Names,
    import_progress::{Control, Progress},
    models::{Account, Game, Kind, Pull, is_uid},
    paimon_items,
    pull_id::{MOST_IN_A_SECOND, Owner},
};
use serde_json::{Map, Value, json};
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
};

/// Paimon.moe's name of each wish, and the wish types it holds.
const COLLECTIONS: [Collection; 5] = [
    ("beginners", &["100"]),
    ("standard", &["200"]),
    ("character-event", &["301", "400"]),
    ("weapon-event", &["302"]),
    ("chronicled", &["500"]),
];

const UID: &str = "wish-uid";
const COUNTER: &str = "wish-counter-";
const ROW: [&str; 5] = ["id", "time", "pity", "type", "code"];
type RowFields<'a> = Fields<'a, 5>;

pub fn is_backup(root: Part<'_>) -> bool {
    let mut is_one = false;
    root.each_field(|key, _| is_one |= is_backup_key(&key));
    is_one
}

pub(super) fn is_backup_key(key: &str) -> bool {
    key == UID || key.starts_with(COUNTER)
}

/// The fields of a backup that say something about pulls. Paimon.moe keeps all of its own data beside them.
struct Backup<'a>(HashMap<Cow<'a, str>, Part<'a>>);

impl<'a> Backup<'a> {
    fn of(root: Part<'a>) -> Result<Self, AppError> {
        let most = MAX_ACCOUNTS * (1 + COLLECTIONS.len());
        let mut fields = HashMap::new();
        let mut repeated = false;
        root.each_field(|key, part| {
            let is_wanted = key == "accounts"
                || key == "locale"
                || key.ends_with(UID)
                || COLLECTIONS.iter().any(|(name, _)| {
                    let before = key.strip_suffix(name);
                    before.is_some_and(|before| before.ends_with(COUNTER))
                });
            if is_wanted && fields.len() <= most {
                repeated |= fields.insert(key, part).is_some();
            }
        });
        if repeated {
            return Err(AppError::DAMAGED_HISTORY);
        }
        if fields.len() > most {
            return Err(too_many_accounts());
        }
        for (name, part) in &fields {
            Part::check_size(name)?;
            if name != "accounts" {
                part.check_scalar()?;
            }
        }
        Ok(Self(fields))
    }

    fn text(&self, key: &str, field: &str) -> String {
        self.0.get(key).map_or_default(|part| part.text(field))
    }

    /// What is saved for one wish of an account.
    fn wish(&self, prefix: &str, (name, _): &Collection) -> Option<Part<'a>> {
        self.0.get(&*format!("{prefix}{COUNTER}{name}")).copied()
    }
}

pub fn read<'a>(
    db: &Db,
    banners: &BannerSet,
    root: Part<'_>,
    progress: &'a Progress,
) -> Result<ReadFile<'a>, AppError> {
    progress.control.check()?;
    let root = &Backup::of(root)?;
    let mut file = ReadFile::new(progress);
    file.summary.format = "Paimon.moe local data".into();
    // The first account has no name in front of its keys; the others do.
    let listed = root
        .0
        .get("accounts")
        .map(|part| part.string().ok_or(AppError::DAMAGED_HISTORY))
        .transpose()?
        .unwrap_or_default();
    let mut seen = HashSet::new();
    let mut accounts = vec![String::new()];
    for name in listed.split(',').map(str::trim) {
        progress.control.check()?;
        if name.is_empty() || name == "main" || !seen.insert(name) {
            continue;
        }
        if accounts.len() == MAX_ACCOUNTS {
            return Err(too_many_accounts());
        }
        Part::check_size(name)?;
        accounts.push(format!("{name}-"));
    }
    drop(seen);
    drop(listed);
    let mut found = false;
    let mut aliases = Vec::new();
    for prefix in accounts {
        progress.control.check()?;
        let uid = root.text(&format!("{prefix}{UID}"), "uid");
        let holds_pulls = COLLECTIONS
            .iter()
            .any(|collection| root.wish(&prefix, collection).is_some());
        if !holds_pulls {
            continue;
        }
        found = true;
        if !is_uid(&uid) {
            let wishes = rows_of(&mut file, root, &prefix, &mut HashSet::new())?;
            let who = clean("nickname", prefix.trim_end_matches('-'));
            file.summary.skipped += wishes.iter().map(|(_, rows)| rows.len()).sum::<usize>();
            file.summary.warnings.push(format!(
                "The Paimon.moe account{} was left out: it has no valid UID. Set the UID in Paimon.moe, export again and import that file.",
                if who.is_empty() { String::new() } else { format!(" \"{who}\"") }
            ));
            continue;
        }
        aliases.push((uid, prefix));
    }
    let lang = normalize_lang(&root.text("locale", "lang"));
    let possible = Possible::new(&db.names(), db.newest_moment()?);
    for (uid, prefixes) in grouped(aliases) {
        progress.control.check()?;
        // Each list has its own direction and pity counters, even for the same wish.
        let mut wishes = Vec::new();
        let mut collections = HashSet::new();
        for prefix in prefixes {
            wishes.extend(rows_of(&mut file, root, &prefix, &mut collections)?);
        }
        let mut text = file.text_so_far();
        let account = read_account(
            (db, banners),
            possible,
            &mut file,
            &mut text,
            (&wishes, &lang),
            uid,
        )?;
        file.keep(account, text);
    }
    if !found {
        return Err(AppError::NO_HISTORY);
    }
    Ok(file)
}

type Collection = (&'static str, &'static [&'static str]);
type RowsOfAWish<'a> = (&'static Collection, Vec<RowFields<'a>>);

/// The rows of every wish of an account, oldest first.
fn rows_of<'a>(
    file: &mut ReadFile,
    root: &Backup<'a>,
    prefix: &str,
    seen: &mut HashSet<(&'static str, Part<'a>)>,
) -> Result<Vec<RowsOfAWish<'a>>, AppError> {
    let mut wishes: Vec<RowsOfAWish<'_>> = Vec::new();
    for collection in &COLLECTIONS {
        let Some(wish) = root.wish(prefix, collection) else {
            continue;
        };
        let list = wish.history(&["pulls"])?.get("pulls");
        let rows = file.rows_of(list)?;
        if list.is_some_and(|list| !seen.insert((collection.0, list))) {
            file.summary.leave_out(
                rows.len(),
                &root.text(&format!("{prefix}{UID}"), "uid"),
                "the Paimon.moe backup repeats the same wish list under another account name.",
            );
            continue;
        }
        wishes.push((
            collection,
            rows.iter()
                .map(|row| {
                    file.progress.control.check()?;
                    row.fields(&ROW).checked()
                })
                .collect::<Result<_, _>>()?,
        ));
    }
    // Paimon.moe writes the oldest first, also where all pulls are of one second and nothing else shows it. A backup
    // somebody has turned round is read back to front, so the order the pulls were made in is the order they are stored in.
    let times: Vec<(&str, String)> = wishes
        .iter()
        .flat_map(|((wish, _), rows)| rows.iter().map(|row| (*wish, row)))
        .filter_map(|(wish, row)| Some((wish, clock::read(&row.text("time"), 8)?)))
        .collect();
    let times = times.iter().map(|(wish, time)| (*wish, time.as_str()));
    if is_newest_first(Game::Hk4e, times) == Some(true) {
        for (_, rows) in &mut wishes {
            rows.reverse();
        }
    }
    Ok(wishes)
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
    unknown: String,
}

fn read_account(
    (db, banners): (&Db, &BannerSet),
    possible: Possible,
    file: &mut ReadFile,
    text: &mut TextCount,
    (wishes, lang): (&[RowsOfAWish<'_>], &str),
    uid: String,
) -> Result<FileAccount, AppError> {
    // The file does not name its clock. Paimon.moe takes the times as the game shows them.
    let file_zone = server_zone(db, Game::Hk4e, &uid)?;
    let zone = db.timezone_of(Game::Hk4e, &uid)?.unwrap_or(file_zone);
    let names = db.names();
    let mut read_on = |zones| {
        *text = file.text_so_far();
        read_pulls(
            &names,
            (wishes, lang),
            &uid,
            zones,
            possible,
            text,
            &file.progress.control,
        )
    };
    let mut read = read_on((file_zone, zone))?;
    let mut shows_the_servers_clock = false;
    if file_zone != zone {
        let owner = Owner {
            game: Game::Hk4e,
            uid: &uid,
            zone,
        };
        let history = db.load(Game::Hk4e, &uid)?;
        let said = what_is_saved(Game::Hk4e, history.as_ref());
        let agreement =
            |read: &Reading| agreement(&names, &said, banners, owner, file_zone, read.pulls.iter());
        let servers = agreement(&read);
        drop(read); // only one reading at a time: a large one takes as much memory as the file
        read = read_on((zone, zone))?;
        let saved = agreement(&read);
        if saved <= servers {
            drop(read);
            read = read_on((file_zone, zone))?;
        } else {
            // Unless a banner was only open on the clock they are saved with. Then the times of the file are on that one.
            shows_the_servers_clock = saved.with_banners <= servers.with_banners;
        }
    }
    let summary = &mut file.summary;
    summary.leave_out(
        read.unreadable,
        &uid,
        "a time that cannot be read or cannot be right.",
    );
    summary.not_yet(&read.not_yet, &uid);
    if !read.unknown.is_empty() {
        summary.warnings.push(format!(
            "The game catalog does not know {} yet. Wishtory saved the pulls and estimated their rarity from the counters in the file.",
            read.unknown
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
    names: &Names,
    (wishes, lang): (&[RowsOfAWish<'_>], &str),
    uid: &str,
    (file_zone, zone): (i32, i32),
    possible: Possible,
    text: &mut TextCount,
    control: &Control,
) -> Result<Reading, AppError> {
    let mut read = Reading::default();
    let mut unknown = HashSet::new();
    let mut examples = Vec::new();
    for ((_, types), rows) in wishes {
        control.check()?;
        let ranks = ranks(rows, names, control)?;
        for (row, (rank, is_worked_out)) in rows.iter().zip(ranks) {
            control.check()?;
            let key = row.text("id");
            let time = clock::read_on(&row.text("time"), file_zone, zone);
            let Some(time) = time else {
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
            let known = names.find(Game::Hk4e, &key, "", 0, "");
            let kind = known
                .map(|item| item.kind.clone())
                .or_else(|| paimon_items::lookup(&key).map(|(_, _, kind)| kind.to_owned()))
                .unwrap_or_else(|| row.text("type"));
            let name = known
                .map(|item| item.name.clone())
                .or_else(|| paimon_items::lookup(&key).map(|(name, _, _)| name.to_owned()))
                .unwrap_or_else(|| {
                    let name = clean("name", &readable(&key)).to_owned();
                    let label = if name.is_empty() {
                        "an item without a name"
                    } else {
                        &name
                    };
                    if unknown.insert(label.to_owned()) && examples.len() < super::NAMED_ITEMS {
                        examples.push(label.to_owned());
                    }
                    name
                });
            let code = row.text("code");
            if is_worked_out {
                read.worked_out.insert(read.pulls.len());
            }
            let pull = Pull {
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
                lang: lang.into(),
                count: 1,
            };
            text.count(&pull)?;
            read.pulls.push(pull);
        }
    }
    read.unknown = item_examples(examples.iter().map(String::as_str), unknown.len());
    Ok(read)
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
fn ranks(
    rows: &[RowFields<'_>],
    names: &Names,
    control: &Control,
) -> Result<Vec<(u8, bool)>, AppError> {
    let known: Vec<Option<u8>> = rows
        .iter()
        .map(|row| {
            control.check()?;
            let key = row.text("id");
            Ok(names
                .find(Game::Hk4e, &key, "", 0, "")
                .map(|item| item.rarity)
                .or_else(|| paimon_items::lookup(&key).map(|(_, rarity, _)| rarity)))
        })
        .collect::<Result<_, AppError>>()?;
    let pity = |at: usize| rows[at].text("pity").parse::<usize>().ok();
    // Positions a later 5★ or 4★ of a known item points back to.
    let mut pointed = vec![None; rows.len()];
    let (mut four, mut five) = (None, None);
    for (at, rank) in known.iter().enumerate() {
        let previous = match rank {
            Some(4) => &mut four,
            Some(5) => &mut five,
            _ => continue,
        };
        if let Some(last) = pity(at).and_then(|count| at.checked_sub(count))
            && last < at
            // A later count cannot reach past an intervening known pull of this rank.
            && previous.is_none_or(|before| before <= last)
            && pointed[last].is_none()
        {
            pointed[last] = *rank;
        }
        *previous = Some(at);
    }
    let (mut since_five, mut since_four) = (0usize, 0usize);
    Ok(known
        .iter()
        .enumerate()
        .map(|(at, known)| {
            since_five += 1;
            since_four += 1;
            let rank = known.or(pointed[at]).unwrap_or_else(|| {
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
        .collect())
}

pub fn write(
    db: &ExportSnapshot<'_>,
    account: &Account,
) -> Result<(String, ExportSummary), AppError> {
    if !is_uid(&account.uid) {
        return Err(AppError::Io(
            "Paimon.moe needs an 8 to 10 digit UID. Export this account as UIGF v4 instead.".into(),
        ));
    }
    let names = &db.names;
    let mut pulls = db.pulls_for(Game::Hk4e.as_str(), &account.uid)?;
    let mut summary = ExportSummary::default();
    // The format has no field for a pull that may be another one once more. It would be one in the counters there, and
    // one here when the file is read again.
    let notes = db.notes_for(Game::Hk4e, &account.uid)?;
    let all = pulls.len();
    pulls.retain(|pull| !notes.get(&pull.id).is_some_and(|note| note.maybe_twice));
    // Nor has it one for the clock: every reader takes the times for those of the server.
    let server = if db.knows_the_servers_clock(Game::Hk4e, &account.uid)? {
        account.timezone
    } else {
        Game::Hk4e.server_zone(&account.uid)
    };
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
        let mut second = ("", 0);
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
            let Some((key, kind)) = key_of(names, pull) else {
                // The counters above still count it, so the pity of the pulls around it stays right.
                continue;
            };
            if key.is_empty() || clean("id", &key) != key {
                continue;
            }
            if second.0 != pull.time {
                second = (&pull.time, 0);
            }
            second.1 += 1;
            if second.1 > MOST_IN_A_SECOND {
                return Err(cannot_restore("one wish has over 500 pulls in one second"));
            }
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
    // Also count wishes introduced after this format's last update.
    summary.left_out = all - summary.pulls;
    if root.len() == 1 {
        return Err(AppError::Format(format!(
            "Paimon.moe cannot represent any of the {all} saved pulls. Try UIGF v4 to keep them all."
        )));
    }
    drop(pulls);
    let text = serde_json::to_string_pretty(&Value::Object(root))?;
    // Paimon.moe records a key instead of a name. Only its reader knows
    // the retained text size after looking up names and expanding unknown keys.
    if text.len() as u64 > super::MAX_IMPORT_BYTES
        || !can_read(db, &text, &account.uid, server, summary.pulls).unwrap_or(false)
    {
        return Err(AppError::Io("This account exceeds the size or date limits of a Paimon.moe file. Keep your earlier copies and try UIGF v4.".into()));
    }
    Ok((text, summary))
}

fn can_read(
    db: &ExportSnapshot<'_>,
    text: &str,
    uid: &str,
    server: i32,
    expected: usize,
) -> Result<bool, AppError> {
    let progress = Progress::default();
    let root = Backup::of(Part::of_file(text)?)?;
    let wishes = rows_of(
        &mut ReadFile::new(&progress),
        &root,
        "",
        &mut HashSet::new(),
    )?;
    let read = read_pulls(
        &db.names,
        (&wishes, "en-us"),
        uid,
        (server, server),
        Possible::new(&db.names, db.newest),
        &mut TextCount::default(),
        &progress.control,
    )?;
    Ok(read.pulls.len() == expected)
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
