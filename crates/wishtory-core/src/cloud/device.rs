//! What a backup says about the PC it was made on: a random id, so each PC only ever tidies its own backups, and
//! the name the system shows for this PC, so a person can tell the backups apart.

/// What Drive allows for one property is 124 bytes, name and value together.
const MAX_NAME_BYTES: usize = 90;
const MAX_NAME_CHARS: usize = 40;

/// This PC's name as the system shows it, or an empty text.
pub fn name() -> String {
    #[cfg(windows)]
    let raw = std::env::var("COMPUTERNAME").unwrap_or_default();
    #[cfg(not(windows))]
    let raw = ["/proc/sys/kernel/hostname", "/etc/hostname"]
        .iter()
        .find_map(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_default();
    clean_name(&raw)
}

/// One short line of visible text. Also applied to what comes back from Drive, because it is shown.
pub fn clean_name(raw: &str) -> String {
    let mut name = String::new();
    for c in raw
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_NAME_CHARS)
    {
        if name.len() + c.len_utf8() > MAX_NAME_BYTES {
            break;
        }
        name.push(c);
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_one_short_line() {
        assert_eq!(clean_name("  furina-pc\n"), "furina-pc");
        assert_eq!(clean_name("a\u{0}b\r\nc"), "abc");
        assert_eq!(clean_name(&"x".repeat(200)).len(), MAX_NAME_CHARS);
        assert!(clean_name(&"電".repeat(200)).len() <= MAX_NAME_BYTES);
        assert!(!name().contains('\n'));
    }
}
