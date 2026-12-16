use super::*;

#[test]
fn strncpy_copies_and_pads() {
    let mut d = [0xAAu8; 8];
    strncpy(&mut d[..5], b"abc");
    assert_eq!(&d, b"abc\0\0\xAA\xAA\xAA");
}

#[test]
fn strncpy_truncates_without_terminator() {
    let mut d = [0xAAu8; 4];
    strncpy(&mut d, b"abcdef");
    assert_eq!(&d, b"abcd");
    let mut empty = [1u8; 2];
    strncpy(&mut empty, b"");
    assert_eq!(empty, [0, 0]);
}

