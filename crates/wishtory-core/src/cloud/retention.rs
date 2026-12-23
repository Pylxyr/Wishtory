//! Which old backups may go. Every rule errs on the side of keeping one.

use super::drive::BackupFile;
use std::{cmp::Reverse, collections::HashSet};

/// Of this PC's backups, how many of the newest stay whatever their age.
const NEWEST: usize = 5;
/// Then the newest one of each of this many weeks and months that have any.
const WEEKS: usize = 4;
const MONTHS: usize = 6;

/// The ids of the backups `device` may delete from its own series in `set`.
///
/// * Only files this PC made itself, in the set in use. Files of other PCs, of an earlier passphrase and of releases
///   that did not say who made them are never touched.
/// * Of those, the newest 5, the newest of each of the last 4 weeks and of each of the last 6 months stay. Weeks and
///   months without a backup do not count, so a PC that was away for half a year does not lose its older ones.
/// * Every backup with more pulls than each newer one stays, however old it is. Fewer
///   pulls than before mean that some were lost on this PC (or taken out), and the older backup may be the only place
///   that still has them. How many pulls the backups of other PCs hold does not matter: they may be of another account.
pub fn removable<'a>(files: &'a [BackupFile], device: &str, set: u32) -> Vec<&'a str> {
    let mut own: Vec<(jiff::ZonedDateTime, &BackupFile)> = Vec::new();
    for file in files.iter().filter(|f| {
        f.origin
            .as_ref()
            .is_some_and(|o| o.device == device && o.set == set)
    }) {
        // Drive's own clock wrote the time. A file without a readable one is kept.
        if let Ok(at) = file.created.parse::<jiff::Timestamp>() {
            own.push((at.to_zoned_datetime(jiff::tz::TimeZone::UTC), file));
        }
    }
    own.sort_by_key(|(at, _)| Reverse(at.timestamp()));

    let mut keep: HashSet<&str> = own
        .iter()
        .take(NEWEST)
        .map(|(_, f)| f.id.as_str())
        .collect();
    let mut most = None;
    for (_, file) in &own {
        let pulls = file.origin.as_ref().and_then(|o| o.pulls);
        // One that does not say how many it holds may hold more.
        if pulls.is_none() || pulls > most {
            keep.insert(&file.id);
        }
        most = most.max(pulls);
    }
    let week = |at: &jiff::ZonedDateTime| {
        let week = at.iso_week_date();
        (week.year(), week.week())
    };
    keep_one_per(&own, week, WEEKS, &mut keep);
    keep_one_per(&own, |at| (at.year(), at.month()), MONTHS, &mut keep);

    own.iter()
        .map(|(_, f)| f.id.as_str())
        .filter(|id| !keep.contains(id))
        .collect()
}

/// Keeps the newest file of each of the `count` most recent periods that have one. `own` is sorted, newest first.
fn keep_one_per<'a>(
    own: &[(jiff::ZonedDateTime, &'a BackupFile)],
    period: impl Fn(&jiff::ZonedDateTime) -> (i16, i8),
    count: usize,
    keep: &mut HashSet<&'a str>,
) {
    let mut seen: Vec<(i16, i8)> = Vec::new();
    for (at, file) in own {
        let period = period(at);
        if !seen.contains(&period) {
            if seen.len() == count {
                return;
            }
            seen.push(period);
            keep.insert(&file.id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::drive::Origin;
    use super::*;

    fn file(id: &str, created: &str, origin: Option<(&str, u32, u64)>) -> BackupFile {
        BackupFile {
            id: id.into(),
            created: created.into(),
            size: 1,
            origin: origin.map(|(device, set, pulls)| Origin {
                device: device.into(),
                device_name: String::new(),
                set,
                pulls: Some(pulls),
            }),
        }
    }

    /// One backup a day by PC `a`, counted back from 2026-12-22 (a Tuesday), the newest first. A day has as many
    /// pulls as its number, so the newest is always the largest.
    fn daily(days: u32) -> Vec<BackupFile> {
        let newest: jiff::civil::Date = "2026-12-22".parse().unwrap();
        (0..days)
            .map(|back| {
                let day = newest.saturating_sub(jiff::Span::new().days(back));
                file(
                    &day.to_string(),
                    &format!("{day}T10:00:00.000Z"),
                    Some(("a", 0, u64::from(1000 - back))),
                )
            })
            .collect()
    }

    fn kept(files: &[BackupFile], device: &str, set: u32) -> Vec<String> {
        let gone = removable(files, device, set);
        files
            .iter()
            .map(|f| f.id.clone())
            .filter(|id| !gone.contains(&id.as_str()))
            .collect()
    }

    #[test]
    fn a_long_series_thins_out_to_days_weeks_and_months() {
        assert_eq!(
            kept(&daily(300), "a", 0),
            [
                // The newest five.
                "2026-12-22",
                "2026-12-21",
                "2026-12-20",
                "2026-12-19",
                "2026-12-18",
                // The last day of the two weeks before (2026-12-20 already stands for its own week).
                "2026-12-13",
                "2026-12-06",
                // The last day of each month.
                "2026-11-30",
                "2026-10-31",
                "2026-09-30",
                "2026-08-31",
                "2026-07-31",
            ]
        );
        assert_eq!(kept(&daily(5), "a", 0).len(), 5);
    }

    #[test]
    fn a_pause_does_not_age_backups_away() {
        // Five today, then nothing for months: the older ones still stand for their weeks and months.
        let mut files = daily(1);
        for n in 0..5 {
            files.push(file(
                &format!("now{n}"),
                &format!("2026-12-22T11:0{n}:00Z"),
                Some(("a", 0, 1)),
            ));
        }
        for (id, at) in [("may", "2026-05-03"), ("april", "2026-04-12")] {
            files.push(file(id, &format!("{at}T10:00:00Z"), Some(("a", 0, 1))));
        }
        let kept = kept(&files, "a", 0);
        assert!(kept.contains(&"may".into()) && kept.contains(&"april".into()));
    }

    #[test]
    fn only_this_pcs_own_files_of_this_set_can_go() {
        let mut files = daily(60);
        files.push(file("other-pc", "2025-01-01T00:00:00Z", Some(("b", 0, 1))));
        files.push(file(
            "old-passphrase",
            "2025-01-01T00:00:00Z",
            Some(("a", 1, 1)),
        ));
        files.push(file("old-release", "2025-01-01T00:00:00Z", None));
        files.push(file("no-time", "", Some(("a", 0, 1))));
        let gone = removable(&files, "a", 0);
        assert!(!gone.is_empty());
        for id in ["other-pc", "old-passphrase", "old-release", "no-time"] {
            assert!(!gone.contains(&id), "{id}");
        }
        assert!(removable(&files, "c", 0).is_empty());
        assert!(removable(&files, "a", 7).is_empty());
    }

    #[test]
    fn a_backup_with_more_pulls_than_every_newer_one_stays() {
        let mut files = daily(300);
        let mut add = |id: &str, at: &str, origin| files.push(file(id, at, Some(origin)));
        // Oldest first: 5000 pulls, all lost, up to 3000 again, lost again, and since then daily ones up to 1000.
        add("full", "2024-01-01T00:00:00Z", ("a", 0, 5000));
        add("growing", "2024-02-01T00:00:00Z", ("a", 0, 2000));
        add("full-again", "2024-03-01T00:00:00Z", ("a", 0, 3000));
        // However many another PC has: they may be of another account.
        add("other-pc", "2024-01-01T00:00:00Z", ("b", 0, 9000));
        let gone = removable(&files, "a", 0);
        assert!(!gone.contains(&"full") && !gone.contains(&"full-again"));
        assert!(gone.contains(&"growing"));

        // Once the newest one holds them all, the older ones have done their work.
        files.insert(
            0,
            file("restored", "2026-12-22T12:00:00Z", Some(("a", 0, 5000))),
        );
        let gone = removable(&files, "a", 0);
        assert!(gone.contains(&"full") && gone.contains(&"full-again"));

        // One that does not say how many it holds is not judged by it.
        files.push(file("silent", "2024-01-02T00:00:00Z", Some(("a", 0, 0))));
        assert!(removable(&files, "a", 0).contains(&"silent"));
        files.last_mut().unwrap().origin.as_mut().unwrap().pulls = None;
        assert!(!removable(&files, "a", 0).contains(&"silent"));
    }
}
