# Typed operations in the civilization builder and the scenario editor

Round of December 21, 2026, on `rust-ops1` from `5ddfb5eebf`. The screens in `crates/ee_game/src/civilization` and `crates/ee_game/src/editor` called their hosts with an operation number, word handles and in/out arrays. The hosts in the table below now have named methods with typed arguments and return values. The model is [typed interfaces](typed-interfaces.md).

## What changed

| Host | Now |
| --- | --- |
| Civilization builder and its file actions | named methods; no numbered call left |
| Civilization choice form | `CivChoiceHost` |
| Editor events, pages and actions | the events call the pages directly; `SeHost`, `EditorAction` |
| Main form | `EditorFormHost`, `TabHost` |
| Trigger tab and its pages | `TriggerHost`, `TriggerPageHost`, `PageEvent` |
| Area page | `AreaHost` |
| Object page | `ObjectHost` |
| Players tab, technologies and civilization files | `PlayersHost`, `CivHost`, `Rule`, `PlayerJob`, `UnitLimits` |
| Units tab | `UnitHost`, `UnitTool`, `BuildTool`, `PlaceChoice`, `MouseButtons` |
| Load thread and trigger text files | `LoadJob`, `LoadHost`, `TextHost` |

- The live hosts used to answer an operation by composing a second list of numbered statements. Those layers are deleted, not renamed.
- Golden files are unchanged. Where a golden test records the numeric event stream, the test's own host translates each call into the old numbers (`scenario_editor/captured.rs`, `editor_form/tests.rs`).
- The world trace (`ui_host/sgvw.rs`) writes the same numbers and arguments as before. `editor_world::traced` and the `Traced` trait turn a typed call and its result into them.
- Tests that only pinned the order of numbered statements inside a deleted layer went with it. The decisions they covered moved into plain functions with their own tests: placement permissions, wall preview tiles, drag edges, technology filters.

## Behaviour

Apart from the crash below, play, saves and the scripted editor's output are the same. Two cases that the shipped data does not reach differ: when the exit question (string 10014) or the music entry's name (string 20009) is missing from a language, the editor shows an empty text. Before, it showed whatever text was in the buffer.

Exporting or importing trigger text on the Instructions page crashed with `editor text session`: the queued action did not pass on the world it runs in. `7a4583ccb0` fixes this.

## Census

`python -I tools/port/unsafe_census.py --json FILE` on the base and on this branch. The counts are text matches and include tests.

| Pattern in `ee_game` | Before | After |
| --- | ---: | ---: |
| Integer dispatch (`crust_int_dispatch`) | 529 | 382 |
| Three or more plain integer parameters (`crust_untyped_fns`) | 313 | 258 |
| Functions with raw pointer parameters | 16 | 14 |
| C-style function names | 159 | 157 |
| C type mentions | 190 | 175 |

| Folder | Integer dispatch | Plain integer parameters | Lines |
| --- | ---: | ---: | ---: |
| `civilization` | 43 to 3 | 19 to 0 | 7,170 to 6,219 |
| `editor` | 170 to 47 | 70 to 30 | 40,466 to 35,892 |

The matches left in `civilization` are a test helper and the answer to a file question, whose number the menu's `Question::Civilization` carries.

## What remains

One group is left, and it has to move together: the queued editor actions. They are the actions that build, move and delete units, paint terrain, make maps and place walls and gates.

- `editor_whole.rs` (`SewHost::op`), `editor_place.rs` (`SepHost::sep`) and `editor_actions.rs` (`SeuHost::op`) are the numbered traits.
- `editor_seax.rs`, `editor_seax_native.rs`, `editor_seax_more.rs`, `editor_seax_ffi.rs` and `editor_tech.rs::seax` answer them by composing a second list of statements, offset by `EE_SCREENS_SEAX_SEW`, `_SEP` and `_SEU`.
- The last statements are answered in `gamecpp/editor_actions_host.rs`, outside the editor folder.

About 5,800 lines. Start with `SepHost`: its ghosts, boarding and unit flags become small structs. Then `SeuHost`, then `SewHost`; delete the statement list with the last one. `tools/sim_editor/script.txt` runs placement, moves, walls, gates, deletion, painting and map creation, so it can check each step.

Smaller leftovers in the editor:

- `EditorForm::screen_event` still takes a screen code.
- Units, players and classes are still word handles in the typed methods.
- The load thread holds the world's write lock during its 1 ms sleep, as it did before.

## Validation

`tools/sim_editor.py` ran in a release `EE-SIM.exe` against the open data tree.

- Against the committed `expected.txt` it fails, with or without this work. The save header is newer than the reference, so the digests of the saved chunks differ, and one slider's maximum is 5,000 instead of 1,200. The reference was not changed.
- Against the output of a build without this work (`rust-docs1`, built at 21:39 on December 21), it passes: all 9,358 lines are equal. The comparison ran twice, on `23d00b41a0` and on `76194087f7`.
- A script of its own that types a file name and presses Export Text panics in the build without this work and finishes on `76194087f7`. Import was not run in the game.
