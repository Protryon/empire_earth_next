# Render R4 handoff after batches 26 through 29

The integrated code is `aca3ed5b90` on `rust`. Across the renderer's 263
tracked Rust files including tests, explicit unsafe blocks went from 10 to
zero, raw pointer type matches from 11 to zero and flagged mutable getters
from eight to zero. The library forbids unsafe code. See the
[ownership audit](render-r4-unsafe-audit.md) for guard lifetimes, callbacks,
teardown and surface ownership. Across all crates the same scan found
89 blocks, 812 pointer matches and 22 lifetime candidates.

The new checks exposed two overlapping edits. The texture replay now drops
its guard before promotion. HUD and scenario callers read published window
dimensions without borrowing a window during a platform operation.

Windows validation passed 10,290 workspace tests in 111 suites, including
836 renderer tests. The optimized test build, formatting, unsafe ratchet and
two-game restart passed. The 27 core captures were steady and matched
`w25` within the existing tolerance. The largest channel difference was 2.
Logs are under `build` with names `r29-final.log`, `r29a-build.log`,
`r29fmt.log`, `r29unsafe.log`, `r29-size.log` and `r29-shots.log`.
Renderer Clippy reported three existing warnings in `effect_sweep.rs`,
`goal_markers.rs` and `manager_obj.rs`. The earlier frozen UI comparison
below was not repeated. Other platforms and hardware performance remain
untested in this round.

---

# Render R4 integration with explicit worlds

The game integration at `7cd5687782` includes upstream `91c1c9c002` and batches
22 through 25. The original batch notes below describe the pre-merge tree.

- Draws retain their graphic rows. Remembered units are read once from the
  world already borrowed for the frame. The same rule applies to tile queries.
- Startup completes scene initialization during the startup edit. A request
  to release an empty scene can return without taking the world writer.
- UI pause changes leave the local input queue after the command drops the
  writer. Ordinary input filters can run without another world borrow. Votes
  and join handling request an edit only when needed. The server takes the
  tick lock before entering the world for connection and disconnection callbacks.
- Queued cancellation and editor exit stop workers outside the world edit.
  Release the scene and clear actions, finish that edit, drain queued preload
  work, then enter a new edit to clear the map and restore the destination.
  Releasing the writer while retaining the store borrow can deadlock with a
  worker that obtains the writer and waits for the store.

## Validation on Windows

The workspace run at `4a41c7bc94` (`build/click25-workspace.log`) passed 10,287 tests and the standalone replays.
Formatting and the unsafe ratchet against `91c1c9c002` passed. Strict Clippy
still fails first in `ee_base/src/random/mod.rs` on type complexity. All-target
Clippy reported the same 455 diagnostics on upstream and the merge, comparing
files and messages without line numbers. The release and test builds passed.
Seed 2 matched all 7,879 normalized lines from batch 21.

Live checks ran in stages as the conflicts were resolved. The tour, AI game,
LAN game and two-game restart passed. All 27 core captures matched batch 21
within tolerance, including the revealed map. All 7,104 model digests matched.
The restart and standalone replay logs use the `build/z25` prefix. Core captures
use `w25`, the model run uses `v25` and the live tour, AI and LAN runs use `u25`.


The fixture releases the world after placing the pointer so the game can
process the press before the release. Editor checks wait for the UI to render
before reading the widget indices and panel visibility. The dialog sequence
clears the menu hover before opening the dialog, then restores the pointer
for each capture. This removes a timing-dependent Multiplayer help banner
behind all four dialogs. All 34 harness tests and 50 comparison tests passed.

The frozen comparison still fails on the same 12 views as before the merge.
The tour passed 8/8, game and editor 68/70 and multiplayer 14/24. Diplomacy,
editor terrain and ten multiplayer views remain over their limits. Both
normal and blank-glyph exercises finished. The wrong-view region test passed
on the final captures. No reference, mask or threshold changed. Reports under
`build` use the prefixes `v25-live`, `dialogs25-live` and `x25-live`,
respectively. The game and editor run used a 1,800 second wall timeout.

## Remaining ownership work

At `3649cf658d`, the scan in [Idiomatic Rust](../idiomatic.md) across tracked
Rust files under `crates`, including tests, found 99 explicit unsafe blocks,
823 raw pointer matches and 30 mutable return signatures for lifetime review.
Before integration these counts were 104, 840 and 30. Review the 22 signatures
in the game and eight in the renderer individually. The scan cannot determine
whether a caller can outlive an owner.

The renderer still has nine production unsafe blocks and one in tests.
Start by tying window and screen borrows to their owners. Separate texture
callbacks from mutable edits, then replace non-owning manager handles.
Recheck counted headers, rasterizer access and the native surface lifetime
against the [unsafe audit](render-r4-unsafe-audit.md). The broader
[controller follow-up](screens.md#remaining-work) covers record lifetimes,
typed operations and the remaining service adapters.

---

# Render R4 handoff after batches 22 through 25

The integrated code is `7d16e07964` on `rust`. The pushed starting point was
`24e0368695`. Earlier handoffs below describe the state at each previous run.

- **22**. Queued effects and group colors retain graphic rows through catalog
  retirement. A missing nonzero graphic rejects a new draw before queue
  accounting. An effect can still intentionally have no model.
- **23**. GE and DX7 share one rasterizer lock. Each half checks its own
  mutable borrow, including on nested calls during activation.
- **24**. GX now lends pixels during locked operations. See the
  [unsafe audit](render-r4-unsafe-audit.md) for the remaining nine production
  blocks and one test block in the renderer.
- **25**. The service lobby directs players to the current multiplayer button
  and describes the account limits using the service constants. The
  [capture investigation](iced-r4-investigation.md) tracks the remaining differences.

## Validation

Logs use the `build/batch25final` prefix. Both builds passed. The workspace
gate passed 10,262 tests, standalone replays, Clippy and rustfmt. The unsafe
ratchet, 34 harness tests and 50 comparison tests passed. The tour, AI game,
LAN game and two-game restart passed. All 27 core captures matched batch 21
within tolerance on the first run. Seed 2 reproduced all 7,879 normalized
simulation lines. All 7,104 model digests matched.

The frozen UI gate still fails. Tour passed 8/8, game and editor passed
68/70 and multiplayer passed 14/24. The same 12 views exceeded the limits
as in batch 21. Four drifted further with the corrected wording. All normal
and blank-glyph runs completed. Region checks passed. References, masks
and thresholds are unchanged.

## Ownership follow-up

The [workspace scan](../idiomatic.md) including tests counted 104 explicit
unsafe blocks, 840 raw pointer matches and 30 potentially unconstrained mutable
return lifetimes, previously 108, 851 and 30. Four of the eight lifetime matches
in the renderer are in `ge/cppobj.rs`. Scope the window and screen getters to
their owners first. For textures and the manager, separate host callbacks
from mutable edits before introducing borrow checks. Leave frame-rate testing
for real hardware.

---

# Render R4 handoff after batches 18 through 21

The integrated code on `rust` is `3eff5059cf`, based on the pushed merge `23b19171a9`.
The previous handoffs below record earlier validation runs.

## Changes

- **18**. Removed all nine direct `cell().graphics()` lookups in the game. UI dispatch supplies the owner,
  the graphic catalog supplies media for its rows, and releases only enter a worker queue for the same
  display. The HUD drops replaced command arrows after unlocking the mailbox. The game still publishes
  one world per process.
- **19**. Counted headers now own texture and surface allocations, surface edits use checked borrows,
  and the screen owner holds its box until teardown. The [unsafe audit](render-r4-unsafe-audit.md)
  tracks the 12 remaining production blocks and one test block in `ee_render`.
- **20**. The capture fixture cycles the actual staging controls and waits for both clients to acknowledge
  the six original match settings. Defaults in ordinary games are unchanged. Failed comparisons link
  the frozen and live Iced frames as well as the toolkit comparison. See the
  [capture investigation](iced-r4-investigation.md).
- **21**. Each model pass reuses three GPU upload destinations, binds only the written prefix, and drops
  them on map teardown. Partial draws borrow the selected pieces and use local instance indices.
  Every flush submits before the next queue write. Preserve this ordering when changing batching.
  The profiler separates readback frames and records hook, preparation, acquisition, submission, swap,
  completion wait and frame limiting time, with wgpu memory counters.

## Windows validation

The pushed baseline passed 10,250 Rust tests on retry. A loopback discovery test timed out once and
passed unchanged on subsequent runs. The integrated build passed 10,254 Rust tests, standalone replays,
Clippy, formatting, the unsafe ratchet, 34 harness tests and 50 Iced comparison tests. The tour, AI game,
LAN game and two-game restart passed. All 27 integrated core captures matched the batch 17 reference
within tolerance on the first run. The separate baseline comparison still showed the known row-814
strip in two industrial captures after one repeat.

The restart run showed 67 model frames, eight model upload destination creations, eight mesh uploads
and four peak resident meshes. The peak wgpu counters were 77 textures (52,035,584 bytes) and 541
buffers (85,131,264 bytes) across the device. The destination count excludes transient queue staging.
These are software-renderer observations. Defer frame-rate conclusions to real hardware. To inspect a
new two-game run, pass its `two-games/game.log` to `python -I tools/render_profile.py`.

Both builds passed. Seed 2 matched all 7,879 normalized lines against the pushed baseline. The model
gate matched all 7,104 digests. The final Rust change gated the profile constructor alongside its
non-test caller. The workspace gate tested this change. It has no effect on either game binary.

### Frozen UI comparison

| Exercise | Pushed baseline | Integrated |
|---|---:|---:|
| Tour | 8/8 | 8/8 |
| Iced | 68/70 | 68/70 |
| Lobby | 13/24 | 14/24 |

All six normal and blank-glyph exercises completed. The reference ratchet and region checks passed.
The visual gate remains red. The multiplayer pause view passed and no new failures appeared.
The 12 remaining views have paired review images in `build/batch21-live/iced_compare/{iced,won}/review`.
Their report links were checked. Baseline evidence is under `build/r4-validation/base21/gates`.
No frozen reference, threshold or mask changed.

## Next ownership work

The [workspace scan](../idiomatic.md) at `3eff5059cf` found 108 explicit unsafe blocks, 851 raw
pointer matches and 30 potentially unconstrained mutable return lifetimes, including tests. These
patterns identify review targets. They do not establish soundness. Six lifetime matches are in
`ee_game/src/gamecpp/records.rs`. Four more are shell getters in `ee_render/src/ge/cppobj.rs`.

Start by retaining a graphic row or owned draw payload at queue insertion. Looking up a numeric
address during replay can miss a retired row. Replace the static reference in `Gobj::record` with
short reads or snapshots. Avoid locking storage again in the model callback from `turret_part`.
Exercise catalog replacement before replay and retirement after the last queued draw. Then review
exclusive rasterizer borrows and scope writable pixel slices to the surface lock.

---

# Render R4 handoff after batches 14 through 17

The integrated code on `rust` is `4a2bbe6ffd`, based on `81aa335bc1`. The older handoffs below are historical.

- **14**. Each driver creates the graphics owner and publishes its world before the first callback.
  EE-SIM reaches that world when setting scenario dialog switches, before the game entry point.
  The worker, effects and texture manager retain their own references. Driver exit detaches the world's
  reference. Embedded sessions retain theirs for the process lifetime. The weak graphics registration is gone.
  Nine legacy call sites still obtain graphics through the published world. The game supports one published
  world per process. Tests cover isolated owners, nested access and worker lifetime.
- **15**. Scenario and projectile paths carry typed graphic effect IDs through admission, dispatch and
  checkpoint restore. Numeric boundaries and the remaining 15 production unsafe blocks in the renderer are
  described in the [audit](render-r4-unsafe-audit.md).
- **16**. Restored the centered pointer before entering the editor and shared the HUD refresh timer across
  the UI and graphics threads. The LAN fixture uses a loopback server-info response to exercise the real
  login and registration pages and waits for the dialog widgets before capture.
- **17**. Frame uniforms use a stack array. Model pieces and states pack directly into reusable byte vectors.
  Map teardown drops their capacity. A shorter draw cannot upload trailing words from an earlier draw.

## Verification on Windows

Both builds passed. The final Rust gate passed 10,221 tests, standalone replay, Clippy and formatting.
All 30 harness self-tests, the unsafe ratchet and 7,104 model digests passed. Seed 2 matched all 7,879
normalized trace lines against batch 13. The baseline is archived under `build/r4-validation/ref17`
and the candidate trace under `build/rust_oracle/sim17fix`.

The tour, AI game and LAN game passed on the final executable. For core rendering, the batch 13 HUD
displayed zeros, so comparing to it directly also measures the HUD repair. The control used batch 13 with
the visual lane and measurement code (`0d831c3eec` plus `739850283b`). All 27 captures matched within
tolerance after repeating the middle-age session for the known row-814 strip. Compare
`build/render_compare/runs/hudonly` with `build/render_compare/runs/driver17`.

### Frozen UI comparisons

| Exercise | Batch 13 passed | Batch 17 passed |
|---|---:|---:|
| Tour | 7/8 | 8/8 |
| Iced | 48/70 | 68/70 |
| Lobby | 13/24 | 13/24 |

All six live and blank-glyph runs completed. The combined visual gate remains red with no newly failing views.
The [capture investigation](iced-r4-investigation.md) describes all 13 remaining failures.
No frozen references, masks or thresholds changed. The old JSON reports are under `build/r17-prior`
and the new ones under `build/gates/iced_compare`.

### Two-game profile

Run `python -I tools/render_profile.py` with the two `two-games/game.log` paths under
`build/render_compare/runs/{quiet-before,quiet-after}`. Both sessions passed. The control included the
HUD fix and instrumentation. The runs were sequential with builds idle. Times are CPU wall time in
microseconds for frames with model uploads.

| Metric | Control | Integrated |
|---|---:|---:|
| Model frames | 84 | 87 |
| Staging buffer growths | 504 | 6 |
| Frames with growth | 84 | 2 |
| Model bytes per frame, median | 3,360 | 3,360 |
| Mesh uploads | 8 | 8 |
| Peak resident meshes | 4 | 4 |
| Peak resident mesh bytes | 943,448 | 943,448 |
| World acquisition p95 / p99 | 15 / 18,915 | 1 / 16,910 |
| Graphics acquisition p95 / p99 | 0 / 1 | 0 / 1 |
| Scene median / p95 | 3,514 / 15,516 | 3,070 / 8,533 |
| UI median / p95 | 954 / 2,544 | 801 / 5,167 |
| Present median / p95 | 392,910 / 1,162,000 | 364,495 / 1,081,056 |
| Frame median / p95 | 398,547 / 1,179,890 | 376,010 / 1,086,322 |

Growth counts cover the CPU byte buffers for uniforms, pieces and states. Mesh bytes cover resident
vertex and index buffers. Per-draw GPU storage buffers and textures are outside that count. One pair
of fixture runs cannot establish a frame-rate gain. Profile presentation and capture readback separately
before changing lock order or scheduling. Check the multiplayer pause match settings before reviewing
the other UI changes for reference approval.

---

# Render R4 handoff after batches 11 through 13

Local `rust` includes upstream through `58c4ab85ac`, both lobby PRs and the corrections through `ce58be67dd`.
The batch 10 handoff below is historical. Its worktree cleanup and next-lane instructions applied to that batch.

## What changed

- **11** (`1b07a4ca3c`). The game takes the world lock first and borrows one graphics system for the frame.
  Terrain, water, units, effects, UI and presentation use that borrow. Restore and deferred drops happen after it.
  Volcano generation uses the effect operation's draw list.
- **12** (`1427d819f2`). The run owns the display settings, capture hook and lazily initialized system. The graphics
  worker retains the owner. Startup, mode changes, capture and releases borrow a `SystemGx`. The old `RawGx`,
  `with_lent_gx`, global system lock and renderer entry points are gone.
- **13**. The renderer and loaders share the run's model cache and texture library. Effects retain their originating
  cache for release. Draw lists and scene state use GE enums for culling, blend factors, depth mode and comparisons.
  The library entry retains its graphics owner on the embedded world. Scenario and linked projectile inputs still
  convert raw handles at the simulation boundary.
- **Lobby**. PRs [19](https://github.com/Protryon/empire_earth_next/pull/19) and
  [20](https://github.com/Protryon/empire_earth_next/pull/20) were merged locally. The merged code uses the
  current world and slot accessors, clears transient difficulty when reusing a slot and reads the 0.287 native
  lock byte after the map name. The standalone archive uses flag bit 3 for a locked difficulty. Older unlocked
  archives keep their encoding.

## Verification

| Batch | Rust tests passed | Seed 2, same inputs | Core render comparison against batch 10 |
|---|---:|---|---|
| 11 | 10,057 | 7,879 identical lines | 27/27 within tolerance |
| 12 | 10,059 | 7,879 identical lines | 27/27 after repeating stone |
| 13 | 10,148 | 7,879 identical lines | 27/27 after repeating revealed and nano |

All three batches passed the unsafe ratchet, both builds, the tour, AI game and LAN game. The repeats cleared
the known row-814 strip. Batch 13's model gate matched 7,104/7,104 digests. The new scene reference is
`build/render_compare/runs/batch13` in the main checkout.

For batch 13, the reference executable and original AI files came from `58c4ab85ac`. With the merged AI files
the folder hash on the first trace line changes from `3ac7d2ad` to `673db156`. All 7,878 following lines match.
The old executable logs three extra warnings if given the new manifest because it predates `lobby_difficulties`.

### Iced visual checks remain red

Both live and blank-glyph exercises passed. The frozen-reference comparison in `tools/gates.sh --iced` failed.
The control was the batch 10 test executable in sharp-canyon. No limits, masks or frozen images were changed.

| Exercise | Control failures | Batch 13 failures | Newly failing views |
|---|---:|---:|---|
| Tour | 1/8 | 1/8 | None |
| Iced | 22/70 | 22/70 | None |
| Lobby | 8/24 | 11/24 | host-staging-host, host-staging-ready, joiner-staging-joiner |

PR 20 changes the staging controls. Diplomacy already failed and its total drift increased from 0.35% to
0.67% with the new computer selector. The editor tab body measured 8.54% on the control and 8.55% on batch 13
against a 5% limit. Review the new controls separately from the existing HUD and editor reference differences.
Reports are under `build/gates/iced_compare/{tour,iced,won}`, with the controls under
`.dev/worktree/sharp-canyon/build/iced_r4base_{tour,iced,won}`.

The initial combined check also caught an old player offset assertion and missing startup ownership for embedded
sessions. Both were fixed and the Rust gate rerun. The scene and UI runs use the same executable driver paths as
the final builds. The later startup fix is specific to library callers. The final seed 2 comparison and traces are
in `build/r4-validation/ref13`.

## Remaining ownership work

The legacy game callbacks still locate the active run through a weak registration in `ee_game::graphics_owner`.
Only one registered game run is supported. Pass the owner through the remaining platform, startup and simulation
callbacks before removing that registration. Keep the nested-access tests and exercise a real map and lobby on
changes to acquisition order.

---

# Render R4 lanes: handoff (2026-12-17)

This is where the next coordinator of the idiomatic-renderer work starts. The work follows `docs/idiomatic.md` on
`ee_render` and the render side of `ee_game`. The detailed design, each round's notes and the plans are in
`docs/progress/renderer-simplification-plan.md`. This page gives the state, the open work and how the work was run.

## State

- **`rust` (`origin/rust`)** holds batches 1 to 10. Batch 10 was pushed as `e5126f5a62`, merged with `origin/rust`
  (480 commits from the other lanes; clean merge, workspace clippy `-D warnings` and rustfmt clean).
- Batch 10 passed the full checks at `2a2dd6a9a6`, before p0-gamecpp's last slice and the `origin/rust` merge:
  - the rust gate (9,877 tests);
  - both builds;
  - oracle seed 2 identical (7,879 lines);
  - render_compare core: 27 of 27 shots at 0.0000% against batch 9. The new reference run is
    `build/render_compare/runs/20261217-194708-batch10-2a2d` in the sharp-canyon worktree;
  - `GATES PASS`;
  - the ratchet, with no rises;
  - eemodel cppgate, 7,104 of 7,104 digests equal.
- Batch 10 holds these tips:

  | Lane | Tip | What |
  |---|---|---|
  | p0-gamecpp | `459247ac2a` | Save chunks, checksum sets and the save header behind their own locks (`with_header` / `edit_header`); `at_head_mut` users 79 ÃƒÂ¢Ã¢â‚¬Â Ã¢â‚¬â„¢ 46. The last slice (`2c4b49eb52`..`459247ac2a`) passed the lane gate only |
  | r4-dx7 | `e2bce81786` | `GameMedia { models, textures }` behind one temporary static; gobj_media, effect_reads and raster_direct take the model cache as a parameter |
  | r4-ge | `f065c8762c` | Typed GE surfaces and rasterizers end to end: no `from_handle` left, GE has 0 unsafe fns |
  | r4-gfx | `35ff8059b7` | Effect-queue draw, queue fill and units passes run in the held `System`; typed effect batches, tag kinds, decals and goals |
  | r4-gx | `727deba8bb` | Render passes on the held `System`, the `EffectQueue` enum, the step (d) section of the plan |

- No lane has unmerged work. The lane worktrees (`C:/Users/max/Desktop/empire_earth_next-<lane>`: `r4-gx`, `r4-ge`,
  `r4-gfx`, `r4-dx7`, `r4-geval-3`, `p0-gamecpp`) can be removed with their branches; everything on them is on `rust`.
- The next coordinator starts new lanes from `origin/rust`. Run the next batch's full checks against the batch 10
  render reference above.

## The goal and how far it got

The goal is idiomatic Rust in the renderer: no global renderer state, typed values instead of integer codes and
addresses, ownership instead of raw pointers, and as little `unsafe` as possible. Byte-identical output is not
required, but oracle seed 2 must stay identical.

### The global graphics system (renderer-simplification-plan.md, "Design note: the graphics system without a global")

- **(a) done:** one plain `Mutex`, no `RefCell`s.
- **(b) done:**
  - GX calls are `System`/`Display` methods, and `SystemGx` borrows the system.
  - dx7 takes `&mut G: Gx` everywhere; no `RawGx` is left in dx7 or ge.
  - GE releases are explicit `destroy(gx)`/`release(gx)` calls, not drop-time releases. A video-mode change needs the
    old swap chain gone first, so the release must happen at a known point.
- **(c) mostly done:**
  - The cross-thread users don't lock the global any more:
    - render stats and map teardown are `DisplaySettings` fields;
    - the model cache queues its releases and drains them at frame start;
    - the texture library is separate from the `Renderer` (`TextureLibrary`, its own lock);
    - lights are cleared through `Gx::remove_all_lights`.
  - `System` is public.
  - These take `&mut System` and don't lock inside:
    - the frame's begin, end, passes, pointer and world2d;
    - `ro_models::held::*`;
    - the iced frame (`draw_frame`), the lobby frame, the minimap poll, the arrow, the lasso and the overlay;
    - the draw-list replay;
    - the effect-queue draw and fill;
    - the units passes.
  - Off-thread users borrow the system through `rts::graphics::with_lent_gx` while the graphics thread is paused, or
    queue their releases (`rts::graphics::release`).
- **(d) open (owner r4-gx):**
  1. The frame driver owns the `System` and the `GameMedia` and hands them down.
  2. The remaining `with_renderer`/`with_system` callers take the held `g`: `ro_views`, `render_object` and
     `ro_units`, and `rts/graphics.rs`'s game frame.
  3. The effects' step, set-up and load paths (`call_op`, `step_at`), `ro_media::live` and `raster_direct::reference`
     still lock per call (r4-gfx's round-6 notes list them).
  4. `Rast::with_dx7` and `with_lent_gx`'s `RawGx` go when nothing outside the frame needs them.
  5. Delete the `OnceLock`, `lock()` and the `with_*` entry points.

  After (d), r4-dx7's model-cache plan steps 2 and 4 follow:
  - the Renderer keeps the `Arc<ModelCache>` next to the textures;
  - effect_obj's `release_model` takes the cache from the held tables;
  - the fallbacks `model_info`, `tag_point` and `reference` go;
  - `cache()` and `media::current()` go. Make `current()` panic before `install()` instead of making a default.

### Numbers

These numbers come from the lane reports, so they are approximate: the lanes ran the census at different times and
some counted with grep. Rerun `tools/port/unsafe_census.py` for exact values.

| Measure | Earlier in R4 (2026-12-16/17) | At handoff |
|---|---|---|
| ee_render unsafe blocks (census, non-test) | 59 | 17 |
| ee_render untyped functions | 108 | 61 |
| ee_render integer dispatch | 63 | 6 |
| GE raw-pointer uses | 92 | 16 |
| dx7 `c_void` | 11 | 0 |
| ee_game unsafe blocks | 40 | 47 |

The ee_game rise is p0-gamecpp's audited record helpers (`with_physics`, `with_terrain`, the state and
environment owners). The owner accepted it: idiom wins over the unsafe count.

## Open work by lane area

- **gx / renderer (r4-gx):** step (d), above.
- **gfx (r4-gfx):**
  - the per-call locks listed in round 6;
  - `release_model` off the global, once r4-dx7's `e2bce81786` and r4-gfx's `5116f7091f` are together (they are in
    batch 10);
  - the remaining `GraphicEffectId::from_handle(usize)` call sites, about 12;
  - the effects still hold a unit handle next to its `UnitId`, because ee_sim's effect-unit API takes the pair. The
    ee_sim side is a follow-up for an ee_sim owner, listed in the plan doc. Keep ee_sim edits light.
- **ge (r4-ge):** typed GE surfaces (`HeldSurface`, `SurfaceShell`, `Release::Surface`) and rasterizers
  (`RasterizerId`) end to end, then delete `Shared::from_handle`/`SurfaceShell::from_handle`. What is left in ge
  outside `cppobj`'s audited boundary has a reason to stay: game_hosts' two box frees, rastobj's two record borrows,
  and texobj_tests' re-entered manager.
- **dx7 (r4-dx7):** essentially empty. One `unsafe` block is left (`locked_bytes`, which has to stay). The lane only
  has the model-cache steps after (d).
- **geval (r4-geval):** what is left needs enums that don't exist yet:
  - the culling, compare, Z-buffer and blend constants, which wait for (d);
  - the unit type and category codes (`RO_TYPE_*`), which belong in ee_sim;
  - a UI-state enum (`GU_STATE_NO_PANELS`).
- **gamecpp records (p0-gamecpp):**
  - 59 `at_head_mut` users are left. Next by count: the persist helpers (`persist_parts` 8, `persist_world` 7), then
    the map tiles (`rts/map.rs`, `gamecpp/map.rs`, 7), then the rest.
  - The `uc`/`stats` readers in render-lane files are on hold, by the owner's request.
- **Out of scope:**
  - The old UI screens (ui_objects, ui14a, ui15a, hud, chat_line) carry about 120 raw pointers, but iced replaces them.
  - ee_sim and the WON code get light touches only.

## How the work was run

- **Lanes:** Opus subagents, one per area, each on its own branch and worktree. Lanes never push and never merge into
  `rust`; the coordinator batches their tips.
- **Lane checks** (the owner's rule: basic checks on lane branches, full checks per batch):
  - `rust_build.py gate` through the gate queue, then `tools/port/unsafe_census.py --ratchet <base>`:

    ```
    EE_HARNESS_SLOT_ROOT=C:/Users/max/Desktop/empire_earth_next/build/gate-slots EE_HARNESS_SLOTS=2 \
    CARGO_BUILD_JOBS=4 CARGO_INCREMENTAL=0 \
    python -I tools/harness/slot.py run --owner <lane> -- python -I tools/rust_build.py gate
    ```

  - Keep `CARGO_BUILD_JOBS=4` and two slots. Six concurrent gates ran the 32 GB machine out of memory.
  - Delete `build/rust/debug` and `build/cargo-test` after each gate (the disk once fell to 3 GB).
  - Never kill processes by image name.
- **Batch checks** (a checker agent on `render-batch`):
  - the rust gate;
  - `tools/build_game.py -j 4`, both the release and the `--test-profile` build;
  - oracle seed 2 (`sim_oracle.py`) against an EE-SIM built at the batch's `rust` base in a temporary detached
    worktree;
  - `render_compare` core against the previous batch's run (the reference is
    `build/render_compare/runs/20261217-182413-batch9-9e9d`);
  - `bash tools/gates.sh`;
  - the ratchet against the base;
  - `tools/eemodel/eemodel.py cppgate` when model loading changes.
- **Known render noise:** the row-814 strip (0.0202%), volcano lava streaks (up to about 1.45%), and GX read-back
  timeouts under load. Rerun a failed shot once.
- **Push:** merge `origin/rust` into `render-batch`, run clippy, then `git push origin HEAD:rust`.
  - Other machines push gamecpp changes to `rust` often, so the merge regularly conflicts in ee_game's gamecpp,
    physics and sim_driver files. p0-gamecpp resolved those merges on a side branch, because it knows the record
    code: keep rust's logic, re-apply the accessors on top, keep r4-gfx's types.
- **Merging:** git rerere is on and shared, so recorded resolutions come back. Most doc conflicts are both sides
  appending; keep both. A union script that drops the base section and keeps ours then theirs worked; watch for
  duplicated sections afterwards.
- **Lessons:**
  - **Semantic conflicts.** Lane tips that merge cleanly can still conflict in meaning. Batch 7 panicked in game
    ("the graphics system is locked again"): one lane moved the model cache's release into the held frame, and the
    cache's `Drop` locked the system again. Nothing in `cargo test` caught it.
  - **Lock guard in tests.** r4-gfx added `gfx::raster::no_system::held`, a stand-in held system under which a nested
    `with_system`, `with_live` or `scene` fails `cargo test`. Wrap new held-system paths in it.
  - **Getting a stack.** The panic aborts with an empty backtrace (`panic=abort`). To get one, temporarily print
    `Backtrace::force_capture()` at the assert, build `--test-profile`, and run the AI game through the slot queue
    with `_NT_SYMBOL_PATH` pointing at the `.pdb`.
  - **CRLF files.** Some gfx files are stored with CRLF; keep them that way. `.gitattributes` is `* -text`.
    `cargo fmt` rewrites them to LF, so check `git diff --shortstat` against `--ignore-cr-at-eol`.
