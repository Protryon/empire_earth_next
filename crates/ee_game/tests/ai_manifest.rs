//! The AI manifest read as the game reads it (cp_engine.rs): serde_json through ee_sim's `ai::json::parse`
//! (docs/MODERNIZATION_PLAN.md A4). These tests of ee_sim's manifest live in ee_game because ee_sim may not have
//! serde_json among its dependencies, not even for its tests: its `PartialEq<Value>` impls for the integer types make
//! ee_sim's `x == y as _` comparisons ambiguous (PORT_LEARNINGS "The dependencies lane, round 2"). The `man`,
//! `choice` and `seat` lines of ee_sim's src/ai/golden_ai.txt are checked here (its golden.rs checks the rest).

use ee_sim::ai::json::{self, Value};
use ee_sim::ai::manifest::{self, Manifest};
use ee_sim::ai::seat;
use ee_sim::ids::PlayerId;

const GOLDEN: &str = include_str!("../../ee_sim/src/ai/golden_ai.txt");
const CASES: &str = include_str!("../../ee_sim/src/ai/golden_manifest_cases.txt");

fn parse(text: &[u8]) -> Result<Value, String> {
    json::parse(text, serde_json::from_slice)
}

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

fn unhex(h: &str) -> Vec<u8> {
    if h == "-" {
        return Vec::new();
    }
    (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect()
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

// ---- the manifest and the seats

/// A line as EECPEngineLog writes it: "EE-AI engine " and at most 899 bytes of the text, then a line end.
fn log_line(text: &[u8]) -> Vec<u8> {
    let text = &text[..text.iter().position(|&c| c == 0).unwrap_or(text.len())];
    [b"EE-AI engine ".as_slice(), &text[..text.len().min(899)], b"\n"].concat()
}

#[test]
fn manifest_and_seats() {
    let path: &[u8] = b"Data\\ai\\ais.json";
    let mut man = Vec::new();
    let mut choice = Vec::new();
    let mut seats = Vec::new();
    for (case, line) in CASES.lines().filter(|l| !l.is_empty()).enumerate() {
        let doc = unhex(line);
        let m = manifest::read(parse(&doc), path, &mut |module| {
            // EECPAIScriptExists over the driver's files: every path without "missing"
            let file = [
                b"Data\\ai\\".as_slice(),
                &module.iter().map(|&c| if c == b'.' { b'\\' } else { c }).collect::<Vec<_>>(),
                b".lua",
            ]
            .concat();
            !file.windows(7).any(|w| w == b"missing")
        });
        let mut log: Vec<Vec<u8>> = m.log.iter().map(|l| log_line(l)).collect();
        if m.listed {
            let ids: Vec<String> = m
                .entries
                .iter()
                .map(|e| format!("{}{}", String::from_utf8_lossy(&e.id), if e.random { "" } else { "(not random)" }))
                .collect();
            let ids = if ids.is_empty() { "none".to_string() } else { ids.join(",") };
            let summary = [path, format!(": {} AIs ({ids}) folder hash 12345678", m.entries.len()).as_bytes()].concat();
            log.push(log_line(&summary));
        }
        for l in &log {
            man.push(format!("man {case} log {}", hex(l)));
        }
        for e in &m.entries {
            man.push(format!(
                "man {case} ai {} {} {} {} {}{}{}",
                hex(&e.id),
                hex(&e.name),
                hex(&e.script),
                hex(&e.description),
                e.random as i32,
                e.sees_all as i32,
                e.fills_garrison as i32
            ));
        }
        man.push(format!("man {case} count {}", 2 + m.entries.len()));
        if case >= 12 {
            continue;
        }
        let ids: Vec<&[u8]> = m.entries.iter().map(|e| e.id.as_slice()).collect();
        let random: Vec<bool> = m.entries.iter().map(|e| e.random).collect();
        for name in ["classic", "random", "next", "", "boom", "rush", "classic_lua", "x", "Boom"] {
            choice.push(format!(
                "choice {case} {} {}",
                hex(name.as_bytes()),
                seat::choice_by_name(name.as_bytes(), &ids).map_or(-1, |choice| i64::from(choice.number()))
            ));
        }
        for env in ["", "classic", "rush,,x,random", "next", "boom,classic_lua,random", "random", ","] {
            let (overrides, unknown) = seat::overrides(env.as_bytes(), &ids);
            let mut results = String::new();
            for c in (0..2 + ids.len() as u32 + 3).map(seat::ComputerEngine::from_number) {
                for s in [0u64, 1, 2, 3, 7, 12345, 0xffff_ffff, 0x8000_0000] {
                    for slot in 0..16u64 {
                        for p in [0, 1, 2, 5, 9].map(|p| PlayerId::new(p).unwrap()) {
                            results += &format!("{},", seat::resolve(c, s, slot, p, &overrides, &random).number());
                        }
                    }
                }
            }
            let choices: String = overrides.iter().map(|c| format!("{},", c.number())).collect();
            let logs: Vec<u8> = unknown
                .iter()
                .flat_map(|n| log_line(&[b"EE_AI_ENGINE: unknown engine '".as_slice(), n, b"' ignored"].concat()))
                .collect();
            seats.push(format!(
                "seat {case} {} {} {} {:016x}",
                hex(env.as_bytes()),
                if choices.is_empty() { "-" } else { &choices },
                hex(&logs),
                fnv64(results.as_bytes())
            ));
        }
    }
    check("man", &man);
    check("choice", &choice);
    check("seat", &seats);
}

// ---- the manifest's checks (were src/ai/manifest.rs's tests)

fn read_all(text: &str) -> Manifest {
    let document = parse(text.as_bytes());
    manifest::read(document, b"Data\\ai\\ais.json", &mut |m| !m.windows(7).any(|w| w == b"missing"))
}

#[test]
fn entries_and_problems() {
    let m = read_all(
        r#"{"ais": [
            {"id": "boom", "script": "boom", "random": true, "x": 1},
            {"id": "Bad", "script": "a"},
            {"id": "next", "script": "a"},
            {"id": "boom", "script": "a"},
            {"id": "b", "script": "a..b"},
            {"id": "c", "script": "missing"},
            {"id": "d", "name": 3},
            7,
            {"id": "e", "name": "N\u0000x", "script": "e.main", "sees_all": true, "fills_garrison": false}
        ]}"#,
    );
    assert_eq!(m.entries.len(), 2);
    assert_eq!(m.entries[0].name, b"boom");
    assert!(m.entries[0].random);
    assert_eq!(m.entries[1].name, b"N");
    assert!(m.entries[1].sees_all);
    let log: Vec<String> = m.log.iter().map(|l| String::from_utf8_lossy(l).into_owned()).collect();
    assert_eq!(log[0], "Data\\ai\\ais.json: ais[0]: unknown key \"x\" ignored");
    assert_eq!(log[1], "Data\\ai\\ais.json: ais[1]: id 'Bad' must be 1 to 64 of a-z, 0-9 and _: skipped");
    assert_eq!(log[2], "Data\\ai\\ais.json: ais[2]: id 'next' is reserved (classic, random, next, none): skipped");
    assert_eq!(log[3], "Data\\ai\\ais.json: ais[3]: id 'boom' is listed twice: skipped");
    assert!(log[4].ends_with("is not a module name (letters, digits and _, in segments separated by dots): skipped"));
    assert_eq!(log[5], "Data\\ai\\ais.json: ais[5]: script 'missing': no such file under Data/ai: skipped");
    assert_eq!(log[6], "Data\\ai\\ais.json: ais[6]: name must be a string: skipped");
    assert_eq!(log[7], "Data\\ai\\ais.json: ais[7]: not an object: skipped");
    assert!(m.listed);
    // a NUL in a text ends it in the line, as the C string argument did
    let m = read_all(r#"{"ais": [{"id": "a\u0000b", "script": "e", "k\u0000x": 1}]}"#);
    assert_eq!(m.log[0], b"Data\\ai\\ais.json: ais[0]: unknown key \"k\" ignored");
    assert_eq!(m.log[1], b"Data\\ai\\ais.json: ais[0]: id 'a: skipped");
}

#[test]
fn lobby_difficulties_name_the_menu_s_difficulties() {
    let m = read_all(
        r#"{"ais": [
            {"id": "a", "script": "a", "lobby_difficulties": ["easy", "hard"]},
            {"id": "b", "script": "b"},
            {"id": "c", "script": "c", "lobby_difficulties": "hard"},
            {"id": "d", "script": "d", "lobby_difficulties": ["hard", 2]}
        ]}"#,
    );
    assert_eq!(m.entries.len(), 2);
    assert_eq!(m.entries[0].lobby_difficulties, [b"easy".to_vec(), b"hard".to_vec()]);
    assert!(m.entries[1].lobby_difficulties.is_empty(), "none: not in the menu");
    let log: Vec<String> = m.log.iter().map(|l| String::from_utf8_lossy(l).into_owned()).collect();
    assert_eq!(log[0], "Data\\ai\\ais.json: ais[2]: lobby_difficulties must be an array of difficulty ids: skipped");
    assert_eq!(log[1], "Data\\ai\\ais.json: ais[3]: lobby_difficulties must be an array of difficulty ids: skipped");
}

#[test]
fn whole_document_errors() {
    let m = read_all("[]");
    assert_eq!(m.log.len(), 1);
    assert!(!m.listed);
    assert!(m.log[0].ends_with(b"an array \"ais\": no AIs read (only classic and random)"));
    let m = read_all("{\"ais\": [}");
    assert_eq!(
        m.log[0],
        b"Data\\ai\\ais.json: expected value at line 1 column 10: no AIs read (only classic and random)"
    );
}

#[test]
fn the_cap() {
    let items: Vec<String> = (0..66).map(|k| format!("{{\"id\": \"a{k}\", \"script\": \"s\"}}")).collect();
    let m = read_all(&format!("{{\"ais\": [{}]}}", items.join(",")));
    assert_eq!(m.entries.len(), 64);
    assert_eq!(m.log.len(), 2);
    assert!(m.log[0].ends_with(b"ais[64]: more than 64 AIs: skipped"));
}

// ---- the reader (were src/ai/json.rs's tests)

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
