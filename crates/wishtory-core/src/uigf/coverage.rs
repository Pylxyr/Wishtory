//! For which times a file has every pull, in a field of our own that other tools ignore: a history that was put together
//! from two sources with a gap between them must not look complete after it went through a file.

use super::import::RowReader;
use crate::{
    clock,
    db::Stretch,
    models::{Game, Pull},
};
use serde_json::{Map, Value, json};

const FIELD: &str = "wishtory_coverage";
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
