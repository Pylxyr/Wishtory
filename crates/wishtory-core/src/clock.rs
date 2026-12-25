//! Server clocks. A saved time is `YYYY-MM-DD HH:MM:SS` on the clock of the account's own server, because that is
//! what the games report. Such texts sort by time, and here they turn into seconds and back when a time has to be
//! moved to another zone.

/// The UTC offsets in use anywhere in the world, in hours. Anything else in a file is a mistake.
pub const ZONES: std::ops::RangeInclusive<i32> = -12..=14;

const DAY: i64 = 86_400;

/// Days from 1970-01-01 to a date of the proleptic Gregorian calendar (Howard Hinnant's `days_from_civil`).
fn days_from_date(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year.rem_euclid(400);
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

/// The inverse of [`days_from_date`].
fn date_from_days(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days.rem_euclid(146_097);
    let year_of_era = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * of_year + 2) / 153;
    let day = of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// Seconds of the parts, or `None` when they are not a date and time that exists.
fn seconds(parts: [i64; 6]) -> Option<i64> {
    let [year, month, day, hour, minute, second] = parts;
    if !(1..=9999).contains(&year)
        || !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || !(0..24).contains(&hour)
        || !(0..60).contains(&minute)
        || !(0..60).contains(&second)
    {
        return None;
    }
    let days = days_from_date(year, month, day);
    (date_from_days(days) == (year, month, day))
        .then(|| days * DAY + hour * 3600 + minute * 60 + second)
}

/// Reads the stored form, and only that.
pub fn parse(text: &str) -> Option<i64> {
    let b = text.as_bytes();
    if b.len() != 19 {
        return None;
    }
    let number = |range: std::ops::Range<usize>| {
        b[range].iter().try_fold(0i64, |n, c| {
            c.is_ascii_digit().then(|| n * 10 + i64::from(c - b'0'))
        })
    };
    let marks = [(4, b'-'), (7, b'-'), (10, b' '), (13, b':'), (16, b':')];
    if marks.iter().any(|(at, mark)| b[*at] != *mark) {
        return None;
    }
    seconds([
        number(0..4)?,
        number(5..7)?,
        number(8..10)?,
        number(11..13)?,
        number(14..16)?,
        number(17..19)?,
    ])
}

/// Writes the stored form.
pub fn format(at: i64) -> String {
    let (year, month, day) = date_from_days(at.div_euclid(DAY));
    let of_day = at.rem_euclid(DAY);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}",
        of_day / 3600,
        of_day / 60 % 60,
        of_day % 60
    )
}

/// Reads the `Date` of an HTTP answer, like `Sun, 06 Nov 1994 08:49:37 GMT`, as seconds of UTC.
pub fn from_http(text: &str) -> Option<i64> {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let (_, date) = text.split_once(", ")?;
    let parts: Vec<&str> = date.split(' ').collect();
    let [day, month, year, time, "GMT"] = parts[..] else {
        return None;
    };
    let month = MONTHS.iter().position(|name| *name == month)? + 1;
    parse(&format!("{year}-{month:02}-{day} {time}"))
}

/// The seconds an offset such as `Z`, `+08:00`, `-0500` or `+8` stands for.
fn offset(text: &str) -> Option<i64> {
    if text == "Z" || text == "z" {
        return Some(0);
    }
    let sign = match text.as_bytes().first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let digits: String = text[1..].chars().filter(|c| *c != ':').collect();
    if digits.is_empty() || digits.len() > 4 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let number: i64 = digits.parse().ok()?;
    let (hours, minutes) = if digits.len() > 2 {
        (number / 100, number % 100)
    } else {
        (number, 0)
    };
    (hours <= 14 && minutes < 60).then_some(sign * (hours * 3600 + minutes * 60))
}

/// Reads a time that is on the clock of one zone, and writes it on the clock of another.
pub fn read_on(text: &str, zone: i32, wanted: i32) -> Option<String> {
    let time = read(text, zone)?;
    if zone == wanted {
        return Some(time);
    }
    Some(format(parse(&time)? + i64::from(wanted - zone) * 3_600))
}

/// Reads a time from somebody else's file and writes it in the stored form: `2024-1-5 3:04:05`, a `T` between date
/// and time and fractions of a second are fine. A time that says which zone it is in (`Z` or an offset) is moved to
/// the server's zone; one that does not is on the server's clock already, as UIGF asks.
pub fn read(text: &str, server_zone: i32) -> Option<String> {
    let text = text.trim();
    let (date, rest) = text.split_once(['T', 't', ' '])?;
    let rest = rest.trim_start();
    let end = rest
        .find(|c: char| !c.is_ascii_digit() && c != ':' && c != '.')
        .unwrap_or(rest.len());
    let (clock, zone) = (&rest[..end], rest[end..].trim());
    let clock = clock.split_once('.').map_or(clock, |(whole, _)| whole);
    let numbers = |text: &str, mark: char| {
        let mut parts = text.split(mark).map(|p| {
            (p.len() <= 4 && p.bytes().all(|b| b.is_ascii_digit()))
                .then(|| p.parse::<i64>().ok())
                .flatten()
        });
        let found = [parts.next()??, parts.next()??, parts.next()??];
        parts.next().is_none().then_some(found)
    };
    let [year, month, day] = numbers(date, '-')?;
    let [hour, minute, second] = numbers(clock, ':')?;
    let at = seconds([year, month, day, hour, minute, second])?;
    let moved = if zone.is_empty() {
        0
    } else {
        i64::from(server_zone) * 3600 - offset(zone)?
    };
    Some(format(at + moved))
}

/// Seconds since 1970 in UTC.
pub fn utc_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_date_of_an_answer_is_read_and_nothing_else() {
        let date = "Sun, 06 Nov 1994 08:49:37 GMT";
        assert_eq!(from_http(date), Some(784_111_777));
        for wrong in [
            "",
            "Sunday, 06-Nov-94 08:49:37 GMT",
            "Sun Nov  6 08:49:37 1994",
            "Sun, 06 Nov 1994 08:49:37 +0800",
            "Sun, 31 Feb 1994 08:49:37 GMT",
        ] {
            assert_eq!(from_http(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn seconds_and_text_are_inverses_over_leap_years_and_centuries() {
        assert_eq!(parse("1970-01-01 00:00:00"), Some(0));
        assert_eq!(parse("2024-01-05 03:04:05"), Some(1_704_423_845));
        for day in (-200_000..200_000).step_by(37) {
            let at = day * DAY + 12_345;
            assert_eq!(parse(&format(at)), Some(at), "{day}");
        }
        for wrong in [
            "2023-02-29 00:00:00",
            "2024-13-01 00:00:00",
            "2024-01-01 24:00:00",
            "2024-01-01T00:00:00",
            "2024-1-1 00:00:00",
            "",
        ] {
            assert_eq!(parse(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_time_with_a_zone_is_moved_to_the_servers_clock() {
        for (text, zone, expected) in [
            ("2024-01-05 03:04:05", 8, "2024-01-05 03:04:05"),
            ("2024-1-5 3:04:05", 8, "2024-01-05 03:04:05"),
            ("2024-01-05T03:04:05.123", 8, "2024-01-05 03:04:05"),
            ("2024-01-05T03:04:05Z", 8, "2024-01-05 11:04:05"),
            ("2024-01-05T03:04:05.5Z", -5, "2024-01-04 22:04:05"),
            ("2024-01-05T03:04:05+08:00", 8, "2024-01-05 03:04:05"),
            ("2024-01-05T03:04:05+08:00", 1, "2024-01-04 20:04:05"),
            ("2024-01-05 03:04:05 -0500", 8, "2024-01-05 16:04:05"),
            ("2024-01-05 03:04:05+8", -5, "2024-01-04 14:04:05"),
        ] {
            assert_eq!(read(text, zone).as_deref(), Some(expected), "{text}");
        }
        for wrong in [
            "",
            "yesterday",
            "2024-01-05",
            "2024-01-05 03:04",
            "2024-01-05 03:04:05 CET",
            "2024-02-30 00:00:00",
        ] {
            assert_eq!(read(wrong, 8), None, "{wrong}");
        }
    }
}
