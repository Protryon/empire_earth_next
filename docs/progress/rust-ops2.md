# Numbered operations in the menus, HUD and input (rust-ops2)

Started 2026-12-22 from `183c9ea6aa`. The area is `crates/ee_game/src/{menu,hud,ui_runtime,commands,input,lobby}`.
`editor/` and `civilization/` belong to `rust-ops1`.

## The pattern

A screen asked its host through one generic call: `op(CODE, a, b, c)`, with an integer constant as the code, `i64` or
`u32` arguments and an `i64` answer. The live host passed the code down a chain of functions that each answered some
codes and returned `None` for the rest; the last one answered 0. So a code nobody answered, a swapped pair of
arguments or an ignored slot was never an error.

The replacement is a method per operation on the host trait, with typed arguments and answers. The live host has one
body per method. A missing operation is now a compile error.

## Rules used here

- Constants that name data stay: control and form ids, string ids, sounds, message and event codes, key codes, bit
  masks of records, saved values.
- A recorded trace names its operations by the original numbers. The number then belongs to the test: an `enum Op`
  with explicit values beside the replay, never a constant the game sees.
- Handles keep the type they had (`i64`, `usize`, 0 for none). Typed handles are wave 2 of
  [modernization-passes.md](modernization-passes.md).
- The recording layer `ui_host::game_cpp` (`Cpp`, `Fake`, `Ffi`) stays. It has a named function per call already.

## Families

Counted with
`grep -rnE 'const EE_[A-Z0-9_]+: *(u32|i32)' crates/ee_game/src/{menu,hud,ui_runtime,commands,input,lobby} | wc -l`:
1,819 at the base.

| Family | Host | Operations | State |
|---|---|---|---|
| Cursor | `input::cursor::CursorHost` | 42 | done (pilot) |
| Main panel group | `hud::main_group::GroupHost` | 41 and 4 box calls | done |
| Main form, mouse modes, command buttons | `FormHost`, `ButtonHost` (one numbering, shared) | 146 + 35 + 73 | next |
| Status box | `hud::status_box` | 43 | |
| UI game and UI thread | `ui_game`, `ui_thread` | 85 + 72 | |
| UI manager | `ui_manager` | 24 | |
| Game actions | `commands::game_actions`, `game_actions_host` | 30 + 56 + 26 | |
| Menu forms | `Form::op` in `menu/menus_ffi.rs`, with the `text` and `put_text` keys | about 150 | |
| Lobby form | `LobbyCall` (already typed), its `form_fields` encoding into `Form::op` | 21 | with the menu forms |
| Main game events, minimap, selection | `main_game`, `mini_map`, `select_units` | about 70 | |
| Test-only traces | `portrait/replay.rs`, `icon_bar/replay.rs`, `main_game/replay.rs`, `upgrade/golden.rs`, `hud_ctl/reference.rs`, `post_game/legacy.rs`, `ui_manager/legacy.rs`, `command_units/replay.rs`, `queue/golden.rs` | about 250 | to `enum Op` in the test |

## Operations asked but never answered

Every production use of an operation constant was checked against the production match arms (2026-12-22, a script over
the sources, then by hand). None is unanswered: the ones without a plain arm are matched as tuples
(`hud/status_button.rs`) or before the numeric encoding (`LobbyCall::FormVisible`).

## Test changes

- Cursor: `cursor_calls.rs` and `hud_direct::cursor` had their own tests. They are now one set in
  `input/cursor_calls.rs`, beside the live host they test. (They first went to `cursor_ffi.rs`, which test builds leave
  out, so for one commit none of the five ran.) Two assertions are gone, because they can no longer be written: an
  unknown code answers `None`, and a function passes another function's code on.
- Main panel group: the same kind of assertion went from the tests of `hud_views`, `hud_direct` and `main_group_calls`,
  and with them two that checked the dispatch of a single direct call (the icon bar, the queued status box).
- Both golden files are unchanged and still compared in full.
- `ee_game`'s unit tests: 2,461 at the base and 2,460 now, not counting 3 ignored ones. The two slices removed six tests
  and wrote five. The gate does not notice a test that stops running, so each slice compares this number.

A module under `#[cfg(not(test))]` (most `*_ffi.rs` files) takes its tests out of the build with it. A family's live host
therefore goes into a module that test builds compile, and only the entry points that need the running game stay behind
the `cfg`.
