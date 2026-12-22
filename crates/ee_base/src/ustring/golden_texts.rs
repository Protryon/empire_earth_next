//! Replays what the traces of the original string classes say about the text functions here. `golden_store.txt`
//! (`UString`) and `golden_wide.txt` (`UWideString`) hold random calls on four strings, each line with its result
//! and the string's state after it (its lengths, its buffer's size and bytes). The classes and their fixed buffers
//! are gone, so a string here is the text its last printed state holds, and the lines that work on text alone are
//! run again: loads, saves, assignments, appends, comparisons, searches and splits. The other lines (copies and cuts
//! between buffers, buffer sizes) only set the state.
//!
//! `EE_USTRING_STORE_GOLDEN=<file>` and `EE_UWSTRING_GOLDEN=<file>` replay longer runs.

use super::*;
use crate::fs::{Error, FsFile, FsWrite, Result, TextDecoding};
use crate::plat_core::utf8;

fn unhex(s: &str) -> Vec<u8> {
    if s == "-" {
        return Vec::new();
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

/// The drivers' scripted file. Loading: mode 0 fails the length's read, 2 the text's; saving: 1 fails the length's
/// write, 2 the text's, 3 writes a byte too few.
struct Script<'a> {
    mode: &'a str,
    length: u32,
    data: Vec<u8>,
    decoding: TextDecoding,
}

impl FsFile for Script<'_> {
    fn text_decoding(&self) -> TextDecoding {
        self.decoding
    }
    fn read_value(&mut self, out: &mut [u8]) -> Result<()> {
        if self.mode == "0" {
            return Err(Error::EndOfFile);
        }
        out.copy_from_slice(&self.length.to_le_bytes());
        Ok(())
    }
    fn read_bytes(&mut self, out: &mut [u8]) -> Result<usize> {
        if self.mode == "2" {
            return Err(Error::EndOfFile);
        }
        let read = out.len().min(self.data.len());
        out[..read].copy_from_slice(&self.data[..read]);
        Ok(read)
    }
}

impl FsWrite for Script<'_> {
    fn write_value(&mut self, data: &[u8]) -> Result<()> {
        if self.mode == "1" {
            return Err(Error::EndOfFile);
        }
        self.data.extend_from_slice(data);
        Ok(())
    }
    fn write_bytes(&mut self, data: &[u8]) -> Result<usize> {
        if self.mode == "2" {
            return Err(Error::EndOfFile);
        }
        let written = data.len() - usize::from(self.mode == "3");
        self.data.extend_from_slice(&data[..written]);
        Ok(written)
    }
}

/// The drivers' numbers for a file's results.
fn code(result: Result<()>) -> &'static str {
    match result {
        Ok(()) => "0",
        Err(Error::EndOfFile) => "5",
        Err(Error::Failed) => "9",
        Err(e) => panic!("{e:?}"),
    }
}

/// A string as its last state printed it.
#[derive(Clone, Default)]
struct Slot {
    text: Vec<u8>,
    /// The buffer's size (0: no buffer).
    capacity: usize,
    /// The lengths printed are the text's. A cut of a wide string kept the lengths it had before the cut.
    measured: bool,
}

struct Replay {
    wide: bool,
    decoding: TextDecoding,
    slots: [Slot; 4],
    /// The lines run again, by their call.
    ran: std::collections::BTreeMap<String, usize>,
}

impl Replay {
    fn new(wide: bool) -> Self {
        Self { wide, decoding: TextDecoding::Auto, slots: Default::default(), ran: Default::default() }
    }

    /// The fields of one state: the length (of a wide string the bytes, then the characters), the size, the bytes.
    fn state(&self, fields: &[&str]) -> Slot {
        let number = |i: usize| fields[i].parse::<usize>().unwrap();
        let sizes = if self.wide { 3 } else { 2 };
        let buffer = unhex(fields[sizes]);
        let text = until_nul(&buffer).to_vec();
        let measured = number(0) == text.len() && (!self.wide || number(1) == utf8::char_len(&text));
        Slot { text, capacity: number(sizes - 1), measured }
    }

    fn slot(&self, index: &str) -> &Slot {
        &self.slots[index.parse::<usize>().unwrap()]
    }

    /// Runs one line; what differs, if anything does.
    fn line(&mut self, line: &str) -> std::result::Result<(), String> {
        let f: Vec<&str> = line.split(' ').collect();
        let n = |i: usize| f[i].parse::<u32>().unwrap();
        let results = f.iter().position(|&x| x == "=").map_or(&[][..], |at| &f[at + 1..]);
        let fields = if self.wide { 4 } else { 3 };
        // (a token list and an export print no state of the string)
        let after = match f[0] {
            "new" | "asg" | "add" | "cpy" | "insw" | "asgs" | "adds" | "cpys" | "ins" | "plus" | "pluss" | "sub"
            | "isub" | "copy" | "copys" | "compact" | "imp" | "clr" | "real" | "load" | "fmt" => {
                Some(self.state(&results[results.len() - fields..]))
            }
            _ => None,
        };
        let run = match f[0] {
            "seq" => {
                self.slots = Default::default();
                None
            }
            "leg" => {
                self.decoding = if f[1] == "1" { TextDecoding::Windows1252 } else { TextDecoding::Auto };
                None
            }
            "asgs" => {
                let mut text = ByteText::from_bytes(b"before");
                text.assign_bytes(&unhex(f[2]));
                Some(text.bytes() == after.as_ref().unwrap().text)
            }
            "add" | "adds" => {
                let before = self.slot(f[1]);
                let after = after.as_ref().unwrap();
                let mut text = ByteText::from_bytes(&before.text);
                let more = if f[0] == "add" { self.slot(f[2]).text.clone() } else { unhex(f[2]) };
                text.append_bytes(&more);
                // a narrow string took only what fitted its buffer
                let fits = self.wide || text.len() < before.capacity;
                (before.measured && fits).then(|| text.bytes() == after.text && after.measured)
            }
            "load" => {
                let mut file = Script { mode: f[2], length: n(3), data: unhex(f[4]), decoding: self.decoding };
                let mut text = b"before".to_vec();
                let result =
                    if self.wide { load_wide_text(&mut file, &mut text) } else { load_text(&mut file, &mut text) };
                Some(code(result) == results[0] && text == after.as_ref().unwrap().text)
            }
            "save" => {
                let slot = self.slot(f[1]);
                let mut file = Script { mode: f[2], length: 0, data: Vec::new(), decoding: self.decoding };
                (slot.measured || slot.capacity == 0).then(|| {
                    let result = save_wide_text(&mut file, &slot.text);
                    code(result) == results[0] && file.data == unhex(results[1])
                })
            }
            "find" | "back" | "finds" | "backs" | "cmp" | "cmps" if !self.wide => {
                let text = &self.slot(f[1]).text;
                let other = if f[0].ends_with('s') { unhex(f[2]) } else { self.slot(f[2]).text.clone() };
                Some(if f[0].starts_with("cmp") {
                    let c = compare(until_nul(text), until_nul(&other));
                    let prefix = compare_count(until_nul(text), until_nul(&other), n(3) as usize) == 0;
                    let bits = [c == 0, c != 0, c < 0, c <= 0, c > 0, c >= 0, c == 0, prefix];
                    bits.iter().map(|&bit| if bit { '1' } else { '0' }).collect::<String>() == results[0]
                } else if f[0].starts_with("back") {
                    find_backwards(text, &other, n(3)) == results[0].parse::<u32>().unwrap()
                } else {
                    find(text, &other, n(3)) == results[0].parse::<u32>().unwrap()
                })
            }
            "tok" | "nest" if !self.wide => {
                let (text, separators) = (&self.slot(f[1]).text, &self.slot(f[2]).text);
                let tokens = if f[0] == "nest" {
                    let mut pair = unhex(f[3]);
                    pair.resize(2, 0);
                    nested_tokenize(text, separators, pair[0], pair[1])
                } else {
                    tokenize(text, separators)
                };
                let want: Vec<Vec<u8>> =
                    results.split(|&x| x == "=").filter(|s| !s.is_empty()).map(|s| self.state(s).text).collect();
                let got: Vec<Vec<u8>> =
                    tokens.iter().map(|&(first, last)| text[first as usize..=last as usize].to_vec()).collect();
                Some(got == want)
            }
            _ => None,
        };
        if let Some(state) = after {
            self.slots[f[1].parse::<usize>().unwrap()] = state;
        }
        match run {
            Some(false) => Err(line.to_owned()),
            Some(true) => {
                *self.ran.entry(f[0].to_owned()).or_default() += 1;
                Ok(())
            }
            None => Ok(()),
        }
    }
}

/// Runs a whole trace -> how many lines of each call were run again.
fn replay(golden: &str, wide: bool) -> std::collections::BTreeMap<String, usize> {
    let mut replay = Replay::new(wide);
    let differs: Vec<String> = golden
        .lines()
        .enumerate()
        .filter_map(|(i, line)| replay.line(line).err().map(|e| format!("line {}: {e}", i + 1)))
        .collect();
    assert!(differs.is_empty(), "{} lines differ; the first: {}", differs.len(), differs[0]);
    replay.ran
}

#[test]
fn golden_store_trace_replays() {
    let ran = replay(include_str!("golden_store.txt"), false);
    println!("{ran:?}");
    for call in ["load", "save", "asgs", "add", "adds", "find", "finds", "back", "backs", "cmp", "cmps", "tok", "nest"]
    {
        assert!(ran.get(call).is_some_and(|&n| n >= 20), "{call}: {ran:?}");
    }
}

#[test]
fn golden_wide_trace_replays() {
    let ran = replay(include_str!("golden_wide.txt"), true);
    println!("{ran:?}");
    for call in ["load", "save", "asgs", "add", "adds"] {
        assert!(ran.get(call).is_some_and(|&n| n >= 20), "{call}: {ran:?}");
    }
}

#[test]
fn golden_traces_replay_long_runs() {
    for (variable, wide) in [("EE_USTRING_STORE_GOLDEN", false), ("EE_UWSTRING_GOLDEN", true)] {
        let Ok(path) = std::env::var(variable) else { continue };
        println!("{variable}: {:?}", replay(&std::fs::read_to_string(path).unwrap(), wide));
    }
}
