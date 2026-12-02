//! The AI manifest's JSON, read by serde_json (docs/MODERNIZATION_PLAN.md A4) into a tree that keeps
//! an object's fields in file order, a repeated key too: the manifest checks the fields in that order. A UTF-8
//! byte order mark first is skipped. The manifest reads no number, so a number keeps no value.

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

/// A whole document -> its value, or serde_json's error ("... at line N column M").
pub fn parse(text: &[u8]) -> Result<Value, String> {
    let text = text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(text);
    serde_json::from_slice(text).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values() {
        let v = parse(br#" {"a": [1, -2.5e3, true, false, null, "x\u00e9\ud83d\ude00\n"], "a": {}} "#).unwrap();
        let Value::Object(fields) = &v else { panic!() };
        assert_eq!(fields.len(), 2);
        match v.field(b"a").unwrap() {
            Value::Array(items) => {
                assert_eq!(items[1], Value::Number);
                assert_eq!(items[5], Value::String("x\u{e9}\u{1f600}\n".as_bytes().to_vec()));
            }
            _ => panic!(),
        }
        assert!(parse(b"\xef\xbb\xbf[]").is_ok());
    }

    #[test]
    fn errors_name_the_line() {
        assert!(parse(b"{\n\"a\": tru}").unwrap_err().ends_with("at line 2 column 9"));
        assert!(parse(b"[1,\n\n2 3]").unwrap_err().ends_with("at line 3 column 3"));
        assert!(parse(b"[5.]").is_err());
        assert!(parse(b"\"a\tb\"").is_err());
        assert!(parse(b"[] x").unwrap_err().contains("trailing characters"));
        assert!(parse(b"").is_err());
    }
}
