//! The db's text: YAML, CSV, scalars, every table's compiler, the rules documents (mods are untrusted input).

use crate::seeds;
use ee_data::content::Content;
use ee_data::generated::{rules_gen::DOCUMENTS, specs_gen::TABLES};
use ee_data::node::{Kind, Node};
use ee_data::rules::Rules;
use ee_data::spec::{Table, Type};
use ee_data::text;

fn depth(node: &Node) -> usize {
    1 + node.items.iter().map(depth).max().unwrap_or(0)
}

/// A YAML document's tree, and the keyed `.civ` reader over the same text.
pub fn yaml(data: &[u8]) {
    if let Ok(node) = text::parse_yaml(data) {
        assert!(depth(&node) <= data.len() + 1);
        assert!(node.kind != Kind::Map || node.keys.len() == node.items.len());
    }
    let _ = ee_data::civ_text::civ_read(data, b"test.civ");
}

/// A CSV table: every row as wide as the header, and no cell bytes from nowhere.
pub fn csv(data: &[u8]) {
    let Ok(csv) = text::parse_csv(data) else { return };
    assert_eq!(csv.rows.len(), csv.row_lines.len());
    assert!(csv.rows.iter().all(|r| r.len() == csv.header.len()));
    let cells: usize = csv.rows.iter().flatten().chain(&csv.header).map(|c| c.len()).sum();
    assert!(cells <= data.len());
}

/// The scalars' readers, and a text through the writer's quoting.
pub fn numbers(data: &[u8]) {
    for ty in [Type::S8, Type::U8, Type::Bool, Type::S16, Type::U16, Type::S32, Type::U32] {
        if let Ok(value) = text::parse_int(data, ty) {
            // a hexadecimal form is a bit pattern; the decimal one is the value
            assert_eq!(text::parse_int(value.to_string().as_bytes(), ty), Ok(value), "{ty:?}");
        }
    }
    if let Ok(bits) = text::parse_f32(data) {
        assert_eq!(text::parse_f32(format!("0x{bits:08x}").as_bytes()), Ok(bits));
    }
    if let Ok(game) = text::encode_text(data) {
        let quoted = text::quote_text(&game);
        let node = text::parse_yaml(&[b"text: ", quoted.as_slice(), b"\n"].concat());
        let node = node.unwrap_or_else(|e| panic!("quoted text: {}", String::from_utf8_lossy(&e.text)));
        assert_eq!(node.find(b"text").map(|n| n.text.to_vec()), Some(game), "a quoted text");
    }
}

/// `[table][text]`: the text compiled as that table, its references into the other tables' seeds.
pub fn db_tables(data: &[u8]) {
    let Some((&index, text)) = data.split_first() else { return };
    let _ = compile(&TABLES[usize::from(index) % TABLES.len()], text);
}

pub fn compile(table: &'static Table, text: &[u8]) -> Result<Vec<u8>, text::Failure> {
    with(table.name, text).compile(table)
}

/// The texts with `name`'s replaced.
fn with(name: &'static str, text: &[u8]) -> Content {
    let text = text.to_vec();
    Content::new(Box::new(move |n: &str| if n == name { Some(text.clone()) } else { seeds::beside(n) }))
}

/// The names the rules' loader asks for.
pub fn documents() -> impl Iterator<Item = &'static str> {
    DOCUMENTS.iter().copied().chain(["dbcivilization", "epochs"])
}

/// `[document][text]`: the text loaded as that rules document, among the tables' seeds; the other documents are
/// left out.
pub fn rules(data: &[u8]) {
    let Some((&index, text)) = data.split_first() else { return };
    let name = documents().nth(usize::from(index) % documents().count()).expect("a document");
    if let Ok(rules) = load(name, text) {
        rules.dump();
    }
}

pub fn load(name: &'static str, text: &[u8]) -> Result<Rules, text::Failure> {
    let mut rules = Rules::default();
    rules.load(&mut with(name, text))?;
    Ok(rules)
}
