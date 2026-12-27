# Handoff: macOS playtest fixes, 2026-12-20

Work moved off the owner's Mac mid-stream. This file says what is on `rust`, what is on the three `handoff/*`
branches, and what is still open. **When the handoff is complete (every item below merged, dropped or moved to an
issue), delete `docs/handoff/2026-12-20/` from `main` in its own commit, and delete the three `handoff/*`
branches on `origin`.**

## On `rust` (pushed, at or after `51f765b5ac`)

Each item was merged `--no-ff` from its own branch, with its tests:

- Quit Game no longer deadlocks: shutdown waits for the physics thread before taking the world writer
  (`c2568368fe`).
- macOS full screen is native (its own Space, swipeable): winit `Fullscreen::Borderless` (`1ad726e265`). Only checked
  by a manual launch; the harness is always windowed.
- The Dock shows the game icon for a bare `ee-aoc` (`c2bfe9ce38`).
- POSIX staging unlinks before copying (a stale `ee-aoc`/`ee-sim` hard link had made the staged game the headless
  simulator) (`0c1548a741`).
- No permanent focus colour on the main, single player, campaign and game tools menus (`57396d167a`, `3951dc8d5c`).
- Menu tool tips at the pointer, as the toolkit's `SetHelpTextPopupLocation` (six screens, pause menu included).
- "Fastest", string 33180 in every language, for the fifth game speed. **`eedata.py check` and `cppgate` still need a
  Windows run** (they need the retail installs). The WON lobby's `_GameResource.cfg` defines only `GameSpeed1..4`.
- iced texture cuts in logical pixels (`ee_iced::Rgba::scale`): the HUD and every screen draw right with the 4x pack.
- The mouse pointer from the 4x pack (`ed6758f223`).
- Texture pack audit: the flare, the facing arrow and the editor terrain previews from the pack; a source scan test
  (`gamecpp/texture_pack_scan_tests.rs`) and `EE_TEXTURE_PACK_LOG=1|all` (docs/DATA_FORMATS.md "Texture packs").
- Edge scrolling works again: the scroll slot lived in the UI thread's thread-local HUD map, unreachable from the
  graphics thread's CopyData (broken since `5447f21cb4`). `posix_game.py --scroll-check`.
- Check box labels start after the box as drawn (they overlapped it above 1024x768); the civ builder medallions
  brighten under the pointer (a port addition).
- Right-click drop-off: empty gatherers keep gathering instead of standing at the building (a deliberate divergence
  from the original). EE-SIM scenario `tests/ai_units/dropoff.lua`.
- Sound: 32 channels per `max_sounds` (was pinned at 8), category priorities with work sounds capped at a quarter of
  the channels, a peak limiter instead of the hard clamp. `EE_SOUND_STATS=1`. Not heard live yet.
- The Rust gate passes on macOS arm64 (NaN-bit goldens, the DX7 probe tests, a 2^24 row cap before allocation,
  clippy clean across the workspace).

Not run for any of this: the Windows gates (`build.py` both profiles, `gates.sh`), and ASan (`xbuild.py --sanitize`
now needs nightly Rust). The owner's exe on the Mac was last rebuilt before the drop-off and sound merges.

## Open work

### 1. HUD attribute values and queue counts: `handoff/hud-attribute-labels-queue-counts` (`6c81633414`)

Two fixes, unit tested and passing the Rust gate, **not yet seen in a live game**:

- `446963fd6e`: the attack/range/... values beside the unit info icons were written but never drawn.
  `status_box::fill` hides labels 32..40 (the original's upgrade buttons drew their own values); the iced HUD's
  `HudModel::visible` honoured that. A label tied to an improvement button now shows with it. Since `e4aa96c268`.
- `faa9e82ffe`: the queued count ("1" on a production button) sometimes vanished: `main_group.rs:351` resets and
  re-adds counts one model write at a time inside CopyData while the UI thread draws. Counts are staged and
  published together at the end of CopyData.

Still open: the owner reported "cannot upgrade" with a tower selected. Not reproduced; the click path looks complete
(`hud::Action::Upgrade` → `HudModel::improvement` → `upgrade_ffi::dispatch_hud`), and the ten empty frames bottom
right are the empty saved-group slots. Probably the missing values; check live. Residual risk: a pending reset still
clears the command faces for one frame (`bind_command`).

Next: merge `origin/main` into the branch, build, run `scripts/run_hud.py` (below) at `texture_resolution` 4 and 0, check
the values, the queue count in every capture, and an attribute upgrade click; select a tower. Then merge.

### 2. Lag spike on starting an epoch research: `handoff/epoch-preload-hitch-wip` (`41f30b7c7e`, one WIP commit)

Cause: `MediaPost::LoadTechnology` (`ee_sim/src/units/tech_cases.rs:476`) makes the pre-loader load every model and
texture of the next epoch inside `owner.command(...)`, holding the world writer (`preload.rs` `handle_message`), so
the render thread skips every frame and the sim stalls. The 4x pack makes the loads 16x the pixels. Also: the
texture manager decodes PNGs under the graphics lock (`with_gx`), and model textures decode and build MIPs under the
`TextureLibrary` mutex.

Measured (live `ai-game`, 4x pack): epoch 2: world lock 1367 ms → 16.5 ms, render gaps 1364 ms → 50–118 ms spread
over the load; epoch 3 (Copper): 770 ms → 101 ms (~85 ms of it unidentified; sound loads are a guess).

The commit holds four changes plus temporary code:
1. `ee_data/src/media.rs`: `acquire` split into `begin_acquire` / `wait_loaded` / `finish_acquire` (verified).
2. `preload_media.rs`: graphic loads counted inside the edit, loaded after it releases the writer
   (`with_graphic_loads_deferred`) (verified).
3. `ge/texobj.rs` / `texture_manager.rs`: decode outside `with_gx` (`find_uncached`, `load_found`).
4. `ro_models.rs` `decode_frames`: decode before `library.lock()` (**unverified**; the last run, `after2`, ended
   "the game exited with 0" right after the game form appeared: part 4 or a flake).

Next: rerun; if the exit repeats, check part 4 (or revert it). Remove every `TIMING-TEMP` line (`rts/graphics.rs`,
`preload.rs` incl. the `EE_TMP_EPOCH` hook, `preload_media.rs`, `texture_manager.rs`, `db_media.rs`) and the
`EE_PRELOAD_OLD` toggles. Update the `ro_models.rs` `texture_png(` count in `texture_pack_scan_tests.rs` from 6 to 7.
Split into one-concern commits, add a PORT_LEARNINGS entry, run the gate. Measure with `scripts/run_epoch.sh` and
`scripts/sum.py LOG FIRST LAST` (sums `TIMING-TEMP` load times over a line range).

### 3. Rally point drawn as three flags: `handoff/rally-flag-wip` (`9376303488`, diagnostics only)

**Not reproduced** on rust: a capitol's rally point makes one type-2 goal marker and one effect; frames show one flag.
The model (`flag_building.gltf`) has one flag (two morph targets for the wave, 9 LODs). The WIP commit only adds
diagnostics (`EE_TMP_RALLY` in `fixture/orders.rs` and `posix_game.py`, `TMP` prints in `goal_markers.rs`,
`manager_obj.rs`, `game_actions.rs`): revert it before a fix.

Hypotheses, most likely first: several goals at one spot (shift-queued rally points, or several buildings of one type
selected: one flag each, the marching line between them nearly invisible at opacity 0.0001); flag effects not
released on deselect (`manager_obj.rs` `destroy` → `queue_destroy`, drained in `ee_sim/src/world/effect_store.rs`
525-535); one effect queued per map region it overlaps (`effect_obj.rs` 2256-2284); or the owner's exe predating a
fix. **Ask the owner for the exact steps** (Shift? several buildings? deselect/reselect?). The owner wants exactly
one flag drawn whatever the original did. A regression test fits the mock `World` in `goal_markers.rs` tests.

### 4. The text font changes on Start Game until the game loads (not fixed)

The loading screen (`iced_ui/splash.rs`, form 23 after message 0x407 in `ui_runtime/ui_thread.rs`) draws one label
in `tahoma_12_bold` like the menus; no font reload or swap was found. Leads: the loading frames presented at another
scale (blurry or thin text), or the lobby laid out at the game resolution while still shown. Needs a screenshot
during the load, or the stderr `GX: presenting AxB frames into a CxD window` lines around the switch.

### 5. Civ builder "select" art looks low-res with the 4x pack (cause not found)

Every civ builder picture loads from the pack (the audit). Likely cause: iced_wgpu has no mipmaps (atlas
`mip_level_count: 1`), so a 512 px pack cell drawn at 74–150 px is near point-sampled. A fix would prescale (box
filter) or build mipmaps in the iced image path; it would sharpen every small HUD icon too. The owner was asked
which element "select" means and whether to do the prescale; no answer yet. `EE_TEXTURE_PACK_LOG=all` shows what
the screen reads.

### 6. Smaller notes

- Gathering looked slow in the drop-off runs (about 0.2 food/s per gatherer in the owner's log); not compared with
  the original's rates.
- Other HUD actions (`mMouseClick`, `mLasso`, `mBuild`, `mCalamity`, `mUnitHack`) still live in the thread-local
  `main_form_fields::OBJECTS`; only CopyData was audited for graphics-thread callers.
- NaN bits differ between x86 and arm64 (`0xffc00000` / `0x7fc00000`): if a sim float ever goes NaN and is saved,
  sent or checksummed, canonicalise it where it is written (PORT_LEARNINGS "The Rust gate on macOS arm64").

## Scripts (`docs/handoff/2026-12-20/scripts/`)

Run from the checkout root (or set `EE_ROOT`); the harness `--out` must be an absolute path.

- `run_hud.py`: posix_game random game, then the capitol picked, two Citizen clicks with captures (`queue0..5`),
  a box selection and the first attribute icon clicked. E.g. `EE_TEST_INSTANCE=ab EE_TEST_PORT_OFFSET=64
  /opt/homebrew/bin/python3.12 -I docs/handoff/2026-12-20/scripts/run_hud.py --exe $PWD/build/xbuild-ab/macos-arm64/game/ee-aoc
  --data $PWD/build/data-root --exercise random-game --play-seconds 5 --box-select
  --config graphics.texture_resolution=4 --out $PWD/build/pg/tex4`.
- `run_sel.py`: the selection-only variant.
- `run_epoch.sh OUTDIR [ENV=...]`: the epoch-preload measurement run (see 2).
- `sum.py LOG FIRST LAST`: sums `TIMING-TEMP` load times.

Harness notes: check `pgrep -x ee-aoc` before a live run (`pgrep -f` matches waiting shells); captures find the
window by process name, so one game at a time; a full-screen game in front blocks captures of a windowed one;
`fixture_driver.frame` captures in-game frames when `screencapture` fails (`sips -s format png X.bmp --out X.png`).

## When done

Delete this folder (`git rm -r docs/handoff/2026-12-20`, its own commit on `main`) and the branches:
`git push origin --delete handoff/hud-attribute-labels-queue-counts handoff/rally-flag-wip handoff/epoch-preload-hitch-wip`.
