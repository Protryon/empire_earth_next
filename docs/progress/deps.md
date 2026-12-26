# Lane: dependencies (hand-written Rust replaced by established crates)

The lane's score is Rust lines removed. A swap is taken only when every golden, capture, oracle, saveload row, model
or font dump and WON test vector stays as it was (the owner's rule for round 1, 2026-11-24): nothing is
re-baselined. A swap that would move one is reverted and listed under "Deferred".

Crates must be established (at least a few months old), build for x86_64-pc-windows-msvc and stay POSIX-capable.

## Round 1 (branch rust-deps1, forks rust-deps1-a and rust-deps1-b, 2026-11-24)

State: done. Rust: +1,775 / -5,718 lines in `.rs` files, **3,943 removed**. `rust/Cargo.lock`: 230 -> 258 packages.

| Package | Files | Rust lines (+ / -, net) | Crates added |
|---|---|---|---|
| glTF + JSON (ee_render) | `openformats/cgltf.rs` and `jsmn.rs` deleted, `json.rs`, `import.rs`, `mod.rs`, new `document.rs` | +1,334 / -3,456, **-2,122** | gltf 1.4.1 (no default features; extras, extensions, names) with gltf-json, gltf-derive, inflections, byteorder; serde_json 1.0.143 (`float_roundtrip`, already in the lock) |
| PNG (ee_base) | `png.rs` 1,628 -> 619 lines | +162 / -1,171, **-1,009** | png 0.18.1 with fdeflate, flate2, miniz_oxide, crc32fast, simd-adler32, adler2, zlib-rs |
| TrueType parsing (ee_base) | `plat_ui/ttf.rs`, `font.rs` | +112 / -523, **-411** | ttf-parser 0.25.1 (no default features, `std`) |
| WON crypto (ee_won_net) | `md5.rs`, `blowfish.rs`, `blowfish_tables.rs` deleted, `crc16.rs`, `bigint.rs` | +154 / -497, **-343** | md-5, blowfish (RustCrypto), crc, num-bigint |
| UTF-8 (ee_base) | `plat_core/utf8.rs` | +12 / -70, **-58** | none (std) |

(`gx/modes.rs` +1/-1: a test's type annotation that serde_json's `PartialEq` impls made ambiguous.)

### glTF and JSON

- `document.rs` reads a model's document with the gltf crate's `gltf-json` structures and GLB container (none of
  its importer: the game resolves buffers and textures itself) and keeps what cgltf did beyond parsing: the range
  checks, the buffer loads, the validation and the bounds-checked accessor readers.
- `json.rs` is serde_json's `Value` for the EE_model extension and a material's extras, plus `JsonNumber`, the
  C++ `JParser`'s rule (an index only from an integer token, a float from any number). `float_roundtrip`: a number
  is the nearest double of its text, as the C++ `from_chars` and the Python converter read it.
- Proof: `eemodel.py cppgate` against a game build of the fork's tree: the store gate 25,140 lines equal (2,583
  model loads, 17,535 texture loads), the decoder gate 7,104 of 7,104 golden digests (861 models, 861 without
  EE_model, 2,568 edited models of which 639 refused, 34 `.glb`, 2,505 textures, 275 PNG variants).
- Malformed documents no gate case has are judged differently: a document without its `asset` member is refused
  (cgltf accepted it), and a name or URI that is not UTF-8 or holds a lone surrogate escape is refused as not JSON.

### PNG

- `png.rs` keeps the C interface and the game's conversions (texture and picture forms); inflate, unfiltering and
  de-interlacing are the png crate's. `scan_png` walks the chunks as stb did over memory, so a file cut short
  gets stb's message (the decoder gate's `t1400_truncated` caught the first version's `outofdata`).
- Proof: a test-only copy of the old `png.rs` against the new, then deleted. Every PNG of the open tree equal byte
  for byte as texture and as picture (2,705 files, 102 MB: 1,396 8-bit RGB, 32 palette, 1,277 RGBA); 8,115
  truncations (three cuts of each) with the same result and refusal text; 5,410 one-byte changes of image data:
  the 76 that decode are equal, the refusals now carry the crate's inflate text instead of stb's ("bad huffman
  code"), and 3 files the old decoder refused decode now. No golden has a damaged PNG of that kind.

### TrueType

- `ttf-parser`'s `Face` parses the font; code points go through `Face::glyph_index`; the horizontal metrics are
  read from hhea and hmtx directly (`Face::ascender` may switch to OS/2's typo metrics); simple glyphs come from
  `outline_glyph`, converted to stb's vertices with `floor` (ttf-parser walks a contour as stb does, and its
  midpoints are exact halves, as stb's `>> 1`).
- Kept: the rasterizer (pixels unchanged) and stb's walk of compound glyphs (stb scales a scaled component twice,
  ttf-parser does not: the test font's composite glyph would change).
- Five synthetic cmap and font-collection tests of stb's reader were dropped; the golden font tests are unchanged.
- Proof: old against new over the 12 Liberation fonts the game embeds and the test font: 14,456,832 code points,
  the metrics, box and vertices of all 30,631 glyphs, 609,740 bitmaps (U+0020..U+024F, the euro, trade mark and
  U+FFFD at the scales `font.rs` computes for heights 6 to 48), all identical.

### WON crypto and UTF-8

- `md5.rs`: the crate's `Md5Core` does the blocks and the padding; the C++ embeds the state by value, so `Md5`
  keeps its pending bytes and the core in storage of its size.
- `blowfish.rs`: RustCrypto's cipher; the embedded state is the key (64 bytes, was 4,232 with the schedule) and
  each Encrypt/Decrypt runs the key schedule. WON's framing (CBC from 0xff, the length, zero padding) stays.
- `crc16.rs`: `crc`'s CRC-16/UMTS (poly 0x8005, not reflected) with the caller's initial value and final XOR.
- `bigint.rs`: the magnitudes are `BigUint`; WON's sign rules and errors stay. Compared with the old code over
  80,000 random operand triples (every operation, signs and zeros) before it was deleted. `elgamal.rs` is kept.
- `utf8.rs`: decode, encode and the UTF-16 conversions through `str::from_utf8`, `char::encode_utf8`,
  `encode_utf16` and `char::decode_utf16`; the stray-byte model stays. `lossy()` keeps its loop (std replaces a
  truncated sequence with one U+FFFD, the game one per byte). Compared exhaustively before the old forms went.

### Looked at and not swapped in round 1

- **`ee_sim/src/ai/json.rs` -> serde_json (348 lines)**: the shipped `data/ai/ais.json` parses to the same tree,
  but the `ai::golden::manifest_and_seats` golden moves (its manifest section 1,758 -> 1,813 lines): serde's error
  texts instead of "line N: ...", and what it accepts (`5.`, nesting 32 vs 128, duplicate keys). Reverted; the diff
  is kept in the fork's `build/dp1a/ee_sim_json_deferred.diff`. Needs a re-baseline of that golden.
- **Thread wrappers -> std::thread**: the C interface does not allow it. `PlatThread*` is the Win32 thread handle
  (suspend, resume, terminate and priority use it), `PlatEvent*` the event handle (PlatTimerStartEvent signals
  it), the harness's time shim patches the Win32 wait imports, and `PlatMutex` is a recursive critical section the
  harness casts to.
- **Sockets -> std::net or socket2**: ee_won_net and ee_net make no raw socket calls of their own; all goes through
  `PlatSocket`. `socket_win32.rs` is one-line Winsock wrappers socket2 would only wrap again, and `socket_posix.rs`
  must keep its WSA error mapping and its event emulation.
- **`util/pool.rs` -> Vec or slab**: the pool reproduces the C++ chunk and free-index order, so objects land where
  the C++ put them, and the units' and contact lists' orders follow those addresses: a slab could move the oracle.

## Round 2, network plumbing (plan items C1, A8's RC4 and windows-sys; branch rust-netc1, 2026-12-01)

docs/MODERNIZATION_PLAN.md's rules: goldens may move when a swap says so, but this round, run beside the C++ port
lanes, moved none and kept the sim oracle identical. Rust: +542 / -456 lines in `.rs` files (of the +542, 117 are
new socket tests); `rust/Cargo.lock` 258 -> 274 packages (16 of them netdev's netlink and plist dependencies for
Linux and macOS, which are locked but not built: netdev is a Windows-only dependency).

| Item | Files | Rust lines (+ / -) | Crates |
|---|---|---|---|
| A8 RC4 (ee_net_tcp) | `cipher.rs`: the key schedule and keystream are `Rc4<U7>` | +13 / -29 | rc4 0.1.0 (on cipher 0.4, already locked by blowfish; 0.2 would bring cipher 0.5 and hybrid-array) |
| A8 one windows-sys | ee_base, ee_game: `windows_sys_059` paths -> `windows_sys` (gamecpp through an `extern crate` alias in ee_game's `lib.rs`) | +39 / -34 | windows-sys 0.59 and 0.60 -> 0.61 (the version socket2 and netdev bring); winapi-util 0.1.11, errno 0.3.15, rustix 1.1.6 for the build tools; windows-targets 0.53 and its eight target crates left the lock |
| C1 sockets (ee_base) | new `plat_sys/socket_shared.rs` (226 lines: the calls both systems had, written once), `socket_win32.rs` 307 -> 219, `socket_posix.rs` 728 -> 570, `socket.rs` tests +117 | +490 / -393 | socket2 0.6.5 (`all`), gethostname 1.1.0, netdev 0.48.1 (Windows, no default features), if-addrs 0.15.0 (POSIX) |

### C1

- **Options** (non-blocking, broadcast, linger, reuse-address, `TCP_NODELAY`, `SO_ERROR`): socket2's `SockRef` over
  the borrowed descriptor. POSIX stream sockets keep `SO_REUSEADDR` (sim_bench's repeated binds), with CLOEXEC and
  Apple's `SO_NOSIGPIPE`, through socket2 too. A `PLAT_SOCKET_INVALID` socket fails with `ENOTSOCK` before
  `BorrowedFd::borrow_raw` (which asserts on -1).
- **Host name**: gethostname (Windows: `GetComputerNameExW`, the same DNS name Winsock's `gethostname` gave). A
  name that does not fit fails with Winsock's `EFAULT` on both systems.
- **Lookups**: `ResolveIPv4` through std's `ToSocketAddrs` (IPv4 only, each address once, as the POSIX one did;
  an empty name finds nothing, as before: Windows' getaddrinfo would give this machine's addresses);
  `ReverseLookup` through `getnameinfo` with a name required, on both systems (Windows used `gethostbyaddr`).
- **Adapters**: netdev on Windows, because it gives the adapter's *description* ("Red Hat VirtIO Ethernet
  Adapter"), the text GetAdaptersInfo gave and the TCP settings list shows; if-addrs has only the friendly name
  ("Ethernet"). On POSIX netdev would bring netlink (Linux) and objc2/plist (macOS), so if-addrs (getifaddrs, libc
  only) there.
- **IPv4 text**: `std::net::Ipv4Addr`.
- **Errors**: `io::Error` at the platform layer. POSIX's `winsock_of` maps by `io::ErrorKind` and keeps an errno
  table only for the codes std gives no stable kind of their own (`EINPROGRESS`: `ErrorKind::InProgress` is still
  unstable; `ENOTSOCK`, `EMSGSIZE`, `ENOBUFS` and the like); a test checks it against the old table for every errno
  0-255. On Windows the error is the WSA code itself. `PlatSocketLastError` still answers in Winsock's numbering,
  so the C++ and WON see the numbers they did.
- **Not used: dns-lookup.** Its `PartialEq` impls between `c_int` and its own types make two ee_sim expressions
  ambiguous (`p == POWER_ENEMY_SIGHT as _` in `units/players/player_diplomacy.rs`, `vec![]` in `astar/tests_graph.rs`),
  and ee_sim's units module is the port lanes'. `getnameinfo` is ten lines per system.
- Behaviour changes (no golden moved): `ParseIPv4` takes only the dotted form (no `inet_addr` short forms "127.1"
  or octal/hex parts; blanks around it are allowed); adapters that are down are left out on Windows (GetAdaptersInfo
  listed them, with 0.0.0.0 when disconnected), and on POSIX an interface must be running, not only up; a reverse
  lookup's name is cut to the caller's buffer.
- On this machine the host name, the adapter list, the host name's addresses and three reverse lookups are the same
  as before (the old ee_base and the new one, the same probe): `WIN-GEJF8BNRNKT`; one adapter, "Red Hat VirtIO
  Ethernet Adapter" 172.30.0.2 / 255.255.255.0; the host resolves to 172.30.0.2; 127.0.0.1 and 172.30.0.2 ->
  WIN-GEJF8BNRNKT, 8.8.8.8 -> dns.google.

### Left

- **WON's `status_codes.rs`** maps Winsock numbers; mapping it from `io::ErrorKind` is the WON lane's (its files
  are being ported). The platform layer's `winsock_of` is the seam: WON can take the `io::Error` once it calls the
  sockets through Rust.
- **gamecpp's `windows_sys_059::` paths** (entry.rs, start_screen.rs, window_pump.rs): renamed to `windows_sys`
  once the port lanes are off those files; then ee_game's `extern crate windows_sys as windows_sys_059` goes.
- **The readiness model** (`WSAEventSelect` and its POSIX poll thread) and the raw socket calls stay for C2 (tokio).

## Deferred until the port is done

Each of these changes a golden, a capture or behaviour on some platform, so it waits until the C++ is gone and a
one-time re-baseline is cheap.

- **The glyph rasterizer -> fontdue or ab_glyph** (the stb port left in ee_base `plat_ui/ttf.rs`): a new font
  golden and new pixels in every text capture.
- **jpeg.rs -> zune-jpeg**: another decoder's IDCT and upsampling need not match ours bit for bit: new decoder goldens.
- **SDL3 -> winit**: the window, input, full screen and the macOS behaviour (PORT_LEARNINGS "macOS: sound, full
  screen...") would all need proving again on three platforms.
- **`ee_sim/src/ai/json.rs` -> serde_json**: one golden re-baseline (above).
- **`util/pool.rs`**: only once nothing observes the allocation order (the units' and lists' orders).
- **Threads and sockets** over std: only once the harness no longer patches the Win32 imports and nothing casts to
  the platform objects.

Gates on the merged tip: PORT_LEARNINGS "The dependencies lane, round 1" (all pass; no golden re-baselined).

## Round 2, determinism lane round 1 (branch rust-det1, 2026-12-01)

docs/MODERNIZATION_PLAN.md G10, G1, G3, G14 (and the audits G12, G13, G2). No sim result moved: the oracle
(seeds 2-7) is identical to the shared reference. Rust: +391 / -75 lines in `.rs` files (a lane of checks, not of
removals); `rust/Cargo.lock`: one package added (libm).

| Item | Files | Crates added |
|---|---|---|
| G1: the `UMCos`/`UMArcCos` tables built at compile time from the pure-Rust libm, no more `f64::cos`/`acos` at startup; clippy bans the platform libm and `powi` in ee_base and ee_sim | ee_base `build.rs`, `math/um.rs` (the `OnceLock` tables gone), `clippy.toml`; ee_sim `rmap/rmv.rs` (`powi` -> an exact `pow2`) | libm 0.2.16 (build-dependency of ee_base only) |
| G14: unspecified std orders banned in ee_sim | ee_sim `clippy.toml`, new `order.rs` (`search*` over `partition_point`, `MinQueue`), 13 `sort_unstable(_by)` -> `sort(_by)`, 12 `binary_search*` -> `order::search*`, the A* heap -> `MinQueue` | none |
| G3: EE-SIM `--assert-finite` | ee_game `sim_driver/finite.rs` | none |
| G10: the cross-platform gate | `tools/sim_xplat.py`, `.github/workflows/sim-xplat.yml` | none |

## Round 2 (branch rust-deps2, 2026-12-01): the modernization plan's A4, A5, A6

The rules of docs/MODERNIZATION_PLAN.md: goldens may move (named in each commit), the simulation may not (the
oracle, seeds 2-7, stays identical).

| Item | Files | Rust lines (+ / -) | Crates added |
|---|---|---|---|
| A4: the AI manifest on serde_json | `ee_sim/src/ai/json.rs` 348 -> 87 (a serde tree keeping fields in file order; the reader, serde_json, is the caller's); the manifest's tests moved to ee_game `tests/ai_manifest.rs`; the dead C entries `ee_ai_manifest_*` gone | +325 / -627 | none (serde, serde_json were in the lock) |
| A5: one YAML crate | new `ee_base/src/yaml.rs` (345, with tests): the options, `tree` (texts as written, lent from the document); `ee_data/src/text.rs`'s YAML half; `ee_base/src/plat_core/config.rs`'s reader and writer | +842 / -806 | serde-saphyr 2.2.0 (3.0 is 3.0.0-rc.1), granit-parser, annotate-snippets, anstyle, arraydeque, base64 0.23, core_detect, encoding_rs, encoding_rs_io, multiversion_no_op, nohash-hasher, unicode-width 0.2.3, zmij; memchr 2.7.4 -> 2.8.3 |
| A6: CSV on the csv crate | `ee_data/src/text.rs`'s CSV half | +89 / -102 | csv 1.4.0, csv-core |

In all: +1,256 / -1,535 lines of `.rs` (-279). Without the tests: json.rs 312 -> 87, ai/ffi.rs -100, text.rs
1,119 -> 649, config.rs 849 -> 737, yaml.rs +258: -649. The tests grew: config.rs's cover every setting, an old
writer's file and a file that is not YAML; yaml.rs's the options and the budget.

- **The A4 golden**: `ai::golden::manifest_and_seats`'s `man` lines (1,813 -> 1,758); 266 of the 427 documents
  change: 239 in the error text, 21 refused that the C++ reader took (not UTF-8, lone surrogates, `01`, `1.e5`,
  `5.`), 6 read that it refused (nesting 33 to 128 deep). `choice` and `seat` unchanged; ais.json reads the same.
  The test is ee_game's now: ee_sim may not have serde_json among its dependencies, not even for its tests, since
  its `PartialEq<Value>` impls make the units code's `x == y as _` ambiguous (PORT_LEARNINGS).
- **The db's text**: a test-only copy of the old reader against the new over every table of data/db: identical
  trees and CSV cells, lines included. `cppgate`: 37/37 tables identical, the content dumps identical, every
  parity and rules case with the outcome it had (y_anchor now read by the game; Python still refuses it).
- **config.yaml** is YAML 1.2 (see docs/DATA_FORMATS.md 2.1a); `golden_config.txt` re-baselined (15 of its 29
  documents are now errors); tests/platform/plat_test.cpp's TestConfig follows (`xbuild.py test` on Windows: 224
  checks, 0 failed, once `rust_libs` links SDL3 there).
- **Startup**: serde-saphyr reads the 10 MB of YAML more slowly than the hand-written subset did:
  `ee_data_startup` (release, the db load) about 0.5 s before, 1.7-2.1 s after (660,000 allocations, was 57,000;
  the crate alone takes about 0.5 s on dbobjects.yaml and on dbgraphics.yaml). Lending texts instead of copying
  them halved the first version's 1.4 million allocations.

Left:
- the lobby's `WONLobby.cfg` and `zzWONVersion.cfg` into `config.yaml` (ee_won_lobby, the WON lane's area);
- serde-saphyr 3.0 once stable.

### Round 2, continued (2026-12-02): the three big db tables as CSV (the owner's decision)

dbobjects, dbgraphics and dbtechtree move from YAML to the CSV of the other 34 tables; the hand-edited YAML stays
(the rules documents, dbevents, dbcivilization, epochs.yaml, config.yaml). Measured by branch `bench-fmt`
(`rust/bench/fmtbench`): CSV reads them in about 0.042x serde-saphyr's time.

| Part | Files | Lines (+ / -) |
|---|---|---|
| The converter writes and reads them as CSV | `tools/eedata` tables.py (`csv_records`, `csv_text`; the techtree container's YAML gone), techtree.py (dbtechtree.csv: `epoch` first, `parents[0..3]`), overlay.py (`format='csv'`; dbobjects `trim_arrays`), specs.json, `ee_data/src/generated/specs_gen.rs` | Python +100 / -97 |
| The compiler | `ee_data/src/content.rs`: dbtechtree's `epoch` column, a trailing list's `name[k]` columns, `#rows` refused there; a CSV row made a record by precomputed column slots; test `techtree_from_csv` | Rust +106 / -48 |
| ee_base::yaml | the crate's default budget again (the largest YAML is dbevents.yaml, 68 KB) | Rust +3 / -6 |
| Readers of the old files | extra.py, docgen.py, parity.py, eemodel.py (texture map), upscale inventory.py, rmap_dump.cpp | +110 / -62 |
| data/db | dbobjects.csv 2.3 MB (YAML 5.4), dbgraphics.csv 0.7 MB (3.7), dbtechtree.csv 0.2 MB (0.8); epochs.yaml's banner | |

No crate added.

- **The empty cells.** CSV cannot tell `""` from no value. The YAML had 75 `""` in dbobjects (all `mAIScriptName`)
  and 27,927 in dbgraphics (26,639 in the `mTextureNames`/`mModelNames` lead lists, 1,288 single lead strings), and
  none in dbtechtree; every one is a string, no number was ever empty. Both compilers write an empty string for
  `""` and for no value alike (a string field zero-filled, a lead string of length 0), so nothing needs encoding:
  the Python importer's 39 db files are byte-identical before and after, and so are cppgate's content dump
  (sha256 `b182b205…`, the same as every YAML-era worktree's), the 146 parity cases' outcomes, the `extra` cap
  content's db files, `doc epochs`, eemodel's texture map (775 entries) and upscale's texture list (934).
- **Startup** (`ee_data_startup`, release, the whole db): 1.6-2.9 s before, 0.25-0.33 s after on a quiet machine
  (0.34-1.4 s against 1.75-4.5 s with gates.sh running beside it); 77,682 allocations (662,817 before; 57,000 with
  the hand-written YAML reader of round 1).
- **No golden moved.** cppgate's C++ digests already did not apply (the rules documents changed since they were
  recorded), so its `texts` digest was left as it is.

## Player name labels (25 December 2026)

The game now uses `unicode-segmentation` 1.13 directly. Cargo already locked 1.13.3 for the
UI, so the package count is unchanged. A name shortened to fit a cell must keep each grapheme
together, including combining accents and emoji joined by a zero-width joiner. The game measures
each cluster with the same font it uses to draw the name.

The name changes and their tests in a1e081cc0b added 235 Rust lines and removed 22. The long-name
checks cover the lobby, diplomacy and the post-game tables at 800×600 and 1920×1080.
