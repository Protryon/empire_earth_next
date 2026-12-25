//! The goldens: `golden_ai.txt` is what a scratch driver over the unmodified C++ printed (the functions of
//! `EECPNextLua.cpp`, `EECPNext.cpp`, `EECPNextUnits.cpp` and `EECPEngine.cpp` at the `rust` branch's 78035043,
//! compiled into one exe with fakes of what they reach: PORT_LEARNINGS "R5a.8"). Its generator is replayed here step for
//! step, so every line is checked from the same inputs:
//!
//! - `code`/`reason`/`event`: the name tables; `name`/`key`: the class and tech names of generated data ids;
//! - `nens`: 60 generated next states (every tenth past the decoder's limits): the block's length and FNV-1a 64, then
//!   16 changed blocks (the older versions, bad versions, cuts, a byte more, a bad magic, flipped bytes) decoded onto
//!   another state: whether it reads, and the state then encoded again;
//! - `nenu`: the same for 80 per-unit states (sets and maps as the C++ containers keep them), in the version 3 layout
//!   the driver wrote (`as_v3`: version 4's reflex words left out);
//! - `man`: 427 manifest documents (`golden_manifest_cases.txt`, hex): the log lines (the C++ summary line included,
//!   900 bytes at most) and the entries; `choice`/`seat`: choices by name, EE_AI_ENGINE's lists and a hash of 15,000
//!   resolves per manifest. These three are checked by ee_game's tests/ai_manifest.rs (it reads with serde_json,
//!   which ee_sim may not depend on).
//!
//! The `man` lines are no longer the C++'s: the manifest is read by serde_json since the modernization's A4
//! (2026-12-01), which words its errors differently ("expected value at line 1 column 10"), refuses what is not JSON
//! (`01`, `5.`, bytes that are not UTF-8, lone surrogate escapes) and nests up to 128 deep (the C++ 32).

use std::collections::{BTreeMap, BTreeSet};

use crate::ai::names::{self, Names};
use crate::ai::next_save;
use crate::ai::units_save::{
    self, EeAiUnitsLimits, EeAiUnitsMark, EeAiUnitsRemembered, UnitEventKind, UnitsEvent, UnitsSave,
};

const GOLDEN: &str = include_str!("golden_ai.txt");

fn fnv64(b: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &c in b {
        h = (h ^ c as u64).wrapping_mul(0x100000001b3);
    }
    h
}

fn hex(b: &[u8]) -> String {
    if b.is_empty() {
        return "-".into();
    }
    b.iter().map(|c| format!("{c:02x}")).collect()
}

/// The driver's generator.
struct Gen(u32);

impl Gen {
    fn new(seed: u32) -> Gen {
        Gen(seed.wrapping_mul(2654435761).wrapping_add(1))
    }
    fn next(&mut self) -> u32 {
        let mut s = self.0;
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        self.0 = s;
        s
    }
    fn val(&mut self) -> i32 {
        let r = self.next();
        match r % 4 {
            0 => 0,
            1 => (self.next() % 200) as i32 - 50,
            2 => self.next() as i32,
            _ => (self.next() % 100000) as i32,
        }
    }
    fn count(&mut self, max: u32) -> u32 {
        self.next() % (max + 1)
    }
    fn str(&mut self, max: u32, binary: bool) -> Vec<u8> {
        let n = self.count(max);
        (0..n)
            .map(|_| {
                let c = self.next();
                if binary {
                    (c & 0xff) as u8
                } else {
                    b'a' + (c % 26) as u8
                }
            })
            .collect()
    }
}

fn expected(kind: &str) -> Vec<&'static str> {
    GOLDEN.lines().filter(|l| l.split(' ').next() == Some(kind)).collect()
}

fn check(kind: &str, got: &[String]) {
    let want = expected(kind);
    assert_eq!(want.len(), got.len(), "{kind}: line count");
    for (k, (w, g)) in want.iter().zip(got).enumerate() {
        assert_eq!(w, g, "{kind}: line {k}");
    }
}

#[test]
fn name_tables() {
    let mut got = Vec::new();
    for c in -2..=4 {
        got.push(format!("code {c} {}", names::code_name(c).to_str().unwrap()));
    }
    check("code", &got);
    got.clear();
    for r in -1..=15 {
        got.push(format!("reason {r} {}", names::reason_name(r).to_str().unwrap()));
    }
    check("reason", &got);
    got.clear();
    // kinds 5 and 6 are this branch's tribute and help_request events (the C++ named both "?").
    for e in -1..=6 {
        let kind = names::StrategyEventKind::from_number(e);
        got.push(format!(
            "event {e} {} {}",
            kind.name().unwrap_or(c"?").to_str().unwrap(),
            kind.name().unwrap_or(c"unknown").to_str().unwrap()
        ));
    }
    check("event", &got);
}

#[test]
fn class_and_tech_names() {
    let mut g = Gen::new(4242);
    let mut rows: [BTreeMap<i64, Vec<u8>>; 2] = [BTreeMap::new(), BTreeMap::new()];
    for table in rows.iter_mut() {
        for _ in 0..120 {
            let key = (g.next() % 400) as i64;
            let id = if g.next().is_multiple_of(9) {
                format!("dbobjects_{}", g.next() % 500).into_bytes()
            } else {
                g.str(3, false)
            };
            table.insert(key, id);
        }
    }
    let classes = Names::new(rows[0].clone(), b"dbobjects_");
    let techs = Names::new(rows[1].clone(), b"dbtechtree_");
    let mut got = Vec::new();
    for k in -3..=420 {
        got.push(format!("name {k} {} {}", hex(&classes.name_of(k)), hex(&techs.name_of(k))));
    }
    check("name", &got);
    let mut queries: Vec<Vec<u8>> = rows.iter().flat_map(|t| t.values().cloned()).collect();
    for q in [
        "dbobjects_",
        "dbobjects_7",
        "dbobjects_12",
        "dbobjects_1x",
        "dbobjects_0",
        "dbobjects_00042",
        "dbobjects_1000000009",
        "dbobjects_10000000090",
        "dbtechtree_",
        "dbtechtree_3",
        "dbtechtree_401",
        "",
        "DBOBJECTS_5",
        "dbobjects_-1",
    ] {
        queries.push(q.as_bytes().to_vec());
    }
    for _ in 0..300 {
        let prefix = if !g.next().is_multiple_of(2) { "dbobjects_" } else { "dbtechtree_" };
        let key = g.next() % 600;
        queries.push(format!("{prefix}{key}").into_bytes());
    }
    // EECPNextClassByName: a key of a class the table has (the driver's: 500 classes, every seventh from 3 missing)
    let class_by_name = |q: &[u8]| {
        let k = classes.key_of(q);
        if (0..500).contains(&k) && k % 7 != 3 {
            k
        } else {
            -1
        }
    };
    got.clear();
    for q in &queries {
        got.push(format!("key {} {} {}", hex(q), class_by_name(q), techs.key_of(q)));
    }
    check("key", &got);
}

// ---- EENS
// The `nens` lines of golden_ai.txt are the C++ block of the rust branch's 78035043 (versions 1-6 with the C++ army
// groups and the economy verbs' state). Main's stage 6 (the economy verbs in Lua, the C++ groups deleted) wrote a new
// version 6 without them, which next_save.rs now follows (its own tests check the layout); the old lines are kept
// as the record of what the driver printed and are no longer replayed.

// ---- the changed blocks (the EENU replay's)

fn put_le(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

/// The driver's changed blocks.
fn mutations(seed: u32, b: &[u8], tails: &[usize]) -> Vec<(String, Vec<u8>)> {
    let mut out = vec![("same".to_string(), b.to_vec())];
    let version = b[4] as i32;
    let mut cut = 0;
    for (k, t) in tails.iter().enumerate() {
        cut += t;
        let mut o = b[..b.len() - cut].to_vec();
        let v = version - 1 - k as i32;
        put_le(&mut o, 4, v as u32);
        out.push((format!("v{v}"), o));
    }
    for v in [0u32, version as u32 + 1, 0xffff_ffff] {
        let mut o = b.to_vec();
        put_le(&mut o, 4, v);
        out.push((format!("ver{v}"), o));
    }
    out.push(("cut1".into(), b[..b.len() - 1].to_vec()));
    out.push(("cuthalf".into(), b[..b.len() / 2].to_vec()));
    out.push(("cut7".into(), b[..7].to_vec()));
    out.push(("extra".into(), [b, &[0]].concat()));
    let mut m = b.to_vec();
    m[0] = b'X';
    out.push(("magic".into(), m));
    let mut g = Gen::new(seed.wrapping_mul(7).wrapping_add(3));
    for _ in 0..4 {
        let mut o = b.to_vec();
        let at = g.next() % o.len() as u32;
        let x = 1 + g.next() % 255;
        o[at as usize] ^= x as u8;
        out.push((format!("xor{at}_{x}"), o));
    }
    out
}

// ---- EENU

/// A per-unit state as the C++ containers keep it.
#[derive(Default)]
struct Units {
    held: BTreeSet<i32>,
    events: Vec<UnitsEvent>,
    /// The kinds a generated state's events have in its block: some are no kind's number.
    kinds: Vec<i32>,
    forward: BTreeMap<i32, (i32, i32)>,
    memory: BTreeMap<i32, EeAiUnitsRemembered>,
    memory_ms: i32,
    memory_next: i32,
    naval: bool,
    danger: bool,
    micro: i32,
    hurt: Vec<[i32; 2]>,
    marks: Vec<EeAiUnitsMark>,
    trades: BTreeMap<(i32, i32), (i32, i32)>,
}

impl Units {
    fn save(&self) -> UnitsSave {
        UnitsSave {
            version: units_save::VERSION,
            held: self.held.iter().copied().collect(),
            events: self.events.clone(),
            forward: self.forward.iter().map(|(&a, &(b, t))| [a, b, t]).collect(),
            memory: self.memory.values().copied().collect(),
            memory_ms: self.memory_ms,
            memory_next: self.memory_next,
            reflex_naval_flee: self.naval,
            reflex_danger: self.danger,
            micro_next: self.micro,
            hurt: self.hurt.clone(),
            marks: self.marks.clone(),
            trades: self.trades.iter().map(|(&(a, b), &(c, d))| [a, b, c, d]).collect(),
            reflex_militia: true,
            reflex_held: false,
        }
    }
    /// `EECPUnitsLoadState`'s puts.
    fn load(d: &UnitsSave) -> Units {
        let mut u = Units {
            held: d.held.iter().copied().collect(),
            events: d.events.clone(),
            memory_ms: d.memory_ms,
            memory_next: d.memory_next,
            naval: d.reflex_naval_flee,
            danger: d.reflex_danger,
            micro: d.micro_next,
            hurt: d.hurt.clone(),
            marks: d.marks.clone(),
            ..Units::default()
        };
        for f in &d.forward {
            u.forward.insert(f[0], (f[1], f[2]));
        }
        for r in &d.memory {
            u.memory.insert(r.id, *r);
        }
        for t in &d.trades {
            u.trades.insert((t[0], t[1]), (t[2], t[3]));
        }
        u
    }
}

fn gen_units(seed: u32, big: bool) -> Units {
    let mut g = Gen::new(seed);
    let mut s = Units::default();
    let n = if big { 300 } else { g.count(6) };
    for _ in 0..n {
        s.held.insert(g.val());
    }
    let n = if big { 513 } else { g.count(4) };
    for _ in 0..n {
        let mut kind = 1 + (g.next() % 7) as i32;
        if g.next().is_multiple_of(16) {
            kind = if !g.next().is_multiple_of(2) { 0 } else { 8 };
        }
        s.kinds.push(kind);
        s.events.push(UnitsEvent {
            kind: UnitEventKind::Attacked,
            unit: g.val(),
            other: g.val(),
            unit_type: g.val(),
            amount: g.val(),
            time: g.val(),
        });
    }
    for _ in 0..g.count(4) {
        let (a, b, t) = (g.val(), g.val(), g.val());
        s.forward.insert(a, (b, t));
    }
    let n = if big { 4001 } else { g.count(4) };
    for _ in 0..n {
        let id = g.val();
        let r = EeAiUnitsRemembered {
            id,
            player: g.val(),
            unit_type: g.val(),
            x: g.val(),
            y: g.val(),
            hit_points: g.val(),
            seen: g.val(),
            building: g.val(),
        };
        s.memory.insert(id, r);
    }
    s.memory_ms = g.val();
    s.memory_next = g.val();
    s.naval = g.next() & 1 != 0;
    s.danger = g.next() & 1 != 0;
    s.micro = g.val();
    let n = if big { 257 } else { g.count(3) };
    for _ in 0..n {
        s.hurt.push([g.val(), g.val()]);
    }
    let n = if big { 65 } else { g.count(3) };
    for _ in 0..n {
        s.marks.push(EeAiUnitsMark { x: g.val(), y: g.val(), r: g.val(), value: g.val(), until: g.val() });
    }
    let n = if big { 1025 } else { g.count(3) };
    for _ in 0..n {
        let (a, b, c, d) = (g.val(), g.val(), g.val(), g.val());
        s.trades.insert((a, b), (c, d));
    }
    s
}

/// The block of a generated state: its kinds go in as numbers.
fn units_bytes(s: &Units) -> Vec<u8> {
    let mut b = units_save::encode(&s.save());
    let first = 16 + 4 * s.held.len();
    for (event, kind) in b[first..].as_chunks_mut::<24>().0.iter_mut().zip(&s.kinds) {
        event[..4].copy_from_slice(&kind.to_le_bytes());
    }
    b
}

/// The C++ knew the kinds up to `Converted`, and refused a block with another.
fn decode_units(b: &[u8]) -> Option<UnitsSave> {
    units_save::decode(b, &LIMITS).filter(|s| s.events.iter().all(|e| e.kind as i32 <= UnitEventKind::Converted as i32))
}

/// A block as the driver's C++ wrote it: version 3, before the militia and held reflexes (version 4 appends them, two
/// int32 words; the golden predates them, so a version 4 block is compared in that layout).
fn as_v3(mut b: Vec<u8>) -> Vec<u8> {
    if b.len() >= 16 && b[4] == 4 {
        b.truncate(b.len() - 8);
        b[4] = 3;
    }
    b
}

const LIMITS: EeAiUnitsLimits = EeAiUnitsLimits { max_events: 512, max_remembered: 4000, max_trades: 1024 };

#[test]
fn units_block() {
    let mut got = Vec::new();
    for seed in 1..=80u32 {
        let s = gen_units(seed, seed % 10 == 9);
        let b = as_v3(units_bytes(&s));
        got.push(format!("nenu enc {seed} {} {:016x}", b.len(), fnv64(&b)));
        if seed <= 3 {
            got.push(format!("nenu hex {seed} {}", hex(&b)));
        }
        let tails = [4 + 16 * s.trades.len(), 4 + 8 * s.hurt.len() + 4 + 20 * s.marks.len()];
        for (name, m) in mutations(seed, &b, &tails) {
            match decode_units(&m) {
                None => got.push(format!("nenu dec {seed} {name} 0")),
                Some(d) => {
                    let again = as_v3(units_save::encode(&Units::load(&d).save()));
                    got.push(format!("nenu dec {seed} {name} 1 {} {:016x} 0 0 0 0 0 0", again.len(), fnv64(&again)));
                }
            }
        }
    }
    check("nenu", &got);
}

/// The blocks of real saves (TEST ONLY, not in the repository: EE_AI_BLOCKS names a folder of `block-*-EENS.bin` /
/// `block-*-EENU.bin` files, e.g. from saved games' players chunks): each decodes, and encodes to the same bytes.
#[test]
#[ignore]
fn real_blocks() {
    let dir = std::env::var("EE_AI_BLOCKS").expect("EE_AI_BLOCKS");
    let mut n = 0;
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        let b = std::fs::read(&p).unwrap();
        if name.ends_with("EENS.bin") {
            let d = next_save::decode(&b, 200).unwrap_or_else(|| panic!("{name}"));
            assert_eq!(next_save::encode(&d), b, "{name}");
        } else if name.ends_with("EENU.bin") {
            let d = units_save::decode(&b, &LIMITS).unwrap_or_else(|| panic!("{name}"));
            assert_eq!(units_save::encode(&d), b, "{name}");
        } else {
            continue;
        }
        n += 1;
    }
    assert!(n > 0);
    eprintln!("{n} real blocks");
}
