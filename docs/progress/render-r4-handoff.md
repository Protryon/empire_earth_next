# Render R4 lanes: handoff (2026-12-17)

This is where the next coordinator of the idiomatic-renderer work starts. The work follows `docs/idiomatic.md` on
`ee_render` and the render side of `ee_game`. The detailed design, each round's notes and the plans are in
`docs/progress/renderer-simplification-plan.md`. This page gives the state, the open work and how the work was run.

## State

- **`rust` (`origin/rust`)** holds batches 1 to 9. The last push was batch 9, `9e9d252ecb`.
- **`render-batch`** (local branch, worktree `.dev/worktree/sharp-canyon`) is batch 10: `rust` plus the tips below.
  It builds, and workspace clippy `-D warnings` and rustfmt are clean. Batch 10 has **not** had its full checks; that
  is the first job (see "Next steps").
- Batch 10 holds these tips:

  | Lane | Tip | What |
  |---|---|---|
  | p0-gamecpp | `ce2a71c3cf` | Save chunks and checksum sets behind their own locks; `at_head_mut` users 79 → 59 |
  | r4-dx7 | `e2bce81786` | `GameMedia { models, textures }` behind one temporary static; gobj_media, effect_reads and raster_direct take the model cache as a parameter |
  | r4-ge | `17d0c1c63b` | The rasterizer record behind two closures; the texobj test replay without a raw pointer |
  | r4-gfx | `668e4c6954`, `35ff8059b7` | Effect-queue draw, queue fill and units passes run in the held `System`; typed effect batches, tag kinds, decals and goals |

- Tips gated but **not** in batch 10. Merge them into `render-batch` before running the checks:
  - **r4-gx `04217c2963` or later:** step (d) prep, and `EffectQueue` (`9b5691323c`). It clears the one-point
    ee_game `int_dispatch` rise (787 → 788) that r4-gfx's `effect_queues_draw_in(g, kind: u32)` brought in.
    Expect overlap with r4-gfx in `rts/render_objects.rs`, `ro_terrain.rs` and `shadows.rs`.
  - **r4-ge:** its latest gate (typed GE surfaces and rasterizers) was still running at handoff. Use the branch tip
    only if its report says the gate passed; otherwise `17d0c1c63b` is its last gated tip.
  - **p0-gamecpp:** the persist-helpers slice, if it reported a gated tip. Otherwise `ce2a71c3cf`.
- Each lane has a worktree at `C:/Users/max/Desktop/empire_earth_next-<lane>`, on branches `r4-gx`, `r4-ge`,
  `r4-gfx`, `r4-dx7`, `r4-geval-3` and `p0-gamecpp`. Remove them once their tips are on `rust`.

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
