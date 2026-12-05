//! Pure-Rust integration tests for `ee_won_net` (replaces the wire/crypto/config coverage of retired `tests/won/`).
#![forbid(unsafe_code)]

use std::path::Path;

use ee_won_net::blowfish::Blowfish;
use ee_won_net::buffer::EeWonWriteBuffer;
use ee_won_net::cfgparser::EeWonCfgParser;
use ee_won_net::config::Token;
use ee_won_net::ipaddr::{compare_six, dotted, parse_no_dns, Addr};

#[test]
fn blowfish_encrypt_decrypt_roundtrip() {
    let mut bf = Blowfish::default();
    assert!(bf.set_key(b"0123456789abcdef"));
    assert!(bf.is_valid());
    for payload in [&b""[..], &b"A"[..], &b"12345678"[..], &b"Empire Earth WON lobby session payload 1234567890!"[..]] {
        let enc = bf.encrypt(payload).expect("encrypt");
        let dec = bf.decrypt(&enc).expect("decrypt");
        assert_eq!(dec, payload);
    }
}

#[test]
fn write_buffer_length_prefixed_framing() {
    let mut wb = EeWonWriteBuffer::new(4, true);
    wb.append_bytes(b"WON!");
    wb.append_field(b"EmpireEarth", 2);
    wb.append_utf16le(b"Lobby", 2);
    let bb = wb.to_byte_buffer(true);
    assert!(!bb.is_null());
    let bytes = bb.bytes();
    // 4-byte length prefix includes the prefix itself.
    let declared = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
    assert_eq!(declared, bytes.len());
    assert_eq!(&bytes[4..8], b"WON!");
    // Original writer is emptied after release=true.
    assert_eq!(wb.length(), 0);
}

#[test]
fn ipaddr_parse_format_and_six_bytes() {
    let a = parse_no_dns(b"192.168.1.42:33334", 1234).expect("parse ipv4:port");
    assert_eq!(dotted(a.host().to_be()), "192.168.1.42");
    assert_eq!(a.host_port(), 33334);
    let six = a.six_bytes();
    let b = Addr::from_six_bytes(&six);
    assert_eq!(compare_six(&a, &b), std::cmp::Ordering::Equal);

    let c = parse_no_dns(b"10.0.0.1", 15101).expect("parse ipv4 default port");
    assert_eq!(dotted(c.host().to_be()), "10.0.0.1");
    assert_eq!(c.host_port(), 15101);
}

#[test]
fn config_parser_defines_and_real_cfg_resources() {
    // 1. Synthetic grammar + define stack check (always runs).
    let mut p = EeWonCfgParser::new();
    p.push_define_stack();
    assert!(p.add_define(b"MY_COLOR", b"0x112233", false));
    assert_eq!(p.get_define(b"MY_COLOR").as_deref(), Some(&b"0x112233"[..]));
    p.pop_define_stack();
    assert_eq!(p.get_define(b"MY_COLOR"), None);

    // 2. If the open_data tree is staged locally, parse every real WONLobby .cfg file cleanly.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let res_dir = root.join("build/open_data/tree/Data/WONLobby/Resources");
    if !res_dir.is_dir() {
        return;
    }
    let mut files = 0usize;
    let mut tokens = 0usize;
    for entry in std::fs::read_dir(&res_dir).expect("read WONLobby/Resources").flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("cfg") {
            continue;
        }
        let mut parser = EeWonCfgParser::new();
        let (ok, _) = parser.open_file(path.to_string_lossy().as_bytes());
        assert!(ok, "failed to open {}", path.display());
        let mut buf = Vec::new();
        let mut tok = Token::Narrow(&mut buf);
        while !parser.end_of_file() && !parser.is_stopped() {
            let (got, _) = parser.read_token(&mut tok, false, false);
            if !got {
                break;
            }
            tokens += 1;
        }
        assert!(
            parser.has_no_error(),
            "parse error in {}: {:?}",
            path.display(),
            String::from_utf8_lossy(parser.abort_reason())
        );
        files += 1;
    }
    assert!(files > 0 && tokens > 1000, "files={files} tokens={tokens}");
}
