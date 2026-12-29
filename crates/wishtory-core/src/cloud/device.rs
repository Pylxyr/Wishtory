//! What a backup says about the PC it was made on: a random id, so each PC only ever tidies its own backups, and
//! the name the system shows for this PC, so a person can tell the backups apart.

use crate::nickname::visible;
use ring::digest;
use std::fmt::Write as _;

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

/// What tells this machine from every other: the id its operating system was given when it was installed, or its name
/// when there is none. It is not stored or sent as it is; [`sign`] is what the settings keep.
pub fn machine() -> String {
    #[cfg(windows)]
    let id = windows_registry::LOCAL_MACHINE
        .open(r"SOFTWARE\Microsoft\Cryptography")
        .and_then(|key| key.get_string("MachineGuid"))
        .ok();
    #[cfg(not(windows))]
    let id = ["/etc/machine-id", "/var/lib/dbus/machine-id"]
        .iter()
        .find_map(|path| std::fs::read_to_string(path).ok());
    id.map(|id| id.trim().to_string())
        .filter(|id| !id.is_empty())
        .unwrap_or_else(name)
}

/// The sign that the id `device` was made on `machine`. It is kept next to the id, because the settings travel: a data
/// folder is copied to a new PC, or Windows takes it along to every PC a person signs in on. Two PCs with one id would
/// delete each other's backups.
pub fn sign(device: &str, machine: &str) -> String {
    let digest = digest::digest(
        &digest::SHA256,
        format!("wishtory {device} {machine}").as_bytes(),
    );
    digest.as_ref()[..8]
        .iter()
        .fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

/// One short line of visible text. Also applied to what comes back from Drive, because it is shown.
pub fn clean_name(raw: &str) -> String {
    let mut name = String::new();
    for c in visible(raw).trim().chars().take(MAX_NAME_CHARS) {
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
        // A backup in the person's Drive could call itself anything. This one would read "furina-pc" backwards.
        assert_eq!(clean_name("\u{202E}cp-aniruf\u{202C}"), "cp-aniruf");
        assert_eq!(
            clean_name("\u{200B} furina\u{200B}-pc \u{FEFF}"),
            "furina-pc"
        );
        assert_eq!(
            clean_name("می\u{200C}خواهم"),
            "می\u{200C}خواهم",
            "needed in Persian"
        );
    }

    #[test]
    fn the_sign_changes_with_the_machine_and_does_not_name_it() {
        let here = machine();
        assert!(!here.is_empty() && here.trim() == here);
        assert_eq!(sign("ID", &here), sign("ID", &machine()));
        assert_ne!(sign("ID", &here), sign("ID", "another"));
        assert!(!sign("ID", "furina-pc").contains("furina"));
    }
}
