//! The text forms (tools/eedata textio.py, scalars.py; the C++ `EEDataText.cpp` before it): YAML through
//! `ee_base::yaml` (serde-saphyr) and CSV through the `csv` crate (docs/MODERNIZATION_PLAN.md A5, A6), each into
//! nodes whose scalars keep their text as written, and the scalars' rules over raw bytes (the C++ compiler's, checked
//! by `eedata.py cppgate`). A text's errors name its line; their wording is the crates'.

use crate::msg;
use crate::msg::Part;
use crate::node::{Bytes, Kind, Node};
use crate::spec::Type;
use bytes::BytesMut;
use ee_base::yaml::{self, Tree};
use std::collections::BTreeMap;

/// A problem in a text, with its place ("combat line 12: minimum: 'x' is not an integer").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub text: Vec<u8>,
}

impl Failure {
    pub fn new(text: Vec<u8>) -> Failure {
        Failure { text }
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&String::from_utf8_lossy(&self.text))
    }
}

impl std::error::Error for Failure {}

pub type Res<T> = Result<T, Failure>;

#[macro_export]
macro_rules! fail {
    ($($part:expr),+ $(,)?) => { return Err($crate::text::Failure::new($crate::msg!($($part),+))) };
}

// -------------------------------------------------------------------------------------------- helpers

/// The right-trimmed text (`RTrim`), by default of blanks and tabs.
pub fn rtrim<'a>(s: &'a [u8], chars: &[u8]) -> &'a [u8] {
    let mut e = s.len();
    while e > 0 && chars.contains(&s[e - 1]) {
        e -= 1;
    }
    &s[..e]
}

/// The text with leading and trailing blanks and tabs removed (`Trim`).
pub fn trim(s: &[u8]) -> &[u8] {
    let mut b = 0;
    while b < s.len() && (s[b] == b' ' || s[b] == b'\t') {
        b += 1;
    }
    if b == s.len() {
        return &[];
    }
    let mut e = s.len();
    while s[e - 1] == b' ' || s[e - 1] == b'\t' {
        e -= 1;
    }
    &s[b..e]
}

fn find(s: &[u8], b: u8) -> Option<usize> {
    s.iter().position(|&x| x == b)
}

// -------------------------------------------------------------------------------------------------- YAML

/// A scalar's or key's text: a slice of `src` when it is the source's bytes (no copy).
fn bytes(src: &Bytes, s: yaml::Scalar) -> Bytes {
    match s.text {
        None => src.slice(s.source),
        Some(t) => Bytes::from(t),
    }
}

/// A read value -> its node; a scalar whose text is its source is a slice of `src` (no copy).
fn to_node(src: &Bytes, item: yaml::Item) -> Node {
    let line = item.line as i64;
    match item.value {
        Tree::Scalar(s) => {
            let quoted = s.quoted;
            Node::scalar(bytes(src, s), quoted, line)
        }
        Tree::Map(entries) => {
            let mut out = Node::collection(Kind::Map, line);
            let mut keys = Vec::with_capacity(entries.len());
            out.items.reserve_exact(entries.len());
            for (k, v) in entries {
                keys.push(bytes(src, k));
                out.items.push(to_node(src, v));
            }
            out.keys = keys.into();
            out
        }
        Tree::List(items) => {
            let mut out = Node::collection(Kind::List, line);
            out.items = items.into_iter().map(|v| to_node(src, v)).collect();
            out
        }
    }
}

/// A whole YAML text -> its tree.
pub fn parse_yaml(text: &[u8]) -> Res<Node> {
    parse_yaml_shared(&Bytes::copy_from_slice(text))
}

/// A whole YAML text (YAML 1.2, read by `ee_base::yaml`) -> its tree, whose plain scalars are slices of `src`. An
/// empty document is an empty mapping; an error is "line N: what".
pub fn parse_yaml_shared(src: &Bytes) -> Res<Node> {
    match yaml::tree(src) {
        Ok(Some(item)) => Ok(to_node(src, item)),
        Ok(None) => Ok(Node::collection(Kind::Map, 0)),
        Err(e) => Err(Failure::new(e.to_string().into_bytes())),
    }
}

// ------------------------------------------------------------------------------------------------- CSV

pub struct Csv {
    pub directives: BTreeMap<Vec<u8>, Vec<u8>>,
    pub header: Vec<Bytes>,
    pub rows: Vec<Vec<Bytes>>,
    pub row_lines: Vec<i64>,
}

/// How a CSV record breaks RFC 4180's quoting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum QuotingError {
    Unterminated,
    TextAfterQuote,
}

impl std::fmt::Display for QuotingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            QuotingError::Unterminated => "unterminated quoted field",
            QuotingError::TextAfterQuote => "text after a closing quote",
        })
    }
}

impl std::error::Error for QuotingError {}

/// A record's quoting as RFC 4180 has it (the `csv` crate reads past these): a quoted field closes, and only a
/// comma or the line's end follows its closing quote. `raw` is the record's text.
fn check_quoting(raw: &[u8]) -> Result<(), QuotingError> {
    let mut i = 0;
    let mut field_start = true;
    while i < raw.len() {
        if field_start && raw[i] == b'"' {
            i += 1;
            loop {
                match raw.get(i) {
                    None => return Err(QuotingError::Unterminated),
                    Some(b'"') if raw.get(i + 1) == Some(&b'"') => i += 2,
                    Some(b'"') => break,
                    Some(_) => i += 1,
                }
            }
            i += 1;
            if !matches!(raw.get(i), None | Some(b',' | b'\r' | b'\n')) {
                return Err(QuotingError::TextAfterQuote);
            }
            continue;
        }
        field_start = raw[i] == b',';
        i += 1;
    }
    Ok(())
}

/// A CSV text -> its cells: `#name value` directive lines (and `# ` comments, blank lines) before the header, then
/// RFC 4180 records (the `csv` crate; a quote inside an unquoted field is a character). The cells of a table share
/// one buffer.
pub fn parse_csv(text: &[u8]) -> Res<Csv> {
    let mut directives = BTreeMap::new();
    let mut p = if text.starts_with(b"\xEF\xBB\xBF") { 3 } else { 0 };
    let mut no = 0i64;
    while p < text.len() {
        let e = find(&text[p..], b'\n').map_or(text.len(), |x| x + p);
        let s = rtrim(&text[p..e], b"\r");
        let blank = trim(s).is_empty();
        if !blank && s[0] != b'#' {
            break;
        }
        no += 1;
        if !blank && s.len() > 1 && s[1] != b' ' && s[1] != b'#' {
            let sp = find(s, b' ');
            let name = s[1..sp.unwrap_or(s.len())].to_vec();
            let value = sp.map_or(Vec::new(), |x| trim(&s[x + 1..]).to_vec());
            if directives.contains_key(&name) {
                fail!("line ", no, ": directive #", &name, " twice");
            }
            directives.insert(name, value);
        }
        p = e + 1;
    }
    let body = &text[p.min(text.len())..];
    let mut reader = csv::ReaderBuilder::new().has_headers(false).flexible(true).from_reader(body);
    let mut record = csv::ByteRecord::new();
    // Decoding removes delimiters and escapes. The input length therefore covers
    // all cells, including quoted records, in one allocation.
    let mut cells = BytesMut::with_capacity(body.len());
    let mut rows: Vec<Vec<Bytes>> = Vec::new();
    let mut lines: Vec<i64> = Vec::new();
    // the line a record starts on, counted here: the crate's record position is where it began to read (before
    // the previous line's end and any blank lines), and its line count takes a CR LF for two
    let (mut counted, mut line) = (0usize, no + 1);
    loop {
        let mut at = reader.position().byte() as usize;
        let more = reader.read_byte_record(&mut record).map_err(|e| Failure::new(msg!("CSV: ", e.to_string())))?;
        if !more {
            break;
        }
        let end = reader.position().byte() as usize;
        while at < end && matches!(body[at], b'\r' | b'\n') {
            at += 1;
        }
        line += body[counted..at].iter().filter(|&&c| c == b'\n').count() as i64;
        counted = at;
        if let Err(what) = check_quoting(&body[at..end]) {
            fail!("line ", line, ": ", what.to_string());
        }
        cells.extend_from_slice(record.as_slice());
        rows.push(
            record
                .iter()
                .map(|field| if field.is_empty() { Bytes::new() } else { cells.split_to(field.len()).freeze() })
                .collect(),
        );
        lines.push(line);
    }
    if rows.is_empty() {
        fail!("CSV: no header row");
    }
    let header = rows.remove(0);
    let header_line = lines.remove(0);
    for (i, name) in header.iter().enumerate() {
        if header[..i].contains(name) {
            fail!("line ", header_line, ": duplicate column names");
        }
    }
    for (r, &line) in rows.iter().zip(&lines) {
        if r.len() != header.len() {
            fail!("line ", line, ": ", r.len(), " cells, the header has ", header.len());
        }
    }
    Ok(Csv { directives, header, rows, row_lines: lines })
}

fn hex_digit(c: u8) -> i32 {
    match c {
        b'0'..=b'9' => (c - b'0') as i32,
        b'a'..=b'f' => (c - b'a' + 10) as i32,
        b'A'..=b'F' => (c - b'A' + 10) as i32,
        _ => -1,
    }
}

// ----------------------------------------------------------------------------------------------- scalars

fn int_range(t: Type) -> (i64, i64, u32) {
    match t {
        Type::S8 => (-128, 127, 8),
        Type::U8 | Type::Bool => (0, 255, 8),
        Type::S16 => (-32768, 32767, 16),
        Type::U16 => (0, 65535, 16),
        Type::S32 => (-2147483648, 2147483647, 32),
        _ => (0, 4294967295, 32),
    }
}

fn is_hex_int(s: &[u8]) -> bool {
    s.len() >= 3 && s[0] == b'0' && (s[1] == b'x' || s[1] == b'X') && s[2..].iter().all(|&c| hex_digit(c) >= 0)
}

/// An integer in the field's range.
pub fn parse_int(text: &[u8], t: Type) -> Res<i64> {
    let s = trim(text);
    let (lo, hi, width) = int_range(t);
    if t == Type::Bool && (s == b"true" || s == b"false") {
        return Ok((s == b"true") as i64);
    }
    if is_hex_int(s) {
        let mut v: u64 = 0;
        for &c in &s[2..] {
            v = v.wrapping_mul(16).wrapping_add(hex_digit(c) as u64);
            if v >= (1u64 << width) {
                fail!("'", text, "' does not fit ", "the field");
            }
        }
        let mut r = v as i64;
        if lo < 0 && r > hi {
            r -= 1i64 << width;
        }
        return Ok(r);
    }
    let mut i = 0;
    let mut neg = false;
    if i < s.len() && (s[i] == b'+' || s[i] == b'-') {
        neg = s[i] == b'-';
        i += 1;
    }
    if i >= s.len() {
        fail!("'", text, "' is not an integer");
    }
    let mut v: i64 = 0;
    while i < s.len() {
        if !s[i].is_ascii_digit() {
            fail!("'", text, "' is not an integer");
        }
        v = v * 10 + (s[i] - b'0') as i64;
        if v > 5000000000 {
            fail!("'", text, "' out of range");
        }
        i += 1;
    }
    if neg {
        v = -v;
    }
    if v < lo || v > hi {
        fail!("'", text, "' out of range");
    }
    Ok(v)
}

fn is_decimal(s: &[u8]) -> bool {
    // ^[+-]?([0-9]+\.?[0-9]*|\.[0-9]+)([eE][+-]?[0-9]+)?$
    let (mut i, n) = (0, s.len());
    if i < n && (s[i] == b'+' || s[i] == b'-') {
        i += 1;
    }
    let d0 = i;
    while i < n && s[i].is_ascii_digit() {
        i += 1;
    }
    let int_digits = i > d0;
    if i < n && s[i] == b'.' {
        i += 1;
        let f0 = i;
        while i < n && s[i].is_ascii_digit() {
            i += 1;
        }
        if !int_digits && i == f0 {
            return false;
        }
    } else if !int_digits {
        return false;
    }
    if i < n && (s[i] == b'e' || s[i] == b'E') {
        i += 1;
        if i < n && (s[i] == b'+' || s[i] == b'-') {
            i += 1;
        }
        let e0 = i;
        while i < n && s[i].is_ascii_digit() {
            i += 1;
        }
        if i == e0 {
            return false;
        }
    }
    i == n
}

/// A float32 or `.inf`/`.nan`/a hex bit pattern, as its bits (correctly rounded).
pub fn parse_f32(text: &[u8]) -> Res<u32> {
    let s = trim(text);
    let is = |names: &[&[u8]]| names.iter().any(|n| s.eq_ignore_ascii_case(n));
    if is(&[b".inf", b"+.inf", b"inf", b"+inf", b"infinity"]) {
        return Ok(0x7f800000);
    }
    if is(&[b"-.inf", b"-inf", b"-infinity"]) {
        return Ok(0xff800000);
    }
    if is(&[b".nan", b"nan"]) {
        return Ok(0x7fc00000);
    }
    if is_hex_int(s) {
        let mut v: u64 = 0;
        for &c in &s[2..] {
            v = v.wrapping_mul(16).wrapping_add(hex_digit(c) as u64);
            if v >> 32 != 0 {
                fail!("'", text, "': more than 32 bits");
            }
        }
        return Ok(v as u32);
    }
    if !is_decimal(s) {
        fail!("'", text, "' is not a number");
    }
    let neg = s[0] == b'-';
    let body = if s[0] == b'+' || s[0] == b'-' { &s[1..] } else { s };
    // f32::from_str is correctly rounded, as std::from_chars is; its overflow and underflow results (infinity, zero)
    // are caught below as from_chars' out-of-range. is_decimal checked the syntax.
    let f: f32 = std::str::from_utf8(body).expect("ASCII").parse().expect("is_decimal checked the syntax");
    let bits = f.to_bits();
    if bits == 0x7f800000 {
        fail!("'", text, "' is outside the float range");
    }
    if bits == 0 {
        for &c in body {
            if (b'1'..=b'9').contains(&c) {
                fail!("'", text, "' is outside the float range");
            }
            if c == b'e' || c == b'E' {
                break;
            }
        }
    }
    Ok(if neg { bits | 0x80000000 } else { bits })
}

/// A text cell's bytes as the game keeps them: UTF-8 (decision D6), checked to be well-formed (no overlong form,
/// no surrogate, nothing past U+10FFFF).
pub fn encode_text(text: &[u8]) -> Res<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len());
    encode_text_into(text, &mut out)?;
    Ok(out)
}

/// `encode_text` appended to `out` (a reused buffer).
pub fn encode_text_into(text: &[u8], out: &mut Vec<u8>) -> Res<()> {
    if std::str::from_utf8(text).is_err() {
        fail!("not UTF-8 text");
    }
    out.extend_from_slice(text);
    Ok(())
}

/// A character past ASCII's printable ones that a YAML document must not hold as it is (YAML 1.2, 5.1).
fn unprintable(ch: char) -> bool {
    matches!(ch, '\u{7f}'..='\u{84}' | '\u{86}'..='\u{9f}' | '\u{fffe}' | '\u{ffff}')
}

fn escape(ch: char, out: &mut Vec<u8>) {
    let cp = ch as u32;
    out.extend_from_slice(if cp <= 0xff { format!("\\x{cp:02x}") } else { format!("\\u{cp:04x}") }.as_bytes());
}

/// The game's text (UTF-8) -> a double-quoted YAML scalar: what `encode_text` reads back. A byte that is not part of
/// a well-formed sequence is written as U+FFFD.
pub fn quote_text(bytes: &[u8]) -> Vec<u8> {
    let mut out = vec![b'"'];
    for ch in String::from_utf8_lossy(bytes).chars() {
        if ch == '"' || ch == '\\' {
            out.push(b'\\');
            out.push(ch as u8);
        } else if ch < ' ' || unprintable(ch) {
            escape(ch, &mut out);
        } else {
            out.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
        }
    }
    out.push(b'"');
    out
}

/// A document of `quote_text`'s scalars from before it escaped [`unprintable`] characters -> the one it writes now;
/// none when it has no such character.
pub fn escape_unprintable(document: &[u8]) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(document).ok().filter(|t| t.contains(unprintable))?;
    let mut out = Vec::with_capacity(document.len());
    for ch in text.chars() {
        if unprintable(ch) {
            escape(ch, &mut out);
        } else {
            out.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
        }
    }
    Some(out)
}

/// An id: a lowercase letter, then a-z, 0-9 or _ (tools/eedata/tables.py ID_RE).
pub fn is_id(s: &[u8]) -> bool {
    !s.is_empty()
        && s[0].is_ascii_lowercase()
        && s.iter().all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
}

// -------------------------------------------------------------------------------------------------- reading

/// A mapping read key by key; `leftover` fails on a key nobody asked for.
pub struct Getter<'a> {
    pub map: &'a Node,
    pub where_: &'a [u8],
    used: Vec<bool>,
    cursor: usize,
}

impl<'a> Getter<'a> {
    pub fn new(map: &'a Node, where_: &'a [u8]) -> Getter<'a> {
        Getter::reusing(map, where_, Vec::new())
    }

    /// A Getter whose key marks reuse `used` (a buffer kept from row to row: `into_used` gives it back).
    pub fn reusing(map: &'a Node, where_: &'a [u8], mut used: Vec<bool>) -> Getter<'a> {
        used.clear();
        used.resize(map.keys.len(), false);
        Getter { map, where_, used, cursor: 0 }
    }

    pub fn into_used(self) -> Vec<bool> {
        self.used
    }

    /// The value, or None when the key is absent or holds a null.
    pub fn get(&mut self, key: &str) -> Option<&'a Node> {
        let n = self.map.keys.len();
        for k in 0..n {
            let i = (self.cursor + k) % n;
            if self.map.keys[i] == key.as_bytes() {
                self.used[i] = true;
                self.cursor = i + 1;
                let v = &self.map.items[i];
                return if v.is_missing() { None } else { Some(v) };
            }
        }
        None
    }

    pub fn leftover(&self) -> Res<()> {
        let mut extra: Vec<u8> = Vec::new();
        let mut count = 0;
        for (key, &used) in self.map.keys.iter().zip(&self.used) {
            if !used {
                if count < 5 {
                    if !extra.is_empty() {
                        extra.extend_from_slice(b", ");
                    }
                    extra.extend_from_slice(key);
                }
                count += 1;
            }
        }
        if count > 0 {
            fail!(self.where_, ": unknown key(s) ", &extra);
        }
        Ok(())
    }
}

/// An array value's n elements (`elems`): element k, None when missing (past the list's end, or a null).
#[derive(Clone, Copy)]
pub struct Elems<'a> {
    items: &'a [Node],
    n: usize,
}

impl<'a> Elems<'a> {
    pub fn get(&self, k: usize) -> Option<&'a Node> {
        self.items.get(k).filter(|item| !item.is_missing())
    }
    pub fn len(&self) -> usize {
        self.n
    }
    pub fn is_empty(&self) -> bool {
        self.n == 0
    }
    pub fn iter(&self) -> ElemsIter<'a> {
        ElemsIter { e: *self, k: 0 }
    }
}

/// The elements of an `Elems` in order.
pub struct ElemsIter<'a> {
    e: Elems<'a>,
    k: usize,
}

impl<'a> Iterator for ElemsIter<'a> {
    type Item = Option<&'a Node>;
    fn next(&mut self) -> Option<Self::Item> {
        if self.k >= self.e.n {
            return None;
        }
        self.k += 1;
        Some(self.e.get(self.k - 1))
    }
}

impl<'a> IntoIterator for Elems<'a> {
    type Item = Option<&'a Node>;
    type IntoIter = ElemsIter<'a>;
    fn into_iter(self) -> ElemsIter<'a> {
        ElemsIter { e: self, k: 0 }
    }
}

/// An array value -> its n elements (None = missing); fails when it is not a list or has more than n.
pub fn elems<'a, W: Part + ?Sized>(v: Option<&'a Node>, n: usize, where_: &W, name: &str) -> Res<Elems<'a>> {
    let Some(v) = v else { return Ok(Elems { items: &[], n }) };
    if v.kind != Kind::List {
        fail!(where_, ": ", name, " must be a list");
    }
    if v.items.len() > n {
        fail!(where_, ": ", name, " has ", v.items.len(), " elements, the field has ", n);
    }
    Ok(Elems { items: &v.items, n })
}

pub fn scalar_text<'a, W: Part + ?Sized>(v: &'a Node, where_: &W, name: &str, what: &str) -> Res<&'a [u8]> {
    if v.kind != Kind::Scalar {
        fail!(where_, ": ", name, ": a list where ", what, " belongs");
    }
    Ok(&v.text)
}

/// A number field's bits: `Number` in the C++ (a missing value is 0).
pub fn number<W: Part + ?Sized>(field: &str, ty: Type, v: Option<&Node>, where_: &W) -> Res<u32> {
    let Some(v) = v else { return Ok(0) };
    let attempt = (|| -> Res<u32> {
        let t = scalar_text(v, where_, field, "a number")?;
        if ty == Type::F32 {
            parse_f32(t)
        } else {
            Ok(parse_int(t, ty)? as u32)
        }
    })();
    attempt.map_err(|e| {
        let w = msg!(where_);
        if e.text.starts_with(&w) {
            e
        } else {
            Failure::new(msg!(w, ": ", field, ": ", &e.text))
        }
    })
}

/// A string field: empty when missing, UTF-8 checked.
pub fn text_value<W: Part + ?Sized>(v: Option<&Node>, where_: &W, name: &str) -> Res<Vec<u8>> {
    let Some(v) = v else { return Ok(Vec::new()) };
    let t = scalar_text(v, where_, name, "a string")?;
    encode_text(t).map_err(|e| Failure::new(msg!(where_, ": ", name, ": ", &e.text)))
}

/// `text_value` into `out` (cleared first), a buffer reused from row to row.
pub fn text_value_into<W: Part + ?Sized>(v: Option<&Node>, where_: &W, name: &str, out: &mut Vec<u8>) -> Res<()> {
    out.clear();
    let Some(v) = v else { return Ok(()) };
    let t = scalar_text(v, where_, name, "a string")?;
    encode_text_into(t, out).map_err(|e| Failure::new(msg!(where_, ": ", name, ": ", &e.text)))
}

/// A document's value that must be there: its text (`NodeScalar`).
pub fn node_scalar<'a, W: Part + ?Sized>(v: Option<&'a Node>, where_: &W, name: &str) -> Res<&'a [u8]> {
    match v {
        Some(n) if !n.is_missing() => scalar_text(n, where_, name, "a value"),
        _ => {
            fail!(where_, ": ", name, ": missing");
        }
    }
}

/// A signed 32-bit integer of a document (`NodeInt`).
pub fn node_int<W: Part + ?Sized>(v: Option<&Node>, where_: &W, name: &str) -> Res<i64> {
    let t = node_scalar(v, where_, name)?;
    parse_int(t, Type::S32).map_err(|e| Failure::new(msg!(where_, ": ", name, ": ", &e.text)))
}

/// A float of a document (`NodeFloat`).
pub fn node_float<W: Part + ?Sized>(v: Option<&Node>, where_: &W, name: &str) -> Res<f32> {
    let t = node_scalar(v, where_, name)?;
    let bits = parse_f32(t).map_err(|e| Failure::new(msg!(where_, ": ", name, ": ", &e.text)))?;
    Ok(f32::from_bits(bits))
}

/// A boolean of a document (`NodeBool`): 0/1, true/false.
pub fn node_bool<W: Part + ?Sized>(v: Option<&Node>, where_: &W, name: &str) -> Res<bool> {
    let t = node_scalar(v, where_, name)?;
    parse_int(t, Type::Bool).map(|x| x != 0).map_err(|e| Failure::new(msg!(where_, ": ", name, ": ", &e.text)))
}

/// A string of a document as UTF-8 bytes; a missing one is empty (`NodeText`).
pub fn node_text<W: Part + ?Sized>(v: Option<&Node>, where_: &W, name: &str) -> Res<Vec<u8>> {
    match v {
        Some(n) if !n.is_missing() => text_value(Some(n), where_, name),
        _ => Ok(Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn yaml(text: &str) -> Res<Node> {
        parse_yaml(text.as_bytes())
    }
    fn err(r: Res<Node>) -> Vec<u8> {
        r.unwrap_err().text
    }

    #[test]
    fn trim_like_the_cpp() {
        assert_eq!(trim(b"  a b\t"), b"a b");
        assert_eq!(trim(b" \t"), b"");
        assert_eq!(rtrim(b"a\r", b"\r"), b"a");
        assert_eq!(rtrim(b"\r\r", b"\r"), b"");
    }

    #[test]
    fn yaml_keys_and_plain_values_share_the_source_after_parsing() {
        let src = Bytes::from(b"key: value\ndecoded: \"a\\nb\"\n".to_vec());
        let doc = parse_yaml_shared(&src).unwrap();
        assert_eq!(doc.keys[0].as_ptr(), src.as_ptr());
        assert_eq!(doc.find(b"key").unwrap().text.as_ptr(), src[5..].as_ptr());
        drop(src);
        assert_eq!(doc.find(b"key").unwrap().text.as_ref(), b"value");
        assert_eq!(doc.find(b"decoded").unwrap().text.as_ref(), b"a\nb");
    }

    #[test]
    fn csv_headers_and_unescaped_cells_share_one_decoded_buffer() {
        let csv = parse_csv(b"a,b\n,\"x\"\"y\"\nz,\n").unwrap();
        assert!(csv.rows[0][0].is_empty());
        assert!(csv.rows[1][1].is_empty());
        let first = &csv.rows[0][1];
        assert_eq!(first.as_ref(), b"x\"y");
        assert_eq!(first.as_ptr(), csv.header[0].as_ptr().wrapping_add(2));
        assert_eq!(csv.rows[1][0].as_ptr(), first.as_ptr().wrapping_add(first.len()));
    }

    #[test]
    fn yaml_comments_end_at_a_blank_hash_and_respect_quotes() {
        let n = yaml("a: 1 # no\n# no\nb: a#b\nc: \"a # b\" # c\nd: 'a # b' # c\n").unwrap();
        assert_eq!(n.find(b"a").unwrap().text.as_ref(), b"1");
        assert_eq!(n.find(b"b").unwrap().text.as_ref(), b"a#b");
        assert_eq!(n.find(b"c").unwrap().text.as_ref(), b"a # b");
        assert_eq!(n.find(b"d").unwrap().text.as_ref(), b"a # b");
        assert_eq!(n.keys.len(), 4);
    }

    #[test]
    fn yaml_scalars_maps_and_lists() {
        let n = yaml("a: 1\nb:\n  c: [1, 'x', \"y\"]\n  d:\n    - 3\n    - e: 4\n      f: 5\n").unwrap();
        assert_eq!(n.kind, Kind::Map);
        assert_eq!(n.find(b"a").unwrap().text.as_ref(), b"1");
        let b = n.find(b"b").unwrap();
        let c = b.find(b"c").unwrap();
        assert_eq!(c.kind, Kind::List);
        assert_eq!(c.items[1].text.as_ref(), b"x");
        assert!(c.items[1].quoted);
        let d = b.find(b"d").unwrap();
        assert_eq!(d.items[0].text.as_ref(), b"3");
        assert_eq!(d.items[1].find(b"f").unwrap().text.as_ref(), b"5");
        assert_eq!(d.items[1].line, 6);
    }

    #[test]
    fn yaml_scalars_keep_their_text() {
        // the crate types these; the node keeps what the file says (the compiler reads it by the field's type)
        let n = yaml("a: 0x10\nb: 1.50\nc: TRUE\nd: ~\ne:\nf: '0x10'\ng: yes\nh: [007, -0.0]\n").unwrap();
        let text = |k: &[u8]| n.find(k).unwrap().text.to_vec();
        assert_eq!(text(b"a"), b"0x10");
        assert_eq!(text(b"b"), b"1.50");
        assert_eq!(text(b"c"), b"TRUE");
        assert_eq!(text(b"d"), b"~");
        assert!(n.find(b"d").unwrap().is_missing());
        assert_eq!(text(b"e"), b"");
        assert!(n.find(b"e").unwrap().is_missing());
        assert_eq!(text(b"f"), b"0x10");
        assert!(n.find(b"f").unwrap().quoted);
        assert_eq!(text(b"g"), b"yes");
        let h = n.find(b"h").unwrap();
        assert_eq!((h.items[0].text.to_vec(), h.items[1].text.to_vec()), (b"007".to_vec(), b"-0.0".to_vec()));
        // an alias is its anchor's value
        let n = yaml("a: &x 5\nb: *x\n").unwrap();
        assert_eq!(n.find(b"b").unwrap().text.as_ref(), b"5");
    }

    #[test]
    fn yaml_quoting_and_escapes() {
        let n = yaml(
            r#"a: "x\t\u00e9\x41\"\\"
b: 'it''s'
"#,
        )
        .unwrap();
        assert_eq!(n.find(b"a").unwrap().text, b"x\t\xC3\xA9A\"\\".to_vec());
        assert_eq!(n.find(b"b").unwrap().text.as_ref(), b"it's");
    }

    #[test]
    fn yaml_errors_name_the_line() {
        // what the hand-written subset refused and YAML refuses too, still with its line
        let starts = |text: &str, line: &str| {
            let e = String::from_utf8(err(yaml(text))).unwrap();
            assert!(e.starts_with(line), "{text:?}: {e}");
            e
        };
        assert!(starts("a:\n\tb: 2\n", "line 2: ").contains("tab"));
        assert!(starts("a: 1\nb: 2\na: 3\n", "line 3: ").contains("duplicate"));
        starts("a: 1\n b: 2\n", "line 2: ");
        starts("a: [1, 2\n", "line 1: ");
        starts("a: \"x\n", "line 1: ");
        starts(r#"a: "\q""#, "line 1: ");
        starts("a: x: y\n", "line 1: ");
        assert!(starts("a: 1\n---\nb: 2\n", "line 3: ").contains("multiple"));
        assert!(starts("b: 1\n<<: {a: 1}\n", "line 2: ").contains("merge"));
        assert!(err(parse_yaml(b"a: 1\nb: \xff\n")).starts_with(b"line 2: "));
        // a YAML 1.1 boolean is a text: the compiler then says it is no boolean
        assert!(node_bool(yaml("a: yes\n").unwrap().find(b"a"), "t", "a").is_err());
    }

    #[test]
    fn yaml_empty_document_is_an_empty_map() {
        let n = yaml("# nothing\n\n").unwrap();
        assert_eq!(n.kind, Kind::Map);
        assert!(n.keys.is_empty());
        assert_eq!(yaml("").unwrap().kind, Kind::Map);
        assert_eq!(yaml("---\na: 1\n").unwrap().keys.len(), 1);
    }

    #[test]
    fn yaml_bom_and_crlf() {
        let n = parse_yaml(b"\xEF\xBB\xBFa: 1\r\nb: 2\r\n").unwrap();
        assert_eq!(n.keys.len(), 2);
        assert_eq!(n.find(b"b").unwrap().line, 2);
    }

    #[test]
    fn csv_records_quotes_and_directives() {
        let c = parse_csv(b"#eedata t\n#format 3\n\nid,x\na,\"1,5\"\n,\"q\"\"r\"\n").unwrap();
        assert_eq!(c.directives.get(&b"eedata"[..]).map(Vec::as_slice), Some(&b"t"[..]));
        assert_eq!(c.header, vec![b"id".to_vec(), b"x".to_vec()]);
        assert_eq!(c.rows.len(), 2);
        assert_eq!(c.rows[0][1], b"1,5".to_vec());
        assert_eq!(c.rows[1][1], b"q\"r".to_vec());
        assert_eq!(c.row_lines, vec![5, 6]);
        // a quoted cell over two lines; a quote inside an unquoted cell is a character
        let c = parse_csv(b"a,b\n\"x\ny\",1\"2\nz,w\n").unwrap();
        assert_eq!(c.rows[0], vec![b"x\ny".to_vec(), b"1\"2".to_vec()]);
        assert_eq!(c.row_lines, vec![2, 4]);
    }

    #[test]
    fn csv_crlf_and_blank_lines_are_skipped() {
        let c = parse_csv(b"id,x\r\n\r\na,1\r\n").unwrap();
        assert_eq!(c.rows.len(), 1);
        assert_eq!(c.row_lines, vec![3]);
        assert_eq!(c.rows[0][1], b"1".to_vec());
    }

    #[test]
    fn csv_errors() {
        assert_eq!(parse_csv(b"").err().unwrap().text, b"CSV: no header row".to_vec());
        assert_eq!(parse_csv(b"#d 1\na,a\n").err().unwrap().text, b"line 2: duplicate column names".to_vec());
        assert_eq!(parse_csv(b"a,b\n1\n").err().unwrap().text, b"line 2: 1 cells, the header has 2".to_vec());
        assert_eq!(parse_csv(b"a,b\n1,2,3\n").err().unwrap().text, b"line 2: 3 cells, the header has 2".to_vec());
        assert_eq!(parse_csv(b"a\n1\n\"x").err().unwrap().text, b"line 3: unterminated quoted field".to_vec());
        assert_eq!(parse_csv(b"a,b\n\"x\"y,1\n").err().unwrap().text, b"line 2: text after a closing quote".to_vec());
        assert_eq!(parse_csv(b"a,b\n1,\"x\" \n").err().unwrap().text, b"line 2: text after a closing quote".to_vec());
        assert_eq!(parse_csv(b"#x 1\n#x 2\na\n").err().unwrap().text, b"line 2: directive #x twice".to_vec());
    }

    #[test]
    fn integers_as_the_cpp_parses_them() {
        assert_eq!(parse_int(b" 007 ", Type::S32).unwrap(), 7);
        assert_eq!(parse_int(b"-2147483648", Type::S32).unwrap(), -2147483648);
        assert_eq!(parse_int(b"0xffffffff", Type::U32).unwrap(), 0xffffffff);
        assert_eq!(parse_int(b"0xffffffff", Type::S32).unwrap(), -1);
        assert_eq!(parse_int(b"0X1F", Type::S32).unwrap(), 31);
        assert_eq!(parse_int(b"true", Type::Bool).unwrap(), 1);
        assert_eq!(parse_int(b"+5", Type::U8).unwrap(), 5);
        assert_eq!(parse_int(b"-0", Type::S8).unwrap(), 0);
    }

    #[test]
    fn integer_errors() {
        assert_eq!(parse_int(b"x", Type::S32).unwrap_err().text, b"'x' is not an integer".to_vec());
        assert_eq!(parse_int(b"256", Type::U8).unwrap_err().text, b"'256' out of range".to_vec());
        assert_eq!(parse_int(b"5000000001", Type::S32).unwrap_err().text, b"'5000000001' out of range".to_vec());
        assert_eq!(parse_int(b"0x100", Type::U8).unwrap_err().text, b"'0x100' does not fit the field".to_vec());
        assert_eq!(parse_int(b"true", Type::U8).unwrap_err().text, b"'true' is not an integer".to_vec());
        assert_eq!(parse_int(b"1e3", Type::S32).unwrap_err().text, b"'1e3' is not an integer".to_vec());
        assert_eq!(parse_int(b"", Type::S32).unwrap_err().text, b"'' is not an integer".to_vec());
    }

    // golden bits: what the C++ compiler (std::from_chars) gives for these strings (cppgate's float sweep)
    #[test]
    fn floats_golden_bits() {
        let golden: &[(&[u8], u32)] = &[
            (b"0.1", 0x3dcccccd),
            (b"1e2", 0x42c80000),
            (b" 3.5 ", 0x40600000),
            (b"+2", 0x40000000),
            (b".5", 0x3f000000),
            (b"5.", 0x40a00000),
            (b"-0", 0x80000000),
            (b"-0.0", 0x80000000),
            (b"0x3f800000", 0x3f800000),
            (b"0.1000000001", 0x3dcccccd),
            (b"16777217", 0x4b800000),
            (b"1.17549435e-38", 0x00800000),
            (b"1.4e-45", 0x00000001),
            (b"3.4028235e38", 0x7f7fffff),
            (b"1.5e-7", 0x34210fb0),
            (b".inf", 0x7f800000),
            (b"-.inf", 0xff800000),
            (b".nan", 0x7fc00000),
            (b"0x7fc00001", 0x7fc00001),
        ];
        for (text, bits) in golden {
            assert_eq!(parse_f32(text).unwrap(), *bits, "{:?}", String::from_utf8_lossy(text));
        }
    }

    #[test]
    fn float_errors() {
        assert_eq!(parse_f32(b"1e39").unwrap_err().text, b"'1e39' is outside the float range".to_vec());
        assert_eq!(parse_f32(b"1e-50").unwrap_err().text, b"'1e-50' is outside the float range".to_vec());
        assert_eq!(parse_f32(b"7e-46").unwrap_err().text, b"'7e-46' is outside the float range".to_vec());
        assert_eq!(parse_f32(b"abc").unwrap_err().text, b"'abc' is not a number".to_vec());
        assert_eq!(parse_f32(b"1e").unwrap_err().text, b"'1e' is not a number".to_vec());
        assert_eq!(parse_f32(b"").unwrap_err().text, b"'' is not a number".to_vec());
        assert_eq!(parse_f32(b"0x100000000").unwrap_err().text, b"'0x100000000': more than 32 bits".to_vec());
        assert_eq!(parse_f32(b"0e-999").unwrap(), 0);
    }

    #[test]
    fn text_values_into_a_reused_buffer() {
        let n = yaml(
            "a: \"café\"
b: [1]
",
        )
        .unwrap();
        let mut buf = b"old".to_vec();
        text_value_into(n.find(b"a"), b"w", "a", &mut buf).unwrap();
        assert_eq!(buf, "café".as_bytes());
        text_value_into(None, b"w", "a", &mut buf).unwrap();
        assert!(buf.is_empty());
        assert_eq!(
            text_value_into(n.find(b"b"), b"w", "b", &mut buf).unwrap_err().text,
            b"w: b: a list where a string belongs".to_vec()
        );
    }

    #[test]
    fn encode_text_keeps_well_formed_utf8() {
        assert_eq!(encode_text("€é".as_bytes()).unwrap(), "€é".as_bytes());
        assert_eq!(encode_text(b"\xC2\x81").unwrap(), b"\xC2\x81"); // a C1 control is a character too
        assert_eq!(encode_text("中😀".as_bytes()).unwrap(), "中😀".as_bytes()); // any character (decision D6)
        assert_eq!(encode_text(b"\xC3").unwrap_err().text, b"not UTF-8 text".to_vec());
        assert_eq!(encode_text(b"\xFF").unwrap_err().text, b"not UTF-8 text".to_vec());
        assert_eq!(encode_text(b"\xC0\x80").unwrap_err().text, b"not UTF-8 text".to_vec()); // an overlong form
        assert_eq!(encode_text(b"\xED\xA0\x80").unwrap_err().text, b"not UTF-8 text".to_vec());
        // a surrogate
    }

    #[test]
    fn quote_text_round_trips() {
        assert_eq!(quote_text("a\"b\\c\x01é€".as_bytes()), "\"a\\\"b\\\\c\\x01é€\"".as_bytes().to_vec());
        // what quote_text writes, the reader gives back as the same bytes
        let n = yaml(&format!("k: {}\n", String::from_utf8(quote_text("x\"\\\n\té😀".as_bytes())).unwrap())).unwrap();
        assert_eq!(text_value(n.find(b"k"), b"w", "k").unwrap(), "x\"\\\n\té😀".as_bytes());
        // every character there is, one name each: ASCII's printable ones as they are
        for block in 0..=0x10ffff / 256u32 {
            let name: String = (block * 256..(block + 1) * 256).filter_map(char::from_u32).collect();
            let quoted = quote_text(name.as_bytes());
            let n = yaml(&format!("k: {}\n", String::from_utf8(quoted).unwrap())).unwrap();
            assert_eq!(text_value(n.find(b"k"), b"w", "k").unwrap(), name.as_bytes(), "{block:#x}00");
        }
        assert_eq!(quote_text("\x7f\u{85}\u{9f}\u{ffff}".as_bytes()), "\"\\x7f\u{85}\\x9f\\uffff\"".as_bytes());
        // a stray byte is written as U+FFFD
        assert_eq!(quote_text(b"a\xe9"), "\"a\u{fffd}\"".as_bytes().to_vec());
    }

    #[test]
    fn ids() {
        assert!(is_id(b"a_1"));
        assert!(!is_id(b"1a"));
        assert!(!is_id(b""));
        assert!(!is_id(b"aB"));
    }

    #[test]
    fn getter_reads_and_reports_unknown_keys() {
        let n = yaml("a: 1\nb: 2\nc: ~\n").unwrap();
        let mut g = Getter::new(&n, b"where");
        assert_eq!(g.get("b").unwrap().text.as_ref(), b"2");
        assert!(g.get("c").is_none()); // a null is absent, but used
        assert_eq!(g.get("a").unwrap().text.as_ref(), b"1");
        assert!(g.leftover().is_ok());
        let mut g = Getter::new(&n, b"where");
        g.get("a");
        assert_eq!(g.leftover().unwrap_err().text, b"where: unknown key(s) b, c".to_vec());
        // a reused buffer starts clear
        let mut g = Getter::reusing(&n, b"where", vec![true; 9]);
        g.get("a");
        assert_eq!(g.leftover().unwrap_err().text, b"where: unknown key(s) b, c".to_vec());
        assert_eq!(g.into_used(), vec![true, false, false]);
    }

    #[test]
    fn elems_checks_shape() {
        let n = yaml("a: [1, ~, 3]\nb: 7\n").unwrap();
        let v = elems(n.find(b"a"), 4, b"w", "a").unwrap();
        assert_eq!(v.len(), 4);
        assert!(v.get(1).is_none());
        assert_eq!(v.get(2).unwrap().text.as_ref(), b"3");
        assert!(v.get(3).is_none());
        assert_eq!(v.iter().map(|x| x.is_some()).collect::<Vec<_>>(), vec![true, false, true, false]);
        assert_eq!(v.into_iter().count(), 4);
        assert_eq!(
            elems(n.find(b"a"), 2, b"w", "a").err().unwrap().text,
            b"w: a has 3 elements, the field has 2".to_vec()
        );
        assert_eq!(elems(n.find(b"b"), 2, b"w", "b").err().unwrap().text, b"w: b must be a list".to_vec());
        let none = elems(None, 2, b"w", "a").unwrap();
        assert_eq!((none.len(), none.get(0).is_none(), none.get(1).is_none()), (2, true, true));
    }

    #[test]
    fn number_prefixes_a_bare_parse_error() {
        let n = yaml("a: x\n").unwrap();
        let v = n.find(b"a").unwrap();
        assert_eq!(number("a", Type::S32, Some(v), b"w").unwrap_err().text, b"w: a: 'x' is not an integer".to_vec());
        assert_eq!(number("a", Type::F32, None, b"w").unwrap(), 0);
        let list = yaml("a: [1]\n").unwrap();
        assert_eq!(
            number("a", Type::S32, Some(list.find(b"a").unwrap()), b"w").unwrap_err().text,
            b"w: a: a list where a number belongs".to_vec()
        );
    }

    #[test]
    fn node_readers() {
        let n = yaml("a: 5\nb: 1.5\nc: true\nd: ~\n").unwrap();
        let get = |k: &[u8]| n.find(k);
        assert_eq!(node_int(get(b"a"), b"w", "a").unwrap(), 5);
        assert_eq!(node_float(get(b"b"), b"w", "b").unwrap(), 1.5);
        assert!(node_bool(get(b"c"), b"w", "c").unwrap());
        assert_eq!(node_int(get(b"d"), b"w", "d").unwrap_err().text, b"w: d: missing".to_vec());
        assert_eq!(node_int(get(b"b"), b"w", "b").unwrap_err().text, b"w: b: '1.5' is not an integer".to_vec());
        assert_eq!(node_text(None, b"w", "x").unwrap(), Vec::<u8>::new());
    }
}
