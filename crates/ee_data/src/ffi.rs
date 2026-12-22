//! Safe Rust entry points for the game's shared rules and `.civ` reader
//! (formerly the C-ABI layer in `include/rust/ee_rust.h`).

use crate::node::Kind;
use crate::rules::Rules;
use crate::text;
use std::sync::{OnceLock, RwLock, RwLockReadGuard, RwLockWriteGuard};

/// A keyed .civ text's upgrades: each key with its line.
pub type CivKeys = Vec<(Vec<u8>, i32)>;

/// A keyed .civ text read: its name and its upgrades' keys with their lines; the error's
/// text on a parse error, a document that is not a mapping or a bad name.
pub fn civ_read(text: &[u8], w: &[u8]) -> Result<(Vec<u8>, CivKeys), Vec<u8>> {
    // files were saved with a name's U+007F (Ctrl+Backspace types it) as it is, which YAML refuses
    let doc = text::parse_yaml(text).or_else(|e| match text::escape_unprintable(text) {
        Some(escaped) => text::parse_yaml(&escaped).map_err(|_| e),
        None => Err(e),
    });
    let doc = match doc {
        Ok(d) if d.kind == Kind::Map => d,
        Ok(_) => {
            let mut e = w.to_vec();
            e.extend_from_slice(b": not a civilization");
            return Err(e);
        }
        Err(f) => return Err(f.text),
    };
    let name = text::node_text(doc.find(b"name"), w, "name").map_err(|f| f.text)?;
    let mut keys = Vec::new();
    if let Some(list) = doc.find(b"upgrades").filter(|l| l.kind == Kind::List) {
        for item in &list.items {
            let key: &[u8] = if item.kind == Kind::Scalar { &item.text } else { &[] };
            keys.push((key.to_vec(), item.line as i32));
        }
    }
    Ok((name, keys))
}

// ------------------------------------------------------------------------------------------------ rules

static GAME_RULES: OnceLock<RwLock<Rules>> = OnceLock::new();

fn game_rules_lock() -> &'static RwLock<Rules> {
    GAME_RULES.get_or_init(|| RwLock::new(Rules::default()))
}

/// The game's rules as their last load left them (shared read lock).
pub fn game_rules() -> RwLockReadGuard<'static, Rules> {
    game_rules_lock().read().unwrap_or_else(|e| e.into_inner())
}

/// Mutable access to the game's rules (used during database load).
pub fn game_rules_mut() -> RwLockWriteGuard<'static, Rules> {
    game_rules_lock().write().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Content;
    use crate::dump::dump_table;
    use crate::spec::find_table;
    use std::collections::HashMap;

    const WORLD: &str =
        "#eedata dbworld\n#format 3\nrow,id,mFloatValue,mFloatValue2,mLongValue,mLongValue2\n0,alpha,1.5,0,7,2\n";

    #[test]
    fn compile_and_dump_round_trip() {
        let map: HashMap<String, Vec<u8>> = [("dbworld".to_string(), WORLD.as_bytes().to_vec())].into_iter().collect();
        let mut c = Content::new(Box::new(move |name: &str| map.get(name).cloned()));
        let t = find_table(b"dbworld").unwrap();
        let bytes = c.compile(t).unwrap();
        assert!(!bytes.is_empty());
        let mut dumped = Vec::new();
        dump_table("dbworld", &bytes, &mut dumped).unwrap();
        assert!(std::str::from_utf8(&dumped).unwrap().starts_with("\"dbworld\":["));
    }

    #[test]
    fn a_name_with_a_delete_character_is_read_from_new_and_old_files() {
        let name = "a\u{7f}b \"é\"\u{9f}".as_bytes();
        let file = |quoted: &[u8]| [b"eedata: civ\nname: ", quoted, b"\nupgrades:\n  - a\n"].concat();
        let new = text::quote_text(name);
        let old = "\"a\u{7f}b \\\"é\\\"\u{9f}\"".as_bytes();
        assert_ne!(new, old);
        for quoted in [&new[..], old] {
            assert_eq!(civ_read(&file(quoted), b"test.civ"), Ok((name.to_vec(), vec![(b"a".to_vec(), 4)])));
        }
        // another fault keeps its message
        let broken = b"name: \"\x7f\nupgrades: [\n";
        assert_eq!(civ_read(broken, b"test.civ").unwrap_err(), text::parse_yaml(broken).unwrap_err().text);
    }

    #[test]
    fn civ_read_parses_name_and_upgrades() {
        let (name, keys) = civ_read(b"name: Custom\nupgrades:\n  - a\n  - b\n", b"test.civ").unwrap();
        assert_eq!(name, b"Custom");
        assert_eq!(keys.len(), 2);
        assert_eq!(keys[0].0, b"a");
        assert_eq!(keys[1].0, b"b");
    }
}
