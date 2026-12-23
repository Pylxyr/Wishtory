//! Reading UIGF and SRGF files.

use super::{APP_NAME, ImportSummary, coverage, is_possible, normalize_lang, paimon, text_of};
use crate::{
    clock,
    db::{AccountPulls, Db, FileAccount, Said, second_copies},
    error::AppError,
    identity::{Item, Names},
    models::{Game, Pull, is_rerun_gacha_type, is_uid, shared_wish_type},
    pull_id,
};
use serde_json::Value;

/// Reads a history file of any supported format and saves its pulls.
pub fn import(db: &Db, text: &str) -> Result<ImportSummary, AppError> {
    let root: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
    let mut file = if paimon::is_backup(&root) {
        paimon::read(db, &root)?
    } else {
        read(db, &root)?
    };
    // Every account of the file is read first and stored in one transaction, so a file that fails halfway never
    // leaves a partial import behind.
    let saved = db.save_file(&file.accounts)?;
    for (from, saved) in file.accounts.iter().zip(&saved) {
        file.summary.saved(&from.account.uid, saved);
    }
    Ok(file.summary)
}

/// A file that was understood but not saved yet.
#[derive(Default)]
pub struct ReadFile {
    pub summary: ImportSummary,
    pub accounts: Vec<FileAccount>,
}

impl ReadFile {
    /// Keeps an account that has something to save. One without a usable pull must not appear in the app.
    pub fn keep(&mut self, from: FileAccount) {
        if !from.account.pulls.is_empty() {
            self.summary.accounts += 1;
            self.accounts.push(from);
        }
    }
}

fn read(db: &Db, root: &Value) -> Result<ReadFile, AppError> {
    let info = root.get("info").ok_or_else(|| {
        AppError::Format("it has no \"info\" part, so it is not a UIGF or SRGF file. Export it again from the other app, as UIGF".into())
    })?;
    let mut reader = FileReader {
        db,
        ours: text_of(info, "export_app") == APP_NAME,
        file: ReadFile::default(),
    };
    let mut found = false;
    let word = |key: &str| info.get(key).and_then(Value::as_str);
    if let Some(version) = word("version").filter(|v| v.starts_with("v4")) {
        reader.file.summary.format = format!("UIGF {version}");
        for game in Game::ALL {
            for account in root
                .get(game.as_str())
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                found |= reader.account(game, account, account.get("list"))?;
            }
        }
    } else if let Some(version) = word("srgf_version") {
        reader.file.summary.format = format!("SRGF {version}");
        found = reader.account(Game::Hkrpg, info, root.get("list"))?;
    } else if let Some(version) = word("uigf_version") {
        reader.file.summary.format = format!("UIGF {version}");
        found = reader.account(Game::Hk4e, info, root.get("list"))?;
    } else {
        return Err(AppError::Format(
            "its format is not one Wishtory knows. It reads UIGF v2 to v4, SRGF v1 and Paimon.moe backups".into(),
        ));
    }
    if !found {
        return Err(AppError::Format("it contains no wish history".into()));
    }
    Ok(reader.file)
}

/// The time zone a file states; one that exists nowhere is as good as none.
pub fn stated_zone(meta: &Value) -> Option<i32> {
    let hours = match meta
        .get("timezone")
        .or_else(|| meta.get("region_time_zone"))?
    {
        Value::Number(n) => n.as_i64().and_then(|n| i32::try_from(n).ok()),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    };
    hours.filter(|h| clock::ZONES.contains(h))
}

struct FileReader<'a> {
    db: &'a Db,
    /// Written by Wishtory, which may know more about its pulls than the format has fields for.
    ours: bool,
    file: ReadFile,
}

impl FileReader<'_> {
    /// Reads one account. `meta` carries its UID, language and time zone (an account entry in v4, the `info` part in
    /// older files). Returns whether there was one at all.
    fn account(
        &mut self,
        game: Game,
        meta: &Value,
        list: Option<&Value>,
    ) -> Result<bool, AppError> {
        let uid = text_of(meta, "uid");
        let rows = list
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice);
        if uid.is_empty() {
            return Ok(false);
        }
        // Versions before this rule saved accounts with other UIDs, and their backups must come back.
        if !is_uid(&uid) && !self.ours {
            self.file.summary.skipped += rows.len();
            self.file.summary.warnings.push(format!(
                "The {} account \"{}\" was left out: a UID has 8 to 10 digits.",
                game.display(),
                uid.chars().take(40).collect::<String>()
            ));
            return Ok(true);
        }
        let names = self.db.names();
        let stated = stated_zone(meta);
        // What the game said when it was downloaded, else what the file says, else the region in the UID.
        let saved_zone = self.db.timezone_of(game, &uid)?;
        let zone = saved_zone
            .or(stated)
            .unwrap_or_else(|| game.server_zone(&uid));
        let mut reader = RowReader {
            game,
            uid: &uid,
            lang: text_of(meta, "lang"),
            zone,
            file_zone: stated.unwrap_or(zone),
            names: &names,
            shifted_ranks: game == Game::Nap && ranks_are_shifted(rows, &names),
        };
        let mut read = reader.read_all(rows);
        if reader.file_zone != zone {
            let as_stated = read;
            reader.file_zone = zone;
            let as_saved = reader.read_all(rows);
            if self.agreement(&reader, &as_saved)? > self.agreement(&reader, &as_stated)? {
                self.file.summary.warnings.push(format!(
                    "The file says its times are in UTC{:+}, but the pulls of UID {uid} that are saved already show that they are on the server's own clock, UTC{zone:+}. They were read that way.",
                    stated.unwrap_or(zone)
                ));
                read = as_saved;
            } else {
                read = as_stated;
            }
        }
        let summary = &mut self.file.summary;
        summary.leave_out(
            read.unusable,
            &uid,
            "no wish type, or a time that cannot be read or cannot be right.",
        );
        summary.leave_out(
            read.nameless,
            &uid,
            "the file does not say how rare the item is and the game catalog does not know it yet. Check for a catalog update in Settings, then import the file again.",
        );
        // A file of an older version can hold a pull twice, as its history did: once from a Paimon.moe file and once
        // from the game. One that says for which times it is complete comes from a version that keeps each once.
        let coverage = coverage::read(meta, game, &reader);
        if coverage.is_none() {
            let copies = read.drop_second_copies(&reader);
            summary.leave_out(
                copies,
                &uid,
                "the file has them twice, from Paimon.moe and from the game. Each was saved once.",
            );
        }
        self.file.keep(FileAccount {
            account: AccountPulls {
                game,
                tz: zone,
                uid: uid.clone(),
                pulls: read.into_pulls(),
            },
            coverage: coverage.unwrap_or_default(),
        });
        Ok(true)
    }

    /// How many rows of a file agree with the pulls that are saved.
    fn agreement(&self, reader: &RowReader<'_>, read: &Rows) -> Result<usize, AppError> {
        let Some(saved) = self.db.load(reader.game, reader.uid)? else {
            return Ok(0);
        };
        let said = Said::new(
            reader.game,
            saved.pulls.iter().map(|p| {
                let item = &saved.items[p.item];
                (p.time.as_str(), p.wish_type.as_str(), p.id.as_str(), item)
            }),
        );
        let agrees = |row: &&Row| said.agrees(&row.pull.time, &row.pull, &reader.item_of(row));
        Ok(read.list.iter().filter(agrees).count())
    }
}

/// The rows of one account, oldest first.
#[derive(Default)]
struct Rows {
    list: Vec<Row>,
    unusable: usize,
    nameless: usize,
}

struct Row {
    pull: Pull,
    /// Whether the id is one Wishtory made up. It is made again when the pull is saved.
    own_id: bool,
}

impl Rows {
    /// Leaves out the second copies an older version wrote. Returns how many there were.
    fn drop_second_copies(&mut self, reader: &RowReader<'_>) -> usize {
        if !self.list.iter().any(|row| row.own_id) {
            return 0;
        }
        let before = self.list.len();
        let mut kept = Vec::with_capacity(before);
        let rows = std::mem::take(&mut self.list);
        let items: Vec<Item> = rows.iter().map(|row| reader.item_of(row)).collect();
        let copies: Vec<bool> = rows
            .iter()
            .zip(&items)
            .collect::<Vec<_>>()
            .chunk_by(|(a, _), (b, _)| a.pull.time == b.pull.time)
            .flat_map(|second| {
                let second: Vec<_> = second
                    .iter()
                    .map(|(row, item)| (&row.pull, *item, row.own_id))
                    .collect();
                second_copies(reader.game, &second)
            })
            .collect();
        for (row, is_copy) in rows.into_iter().zip(copies) {
            if !is_copy {
                kept.push(row);
            }
        }
        self.list = kept;
        before - self.list.len()
    }

    fn into_pulls(self) -> Vec<Pull> {
        let without_own_id = |mut row: Row| {
            if row.own_id {
                row.pull.id.clear();
            }
            row.pull
        };
        self.list.into_iter().map(without_own_id).collect()
    }
}

enum Unusable {
    NoTimeOrType,
    /// Neither the file nor the catalog knows the rarity, without which no counter is right.
    NoRank,
}

pub struct RowReader<'a> {
    game: Game,
    uid: &'a str,
    lang: String,
    /// The clock the account is saved with.
    zone: i32,
    /// The clock the times of the file are read on.
    file_zone: i32,
    names: &'a Names,
    /// Zenless ranks written as 2, 3 and 4 (B, A and S), as UIGF asks.
    shifted_ranks: bool,
}

impl RowReader<'_> {
    /// A time of the file, on the clock of the account. `None` when it cannot be read or cannot be right.
    pub fn time(&self, text: &str) -> Option<String> {
        let mut time = clock::read(text, self.file_zone)?;
        if self.file_zone != self.zone {
            let moved = i64::from(self.zone - self.file_zone) * 3_600;
            time = clock::format(clock::parse(&time)? + moved);
        }
        is_possible(&time, self.names).then_some(time)
    }

    fn item_of(&self, row: &Row) -> Item {
        self.names.describe(self.game, &row.pull, false)
    }

    fn read_all(&self, rows: &[Value]) -> Rows {
        let mut read = Rows::default();
        for row in rows {
            match self.read(row) {
                Ok(row) => read.list.push(row),
                Err(Unusable::NoTimeOrType) => read.unusable += 1,
                Err(Unusable::NoRank) => read.nameless += 1,
            }
        }
        // Rows without an id are saved in the order of the file, and some tools write the newest first.
        let time = |row: Option<&Row>| row.map(|row| row.pull.time.clone());
        if time(read.list.first()) > time(read.list.last()) {
            read.list.reverse();
        }
        // The ids of older versions were not written in the order they stand for.
        read.list.sort_by(|a, b| {
            let in_second = match (a.own_id, b.own_id) {
                (true, true) => pull_id::order(&a.pull.id).cmp(&pull_id::order(&b.pull.id)),
                (a, b) => b.cmp(&a),
            };
            a.pull.time.cmp(&b.pull.time).then(in_second)
        });
        read
    }

    fn read(&self, row: &Value) -> Result<Row, Unusable> {
        let written = text_of(row, "time");
        let time = self.time(&written).ok_or(Unusable::NoTimeOrType)?;
        let wish_type = self.wish_type(row);
        if wish_type.is_empty() {
            return Err(Unusable::NoTimeOrType); // without a wish type no counter can count it
        }
        let id = text_of(row, "id");
        // Made from the time as it is in the file.
        let own_id = clock::read(&written, self.file_zone)
            .is_some_and(|time| pull_id::is_own(&id, self.game, self.uid, &wish_type, &time));
        // Our own files say which key another tool gave an item that has no id of the game yet.
        let mut item_id = text_of(row, "item_id");
        if item_id.is_empty() {
            item_id = text_of(row, "wishtory_item_id");
        }
        let name = text_of(row, "name");
        let stated: Option<u8> = text_of(row, "rank_type").parse().ok();
        // Name, kind and rarity are optional in UIGF v4: the item id says them all.
        let rank_type = match stated {
            Some(rank) if self.shifted_ranks && (2..=4).contains(&rank) => rank + 1,
            Some(rank @ 1..=5) => rank,
            _ => {
                self.names
                    .find(self.game, &item_id, &name, 0)
                    .ok_or(Unusable::NoRank)?
                    .rarity
            }
        };
        // UIGF has one language for the whole account; ours and older files also have one for a pull.
        let lang = ["wishtory_lang", "lang"]
            .into_iter()
            .map(|key| text_of(row, key))
            .find(|lang| !lang.is_empty());
        let pull = Pull {
            id,
            game: self.game.as_str().into(),
            uid: self.uid.into(),
            gacha_type: wish_type,
            gacha_id: text_of(row, "gacha_id"),
            item_id,
            name,
            item_type: text_of(row, "item_type"),
            rank_type,
            time,
            lang: lang.map_or_else(|| self.lang.clone(), |lang| normalize_lang(&lang)),
            count: text_of(row, "count").parse().unwrap_or(1),
        };
        Ok(Row { pull, own_id })
    }

    fn wish_type(&self, row: &Value) -> String {
        let stated = text_of(row, "gacha_type");
        let stated = if stated.is_empty() {
            text_of(row, "uigf_gacha_type")
        } else {
            stated
        };
        // UIGF lists only the ordinary Zenless channels, so Wishtory's own export reports a Rescreening or
        // Reverberation pull as 2 or 3 and keeps the real channel in a field of its own. It is only believed when it
        // agrees with the type next to it.
        let own = text_of(row, "wishtory_gacha_type");
        let game = self.game.as_str();
        if is_rerun_gacha_type(game, &own)
            && shared_wish_type(game, &own) == shared_wish_type(game, &stated)
        {
            own
        } else {
            stated
        }
    }
}

/// Whether a Zenless list counts its ranks as 2, 3, 4 (the game's own way, and UIGF's) or as 3, 4, 5 like the other
/// games. A 2 or a 5 settles it; without either, the items the catalog knows do.
fn ranks_are_shifted(rows: &[Value], names: &Names) -> bool {
    let ranks: Vec<(u8, &Value)> = rows
        .iter()
        .filter_map(|row| Some((text_of(row, "rank_type").parse().ok()?, row)))
        .collect();
    if ranks.iter().any(|(rank, _)| *rank == 2) {
        return true;
    }
    if ranks.iter().any(|(rank, _)| *rank == 5) {
        return false;
    }
    let votes: i64 = ranks
        .iter()
        .filter_map(|(rank, row)| {
            let item = names.find(
                Game::Nap,
                &text_of(row, "item_id"),
                &text_of(row, "name"),
                0,
            )?;
            Some(match item.rarity.checked_sub(*rank)? {
                0 => -1,
                1 => 1,
                _ => 0,
            })
        })
        .sum();
    votes >= 0
}
