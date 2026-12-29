//! Large UTF-8 UIGF v4 histories. The header can come last and an account can occur
//! in several places. Index the file with one entry in memory at a time. Re-read only
//! the entries of the next UID from the same open handle and verify their contents.

use super::{ABOUT, BACKUP_SECTION, MAX_ACCOUNTS, grouped, import_v4, nicknames_in};
use crate::{
    catalog::BannerSet,
    db::Db,
    error::AppError,
    import_progress::{Control, Progress},
    models::Game,
    uigf::{ImportSummary, part::Part},
};
use ring::digest::{Digest, SHA256, digest};
use serde::de::{DeserializeSeed, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use serde_json::value::RawValue;
use std::{
    cell::Cell,
    collections::HashMap,
    fmt,
    io::{self, BufReader, Read, Seek, SeekFrom},
};

/// The maximum buffered text, both for a small file and for all entries of one UID.
pub(crate) const WINDOW: u64 = 128 * 1024 * 1024;
const HEADER: u64 = 8 * 1024 * 1024;

struct Location {
    start: u64,
    bytes: usize,
    checksum: Digest,
}

#[derive(Default)]
struct Index {
    info: Option<Box<RawValue>>,
    backup: Option<Box<RawValue>>,
    games: HashMap<Game, Vec<(String, Location)>>,
}

/// Limit what serde can allocate before it hands back a value, even on an unterminated string.
/// Count bytes delivered to the decoder, not the read-ahead inside the buffered file.
#[derive(Default)]
struct Budget<'a> {
    control: Option<&'a Control>,
    position: Cell<u64>,
    end: Cell<u64>,
    uid_bytes: Cell<u64>,
    // Keep our own explanation apart from parser errors that may quote private data.
    refusal: Cell<Option<AppError>>,
}

impl Budget<'_> {
    fn refuse<E: Error>(&self, reason: AppError) -> E {
        self.refusal.set(Some(reason));
        E::custom("cannot read this history")
    }

    fn allow(&self, bytes: u64) {
        self.end.set(self.position.get() + bytes);
    }
}

struct Limited<'a, R>(&'a mut R, &'a Budget<'a>);

impl<R: Read> Read for Limited<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let at = self.1.position.get();
        let left = self.1.end.get().saturating_sub(at);
        if left == 0 {
            self.1.refusal.set(Some(AppError::HistoryFile(
                "One part of this file is too large. Nothing was changed. Export a shorter date range as UIGF v4.",
            )));
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "one part of the file is too large. Export the history again as UIGF v4.",
            ));
        }
        let size = usize::try_from(left).unwrap_or(usize::MAX).min(buf.len());
        let n = self.0.read(&mut buf[..size])?;
        self.1.position.set(at + n as u64);
        Ok(n)
    }
}

struct Accounts<'a>(&'a Budget<'a>);
type Entries = Vec<(String, Location)>;

impl<'de> DeserializeSeed<'de> for Accounts<'_> {
    type Value = Entries;
    fn deserialize<D: Deserializer<'de>>(self, de: D) -> Result<Entries, D::Error> {
        de.deserialize_seq(self)
    }
}

impl<'de> Visitor<'de> for Accounts<'_> {
    type Value = Entries;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a list of accounts")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Entries, A::Error> {
        let mut entries = Vec::new();
        loop {
            self.0.allow(WINDOW + 1);
            let Some(raw) = seq.next_element::<Box<RawValue>>()? else {
                break;
            };
            if entries.len() == MAX_ACCOUNTS {
                return Err(self.0.refuse(super::too_many_accounts()));
            }
            let text = raw.get();
            let part = Part::checked_file(text, self.0.control).map_err(A::Error::custom)?;
            let about = part.history(&ABOUT).map_err(A::Error::custom)?;
            Part::list(about.get("list")).map_err(A::Error::custom)?;
            let uid = about.text("uid");
            let uid_bytes = self.0.uid_bytes.get() + uid.len() as u64;
            if uid_bytes > HEADER {
                return Err(self.0.refuse(AppError::HistoryFile("The account numbers take too much space. Nothing was changed. Export fewer accounts at a time.")));
            }
            self.0.uid_bytes.set(uid_bytes);
            // An object ends at its closing brace. No following delimiter belongs to it.
            let start = self.0.position.get() - text.len() as u64;
            entries.push((
                uid,
                Location {
                    start,
                    bytes: text.len(),
                    checksum: digest(&SHA256, text.as_bytes()),
                },
            ));
        }
        Ok(entries)
    }
}

impl<'de> Visitor<'de> for &Budget<'_> {
    type Value = Index;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a UIGF v4 history")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Index, A::Error> {
        let mut index = Index::default();
        let mut other = 0;
        loop {
            let start = self.position.get();
            self.allow(HEADER);
            let Some(key) = map.next_key::<String>()? else {
                break;
            };
            self.allow(HEADER);
            if key == "list"
                || super::paimon::is_backup_key(&key)
                || (key == "info" && index.info.is_some())
                || (key == BACKUP_SECTION && index.backup.is_some())
            {
                return Err(A::Error::custom(AppError::DAMAGED_HISTORY));
            }
            if let Some(game) = Game::parse(&key) {
                // A duplicate section would otherwise hide the accounts of the first one.
                if index.games.contains_key(&game) {
                    return Err(A::Error::custom(
                        "the file repeats a game section. Export the history again.",
                    ));
                }
                index
                    .games
                    .insert(game, map.next_value_seed(Accounts(self))?);
            } else {
                let raw = map.next_value::<Box<RawValue>>()?;
                Part::checked_file(raw.get(), self.control).map_err(A::Error::custom)?;
                other += self.position.get() - start;
                if other > WINDOW {
                    return Err(self.refuse(AppError::HistoryFile(
                        "There is too much data outside the lists of accounts. Nothing was changed. Export the history again as UIGF v4.",
                    )));
                }
                match key.as_str() {
                    "info" => index.info = Some(raw),
                    BACKUP_SECTION => index.backup = Some(raw),
                    _ => {}
                }
            }
        }
        Ok(index)
    }
}

#[cfg(test)]
pub(crate) fn import_large(
    db: &Db,
    banners: &BannerSet,
    source: impl Read + Seek,
) -> Result<ImportSummary, AppError> {
    read_large(db, banners, source, &Progress::default())
}

pub(crate) fn read_large(
    db: &Db,
    banners: &BannerSet,
    source: impl Read + Seek,
    progress: &Progress,
) -> Result<ImportSummary, AppError> {
    let mut source = BufReader::new(source);
    let budget = Budget {
        control: Some(&progress.control),
        ..Budget::default()
    };
    budget.allow(HEADER);
    let mut decoder = serde_json::Deserializer::from_reader(Limited(&mut source, &budget));
    // A serde type error quotes the unexpected value. It can contain private text,
    // and import errors are shown to the person and written to the log.
    let index = decoder.deserialize_map(&budget).and_then(|index| {
        decoder.end()?;
        Ok(index)
    });
    progress.control.check()?;
    let mut index = index.map_err(|error| {
        budget.refusal.take().unwrap_or_else(|| if error.is_io() {
            AppError::HistoryFile("This file could not be read. Nothing was changed. Check that the file is still available and try again.")
        } else {
            AppError::DAMAGED_HISTORY
        })
    })?;
    progress.report()?;
    let info = index.info.ok_or_else(|| {
        AppError::Format(
            "a file this large must be a UIGF v4 history. Nothing was changed. Export it again as UIGF v4.".into(),
        )
    })?;
    let info = Part::of_file(info.get())?.history(&ABOUT)?;
    let backup = index
        .backup
        .as_ref()
        .map(|raw| Part::of_file(raw.get()))
        .transpose()?;
    let nicknames = nicknames_in(backup);
    import_v4(
        db,
        banners,
        &info,
        &nicknames,
        progress,
        |reader, writer| {
            let found = !index.games.is_empty();
            for game in Game::ALL {
                for (uid, locations) in grouped(index.games.remove(&game).unwrap_or_default()) {
                    progress.control.check()?;
                    let mut room = WINDOW;
                    let mut texts = Vec::with_capacity(locations.len());
                    for location in locations {
                        room = room.checked_sub(location.bytes as u64).ok_or_else(|| {
                            AppError::Format(
                                "one account takes more than 128 MB. Nothing was changed. Export a shorter date range.".into(),
                            )
                        })?;
                        source.seek(SeekFrom::Start(location.start))?;
                        let mut bytes = vec![0; location.bytes];
                        source.read_exact(&mut bytes)?;
                        if digest(&SHA256, &bytes).as_ref() != location.checksum.as_ref() {
                            return Err(AppError::Format(
                                "the file changed while it was being read. Nothing was changed. Try again.".into(),
                            ));
                        }
                        texts.push(
                            String::from_utf8(bytes).map_err(|_| {
                                AppError::Format("the file is not UTF-8 text".into())
                            })?,
                        );
                    }
                    let mut entries = Vec::with_capacity(texts.len());
                    for text in &texts {
                        let account = Part::checked_file(text, budget.control)
                            .map_err(|_| AppError::DAMAGED_HISTORY)?
                            .history(&ABOUT)?;
                        entries.push((account, account.get("list")));
                    }
                    reader.save_group(writer, game, uid, &entries)?;
                }
            }
            Ok(found)
        },
    )
}
