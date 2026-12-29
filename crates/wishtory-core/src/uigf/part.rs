//! The JSON of a file, read without a tree of it. A value of a tree takes 32 bytes and more, so that 64 MB of zeros would
//! fill two gigabytes, and even a large honest history a multiple of its own size. Here a part of the file is only the
//! place where it stands in the text, and is read when somebody asks for what is in it.

use crate::{
    error::AppError,
    import_progress::{Control, Progress},
    nickname,
};
use serde::{
    Deserialize, Deserializer,
    de::{DeserializeSeed, Error, IgnoredAny, MapAccess, SeqAccess, Visitor},
};
use serde_json::{Number, value::RawValue};
use std::{borrow::Cow, fmt};

/// Some value of a file, as it is written there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Part<'a>(&'a str);

/// File text is optional. Reject a whole bad value before comparison, never splice
/// together pieces of an id or turn half of a name into a different catalog item.
/// Count characters, so names in any script have the same room. Paimon.moe uses
/// "id" for an item key, and older Wishtory backups can have nonstandard UIDs.
pub(super) fn clean<'a>(field: &str, raw: &'a str) -> &'a str {
    let limit = match field {
        "name" | "id" | "item_id" | "wishtory_item_id" => 256,
        "uid" | "gacha_id" | "type" | "item_type" | "time" | "export_app" => 64,
        "nickname" => nickname::MAX_NICKNAME_CHARS,
        // Short codes, language tags, numbers, flags and version strings.
        _ => 32,
    };
    if raw.len() > limit * 4 || raw.chars().count() > limit {
        return "";
    }
    let text = raw.trim();
    if (field == "uid" && raw != text) || !nickname::is_visible(raw) {
        return "";
    }
    text
}

impl<'a> Part<'a> {
    /// Takes the text of a whole file, and refuses one that is not JSON to its end. Nothing in it has to be checked again
    /// when it is read.
    pub fn of_file(text: &'a str) -> Result<Self, serde_json::Error> {
        Self::checked_file(text, None)
    }

    pub fn checked_file(
        text: &'a str,
        control: Option<&Control>,
    ) -> Result<Self, serde_json::Error> {
        let mut decoder = serde_json::Deserializer::from_str(text);
        Sound(control).deserialize(&mut decoder)?;
        decoder.end()?;
        Ok(Self(text.trim_ascii_start()))
    }

    /// A single field can otherwise fill the memory before the total for the file is checked:
    /// a name is copied, split into words, looked up in the catalog and compared with other names.
    /// Allow 1 MiB even for one word. Lists and other objects are read separately.
    pub fn check_scalar(self) -> Result<(), AppError> {
        if self.0.starts_with('"') {
            Self::check_size(self.0)?;
        }
        Ok(())
    }

    pub fn check_size(text: &str) -> Result<(), AppError> {
        if text.len() > 1024 * 1024 {
            return Err(AppError::Format(
                "one field is too large to be part of a wish history. Nothing was changed. Export the file again."
                    .into(),
            ));
        }
        Ok(())
    }

    pub fn list(part: Option<Self>) -> Result<Self, AppError> {
        part.filter(|value| value.0.starts_with('['))
            .ok_or(AppError::DAMAGED_HISTORY)
    }

    pub fn is_object(self) -> bool {
        self.0.starts_with('{')
    }

    pub fn is_null(self) -> bool {
        self.0 == "null"
    }

    /// The value as a type of its own. Only for one that is as small as its type, whatever the file has there.
    pub fn read<T: Deserialize<'a>>(self) -> Option<T> {
        serde_json::from_str(self.0).ok()
    }

    pub fn string(self) -> Option<Cow<'a, str>> {
        let is_text = self.0.starts_with('"');
        is_text
            .then(|| self.read::<Text<'a>>())
            .flatten()
            .map(|t| t.0)
    }

    /// Some tools write numbers. Do not round a long integer through a float.
    pub fn text(self, field: &str) -> String {
        if let Some(text) = self.string() {
            return clean(field, &text).to_owned();
        }
        if self.0.bytes().all(|b| b.is_ascii_digit()) {
            return clean(field, self.0).to_owned();
        }
        if field == "uid" {
            return String::new();
        }
        let is_number = self.0.starts_with(|c: char| c == '-' || c.is_ascii_digit());
        let number = is_number.then(|| self.read::<Number>()).flatten();
        number.map_or_default(|number| clean(field, &number.to_string()).to_owned())
    }

    /// Shows every field of an object in the order of the file. Anything else has none.
    pub fn each_field(self, see: impl FnMut(Cow<'a, str>, Self)) {
        self.visit(EachField(see));
    }

    /// History containers must be unambiguous. Optional values of individual pulls
    /// keep their previous last-value behaviour.
    pub fn history<const N: usize>(
        self,
        names: &'static [&'static str; N],
    ) -> Result<Fields<'a, N>, AppError> {
        if !self.is_object() {
            return Err(AppError::DAMAGED_HISTORY);
        }
        let (fields, repeated) = self.select(names);
        if repeated {
            return Err(AppError::DAMAGED_HISTORY);
        }
        fields.checked()
    }

    pub fn fields<const N: usize>(self, names: &'static [&'static str; N]) -> Fields<'a, N> {
        self.select(names).0
    }

    fn select<const N: usize>(self, names: &'static [&'static str; N]) -> (Fields<'a, N>, bool) {
        let mut parts = [None; N];
        let mut repeated = false;
        self.each_field(|name, part| {
            if let Some(at) = names.iter().position(|known| *known == name) {
                repeated |= parts[at].replace(part).is_some();
            }
        });
        (Fields { names, parts }, repeated)
    }

    /// The first items of a list, at most so many, and how many it has. Anything else has none.
    pub fn items(self, most: usize) -> (Vec<Self>, usize) {
        self.visit(Items {
            most,
            progress: None,
        })
        .unwrap_or_default()
    }

    pub fn pull_rows(self, most: usize, progress: &Progress) -> (Vec<Self>, usize) {
        self.visit(Items {
            most,
            progress: Some(progress),
        })
        .unwrap_or_default()
    }

    fn visit<V: Visitor<'a>>(self, visitor: V) -> Option<V::Value> {
        let mut text = serde_json::Deserializer::from_str(self.0);
        text.deserialize_any(visitor).ok()
    }
}

/// Some fields of an object, those that somebody asked for.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Fields<'a, const N: usize> {
    names: &'static [&'static str; N],
    parts: [Option<Part<'a>>; N],
}

impl<'a, const N: usize> Fields<'a, N> {
    pub fn checked(self) -> Result<Self, AppError> {
        for part in self.parts.iter().flatten() {
            part.check_scalar()?;
        }
        Ok(self)
    }

    pub fn get(&self, name: &str) -> Option<Part<'a>> {
        let at = self.names.iter().position(|known| *known == name);
        debug_assert!(at.is_some(), "{name} was not asked for");
        self.parts[at?]
    }

    /// See [`Part::text`]. Empty when the field is not there.
    pub fn text(&self, name: &str) -> String {
        self.get(name).map_or_default(|part| part.text(name))
    }
}

#[derive(Deserialize)]
struct Text<'a>(#[serde(borrow)] Cow<'a, str>);

struct EachField<F>(F);

impl<'a, F: FnMut(Cow<'a, str>, Part<'a>)> Visitor<'a> for EachField<F> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an object")
    }

    fn visit_map<A: MapAccess<'a>>(mut self, mut map: A) -> Result<(), A::Error> {
        while let Some((Text(name), value)) = map.next_entry::<Text<'a>, &'a RawValue>()? {
            (self.0)(name, Part(value.get()));
        }
        Ok(())
    }
}

struct Items<'a> {
    most: usize,
    progress: Option<&'a Progress>,
}

impl<'a> Visitor<'a> for Items<'_> {
    type Value = (Vec<Part<'a>>, usize);

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a list")
    }

    fn visit_seq<A: SeqAccess<'a>>(self, mut list: A) -> Result<Self::Value, A::Error> {
        let mut items = Vec::new();
        while items.len() < self.most {
            let Some(item) = list.next_element::<&'a RawValue>()? else {
                break;
            };
            items.push(Part(item.get()));
            if let Some(progress) = self.progress
                && items.len().is_multiple_of(512)
            {
                progress.rows(512).map_err(A::Error::custom)?;
            }
        }
        let mut count = items.len();
        if let Some(progress) = self.progress
            && !count.is_multiple_of(512)
        {
            progress.rows(count % 512).map_err(A::Error::custom)?;
        }
        while count >= self.most && list.next_element::<IgnoredAny>()?.is_some() {
            count += 1;
            if let Some(progress) = self.progress
                && count.is_multiple_of(512)
            {
                progress.control.check().map_err(A::Error::custom)?;
            }
        }
        Ok((items, count))
    }
}

/// Any value, read to its end and not kept. `IgnoredAny` is less strict: it takes numbers no computer can hold, halves
/// of letters, and lists in lists without an end, which would only show when the part is read.
#[derive(Clone, Copy)]
struct Sound<'a>(Option<&'a Control>);

impl<'de> DeserializeSeed<'de> for Sound<'_> {
    type Value = Self;
    fn deserialize<D: Deserializer<'de>>(self, from: D) -> Result<Self, D::Error> {
        if let Some(control) = self.0 {
            control.check().map_err(D::Error::custom)?;
        }
        from.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Sound<'_> {
    type Value = Self;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any valid JSON value")
    }

    fn visit_unit<E>(self) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_bool<E>(self, _: bool) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_i64<E>(self, _: i64) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_u64<E>(self, _: u64) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_f64<E>(self, _: f64) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_str<E>(self, _: &str) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut list: A) -> Result<Self, A::Error> {
        while list.next_element_seed(self)?.is_some() {}
        Ok(self)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self, A::Error> {
        while map.next_entry_seed(self, self)?.is_some() {}
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_reads_the_same_whatever_a_tool_writes_there() {
        for (written, text) in [
            (r#"" 301 ""#, "301"),
            (r#""\u00e9\ud83c\udf1f""#, "é🌟"),
            ("301", "301"),
            ("-5", "-5"),
            ("8.0", "8.0"),
            ("1e3", "1000.0"),
            ("12345678901234567890", "12345678901234567890"),
            ("null", ""),
            ("true", ""),
            (r#"["301"]"#, ""),
            (r#"{"id":"301"}"#, ""),
        ] {
            let file = format!("\n{{\"other\":[{{}}],\"id\" : {written} , \"x\":0}}");
            let row = Part::of_file(&file).unwrap().fields(&["id", "name"]);
            assert_eq!(row.text("id"), text, "{written}");
            assert_eq!(row.text("name"), "");
        }
        let twice = Part::of_file(r#"{"id":"1","i\u0064":[2]}"#).unwrap();
        assert_eq!(twice.fields(&["id"]).text("id"), "", "the last one counts");
        for no_object in ["[1]", "\"id\"", "7", "null"] {
            let part = Part::of_file(no_object).unwrap();
            assert!(part.fields(&["id"]).get("id").is_none());
        }
    }

    #[test]
    fn a_list_shows_its_first_items_and_how_many_there_are() {
        let count = |text: &str, most| {
            let (items, count) = Part::of_file(text).unwrap().items(most);
            (
                items.iter().map(|item| item.text("id")).collect::<Vec<_>>(),
                count,
            )
        };
        assert_eq!(
            count("[1, 2 ,3]", 5),
            (vec!["1".into(), "2".into(), "3".into()], 3)
        );
        assert_eq!(count("[1, 2 ,3]", 2), (vec!["1".into(), "2".into()], 3));
        assert_eq!(count("[1]", 0), (Vec::new(), 1));
        assert_eq!(count("[]", 0), (Vec::new(), 0));
        assert_eq!(count(r#"{"0":1}"#, 5), (Vec::new(), 0));
    }

    /// In a field that nobody reads as well, with the words of `serde_json`.
    #[test]
    fn what_is_not_json_is_refused_wherever_it_stands() {
        let deep = "[".repeat(200) + &"]".repeat(200);
        for bad in ["1e999", r#""\ud800""#, "01", "[1,]", "{1:2}", "", &deep] {
            let file = format!(r#"{{"info":{{}},"x":{bad}}}"#);
            let said = serde_json::from_str::<serde_json::Value>(&file).unwrap_err();
            let refused = Part::of_file(&file).unwrap_err();
            assert_eq!(refused.to_string(), said.to_string());
        }
        assert!(Part::of_file("{} {}").is_err());
    }
}
