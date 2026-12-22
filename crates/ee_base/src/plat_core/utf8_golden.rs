//! Replays the ASCII rows of `golden_crt_1252.txt`, what the UCRT's string functions answered under code page 1252:
//! the UTF-8 functions answer the same.

use super::*;
use crate::ustring::until_nul;
use std::cmp::Ordering;

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len() / 2).map(|i| u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).unwrap()).collect()
}

fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}

/// The first `n` bytes, or all there are.
fn head(text: &[u8], n: usize) -> &[u8] {
    &text[..n.min(text.len())]
}

fn first_chars(text: &[u8], n: usize) -> &[u8] {
    &text[..bytes_of_chars(text, n)]
}

/// Whether a comparison is the one a row's number (of any size) stands for.
fn same_sign(order: Ordering, number: &str) -> bool {
    order == number.parse::<i32>().unwrap().cmp(&0)
}

/// Runs a row; `None` for a function this module has no counterpart of, or one asked about a byte past ASCII.
fn row(f: &[&str]) -> Option<bool> {
    let bytes = |i: usize| Some(unhex(f[i])).filter(|bytes| bytes.is_ascii());
    let number = |i: usize| f[i].parse::<usize>().unwrap();
    let want = f[f.len() - 1];
    Some(match f[0] {
        "stricmp" | "mbsicmp" => same_sign(compare_folded(&bytes(1)?, &bytes(2)?), want),
        "strnicmp" | "mbsnbicmp" => {
            let (a, b, n) = (bytes(1)?, bytes(2)?, number(3));
            same_sign(compare_folded(head(&a, n), head(&b, n)), want)
        }
        "mbsncmp" => {
            let (a, b, n) = (bytes(1)?, bytes(2)?, number(3));
            same_sign(first_chars(&a, n).cmp(first_chars(&b, n)), want)
        }
        "mbsnbcnt" => bytes_of_chars(&bytes(1)?, number(2)) == number(3),
        "mbsninc" => bytes_of_chars(until_nul(&bytes(1)?), number(2)) == number(3),
        "mbslen" => char_len(until_nul(&bytes(1)?)) == number(2),
        "mbsinc" => next(&bytes(1)?, 0) == number(2),
        "mbsdec" => match (bytes(1)?, number(2)) {
            (_, 0) => want == "null",
            (text, at) => prev(&text[..at], at) == number(3),
        },
        "mbscase" => {
            let mut text = bytes(1)?;
            let end = until_nul(&text).len();
            text.truncate(end);
            map_in_place(&mut text, if f[2] == "lwr" { fold } else { upper });
            hex(&text) == want
        }
        "ismbc" if f[1] == "space" && number(2) < 0x80 => is_space(number(2) as u32).to_string() == want,
        _ => return None,
    })
}

#[test]
fn ascii_rows_of_the_win32_goldens() {
    let mut ran = 0;
    for line in include_str!("golden_crt_1252.txt").lines() {
        match row(&line.split(' ').collect::<Vec<_>>()) {
            Some(same) => assert!(same, "{line}"),
            None => continue,
        }
        ran += 1;
    }
    assert_eq!(ran, 763, "every ASCII row of the functions there are");
}
