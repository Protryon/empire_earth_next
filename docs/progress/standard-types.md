# Where standard Rust types can replace ported machinery

Source review at `53c37f166e`. These are migration candidates. No dependency changes are part of this review.

## First choices

| Current implementation | Candidate | Behavior to verify |
| --- | --- | --- |
| [Campaign filename assembly](../../crates/ee_game/src/ui_host/str_direct.rs) in `tp_pgs_file_name` creates four wide strings and copies the extension. | Build the internal archive name in one `Vec<u8>` from borrowed slices. Assign once at the scratch boundary. | Preserve the backslash, byte spelling, extension, empty inputs and first-NUL rule. Archive names are independent of host path syntax. |
| [Editor string assignment](../../crates/ee_game/src/editor/es_direct.rs) creates a temporary owned string to copy bytes. [UI file lookup](../../crates/ee_game/src/ui_host/ui15a_direct.rs) wraps an already joined byte vector. | Use byte assignment and accept borrowed byte slices in lookups. Use `&str` and `String` for validated UTF-8 UI text. | Check missing versus empty, capacity where observable, and embedded NULs. |
| [Graph](../../crates/ee_sim/src/astar/graph_save.rs) and [tile search](../../crates/ee_sim/src/astar/storage_save.rs) each implement little-endian readers and writers. | Share a slice reader using `split_first_chunk` and `from_le_bytes`, with a `Vec<u8>` writer. `std::io::Cursor` can cover position and seek when needed. | Keep each format's version, count limits, link validation, short reads and rejection of extra bytes. Compare encoded fixtures. |
| [Data node bytes](../../crates/ee_data/src/node.rs) implement static slices and shared subslices, plus custom equality and hashing. | Prototype `bytes::Bytes` at the parser source and token boundaries. | Benchmark allocation count, peak memory and database startup. The current `Rc` uses single-threaded reference counting. A replacement must still avoid a copy per scalar. |
| [Renderer slots](../../crates/ee_render/src/gx/ffi.rs) scan a vector for its first empty entry on insertion. | Consider `slab::Slab` if slot numbers are private. | Check whether lowest-index reuse is observable. The [game registry](../../crates/ee_game/src/gamecpp/slots.rs) deliberately issues fresh keys and retains readers across deletion. Recycled indices there could revive stale handles. |

## Why the three text types differ

A search of non-generated Rust files under the crates' source trees found 65 files mentioning `UString` and 88 mentioning `UWideString`, with 132 distinct files across both. This includes tests and comments. Another search found 29 files mentioning `WideText`.

- [UString and UWideString](../../crates/ee_base/src/ustring/handle.rs) wrap optional boxed records. Some remaining offset checks require a one-word field. The byte string can contain invalid UTF-8. The wide string counts characters using [game decoding](../../crates/ee_base/src/plat_core/utf8.rs), which preserves individual malformed bytes. It does not store UTF-16.
- [The file codecs](../../crates/ee_base/src/ustring/fileio.rs) encode different sizes. A saved `UString` includes the terminal zero in its size and payload. A saved `UWideString` omits it. Keep per-file decoding, including older Windows text. Test malformed data and short reads before replacing storage.
- [WideText](../../crates/ee_sim/src/wide_text.rs) already stores `Option<Vec<u8>>`. Unallocated values ignore writes. An allocated empty value accepts writes. Its checksum weights bytes using the character count. Keep these semantics and remove the temporary wide record from file I/O once the codec accepts slices directly.

A good first shared helper would borrow bytes through the first NUL or the full slice when none is present. The editor trigger, editor sort, scenario text reader and simulation wide text each implement that operation. Use `CStr` when an actual terminator is required. Avoid lossy conversion in identity, save and checksum paths.

## Keep explicit for now

- [Simulation arena](../../crates/ee_sim/src/arena.rs) overlaps with `slotmap`. Preallocated descending IDs, LIFO reuse, generations and ascending iteration are tested. Changing iteration can change simulation results.
- [Locks and events](../../crates/ee_base/src/ts/sync.rs) include split lock and unlock calls, release-all and reentry, wait-any and simulated timeouts. Migrate lexical uses to `std::sync` guards first. A reentrant lock from `parking_lot` is a candidate only after explicit recursion-depth handling is isolated.
- [Math types](../../crates/ee_base/src/math/types.rs) overlap with `glam`. Try it for rendering-only arithmetic where the record layout does not escape. Keep simulation operation order, rounding and embedded layout checks.
- [Sparse tile sets](../../crates/ee_base/src/sparse/set.rs) preserve column order and the number and order of random draws. A generic set would also need those rules.
