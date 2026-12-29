//! Signed documents: which key they must be signed with, and how they are read.

use crate::nickname::visible;
use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use ring::signature::{ED25519, UnparsedPublicKey};
use serde::{
    Deserialize,
    de::{DeserializeOwned, Deserializer, IgnoredAny, SeqAccess, Visitor},
};
use std::{collections::BTreeMap, fmt, marker::PhantomData};

const PINNED_PUBLIC_KEY: &str = include_str!("../../../../catalog/catalog-public-key.txt");

/// A JSON document the app ships with and can update at runtime from a signed envelope.
pub trait Feed: Clone + PartialEq + Send + Sync + 'static {
    /// What a person would call it, for messages.
    const LABEL: &'static str;
    /// Its file is `<ASSET>.envelope.json`, its cache folder `<ASSET>-cache` and its counter `<ASSET>_version`.
    const ASSET: &'static str;
    /// Largest accepted document; the envelope limit is derived from it.
    const MAX_BYTES: usize;
    fn bundled() -> Self;
    /// Starts with [`read_document`], which makes sure the document is one of this feed.
    fn parse_and_validate(bytes: &[u8]) -> Result<Self, String>;
    /// Monotonic; an update is only installed when this is higher than the current one.
    fn version(&self) -> u64;
}

pub(super) fn max_envelope_bytes<F: Feed>() -> usize {
    F::MAX_BYTES * 4 / 3 + 2048
}

// ---------------------------------------------------------------------------------------------
// Reading
// ---------------------------------------------------------------------------------------------

/// The counter of every feed. A document carries exactly one of them, and that is what tells the feeds apart: all
/// are signed with the same key and the envelope does not name its contents, so without this check a signed banner
/// list could be served in the place of the catalog.
#[derive(Deserialize)]
struct Counters {
    schema_version: Option<u32>,
    catalog_version: Option<u64>,
    banners_version: Option<u64>,
    rules_version: Option<u64>,
    manifest_version: Option<u64>,
    generated_at: Option<String>,
}

/// Reads a document after checking its size, that it belongs to feed `F` and to no other, and the head that all
/// feeds share.
pub(crate) fn read_document<F: Feed, D: DeserializeOwned>(bytes: &[u8]) -> Result<D, String> {
    let label = F::LABEL;
    if bytes.is_empty() || bytes.len() > F::MAX_BYTES {
        return Err(format!("the {label} is empty or too large"));
    }
    let head: Counters =
        serde_json::from_slice(bytes).map_err(|e| format!("the {label} is not valid: {e}"))?;
    let counters = [
        ("catalog", head.catalog_version),
        ("banners", head.banners_version),
        ("rules", head.rules_version),
        ("manifest", head.manifest_version),
    ];
    if counters
        .iter()
        .any(|(asset, version)| (*asset == F::ASSET) != version.is_some())
    {
        return Err(format!("this is another document, not the {label}"));
    }
    if head.schema_version != Some(1) {
        return Err(format!(
            "the {label} has a format this version of Wishtory does not know"
        ));
    }
    if counters.iter().any(|(_, version)| *version == Some(0)) {
        return Err(format!("the {label} has no version"));
    }
    if head.generated_at.is_none_or(|at| !is_text(&at, 40)) {
        return Err(format!("the {label} does not say when it was made"));
    }
    serde_json::from_slice(bytes).map_err(|e| format!("the {label} is not valid: {e}"))
}

/// Text that can be shown: something in it, not longer than `max` bytes, and no control or invisible characters.
pub(super) fn is_text(text: &str, max: usize) -> bool {
    !text.trim().is_empty() && text.len() <= max && visible(text) == text
}

/// A part of a document that this version may not be able to read.
#[derive(Deserialize)]
#[serde(untagged)]
enum Part<T> {
    Read(T),
    Unread(#[allow(dead_code, reason = "takes the part's place")] IgnoredAny),
}

/// A list that is read row by row. A row this version cannot read is counted instead of refusing the document.
pub(super) struct Rows<T> {
    pub read: Vec<T>,
    pub unread: usize,
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Rows<T> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct List<T>(PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for List<T> {
            type Value = Rows<T>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a list")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut list: A) -> Result<Rows<T>, A::Error> {
                let mut rows = Rows {
                    read: Vec::new(),
                    unread: 0,
                };
                while let Some(row) = list.next_element()? {
                    match row {
                        Part::Read(row) => rows.read.push(row),
                        Part::Unread(_) => rows.unread += 1,
                    }
                }
                Ok(rows)
            }
        }
        from.deserialize_seq(List(PhantomData))
    }
}

/// The same for a field of a document whose own type stays a plain list.
pub(crate) fn read_rows<'de, D, T>(from: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Rows::deserialize(from).map(|rows| rows.read)
}

/// Reads a map and leaves out the entries this version cannot read.
pub(crate) fn read_entries<'de, D, T>(from: D) -> Result<BTreeMap<String, T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    let entries = BTreeMap::<String, Part<T>>::deserialize(from)?;
    Ok(entries
        .into_iter()
        .filter_map(|(key, part)| match part {
            Part::Read(value) => Some((key, value)),
            Part::Unread(_) => None,
        })
        .collect())
}

impl<T> Rows<T> {
    /// Keeps the rows `usable` accepts and returns them with the number of rows left out in all.
    pub fn keep(self, usable: impl FnMut(&T) -> bool) -> (Vec<T>, usize) {
        let mut rows = self.read;
        let before = rows.len();
        rows.retain(usable);
        let left_out = self.unread + before - rows.len();
        (rows, left_out)
    }
}

// ---------------------------------------------------------------------------------------------
// Signatures
// ---------------------------------------------------------------------------------------------

/// Checks the signature and only then reads the document. `key` replaces the pinned keys in tests.
pub(super) fn open_envelope<F: Feed>(envelope: &[u8], key: Option<&[u8]>) -> Result<F, String> {
    let Some(key) = key else {
        let mut failure = None;
        for key in pinned_keys(PINNED_PUBLIC_KEY)? {
            match open_with_key(envelope, &key) {
                Ok(document) => return Ok(document),
                Err(e) => failure = Some(e),
            }
        }
        return Err(failure.unwrap_or_else(|| "the key built into Wishtory is not valid".into()));
    };
    open_with_key(envelope, key)
}

/// The pinned keys: one base64 key per line (blank lines and `#` comments are ignored). Normally
/// there is one. While the signing key is being replaced both the old and the new key are listed, so
/// every installed app accepts feeds signed with either until the old one is dropped (see
/// docs/game-catalog-updates.md, "Replacing the signing key").
fn pinned_keys(text: &str) -> Result<Vec<Vec<u8>>, String> {
    let keys: Option<Vec<_>> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| BASE64.decode(line).ok().filter(|key| key.len() == 32))
        .collect();
    keys.filter(|keys| (1..=2).contains(&keys.len()))
        .ok_or_else(|| "the key built into Wishtory is not valid".into())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SignedEnvelope {
    payload: String,
    signature: String,
}

fn open_with_key<F: Feed>(envelope: &[u8], key: &[u8]) -> Result<F, String> {
    let label = F::LABEL;
    if envelope.is_empty() || envelope.len() > max_envelope_bytes::<F>() {
        return Err(format!("the file of the {label} is empty or too large"));
    }
    let damaged = || format!("the file of the {label} is damaged");
    let envelope: SignedEnvelope = serde_json::from_slice(envelope).map_err(|_| damaged())?;
    let payload = BASE64.decode(envelope.payload).map_err(|_| damaged())?;
    let signature = BASE64
        .decode(envelope.signature.trim())
        .map_err(|_| damaged())?;
    if !signature_matches(&payload, &signature, key) {
        return Err(format!("the signature of the {label} is wrong"));
    }
    F::parse_and_validate(&payload)
}

fn signature_matches(bytes: &[u8], signature: &[u8], key: &[u8]) -> bool {
    UnparsedPublicKey::new(&ED25519, key)
        .verify(bytes, signature)
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::{super::testkit, *};
    use crate::{
        catalog::{BannerSet, Catalog, Manifest},
        rules::RuleSet,
    };

    #[test]
    fn verifies_an_ed25519_signature_and_rejects_modified_bytes() {
        let key = testkit::public_key();
        let signature = testkit::keypair().sign(b"signed bytes");
        assert!(signature_matches(b"signed bytes", signature.as_ref(), &key));
        assert!(!signature_matches(b"modified", signature.as_ref(), &key));
        assert!(!signature_matches(b"signed bytes", b"invalid", &key));
    }

    #[test]
    fn an_envelope_opens_only_with_its_key_and_its_own_payload() {
        let key = testkit::public_key();
        let envelope = testkit::sign_catalog(3);
        let catalog: Catalog = open_envelope(&envelope, Some(&key)).unwrap();
        assert_eq!(catalog.catalog_version, 3);
        // Signed, but not with the key built into the app.
        assert!(open_envelope::<Catalog>(&envelope, None).is_err());
        assert!(open_envelope::<Catalog>(&envelope, Some(&[1; 32])).is_err());
        // Another payload under the same signature.
        let mut tampered: serde_json::Value = serde_json::from_slice(&envelope).unwrap();
        let mut payload = BASE64
            .decode(tampered["payload"].as_str().unwrap())
            .unwrap();
        payload[10] ^= 1;
        tampered["payload"] = BASE64.encode(payload).into();
        let error = open_envelope::<Catalog>(tampered.to_string().as_bytes(), Some(&key));
        assert!(error.unwrap_err().contains("signature"));
        assert!(open_envelope::<Catalog>(b"", Some(&key)).is_err());
        let too_large = vec![b' '; max_envelope_bytes::<Catalog>() + 1];
        assert!(open_envelope::<Catalog>(&too_large, Some(&key)).is_err());
    }

    #[test]
    fn a_signed_document_never_passes_as_another() {
        let key = testkit::public_key();
        let e = testkit::envelopes(2, 5, 6, 3);
        let files = [&e.catalog, &e.banners, &e.rules, &e.manifest];
        for (at, file) in files.into_iter().enumerate() {
            let opens = [
                open_envelope::<Catalog>(file, Some(&key)).map(drop),
                open_envelope::<BannerSet>(file, Some(&key)).map(drop),
                open_envelope::<RuleSet>(file, Some(&key)).map(drop),
                open_envelope::<Manifest>(file, Some(&key)).map(drop),
            ];
            for (feed, opened) in opens.into_iter().enumerate() {
                assert_eq!(opened.is_ok(), feed == at, "{feed} {at} {opened:?}");
            }
        }
        // Not even one that has everything the other needs, now that unknown fields are ignored.
        let mut both = testkit::json(&Catalog::bundled());
        both["banners_version"] = 9.into();
        both["banners"] = testkit::json(&BannerSet::bundled())["banners"].clone();
        let both = testkit::sign(both.to_string().as_bytes());
        assert!(open_envelope::<Catalog>(&both, Some(&key)).is_err());
        assert!(open_envelope::<BannerSet>(&both, Some(&key)).is_err());
    }

    #[test]
    fn the_head_of_a_document_is_required() {
        for (field, value) in [
            ("schema_version", serde_json::json!(2)),
            ("schema_version", serde_json::Value::Null),
            ("catalog_version", serde_json::json!(0)),
            ("generated_at", serde_json::json!(" ")),
            ("generated_at", serde_json::json!("x".repeat(500))),
        ] {
            let mut document = testkit::json(&Catalog::bundled());
            document[field] = value;
            assert!(
                Catalog::parse_and_validate(document.to_string().as_bytes()).is_err(),
                "{field}"
            );
        }
        assert!(Catalog::parse_and_validate(b"").is_err());
        assert!(Catalog::parse_and_validate(&vec![b' '; Catalog::MAX_BYTES + 1]).is_err());
    }

    #[test]
    fn text_that_does_not_show_what_it_is_is_refused() {
        for good in [
            "Kamisato Ayaka",
            "Mavuika: \"Ode\"",
            "ジン",
            "می\u{200C}خواهم",
        ] {
            assert!(is_text(good, 80), "{good}");
        }
        for bad in [
            "",
            "  ",
            "\u{200B}",
            "a\nb",
            "Aya\u{200B}ka",
            "\u{202E}akayA",
            "\u{2066}Ayaka\u{2069}",
            &"x".repeat(81),
        ] {
            assert!(!is_text(bad, 80), "{}", bad.escape_unicode());
        }
    }

    #[test]
    fn the_pinned_key_file_holds_one_key_or_two_during_a_replacement() {
        let a = BASE64.encode([1u8; 32]);
        let b = BASE64.encode([2u8; 32]);
        assert_eq!(pinned_keys(&format!("{a}\n")).unwrap().len(), 1);
        let two = format!("# old key, until the next release\n{a}\n\n{b}\n");
        assert_eq!(pinned_keys(&two).unwrap().len(), 2);
        for bad in [
            "",
            "# only a comment\n",
            "not base64!",
            &format!("{a}\n{b}\n{a}"),
            &BASE64.encode([1u8; 31]),
        ] {
            assert!(pinned_keys(bad).is_err(), "{bad}");
        }
        // The key actually pinned in this repository must parse.
        assert!(pinned_keys(PINNED_PUBLIC_KEY).is_ok());
    }
}
