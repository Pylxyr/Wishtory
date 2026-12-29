//! A sound `SQLite` index can still point to values the app cannot read.
//! Walk each table once, borrowing text from the current row. A local copy
//! can be larger than a portable export and may have old account labels.

use super::{IMPORTED, RESTORED, parse_id};
use crate::{clock, db::Source, models::Game, nickname};
use rusqlite::{Connection, Row, types::Type};

fn all(
    copy: &Connection,
    sql: &str,
    valid: impl Fn(&Row<'_>) -> rusqlite::Result<bool>,
) -> rusqlite::Result<bool> {
    let mut statement = copy.prepare(sql)?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        if !valid(row)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn text<'a>(row: &'a Row<'_>, at: usize) -> rusqlite::Result<&'a str> {
    row.get_ref(at)?
        .as_str()
        .map_err(|why| rusqlite::Error::FromSqlConversionFailure(at, Type::Text, Box::new(why)))
}

fn visible(value: &str) -> bool {
    // The same scalar guard as for incoming files, before allocating for Unicode.
    value.len() <= 1024 * 1024 && nickname::is_visible(value)
}

fn key(value: &str) -> bool {
    !value.trim().is_empty() && visible(value)
}

fn flag(row: &Row<'_>, at: usize) -> rusqlite::Result<bool> {
    Ok(matches!(row.get::<_, i64>(at)?, 0 | 1))
}

fn intervals(copy: &Connection) -> rusqlite::Result<bool> {
    // Stored seconds must be representable on the calendar used by the app.
    let first = clock::parse("0001-01-01 00:00:00").unwrap();
    let last = clock::parse("9999-12-31 23:59:59").unwrap();
    let valid = |row: &Row<'_>| -> rusqlite::Result<bool> {
        let from = row.get::<_, Option<i64>>(0)?.unwrap_or(first);
        let to = row.get::<_, i64>(1)?;
        Ok(first <= from && from <= to && to <= last)
    };
    Ok(all(
        copy,
        "SELECT from_at, to_at, wish_type FROM coverage",
        |row| Ok(valid(row)? && key(text(row, 2)?)),
    )? && all(
        copy,
        "SELECT from_at, to_at, missing, moments FROM answers",
        |row| Ok(valid(row)? && flag(row, 2)? && row.get::<_, i64>(3)? >= 0),
    )?)
}

fn metadata(copy: &Connection) -> rusqlite::Result<bool> {
    Ok(all(
        copy,
        "SELECT wish_type, complete_to FROM sync_marks",
        |row| Ok(key(text(row, 0)?) && key(text(row, 1)?)),
    )? && all(
        copy,
        "SELECT step, safety_copy_id, state, added FROM last_steps",
        |row| {
            let _: u32 = row.get(3)?;
            Ok(matches!(text(row, 0)?, IMPORTED | RESTORED)
                && parse_id(text(row, 1)?).is_some()
                && text(row, 2)?.split('\n').all(visible))
        },
    )? && all(
        copy,
        "SELECT safety_copy_id, pulls_saved_twice, pulls_maybe_twice, pulls_brought_back, pulls_without_rarity FROM upgrade_notice",
        |row| {
            for at in 1..=4 {
                let _: u32 = row.get(at)?;
            }
            Ok(parse_id(text(row, 0)?).is_some())
        },
    )?)
}

pub(super) fn readable(copy: &Connection) -> rusqlite::Result<bool> {
    let accounts = all(
        copy,
        "SELECT game, uid, nickname, timezone, revision FROM accounts",
        |row| {
            let name = text(row, 2)?;
            Ok(key(text(row, 0)?)
                && key(text(row, 1)?)
                && nickname::clean_nickname(name).is_ok_and(|clean| clean == name)
                && clock::ZONES.contains(&row.get(3)?)
                && (0..i64::MAX).contains(&row.get(4)?))
        },
    )?;
    let items = all(
        copy,
        "SELECT game, item_id, name, kind, rank, rank_from, lang FROM items",
        |row| {
            let game = text(row, 0)?;
            let rank: u8 = row.get(4)?;
            let origin: u8 = row.get(5)?;
            // Upgrades preserve the raw scale of games this version doesn't know.
            let known = Game::parse(game).is_some();
            Ok(key(game)
                && visible(text(row, 1)?)
                && visible(text(row, 2)?)
                && visible(text(row, 3)?)
                && visible(text(row, 6)?)
                && origin <= 3
                && (!known || matches!((rank, origin), (0, 3) | (3..=5, 0..=2))))
        },
    )?;
    let pulls = all(
        copy,
        "SELECT id, time, wish_type, gacha_id, source, count, maybe_twice, is_proven, channel_is_known FROM pulls",
        |row| {
            let _: Source = row.get(4)?;
            let _: u32 = row.get(5)?;
            Ok(key(text(row, 0)?)
                && clock::parse(text(row, 1)?).is_some()
                && key(text(row, 2)?)
                && visible(text(row, 3)?)
                && flag(row, 6)?
                && flag(row, 7)?
                && flag(row, 8)?)
        },
    )?;
    Ok(accounts && items && pulls && intervals(copy)? && metadata(copy)?)
}
