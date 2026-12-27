//! For which times a file has every pull, in a field of our own that other tools ignore: a history that was put together
//! from two sources with a gap between them must not look complete after it went through a file. What the person has said
//! about such a gap is in another one.

use super::import::RowReader;
use crate::{
    clock,
    db::{Answer, Between, Missing, Stretch},
    models::{Game, Pull},
};
use serde::Deserialize;
use serde_json::{Map, Value, json};

const FIELD: &str = "wishtory_coverage";
/// Each with its first and last second, null for everything before, what is missing in it, and in how many seconds of it
/// there are pulls.
const ANSWERS: &str = "wishtory_answers";
/// More than any history has; a file that claims more is read no further.
const MOST: usize = 500;
/// The end of the newest stretch is only written to this precision. Every refresh moves it, and a cloud backup is only
/// made again when its text changed.
const STEP: i64 = 30 * 86_400;

/// Adds the field to an account. It is there even when there is nothing to say, because it also shows that the file is
/// from a version that keeps every pull once.
pub fn write(account: &mut Value, coverage: &[Stretch], pulls: &[Pull]) {
    let newest = pulls.last().and_then(|p| clock::parse(&p.time));
    let mut pools: Map<String, Value> = Map::new();
    for stretch in coverage {
        let to = newest.map_or(stretch.to, |newest| {
            if stretch.to > newest {
                newest.max(stretch.to - stretch.to.rem_euclid(STEP))
            } else {
                stretch.to
            }
        });
        let written = json!([clock::format(stretch.from), clock::format(to)]);
        match pools.get_mut(&stretch.wish_type) {
            Some(Value::Array(known)) => known.push(written),
            _ => {
                pools.insert(stretch.wish_type.clone(), json!([written]));
            }
        }
    }
    if let Some(fields) = account.as_object_mut() {
        fields.insert(FIELD.into(), Value::Object(pools));
    }
}

/// Adds what the person has said, if that is anything.
pub fn write_answers(account: &mut Value, answers: &[Answer]) {
    let rows = answers.iter().map(|answer| {
        let Between { from, to } = answer.between;
        json!([
            from.map(clock::format),
            clock::format(to),
            answer.missing,
            answer.moments
        ])
    });
    let rows: Vec<Value> = rows.collect();
    if let (Some(fields), false) = (account.as_object_mut(), rows.is_empty()) {
        fields.insert(ANSWERS.into(), Value::Array(rows));
    }
}

pub fn read_answers(account: &Value, times: &RowReader<'_>) -> Vec<Answer> {
    let rows = account.get(ANSWERS).and_then(Value::as_array);
    let read = |row: &Value| {
        let at = |end: usize| clock::parse(&times.time(row.get(end)?.as_str()?)?);
        let from = match row.get(0)? {
            Value::Null => None,
            _ => Some(at(0)?),
        };
        let answer = Answer {
            between: Between { from, to: at(1)? },
            missing: Missing::deserialize(row.get(2)?).ok()?,
            moments: row.get(3)?.as_i64()?,
        };
        Some(answer).filter(|answer| answer.between.begin() <= answer.between.to)
    };
    rows.into_iter()
        .flatten()
        .take(MOST)
        .filter_map(read)
        .collect()
}

/// Whether the file says for which times it is complete, which every version does that keeps each pull once.
pub fn is_stated(account: &Value) -> bool {
    account.get(FIELD).is_some_and(Value::is_object)
}

/// `None` when the file does not have the field.
pub fn read(account: &Value, game: Game, times: &RowReader<'_>) -> Option<Vec<Stretch>> {
    let pools = account.get(FIELD)?.as_object()?;
    let mut coverage = Vec::new();
    for pool in game.pools() {
        let wish_type = pool.wish_types[0];
        let stretches = pools.get(wish_type).and_then(Value::as_array);
        for stretch in stretches.into_iter().flatten().take(MOST) {
            let at = |end: usize| clock::parse(&times.time(stretch.get(end)?.as_str()?)?);
            if let (Some(from), Some(to)) = (at(0), at(1))
                && from <= to
            {
                coverage.push(Stretch {
                    wish_type: wish_type.into(),
                    from,
                    to,
                });
            }
        }
    }
    Some(coverage)
}
