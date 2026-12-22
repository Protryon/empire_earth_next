//! YAML (docs/MODERNIZATION_PLAN.md A5): every YAML document the game reads or writes goes through here, on
//! `serde-saphyr` with one set of options, so the rules are the same everywhere and the crate stays swappable:
//!
//! - YAML 1.2 booleans only (`true`/`false`; `yes`, `no`, `on`, `off` are strings);
//! - a duplicate key and a merge key (`<<`) are errors;
//! - the input budget is on (mods are untrusted input);
//! - the writer writes YAML 1.2 (a `%YAML 1.2` directive, 1.2 quoting rules).

use serde::de::Deserialize;
use serde::Serialize;
use std::fmt;
use std::ops::Range;

pub use serde_saphyr::{Location, Spanned};

/// A document that does not read: where (1-based; 0 when the crate gives no place) and what.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub line: u64,
    pub column: u64,
    pub message: String,
}

impl fmt::Display for Error {
    /// "line N: what"
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line.max(1), self.message)
    }
}

impl std::error::Error for Error {}

fn options() -> serde_saphyr::Options {
    let mut o = serde_saphyr::Options::default();
    o.strict_booleans = true;
    o.duplicate_keys = serde_saphyr::DuplicateKeyPolicy::Error;
    o.merge_keys = serde_saphyr::MergeKeyPolicy::Error;
    // the crate's budget (250,000 nodes, 1,000,000 events): the YAML documents are small (the largest, dbevents.yaml,
    // 68 KB), the big db tables being CSV (docs/MODERNIZATION_PLAN.md A5)
    o.budget = Some(serde_saphyr::Budget::default());
    // a number with a leading zero ("007") stays a text where the type is open (config.yaml's values)
    o.leading_zero_numbers_as_strings = true;
    // .inf and .nan where the type is open: the reader decides (the db's compiler reads them from the text)
    o.non_finite_float_policy = serde_saphyr::NonFiniteFloatPolicy::PassThrough;
    o.with_snippet = false;
    o
}

fn error(e: serde_saphyr::Error) -> Error {
    let (line, column) = e.location().map_or((0, 0), |l| (l.line(), l.column()));
    let mut message = e.to_string();
    // the crate's text ends with its place: the place is kept apart
    let suffix = format!(" at line {line}, column {column}");
    if let Some(stripped) = message.strip_suffix(&suffix) {
        message = stripped.to_string();
    }
    Error { line, column, message }
}

/// A whole document -> `T`. A UTF-8 byte order mark first is skipped.
pub fn from_str<'de, T: Deserialize<'de>>(text: &'de str) -> Result<T, Error> {
    serde_saphyr::from_str_with_options(text, options()).map_err(error)
}

/// A whole document of bytes -> `T`; bytes that are not UTF-8 are an error at their line.
pub fn from_slice<'de, T: Deserialize<'de>>(bytes: &'de [u8]) -> Result<T, Error> {
    match std::str::from_utf8(bytes) {
        Ok(text) => from_str(text),
        Err(e) => {
            let at = e.valid_up_to();
            let line = 1 + bytes[..at].iter().filter(|&&c| c == b'\n').count() as u64;
            let column = 1 + at - bytes[..at].iter().rposition(|&c| c == b'\n').map_or(0, |p| p + 1);
            Err(Error { line, column: column as u64, message: "not UTF-8 text".to_string() })
        }
    }
}

/// A value that YAML cannot write: why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WriteError(String);

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for WriteError {}

/// `value` as a YAML 1.2 document.
pub fn to_string<T: Serialize>(value: &T) -> Result<String, WriteError> {
    let mut o = serde_saphyr::SerializerOptions::default();
    o.yaml_12 = true;
    serde_saphyr::to_string_with_options(value, o).map_err(|e| WriteError(e.to_string()))
}

/// The byte range a spanned value's text has in the document it was read from (None: not known, e.g. for a value
/// that has no text of its own).
pub fn source_range(at: &Location, source_len: usize) -> Option<Range<usize>> {
    let span = at.span();
    let start = usize::try_from(span.byte_offset()?).ok()?;
    let end = start.checked_add(usize::try_from(span.byte_len()?).ok()?)?;
    (end <= source_len).then_some(start..end)
}

// ---- a document as a tree of texts

/// A scalar (or a mapping key) of a `Tree`: its text is the document's bytes `source` (a number, a boolean or a null
/// as written: `0x10` and `1.50` stay so; a string with no escape or fold), or `text` (an unescaped or folded
/// string). `quoted`: written in quotes ("1" is a text, 1 a number).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scalar {
    pub source: Range<usize>,
    pub text: Option<String>,
    pub quoted: bool,
}

impl Scalar {
    /// The text, given the document's bytes.
    pub fn bytes<'a>(&'a self, document: &'a [u8]) -> &'a [u8] {
        match &self.text {
            Some(t) => t.as_bytes(),
            None => &document[self.source.clone()],
        }
    }
}

/// A document's values for readers that type them themselves (the db's compiler, config.yaml): every scalar a
/// text, mappings in file order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tree {
    Scalar(Scalar),
    Map(Vec<(Scalar, Item)>),
    List(Vec<Item>),
}

/// A `Tree` value and the line it starts on (an alias: its anchor's).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub line: u64,
    pub value: Tree,
}

/// What the crate gives. A typed scalar keeps no value: its text comes from the source. A text the crate lends from
/// the document is kept as its address and length (no copy: the db's tables have about a million scalars).
enum Raw {
    Typed,
    Lent(usize, usize),
    Owned(String),
    Map(Vec<(Key, Spanned<Raw>)>),
    List(Vec<Spanned<Raw>>),
}

/// A mapping key: its text, lent or owned (a key is read as a text: `1:` is the key "1").
struct Key(Raw);

struct RawVisitor;

impl<'de> serde::de::Visitor<'de> for RawVisitor {
    type Value = Raw;
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a YAML value")
    }
    fn visit_unit<E>(self) -> Result<Raw, E> {
        Ok(Raw::Typed)
    }
    fn visit_none<E>(self) -> Result<Raw, E> {
        Ok(Raw::Typed)
    }
    fn visit_bool<E>(self, _: bool) -> Result<Raw, E> {
        Ok(Raw::Typed)
    }
    fn visit_i64<E>(self, _: i64) -> Result<Raw, E> {
        Ok(Raw::Typed)
    }
    fn visit_u64<E>(self, _: u64) -> Result<Raw, E> {
        Ok(Raw::Typed)
    }
    fn visit_i128<E>(self, _: i128) -> Result<Raw, E> {
        Ok(Raw::Typed)
    }
    fn visit_u128<E>(self, _: u128) -> Result<Raw, E> {
        Ok(Raw::Typed)
    }
    fn visit_f64<E>(self, _: f64) -> Result<Raw, E> {
        Ok(Raw::Typed)
    }
    fn visit_borrowed_str<E>(self, s: &'de str) -> Result<Raw, E> {
        Ok(Raw::Lent(s.as_ptr() as usize, s.len()))
    }
    fn visit_str<E>(self, s: &str) -> Result<Raw, E> {
        Ok(Raw::Owned(s.to_string()))
    }
    fn visit_string<E>(self, s: String) -> Result<Raw, E> {
        Ok(Raw::Owned(s))
    }
    fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<Raw, A::Error> {
        let mut items = Vec::with_capacity(seq.size_hint().unwrap_or(0));
        while let Some(v) = seq.next_element()? {
            items.push(v);
        }
        Ok(Raw::List(items))
    }
    fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Raw, A::Error> {
        let mut entries = Vec::with_capacity(map.size_hint().unwrap_or(0));
        while let Some(e) = map.next_entry()? {
            entries.push(e);
        }
        Ok(Raw::Map(entries))
    }
}

impl<'de> Deserialize<'de> for Raw {
    fn deserialize<D: serde::de::Deserializer<'de>>(d: D) -> Result<Raw, D::Error> {
        d.deserialize_any(RawVisitor)
    }
}

impl<'de> Deserialize<'de> for Key {
    fn deserialize<D: serde::de::Deserializer<'de>>(d: D) -> Result<Key, D::Error> {
        d.deserialize_str(RawVisitor).map(Key)
    }
}

/// A lent text's range in the document (an address outside it, which the crate never lends: empty).
fn lent(document: &[u8], address: usize, len: usize) -> Range<usize> {
    let start = address.wrapping_sub(document.as_ptr() as usize);
    if start <= document.len() && len <= document.len() - start {
        start..start + len
    } else {
        0..0
    }
}

fn text_of(document: &[u8], raw: Raw, written: Range<usize>) -> Scalar {
    let quoted = matches!(document.get(written.start), Some(b'"' | b'\''));
    match raw {
        Raw::Lent(address, len) => Scalar { source: lent(document, address, len), text: None, quoted },
        Raw::Owned(s) => Scalar { source: written, text: Some(s), quoted },
        _ => Scalar { source: written, text: None, quoted: false },
    }
}

fn to_item(document: &[u8], v: Spanned<Raw>) -> Item {
    // an alias's value: its text is where its anchor is
    let at = &v.defined;
    let written = source_range(at, document.len()).unwrap_or(0..0);
    let value = match v.value {
        Raw::Map(entries) => {
            Tree::Map(entries.into_iter().map(|(k, v)| (text_of(document, k.0, 0..0), to_item(document, v))).collect())
        }
        Raw::List(items) => Tree::List(items.into_iter().map(|v| to_item(document, v)).collect()),
        raw => Tree::Scalar(text_of(document, raw, written)),
    };
    Item { line: at.line(), value }
}

/// A whole document -> its tree; None for an empty document (nothing but comments and blanks).
pub fn tree(document: &[u8]) -> Result<Option<Item>, Error> {
    let v: Spanned<Raw> = from_slice(document)?;
    if matches!(v.value, Raw::Typed) && source_range(&v.defined, document.len()).is_none_or(|r| r.is_empty()) {
        return Ok(None);
    }
    Ok(Some(to_item(document, v)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    type Map = BTreeMap<String, String>;

    /// The top mapping's entries.
    fn entries(text: &str) -> Vec<(Scalar, Item)> {
        match tree(text.as_bytes()).unwrap().unwrap().value {
            Tree::Map(m) => m,
            other => panic!("{other:?}"),
        }
    }

    fn scalar<'a>(document: &'a str, item: &'a Item) -> (&'a [u8], bool) {
        match &item.value {
            Tree::Scalar(s) => (s.bytes(document.as_bytes()), s.quoted),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_options() {
        // YAML 1.2 booleans: "yes" is a string
        let m: BTreeMap<String, String> = from_str("a: yes\n").unwrap();
        assert_eq!(m["a"], "yes");
        assert!(from_str::<BTreeMap<String, bool>>("a: yes\n").is_err());
        assert!(from_str::<BTreeMap<String, bool>>("a: true\n").unwrap()["a"]);
        let e = from_str::<Map>("a: 1\nb: 2\na: 3\n").unwrap_err();
        assert_eq!((e.line, e.column), (3, 1));
        assert!(e.message.contains("duplicate"), "{e}");
        let e = from_str::<Map>("b: x\n<<: {a: 1}\n").unwrap_err();
        assert_eq!(e.line, 2);
        assert!(e.message.contains("merge"), "{e}");
        let e = from_str::<Map>("a:\n\tb: 1\n").unwrap_err();
        assert_eq!(e.line, 2);
        assert!(e.message.contains("tab"), "{e}");
        assert_eq!(e.to_string(), format!("line 2: {}", e.message));
        assert!(!e.message.contains(" at line "), "{e}");
        let e = from_slice::<Map>(b"a: 1\nb: \xff\n").unwrap_err();
        assert_eq!((e.line, e.column), (2, 4));
        let m: Map = from_slice(b"\xef\xbb\xbfa: x\n").unwrap();
        assert_eq!(m["a"], "x");
    }

    #[test]
    fn the_budget_stops_an_alias_bomb() {
        let mut doc = String::from("a0: &a0 [x, x, x, x, x, x, x, x, x, x]\n");
        for k in 1..12 {
            let p = k - 1;
            doc += &format!("a{k}: &a{k} [*a{p}, *a{p}, *a{p}, *a{p}, *a{p}, *a{p}, *a{p}, *a{p}, *a{p}, *a{p}]\n");
        }
        assert!(tree(doc.as_bytes()).is_err());
    }

    #[test]
    fn writes_yaml_1_2() {
        let mut m = BTreeMap::new();
        m.insert("a", "yes");
        m.insert("b", "12");
        let text = to_string(&m).unwrap();
        assert!(text.starts_with("%YAML 1.2\n---\n"), "{text}");
        let back: Map = from_str(&text).unwrap();
        assert_eq!(back["a"], "yes");
        assert_eq!(back["b"], "12");
    }

    #[test]
    fn a_tree_keeps_the_texts_as_written() {
        let doc = "a: 0x10\nb: 'q'\nc: \"x\\ty\"\nd: ~\ne:\nf: [1.50, plain]\ng: &k 007\nh: *k\n";
        let m = entries(doc);
        let keys: Vec<&[u8]> = m.iter().map(|e| e.0.bytes(doc.as_bytes())).collect();
        assert_eq!(keys, [&b"a"[..], b"b", b"c", b"d", b"e", b"f", b"g", b"h"]);
        assert_eq!(scalar(doc, &m[0].1), (&b"0x10"[..], false));
        assert_eq!(scalar(doc, &m[1].1), (&b"q"[..], true));
        assert_eq!(scalar(doc, &m[2].1), (&b"x\ty"[..], true));
        assert_eq!(scalar(doc, &m[3].1), (&b"~"[..], false));
        assert_eq!(scalar(doc, &m[4].1), (&b""[..], false));
        assert_eq!((m[1].1.line, m[5].1.line), (2, 6));
        let Tree::List(f) = &m[5].1.value else { panic!() };
        assert_eq!(scalar(doc, &f[0]), (&b"1.50"[..], false));
        assert_eq!(scalar(doc, &f[1]), (&b"plain"[..], false));
        assert_eq!(scalar(doc, &m[7].1), (&b"007"[..], false)); // an alias: its anchor's text
        assert_eq!(tree(b"# nothing\n\n").unwrap(), None);
        assert_eq!(tree(b"").unwrap(), None);
    }
}
