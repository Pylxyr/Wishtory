//! When something that happens "once a day" is due again.

/// Whether `interval` seconds have passed since `last` (Unix seconds). A time in the future was written while the
/// clock was wrong. Believing it would stop the checks until that date, so it counts as due.
pub fn due(last: Option<i64>, now: i64, interval: i64) -> bool {
    last.is_none_or(|last| last > now || now - last >= interval)
}

#[cfg(test)]
mod tests {
    use super::due;

    #[test]
    fn due_after_the_interval_and_when_the_clock_was_wrong() {
        assert!(due(None, 1000, 100));
        assert!(!due(Some(950), 1000, 100));
        assert!(!due(Some(1000), 1000, 100));
        assert!(due(Some(900), 1000, 100));
        assert!(due(Some(5000), 1000, 100), "a stamp from the future");
        assert!(due(Some(i64::MIN / 2), 1000, 100));
    }
}
