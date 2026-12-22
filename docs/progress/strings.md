# The ported string classes, removed (lane str1, branch rust-str1, 2026-12)

`ee_base::ustring::UString` and `UWideString` were ports of the original's two string classes: a boxed record or null,
with a buffer, a length and a capacity whose growth rules were kept. They are gone, with their storage (`handle.rs`,
`record.rs`, `wide.rs`). A text is now one of these:

| The text | Its type | Where |
|---|---|---|
| Bytes nothing guarantees to be UTF-8: file names and paths of the game's file system, archive member names, names from tables, resources and saves | `ee_base::ustring::ByteText` (a `Vec<u8>` that ends at its source's first NUL; reads as `&[u8]`) | `fs/` specs, archives and the startup paths; class and civilization names, reason texts; the map type and generator texts of `gamecpp` |
| Text that is shown, saved or sent and that the original held as `UWideString` | `ee_sim::wide_text::WideText` (it existed; null stays a state of its own) | the game options, player names, the save header, the server's and preferences' texts |
| Valid text made in Rust | `String` | a rasterizer's name |
| A text that is only read | `&[u8]` | the parameters of the file system and archive functions |

The searches, splits and comparisons (`find`, `find_backwards`, `tokenize`, `nested_tokenize`, `compare`) stay as
functions over byte slices in `ustring/mod.rs`, the saved form in `ustring/fileio.rs` (`load_text`, `load_wide_text`,
`save_wide_text`), the startup paths in `ustring/startup.rs`.

`Path`/`PathBuf` is not used for the game's paths: they hold `\` separators and Windows-1252 or UTF-8 bytes on every
platform, are compared by the game's own case folding, and `plat_core` translates them at the system call.

## Counts

Lines with `UString` or `UWideString` as a word in `crates/*.rs`:
`git grep -hE '\bU(Wide)?String\b' <commit> -- 'crates/*.rs' | wc -l`; "code" leaves out the lines that are only a
comment (`grep -vcE '^\s*//'`).

| | base `6fbcf56c75` | now |
|---|---|---|
| lines | 556 | 201 |
| of them code | 263 | 11 |
| files | 125 | 86 |
| `ee_base/src/ustring`: lines (code) | 115 (48) | 8 (0) |
| `ee_base/src/fs`: lines (code) | 99 (82) | 5 (0) |
| `ee_game/src/gamecpp`: lines (code) | 100 (65) | 14 (0) |
| `ee_game/src/ui_host`: lines (code) | 51 (1) | 49 (0) |
| `ee_sim/src/units`: lines (code) | 29 (20) | 6 (1) |

The code lines left are 11 golden or checksum texts (`"UWideString ("` starts a description in the synchronization
checksums, `"UString dtor ..."` a line of the screen objects' trace). They are data and must stay as they are.

## Traps

- **Null and empty differ, for `WideText` only.** A null one ignores writes and saves nothing; an empty one saves five
  bytes. `WideText::default()` is null while the old `UWideString::default()` was empty, so the records that hold one
  (`GameOptionsM`, `GameOptionsPlayerM`, `Names`, `HeaderPart`) have a written-out `Default` with `WideText::new()`.
  No derived `Default` may replace it. No narrow text was null in use, so `ByteText` has no such state: a missing text
  is an `Option`.
- **A stored length of 0.** The narrow class read nothing more; the wide one asked its file for 0 bytes, which fails at
  the end of a file. `load_text` and `load_wide_text` keep the difference. What they write is the same.
- **Appending never grew a narrow string.** A default one kept 255 bytes. Two places showed it:
  - The save header's list of player names is cut at 255 bytes, possibly inside a character. Saves hold that, so
    `player_names_text` cuts explicitly; `the_saved_player_names_stop_at_255_bytes` pins it.
  - Paths built by appending lost what did not fit. They no longer do (below).
- **An index past the text.** `GetIndexedSubstring` counts characters and wraps. `indexed_bytes` in `wstr.rs` stops at
  the text's ends; its test holds the results the class gave.
- **The checksum weighs bytes but counts characters.** `WideText::checksum` sums as many bytes as the text has
  characters, each signed. Its test holds values from the original's trace, invalid bytes among them.
- **Case changes keep the length.** `ByteText::change_case` skips a character whose other case is longer or shorter
  (U+0130, U+017F), as the class did.

## What behaves differently

Save bytes, network bytes and golden files are unchanged. These cases differ, none of them from valid game data:

- A directory of 255 bytes or more keeps its end and its backslash instead of losing them. The file system's own limit
  on a whole path (260) still applies.
- `name_from_file` (the editor's name of a file) of a name of one or two bytes gives an empty name; the old index
  wrapped and kept the whole name. An empty file name leaves the target as it was.
- A stored length of 0xffffffff fails after one read of 64 KiB instead of before it. The result (an error, an empty
  text) is the same.

## Tests

- `golden_store.txt`, `golden_wide.txt` and `golden_us.txt`, the traces of the original classes, are unchanged.
  `golden_us.txt` is replayed as before. The other two were replayed over the classes' records, member by member;
  `golden_texts.rs` now runs again only the lines that work on text alone (loads, saves, assignments, appends,
  comparisons, searches, splits) and takes a string's text from its last printed state. It asserts that each kind of
  call ran at least 20 times.
- **This is less coverage than before.** The lines on capacities, copies into a buffer at an offset, inserts, `Export`
  and `Import` are not checked any more: the code they checked is gone.
- The file spec's trace (`fs/golden_spec.txt`, unchanged) printed the capacities of its three strings, always 256. The
  replay skips that column.
- `build/clang/layout.json`'s size check of the two classes went with them.
- Pinned before their writers were converted: the saved player names, the start of the save header
  (`the_header_starts_with_its_texts_and_version`), the narrow class's file form (against the class itself, then as
  literals once it was gone).

## What remains

- Comments that quote the original C++ (`UString::Find`, `EEShimOut(out, UWideString(...))`), most of them in
  `ee_game/src/ui_host/str_direct.rs` and `editor/es_direct.rs`. They name the original's classes, not Rust types.
- `gamecpp/wstr.rs` still hands `WideText`s and `ByteText`s around by address (`P`). The texts are the new types; the
  addresses are the pointer lanes' work.
- `codec/encryption.rs` still models the 256-byte buffer: it decides what an encrypted password looks like.
- `ByteText` (never null) and `WideText` (may be null) could become one type once no record needs a null text.
