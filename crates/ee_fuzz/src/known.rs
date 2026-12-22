//! The findings still open (docs/progress/fuzzing.md has each one's place, cause and consequence). The runner steps
//! past these so that it can report new ones. With the fix of a finding, delete its entry here and turn its test in
//! `tests/findings.rs` into an ordinary one.

use crate::runner::BASE_ALLOCATION;
use ee_base::codec::compression;
use ee_sim::netmsg::ffi::{self, Incoming};

/// How a finding shows.
pub enum Shows {
    /// A panic whose place and message contain both texts of one of these pairs.
    Panic(&'static [(&'static str, &'static str)]),
    /// It ends the process or takes memory in proportion to a declared size: inputs this accepts are not run.
    Skip(fn(&[u8]) -> bool),
}

pub struct Known {
    pub id: &'static str,
    /// The targets that reach it.
    pub targets: &'static [&'static str],
    pub shows: Shows,
    /// Small inputs that show it.
    pub inputs: fn() -> Vec<Vec<u8>>,
}

pub const KNOWN: &[Known] = &[
    // before undefined-message-type, whose walk is the factory's
    Known {
        id: "nested-ticks",
        targets: &["packet_factory"],
        shows: Shows::Skip(nested_ticks),
        inputs: || vec![(0..1500).fold(tick_of(b"", 0), |inner, _| tick_of(&inner, 1))],
    },
    Known {
        id: "undefined-message-type",
        targets: &["packet_factory"],
        shows: Shows::Skip(undefined_type),
        // an engine type, a game type, and a tick whose nested input is one
        inputs: || vec![b"\0\x2c".to_vec(), b"\0\xc2".to_vec(), tick_of(b"\0\xc2\0\0", 1)],
    },
    Known {
        id: "transfer-stream-closed",
        targets: &["client_receive"],
        shows: Shows::Panic(&[("verify", " 3:1038")]),
        inputs: || vec![closed_transfer()],
    },
    Known {
        id: "recording-size",
        targets: &["recording"],
        shows: Shows::Skip(recording_size),
        inputs: || vec![b"\0\0\0\0\0\0\0\0\xff\xff\xff\xff".to_vec()],
    },
    Known {
        id: "recording-truncated",
        targets: &["recording"],
        shows: Shows::Panic(&[("verify", " 1:142"), ("verify", " 1:180"), ("verify", " 1:185")]),
        inputs: || vec![Vec::new(), vec![0; 8], b"\0\0\0\0\0\0\0\0\x01\0\0\0".to_vec()],
    },
    Known {
        id: "chunk-declared-size",
        targets: &["chunk"],
        shows: Shows::Skip(chunk_size),
        inputs: || vec![[&[0; 12][..], b"\x0d\0\0\0PK01\xff\xff\xff\xff\0\x06\0\0\0"].concat()],
    },
    Known { id: "archive-declared-size", targets: &["archive"], shows: Shows::Skip(archive_size), inputs: archives },
    Known {
        id: "archive-offset-overflow",
        targets: &["archive"],
        shows: Shows::Panic(&[("fs/archive.rs", "with overflow")]),
        inputs: || vec![long_member()],
    },
    Known {
        id: "civ-name-length",
        targets: &["civ_file"],
        shows: Shows::Skip(civ_name),
        inputs: || vec![b"\xff\xff\xff\xff".to_vec()],
    },
    Known {
        id: "png-dimensions",
        targets: &["png"],
        shows: Shows::Skip(png_dimensions),
        // 16384 x 16384, 8-bit RGBA, no pixels
        inputs: || {
            vec![b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x40\0\0\0\x40\0\x08\x06\0\0\0\0\0\0\0\0\0\0\x10IDAT".to_vec()]
        },
    },
    Known {
        id: "gltf-declared-counts",
        targets: &["gltf", "glb"],
        shows: Shows::Skip(gltf_counts),
        inputs: || {
            let one = |from: &str, to: &str| model_with(&[(from, to)]);
            vec![
                one(r#""vertexStarts":[0]"#, r#""vertexStarts":[50000000]"#),
                one(r#""lod0Ranges":[[0,"#, r#""lod0Ranges":[[100000000,"#),
                one(r#"{"bufferView":4,"componentType":5123,"count":3"#, r#"{"componentType":5123,"count":120000000"#),
                one(r#""buffers":[{"byteLength":"#, r#""buffers":[{"byteLength":900000"#),
            ]
        },
    },
    Known {
        id: "gltf-node-depth",
        targets: &["gltf", "glb"],
        shows: Shows::Skip(node_depth),
        inputs: || vec![node_chain(20_000)],
    },
    Known {
        id: "gltf-index-overflow",
        targets: &["gltf", "glb"],
        shows: Shows::Panic(&[("ee_models/src/document.rs", "with overflow")]),
        inputs: || {
            let view = r#"{"buffer":0,"byteOffset":132,"#;
            vec![model_with(&[(view, r#"{"buffer":0,"byteOffset":18446744073709551615,"#)])]
        },
    },
    Known {
        id: "table-row-number",
        targets: &["db_tables"],
        shows: Shows::Skip(row_number),
        inputs: || vec![far_row()],
    },
    Known {
        id: "quoted-delete",
        targets: &["numbers"],
        shows: Shows::Panic(&[("data.rs", "quoted text")]),
        inputs: || vec![b"\x7f".to_vec()],
    },
];

/// The open finding whose inputs must not be run, if `data` is one.
pub fn skipped(target: &str, data: &[u8]) -> Option<&'static str> {
    KNOWN.iter().find(|k| k.targets.contains(&target) && matches!(k.shows, Shows::Skip(is) if is(data))).map(|k| k.id)
}

/// The open finding a panic belongs to.
pub fn panicked(target: &str, what: &str) -> Option<&'static str> {
    let shows = |k: &Known| matches!(k.shows, Shows::Panic(pairs) if pairs.iter().any(|p| what.contains(p.0) && what.contains(p.1)));
    KNOWN.iter().find(|k| k.targets.contains(&target) && shows(k)).map(|k| k.id)
}

fn word(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(*data.get(at..)?.first_chunk()?))
}

/// The lockstep's tick, the message that carries other messages.
fn tick() -> u8 {
    let nested = |t: &u8| {
        let class = ffi::ee_netmsg_class_of_type(*t);
        let layout = crate::targets::network::classes().find(|c| c.0 == class);
        layout.is_some_and(|c| c.1.fields.iter().any(|f| matches!(f.kind, ee_sim::netmsg::schema::Kind::Inputs)))
    };
    (0x20..=0x3c).find(nested).expect("a message with inputs")
}

/// A tick with `count` nested messages, `inputs` their bytes; the members before them are zero.
fn tick_of(inputs: &[u8], count: u8) -> Vec<u8> {
    let mut data = vec![0, tick(), 0, 0];
    loop {
        data.push(0);
        let class = ffi::ee_netmsg_class_of_type(data[1]);
        if let Ok(message) = ffi::try_import(class, data.as_slice()) {
            let at = message.members.iter().find_map(|m| match m {
                Incoming::Inputs { offset, .. } => Some(*offset),
                _ => None,
            });
            data.truncate(at.expect("inputs"));
            data.push(count);
            data.extend_from_slice(inputs);
            return data;
        }
    }
}

/// How deep ticks lie in ticks, each the first of its tick's inputs.
fn nested_ticks(mut data: &[u8]) -> bool {
    let tick = tick();
    for _ in 0..128 {
        if data.get(1) != Some(&tick) {
            return false;
        }
        let Ok(message) = ffi::try_import(ffi::ee_netmsg_class_of_type(tick), data) else { return false };
        let first = message.members.iter().find_map(|m| match m {
            Incoming::Inputs { offset, count: 1.. } => Some(offset + 1),
            _ => None,
        });
        let Some(first) = first else { return false };
        data = &data[first..];
    }
    true
}

fn undefined_type(data: &[u8]) -> bool {
    let Some(&kind) = data.get(1) else { return false };
    let class = match kind {
        0x20..=0x3c => ee_sim::netmsg::ne_records::ee_netmsg_ne_type(kind).class_id,
        0x41..=0xfd => {
            let record = ee_sim::netmsg::records::ee_netmsg_record_class(kind);
            return !ee_game::gamecpp::msg_objs::builds_record(record, ffi::ee_netmsg_class_of_type(kind));
        }
        _ => return false,
    };
    if class == u32::MAX {
        return true;
    }
    // the messages inside, as the factory walks them
    let Ok(message) = ffi::try_import(class, data) else { return false };
    for member in &message.members {
        let Incoming::Inputs { offset, count } = *member else { continue };
        let mut rest = &data[offset + 1..];
        for _ in 0..count {
            if undefined_type(rest) {
                return true;
            }
            let built = match rest.get(1) {
                Some(0x20..=0x3c) => ee_game::lle::netrecord::build(rest, None),
                Some(0x41..=0xfd) => ee_game::gamecpp::msg_objs::ee_gamecpp_msg_build(rest),
                _ => 0,
            };
            if built == 0 {
                break;
            }
            let size = ee_game::lle::nemsg::export_size(built) as usize;
            ee_game::lle::nemsg::release(built);
            rest = rest.get(size..).unwrap_or_default();
        }
    }
    false
}

/// Seven bytes of a transfer record, then a closed socket read until their count passes the record's size.
fn closed_transfer() -> Vec<u8> {
    let class = ffi::ee_netmsg_class_of_type(crate::targets::network::TRANSFER);
    let size = ffi::ee_netmsg_fixed_size(class) as usize;
    let piece = size / 2 + 1;
    let mut data = (piece as u16).to_le_bytes().to_vec();
    data.resize(2 + piece, 0);
    data.extend([0, 0]);
    data
}

fn recording_size(data: &[u8]) -> bool {
    let mut at = 4;
    while let Some(size) = word(data, at + 4) {
        at += 8;
        if size as usize > data.len() - at {
            // a small one shows as `recording-truncated`
            return too_long(size as usize);
        }
        at += size as usize;
    }
    false
}

/// A PK01 block that declares more than its bytes can hold (a copy takes a byte or more and gives at most 518).
fn swollen(block: &[u8]) -> bool {
    compression::decompressed_size(block).1 as usize > block.len().saturating_mul(518)
}

fn chunk_size(data: &[u8]) -> bool {
    data.get(16..).is_some_and(swollen)
}

fn archives() -> Vec<Vec<u8>> {
    use ee_base::fs::{Archive, FatEntry, MemoryBuffer};
    let file = |fat: &[u8]| {
        let mut out = MemoryBuffer::new(1024, true, 1);
        Archive::new().write_header(&mut out).expect("a memory file");
        [out.contents(), fat].concat()
    };
    // a name; a tag; a member (at 0, over a file that does not matter to it)
    let name = file(b"\x12\0\0\0\xff\xff\xff\xff");
    let tag = file(b"\0\0\0\0\x01\0\0\0\xff\xff\xff\xff");
    let mut table = MemoryBuffer::new(1024, true, 1);
    let mut archive = Archive::new();
    let block = b"PK01\xff\xff\xff\xff\0\x06\0\0\0";
    archive.fat_insert(b"a", FatEntry { start: 0, end: 0, length: block.len() as i32 });
    archive.write_fat(&mut table).expect("a memory file");
    let start = file(table.contents()).len();
    archive.set_file_offsets(start as u32);
    let mut table = MemoryBuffer::new(1024, true, 1);
    archive.write_fat(&mut table).expect("a memory file");
    let member = [file(table.contents()), block.to_vec()].concat();
    vec![name, tag, member]
}

/// A table whose second member starts past the i32 range (12, then i32::MAX more).
fn long_member() -> Vec<u8> {
    use ee_base::fs::{Archive, FatEntry, MemoryBuffer};
    let mut out = MemoryBuffer::new(1024, true, 1);
    let mut archive = Archive::new();
    archive.fat_insert(b"a", FatEntry { start: 0, end: 0, length: i32::MAX });
    archive.write_header(&mut out).expect("a memory file");
    archive.write_fat(&mut out).expect("a memory file");
    archive.write_tags(&mut out).expect("a memory file");
    out.contents().to_vec()
}

/// A length that is allocated before the read finds the file too short; a small one does no harm.
fn too_long(length: usize) -> bool {
    length > BASE_ALLOCATION / 2
}

/// Walks the tables as the reader does, up to the first length the file cannot hold.
fn archive_size(data: &[u8]) -> bool {
    let walk = || -> Option<bool> {
        let mut at = 12;
        // Err: a length past the end, and whether it is a large one
        let text = |at: &mut usize| -> Result<usize, bool> {
            let length = word(data, *at).ok_or(false)? as usize;
            *at += 4;
            let bytes = data.get(*at..at.saturating_add(length)).ok_or(too_long(length))?;
            *at += length;
            Ok(bytes.iter().position(|&b| b == 0).unwrap_or(length))
        };
        let size = word(data, at)?;
        at += 4;
        let mut position = 0u32;
        while position < size {
            let name = match text(&mut at) {
                Ok(name) => name,
                Err(large) => return Some(large),
            };
            position = position.wrapping_add(name as u32 + 17);
            let (start, length) = (word(data, at)? as usize, word(data, at + 8)? as usize);
            at += 12;
            if data.get(start..start.checked_add(length)?).is_some_and(swollen) {
                return Some(true);
            }
        }
        let tags = word(data, at)?;
        at += 4;
        for _ in 0..tags.saturating_mul(2) {
            if let Err(large) = text(&mut at) {
                return Some(large);
            }
        }
        Some(false)
    };
    walk().unwrap_or(false)
}

fn civ_name(data: &[u8]) -> bool {
    !ee_sim::tech::civ_file::is_keyed(data) && word(data, 0).is_some_and(|n| too_long(n as usize))
}

/// Pixels that take more than the runner allows, whatever the file holds.
fn png_dimensions(data: &[u8]) -> bool {
    let side = |at: usize| Some(u64::from(u32::from_be_bytes(*data.get(at..)?.first_chunk()?)));
    let (Some(width), Some(height)) = (side(16), side(20)) else { return false };
    // the raw samples (up to 8 bytes) and the result (4), for the texture and for the picture
    width.saturating_mul(height).saturating_mul(24) > BASE_ALLOCATION as u64
}

/// The dbterrain table's seed, its one row at four million (the reader takes up to 16,777,215, but a child of 1 GiB
/// is refused that many row slots, politely).
fn far_row() -> Vec<u8> {
    let seeds = crate::seeds::db_tables();
    let seed = seeds.iter().find(|s| s[1..].starts_with(b"#eedata dbterrain\n")).expect("dbterrain");
    let text = String::from_utf8(seed.clone()).expect("a small index, then text");
    text.replacen("\n0,", "\n4000000,", 1).into_bytes()
}

/// A row number far past the rows the text can hold (any number in the text: the columns come in any order).
fn row_number(data: &[u8]) -> bool {
    let digits = data.split(|b| !b.is_ascii_hexdigit() && *b != b'x');
    let number = |d: &[u8]| {
        let text = std::str::from_utf8(d).ok()?;
        match text.strip_prefix("0x") {
            Some(hex) => u64::from_str_radix(hex, 16).ok(),
            None => text.parse::<u64>().ok(),
        }
    };
    digits.filter_map(number).any(|n| (4096..=1 << 24).contains(&n))
}

/// The seed with an `EE_model` extension, some of its text replaced.
fn model_with(changes: &[(&str, &str)]) -> Vec<u8> {
    let mut text = String::from_utf8(crate::seeds::gltf().swap_remove(1)).expect("JSON");
    for (from, to) in changes {
        assert!(text.contains(from), "{from} is not in the seed");
        text = text.replacen(from, to, 1);
    }
    text.into_bytes()
}

/// `count` nodes with a mesh, each the child of the one before.
fn node_chain(count: usize) -> Vec<u8> {
    let text = String::from_utf8(crate::seeds::gltf().swap_remove(0)).expect("JSON");
    let from = text.find(r#""nodes":[{"#).expect("the nodes") + 9;
    let to = text.find(r#"],"meshes""#).expect("the meshes");
    let mut nodes: String = (1..count).map(|i| format!(r#"{{"mesh":0,"children":[{i}]}},"#)).collect();
    nodes += r#"{"mesh":0}"#;
    [&text[..from], &nodes, &text[to..]].concat().into_bytes()
}

/// A number in the text that is far past the elements the text can hold.
fn gltf_counts(data: &[u8]) -> bool {
    let number = |d: &[u8]| d.iter().fold(0u64, |n, c| n.saturating_mul(10).saturating_add(u64::from(c - b'0')));
    // past this the reader refuses the number itself, or the arithmetic of the sizes
    let refused = 1 << 40;
    data.split(|b| !b.is_ascii_digit()).map(number).any(|n| (1 << 19..refused).contains(&n))
}

fn node_depth(data: &[u8]) -> bool {
    let name = br#""mesh":"#;
    data.windows(name.len()).filter(|w| w == name).count() > 256
}
