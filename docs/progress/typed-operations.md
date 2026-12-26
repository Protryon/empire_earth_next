# Typed operations in the civilization builder, the scenario editor and the HUD

Two rounds: December 21, 2026, on `rust-ops1` from `5ddfb5eebf` (the civilization builder and most of the editor), and December 22 on `rust-ops2` from `6fbcf56c75` (the queued editor actions and part of the HUD). The [second round](#second-round-queued-editor-actions-and-the-hud) has its own section, with what is left. The screens in `crates/ee_game/src/civilization` and `crates/ee_game/src/editor` called their hosts with an operation number, word handles and in/out arrays. The hosts in the table below now have named methods with typed arguments and return values. The model is [typed interfaces](typed-interfaces.md).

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
- The world trace (`ui_host/sgvw.rs`) wrote the same numbers and arguments as before. `editor_world::traced` and the `Traced` trait turn a typed call and its result into them. Since the [sixth round](#sixth-round-the-menus-and-what-the-screens-read) it writes names for the screens' reads.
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

## What the first round left

The queued editor actions; the second round typed them. Smaller leftovers in the editor:

- `EditorForm::screen_event` still takes a screen code.
- Units, players and classes are still word handles in some of the typed methods.
- The load thread holds the world's write lock during its 1 ms sleep, as it did before.

## Validation of the first round

`tools/sim_editor.py` ran in a release `EE-SIM.exe` against the open data tree.

- Against the committed `expected.txt` it fails, with or without this work. The save header is newer than the reference, so the digests of the saved chunks differ, and one slider's maximum is 5,000 instead of 1,200. The reference was not changed.
- Against the output of a build without this work (`rust-docs1`, built at 21:39 on December 21), it passes: all 9,358 lines are equal. The comparison ran twice, on `23d00b41a0` and on `76194087f7`.
- A script of its own that types a file name and presses Export Text panics in the build without this work and finishes on `76194087f7`. Import was not run in the game.

## Second round: queued editor actions and the HUD

| Host | Now |
| --- | --- |
| Unit placement, moves, boarding, walls and gates (`SepHost`) | `PlacementHost` |
| Clicks, lassos, deletions and paints (`SeuHost`) | `SelectionHost`, the paint host |
| Whole actions and new maps (`SewHost`) | `ActionHost`, `MapPlayer`, `RandomMapPlan` |
| Status box (`BoxHost`) | `StatusBoxHost`, `BoxControl`, `BoxBar`, `BoxText`, `IconCount` |
| Command buttons (`ButtonHost`) | named methods, `Trade`, `ButtonMessage`, `HelpText`, `ButtonLook` |
| Command panel of the selected unit (`GroupHost`) | named methods, `PanelUnit`, `UnitTraits`, `Behavior`, `HotKeyStep`, `BuildQueue` |
| Cursor over the main view (`CursorHost`, 42 operations) | named methods, `FirstUnit`, `TargetOwner`, `Conversion` |
| Main form, mouse modes and chat (`FormHost`, 186 operations and 19 fields) | `StatusHost`, `FormHost`, `MouseHost`, `ChatHost`, `MouseMode`, `KeyboardMode`, `AirportCommand` |

- The statement list `editor_seax*.rs` is deleted, and `gamecpp/editor_actions_host.rs` no longer answers numbers.
- The golden files are unchanged. Each golden test has a private `Numbered` trait that turns the typed calls back into the numbers in its file.

The cursor was done on another branch of the same name, from `183c9ea6aa`. Its live host and that host's tests are in `input/cursor_calls.rs`, which replaces `hud_direct::cursor`. `input/cursor_ffi.rs` keeps the entry point.

- Constants that name data stay: control and form ids, string ids, sounds, message and event codes, key codes, bit masks, saved values.
- Two assertions of the cursor's tests are gone, because they can no longer be written: an unknown code answers `None`, and a function passes another function's code on.

The main form, the mouse modes, the chat and one function of the command buttons shared one trait and one numbering, so they changed in one commit. `main_form_calls.rs` answers for all of them; `main_form_ffi.rs` keeps the entry points. The old numbers are only in `hud/main_form/golden.rs`, a test module, which turns the typed calls back into them for the recorded traces. Every old match arm was compared with its method by hand. No argument was swapped or lost.

The recorded traces never ask for these, so only the scripted tests cover them:

- the mouse and mode read, the key read and the cinematic's four actions (184 to 186);
- whether the first selected unit is a caster;
- reads of the fields 11, 13, 14, 16 and 18, and writes of the wall's state (6). The game did neither, so the wall's write and the reads of the building's technology and the tooltip's shadow are gone.

Behaviour of the main form, where it can differ: a string that a language lacks leaves the last text in place, as before. A read of a form that is gone gives the default value.

A module under `#[cfg(not(test))]` (most `*_ffi.rs` files) takes its tests out of the build with it, and the gate does not notice. The cursor's five tests did not run for one commit because of this. So put a live host and its tests in a module that test builds compile, keep only the entry points that need the running game behind the `cfg`, and compare the number of tests before and after. Two older tests are still dead this way: in `menu/debug_sound_ffi.rs` and `campaign_host.rs`.

Behaviour, where it can differ:

- Deleting a unit that is already gone does nothing. It used to stop the game.
- The status box ignores an icon number past the ninth. It used to fall onto the labels' numbers. No shipped unit has that many icons.
- The command panel looks up its group once, when a refresh starts, and does nothing without one. Before, each operation looked it up. Nothing a refresh calls replaces the group.

### What remains

These hosts still dispatch on a number. Take them in this order:

1. Done on `rust-ops3`: the events of the main game form. See the [fourth round](#fourth-round-the-main-games-events).
2. Done: the main form, the mouse modes and the chat.
3. `hud_views::ui_message_manager`, `ui_game`, `select_units` and `command_units`. Their callers are in `ui_runtime` and `ui_host`.
4. Done on `rust-ops3`: the game's actions. See the [third round](#third-round-the-games-actions).

The other matches in `hud` are the golden tests' own numbered hosts. They stay as long as the golden files do.

### Counts

`grep -rnE 'op: (u32|i32|usize)' FOLDER | wc -l` in `crates/ee_game/src`. The editor's 16 are test hosts and names such as `top:`.

| Folder | Base | Now |
| --- | ---: | ---: |
| `editor` | 46 | 16 |
| `gamecpp/editor*` | 1 | 0 |
| `hud` | 92 | 56 |
| `commands` | 12 | 12 |

The census patterns, base `6fbcf56c75` to this branch:

In the `ee_game` census, integer dispatch went from 381 to 326 and untyped functions from 258 to 228.

### Validation

- On `f63feef965`: clippy without warnings, the unsafe ratchet passes, and `tools/sim_editor.py` gives the base build's output byte for byte (9,358 lines).
- On `7d750b1dc3`: all `ee_game` and `ee_sim` tests pass. They were not repeated after the last two small commits.
- Not run on the branch: game builds, the gates, the oracle and the render comparison. The simulator script does not cover the HUD, so the selection panel, the command buttons and losing the selection need a live look.

## Third round: the game's actions

December 22, on `rust-ops3` from `2e1867c3c2`. `Ga` (`commands/game_actions.rs`) runs the queued and immediate actions: clicks and orders, calamities, the camera, the session, a few editor actions and the edge scroll. It asked its host with a number, eight integer slots and eight float slots. `game_actions_ffi.rs` answered a part and passed the rest to a second numbered layer in `game_actions_host.rs`.

| Now | What |
| --- | --- |
| `SelectHost`, `OrderHost`, `CalamityHost`, `ViewHost`, `SessionHost`, `EditorHost` | named methods on typed handles, tiles and points; `GaHost` is all of them |
| `Click`, `CastAt`, `PointedTile`, `GameSave`, `Volumes`, `ClientState` | arguments and answers that were packed into the slots |
| `ActionValue` | a member of an action's message: an integer, a float or a point |
| `Promotion`, `mute`, `write_memory_file`, `migration_player` | the decisions of the deleted layer, as plain functions with tests |

- The second layer is deleted. The message kinds stay numbers on the wire (`EEMessageID`).
- `golden_game_actions` is unchanged. `game_actions_numbers.rs`, a test module, turns the typed calls back into its numbers.
- The host never read some slots. The calls no longer have them, and the golden reader drops them (`read_arguments`, each with its reason): the lobby's rejoin and firewall answers, the new client's flag, the "is it the complex unit" flag, what a tile or selection held before the call, and the class of a calamity's world point.

Behaviour is meant to be the same in every case.

## Fourth round: the main game's events

December 22, on `rust-ops3`. `MainGameHost` (`hud/main_game.rs`) has a method for each thing an event reads or does. `MainGameActions` is part of it. `RallyTimer`, `SpeedEntry`, `QuickSave`, `Behavior` and `MainGameMessage` replace the numbers in its arguments.

- The live host (`main_game_ffi.rs`) calls the HUD model, the form's record and the messages directly. The main game's cases in `hud_direct`, `hud_sends::screens`, `ui_direct`, `ui_objects_ffi`, `game_texts` and `texts_calls` are gone, and so is `ui_direct::screens`.
- The reads of the shared view kept their numbers (`Form::view`) until the [sixth round](#sixth-round-the-menus-and-what-the-screens-read).
- The event codes stay: controls and hot keys of every screen carry them.
- `golden_main_game.txt` is unchanged. `main_game/replay.rs` turns the typed calls back into its numbers, also for the camera and lag tests.
- Two calls did nothing and are gone: the form's own refresh, and the open event hung on the options menu, which runs its open event itself. The golden test skips their lines (`refreshform`, `openevent 28`).

The count of numbered operations (the `grep` under [Counts](#counts)) went from 75 to 71 in `hud` in this round, and from 12 to 11 in `commands` in the third.

### Validation of the third and fourth rounds

- The gate (`rust_build.py gate`) and the unsafe ratchet against `2e1867c3c2` pass on both.
- Third round, on `5e2c0ed906`: the oracle's seeds 2 and 3 give the same decisions and the same checksums at all 3,086 ticks as a build without this work. How many of these actions an AI game uses was not measured.
- Not run: the game builds, `gates.sh`, save and load, and any live game. The HUD's hot keys, the behaviour and formation menus, quick save and load, and Escape need a live look.

## Fifth round: the UI thread

December 22, on `rust-ops2`. The numbered hosts of the window's events, the UI manager and the mini map are gone.

| Now | What |
| --- | --- |
| `WindowHost` (`ui_runtime/window_events.rs`) | what a window event asks: typed questions and answers. It needs no World |
| `ManagerHost`, `EditorHost` (`ui_runtime/ui_manager.rs`) | a method for each operation of the UI manager |
| `hud/mini_map.rs` | only the HUD's own events. The numbered mouse questions served the replay alone |

- The recorded traces are unchanged. Their numbers are in the replays: `window_events/tests.rs` and `mini_map/tests.rs`.
- Two window operations were never asked, and are gone: the sleep (16) and the translated key (25).
- Four messages of the UI thread had no sender, and are gone: 0x402, 0x431, 0x440 and 0x441.
- The debug sound panel's test had never run: its file was left out of test builds. It runs now.

### Two fixes

- **Screenshots.** F9 and the cinematic screenshot hung the game for good. The UI thread waited for the picture with the World held, and the graphics thread needs the World to draw it. The wait is now an arm of `ui_game::dispatch_queued`, with the World released. Only posting the picture, without a wait, is no way out: the next command can pause the graphics thread with the World held, while the picture still waits for the World.
- **Mini map flare.** A flare on the mini map landed at the clicked tile only at 800 x 600. At 1024 x 768 it was 1.28 times too far from the map's corner. The original has the same mistake.

### Seen in a live game, not looked into

- In the gate mode the units and buildings under the pointer have a green tint.
- Under the software Vulkan driver (lavapipe) the picture froze twice while the game went on. In both stack dumps all of the driver's threads but one wait in `pthread_barrier_wait` for the last one, which is still running generated shader code. A run with `graphics.texture_filtering=1` did not freeze. That the filtering is the cause is not proven. The dumps are on the machine that ran it: `.dev/worktree/rust-ops2/build/live/run1/hang_threads.txt` and `stall2_threads.txt`.

### Counts

The game's `EE_*` number constants in `menu`, `hud`, `ui_runtime`, `commands`, `input` and `lobby` (`git grep -hE 'const EE_[A-Z0-9_]+: *(u32|i32)'`) went from 1,292 to 1,256. The `#[test]` lines of `ee_game` went from 2,448 to 2,452.

## Sixth round: the menus and what the screens read

December 22, on `rust-ops2`. No live host in `menu`, `hud`, `ui_runtime` or `input` takes an operation number any more.

| Now | What |
| --- | --- |
| A typed host for each of the options menu, the diplomacy form, the post-game summary, the load and save screens, the campaign and scenario intro screens, the chat, the message box and the campaign editor | what each menu screen asks of the game |
| Named methods on the `ui_game` and thread message hosts | game starts, session messages and waits of the UI thread |
| `ui_host/game_view.rs` | what every screen reads of the game: one function for each question, called directly. The menus' numbered `Form` calls (`menu/toolkit.rs`) and `game_view_calls.rs` are gone |
| `ButtonTest`, `ButtonIcon`, `PanelAction` (`hud/command_panel.rs`) | the command panel's button kinds and what a click does |
| `EeScreensHotKeyUnit` | the hot keys' facts about a unit are `bool`, `f32` and `Option`, not integers |
| `cu_direct::point_at`, `selection_center`, `ground` | ground picks answer an `Option`. The static that held the last pick is gone; the gesture keeps its last target itself |

- The recorded traces are unchanged, except that `tools/sgvw/*.txt` now name the screens' reads. A script renamed them; the values were not touched.
- The old numbers are left only in test modules: `replay.rs`, `reference.rs`, `legacy.rs` and `golden.rs`.
- Numbers that are data stay: event codes, control, string and sound ids, key codes, pointer ids and the codes of posted messages.

### Tests that went

`ee_game` has fewer `#[test]` lines than before. Three groups went, each with the code it tested:

- the message box's old form host, which only its tests used;
- the menus' numbered `Form` (`toolkit_tests.rs`), whose two tests of real decisions moved to `iced_ui/mod_tests.rs`;
- numbered adapters that only tests called, in the unit selection, the command panel and the texts.

The reads of the game got tests of their own (`game_view_tests.rs`, `game_view_golden.rs`).

### Screenshots without the interface

Shift, Control and Alt with F9 take a picture without the interface: the screen, or the whole map. Since iced draws the interface into each frame, those pictures showed it, and a map had the top bar in every tile. The live run of the fifth round's fix showed it; before that fix these keys hung the game. The capture now carries whether it shows the interface to the frames drawn for it. Without the interface the game's view fills the window for that one picture and then goes back; otherwise the place of the bars would show an older frame.

### Statics

- The form states of the menus, the settings, the load and save screens, the options menu, the scenario screens and the camera's grab scroll were process-wide locks. Every caller was traced to the UI thread, so they are thread locals now, borrowed for one read or write.
- The mini map's edges belong to its layout (`rts::minimap::Layout`), with the transformation of the same layout. They had a static of their own and were read one edge at a time, by number.

- The chat log, the percentage of the running load and the volumes from before the window was minimised belong to the World cell's UI registration (`UiRegistration`).
- The scenario's introduction is one value, `menu/scenario_intro.rs`, owned by the screens' mailbox. It was a table under a number, reached through 23 one-line calls.
- A save waiting for its overwrite question is handed on as a value (`SaveLoadHost::Save`).
- The scenario editor's wall and gate tools belong to its Units tab, and the HUD's actions to the HUD's record.
- The campaign editor's model is the UI thread's.

`python3 -I tools/port/game_statics.py`, locks: `menu` from 9 to 0, `input` from 4 to 2, `hud` from 1 to 0, `ui_runtime` 5.

The seven that were left then are tables looked up by a key or a number from more than one place. Each is held for one lookup or change, and no callback runs inside:

| Static | What |
| --- | --- |
| `LIVE`, `HOT_KEYS` (`input/hotkeyobj.rs`) | the hot keys by key, and by their row in the database |
| `EVENTS` (`ui_runtime/game_event.rs`) | the events that hot keys and queued messages name |
| `FORMS`, `STATE` (`ui_runtime/world_form.rs`, `world_stack.rs`) | the HUD and the editor by key, and which of them are open. The graphics thread reads both |
| `UI`, `MANAGER` (`ui_runtime/ui_objects.rs`) | the live interface and its manager. Any thread posts to them |

### Counts

The `EE_*` constants, counted as in the fifth round: from 1,256 to 890.

## Seventh round: events and buttons with names

December 23, on `rust-ops2`.

- An event is an object that its holders share: `UiEvent` (`ui_runtime/game_event.rs`). A hot key or a queued message used to hold a number, and the `EVENTS` table counted who still needed it. The table is gone.
- What the main game's, the camera's and the hot keys' events do is in enums: `MainGameEvent`, `CameraEvent` and `Shortcut`, joined by `ScreenEvent`. Only the live tests' `screenevent` command still names one by number (`MainGameEvent::from_number`).
- A command button names its command (`Command`), and the main form its mouse mode (`MouseMode`).
- Nothing sent the debug event that loaded a unit's data, so it is gone.

The locks of `ui_runtime` went from 5 to 4. The six tables that are left (`LIVE`, `HOT_KEYS`, `FORMS`, `STATE`, `UI`, `MANAGER`) all change while the game runs, so they cannot be built once at the start and handed down.

The `EE_*` constants went from 885 to 821 (`7b5928825a` to this round).

## Eighth round: modes, controls and pointer shapes

December 23, on `rust-ops2-codes`.

- The pointer's shapes, the HUD's modes and bars and the main form's controls (`iced_ui::hud::Control`) have names. The control numbers of forms that no longer exist are gone.
- The unit hack is removed in a commit of its own, the last of the branch, so that it can be left out. The commit says why it could never place a unit.
- `ee_game` has 1,382 lines with `const EE_` instead of 1,414 (`2f7977d870` to this round, unit hack removed).

The iced tour's box selections waited for a tick that a halted simulation never reaches, since `562dbecea1`. `c56c6b1f90` fixes that in the harness.

### The tour's pictures against the frozen ones

The iced tour of build `00ea0aa488` passed (26 forms, 88 clicks). It ran on Linux with a software renderer (llvmpipe). This compares its pictures with the frozen iced captures in `tests/iced_references`, with the gate's own functions, regions and tolerance. It is not the gate: there was no run with blank glyphs. The frozen pictures are not touched.

29 of the 70 pictures are over a drift limit (0.1 % for what is not text, 0.2 % for text). On December 18 the gate on Windows had two of these 70, `diplomacy` and `editor-terrain-tab` ([the investigation](iced-r4-investigation.md)). A picture can have several causes. Sizes are in pixels that differ, places are x 0-1023, y 0-767. Commits are named from reading them and the pictures: nothing was rebuilt without them.

**Changed on purpose**

| Pictures | Difference | Commit |
| --- | --- | --- |
| `main-menu`, `single-player`, `campaign-picker`, `game-tools` | One button had the yellow focus colour and is white now: 1,179, 1,604, 1,579 and 1,672 | `57396d167a`, `3951dc8d5c` |
| `main-menu` | The tool tip is at the pointer, not at the bottom left: about 2,400 at each place | `06179182ec` |
| `settings-interface` | The Language list: 3,165 at x 368-656, y 464-528 | `032b2ca8d6` |
| `diplomacy` | The AI choice of a computer player: 2,526 at x 105-320, y 144-176 | `520b8dc671` |
| `editor-terrain-tab` | The terrain's pictures: 4,151 at x 576-656, y 640-720 and 1,273 at x 240-272. The original shows them, the frozen iced capture has empty squares | `e177705ef9` |
| `editor-hidden-ui` | The view's outline on the mini map is taller: 168 at x 912-960, y 640-688. Hiding the interface makes the view larger, and the ground in the picture equals that of `editor`. The frozen outline was still that of the trigger tab's smaller view | `88e0358008` |
| `load-game`, `scenario-picker`, `in-game-load`, `save-game`, `scenario-intro` and its three tabs, `custom-campaign`, `civ-choice`, `pause-menu` | Corners and edges of the frames, up to one pixel: 230 to 320 at each corner, no channel more than 65 apart | `2a3086b7a2` |

`2a3086b7a2` puts pictures on whole pixels, against gaps at sizes such as 2560x1440. At 1024x768 it has a price. A corner of the load screen's frame differed from the original in 4 pixels before and in 233 now. The unit pictures at the bottom left of the HUD moved in the same way (below the limit).

**Only the 3D ground**

| Pictures | Difference |
| --- | --- |
| `editor`, `editor-elevation-tab`, `editor-map-tab`, `editor-terrain-tab`, `editor-hidden-ui`, `editor-units-tab` | 104,603 to 136,779, the whole ground |
| `editor-triggers-tab`, `-areas`, `-conditions`, `-effects`, `-objects` | 69,847, the whole ground |
| `chat-input`; also part of `diplomacy` and `pause-menu` | about 1,250, 3,900 and less than 3,700: the ground around or behind the dialog |

The ground lies in the same place with the same textures. Single pixels differ, more of them in the distance, by at most 65. On December 18 the Windows gate had no differing pixel in five of these editor pictures. So it is either this machine's software renderer or a change of the renderer since then. The pictures here cannot tell which, a run of the gate on Windows can.

**Not intended, or not explained**

| Picture | Difference | What is known |
| --- | --- | --- |
| `diplomacy` | The HUD's texts shone through the panel: "Ancient Greece" (331, x 48-160, y 555-575), "+ 0" (33) and "5000/5000" (260, x 90-160, y 618-634) | A bug, fixed in `83097cac25`: all three places equal the frozen picture again. The HUD cut its texts only under dialogs with a form of the old toolkit, and diplomacy has had none since `49b2ae4a3f` |
| `diplomacy` | The Capitol's picture is red where the frozen one is green: 369 at x 36-58, y 594-638 | Not explained, low priority. The original's capture is red as well |

**From the run, not the game**

- The pointer stands where the harness last put it (851,728 after Hide UI, 240,672 in the game), not in the middle: about 300 at each place, and the button under it is highlighted (475). Alone this stays below the limits. Why the Windows run had it in the middle is not known.
- The version number in `main-menu`: 142.

**The population 5/1000 instead of 5/250** is a rule. `2259d7aa25` (December 21) raised `unit_limit_default` in `data/db/dbworld.csv` from 500 to 2,000 and the largest choice from 1,200 to 5,000. The limit is shared by the players, here two. It is below the limit in every picture of the HUD (290), and it is also why the editor's options page and the random map page show other numbers.

**Decided on December 23, 2026: the frames stay as they are now, and the frozen pictures are replaced.** The owner keeps the whole pixels of `2a3086b7a2`, with their price at 1024x768. The pictures in `tests/iced_references` are replaced after a run of the gate on Windows. A run from this machine cannot replace them: its software renderer may be what changes the 3D ground. Until then they stay as they are. For that run, the 29 pictures are:

- **19 differ on purpose**, by the first table: `main-menu`, `single-player`, `campaign-picker`, `game-tools`, `settings-interface`, `diplomacy`, `editor-terrain-tab`, `editor-hidden-ui`, and for the frames `load-game`, `scenario-picker`, `in-game-load`, `save-game`, `scenario-intro` and its three tabs, `custom-campaign`, `civ-choice` and `pause-menu`.
- **10 differ only in the 3D ground**: `editor`, `editor-elevation-tab`, `editor-map-tab`, `editor-units-tab`, `editor-triggers-tab`, `-areas`, `-conditions`, `-effects`, `-objects`, and `chat-input`. On Windows they should equal the frozen ones. If they do not, the renderer has changed, and the cause comes before the new picture.
- Four of the 19 have a different ground as well: `editor-terrain-tab`, `editor-hidden-ui`, `diplomacy` and `pause-menu`.
- `diplomacy` needs a look before it is replaced: the texts of the HUD must not shine through the panel any more (`83097cac25`), and its red Capitol is not explained.

## Ninth round: the scenario editor's keys

December 23, on `rust-editor-keys`.

| Was | Now |
| --- | --- |
| The editor form's 63 numbered slots, read and written with `get(slot)` and `set(slot)` | fields and methods of `EditorForm` |
| A page as 0 to 6 in four integer types | `EditorPage`. `from_index` is the one place that reads a number: a button's or a script's |
| A tab as the word of its group, 0 for none | `TabKey` (the form and the page), in an `Option` |
| A form as its word, 0 for the current editor | `FormKey`, in an `Option` where the current editor is meant |
| A unit as a raw handle, a player as a slot, -1 for none (Units tab, walls and gates) | `UnitHandle`, `SavedUnitId`, `PlayerId` |
| The Units tab's seven actions as numbers of a process-wide table | five fields of the tab; a click and a lasso need nothing kept |
| The unit under the mouse, in the Units tab and in the World | only `World::editor` |

- In `editor/`, parameters and fields named `form`, `shell`, `tab`, `group` or `unit` with a plain integer type went from 162 to 8.
- One test went with the slot table it read and wrote number by number. The test that released the seven actions by number now checks that closing the tab lets an open gesture go.
- On `rust-editor-players`: the Players tab (`PlayersHost`, `CivHost`), the load thread's jobs and the reset of all players take a `PlayerId`. The load thread's host answers with a `PlayerHandle`, and a job for a slot without a player does nothing.
- On the same branch: the queued load, the queued quick save and the form own the file action (`GameAction`). Four places that gave a hold back by its number are gone.
- On `rust-editor-classes`: the Units tab's list, the lasso and the terrain's ambient units name a unit class by its `ClassId`. A lasso over every class has none, where it had class 0.
- On the same branch: the palette and the load thread hold a `TerrainIndex`, and the numbers that stood for one are gone. The form owns its edge scroll. A new editor action (`sea_new`) belongs to its caller, who posts it, releases it or drops it.
- What is left in `editor/`: scenario records and quick numbers of the paint tools (terrain and texture ids as the tables store them), and unit handles where `ee_sim` or `gamecpp` take a number.

The Units tab ran live on `04ab73a31a`, with real button presses: placing, lasso, click selection, moving, turning, a wall, leaving the tab while placing, another player's unit and a second editor.

## Tenth round: the screens' events

December 23, on `rust-ops2-menus`, `rust-ops2-scen`, `rust-ops2-hud` and `rust-ops2-kinds`.

- A screen's event is a value of its screen's own enum, and `MenuEvent` (`menu/menu_event.rs`) holds any of them: the front menus, options, settings, chat, chat log, diplomacy, load and save, campaigns, scenario introduction, campaign editor, post-game summary and sound debug panel. A question keeps the event of each answer the same way. The macro `screen_events!` writes an enum with its numbers.
- The lobby still sends numbers (`MenuEvent::Numbered`). When it has an enum too, that variant and `From<u32>` can go. The numbers themselves stay at the edges: the live tests' commands, EE-SIM and the recorded cases.
- The interface builds its messages with the simulation's list of message kinds. It had its own copy of 37.
- The mouse cursor's unit kinds (`UnitKinds`), the main form's groups of controls (`ControlGroup`), its two menus over the unit's panel (`UnitMenu`), how hidden units show, the camera's zoom mode and a player's resources (`Resource`) have types.
- So do the settings' lists of values (`ValueList`), the slots a random map starts with (`StartSlot`), the summary's tab kept in the preferences and the sounds of the HUD's buttons (`EESoundID`).
- On `rust-ops2-screens`: the screen stack, the menus, load and save, the options and the HUD name the screen they open, close or ask about (`ScreenId`), not its form number. Numbers stay in the lobby's calls (`LobbyCall`), the civilization builder, EE-SIM, the live tests and the layout tables; `nav::model_backed` turns one into a screen, and no caller of the menus' models needs to ask whether a number has one.

The replay of the main form leaves out 26 of its 54 group cases and runs 28. They set groups 4 to 7, which no control of the form is in. The original set only 1 and 2, and neither the game's calls nor a save nor a message can set another. Where only the group before was such a number, a group the form has takes its place in the recording, in the two calls that name it: 4 of the group cases and 14 of the form's `Open`.

`const EE_` lines in `ee_game`: from 1,379 to 1,296 with the first branch, and from 1,270 (`landing-b17`) to 1,164 with the others.

## Eleventh round: players by their id

December 23, on `rust-ops2-next2`. The diplomacy form, the messages it sends and the restart of a scenario's world name a player by `PlayerId`, where they counted slots as `u32`. `opponents` gives the rows' players in order, in the form and in its picture, which each skipped the local player by hand. The lag status of the loading screen keeps its number: it is a 16-bit status, not a player.

## Twelfth round: the scenario's kinds and the editor's numbered constants

December 23, on `rust-editor-consts`.

| Was | Now |
| --- | --- |
| The types of conditions and effects, and the actions of an effect, as `EE_SCENARIO_*` numbers | the enums of `ee_sim::scenario::kinds`. A record keeps the number of its file, so a save writes back a number the game does not know; whatever acts on a record reads its enum |
| What a condition reads of a player, 0 to 61 | `PlayerValue` (a resource, a variable, a tribute sent or received, a statistic, ...) |
| The actions, categories and types of units that the effects test, as copies of their numbers | `EEUnitActionID`, `EEUnitCategory` and `ee_data::known::unit` |
| The computer players' variables as a list of writes by number | `AiWrite` (`scenario/aivar.rs`) |
| A record's text as an operation number | `SavedText` |
| The lists' built-in names, the text import's errors, a placement's answer | `ListText`, `TextError`, `Placement` |
| The editor's 22 events | `ScenarioEvent`, in `MenuEvent::Editor` |
| A row of a trigger's conditions or effects, its operator and its buttons as control numbers | `ClauseRow`, `ClauseEdit`, `StatementAction`. `from_control` and `from_combo` are the places that read a control's number |
| The pages of the triggers and the players, the Units tab's palettes, the operations of the recorded cases | `TriggerSubScreen`, `PlayerPage`, `UnitPalette`, `EditorOp` |
| About 200 copies of string numbers | `ee_base::string_ids` |

- A condition or effect with a number the game does not know keeps its own name in the editor's list. It took an unrelated string before.
- The tests that compared the copied numbers with the table went with the copies.
- Numbers that stay: single values with a name of their own (the sea's height, how many computer players a list shows, the version of the unit text), the coordinate `NO_TILE` that the files hold, and keys of `data/db` (the set of units no scenario object takes, the classes in `ee_data::known`).
- In the editor, the civilization builder and the scenario code, `const EE_` lines went from 755 to 16. Thirteen of the 16 belong to the screens' recorded cases.

## Thirteenth round: the civilization builder's forms

December 23, on `rust-civ-forms`.

| Was | Now |
| --- | --- |
| The builder's forms 7, 15, 16 and 17 as numbers | `BuilderForm`, asked of the screen on top (`BuilderForm::of_screen`) |
| Texts, labels and hidden controls in maps by (form, control) | fields of `CivBuilderForms`: the title, `ShownPoints`, the two typed texts, `OpenButtons` |
| `CivUiHost`, which answered the screen by form and control | `Snapshot::read` takes the model itself. `CivTexts` has the two questions left for the game |
| The screen's actions with a form and a control | with a `NameField`, a `FileDialog` or a `ScrollList` |
| A question's form beside it | `CivQuestion::Delete(FileDialog)`, `CivQuestion::Overwrite { file }` |
| Twelve calls on one file record of the whole process (`gU565518`) | `civilization/saved_file.rs`: whether a file is there, and a file written |
| Copies of string numbers | `ee_base::string_ids` |

- Two faults went with it (PORT_LEARNINGS.md): the points left that stayed hidden after the scenario editor's builder, and the overwrite question that could write over another file.
- The builder's "rename" button (control 197) is hidden by its table row and nothing shows it. The screen still draws it for the pictures of the tests.

## Fourteenth round: the editor's controls

December 23, on `rust-editor-consts` and `rust-editor-controls`.

| Was | Now |
| --- | --- |
| A unit's attributes and how an effect changes them, as numbers | the simulation's enums of attributes and `kinds`' amount modes |
| The lines of the editor's lists as text cut at `/` | typed lines. A name with a `/` in it no longer breaks its line |
| The controls of the Players, Instructions, Map, Terrain and Elevation tabs by their ids | fields, rows, sliders and check boxes of each tab (`MapRow`, `TerrainRow`, `ElevationRow`, `PlayerSlider`, `SliderField`, ...). A row's `id()` is the one place that knows its number |
| The 50 `CTL_*` numbers of the trigger pages | `TriggerField` and `TriggerSlider` in the pages' controls, messages and actions |

- The full pages for Map, Areas and Groups are gone with their three pictures: no player could open them. The tabs of the editor's main screen do their work.
- Control ids stay where they are keys: of `dbuicontrols` (places, fonts and texts), of the live tests' commands and of the scripted editor's steps with their recorded results.
- `rust_build.py gate` runs `iced_view_coverage.py --check`, so an enum of views that is renamed, or a view without an entry, stops the gate.

## Twelfth round: classes and units by their handles

December 23, on `rust-ops2-next3`. A command button names the class it makes by `ClassId`. The recording has -1 and 0 for "no class", and the buttons treated both alike (they asked for `> 0`), so both are `None` now.

`ui_host/ui14a_direct.rs` and `ui15a_direct.rs` pass units, classes and players as Options of their handles, where 0 was "none". Two places compare two absent things and keep their answer: `picked_owned_by_current` is true with neither a current player nor an owner, and the cursor's `target_owner` is the local player's under the same condition.

Eleven number forms had no caller left and are gone: `records::unit_handle_opt`, `unit_handle_opt_in`, `complex_of`, `complex_of_in`, `unit_player`, `unit_player_in`, `unit_class` and `uc_at_in`, `es_direct::current_player`, and the cursor's `target_handle` and `first_handle`. The twelve numbers `EE_SCREENS_CU_DO_*` and `EE_SCREENS_SU_DO_*` are gone too: the recorded cases use letters.

Still numbers: `records::player_at`, `map::local_player` and `map::world_unit` (the frame setup and the live tests' driver call them), the players of `mf_label_player_color` and `mf_wonder_print`, the gate placement's class, the tech tree and the media handles.

## Fifteenth round: the numbered constants of combat and tech

December 23, on `rust-paths1-consts`.

| Was | Now |
| --- | --- |
| The outcomes, sources and kinds in combat's recorded cases, as `EE_COMBAT_*` and `HR`/`SO`/`XR`/`XA` numbers | an enum for each. `plain_case!` (`combat/capture.rs`) turns a recorded number into its case |
| The triggers, actions and categories that combat compares, as copies of their numbers | `EEUnitTriggerID`, `EEUnitActionID`, `EEUnitCategory`, `EEUnitGoalKind` |
| A contagion's kind, targets and flags; a cast's targets | `FunctorKind`, `TargetKind` and `bool` |
| An area effect's kind, what it changes and whom it reaches | `EEAreaEffectKind`, `AreaModify`, `PlayerRelation` |
| A calamity's kind, in three lists of numbers | `EECalamityEnum` |
| Why a unit is disabled (0x0f, 0x10, 0x1a, 0x1c) and the area effect of a cloaked capitol (0x2e) | the rows of `dbcalamity` and `dbareaeffect` in `ee_data::known`, which `check` compares with the data |
| A technology's kind (3 repeatable, 4 a wonder, 5 a calamity, ...) and its effects' kinds | `EETechKind` and `EETechEffectKind`, asked with `kind()` |
| What a research answers: 0, 2 or 9 | `ResearchResult` |
| How the civilization files read: 0, 9 or 0x12 | `ee_base::fs::Result` |
| Copies of string numbers | `ee_base::string_ids` |

- `with_from_id!` (`ee_sim/src/numbered.rs`) writes an enum together with its `from_id`. A record of the data keeps its number, and a number that names no case is `None`: the code then does what it did for an unknown number. "No calamity" and "no area effect" are `None` too.
- Tests pin the numbers that a save, a message, a mod, a table or a capture holds: `the_recorded_cases_keep_their_numbers`, `the_area_effect_kinds_keep_their_numbers`, `the_calamities_keep_their_numbers`, `the_kinds_keep_their_numbers`, `the_results_keep_their_numbers` and `a_number_finds_its_case_or_none`.
- One old test case is gone: the parameters of a contagion of no kind, which cannot be written any more.
- Numbers that stay: single values with a name of their own (limits, times, bit masks, the coordinate off the map, "no technology"), the two animations and the unit set that the shots name, and the codes of the save files in `tech/nodes.rs`, which go with the save path's lane.
- The same numbers stand in `units/`, `cp/`, `ee_render` and `ee_game`: the categories in about 25 files, 0x1a and 0x1c for a unit in a spell in 9 places (`is_in_a_spell` answers it now), the kinds of technologies in 6.

```
git grep -hP '^\s*(pub(\([a-z: ]+\))? )?const \w+: *[ui](8|16|32|64|size) = ' <commit> -- \
    crates/ee_sim/src/combat crates/ee_sim/src/tech | grep -vc 'known::\|from_le_bytes'
```

It counts 300 before (`6fde770b08`) and 47 after.

## Sixteenth round: the lobby's options and slots

December 23, on `rust-lobby-consts`.

| Was | Now |
| --- | --- |
| An option of the lobby as a number from 0 to 18, in three tables (the messages, the form, the saved game) | `ee_sim::app::options_fields::LobbyOption`, whose `set` is the one place that writes an option |
| The value of a slot that a message or a redraw names, 0 to 6, and 8 for the whole row | `SlotField`, and `Option<SlotField>` for a redraw |
| What a slot holds, 0 to 4 | `PlayerKind`. The options keep the saved number: `EeAppOptionsPlayerFields::kind` reads it, and `Unknown` stands for the ones past the list |
| The rows of the setup: their type menus, the lines of a menu, the label's text, and pairs of 0 and 1 for a control and its label | `TypeMenu`, whose lines each name their kind, `SlotText`, `RowControl`, `Shown` |
| How an option shows, what the game is made from, the messages of the start check | `OptionRow`, `GameSource`, `StartProblem` |
| The loading screen's own copy of the kinds | `PlayerKind` |
| A rule by a table's number and an index | `LobbyRule` |
| Where a slot or the options are read, 0 to 3; the lock on the options, 0 to 3 | `LobbySource`; `OptionsLock` with a call to take it and one to let it go |
| A file to check as a text of its name and folder, and the answer 0 to 3 | `LobbyHost::check_file` and `LoadOutcome` |
| The lobby's 36 events, and the event on a control or on the load screen, 0 for none | `LobbyEvent` in `MenuEvent::Lobby`, and an `Option` of it. The boot question's two answers are a call |

- The numbers of `LobbyOption`, `SlotField` and `PlayerKind` are sent or saved. Tests pin them.
- `mLoadType` is still a number in the options and in `gamecpp`.
- The menus' events are given to the game by number (the live tests, the simulation driver), but only tests ask an event for its number now.
- Numbers that stay: the setup's control ids, which are keys of `dbuicontrols`, of the recording and of the live tests' commands; the string ids; and the recorded calls' numbers, which only tests have.

## Seventeenth round: names for the numbers of the forms and the HUD

December 23, on `rust-ops2-next4`. Numbered constants in `hud`, `menu`, `ui_runtime` and `input` that are not numbers of recorded cases: 375 before, 86 after.

| Was | Now |
| --- | --- |
| The controls of the settings, campaign editor, campaign, scenario intro, loading, save and diplomacy forms by their numbers | an enum for each form (`SettingsId`, `campaign_editor::Control`, `CampaignControl`, `IntroControl`, `splash::Control`, `FileList`, `diplomacy::Control`). `number()` and `from_number()` are where the model's rows and the fixture's commands meet them |
| 67 copies of text ids | `ee_base::string_ids` |
| 58 key numbers of the main form, the cinematic and the options menu | `KeyCode`. A hot key without a modifier has `None` |
| Copies of unit categories, families, improvements and world constants | `EEUnitCategory`, `EEUnitFamily`, `EEImprovementKind`, `EEWorldConstant` |
| The HUD's button numbers in two or three files | the constants of `iced_ui/hud.rs`; `Behavior::button` |

- No number that a mod, a key binding or the fixture's commands use has changed. `every_control_that_can_be_set_has_a_name` and `the_hot_keys_keep_their_scan_codes` hold the settings form and the main form's keys to that.
- Three tests that compared the HUD's copies with the headers went with the copies. The check of the control types stays.
- The 86 that are left are listed under "The constants that are left".

## Eighteenth round: ui_host's thread locals

`tools/port/game_statics.py` counted eight `thread_local!` blocks in `ui_host` with fifteen statics; one is left, the
recorder's thread number in `sgvw.rs`. `input` lost one block with two statics.

- **Results of the call that finds them.** The picked point, the tile's height, the line of view, the hot key's target
  and the two flags of a conversion lay in `scratch/geometry.rs` between two calls of one function. So did the campaign
  folders' search paths and file lists, and the debug sound panel's unit and sound.
- **The lobby form's state** has the chosen save's header and the random map's copy of the options.
- **The main menu's civilization** is made when it is read: nothing bought, every point to spend. Nothing else was ever
  written to it.
- **The orders given with Shift held** (airport, rally) are the main game form's. They used to outlive the game: a game
  left with such an order open made the next game's first airport or rally mode end at once.

`the_lobby_keeps_its_last_save` stood in a file that tests do not compile, so it had never run. It is in
`lobby_form.rs` now.

What is left in `menu`, `lobby`, `editor`, `iced_ui` and `input/camera_ffi.rs` is state of the UI thread kept by the
module that uses it, as the forms and the hot keys are since the interface step.

## Nineteenth round: what outlives a game

December 23, on `rust-ops2-next6`. All 31 `thread_local!` blocks that `game_statics.py` counts, read for one question:
does a value survive the end of a game, a load or the lobby, and is that meant? From reading the code; the three fixes
have tests.

| State | Lives | Meant |
| --- | --- | --- |
| The orders given with Shift (`input`, now in the main form) | outlived the game | No. Fixed in the eighteenth round, tested in this one |
| The settings' music (`menu/settings_form_ffi.rs` and its model) | silent in a game; the end of a game closed the form without the Cancel or OK that undoes it | No. Each opening starts with the form's music |
| The launch of a lobby game (`lobby_launch.rs`) | went on after the player left the lobby or its game room | No. Leaving gives it up, with its session and its relay |
| The settings' "opened in a game" | until the next opening is done | Yes. Nothing reads it while the form is closed or opening |
| The game a lobby launched (`lobby_launch.rs`) | until the lobby is back | Yes. It is how the player leaves that game |
| The lobby's shell | reset when the lobby opens and when it closes | Yes |
| The lobby form's chosen save, its random map options, the load type for Cancel | the program | Yes. Each is written before the step that reads it |
| The lobby form's menus and colours | written again when the form opens and shows a player | Yes |
| Options menu's Play Scenario, the save screen's "saved", the intro's sound, the campaign editor's model | reset by their screen's opening | Yes |
| The campaign screen's descriptions and first scenarios | read again at each opening; when a file does not load, the text says so and the last first scenario stays | Yes. The same file gave it |
| World forms, hot keys, scenario editors, camera grabs | end with their owner: the manager's reset, the form, the editor | Yes |
| The editor's technology lists | filled again for each editor | Yes |
| The db compiler's content (`db_text.rs`) | the program | Yes. Tables are read at the start, and a change of mods needs a restart |
| The lobby services, the archives, the iced runtime, the random stream of the interface, a thread's number | the program | Yes |
| Counters and guards of a call in progress (`sim_world.rs`, `gamecpp/mod.rs`, `net.rs`, `map_capture.rs`, `mods/running.rs`) | the call | Yes. A guard's drop ends them |
| `picker.rs`, `hud_views.rs`, `hotkeyobj_tests.rs`, `lobby_form/golden.rs`, `sed_run.rs` | tests and EE-SIM only | Yes |

The launch was the serious one. The player could leave the lobby or dissolve the game while the relay opened or the
players connected (up to 90 s). A launch whose game room was left went on at once. After Back it went on at the next
visit: it started the game he had left, or deleted the session of that moment when its time was up. A relay that opened
after he had left carried the next session, a single player's too.

`relay_host::install` is split for it: `open` on the launch's thread, `OpenRelay::install` on the user interface thread
when the launch goes on. `lan_game.py --leave-launch back|dissolve|tab|close` plays it.

### The constants that are left

44 in `hud`, `menu`, `ui_runtime` and `input`, without the numbers of recorded cases and tests.

| Constants | Number | Why they stay |
| --- | --- | --- |
| Limits and sizes: chat lines, icons of a bar, characters of a name, rows of a form, sound channels, events a call may run | 9 | They are amounts |
| Control numbers and places of rows: name boxes, the first row of the diplomacy form, the trades, the saved groups, the formations, the bars of the loading screen, the statistics' labels | 11 | Each stands beside the one function that turns it into a number of `dbuicontrols` |
| Columns of a table or a file: the statistics' series, the files of an intro, the slot of a key | 12 | They are indexes |
| Cells of a frame and colours of the mini map | 8 | Indexes into a picture and a palette |
| The settings' "Custom", any checksum, a line for help only, the first event of the main game | 4 | One value with a meaning of its own |

## Twentieth round: the last 42 that could go

- The settings' controls that the port adds stand in one table (`ADDED_CONTROLS`) with what the game reads of them. The
  toolkit's places and the lobby form's engine column are in the replay of the C++ manager.
- "No technology" (100000), "no icon" (100) and "no slot" (255) are `Option`s and a flag.
- The selections of the settings' combo and list boxes are `Option<u32>`. The table reads of the hot keys and of the HUD's
  form return the file system's `Result`. The unit hack's test lost one case, a list box's code 7: a list box gives a
  line or none.
- The camera's modes, the physics' timer and the load percent message have a type or the queue's own name; the volcano is
  `known::tech::ZZZVOLCANO`; the hot keys compare with the simulation's actions and goals.
- The epoch's background media went with its number: the form looked the picture up and nobody drew it. So did the
  message for it (0x403) that a scenario's effect and a change of player posted. The recorded traces of the form still ask
  the test host for all of it; the recorded message 0x403 joins those that nothing posts.

## Twenty-first round: the numbered constants of `commands/` and `gamecpp/`

December 24, on `rust-hud-consts`. `hud/` and `input/` are in the seventeenth and the twentieth round.

| Was | Now |
| --- | --- |
| A file opened with 1, 2 or 3, under eight names | `ee_base::lle_enums::FileAccess` |
| How a game is joined, 0 to 4 | `Join::{Host, Address}`. The other three (a detected game, a Sierra id, a WON game) were begun by nothing and are gone with their code |
| The seat that a host's migration gives, 0xfe, 0xff or a slot | `MigrationSlot` |
| 1000 for "no animal", compared in four places | `NO_ANIMAL` and `is_animal` |
| The two reasons 0x1a and 0x1c for a unit in a spell | `is_in_a_spell` |
| -10000 for a place off the map, five copies | `ee_sim::app::minimap::OFF_MAP` |
| The 26 events of an update and the 2 of a start in a calamity's capture | `UpdateEvent`, `StartEvent` |
| The 7 edits of the terrain in the map's capture | `MapEdit` |
| The tags of a saved game's chunks, 1 to 12 | `EEPersistentTag` |
| Copies of terrain, category, family, goal, resource, effect and sound numbers | the enums of `unit_ids` and `game_ids`; a goal's kind and a unit's category are compared as `Option` of the enum |
| Copies of string numbers | `ee_base::string_ids`, which `wstr::text` takes as it is |
| Copies of the slots 0xfe and 0xff, of the engine's kinds, of a server's states and of "no error" | `ee_base::net_slot::NetSlot`, `EECPEngineKind`, `ee_net::net::server::GameState`, `ee_base::fs::Result` |

- Tests pin what a capture or a save holds: `the_edits_keep_the_numbers_of_the_capture`, `the_events_keep_the_numbers_of_the_capture`, and the tables in `gamecpp/cpp_consts_tests.rs`.
- The recorded actions (`golden_game_actions.txt`) lost the 24 cases of the three ways to join that are gone.

What is left, by the command below: 81 in `commands/` (86 before) and 98 in `gamecpp/` (234 before).

- `commands/`: 79 are the numbers of the recorded calls, which only tests have. The other two are bits of the keyboard.
- `gamecpp/`: 40 are the sizes and offsets of the global records (`global_objects.rs`); most others are single values with a name (limits, sizes of pools, lengths).
- `gamecpp/server.rs`, `session_objs.rs`, `graphics.rs` and `msg_capture.rs` still have about 20 (slots, the graphics thread's messages, the tags of the message capture): `rust-game1-ghosts` rewrites these files.

```
git grep -hP '^\s*(pub(\([a-z: ]+\))? )?const \w+: *[ui](8|16|32|64|size) = ' <commit> -- \
    crates/ee_game/src/commands crates/ee_game/src/gamecpp | grep -vc 'known::\|from_le_bytes'
```

## Twenty-second round: units and the computer player's economy

December 24, on `rust-units-consts-2`.

| Was | Now |
| --- | --- |
| What a load order asks of a unit's class, as three numbered questions | `LoadTraits`, read at once |
| Why the statistics do not record, as a number | `Recording` |
| The effect of an order's marker, as a number | `CommandMarker`. Its `effect()` is the one place with the effect's number |
| A class's kinds as bits of a `u64`, in a table of 256 | `ClassKinds`, a set, from `class_kinds_of(category)` |
| Where a class moves (`mDomains`) as bits, copied as constants in 30 files | `Domains`, a set: `AIR`, `LAND`, `SEA`, `SPACE` |

- The kinds of goals (`EE_GOAL_KIND_*`) and their table had no reader left and are gone. So is a second copy of the research queries, which only its own test used.
- `Domains::from_bits` is only for recordings and for the record queries, which answer every field as an `i64` (`Query::Class(ClassField::Domains)`). `the_domains_keep_their_numbers` pins the four bits.

## The tabs of a game room

In the original, a game entered adds a Game tab and selects it. The other tabs stay usable, and a game left goes back to
the tab it was entered from (`RootScreen::EnterGameTab`). The port had this (5165bf569d) and lost it when the lobby's pages
moved to the lobby protocol (aa68617710): the tabs were drawn, and a click did nothing.

- The shell keeps the room as a tab of its own (`Room` in `lobby/shell.rs`), for the LAN and the Internet page.
- The Internet room had six tabs. Four of them (Quick Play, News, Options, Help) led to pages of WON's that are gone
  (1bfee3a32f). It has the two of the Internet page now, Lobby and Game.
- Logging out from the lobby behind a game gives up a launch still being made, as leaving the game does.
- A second game cannot be hosted or joined from another tab.
- A game that ends while another tab is open leaves that tab open, as in the original.

Logout is one button in the original, the same under every tab (`RootScreen.cfg`). In a game it asks "Are you sure you want
to leave the game?" (the host: "dissolve"), with OK and Cancel, unless the option "Show Warnings and Confirmations" is off.
Then it leaves the game and logs out (`StagingLogic`, WON 0x007f0110). The port's Logout in a room only left the game, and
from another tab it logged out without the question. It does the original's now, with one difference that was there before:
the LAN page has no login screen, so its Logout goes to the main menu.

- Cancel changes nothing. The question goes away when its game ends.
- Leave Game and Dissolve Game ask the same question, as in the original (WON 0x007f0c60). A game that is being launched
  is left at once, and a question still open when the launch begins goes away. `lan_game.py --leave-room` plays it.
- Escape answers a question of the lobby's with no.

## The players and the gate of the main form

The winner of a wonder countdown and the colour of its label are a `PlayerHandle`, the lagging player is a `PlayerId`, and
the gate placement holds its class as `Option<UnitClassHandle>`. All were numbers, with 0 for none.

## The menus' events have no numbers left

`MenuEvent::Numbered` stood for the main game form's events and for "none". The first are `MenuEvent::Game` now. Nothing in
the game posted the second. A number becomes an event in one place, `MenuEvent::from_number`, for the `screenevent` command of
the live tests; the numbers it takes are the same. The recorded cases keep `Numbered` in the test build for the numbers that
no screen has.

## Twenty-third round: what a technology is, and a unit in a spell

December 24, on `rust-units-consts-3`.

| Was | Now |
| --- | --- |
| Reasons `0x1a` and `0x1c` of a disabled unit, tested in nine places | `is_in_a_spell()` |
| A technology's and an event effect's kind as copied numbers (`KIND_*`, `EFFECT_*`, `NODE_KIND_*`, `mKind == n`) | `EETechKind`, `EETechEffectKind` |
| `approved_production` answers a kind, or -1 | `Option<Approved>`, with the kind where the number names one |
| The group's cast compares the number of a calamity | `EECalamityEnum` |
| `CIV_FAILED`, which no caller read | gone |

- Still numbers: `ResearchNode.kind` in `research.rs` and three buttons of the status box. They hold kinds 2, 5, 6, 8 and 10 of a table that `EETechKind` has no names for.

## Twenty-fourth round: a unit's category

December 24, on `rust-units-category`.

| Was | Now |
| --- | --- |
| `mCategory` as a number, with 35 numbers copied as constants (`CATEGORY_*`, `CAT_*`) in most files of `units/`, `cp/`, `ai/` and `astar/`, and as bare numbers in tests | `EEUnitCategory` |
| The category of a unit without a class: 0, which is also the ambient class, or -1, or `u32::MAX` | `Option<EEUnitCategory>` |

- The numbers stay in the db tables, the saved scenarios' units (`offline_units`), the checksums, the hash of the land map, the table of the unit roles (`ee_data`, below the enum) and the recordings. `the_categories_keep_their_numbers` pins them. A saved unit with a number of no category is refused, as before.
- Where a missing class had category 0 and that number was looked up in a rule (the elevation bonus, a role), `unwrap_or_default` keeps the answer.
- Not a unit's category, and unchanged: the continent's category in `astar`, the powers' category of a civilization, and those of sounds and palettes.

## Twenty-fifth round: three small sets of flags of a unit, and its line

December 24, on `rust-units-small`.

| Was | Now |
| --- | --- |
| The bits of `mHiddenFlags`, as constants in three crates over an `AtomicU8` that each reader loaded itself | `HiddenFlags` in a `HiddenCell` (`units/unit/hidden.rs`) |
| Six yes-or-no fields of the commands' copy of a unit (`EeUnitRecord`) as `u8`, one with its own constants for 0 and 1 | `bool` |
| The kinds of a unit's class and of a group (`mKindFlags`, `kind_flags`), as `i32`, `i64` and `u32`, with an enum of 18 bits, a copy of it as constants and a second copy in the pointer's code | `UnitKinds` (`unit_ids.rs`) |
| The line of a class for the computer players (`mAIKind`, `mCounterKind1..3`), as `u32`, `i32`, `i64` and `u64`, with six copies of the hero's 0x1b | `AiKind` (`unit_ids.rs`), a number of the table with names for the lines the code asks for: a mod may add lines, so it is no enum |
| What a difficulty lets the computer players do (`ai_cheats`), as constants in two files, a list of names by position and an array of seven `bool` | `AiCheats` (`ai/switches.rs`), with its names beside its bits |

- `the_flags_keep_their_bits` pins the bits of `HiddenFlags`: the checksum of the state and the drawing's recordings hold them.
- `the_unit_kinds_keep_their_bits` pins `UnitKinds`: saved groups and selections write the number, and the recorded pointers and clicks hold it.
- `the_ai_kinds_keep_their_numbers` pins `AiKind`.
- `the_cheats_keep_their_bits_and_names` pins `AiCheats`: gameoptions.yaml's list becomes the number.

## Twenty-sixth round: the kinds of goals

December 24, on `rust-sim-goals`.

| Was | Now |
| --- | --- |
| `Goal.kind` as a `u8`, read as `u8`, `i32`, `i64` and `u32`, with the numbers copied as constants (`GOAL_*`) in about ten files and written bare in tests | `EEUnitGoalKind` (`unit_ids.rs`) |
| `Goals::kind_id`, whose (0, 0) meant a goal that is gone | `Goals::kind`, an `Option` |
| A unit's answers about its goal: -1 without a goal, 0 for one that is gone | `Option<EEUnitGoalKind>` where the rule treats both alike |

- The numbers stay in the saves, the checksums, the captures and their dumps. There -1 (no goal) and 0 (the goal is gone) also stay apart, and so does the count of idle citizens in the game log.
- `a_stored_number_of_no_kind_fails_the_load_before_any_goal_is_made` walks all 256 numbers of the byte in a save. The failure is the same as before, but it now comes where the byte is read, so no code below it sees a number.
- `units/captures/header_consts.rs` compares copied constants with their enum by name. It no longer looks for `GOAL_*`: there are none.

## Twenty-seventh round: the kinds of the path finder's map

December 24, on `rust-sim-area-kinds`.

| Was | Now |
| --- | --- |
| The kind of an area of the map (`area_type`) as an `i32`, with constants (`AREA_*`) in several files | `AreaType` (`astar/kinds.rs`) |
| The kind of a path area, a sub-sector and a tile, as `i32`, `i64`, `u16` and `usize`, with three sets of constants (`KIND_*`, `TILE_*`) | `TileKind` |
| The category of a continent, as `u8`, `i32` and `i64`, with four sets of constants (`CATEGORY_*`) | `ContinentCategory` |
| The number 0 for "no kind yet" or "any category" | `None` |
| The pass of the region fills as 1 to 4 (`PATH_*`), and a flag that each fill handed to the next | `PathRegion`. The flag is gone: each of the four passes sets it before it reads it |

- The numbers stay in the saves, the captures and their dumps, and in the `category` that a Lua script reads. `a_number_is_its_kind_or_refused` pins them.
- Region data with a number that names no kind is refused where it is read, and the regions are built again from the map; the save itself still loads. Before, the loader took any number: a few failed later, others ran with a kind that no rule knows. No program ever wrote such a number.
- A path mask is indexed by the kind, with no kind in the first place (`mask_index`).

## Twenty-eighth round: the class of a unit object

December 24, on `rust-sim-object-kind`.

| Was | Now |
| --- | --- |
| `mObjectKind`, a byte in a struct of its own (`EeUnitsObjectKind`), compared with `EE_OBJECT_UNIT` and `EE_OBJECT_COMPLEX_UNIT` in about 250 files, or by bare numbers | `ObjectKind` (`units/classes/kinds.rs`), which answers `is_unit` and `is_complex` |
| A table of 256 bit masks, `EE_UNIT_OBJECT_KINDS`, to ask whether an object is a complex unit | the same two answers |

- `the_object_kinds_keep_their_numbers_and_their_bases` pins the numbers: the dumps and the state checks write them.
- The debug check for a byte that is no class, and its test, are gone, since the type cannot hold one.

## Twenty-ninth round: the random map's kinds and its script reader

December 24, on `rust-sim-rmap-kinds`.

| Was | Now |
| --- | --- |
| What a map is like (`map_characteristics`) as a `u32`, with the bits as constants in five files and bare in three | `MapCharacteristics` (`rmap/kinds.rs`) |
| The kind of a laid out object and of a spacing rule as `i32` and `u32`, with constants (`OBJECT_*`) and bare numbers | `MapObject` |
| The team of a start area, with -16, -15 and -14 for neutral land and moons | `LandTeam` |
| The script reader's tokens as `u32` constants, each with a second number for the type of its values | `Directive` and `Attribute`; `Word` says which of them a name is, and whether its values are whole |
| The words of its expressions as `u32` constants, tested by range | `Keyword` |
| The state of an `#if` as 0, 1 and 2 | `Branch` |
| The unit types of the resources, bare in `place_objects` | their names in `known::unit` |

- The numbers stay in the scripts, the saves, the checksums and the generator's digests. A script or a save may set bits of `MapCharacteristics` that have no name: they are kept.
- The match over `Attribute` is exhaustive, so a new setting cannot be forgotten in it.
- `UseMapGenerator` and `StringTableID` had a token that the reader skipped. `script_generator` reads them; the reader now passes them by like any unknown word.
- `rmap_ids.rs` is gone: but for two of its bits, nothing used it.
- A test laid out an object of kind 9 to see it skipped. The type cannot hold one, so that line is gone.

## The notes of a unit's update, the dry orders, and the way a plane turns

December 25, on `rust-sim-ops`.

| Was | Now |
| --- | --- |
| An operation of a unit's update in the state digest: a bare number where it is noted, and a list of the same numbers in `update.rs`'s tests | `UpdateNote`, `StoreNote` (`units/captures/notes/mod.rs`); `Notes::action` takes an `ActionNote` |
| The 95 events that the dry host logs, and the numbers of a goal's constructor (`units/captures/dry.rs`) | `DryEvent`, `DryConstructor` |
| The 22 group commands of the sweep (`units/captures/group_sweep.rs`) | `SweepBody` |
| `current_physics_order`, a `u32` with 0, 1 or 5 | `TurnOrder` (`world/unit_fields.rs`): left, right, ahead |

- The digests, the USGC record and a save keep their numbers.
- A unit with another turn than these three does not load.
- `ui_host/screen_numbers.rs` and `commands/game_actions_numbers.rs` stay: only tests use them, and they are the format
  of the golden files.
- `current_physics_action` is still a number.

## Thirtieth round: the types of the messages

December 24, on `rust-sim-message-kinds`.

| Was | Now |
| --- | --- |
| The type of a message as a `u8`, with four sets of constants (`EEMessageID::kMessage*`, `bodies::t`, `ee_net::msgid`, `MSG_*`/`TYPE_*`/`MESSAGE_*` in single files) and bare numbers in tests | `GameMessageKind` (`ee_sim::message_ids`), `EngineMessageKind` (`ee_base::engine_message`, which `ee_net` shares), and `MessageKind` for either |
| Class ids (`EE_NETMSG_*`), and tables from a type to its class, its record, its flags, its label and its answer, each with `u32::MAX` for "no such type" | `records::info(kind)` and `engine::info(kind)`: one entry for each type, always there |
| A member of a record that is not there: kind 0 | `None` from `record_member` and `engine::field` |
| The sweep's items and the kinds of a member as numbers | `SweepItem`, `FieldKind` |

- A byte becomes a type at four places, and each treats an unknown one as before. `nemsg::convert_memory` drops the message; inside a tick it ends the walk and keeps the inputs before it. The fuzz targets step over it. The offline tape (`RestoredBatch`) refuses the batch, one step earlier than before: it failed when the message ran. No program writes such a tape, because the recorder takes messages that were built.
- `EndCinematic` was a type that no machine took from the network, as in the original. It is now one like the others: in a game with several people the cinematic ended on the host's machine alone.
- `ee_net` does not know the game's types. Where it looked for one, it asks its host (`msg_goes_while_migrating`) or takes a condition (`pending_local_inputs`).
- The game log, the captures, the tapes and the checksum of the decisions keep the numbers. `every_message_has_the_bytes_it_had` compares the bytes of one message of every type with those of the build before the messages were values.

## Thirty-first round: the computer player's notes about itself

December 24, on `rust-sim-player-ops`.

| Was | Now |
| --- | --- |
| The calls that a capture records (CPEV and PLCE) as `u32` constants in four files, with a `bool` for which of the two records it is | `EventCall` and `PlacementCall`, and `Call` for either (`cp/place_capture.rs`) |
| An event of a path search as a byte, and the question that a search asks the world as an `i32` | `NoteKind`, `Question` |
| An event that waits for a unit script as an `i32` in two identical records, its name from a table by number, and its lowest and highest number given to each decode | `UnitEventKind` in one `UnitsEvent`, which the state and its saved block share |
| What the scan sees an enemy unit as, with -1 for what it passes over | `SeenKind`, `None` |
| What a payment buys, 0 to 7 | `Purchase`, which has its word in the trace |

- The captures and the saved blocks keep their numbers. `units_block` still writes blocks with an event of no kind, as the original's recording has them, and a decode still refuses them.
- The events of the strategy scripts (`ViewEvent`) stay numbers for now: a saved block may hold any, and the script then reads "unknown".

## Thirty-second round: formations, and the kinds in the panel

December 25, on `rust-sim-formation-kind`.

| Was | Now |
| --- | --- |
| A group's formation as an `i32`, 0 to 7, with 8 in a save for none; making one could fail | `FormationKind` (`ee_sim::formations`); making one cannot fail |
| Where the members of a circle look, as 0, 1 and 2 | `CircleFacing` |
| The formation in the save of an active group as a number and a record that counts only if the number is not 8 | `Option<SavedFormation>` |
| The kind of a technology in the panel, its buttons and research orders as `i32` and `i64` | `Option<EETechKind>` |
| The kind of a chat line as a `u32` | `ChatKind` |
| Who had a seat of a saved game as a `u32` | `SavedSeat` |
| The threads of the network client and server as numbers beside their names | `CommThread` |

- Saves, orders, captures and scripts keep the numbers. A number that names no formation does what it did: in an order the group keeps its formation, in the save of an active group it has none afterwards, and a tape or an offline save with it is refused.
- `ChatKind::Other` keeps a number from a save that has no meaning, so the next save has it again.
- The tables use the technology kinds 0, 1, 3 to 7 and 9. The comparisons also named 2, 8 and 10. A number that names no kind goes to the shortest queue in a research order, as 2 and 8 did, and its button is not that of a unit, as with 10. A mod's table could tell the difference: with any of them but 10 the button was a unit's before, and with any but 2 and 8 the order went to every building.

## Thirty-third round: the scripts' events and refusals (batch 35)

December 25, on `rust-sim-ai-events`, on top of the thirty-second round.

| Was | Now |
| --- | --- |
| An event of a strategy script as three numbers, in three identical records (`ViewEvent`, `next_state::Event`, `EeAiNextEvent`) | One `StrategyEvent` with a `StrategyEventKind`; `Unknown` keeps a number of a save that names no kind |
| The reason that a script's order is refused as an `i32`, with two lists of names | `Refusal`, and no refusal for an accepted order |
| The layer of the danger map as 0, 1, 2 or -1 | `Option<Layer>` |

- The per-unit queue now carries a `Report`. Its `Happened` variant names each field. A flare has a player
  and two coordinates, for instance. The script and the six saved words keep their original layout.
- In the strategy queue a `Change` identifies a class for a loss and a player for tribute or help. Aggregation
  compares both the kind and its subject. Saved events and new ones can still merge with wrapping counts.
- Each queue has a `Recorded` fallback for values its variants cannot express, including data in unused words.
  Tests round-trip those records exactly. See the [batch checks](modernization-passes.md#batch-35).
- Still numbers beside it: `code` and `reason` of `next_save::OrderResult`. Every order that a strategy returns is refused now, so they are only 2 and 6 in a new save.

## Scenario text (batch 49)

The editor accepts the legacy effect tags in version 0 and the tagged format in version 1.
A script recording still selects the tagged form for any nonzero value.

The import can pause to ask for a translated validation message. `TransferStep::Localize`
releases the current world borrow before that lookup. `TransferStep::Finished` carries a
result for the operation as a whole. A failed write, an unmatched line, a failed validation
and a rejected entry stay distinct. The editor replay converts the result to 0 or 9.

The 18 simulation tests and 19 game tests passed, including the two import formats, a retry
without validation and a transfer with multiple validation messages.

## Scenario player references and media (batches 130 through 132)

[PlayerOperand](../../crates/ee_sim/src/scenario/condition.rs) keeps a
player reference with its decoded attribute. Resolve the seat before
evaluating its value. An unknown attribute still selects players and
checks existence, then contributes zero. Random values draw at evaluation.
The caller asks for candidates, effect targets or the new owner, and the
selection capture borrows the same results.

Campaign lookups use [ScenarioMedia](../../crates/ee_sim/src/scenario/entry.rs)
to choose the search directory. The scenario keeps its original file name.

## HUD attributes and command targets (batches 148 through 155)

One keyboard read tells the HUD or editor whether a key exists, is held,
or was pressed in this refresh. A tap between refreshes still counts.
The [status box](../../crates/ee_game/src/hud/attributes.rs) and the simulation
name the same six armor fields. A hidden attribute takes no place in the
visible icons. Carried resource text can change even when its bitmap stays.

The [mouse commands](../../crates/ee_game/src/input/mouse_modes.rs) use the
current selection. A picked part can differ from its parent, an older
generation can be stale, and a missing target differs from unit zero.
Rally and airport orders copy the target before releasing the pick.
The recorded target word stays signed and the building ID stays unsigned.

## Calamity decisions (batches 178 through 180)

The [cast tests](../../crates/ee_sim/src/tech/calamity_cast.rs) distinguish
permission, refusal and immunity. A special attack can bypass immunity.
The check still stops on the first failure. Terrain can be absent and the
tile coordinates can be negative along a volcano's rim. Each world query
now takes its own arguments and returns its own answer. The cursor uses
the same decision as the command. The action and CCAS records keep the
numbers zero, one and two.

## Effects, airport controllers and rally slots (through batch 214)

[Decal IDs](../../crates/ee_render/src/effects/decal.rs) keep the sign
of the recorded integer. Graphics, area effects and decals each have their
own type. The capture and its reader still agree on the numeric fields.

An [airport controller slot](../../crates/ee_sim/src/units/movement/atc_slot.rs)
comes from a one-based class field. The allowed values are one through
four. Takeoff and clearing the queue use the first slot for a missing
class. An existing class with type zero has no controller. Negative and
oversized values cannot index a player's array.

[Rally orders](../../crates/ee_sim/src/units/orders/rally.rs) and the code
that releases a plane now share the slots for fighters, bombers, other
aircraft and paratroopers. Landing and takeoff requests keep their kind
as they enter the controller and when the controller is restored.
