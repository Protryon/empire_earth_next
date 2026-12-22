//! `UEncryption`: strings as 8-digit hex blocks. Each 32-bit value is rotated left and xor'ed with a key; a string
//! ends in a byte-sum checksum block.
//!
//! The UString behaviours the C++ relied on are reproduced where a caller can see them: a padding `+=` never grows the
//! string (a full buffer drops it), reading past the length yields 0, characters are signed, `UEDecryptUString`'s
//! output is capped by a 256-byte `UString`, and a value with a zero byte ends its block's text at that byte.
//! The checks that used uninitialised memory in C++ (a block with no hex digits) read as 0, and scanning past the end
//! of the input stops there, so garbage input just fails its checksum.

/// Every block is rotated left by `SHIFT` bits and xor'ed with `KEY`.
const SHIFT: u32 = 3;
const KEY: u32 = 0xb7b2_26bd;

/// `UString`'s default capacity, which caps the working strings of the decrypters.
const DEFAULT_CAPACITY: usize = 256;

fn byte_sum(v: u32) -> u32 {
    (v & 0xff) + ((v >> 8) & 0xff) + ((v >> 16) & 0xff) + (v >> 24)
}

fn encrypt_block(value: u32) -> String {
    format!("{:08X}", value.rotate_left(SHIFT) ^ KEY)
}

/// `sscanf(block, "%X", &value)`: whitespace, a sign, an optional 0x, hex digits up to the first other character.
/// A block with no digits reads as 0 (C++ left the value uninitialised).
pub fn scan_hex(block: &[u8]) -> u32 {
    let is_space = |c: u8| matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r');
    let mut i = 0;
    while i < block.len() && is_space(block[i]) {
        i += 1;
    }
    let mut negative = false;
    if i < block.len() && (block[i] == b'-' || block[i] == b'+') {
        negative = block[i] == b'-';
        i += 1;
    }
    if i + 2 < block.len() && block[i] == b'0' && (block[i + 1] | 0x20) == b'x' && block[i + 2].is_ascii_hexdigit() {
        i += 2;
    }
    let mut value = 0u32;
    while i < block.len() && block[i].is_ascii_hexdigit() {
        value = value.wrapping_mul(16).wrapping_add((block[i] as char).to_digit(16).expect("a hex digit"));
        i += 1;
    }
    if negative {
        value.wrapping_neg()
    } else {
        value
    }
}

fn substring(input: &[u8], start: usize, count: usize) -> &[u8] {
    if start >= input.len() {
        return &[];
    }
    &input[start..(start + count).min(input.len())]
}

fn decrypt_block(block: &[u8]) -> u32 {
    (scan_hex(block) ^ KEY).rotate_right(SHIFT)
}

fn char_at(s: &[u8], i: usize) -> i32 {
    s.get(i).map_or(0, |&b| i32::from(b as i8))
}

/// A 4-character block's big-endian value, with signed characters (as written, high-bit characters smear).
fn pack_chars(s: &[u8], i: usize) -> u32 {
    let shift_or = |high: i32, low: i32| high.wrapping_shl(8) | low;
    shift_or(shift_or(shift_or(char_at(s, i), char_at(s, i + 1)), char_at(s, i + 2)), char_at(s, i + 3)) as u32
}

fn sum_chars(s: &[u8]) -> u32 {
    s.iter().fold(0u32, |sum, &b| sum.wrapping_add(i32::from(b as i8) as u32))
}

/// `UString::operator+=`: truncates to the buffer's free space, never grows.
fn append_capped(target: &mut Vec<u8>, capacity: usize, text: &[u8]) {
    let free = capacity.saturating_sub(target.len() + 1);
    if free != 0 {
        let count = text.len().min(free);
        target.extend_from_slice(&text[..count]);
    }
}

/// The block text `sprintf("%c%c%c%c")` left: the bytes before the first zero.
fn block_text(value: u32) -> Vec<u8> {
    let bytes = value.to_be_bytes();
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(4);
    bytes[..end].to_vec()
}

/// Encrypts `input` (`capacity` is its `UString` capacity, which limits its padding).
pub fn encrypt_ustring(input: &[u8], capacity: usize) -> Vec<u8> {
    let mut text = input.to_vec();
    let mut out = encrypt_block(input.len() as u32);
    match input.len() & 3 {
        1 => text.extend_from_slice(b"   "), // through a wide string: never truncated
        2 => append_capped(&mut text, capacity, b"  "),
        3 => append_capped(&mut text, capacity, b" "),
        _ => {}
    }
    out.push_str(&encrypt_block(text.len() as u32));
    let mut i = 0;
    while i < text.len() {
        out.push_str(&encrypt_block(pack_chars(&text, i)));
        i += 4;
    }
    let sum = byte_sum(text.len() as u32).wrapping_add(byte_sum(input.len() as u32)).wrapping_add(sum_chars(&text));
    out.push_str(&encrypt_block(sum));
    out.into_bytes()
}

/// Decrypts a string written by [`encrypt_ustring`]; returns the text and whether the checksum matches.
pub fn decrypt_ustring(input: &[u8]) -> (Vec<u8>, bool) {
    let length = decrypt_block(substring(input, 0, 8));
    let padded = decrypt_block(substring(input, 8, 8));
    let mut text = Vec::new();
    let end = (u64::from(padded) * 2 + 16).min(input.len() as u64) as usize;
    let mut i = 16;
    while i < end {
        append_capped(&mut text, DEFAULT_CAPACITY, &block_text(decrypt_block(substring(input, i, 8))));
        i += 8;
    }
    let sum = byte_sum(padded).wrapping_add(byte_sum(length)).wrapping_add(sum_chars(&text));
    let checksum_at = (u64::from(padded) * 2 + 16).min(input.len() as u64) as usize;
    let checksum = decrypt_block(substring(input, checksum_at, 8));
    text.truncate(length as usize);
    (text, checksum == sum)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_round_trips() {
        for value in [0u32, 1, 0xffff_ffff, 0x1234_5678] {
            assert_eq!(decrypt_block(encrypt_block(value).as_bytes()), value);
        }
    }

    #[test]
    fn scan_hex_is_sscanf_percent_x() {
        assert_eq!(scan_hex(b"1A"), 0x1a);
        assert_eq!(scan_hex(b"  ff"), 0xff);
        assert_eq!(scan_hex(b"-1"), 0xffff_ffff);
        assert_eq!(scan_hex(b"+7"), 7);
        assert_eq!(scan_hex(b"0x10"), 0x10);
        assert_eq!(scan_hex(b"0xZZ"), 0);
        assert_eq!(scan_hex(b"12GH"), 0x12);
        assert_eq!(scan_hex(b""), 0);
        assert_eq!(scan_hex(b"zz"), 0);
    }

    #[test]
    fn string_round_trip_pads_to_four() {
        let (text, ok) = decrypt_ustring(&encrypt_ustring(b"abc", 256));
        assert_eq!(text, b"abc");
        assert!(ok);
    }

    #[test]
    fn string_round_trip_spans_multiple_blocks() {
        let encoded = encrypt_ustring(b"hello", 256);
        let (text, ok) = decrypt_ustring(&encoded);
        assert!(ok);
        assert_eq!(text, b"hello");
    }

    #[test]
    fn exact_fit_string_stays_unpadded_and_fails_its_checksum() {
        // "ab" in a 3-byte buffer has no room for padding: the single block (with zero bytes, dropped by decryption)
        // gives back the text, but the checksum is looked for at padded length * 2 + 16 = 20, inside the block
        let enc = encrypt_ustring(b"ab", 3);
        assert_eq!(enc.len(), 32);
        let (text, ok) = decrypt_ustring(&enc);
        assert_eq!(text, b"ab");
        assert!(!ok);
    }

    #[test]
    fn decrypted_text_stops_at_255_characters() {
        let long = vec![b'q'; 300];
        let (text, ok) = decrypt_ustring(&encrypt_ustring(&long, 301));
        assert_eq!(text.len(), 255);
        assert!(!ok, "the checksum saw the capped text");
    }

    #[test]
    fn garbage_input_fails_quietly() {
        for garbage in [&b""[..], b"FF", b"not hex at all", b"zzzzzzzzzzzzzzzzzzzzzzzz"] {
            let (_, ok) = decrypt_ustring(garbage);
            assert!(!ok || garbage.len() >= 16);
        }
        // a length block claiming more than the input does not read past it
        let mut lying = encrypt_block(0xffff_fff0);
        lying.push_str(&encrypt_block(0xffff_fff0));
        let (text, ok) = decrypt_ustring(lying.as_bytes());
        assert!(text.is_empty());
        assert!(!ok);
    }
}
