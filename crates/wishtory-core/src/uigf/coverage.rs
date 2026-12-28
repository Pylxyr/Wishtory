//! For which times a file has every pull, in a field of our own that other tools ignore: a history that was put together
//! from two sources with a gap between them must not look complete after it went through a file. What the person has said
//! about such a gap is in another one.

use super::{
    import::{About, RowReader},
    part::Part,
};
use crate::{
    clock,
    db::{Answer, Between, Missing, Stretch},
    models::{Game, PoolSpec, Pull},
};
use serde_json::{Map, Value, json};

pub const FIELD: &str = "wishtory_coverage";
/// Each with its first and last second, null for everything before, what is missing in it, and in how many seconds of it
/// there are pulls.
pub const ANSWERS: &str = "wishtory_answers";
/// More than any history has; a file that claims more is read no further.
const MOST: usize = 500;
/// The end of the newest stretch is only written to this precision. Every refresh moves it, and a cloud backup is only
/// made again when its text changed.
const STEP: i64 = 30 * 86_400;

/// The reader has room for one list of answers and one list per wish.
pub(super) fn fits(stretches: &[Stretch], answers: &[Answer]) -> bool {
    let mut counts = std::collections::HashMap::new();
    answers.len() <= MOST
        && stretches.iter().all(|stretch| {
            let count = counts.entry(&stretch.wish_type).or_insert(0);
            *count += 1;
            *count <= MOST
        })
}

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

pub fn read_answers(account: &About<'_>, times: &RowReader<'_>) -> Vec<Answer> {
    let read = |row: Part<'_>| {
        let [from, to, missing, moments] = first(row)?;
        let answer = Answer {
            between: Between {
                from: if from.is_null() {
                    None
                } else {
                    Some(moment(from, times)?)
                },
                to: moment(to, times)?,
            },
            missing: missing.read::<Missing>()?,
            moments: moments.read()?,
        };
        Some(answer).filter(|answer| answer.between.begin() <= answer.between.to)
    };
    let rows = account.get(ANSWERS).map(|rows| rows.items(MOST).0);
    rows.into_iter().flatten().filter_map(read).collect()
}

/// The first items of a list that has at least so many.
fn first<const N: usize>(list: Part<'_>) -> Option<[Part<'_>; N]> {
    list.items(N).0.try_into().ok()
}

fn moment(text: Part<'_>, times: &RowReader<'_>) -> Option<i64> {
    clock::parse(&times.time(super::part::clean("time", &text.string()?))?)
}

/// Whether the file says for which times it is complete, which every version does that keeps each pull once.
pub fn is_stated(account: &About<'_>) -> bool {
    account.get(FIELD).is_some_and(Part::is_object)
}

/// `None` when the file does not have the field.
pub fn read(account: &About<'_>, game: Game, times: &RowReader<'_>) -> Option<Vec<Stretch>> {
    let pools = account.get(FIELD).filter(|pools| pools.is_object())?;
    let mut lists = vec![None; game.pools().len()];
    pools.each_field(|wish_type, list| {
        let is_it = |pool: &PoolSpec| pool.wish_types[0] == wish_type;
        if let Some(at) = game.pools().iter().position(is_it) {
            lists[at] = Some(list);
        }
    });
    let mut coverage = Vec::new();
    for (pool, list) in game.pools().iter().zip(lists) {
        let wish_type = pool.wish_types[0];
        let stretches = list.map(|list| list.items(MOST).0);
        for stretch in stretches.into_iter().flatten() {
            let ends = first(stretch)
                .and_then(|[from, to]| Some((moment(from, times)?, moment(to, times)?)));
            if let Some((from, to)) = ends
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
