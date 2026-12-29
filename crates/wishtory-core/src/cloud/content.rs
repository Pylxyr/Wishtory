//! What is inside a backup before it is encrypted: how many pulls, and a hash that only changes when they do.

use crate::{error::AppError, uigf};
use ring::digest;
use serde_json::Value;

#[derive(Debug, PartialEq, Eq)]
pub struct Content {
    /// As many as the app counts: without the rows that may be another pull once more, which are in the backup too.
    pub pulls: u64,
    pub hash: String,
}

/// Measures the UIGF text of a backup. The `info` section holds the time of the export and the app's version, which
/// change every time, so it is left out of the hash.
///
/// The hash stays on this PC. In Drive it would let anyone with a copy of the same history prove that it is in there.
pub fn measure(text: &str) -> Result<Content, AppError> {
    let mut root: Value = serde_json::from_str(text)?;
    if let Some(root) = root.as_object_mut() {
        root.remove("info");
    }
    let pulls = root
        .as_object()
        .into_iter()
        .flat_map(|games| games.values())
        .filter_map(Value::as_array)
        .flatten()
        .filter_map(|account| account.get("list")?.as_array())
        .flatten()
        .filter(|row| uigf::is_counted(row))
        .count() as u64;
    let digest = digest::digest(&digest::SHA256, &serde_json::to_vec(&root)?);
    let hash = digest.as_ref().iter().fold(String::new(), |mut hex, byte| {
        use std::fmt::Write;
        let _ = write!(hex, "{byte:02x}");
        hex
    });
    Ok(Content { pulls, hash })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_of_the_export_does_not_count_as_a_change() {
        let at = |time: u32, second: &str| {
            measure(&format!(
                r#"{{"info":{{"export_timestamp":{time},"version":"v4.2"}},
                    "hk4e":[{{"uid":"1","list":[{{"id":"1"}},{{"id":"{second}"}}]}}],
                    "nap":[{{"uid":"2","list":[{{"id":"9"}}]}}],
                    "wishtory":{{"nicknames":[]}}}}"#
            ))
            .unwrap()
        };
        assert_eq!(at(1, "2").pulls, 3);
        assert_eq!(at(1, "2"), at(999, "2"));
        assert_ne!(at(1, "2").hash, at(1, "3").hash);
        assert_eq!(at(1, "2").hash.len(), 64);
        assert!(measure("not json").is_err());
    }
}
