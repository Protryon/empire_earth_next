//! The parsed text: a scalar, a mapping (keys in file order) or a list, with each scalar's text as raw bytes
//! (`EEDataText::Node`; docs/RUST_PLAN.md 2.3: text is UTF-8 bytes, never `String`).

use std::sync::Arc;

/// Scalars and keys share immutable slices of the document or the decoded CSV buffer.
pub use bytes::Bytes;

impl crate::msg::Part for Bytes {
    fn put(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(self);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Null,
    Scalar,
    Map,
    List,
}

/// One value of a parsed text. A placed record is held on to as its list (reference counted) and its index there.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Node {
    pub kind: Kind,
    pub quoted: bool,
    pub line: i64,
    pub text: Bytes,
    /// A parsed map has a fixed set of keys, in source order.
    pub keys: Arc<[Bytes]>,
    pub items: Vec<Node>,
}

impl Node {
    /// A scalar value.
    pub fn scalar(text: impl Into<Bytes>, quoted: bool, line: i64) -> Node {
        Node { kind: Kind::Scalar, quoted, line, text: text.into(), ..Node::default() }
    }

    /// An empty mapping or list.
    pub fn collection(kind: Kind, line: i64) -> Node {
        Node { kind, line, ..Node::default() }
    }

    /// Null, an empty plain scalar, or a plain `~` / `null`.
    pub fn is_missing(&self) -> bool {
        self.kind == Kind::Null
            || (self.kind == Kind::Scalar
                && !self.quoted
                && (self.text.is_empty() || matches!(self.text.as_ref(), b"~" | b"null")))
    }

    /// The value of a key of a mapping (a linear search: mappings are small).
    pub fn find(&self, key: &[u8]) -> Option<&Node> {
        self.keys.iter().position(|k| k == key).map(|i| &self.items[i])
    }
}

/// Empty scalars are always absent. Quoting makes `~` and `null` literal values.
pub fn present(v: Option<&Node>) -> bool {
    match v {
        None => false,
        Some(n) => {
            !(n.kind == Kind::Scalar && (n.text.is_empty() || (!n.quoted && matches!(n.text.as_ref(), b"~" | b"null"))))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_scalars() {
        assert!(Node::default().is_missing());
        assert!(Node::scalar(b"".to_vec(), false, 1).is_missing());
        assert!(Node::scalar(b"~".to_vec(), false, 1).is_missing());
        assert!(Node::scalar(b"null".to_vec(), false, 1).is_missing());
        assert!(!Node::scalar(b"~".to_vec(), true, 1).is_missing());
        assert!(!Node::scalar(b"x".to_vec(), false, 1).is_missing());
    }

    #[test]
    fn present_counts_quoted_empty_as_missing() {
        // the C++ Present: a quoted empty scalar is not present, a quoted '~' is
        assert!(!present(None));
        assert!(!present(Some(&Node::scalar(b"".to_vec(), true, 1))));
        assert!(present(Some(&Node::scalar(b"~".to_vec(), true, 1))));
        assert!(!present(Some(&Node::scalar(b"null".to_vec(), false, 1))));
        assert!(present(Some(&Node::collection(Kind::Map, 1))));
    }

    #[test]
    fn find_in_order() {
        let mut m = Node::collection(Kind::Map, 1);
        m.keys = Arc::new([Bytes::from_static(b"a"), Bytes::from_static(b"b")]);
        m.items.push(Node::scalar(b"1".to_vec(), false, 1));
        m.items.push(Node::scalar(b"2".to_vec(), false, 2));
        assert_eq!(m.find(b"b").unwrap().text.as_ref(), b"2");
        assert!(m.find(b"c").is_none());
    }

    #[test]
    fn shared_keys_support_borrowed_lookup_and_byte_messages() {
        let src = Bytes::from(b"key: value".to_vec());
        let b = src.slice(5..);
        assert_eq!(b.as_ptr(), src[5..].as_ptr());
        drop(src);
        let mut set = std::collections::HashMap::new();
        set.insert(b.clone(), 1);
        assert_eq!(set.get(&b"value"[..]), Some(&1));
        assert_eq!(crate::msg!(&b, b'!'), b"value!".to_vec());
        assert_eq!(format!("{b:?}"), "b\"value\"");
    }
}
