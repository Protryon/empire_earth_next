//! The golden replay of `FSBasicFile`/`FSFileSpec` (LLE lane round 5): `tests/fs/fs_spec_golden.cpp` (deleted) ran
//! random sequences on four specs through the unmodified classes (`tests/fs/fs_spec_orig.h`) in a real directory,
//! emptied before each sequence, and printed every call with its result and the specs' states. This replay makes the
//! same calls on Rust records in a directory of its own (its path the same length, so the paths near `PLAT_MAX_PATH`
//! fail alike) and regenerates every line. `golden_spec.txt` holds the first 60 sequences; a whole file is replayed
//! with `EE_FS_SPEC_GOLDEN=<file> cargo test -p ee_fs golden_spec_replays_long_run`.
//!
//! Windows only: the native error numbers and the search order are the system's.

use std::fmt::Write as _;
use std::sync::Mutex;

use crate::fs::error::{status_code, Result};
use crate::fs::spec::*;
use crate::lle_enums::FileAccess;
use crate::ustring::ByteText;

const PATTERNS: [&str; 11] = ["*.*", "*", "*.txt", "a", "b.*", "s*", "?", "*.dat", "none*", "SUB*", "*."];
const MODES: [&std::ffi::CStr; 6] = [c"r", c"rb", c"w", c"wb", c"a+", c"r+b"];

/// The replays share the native error and the working tree's state: one at a time.
static LOCK: Mutex<()> = Mutex::new(());

struct Replay {
    root_dir: String, // the root's directory part ("\...\")
    root: String,     // volume + directory
    volume: ByteText,
    directory: ByteText,
    slots: Vec<Option<TempSpec>>,
}

fn writable(p: &std::path::Path) {
    if let Ok(m) = std::fs::symlink_metadata(p) {
        let mut perm = m.permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        perm.set_readonly(false);
        let _ = std::fs::set_permissions(p, perm);
    }
}

fn unhex(s: &str) -> Vec<u8> {
    if s == "-" {
        return Vec::new();
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn mk(text: &[u8]) -> ByteText {
    ByteText::from_bytes(text)
}

/// A golden line without the names' buffer sizes (`256/256/256`): the original's strings had fixed buffers, the
/// names here have none.
fn without_capacities(line: &str) -> String {
    let sizes = |w: &str| w.split('/').count() == 3 && w.bytes().all(|b| b == b'/' || b.is_ascii_digit());
    line.split(' ').filter(|w| !sizes(w)).collect::<Vec<_>>().join(" ")
}

impl Replay {
    fn new(root_length: usize, tag: &str) -> Replay {
        let base = std::env::temp_dir().display().to_string();
        let base = if base.ends_with('\\') { base } else { base + "\\" };
        let base_dir = &base[2..];
        let name = format!("eefsg{tag}{}", std::process::id());
        assert!(base_dir.len() + name.len() < root_length, "the temporary directory {base} is too long");
        let pad = root_length - base_dir.len() - name.len() - 1;
        let root = format!("{base}{name}{}\\", "x".repeat(pad));
        let root_dir = root[2..].to_string();
        assert_eq!(root_dir.len(), root_length);
        Replay {
            volume: mk(&root.as_bytes()[..2]),
            directory: mk(root_dir.as_bytes()),
            root_dir,
            root,
            slots: Vec::new(),
        }
    }

    fn hex(&self, text: &[u8]) -> String {
        let mut t = text.to_vec();
        let r = self.root_dir.as_bytes();
        while let Some(p) = t.windows(r.len()).position(|w| w == r) {
            t.splice(p..p + r.len(), [1u8]);
        }
        // the root's parent (GetParentDirectory of the root): byte 02
        let parent = &r[..r[..r.len() - 1].iter().rposition(|&c| c == b'\\').unwrap() + 1];
        while let Some(p) = t.windows(parent.len()).position(|w| w == parent) {
            t.splice(p..p + parent.len(), [2u8]);
        }
        if t.is_empty() {
            return "-".into();
        }
        t.iter().fold(String::new(), |mut o, b| {
            let _ = write!(o, "{b:02x}");
            o
        })
    }

    fn decode(&self, s: &str) -> Vec<u8> {
        let mut out = Vec::new();
        for b in unhex(s) {
            if b == 1 {
                out.extend_from_slice(self.root_dir.as_bytes());
            } else {
                out.push(b);
            }
        }
        out
    }

    fn state(&self, k: usize) -> String {
        let s = &self.slots[k].as_ref().unwrap().0;
        format!(
            "= {} {} {} {} {} {} {} {}",
            self.hex(s.volume.bytes()),
            self.hex(s.directory.bytes()),
            self.hex(s.file.bytes()),
            s.file_access,
            s.version,
            s.is_open as i32,
            s.has_handle() as i32,
            s.has_stream() as i32
        )
    }

    /// Empties the root, as the C++ driver did before each sequence. The root's own attributes carry over: a
    /// sequence can lock the root itself (`lock` on a spec with no file name sets the directory read-only, golden
    /// line 281), and a later sequence's `rmdir` of the root fails (line 518, native error 5) as the C++'s did.
    fn wipe(&self) {
        fn clear(dir: &std::path::Path) {
            if let Ok(entries) = std::fs::read_dir(dir) {
                for e in entries.flatten() {
                    let p = e.path();
                    writable(&p);
                    if p.is_dir() {
                        clear(&p);
                        let _ = std::fs::remove_dir(&p);
                    } else {
                        let _ = std::fs::remove_file(&p);
                    }
                }
            }
        }
        let root = std::path::Path::new(&self.root);
        let _ = std::fs::create_dir_all(root);
        clear(root);
    }

    /// The root as the C++ run began with it: writable. A root left behind by an earlier test process given the same
    /// process id (the root's name) is read-only from that run's lock, and the first `rmdir` of the root (golden line
    /// 31) then failed with native error 5: the gate's intermittent failure.
    fn start(&self) {
        writable(std::path::Path::new(&self.root));
    }

    /// Removes the root (writable, emptied), so that no later process finds it.
    fn remove_root(&self) {
        self.start();
        self.wipe();
        let _ = std::fs::remove_dir(&self.root);
    }

    fn drop_slot(&mut self, k: usize) {
        if let Some(mut s) = self.slots[k].take() {
            s.0.finish();
        }
    }

    fn fresh(&self) -> TempSpec {
        let mut s = TempSpec::new();
        s.0.basic_init();
        s.0.init(&self.volume, &self.directory);
        s
    }

    fn spec_mut(&mut self, k: usize) -> &mut FileSpec {
        &mut self.slots[k].as_mut().unwrap().0
    }

    fn spec_pair_mut(&mut self, k: usize, j: usize) -> (&mut FileSpec, &mut FileSpec) {
        assert_ne!(k, j);
        if k < j {
            let (lo, hi) = self.slots.split_at_mut(j);
            (&mut lo[k].as_mut().unwrap().0, &mut hi[0].as_mut().unwrap().0)
        } else {
            let (lo, hi) = self.slots.split_at_mut(k);
            (&mut hi[0].as_mut().unwrap().0, &mut lo[j].as_mut().unwrap().0)
        }
    }

    /// Replays one line (after `seq`); returns the regenerated line without its `ne` part.
    fn line(&mut self, w: &[&str]) -> String {
        let op = w[0];
        let k: usize = w[1].parse().unwrap();
        let n = |i: usize| -> i64 { w[i].parse().unwrap() };
        let ok = |r: Result<()>| status_code(&r).to_string();
        match op {
            "newd" | "newp" | "newc" => {
                let fresh = match op {
                    "newd" => self.fresh(),
                    "newp" => {
                        let mut s = TempSpec::new();
                        let p = mk(&self.decode(w[2]));
                        s.0.basic_init();
                        s.0.init_path(&p, &self.volume, &self.directory);
                        s
                    }
                    _ => TempSpec::clone_from(&self.slots[n(2) as usize].as_ref().unwrap().0),
                };
                self.drop_slot(k);
                self.slots[k] = Some(fresh);
                match op {
                    "newd" => format!("newd {k} {}", self.state(k)),
                    _ => format!("{op} {k} {} {}", w[2], self.state(k)),
                }
            }
            "asg" => {
                let j = n(2) as usize;
                if j != k {
                    let (dst, src) = self.spec_pair_mut(k, j);
                    dst.assign(src);
                }
                format!("asg {k} {j} {}", self.state(k))
            }
            "setf" | "setd" | "setv" => {
                let decoded = self.decode(w[2]);
                let x = self.spec_mut(k);
                let target = match op {
                    "setf" => &mut x.file,
                    "setd" => &mut x.directory,
                    _ => &mut x.volume,
                };
                target.assign_bytes(&decoded);
                format!("{op} {k} {} {}", w[2], self.state(k))
            }
            "create" | "mkdir" | "del" | "rmdir" | "lock" | "unlock" | "close" => {
                let x = self.spec_mut(k);
                let r = match op {
                    "create" => x.create(),
                    "mkdir" => x.create_directory(),
                    "del" => x.basic_delete(),
                    "rmdir" => x.delete_directory(),
                    "lock" => x.lock(),
                    "unlock" => x.unlock(),
                    _ => x.close(),
                };
                format!("{op} {k} = {} {}", ok(r), self.state(k))
            }
            "isdir" => format!("isdir {k} = {} {}", self.spec_mut(k).is_directory() as i32, self.state(k)),
            "copy" => {
                let d = std::ffi::CString::new(self.decode(w[2])).unwrap();
                let r = self.spec_mut(k).copy_to(&d, n(3) != 0, n(4) != 0);
                format!("copy {k} {} {} {} = {} {}", w[2], w[3], w[4], ok(r), self.state(k))
            }
            "open" => {
                let x = self.spec_mut(k);
                if x.has_handle() {
                    x.close_search();
                }
                let r = x.open_with(n(2) as u32);
                format!("open {k} {} = {} {}", w[2], ok(r), self.state(k))
            }
            "fopen" => {
                let r = self.spec_mut(k).fopen(MODES[n(2) as usize]);
                format!("fopen {k} {} = {} {}", w[2], ok(r), self.state(k))
            }
            "read" => {
                let len = n(2) as usize;
                let mut data = vec![0xccu8; len + 1];
                let x = self.spec_mut(k);
                let r = x.read_bytes(&mut data[..len]);
                let got = r.unwrap_or(0) as u32;
                let r = r.map(drop);
                let read = if x.is_open && x.has_handle() && x.file_access & 1 != 0 { got } else { 0xdead };
                let shown = if read as usize <= len { self.hex(&data[..(read as usize).min(64)]) } else { "?".into() };
                format!("read {k} {len} = {} {read} {shown} {}", ok(r), self.state(k))
            }
            "write" => {
                let len = n(2) as usize;
                let seed = n(3) as u32;
                let data: Vec<u8> = (0..=len)
                    .map(|i| (seed.wrapping_add((i as u32).wrapping_mul(2_654_435_761)) >> 13) as u8)
                    .collect();
                let x = self.spec_mut(k);
                let r = x.write_bytes(&data[..len]);
                let count = r.unwrap_or(0) as u32;
                let r = r.map(drop);
                let written = if x.is_open && x.has_handle() && x.file_access & 6 != 0 { count } else { 0xdead };
                format!("write {k} {len} {seed} = {} {written} {}", ok(r), self.state(k))
            }
            "rds" => {
                let t = n(2) as usize;
                let size = [4, 4, 2, 2, 1, 1, 4, 8, 1][t];
                let mut v = [0xccu8; 8];
                let r = self.spec_mut(k).read_value_bytes(&mut v[..size]);
                format!("rds {k} {t} = {} {} {}", ok(r), self.hex(&v), self.state(k))
            }
            "wrs" => {
                let t = n(2) as usize;
                let size = [4, 4, 2, 2, 1, 1, 4, 8, 1][t];
                let v = unhex(w[3]);
                let r = self.spec_mut(k).write_value_bytes(&v[..size]);
                format!("wrs {k} {t} {} = {} {}", w[3], ok(r), self.state(k))
            }
            "len" => {
                let r = self.spec_mut(k).length();
                let l = *r.as_ref().unwrap_or(&0xdead);
                let r = r.map(drop);
                format!("len {k} = {} {l} {}", ok(r), self.state(k))
            }
            "pos" => {
                let r = self.spec_mut(k).position();
                let p = *r.as_ref().unwrap_or(&0xdead);
                let r = r.map(drop);
                format!("pos {k} = {} {p} {}", ok(r), self.state(k))
            }
            "setlen" => {
                let r = self.spec_mut(k).set_length(n(2) as u32);
                format!("setlen {k} {} = {} {}", w[2], ok(r), self.state(k))
            }
            "setpos" => {
                let r = self.spec_mut(k).set_position(n(2) as i32, n(3) as u32, n(4) != 0);
                format!("setpos {k} {} {} {} = {} {}", w[2], w[3], w[4], ok(r), self.state(k))
            }
            "first" => {
                let (pi, j) = (n(2) as usize, n(3) as usize);
                let pattern = std::ffi::CString::new(if pi == 0 { "*.*" } else { PATTERNS[pi - 1] }).unwrap();
                let (volume, directory) = (&self.volume, &self.directory);
                let r = {
                    let (x, out) = if k < j {
                        let (lo, hi) = self.slots.split_at_mut(j);
                        (&mut lo[k].as_mut().unwrap().0, &mut hi[0].as_mut().unwrap().0)
                    } else {
                        let (lo, hi) = self.slots.split_at_mut(k);
                        (&mut hi[0].as_mut().unwrap().0, &mut lo[j].as_mut().unwrap().0)
                    };
                    if x.has_handle() {
                        x.close_search();
                    }
                    x.first_file(&pattern, out, volume, directory)
                };
                format!("first {k} {pi} {j} = {} {} {}", ok(r), self.state(k), self.state(j))
            }
            "next" => {
                let j = n(2) as usize;
                let (x, out) = self.spec_pair_mut(k, j);
                let r = x.next_file(out);
                format!("next {k} {j} = {} {} {}", ok(r), self.state(k), self.state(j))
            }
            "parent" => {
                let j = n(2) as usize;
                if k == j {
                    let mut out = self.fresh();
                    self.spec_mut(k).parent(&mut out.0);
                    self.spec_mut(j).assign(&out.0);
                } else {
                    let (x, out) = self.spec_pair_mut(k, j);
                    x.parent(out);
                }
                let line = format!("parent {k} {j} {} {}", self.state(k), self.state(j));
                if !self.slots[j].as_ref().unwrap().0.directory.bytes().starts_with(self.root_dir.as_bytes()) {
                    let fresh = self.fresh();
                    self.drop_slot(j);
                    self.slots[j] = Some(fresh);
                }
                line
            }
            "lenc" => {
                // GetLengthFromClosedFile (C++: the virtuals Open, GetLength, Close)
                let x = self.spec_mut(k);
                let l = if x.open(FileAccess::Read).is_err() {
                    0
                } else {
                    let length = x.length().unwrap_or(0);
                    let _ = x.close();
                    length
                };
                let r = Ok(());
                format!("lenc {k} = {} {l} {}", ok(r), self.state(k))
            }
            "less" => {
                // operator< on one spec (C++: the virtuals Open and Close)
                let x = self.spec_mut(k);
                let mut opened_this = false;
                let mut opened_other = false;
                if !x.has_handle() && x.open(FileAccess::Read).is_ok() {
                    opened_this = true;
                }
                if !x.has_handle() && x.open(FileAccess::Read).is_ok() {
                    opened_other = true;
                }
                let result = !x.has_handle(); // both handles set: the same time, not less
                if opened_this {
                    let _ = x.close();
                }
                if opened_other {
                    let _ = x.close();
                }
                format!("less {k} = {} {}", result as i32, self.state(k))
            }
            "csh" => {
                self.spec_mut(k).close_search();
                format!("csh {k} {}", self.state(k))
            }
            _ => panic!("unknown line {op}"),
        }
    }
}

/// Replays `golden`; returns the first mismatch.
fn replay(golden: &str, tag: &str) -> Result<usize, String> {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut lines = golden.lines();
    let first = lines.next().unwrap();
    let root_length: usize = first.strip_prefix("root ").expect("a root line").parse().unwrap();
    let mut r = Replay::new(root_length, tag);
    r.start();
    let mut sequences = 0;
    for (number, line) in lines.enumerate() {
        if let Some(n) = line.strip_prefix("seq ") {
            for k in 0..r.slots.len() {
                r.drop_slot(k);
            }
            r.slots = (0..4).map(|_| None).collect();
            r.wipe();
            sequences += 1;
            let _ = n;
            continue;
        }
        let line = without_capacities(line);
        let w: Vec<&str> = line.split(' ').collect();
        let mine = r.line(&w);
        let ne = LAST_NATIVE.with(|l| l.get());
        let mine = format!("{mine} ne {ne}");
        if mine != line {
            for k in 0..r.slots.len() {
                r.drop_slot(k);
            }
            r.remove_root();
            return Err(format!("line {}:\n  golden {line}\n  replay {mine}", number + 2));
        }
    }
    for k in 0..r.slots.len() {
        r.drop_slot(k);
    }
    r.remove_root();
    Ok(sequences)
}

#[test]
fn golden_spec_replays() {
    let n = replay(include_str!("golden_spec.txt"), "a").unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(n, 60);
}

/// The gate's flake (golden line 31, `rmdir 3 = 0` replayed `= 1 ... ne 5`): every run left its root behind,
/// read-only from line 281's lock, and a later test process given the same id found it so. A root left read-only
/// before the replay starts must not change it.
#[test]
fn a_root_left_read_only_by_an_earlier_process_replays() {
    let golden = include_str!("golden_spec.txt");
    let first = golden.lines().next().unwrap();
    let root = Replay::new(first.strip_prefix("root ").unwrap().parse().unwrap(), "c").root;
    std::fs::create_dir_all(&root).unwrap();
    let mut perm = std::fs::metadata(&root).unwrap().permissions();
    perm.set_readonly(true);
    std::fs::set_permissions(&root, perm).unwrap();
    let n = replay(golden, "c").unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(n, 60);
    assert!(!std::path::Path::new(&root).exists(), "the root {root} is left behind");
}

#[test]
fn golden_spec_replays_long_run() {
    let Ok(path) = std::env::var("EE_FS_SPEC_GOLDEN") else {
        return;
    };
    let golden = std::fs::read_to_string(path).unwrap();
    let n = replay(&golden, "b").unwrap_or_else(|e| panic!("{e}"));
    eprintln!("{n} sequences replayed");
}
