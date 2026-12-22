# Fuzzing the readers of untrusted input (H15)

Defensive hardening of our own parsers (`docs/MODERNIZATION_PLAN.md` H15). Lane fuzz1, December 2026, from
`5ddfb5eebf`, then merged with `rust-int1` at `436cd1f4c1`, which has lane safety1's fixes ([base-safety.md](base-safety.md)).

## What there is

- `crates/ee_fuzz`: a development-only crate, no production crate depends on it. Its targets (`src/targets/`) are plain
  `fn(&[u8])`; its seeds (`src/seeds.rs`) are written by hand or by our own encoders. Never add retail data to them,
  the committed `data/db` included.
- The stable runner (`src/mutate.rs`, `src/runner.rs`). A case is a function of the target's seeds, the session's seed
  and the case's number, so a report needs no saved input. It looks for panics, process ends, cases that take over 2 s
  or never return (30 s), and more than 16 MiB plus a target's allowance per input byte allocated in one case. The
  targets assert the round trips. Cases run on a 16 MiB stack, the game thread's.
- `fuzz/`: the same targets for cargo-fuzz (Linux, nightly), a workspace of its own that the main one excludes.
  **It has never been run**: the machine this was written on has neither. `cargo check --manifest-path fuzz/Cargo.toml
  --bins` passes there on stable.

```
cargo test -p ee_fuzz                                              # 1,500 cases per target, part of the gate
cargo run -p ee_fuzz --example session -- all 200000 100           # target or all, cases, seed
cargo run -p ee_fuzz --example session -- --input png some.png     # one file
cargo test -p ee_fuzz --test findings -- --ignored                 # the open findings: these fail
cargo +nightly fuzz run png -- -max_len=65536 -timeout=30 -malloc_limit_mb=1024     # Linux
```

**When a finding is fixed**, its test in `crates/ee_fuzz/tests/findings.rs` passes. Then move its entry in
`src/known.rs` from `KNOWN` to `FIXED` and its test to `fixed_findings!`, which makes it an ordinary test. The runner
steps past the inputs of `KNOWN`, so an entry left there hides a regression.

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

### Medium: a damaged or hostile file

**`gltf-declared-counts`** (`gltf`, `glb`). Confirmed, three places, files of about 1.4 KB (a mod's model).
- `ee_models/src/import.rs`: `EE_model.lod0Ranges` allocates up to 3.2 GB with `vec!`, which ends the process when
  refused.
- `ee_models/src/document.rs`: an accessor without a `bufferView` is `count` zeros (`floats`, `index_values`; safety1
  limits it to 2^28 elements), and `decode_base64` reserves the declared `byteLength` whatever the URI's length. Both
  reserve with `try_reserve_exact`, so a refusal there is an error.

**`gltf-cycle-check`** (`gltf`, `glb`). Confirmed: 40,000 nodes, each the child of the one before (1.2 MB), take 4.8 s
in the release profile, 10,000 take 0.4 s. The time grows with the square of the depth.
- Where: `ee_models/src/document.rs`, "no cycle through parents": it walks to the root from every node. A deep file
  that is refused straight after this loop took 10 s, a flat one with as many nodes 2 s (a busy machine, both).
- The limit of 64 nested models comes later, in the import, so it does not help. Fix: refuse a depth over that limit
  here, or mark the nodes already walked.

### Low

**`table-row-number`** (`db_tables`). Confirmed: a `dbterrain` row numbered 4,000,000, 283 bytes, allocates over
128 MiB. It ended the process before safety1; now it is refused with "bad allocation" when memory runs out.
- Where: `ee_data/src/content.rs` `compile`. Unlisted rows are filled up to the largest row number, 2^24 by design.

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

**`archive-offset-overflow`** (`archive`). Confirmed, dev profile only (overflow checks); the release profile wraps.
- Where: `ee_base/src/fs/archive.rs` `set_file_offsets`: `offset as i32 + entry.length`.

## Fixed

By lane safety1. This lane found these on `5ddfb5eebf` too; their inputs are ordinary tests now.

| Finding | Target | What it was |
| --- | --- | --- |
| `transfer-stream-closed` | `client_receive` | A host that closed the transfer connection in the middle of a record ended the client (`verify`, `ee_net/src/net/client.rs`) |
| `chunk-declared-size` | `chunk` | 29 bytes of a saved game allocated up to 4 GiB (`ee_base/src/fs/memfile.rs`) |
| `archive-declared-size` | `archive` | 20 to 47 bytes allocated up to 4 GiB (`ee_base/src/fs/archive.rs`) |
| `gltf-node-depth` | `gltf` | 20,000 nested nodes overflowed the 16 MiB stack (2,000 in the dev profile) |
| `gltf-index-overflow` | `gltf` | A view at offset 2^64 - 1 panicked in the dev profile |
| `gltf-vertex-starts` | `gltf` | `EE_model.vertexStarts` made up to 2^32 slots |

By this lane, in `ee_sim`'s save readers. Their tests are beside the readers.

- A saved map with a NaN, infinite or near-largest f32 height ended the process in `terrain/field.rs`
  (GE3DPoint.h 383, no quantized normal) before the reader's own height check. The load now fails.
- `astar/cm_file.rs` `load` (the continent regions) and `astar/pm.rs` `CFile::bytes` (a path search's storage)
  allocated the declared u32 size first. They now read in 64 KiB pieces. `CFile` has no target of its own; it shares
  the tested function.

## Suspicions

The first two were read, not reproduced. The YAML ones were seen, but do no harm under the game's conditions.

- One address after another can take all 254 client places of a host (base-safety.md has it too).
- `ee_sim/src/units/player_save.rs`, the off-map records: a list sized from a count in the file. It keeps the
  original's order (resize, then read) on purpose, so it was not changed.
- YAML nested about 50 deep (`- - - ...`, 100 bytes) overflows a 1 MiB stack in the dev profile. On the game's 16 MiB
  it is fine up to the reader's limit of 64 levels. It matters only if a small thread reads YAML.
- A YAML alias bomb is refused by the crate's node budget, after about 256 MiB of allocations in all.

## Not covered

- The live game's save loaders that need a loaded world: `units::player_save`, `cp::save`, `astar::pm`'s records.
- `.ssa` archives beyond their tables, DLS and sound files, JPEG, fonts, and the Lua scripts.
- The lobby server's and client's handling of a message once it is decoded.

## Sessions

On the merged tree, 2026-12-21, Windows, stable 1.99.1: no new failure in any of them. "Open" is the share of the
1,000,000 cases that match an open finding, a measure of what is hidden until it is fixed.

| Target | Dev: cases, seed | Release: cases, seed | Open |
| --- | --- | --- | ---: |
| `netmsg` | 200,000, 100 | 1,000,000, 200 | 0.0% |
| `packet_factory` | 200,000, 100 | 1,000,000, 200 | 4.5% |
| `unit_lists` | 200,000, 100 | 1,000,000, 200 | 0.0% |
| `tcp_datagrams` | 200,000, 100 | 1,000,000, 200 | 0.0% |
| `client_receive` | 200,000, 100 | 1,000,000, 200 | 0.0% |
| `recording` | 200,000, 100; 1,000,000, 200 | - | 48.8% |
| `discovery` | 200,000, 100 | 1,000,000, 200 | 0.0% |
| `compression` | 200,000, 100 | 1,000,000, 200 | 0.0% |
| `chunk` | 200,000, 100 | 1,000,000, 200 | 0.0% |
| `archive` | 200,000, 100 | 1,000,000, 200 | 0.0% |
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
| `numbers` | 200,000, 100; 1,000,000, 200 | - | 1.1% |
| `db_tables` | 200,000, 100 | 1,000,000, 200 | 9.5% |
| `rules` | 200,000, 100 | 1,000,000, 200 | 0.0% |
| `png` | 200,000, 100 | 1,000,000, 200 | 28.0% |
| `gltf` | 200,000, 100 | 1,000,000, 200 | 25.0% |
| `glb` | 200,000, 100 | 1,000,000, 200 | 0.3% |
| `lobby_json` | 200,000, 100 | 1,000,000, 200 | 0.0% |
| `relay_frame` | 200,000, 100 | 1,000,000, 200 | 0.0% |

- `recording` and `numbers` have no release session: their open findings are panics, which the release profile cannot
  step past.
- The runner steps past a glTF text with a number from 2^19 to 2^40 in it, and a table text with one from 4,096 to
  2^24, whether or not the number is a count. That is wider than the findings.
- `gltf` and `glb` are allowed 64 KiB per byte: a 65,535-vertex accessor without a view, 255 bytes, is
  `gltf-declared-counts` at a harmless size.
- "Clean" is only as deep as the seeds. `tests/seeds.rs` checks that the readers accept the seeds of the saves,
  storages, pictures, models, tables and rules. It does not check the network, archive, compression and lobby seeds.
