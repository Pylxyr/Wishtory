//! Reading UIGF and SRGF files.

use super::{ImportSummary, paimon, pulls as count_pulls, text_of};
use crate::{
    clock,
    db::{AccountPulls, Db},
    error::AppError,
    identity::Names,
    models::{Game, Pull, is_rerun_gacha_type, is_uid, shared_wish_type},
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
    file.summary.added = db.merge_many(&file.accounts)?;
    Ok(file.summary)
}

/// A file that was understood but not saved yet.
#[derive(Default)]
pub struct ReadFile {
    pub summary: ImportSummary,
    pub accounts: Vec<AccountPulls>,
}

impl ReadFile {
    /// Keeps an account that has something to save. One without a usable pull must not appear in the app.
    pub fn keep(&mut self, account: AccountPulls) {
        if !account.pulls.is_empty() {
            self.summary.accounts += 1;
            self.accounts.push(account);
        }
    }
}

fn read(db: &Db, root: &Value) -> Result<ReadFile, AppError> {
    let info = root.get("info").ok_or_else(|| {
        AppError::Format("it has no \"info\" part, so it is not a UIGF or SRGF file. Export it again from the other app, as UIGF".into())
    })?;
    let mut file = ReadFile::default();
    let mut found = false;
    let word = |key: &str| info.get(key).and_then(Value::as_str);
    if let Some(version) = word("version").filter(|v| v.starts_with("v4")) {
        file.summary.format = format!("UIGF {version}");
        for game in Game::ALL {
            for account in root
                .get(game.as_str())
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                found |= read_account(db, &mut file, game, account, account.get("list"))?;
            }
        }
    } else if let Some(version) = word("srgf_version") {
        file.summary.format = format!("SRGF {version}");
        found = read_account(db, &mut file, Game::Hkrpg, info, root.get("list"))?;
    } else if let Some(version) = word("uigf_version") {
        file.summary.format = format!("UIGF {version}");
        found = read_account(db, &mut file, Game::Hk4e, info, root.get("list"))?;
    } else {
        return Err(AppError::Format(
            "its format is not one Wishtory knows. It reads UIGF v2 to v4, SRGF v1 and Paimon.moe backups".into(),
        ));
    }
    if !found {
        return Err(AppError::Format("it contains no wish history".into()));
    }
    Ok(file)
}

/// The clock of an account: what the game said when it was downloaded, else what the file says, else the region in
/// the UID.
pub fn zone_of(db: &Db, game: Game, uid: &str, stated: Option<i32>) -> Result<i32, AppError> {
    Ok(db
        .timezone_of(game, uid)?
        .or(stated)
        .unwrap_or_else(|| game.server_zone(uid)))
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

/// Reads one account. `meta` carries its UID, language and time zone (an account entry in v4, the `info` part in older
/// files). Returns whether there was one at all.
fn read_account(
    db: &Db,
    file: &mut ReadFile,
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
    if !is_uid(&uid) {
        file.summary.skipped += rows.len();
        file.summary.warnings.push(format!(
            "The {} account \"{}\" was left out: a UID has 8 to 10 digits.",
            game.display(),
            uid.chars().take(40).collect::<String>()
        ));
        return Ok(true);
    }
    let names = db.names();
    let reader = RowReader {
        game,
        uid: &uid,
        lang: text_of(meta, "lang"),
        zone: zone_of(db, game, &uid, stated_zone(meta))?,
        names: &names,
        shifted_ranks: game == Game::Nap && ranks_are_shifted(rows, &names),
    };
    let mut unusable = 0;
    let mut nameless = 0;
    let mut pulls = Vec::with_capacity(rows.len());
    for row in rows {
        match reader.read(row) {
            Ok(pull) => pulls.push(pull),
            Err(Unusable::NoTimeOrType) => unusable += 1,
            Err(Unusable::NoRank) => nameless += 1,
        }
    }
    file.summary.skipped += unusable + nameless;
    if unusable > 0 {
        file.summary.warnings.push(format!(
            "{} of UID {uid} left out: no id, no wish type, or a time that cannot be read.",
            count_pulls(unusable)
        ));
    }
    if nameless > 0 {
        file.summary.warnings.push(format!(
            "{} of UID {uid} left out: the file does not say how rare the item is and the game catalog does not know it yet. Check for a catalog update in Settings, then import the file again.",
            count_pulls(nameless)
        ));
    }
    file.keep(AccountPulls {
        game,
        tz: reader.zone,
        uid: uid.clone(),
        pulls,
    });
    Ok(true)
}

enum Unusable {
    NoTimeOrType,
    /// Neither the file nor the catalog knows the rarity, without which no counter is right.
    NoRank,
}

struct RowReader<'a> {
    game: Game,
    uid: &'a str,
    lang: String,
    zone: i32,
    names: &'a Names,
    /// Zenless ranks written as 2, 3 and 4 (B, A and S), as UIGF asks.
    shifted_ranks: bool,
}

impl RowReader<'_> {
    fn read(&self, row: &Value) -> Result<Pull, Unusable> {
        let id = text_of(row, "id");
        let time = clock::read(&text_of(row, "time"), self.zone).ok_or(Unusable::NoTimeOrType)?;
        let wish_type = self.wish_type(row);
        if id.is_empty() || wish_type.is_empty() {
            return Err(Unusable::NoTimeOrType); // without a wish type no counter can count it
        }
        let (item_id, name) = (text_of(row, "item_id"), text_of(row, "name"));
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
        Ok(Pull {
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
            lang: self.lang.clone(),
            count: text_of(row, "count").parse().unwrap_or(1),
        })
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
