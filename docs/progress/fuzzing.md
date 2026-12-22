# Fuzzing the readers of untrusted input (H15)

Defensive hardening of our own parsers (`docs/MODERNIZATION_PLAN.md` H15). Lane fuzz1, December 2026, from
`5ddfb5eebf`.

## What there is

- `crates/ee_fuzz`: a development-only crate, no production crate depends on it. Its targets (`src/targets/`) are plain
  `fn(&[u8])`; its seeds (`src/seeds.rs`) are written by hand or by our own encoders. Never add retail data to them,
  the committed `data/db` included.
- The stable runner (`src/mutate.rs`, `src/runner.rs`). A case is a function of the target's seeds, the session's seed
  and the case's number, so a report needs no saved input. It looks for panics, process ends, cases that take over 2 s
  or never return (30 s), and more than 16 MiB plus a target's allowance per input byte allocated in one case. The
  targets assert the round trips. Cases run on a 16 MiB stack, the game thread's.
- `fuzz/`: the same targets for cargo-fuzz (Linux, nightly), a workspace of its own that the main one excludes.
  **It has never been built or run**: the machine this was written on has neither.

```
cargo test -p ee_fuzz                                              # 1,500 cases per target, part of the gate
cargo run -p ee_fuzz --example session -- all 200000 100           # target or all, cases, seed
cargo run -p ee_fuzz --example session -- --input png some.png     # one file
cargo test -p ee_fuzz --test findings -- --ignored                 # the open findings: these fail
cargo +nightly fuzz run png -- -max_len=65536 -timeout=30 -malloc_limit_mb=1024     # Linux
```

**A finding is fixed** when its test in `crates/ee_fuzz/tests/findings.rs` passes. Then delete its entry in
`src/known.rs` (the runner steps past the inputs of the entries there, so an entry left behind hides a regression)
and make its test an ordinary one.

## Open findings

"Ends the process" is a `verify` or a refused allocation, in every profile; the release profile also aborts on any
panic. A large allocation that the system grants is only slow and wasteful: the reader then finds the file too short
and refuses it. "Confirmed" means the test reproduces it. How an input gets to the parser in the real game was read
in the code, not tried, unless it says so.

### High: another machine can end the game

**`undefined-message-type`** (`packet_factory`). Confirmed. Smallest inputs: `00 2c` and `00 c2`; also inside a
tick, `00 26 00*10 01 00 c2 00 00`.
- Where: `ee_game/src/lle/netrecord.rs` `build` (NEMessage.cpp 227) and `ee_game/src/gamecpp/msg_objs.rs`
  `ee_gamecpp_msg_build` (EEMessage.cpp 1275).
- Cause: a type byte inside the engine's or the game's range that names no message goes to `verify`, which ends the
  process. A type outside both ranges is dropped, which is what these should do.
- Reach, by reading: both receive threads pass a datagram to the factory as it is (`client.rs` and `server.rs`,
  `msg_from_bytes`). A client takes datagrams from its host's address. A host takes them from any address that first
  sent four bytes of type 0x22 or 0x37 while new players are allowed (`ee_net_tcp` `receive_from`).

**`transfer-stream-closed`** (`client_receive`). Confirmed against a scripted host. Smallest input: more than half of
a transfer record, then the connection closes.
- Where: `ee_net/src/net/client.rs`, the receive thread's `EV_XFER_INCOMING_AVAILABLE` arm (verify 1038).
- Cause: `xfer_receive`'s result is ignored, and `Tcp::received_code` leaves `received` alone for a closed socket and
  for an error. The last read's count is added again, until the sum passes the record's size (`verify`) or equals it
  (a half-filled record is imported).
- Reach: a host that closes or loses the transfer connection in the middle of a record. The event does fire for a
  closed peer: `ee_net/tests/tokio_host.rs` waits for exactly that. No malice is needed.
- Fix: act on the result, or set `received` to 0 before the call.

### Medium: a damaged or hostile file

**`chunk-declared-size`** (`chunk`). Confirmed. Smallest input: 29 bytes.
- Where: `ee_base/src/fs/memfile.rs` `decompress`, from `fs/chunk.rs` `load_from_file` (a saved game's sections in the
  game's own loader).
- Cause: the PK01 header's size, up to 4 GiB, is allocated before the data is looked at. `NativeChunks` in `ee_sim`
  has the right rule: at most 518 bytes for each compressed byte.

**`archive-declared-size`** (`archive`). Confirmed. Smallest inputs: 20 bytes (a name), 24 (a tag), 47 (a member).
- Where: `ee_base/src/fs/archive.rs` `read_ustring`, `read_tag`, `read_member`.
- Cause: as above, a length or PK01 size of up to 4 GiB allocated first.

**`gltf-declared-counts`** (`gltf`, `glb`). Confirmed, four places, files of about 1.4 KB (a mod's model).
- `ee_models/src/import.rs`: `EE_model.vertexStarts` makes one 16-byte slot per vertex up to its largest start (up
  to 2^32, 64 GiB); `EE_model.lod0Ranges` allocates up to 3 GiB with `vec!`, which ends the process when refused.
- `ee_models/src/document.rs`: an accessor without a `bufferView` is `count` zeros (`floats`, `index_values`), and
  `decode_base64` reserves the declared `byteLength` whatever the URI's length.
- These reserve with `try_reserve_exact`, so a refusal there is an error; what follows them allocates plainly.

**`gltf-node-depth`** (`gltf`, `glb`). Confirmed in the dev and release profiles: 20,000 nodes, each the child of the
one before (590 KB), overflow the 16 MiB stack. 2,000 overflow it in the dev profile only. A thread with a smaller
stack fails sooner.
- Where: `ee_models/src/import.rs` `import_model`, which calls itself for each child with a mesh. A depth limit is the fix.

**`table-row-number`** (`db_tables`). Confirmed with 283 bytes: a `dbterrain` row numbered 4,000,000.
- Where: `ee_data/src/content.rs` `compile`. Unlisted rows are filled up to the largest row number. `row_slots`
  refuses politely, up to 2^24 rows by design, but the records written after it are not covered: 2^24 records of a
  few hundred bytes are several GiB.

### Low

**`png-dimensions`** (`png`). Confirmed: 41 bytes that declare 16384 x 16384 allocate 1 GiB before any pixel is read.
- Where: `ee_base/src/png.rs` `decode`. The limits are deliberate (2^24 a side, 1 GiB of pixels) but far above any
  texture. Lower ones, or `try_reserve`, would do.

**`civ-name-length`** (`civ_file`). Confirmed: `ff ff ff ff`.
- Where: `ee_sim/src/tech/civ_file.rs` `read_file`, the older binary form's name length. Left alone because a `.civ`
  file is not a save, and a name read short has its own rule there (the position stays).

**`recording-size`**, **`recording-truncated`** (`recording`). Confirmed: `00*8 ff*4`; an empty file, `00*8`,
`00*8 01 00 00 00`.
- Where: `ee_net/src/net/recplay.rs` `playback_thread`: `vec![0u8; size]` from the file, and verifies 142, 180 and 185
  for a file that ends early.
- Nothing in the game starts a playback today (`playback_mode_file` has no caller outside its module).

**`nested-ticks`** (`packet_factory`). Confirmed: 1,500 ticks inside each other (20 KB) allocate over 256 MiB, 4,900
over 4 GiB, since every level copies what is inside it. On a 1 MiB stack 3,000 also overflow it (dev profile).
- Where: `netrecord::build`. A datagram is at most 512 bytes (about 38 levels), so only a recording could carry it.

**`quoted-delete`** (`numbers`). Confirmed: a text with U+007F.
- Where: `ee_data/src/text.rs` `quote_text` writes the character as it is and `parse_yaml` refuses it, so a saved
  civilization with it in its name would not load again. Write it as `\x7f`.

**`archive-offset-overflow`** (`archive`) and **`gltf-index-overflow`** (`gltf`, `glb`). Confirmed, dev profile only
(overflow checks); the release profile wraps.
- `ee_base/src/fs/archive.rs` `set_file_offsets`: `offset as i32 + entry.length`.
- `ee_models/src/document.rs` `read_index_at`: `p + 2` for a view at offset 2^64 - 1. Wrapped, the range is empty or
  reversed and the reader refuses it.

## Fixed in this lane (`ee_sim`'s save readers)

- A saved map with a NaN, infinite or near-largest f32 height ended the process in `terrain/field.rs`
  (GE3DPoint.h 383, no quantized normal) before the reader's own height check. The load now fails.
- `astar/cm_file.rs` `load` (the continent regions) and `astar/pm.rs` `CFile::bytes` (a path search's storage)
  allocated the declared u32 size first. They now read in 64 KiB pieces. `CFile` has no target of its own; it shares
  the tested function.

## Suspicions (read, not reproduced)

- `ee_net_tcp` `receive_from` adds a client for every new address with no limit, and an index past 255 is later
  narrowed with `index as u8`.
- `ee_sim/src/units/player_save.rs`, the off-map records: a list sized from a count in the file. It keeps the
  original's order (resize, then read) on purpose, so it was not changed.
- YAML nested about 50 deep (`- - - ...`, 100 bytes) overflows a 1 MiB stack in the dev profile. On the game's 16 MiB
  it is fine to the reader's own depth limit. It matters only if a small thread reads YAML.
- A YAML alias bomb is refused by the crate's node budget, after about 256 MiB of allocations in all.

## Not covered

- The live game's save loaders that need a loaded world: `units::player_save`, `cp::save`, `astar::pm`'s records.
- `.ssa` archives beyond their tables, DLS and sound files, JPEG, fonts, and the Lua scripts.
- The lobby server's and client's handling of a message once it is decoded.

## Sessions

All on 2026-12-21, Windows, stable 1.99.1, open findings stepped past. No other failure in any of them. "Skipped" is
the share of release cases not run because they match an open finding, a measure of what is hidden until it is fixed.

| Target | Dev: cases, seed | Release: cases, seed | Skipped |
| --- | --- | --- | ---: |
| `netmsg` | 200,000, 100 | 1,000,000, 200 | 0.0% |
| `packet_factory` | 200,000, 100 | 1,000,000, 200 | 4.5% |
| `unit_lists` | 200,000, 100 | 1,000,000, 200 | 0.0% |
| `tcp_datagrams` | 200,000, 100 | 1,000,000, 200 | 0.0% |
| `client_receive` | 200,000, 100 | - | - |
| `recording` | 200,000, 100 | - | - |
| `discovery` | 200,000, 100 | 1,000,000, 200 | 0.0% |
| `compression` | 200,000, 100 | 1,000,000, 200 | 0.0% |
| `chunk` | 200,000, 100 | 1,000,000, 200 | 2.8% |
| `archive` | 200,000, 100 | 1,000,000, 200 | 42.0% |
| `save_header` | 200,000, 100 | 1,000,000, 200 | 0.0% |
| `save_file` | 200,000, 100 | 1,000,000, 200 | 0.0% |
| `save_start` | 200,000, 100 | 1,000,000, 200 | 0.0% |
| `save_roster` | 200,000, 100 | 1,000,000, 200 | 0.0% |
| `save_terrain` | 200,000, 100 | 1,000,000, 200 | 0.0% |
| `save_regions` | 200,000, 100 | 1,000,000, 200 | 0.0% |
| `path_storage` | 200,000, 100 | 1,000,000, 200 | 0.0% |
| `graph_storage` | 200,000, 100 | 1,000,000, 200 | 0.0% |
| `civ_file` | 200,000, 100 | 1,000,000, 200 | 21.7% |
| `yaml` | 200,000, 100 | 1,000,000, 200 | 0.0% |
| `csv` | 200,000, 100 | 1,000,000, 200 | 0.0% |
| `numbers` | 200,000, 100 | - | - |
| `db_tables` | 200,000, 100 | 1,000,000, 200 | 9.5% |
| `rules` | 200,000, 100 | 1,000,000, 200 | 0.0% |
| `png` | 200,000, 100 | 1,000,000, 200 | 28.0% |
| `gltf` | 200,000, 100 | 1,000,000, 200 | 25.1% |
| `glb` | 200,000, 100 | 1,000,000, 200 | 0.3% |
| `lobby_json` | 200,000, 100 | 1,000,000, 200 | 0.0% |
| `relay_frame` | 200,000, 100 | 1,000,000, 200 | 0.0% |

- `client_receive`, `recording` and `numbers` have no release session: their open findings are panics, which the
  release profile cannot step past. They ran 1,000,000 dev cases with seed 200 as well; a third of `client_receive`'s
  and about half of `recording`'s cases ended in an open finding.
- `gltf` and `glb` were run again after their allowance was raised from 8 to 64 KiB per byte: a 65,535-vertex
  accessor without a view, 255 bytes, is `gltf-declared-counts` at a harmless size.
- "Clean" is only as deep as the seeds. `tests/seeds.rs` checks that the readers accept the seeds of the saves,
  storages, pictures, models, tables and rules. It does not check the network, archive, compression and lobby seeds.
