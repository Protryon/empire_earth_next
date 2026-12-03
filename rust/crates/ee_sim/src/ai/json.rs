//! The AI manifest's JSON (docs/MODERNIZATION_PLAN.md A4): a serde tree that keeps an object's fields in file
//! order, a repeated key too (the manifest checks the fields in that order), read by serde_json. The manifest reads
//! no number, so a number keeps no value.
//!
//! ee_sim does not depend on serde_json: its `PartialEq<Value>` impls for the integer types would make the crate's
//! `x == y as _` comparisons ambiguous (PORT_LEARNINGS "The dependencies lane, round 2"). The caller passes its
//! `serde_json::from_slice` to `parse`.

use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use std::fmt;

/// A JSON value.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number,
    String(Vec<u8>),
    Array(Vec<Value>),
    Object(Vec<(Vec<u8>, Value)>),
}

impl Value {
    /// The first field of that name of an object (None: not an object, or no such field).
    pub fn field(&self, name: &[u8]) -> Option<&Value> {
        match self {
            Value::Object(fields) => fields.iter().find(|f| f.0 == name).map(|f| &f.1),
            _ => None,
        }
    }
}

struct ValueVisitor;

impl<'de> Visitor<'de> for ValueVisitor {
    type Value = Value;
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a JSON value")
    }
    fn visit_unit<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_bool<E>(self, b: bool) -> Result<Value, E> {
        Ok(Value::Bool(b))
    }
    fn visit_i64<E>(self, _: i64) -> Result<Value, E> {
        Ok(Value::Number)
    }
    fn visit_u64<E>(self, _: u64) -> Result<Value, E> {
        Ok(Value::Number)
    }
    fn visit_f64<E>(self, _: f64) -> Result<Value, E> {
        Ok(Value::Number)
    }
    fn visit_str<E>(self, s: &str) -> Result<Value, E> {
        Ok(Value::String(s.as_bytes().to_vec()))
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut items = Vec::new();
        while let Some(v) = seq.next_element()? {
            items.push(v);
        }
        Ok(Value::Array(items))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut fields = Vec::new();
        while let Some((k, v)) = map.next_entry::<String, Value>()? {
            fields.push((k.into_bytes(), v));
        }
        Ok(Value::Object(fields))
    }
}

impl<'de> Deserialize<'de> for Value {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Value, D::Error> {
        d.deserialize_any(ValueVisitor)
    }
}

/// A whole document (a UTF-8 byte order mark first is skipped) -> its value, or the reader's error: `read` is
/// `serde_json::from_slice` ("... at line N column M").
pub fn parse<'a, E: fmt::Display>(
    text: &'a [u8],
    read: impl FnOnce(&'a [u8]) -> Result<Value, E>,
) -> Result<Value, String> {
    read(text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(text)).map_err(|e| e.to_string())
}
