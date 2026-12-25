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
- Four targets run in a small world made by code (`targets/orders.rs`, two players with five units each).
  `run_messages` executes the messages that the host takes from a player who joined, `run_host_messages` those that only
  the host sends, both with a second of game time after each; `save_player` loads a player's record into it, and
  `save_scenario` a scenario, whose triggers then run for six rounds.
- `mod_models` and `mod_textures` convert a mod's files of the original game's forms (`.cem`, `.tga`, `.sst`).
- `fuzz/`: the same targets for cargo-fuzz (Linux, nightly), a workspace of its own that the main one excludes.
  **It has never been run**: the machine this was written on has neither. `cargo check --manifest-path fuzz/Cargo.toml
  --bins` passes there on stable.

```
cargo test -p ee_fuzz                                              # 1,500 cases per target, part of the gate
cargo run -p ee_fuzz --example session -- all 200000 100           # target or all, cases, seed
cargo run -p ee_fuzz --example session -- --input png some.png     # one file
cargo run -p ee_fuzz --example session -- --corpus fuzz/corpus     # the seeds and words for cargo-fuzz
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

None.

## Fixed

By lane safety1. This lane found these on `5ddfb5eebf` too; their inputs are ordinary tests now. (A sixth, a transfer
connection closed in the middle of a record, went with the engine's file transfer and its target `client_receive`.)

| Finding | Target | What it was |
| --- | --- | --- |
| `chunk-declared-size` | `chunk` | 29 bytes of a saved game allocated up to 4 GiB (`ee_base/src/fs/memfile.rs`) |
| `archive-declared-size` | `archive` | 20 to 47 bytes allocated up to 4 GiB (`ee_base/src/fs/archive.rs`) |
| `gltf-node-depth` | `gltf` | 20,000 nested nodes overflowed the 16 MiB stack (2,000 in the dev profile) |
| `gltf-index-overflow` | `gltf` | A view at offset 2^64 - 1 panicked in the dev profile |
| `gltf-vertex-starts` | `gltf` | `EE_model.vertexStarts` made up to 2^32 slots |

Later, on the same branch:

- `undefined-message-type` (`packet_factory`): two bytes from another machine, a type inside the engine's or the
  game's range that names no message, ended the process through `verify`. Such a message is now dropped, like a type
  outside both ranges. Inside a tick it ends the list, and the inputs before it are kept.
- `gltf-declared-counts` (`gltf`, `glb`): a model file of 1.4 KB allocated up to 3.2 GB, in three places. `lod0Ranges`
  that reach past the triangles there are (a gap) are ignored now, as such `vertexStarts` are; no shipped model has
  one. An accessor holds at most 16 values for each byte of its buffer, one without a view for each byte of the file
  and its buffers. A base64 buffer longer than its text is refused before it is allocated.
- `gltf-cycle-check` (`gltf`, `glb`): the search for a circle of nodes walked to the root from every node, 4.8 s for a
  chain of 40,000. It walks each node once now.
- `nested-ticks` (`packet_factory`): 1,500 ticks inside each other (20 KB) allocated over 256 MiB, as every level copied
  what was inside it. A tick or a tick's answer inside another is refused now, with the message around it. Only the
  host makes the one and only a client the other, and neither ever queues them as inputs.
- `civ-name-length` (`civ_file`): the older binary form's name length, up to 4 GiB, was allocated before the name was
  read. The name is taken from the file's bytes now. One that is not all there is still not set.
- `png-dimensions` (`png`): 41 bytes that declared 16384 x 16384 pixels allocated 1 GiB. Deflate expands a byte to at
  most 1,032, so a picture larger than that many times its file is refused as one that ends early, which it does.
- `quoted-delete` (`numbers`): a civilization saved with a U+007F in its name (Ctrl+Backspace types one) did not load
  again, as YAML refuses the character. It is written as `\x7f` now, and so are the others that YAML refuses. A file
  saved with the character itself loads too.
- `table-row-number` (`db_tables`): a row numbered 4,000,000 in 283 bytes made as many records. No real limit is known
  for a table's rows, so this one is chosen: a text may leave out up to 65,536 rows (the game's own leave out up to
  about 3,700). Rows that are listed are not limited by it.
- `archive-offset-overflow` (`archive`, dev profile only): the offsets of an archive's members past 2 GiB overflowed a
  signed sum. The file holds unsigned words, so the sum is unsigned now, with the release profile's results.
- `recording-size`, `recording-truncated` (`recording`): a recorded message's size, up to 4 GiB, was allocated before
  it was read, and a recording that ended early ended the process. A message is read in 64 KiB pieces now, and the end
  of the file ended the playback. The recorder is deleted since, as nothing in the game started it, and the target and
  the two findings' tests with it.

By lane rust-fuzz2, December 2026:

- `jpeg-dimensions` (`jpeg`): 1,020 bytes that declared 12,000 x 12,000 pixels allocated over 512 MiB. A picture of more
  than 2^24 samples needs a byte of file for each 4,096 of them now; Huffman coding needs at least three times that. A smaller
  one that is cut short is still shown.
- The `gltf` importer's product of vertices and frames: a morph target of three bytes (`{},`) holds every vertex again,
  so 3 KB of them made 1,000 frames, and a mesh is read again for each node that names it. The numbers made of a file
  count against one limit now, 2^24 and 64 for each byte of its buffers. The 861 `.gltf` models of the open tree need
  at most 1.8% of theirs (calculated from the files). The test is in `ee_models/src/import.rs`.
- The lobby's event stream (`ee_lobby_client/src/client/sse.rs`, read in the code; not a target, its tests are beside
  it): a line was limited to 1 MiB but the sum of a message's `data` lines was not, so a server that never sent the
  blank line filled the client's memory. A message is limited to 16 MiB. The last event id was copied into every
  message after it (600 bytes after a 512 KiB id held 50 MB); they share it now.

By this lane, in `ee_sim`'s save readers. Their tests are beside the readers.

- A saved map with a NaN, infinite or near-largest f32 height ended the process in `terrain/field.rs`
  (GE3DPoint.h 383, no quantized normal) before the reader's own height check. The load now fails.
- `astar/cm_file.rs` `load` (the continent regions) and `astar/pm.rs` `CFile::bytes` (a path search's storage)
  allocated the declared u32 size first. They now read in 64 KiB pieces. `CFile` has no target of its own; it shares
  the tested function.
- `units/players/player_save.rs`, the off-map records: the list was sized from the file's count before the first record, so a
  count of 2^32 - 1 asked for 103 GB and ended the process. The records are made as they are read now.

## Suspicions

- One machine can take all 254 client places of a host (base-safety.md has it too). `ee_net_tcp`'s `receive_from`
  gives a place to every new sender of a join, and never gives one back: `reset_client_connection` only sets the
  place's port to 0. The test `receive_from_never_numbers_a_client_as_the_server` fills a host from one address. Not
  changed. The options:
  - Use a place again once its client is reset. No wire change, but late messages of the old client must not count as
    the new one's.
  - Limit the places of one address. Simple, but the number is chosen, players behind one router share an address, and
    on a LAN a sender's address can be forged.
  - Ask for a secret from the lobby in the join. The only one that keeps strangers out; it changes the protocol.
- `ee_sim/src/units/players/player_save.rs`, the herds: the list of handles is sized from the file's count
  (`install_sites` in `player_archive.rs`, 8 bytes each) before the first herd is read. Read, not reproduced: that
  file is not in the unit-test build.
- YAML nested as deep as the reader allows (64 levels) needs over 2 MiB of stack in the dev profile, some 35 KiB a
  level. The game thread has 16 MiB. The release profile reads it on 512 KiB. Our own files are at most 5 deep. Left
  as it is.
- A YAML alias bomb (700 bytes for 10^12 values) is refused by the crate's node budget with at most 75 MiB in use,
  after 0.3 s in the release profile and 2.6 s in the dev one. Left as it is.

## Open points of the network game

Found while reading the code around the messages, not by fuzzing. Read, not tried, and not changed.

- The host counts a player as connected when the request to join arrives, not when its answer does. If the last missing
  player's answer is lost, the host starts loading and takes no request to join after that. To answer a client that has
  its seat once more is not enough: the answer names the next communications tick, but the client also needs the one the
  host still waits for (it holds the options, the players and perhaps the start of loading). The answer would have to
  name that tick.
- A client that comes back after a change of host asks for its seat once. If the new host does not take it then, the
  client gets no answer.
- The diplomacy form can show one player too many in its label.
- A finished granary asks for its fields with a message. Two moments lose it, and a granary finished just then stays
  empty: the host vanishes while the message is on its way, or a network game is saved before the message has run (loading
  gives the waiting orders back only in a single-player game).

## Not covered

- The live save's parts around its players (`gamecpp::persistent`): the units on the map and what connects them after
  the load. `save_player` loads one player's record, a computer player's block included.
- `.ssa` archives beyond their tables, DLS and sound files, fonts, and the Lua scripts.
- A glTF may name one outside buffer file many times, and each name reads it again.
- The lobby server's and client's handling of a message once it is decoded.

## Sessions

After the fixes, 2026-12-22, Windows, stable 1.99.1: all 29 targets, dev profile, 50,000 cases each, seed 400. No
failure, and no input was stepped past, as `KNOWN` is empty. There has been no release session since the fixes.

Before the last ten fixes, 2026-12-21, on the merged tree: no new failure in any of them. "Open" is the share of the
1,000,000 cases that matched a finding open then, so those inputs did not count. All are fixed now.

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

- `recording` and `numbers` had no release session: their findings were panics, which the release profile cannot step
  past.
- The runner does not see growth below its allowance: 64 KiB for each input byte in `gltf` and `glb`, 128 KiB in `png`,
  and 144 MiB for any table in `db_tables` (the 65,536 rows a text may leave out).
- "Clean" is only as deep as the seeds. `tests/seeds.rs` checks that the readers accept the seeds of the saves,
  storages, pictures, models, tables and rules. It does not check the network, archive, compression and lobby seeds.
