//! Account nicknames. This is the only place that decides what may be stored as one, and the database
//! methods that write a nickname all go through it, so no caller can store something it would refuse.

use crate::error::AppError;

/// Longest nickname, counted in characters (what a person sees), not bytes.
pub const MAX_NICKNAME_CHARS: usize = 40;

/// Anything longer than this is refused before it is looked at: no real nickname is near it.
const MAX_RAW_BYTES: usize = 1024;

/// Characters that draw nothing or that reorder the text around them. A nickname containing one could be
/// made to look like another name, or to hide text, so none is accepted.
fn is_invisible(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}' // soft hyphen
            | '\u{034F}' // combining grapheme joiner
            | '\u{061C}' // Arabic letter mark
            | '\u{115F}' | '\u{1160}' // Hangul choseong and jungseong fillers
            | '\u{17B4}' | '\u{17B5}' // Khmer inherent vowels
            | '\u{180E}' // Mongolian vowel separator
            | '\u{200B}'..='\u{200F}' // zero-width characters and the left/right marks
            | '\u{2028}' | '\u{2029}' // line and paragraph separators
            | '\u{202A}'..='\u{202E}' // bidirectional embeddings and overrides
            | '\u{2060}'..='\u{206F}' // word joiner, invisible operators, bidirectional isolates
            | '\u{2800}' // braille pattern blank
            | '\u{3164}' | '\u{FFA0}' // Hangul filler, halfwidth Hangul filler
            | '\u{FEFF}' // zero-width no-break space
            | '\u{FFF9}'..='\u{FFFB}' // interlinear annotation
            | '\u{E0000}'..='\u{E007F}' // tag characters
    )
}

/// Returns the nickname as it will be stored: trimmed, and empty when the person cleared it.
///
/// # Errors
/// When it is longer than [`MAX_NICKNAME_CHARS`] or has a control or invisible character. The messages are
/// written to be shown to the person as they are.
pub fn clean_nickname(raw: &str) -> Result<String, AppError> {
    let too_long = || {
        AppError::Message(format!(
            "A nickname can be at most {MAX_NICKNAME_CHARS} characters."
        ))
    };
    if raw.len() > MAX_RAW_BYTES {
        return Err(too_long());
    }
    let name = raw.trim();
    if name.chars().count() > MAX_NICKNAME_CHARS {
        return Err(too_long());
    }
    if name.chars().any(|c| c.is_control() || is_invisible(c)) {
        return Err(AppError::Message(
            "A nickname cannot contain control or invisible characters.".into(),
        ));
    }
    Ok(name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(raw: &str) -> String {
        clean_nickname(raw).unwrap()
    }

    #[test]
    fn trims_and_allows_clearing() {
        assert_eq!(ok("  Lumine  "), "Lumine");
        assert_eq!(ok(""), "");
        assert_eq!(
            ok(" \u{3000} "),
            "",
            "whitespace of any kind counts as blank"
        );
    }

    #[test]
    fn counts_characters_not_bytes() {
        assert_eq!(ok(&"é".repeat(MAX_NICKNAME_CHARS)).chars().count(), 40);
        assert_eq!(ok(&"🌟".repeat(MAX_NICKNAME_CHARS)).chars().count(), 40);
        assert!(clean_nickname(&"x".repeat(MAX_NICKNAME_CHARS + 1)).is_err());
        assert!(clean_nickname(&"🌟".repeat(MAX_NICKNAME_CHARS + 1)).is_err());
        assert!(
            clean_nickname(&" ".repeat(5000)).is_err(),
            "huge input is refused unread"
        );
    }

    #[test]
    fn refuses_control_and_invisible_characters() {
        for bad in [
            "a\tb",
            "a\nb",
            "a\u{0}b",
            "a\u{7f}b",
            "a\u{85}b",
            "\u{202E}evil",
            "a\u{200B}b",
            "x\u{FEFF}",
            "x\u{2028}y",
            "a\u{2066}b",
            "a\u{00AD}b",
            "a\u{E0041}b",
            "\u{3164}\u{3164}",
            "a\u{FFA0}",
            "\u{115F}x",
            "x\u{1160}",
            "a\u{034F}b",
            "a\u{17B4}",
            "\u{2800}",
        ] {
            assert!(clean_nickname(bad).is_err(), "{bad:?} must be refused");
        }
    }

    #[test]
    fn ordinary_text_is_kept_exactly() {
        for fine in [
            "Lumine ✦ 光",
            "O'Brien \"the Traveler\" <b>",
            "x'); DROP TABLE accounts;--",
            "Ünïcödé · Ελληνικά · العربية",
        ] {
            assert_eq!(ok(fine), fine);
        }
    }
}
