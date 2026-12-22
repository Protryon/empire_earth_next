//! The deterministic mutator: a case is a function of the target's seeds, the session's seed and the case's number,
//! so any case can be made again on its own.

use crate::Target;

/// Inputs longer than this are cut.
pub const MAX_INPUT: usize = 64 * 1024;

/// SplitMix64: small, fixed for good (a recorded session must replay the same inputs).
pub struct Random(u64);

impl Random {
    pub fn new(seed: u64, case: u64) -> Self {
        let mut r = Random(seed ^ case.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        r.word();
        r
    }

    pub fn word(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Below `n` (0 for 0).
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            return 0;
        }
        (self.word() % n as u64) as usize
    }
}

const EDGES: [u32; 20] = [
    0,
    1,
    2,
    3,
    7,
    16,
    0x7f,
    0x80,
    0xff,
    0x100,
    0x7fff,
    0x8000,
    0xffff,
    0x1_0000,
    0x00ff_ffff,
    0x1000_0000,
    0x7fff_ffff,
    0x8000_0000,
    0xffff_fffe,
    0xffff_ffff,
];
const NUMBERS: [&str; 15] = [
    "0",
    "-1",
    "1",
    "255",
    "65535",
    "65536",
    "50000000",
    "2147483647",
    "2147483648",
    "4294967295",
    "4294967296",
    "9007199254740993",
    "18446744073709551615",
    "1e39",
    "-0.0",
];

/// Case `case` of a session: one seed with 0 to 8 changes (every 64th case is a seed as it is).
pub fn case(target: &Target, seeds: &[Vec<u8>], seed: u64, case: u64) -> Vec<u8> {
    let mut r = Random::new(seed, case);
    let mut data = seeds[r.below(seeds.len())].clone();
    if !case.is_multiple_of(64) {
        for _ in 0..1 + r.below(8) {
            change(&mut r, &mut data, seeds, target.words);
        }
    }
    data.truncate(MAX_INPUT);
    data
}

fn range(r: &mut Random, len: usize) -> (usize, usize) {
    let from = r.below(len + 1);
    // mostly short runs, now and then a long one
    let limit = if r.below(4) == 0 { len - from } else { (len - from).min(16) };
    (from, from + r.below(limit + 1))
}

fn put(data: &mut [u8], at: usize, bytes: &[u8]) {
    for (to, from) in data[at..].iter_mut().zip(bytes) {
        *to = *from;
    }
}

fn change(r: &mut Random, data: &mut Vec<u8>, seeds: &[Vec<u8>], words: &[&str]) {
    let len = data.len();
    // a text format gets half its changes from its own tokens and numbers
    if !words.is_empty() && r.below(2) == 0 {
        return change_text(r, data, words);
    }
    match r.below(12) {
        0 if len > 0 => data[r.below(len)] ^= 1 << r.below(8),
        1 if len > 0 => data[r.below(len)] = r.word() as u8,
        2 | 3 if len > 0 => {
            // a whole length, count or tag field, at any alignment and in either byte order
            let value = EDGES[r.below(EDGES.len())];
            let at = r.below(len);
            match r.below(4) {
                0 => put(data, at, &[value as u8]),
                1 => put(data, at, &(value as u16).to_le_bytes()),
                2 => put(data, at, &value.to_le_bytes()),
                _ => put(data, at, &value.to_be_bytes()),
            }
        }
        4 if len >= 4 => {
            // a small step from the value that is there
            let at = r.below(len - 3);
            let step = r.below(33) as u32;
            let old = u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]);
            put(data, at, &old.wrapping_add(step).wrapping_sub(16).to_le_bytes());
        }
        5 => data.truncate(r.below(len + 1)),
        6 => {
            let (from, to) = range(r, len);
            data.drain(from..to);
        }
        7 => {
            let (from, to) = range(r, len);
            let run = data[from..to].to_vec();
            let at = r.below(len + 1);
            for _ in 0..1 + r.below(8) {
                if data.len() < MAX_INPUT {
                    data.splice(at..at, run.iter().copied());
                }
            }
        }
        8 => {
            let count = 1 + r.below(16);
            let fill = if r.below(2) == 0 { None } else { Some(r.word() as u8) };
            let run: Vec<u8> = (0..count).map(|_| fill.unwrap_or_else(|| r.word() as u8)).collect();
            let at = r.below(len + 1);
            data.splice(at..at, run);
        }
        9 => {
            // the start of this input, the end of another seed
            let other = &seeds[r.below(seeds.len())];
            data.truncate(r.below(len + 1));
            data.extend_from_slice(&other[r.below(other.len() + 1)..]);
        }
        10 if len > 0 => {
            let other = &seeds[r.below(seeds.len())];
            let (from, to) = range(r, other.len());
            let at = r.below(len);
            put(data, at, &other[from..to]);
        }
        _ if len > 1 => {
            let (a, b) = (r.below(len), r.below(len));
            data.swap(a, b);
        }
        _ => data.push(r.word() as u8),
    }
}

fn change_text(r: &mut Random, data: &mut Vec<u8>, words: &[&str]) {
    if r.below(32) == 0 {
        // nesting: one token many times over
        let at = r.below(data.len() + 1);
        let run = words[r.below(words.len())].repeat(1 << r.below(14));
        data.splice(at..at, run.bytes().take(MAX_INPUT));
        return;
    }
    if r.below(2) == 0 {
        let at = r.below(data.len() + 1);
        data.splice(at..at, words[r.below(words.len())].bytes());
        return;
    }
    // the digits at or after a random place replaced by an edge number
    let from = r.below(data.len() + 1);
    let Some(start) = data[from..].iter().position(u8::is_ascii_digit).map(|p| p + from) else { return };
    let end = data[start..].iter().position(|b| !b.is_ascii_digit()).map_or(data.len(), |p| p + start);
    data.splice(start..end, NUMBERS[r.below(NUMBERS.len())].bytes());
}
