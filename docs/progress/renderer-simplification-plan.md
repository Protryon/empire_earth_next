# The renderer: one wgpu renderer in place of GE → DX7 → GX

A plan to retire the three emulation layers the port kept from the original (the Graphics Engine, the DX7 display
plug-in and GX, the DirectDraw7/Direct3D7 emulation on wgpu) and draw the game through one renderer written for
wgpu. Checked against the code at `rust` 57d0adb41 (2026-12-07). It complements docs/MODERNIZATION_PLAN.md H11 and
H12 (texture compression, rendering upgrades), which become easy after it.

**Why:** the port did what PORT_LEARNINGS "DirectX -> wgpu: GX" said: "port the API, not the renderer; a later Rust
renderer can still redesign from the GX contract". Now there is no C++ left, and the cost of that choice is:
- three stacked state caches (GE's 16 state fields → DX7's 25 render states and 11 texture-stage states → GX's
  160-entry render-state array and 20 texture-stage states), then a pipeline key;
- D3D7 immediate mode: every draw's vertices are copied into a per-frame ring (16 MB vertices, 4 MB indices,
  8 MB uniforms); no mesh lives on the GPU; terrain and models are re-sent every frame;
- one fixed-function WGSL shader emulating D3D7 T&L (8 lights, material, vertex fog, the stage combiner);
- surfaces with CPU and GPU copies for DirectDraw blits and locks;
- 12 host-op enums, `cpp_shims!` traits and `*mut c_void` handles from the C++ seams;
- about 2,300 lines with `unsafe` (ee_render 1,933; the render glue in `ee_game` about 370);
- 56 golden files (117k lines) captured from the C++ that pin the emulation, not the picture.

## Where things are

`crates/ee_render`: 111,605 lines (about 30k test).

| module | lines (non-test) | unsafe | what it is |
|---|---|---|---|
| `gfx/` | 36,769 | 482 | the game's graphics thread: camera, pointer, render objects, picker, minimap math, ~40 effect kinds |
| `ge/` | 19,129 | 933 | the Graphics Engine's objects: rasterizer base, models, textures, 2D objects, terrain mesh, hit tests |
| `dx7/` | 11,491 | 437 | the DX7 plug-in: GE state → D3D states; 2D, model, terrain, water, text draw paths |
| `gx/` | 7,867 | 28 | DirectDraw7/Direct3D7 on wgpu 27; `gpu.rs` is the wgpu backend |
| `openformats/` | 4,383 | 48 | glTF and PNG import into GE's model store; JPG/BMP surfaces |
| `geval/` | 1,921 | 5 | GE value types (viewport, vertex arrays, field stream) |

A draw travels: `ee_game` render objects (`rts/render_objects.rs`, bodies in `gamecpp/ro_*.rs` and `gfx/ro_*.rs`)
→ the `gfx::raster::Raster` trait (88 methods) → GE objects → the DX7 rasterizer (12 `ee_dx7r_draw_*` entry points;
terrain and water are called directly from `gamecpp/rast.rs`) → the `dx7::api::Gx` trait (43 methods: blt, flip,
lock, SetRenderState, DrawPrimitiveVB...) → GX's objects → the `gx::Backend` trait (19 methods) → `gx/gpu.rs`.

What else matters:
- **Sim data lives in the renderer.** `ge/tmobj.rs`, `ge/terrain.rs` (heights, normals, line hits),
  `ge/terrain_mesh.rs` (fog of war, its file codec), `ge/map_raise.rs`, `ge/physical*.rs` (hit tests) are
  deterministic code the sim and the editor use (31 `ee_game` files). The camera's update runs in the sim tick.
  The renderer reads a snapshot for units, players, map and camera (docs/progress/r5a3-the-renderer-reads-a-snapshot.md);
  effects' own state, terrain heights and see-through flags are still read live.
- **In-world 2D is not UI.** Unit bars, labels, screen lines, the selection box and the minimap use the same 2D
  bodies (`dx7/draw2d.rs`) as the old UI. The iced migration (phase 3) deletes the UI's use of them, not them.
- **Text** is rasterized on the CPU (`gx` `draw_text_*`, `ee_base/src/plat_ui/ttf.rs`) into a GX surface.
- **The pointer** is drawn by save-under / draw / restore-under blits (`gfx/mouse_frame.rs`), plus a pointer thread
  drawing straight to the screen (`rts/mouse_pointer.rs`).
- **The lobby** (`ee_won_gui`) draws in software and `rts/graphics.rs::render_lobby` blits it letterboxed.
- **Test hooks:** `frame.bmp` capture (`gx::ffi::test_set_present_hook`, `test_read_frame`;
  `fixture/poll.rs`), the harness's rendering checks (`session_exercise.py::check_rendering`), `EE_GX_NULL3D`
  (`--no-render`), `EE_GX_STATS`, `EE_GX_CHECK_PRESENT`, `EE_DRAW2D_DIGEST`, `EE_RENDER_CAPTURE` (RFIL,
  `tools/rfil.py`), `tools/iced_compare.py`.
- **The test profile** renders through the same wgpu path (DX12 → WARP without a GPU; `EE_WGPU_FALLBACK`).
- **iced** draws into GX's back buffer through `Gx::draw_overlay`, after the frame and before the pointer.

## The target

- **One `Renderer`** owning the wgpu device, queue, surface and the frame's targets (colour, depth). It is the only
  user of wgpu outside `ee_iced`; iced draws through it (the overlay hook moves here).
- **A frame description, built on the CPU, tested without a device.** Each frame, the render thread turns the sim
  snapshot and the camera into typed draw lists: terrain chunks visible, model instances (model, frame, transform,
  player colour, flags), effect particles and quads, sky, shadows, in-world 2D (bars, labels, rings, the selection
  box, lines). No GE objects, no render states: each list says what to draw, each pass knows how.
- **Passes, each with its own pipeline(s) and WGSL**, in this order: sky → terrain → water → shadows → models →
  effects → in-world 2D → iced → pointer. Persistent GPU resources:
  - terrain in chunks, uploaded when the map changes (the editor raises and paints), fog of war as a texture
    sampled by the terrain shader instead of per-vertex colours;
  - models uploaded once at load (glTF already); frame blending on the GPU; instancing per model;
  - textures uploaded once, mipmapped (H11's compressed formats fit here later);
  - effects as instanced quads from a per-frame instance buffer.
- **The look is kept**: the same lighting model (directional light, ambient, the original's material), the same
  fog curve, the same blending per pass, so the frames compare. Improvements (MSAA, HiDPI, H12) come after, or
  inside R3 only with the owner's direct approval of each one.
- **Text** through the glyph renderer iced already ships (`iced_wgpu`'s, cosmic-text) or `glyphon` on the same
  device, not CPU rasterizing into surfaces.
- **The pointer** as a sprite drawn last (and later winit's hardware cursor, MODERNIZATION_PLAN E2); no save-under,
  no pointer thread.
- **No DirectDraw:** no CPU surface copies, no lock/unlock except explicit read-backs (the capture hook, the
  minimap's texture upload).

## Phases

### R0. Move the sim's data out of the renderer (first; also good on its own)

- Terrain heights, normals and line hits, the terrain mesh's fog-of-war state and its codec, `map_raise`, the
  physical hit tests and the camera's sim-tick update move from `ee_render/ge` and `gfx` into `ee_sim` (or
  `ee_data` for the codec). `ee_render` keeps only what it draws.
- The renderer reads terrain heights and fog through the snapshot (closes r5a3's open items).
- The picker keeps its CPU geometry: a pick becomes an order, so its results must not change.
- Proof: the oracle seeds 2-7 identical (this is a move, not a change), `gates.sh`, the editor tour.

### R1. References to compare against

- A fixed set of scenes captured as `frame.bmp` from today's renderer: a seeded game at set PTs, camera
  positions and zoom levels, fog explored/unexplored, water, night/sky, many units, effects (fire, projectiles,
  calamities), the editor's terrain tools, each epoch's look. A tool (an `iced_compare.py` sibling, or that tool
  generalized) runs both renderers over the set and writes three-panel diffs and a report.
- RFIL captures (`EE_RENDER_CAPTURE`) for the draw-level view.
- **Golden policy:** the C++-captured goldens of `ge/`, `dx7/` and `gx/` retire with their layer, after any
  assertion about *what* is drawn (not *how*) is moved into frame-description tests. The scene references and the
  frame-description tests replace them. Byte-identical frames are not required (owner rule); every difference is
  explained in the merge notes.

### R2. The skeleton beside the old renderer

- `crates/ee_render/src/renderer/` (the same crate, owner's decision): `Renderer`, the frame targets, the
  capture hook, stats, the overlay for iced. A switch `render.engine: classic | wgpu` in `config.yaml`
  (default classic), one flag as `ui_iced` does.
- With `wgpu` selected, the new renderer owns the frame; features not yet ported are drawn by the old path into the
  same colour and depth targets (GX gets its targets from the new renderer, as iced does today in reverse), so
  every R3 step is playable.
- Unit tests: frame-description logic with no device; pass tests on wgpu's fallback adapter (WARP on Windows,
  llvmpipe on Linux) where present, with pixel hashes, skipped with a message where no adapter exists.

### R3. The passes, one merge each

In this order (each switches its feature to the new path under `render.engine: wgpu`, passes the scene references,
and deletes nothing yet):
1. sky, stars, clouds;
2. terrain (chunks, fog-of-war texture, the editor's grid and highlight, the visible-tile plan reused from
   `ge/terrain_visible.rs` until a GPU-culling version proves itself);
3. water;
4. models (units, buildings, trees; selection rings);
5. ground shadows;
6. effects (the ~40 kinds keep their state code in `gfx/effect_*.rs`; only their output changes, from `Raster`
   calls to instance lists);
7. in-world 2D: bars, labels (GPU text), screen lines, the selection box (out of `ee_ui`'s `EEUICSelectUnits`);
8. the minimap as a texture the iced HUD shows; portraits likewise;
9. the pointer as a sprite.

Then `render.engine: wgpu` becomes the default; the old path stays one main merge as the fallback.

### R4. Delete

Execute R4 in this order so `ge/` and `dx7/` are never deleted out from under live callers:
1. **Load glTF straight into `MeshTable` (`openformats/`)** first, so models no longer flow through the GE bridge
   (`gamecpp/ro_models.rs` recorder, `dx7/draw_ffi.rs` `GeModels`).
2. **Move remaining sim/editor reads off `ge/` into `ee_sim` / `ee_data`** (keeping `oracle` seed 2 identical):
   - `ge/physical*.rs` model-triangle hit tests (combat's line test);
   - `ge/tmobj.rs` visibility/stats reads (`ambient_io.rs`, `ro_views.rs`);
   - `ge/pixel.rs` `pack_float` (`app/minimap.rs`);
   - `geval/values.rs` save/load codecs (`sim_host.rs`).
3. **Handle `screens/cu_direct.rs:173` (`cu_model_draw`)** (old UI `EEUICCommandUnits` 3D command-target marker):
   route through `ModelDraws` if R4 precedes `iced` Phase 3, or keep that path until `iced` Phase 3 removes
   `cu_direct.rs` along with `ee_ui`.
4. **Keep old-UI 2D paths** (`ee_ui` forms, `screens/*`, `ee_won_gui`, `render_lobby`) until `iced` Phase 3 — R4
   must not delete them.
5. **Delete the retired emulation layers**: `dx7/`, `gx/` (keeping only what the new renderer reuses: adapter
   selection, `EE_WGPU_*` switches), `ge/`'s draw objects, `geval/` where unused, the `Raster` trait, the 12 host-op
   enums, `ge/game_hosts.rs`, the render `cpp_shims!` (`GraphicsCpp` and friends), the render glue in
   `ee_game/src/gamecpp` (`rast.rs`, `ro_models.rs`, `ro_views.rs`, `ro_lists.rs`, `gfxops_direct.rs`,
   `render_to.rs`, `effect_host.rs`, `render_object.rs`) and `rts/ge_direct.rs`, `rts/mouse_pointer.rs`,
   surface-based text, `mouse_frame.rs` and the pointer thread, `EE_GX_*` switches without a successor,
   `EE_DRAW2D_DIGEST`, and the retired goldens.
6. The census should show `ee_render`'s unsafe near zero (the wgpu API is safe) and `ee_game`'s render-glue crust
   removed (see the attribution and deletion tables below).

### R5. Then (MODERNIZATION_PLAN H11, H12)

MSAA, HiDPI, any resolution and aspect ratio, compressed textures, and whatever the owner wants beyond the
original's look. Each is a small change on the new renderer.

## Ordering with other work

- **R0 and R1 can start now.** Neither touches drawing.
- **R2 and R3 after the iced phase 3** if possible: the old UI's 2D paths are then deleted, not ported. If R3
  starts earlier, the UI's 2D keeps going through the old path until iced removes it.
- **E1/E2 (winit):** the new renderer takes its surface from whichever window exists; switching SDL → winit
  changes only where the raw window handle comes from.
- **The unsafe burndown:** once this plan is approved, stop burning down unsafe in `dx7/`, `gx/`, `ge/`'s draw
  objects and the render glue in `ee_game`: R4 deletes them. This supersedes the iced plan's note that burndown
  effort goes to `ee_render` (3D). Burndown in R0's moved code (terrain, hit tests, fog) is still worth it.

## Checks per merge

- Both cargo builds; `tools/rust_build.py gate` with Windows clippy; the census ratchet.
- `gates.sh` (tour, AI game, LAN game).
- The scene references (R1): `render_compare.py` on `core` (including the `stone-volcano-later` crater glow check: the crater's red glow located in the reference capture itself — the largest patch of glowing red pixels inside the frame's 5-80% height band, any capture size — at most `5%` of it differing; it fails when the reference shows no glow; `tools/render_compare_tests.py`; on the Windows bad builds `36b992b3f`..`d94d72fd4` it reads `100%`, `FAIL`), `extended`, and `two-games` (verifying Game 2 retains `>= 0.9x` Game 1's static draw share with `0` steady-frame dynamic rebuilds; on pre-fix `0acc2ec91`, `Renderer::clear_meshes()` called `ModelStore::clear()`, dropping Game 2 `static_draws` to `0` and failing `SCENE assert_static_draws: expected static_draws > 0 in game 2`), with the report attached to the merge notes and every difference explained.
- Retail glTF differential collision tests (including `EeGeModel::store_loaded` -> `World::collision` vs GE arrays): `EE_DATA_ROOT=<data-root> cargo test -p ee_render openformats::find::tests::gltf_differential_collision_retail -- --nocapture 2>&1 | grep "RETAIL_GLTF_DIFF: PASS"` (verifying `air_a10_10.gltf`, `air_apache_10.gltf`, and `bld_capitol_15.gltf`; emits `RETAIL_GLTF_DIFF: PASS (3 models)` vs `RETAIL_GLTF_DIFF: SKIP (no data root)`).
- The oracle, seed 2 at least: nothing here may change the sim (R0 most of all).
- macOS once per R3 merge (Metal): `xbuild.py`, an ASan `ai-game`, a capture.
- The full check only at main merges.

## Don't

- Don't port the D3D7 emulation into the new renderer under other names (no render-state arrays, no
  fixed-function uber-shader with 160 states): each pass has the few states it needs.
- Don't move sim data back into the renderer, and don't let the renderer write anything the sim reads.
- Don't change the picker's results.
- Don't turn addresses into handles or handles into addresses (owner rule): models, textures and terrain chunks
  get typed ids into the renderer's own tables.
- Don't touch `ee_ui`, `ee_won_gui` or the screens' 2D beyond what R3.7 moves out.

## Owner decisions (2026-12-07)

1. **The look:** the original's lighting, fog and blending are kept by default. An improvement inside R3 is
   allowed only when the owner approves that specific change directly (ask before merging it; a lane does not
   decide it). Everything else waits for R5.
2. **Feature by feature** behind the one switch (`render.engine`), always playable, one pass per merge.
3. **The same crate:** the new renderer is a module of `ee_render` (`ee_render/src/renderer/`); R4 deletes the
   old modules around it.

## Done when

- One renderer on wgpu; no GE, DX7 or GX layer; no CPU surface copies; meshes and textures live on the GPU.
- Every pass's frame description is unit tested; every pass has pixel tests on the fallback adapter.
- The scene references match or every difference is explained; `gates.sh` and the tour pass with the new renderer
  as the only one.
- ee_render's unsafe near zero; no render host ops, render `cpp_shims!` or render C-named functions left.

## Status

- 2026-12-07: written. Nothing started.
- 2026-12-07: the owner decided the open questions (same crate, feature by feature, R3 improvements only with
  direct approval).
- 2026-12-07, lane `r1-renderer`, R1: the reference scenes. `tools/render_compare.py` (`run` a set, `compare` two
  runs, `ab`) over `tools/harness/render_scenes.py` (set `core`: seed 7, Small Continental, one computer; the
  Prehistoric home at four zooms, the fog's edge, unexplored land, a volcano and its aftermath, a later PT; the
  revealed map's coast, open water, an island, the sky at the map's corners, a forest, an overview; the Middle,
  Industrial and Nano Ages' starts; the scenario editor's painted terrains, raised ground, hills, units and brush).
  Each shot is taken by `fixture_game.py --exercise scenes` with the simulation halted at its PT, the graphics
  thread's clock frozen (the cloud, water and grid clocks restarted), the camera placed and updated, the pointer
  held, the terrain's colour fractal seeded with 1. Two classic runs: 17 of 27 shots within 0.05% of their pixels
  (most 0), the rest the noise floor a pass's report is read against: water (its animation frame and the ambient
  fish, seeded by the clock: 9-20%), the volcano's particles (1-3%), the editor's shots (1-4%), a few epochs'
  ambients (<1%). Pinning the water needs a TEST ONLY restart in `ge/tmobj.rs` (R0's file). References stay
  under `build/render_compare/` (retail media: never committed).
- 2026-12-07, R2: the skeleton. `ee_render::renderer` (engine switch, frame plan, frame description, typed ids, the
  quad pass as the template, the read-back, stats `EE_RENDER_STATS=<n>`); it lives beside GX's device
  (`gx::ffi::with_renderer`), gets the scene's colour and depth targets between GX's submissions
  (`gx::ffi::draw_into_frame`), and routes the iced overlay. `config.yaml` `render.engine: classic | wgpu`
  (default classic). Every RenderScene asks `rts::frame::classic(pass)`; nothing is ported yet, so both engines
  draw the same frames.
- 2026-12-07: R0 (branch `r0-sim-data`): the terrain is `ee_sim::terrain::TerrainField`, owned by the map
  (`ge/terrain.rs`, `ge/terrain_mesh.rs`, `ge/map_raise.rs` moved; `tmobj.rs` keeps the frame and reads the field);
  oracle seeds 2-7 identical, the mesh golden's digests unchanged. Not moved: `ge/physical*.rs` (the combat's
  unit-to-unit line tests walk the renderer's model triangles: model collision geometry has to become sim data
  first), the camera (a viewer's state; the sim does not read it). The renderer still reads the map's terrain in
  place (the snapshot holds the map, not a copy).
- 2026-12-07, lane `r1-renderer`, R3.1: the sky. The reference scenes' freeze also restarts the water's animation
  (its last step time is shared by every terrain mesh the process made), the water's ripple clock (`sWaterTime`)
  and the trees' sway clock. `renderer::textures` (PNG once, MIP chain when trilinear, uploaded at first use, by
  name and typed id) and `renderer::sky` (`SkyDraw` in `FrameDesc`: the meshes from the terrain's frame start,
  `ro_terrain::sky_meshes`, the same facts as the classic models; the camera, view rectangle and ambients placed
  just before the scene, `place_sky`; `SkyPass`: depth 1..1 LESS_EQUAL no writes, no culling, opaque or blended,
  texture x lit vertex colour, D3D7 pixel centres). `Pass::Sky` is ported; the classic `RenderScene` keeps its
  states and skips its sky draws. Reference report classic vs wgpu: `map-sky-corner` and `map-sky-far` 0.0000%;
  every other shot within the classic noise floor. The noise floor now (two classic runs): water 0.0000%
  (map-water, was 9-20%), the forest 0.8% (was 4.6%: the sway), the rest the same kinds as before: a few terrain
  tiles' texture differing (map-forest, map-island, map-home-later, the editor's painted tiles: a tile texture choice
  not yet pinned; R3.2 must pin it), the volcano's particles (1.4%), the later ages' ambients (<1.5%). Not yet seen
  in a scene: the star boxes (no space map in set `core`), the textures' trilinear path (the test profile's
  setting is bilinear).
- 2026-12-07, lane `r1-renderer`, R3.2: the terrain. First the last classic noise pinned (TEST ONLY): a tile's base
  layer was its lowest texture address and the materials were drawn in address order (allocation order, differing
  run to run); under `EE_SIM_CAPTURE` (the scenes' switch, as the fractal seed) the plan orders textures by their
  first appearance over the texture sets (`terrain_visible::TextureOrder`). **The noise floor now** (two classic
  runs): every terrain shot 0.0000% (forest, island, overview, home-later, the editor's painted tiles: were up to
  3.7%); left: the volcano's particles (stone-volcano-later 0.05-0.9%), the later ages' ambients (middle-home-near
  0.02%), and the camera's zoom not settling before a shot (a whole shot at another zoom, flagged unsteady:
  industrial-home-near once in classic, three stone shots once in a wgpu run while two runs shared the machine;
  a harness issue, rerun the session).
  `renderer::terrain` + `terrain_pass`: the map's points (height, lit colour) in 64 x 64 chunks of a points texture,
  uploaded when first seen and when their texels change (`PointCache`: the editor's raises and paints, new lights);
  the fog of war's visibility and the underwater ripple of the visible window as a texture the vertex shader reads at
  each corner (the classic fog is per vertex: Gouraud, kept); the visible plan's polygons (`ge/terrain_visible.rs`,
  kept by the mesh) material by material in the classic map's order; the editor's brush and the map's coloured
  rectangles (highlights, no depth test). Lighting (`TerrainLights`, now the classic `Light`'s own arithmetic), the
  linear vertex fog over the camera's y, alpha blending for colour and alpha, depth LESS_EQUAL with writes, the
  terrain textures' sampling (clamped, linear, MIP bias -1, GX's filtering setting: MIP linear and anisotropy 8 at
  2) and MIP levels made by the classic's filtered copy. `Pass::Terrain` is ported: it is drawn at its place in the
  classic `RenderScene` (te_draw), between the sky and the grid. **Reference report classic vs wgpu** (core): every
  terrain and editor shot within 0.003% (max channel 1-2 on most: the per-corner byte rounding on the GPU); the
  differences: a few pixels where a building's base or a unit's feet meet the ground (stone-home-mid/later-mid
  0.0028%, home-far 0.0003%, map-home-later, map-forest 0.0003%: the terrain's depth is computed on the GPU from
  world points, the classic's from CPU camera-space points, so ties with the models' depth resolve differently),
  editor-hills 0.0002% (the same at a slope). Not yet on the new path: the editor's grid (`mGridMode`) and the map's
  grid runs (lines textured with the area-effect texture), still classic after the new terrain; the polygons are
  still the visible plan's per frame (the next step: each chunk's tile layers resident, drawn per visible chunk);
  water (R3.3).
- 2026-12-07, lane `r1-renderer`, round 4. **A blank game view on rust since 59b022549** (H1b wave 4: the clears
  got a `GERectangle`'s members in their own order; the game view's z buffer was never cleared and no 3D draw
  passed its depth test, both engines): found by the scenes, fixed on r1-renderer (8e2835510, `device_rect` with a
  test) and on rust (b74a06659). Every reference taken on rust between them shows the stale 2D picture; the R3.2
  report's references predate it. The tour now checks that the view follows the camera (`view_moves`). The scenes'
  shots wait for two frames in a row that agree (a frame begun before the camera moved, on a busy machine).
- Round 4, R3.3: the water. `renderer::water` (the plan's water polygons over the map's points; each water
  material's texture its animation frame, read at the water's scene; the shore's invisible polygons skipped) drawn
  by the terrain pass's water draw (`Pass::Water`): the wave's height in the terrain's window texture, the water's
  lit colour a uniform, depth LESS_EQUAL without writes, blending, fog and texture as the terrain. Drawn at its
  place in `EEROWater::RenderScene`, before the effects' water pass (queue 6), which stays classic.
- Round 4, R3.4 (first part): the units' scene's models. `renderer::models` + `model_pass`: meshes by key (name,
  sub-model path, counts) uploaded once with every frame and LOD; pieces recorded at each `model_draw` between the
  scene's `models(true)` and `models(false)` (the classic walk: transforms, LOD, visibility; the GE state of the
  moment as typed fields); frames blended on the GPU; like pieces in a row instanced; Direct3D 7's lighting
  arithmetic. `Pass::Models` is ported for the units, buildings, trees and map objects; still classic: the
  selection rings and area rings (their ring mesh is stored again per unit: needs a content key), the placements
  (a model and screen lines), the bars, labels and the effects' models. Stone session classic vs wgpu: every shot
  within 0.1% (unit edges; the classic is itself unsteady there) but stone-volcano 1.5% (the particles).
- 2026-12-08, R3.4b (`9fb4c2356`, `2f9bd919b`): tree parity, stage ops, colour key, mesh clearing, and `ee_render`
  census recovery. `MeshKey` gained a 64-bit FNV-1a `content_hash` over frame-0 vertices, LOD-0 indices, center,
  and LOD/material counts (fixing broadleaf/conifer canopy collisions and per-unit dynamic ring meshes); per-material
  `mip_map_bias`, `StageOp` (`Modulate`/`Diffuse`/`Texture`), `AddressMode` (`Wrap`/`Clamp`/`Mirror`), and
  `ModelState::color_key` (`t.a == 0.0` discard) wired from `GETStage` / `GERScreenState`; case-insensitive PNG
  lookup; `MeshTable::clear` + `ModelPass::clear_meshes` between games; typed `EeGeModel` accessors brought R3.4a's
  census rise back down. `core` 27-shot report: `map-overview` 9.08% -> 0.0006%, 26/27 shots <= 0.031%.
- 2026-12-08, R3.5 & R3.6 (`ef9227595`, `372e96b11`): ground shadows (`Pass::Shadows`, `renderer::shadows`) and
  effects (`Pass::Effects`, `renderer::effects` + `effect_pass`) on wgpu. Static and unit ground shadows reuse
  `ModelPass` with alpha blend, depth test `LessEqual` without depth writes, alpha test `> 0`, and no culling.
  Effects are ported by draw primitive (batched camera/ground quads + 3D effect models recorded in submission order).
- 2026-12-08, R3.7, R3.8 & R3.9 (`e33b69fb4`, `96581d687`): in-world 2D (`Pass::World2d`, `renderer::world2d` +
  `world2d_pass`: health/build bars, placement lines, selection box, floating labels via GPU text), minimap GPU
  texture (`renderer::minimap`, composited camera trapezoid for iced HUD), and pointer sprite (`Pass::Pointer`,
  `renderer::pointer`, drawn last after the iced overlay without save-under).
- 2026-12-08, R3 review blockers (`r3-grid-specular-inv`):
  - **Terrain grid, map grid-run lines, and 3D terrain polylines** (`te_grid`, `te_grid_lines`, `te_lines`) ported
    into `TerrainPass` (`Kind::Grid`: `LineList`, viewport depth `0..0`, depth test `Less` without writes, replace
    blend, Nearest+Repeat sampler for `AreaEffect` textures), eliminating the last 3D terrain draws on DX7 under
    `render.engine=wgpu`.
  - **Specular lighting** implemented in `ModelPass` (`ModelLight::specular`, `ModelState::specular`,
    `ModelPiece::{specular, specular_power}`), wired safely via `dx7::gx::device_light_specular` with exact
    D3D7/GX Blinn-Phong arithmetic in GE camera space (`H = normalize(dir_cam + vec3(0, -1, 0))`), clamped and added
    before fog.
  - **Default switched to `render.engine=wgpu`** (`crates/ee_game/src/app/settings.rs`: `mRenderEngine: 1`), keeping
    `classic` selectable in `config.yaml` as fallback for one main merge.
  - **Known gaps deferred to R4/R5**: chunk-resident terrain tile layers (visible plan polygons are still rebuilt
    per frame; R5 optimization), `Textures-4x` pack lookup in `renderer::textures` (classic pack override),
    and `EEUICCommandUnits` 3D command-target marker (`screens/cu_direct.rs`, part of the old UI layer; see R4
    inventory below).
- 2026-12-08, extended R3 visual parity fixes (`r3-visual-fixes`):
  - **R3.7 `World2dPass` viewport & D3D7 pixel centres**: `World2dDraws::viewport` carries the 3D scene viewport rect
    for viewport-local in-world draws (`depth_test_zero == true`: HP bars and placement lines), applying
    `scaled_viewport` and D3D7's +0.5px pixel-centre offset (`screen_to_clip_d3d7`), fixing the ~15–20px upward Y
    shift (`world2d-bars`, `pointer-3d`, `world2d-placement`, `world2d-dragbox`, `world2d-damaged-bldg`: all
    `<= 0.0053%`, minimap `0.0000%`).
  - **Editor grid lines (`te_grid`)**: classic `DrawTerrainGrid` leaves the last terrain material texture bound when
    no highlights were drawn, modulating the red grid lines at UV `(0, 0)`. `ro_views.rs` now inherits
    `order.last().and_then(|&(t, _)| t)` when `draw.highlights.is_empty()` (`editor-grid-mid`: `3.5820% -> 0.0010%`,
    `editor-grid-far`: `4.9601% -> 0.0006%`).
  - **Space planet cliffs & cliff-edge rims**: `load_cliff_textures` keeps `GETexture`'s default point filtering,
    `0.0` MIP bias, and 16-bit `A4R4G4B4` surface format (`pixel_depth: 16, has_alpha: true`). `MaterialDraw::point_sample`
    (with `TerrainPass::point_sampler` and `flags` bit 7 `no_mip_bias`) + `Textures::named_a4r4g4b4` (filtering MIP
    levels via `FormatOps(kPixelFormatA4R4G4B4)` and expanding `nibble * 17`) match classic bit-for-bit
    (`space-stars-farthest`: `4.2268% -> 0.0011%`).
  - **Extended reference report (`render_compare.py ab --set extended`, classic vs `wgpu`, all 15/15 shots `<= 0.0053%`, steady `yes/yes`)**:

| Shot | Diff % | Max Δ | Steady (A/B) | Minimap Δ |
|---|---:|---:|:---:|---:|
| `editor-grid-mid` | 0.0010% | 204 | yes/yes | — |
| `editor-grid-far` | 0.0006% | 147 | yes/yes | — |
| `ortho-home-mid` | 0.0046% | 109 | yes/yes | — |
| `ortho-home-far` | 0.0001% | 31 | yes/yes | — |
| `space-home-mid` | 0.0029% | 132 | yes/yes | — |
| `space-home-far` | 0.0013% | 42 | yes/yes | — |
| `space-stars-farthest` | 0.0011% | 24 | yes/yes | — |
| `trilinear-home-near` | 0.0028% | 144 | yes/yes | — |
| `trilinear-home-far` | 0.0001% | 31 | yes/yes | — |
| `world2d-bars` | 0.0039% | 76 | yes/yes | 0.0000% |
| `pointer-3d` | 0.0036% | 76 | yes/yes | 0.0000% |
| `world2d-placement` | 0.0053% | 151 | yes/yes | — |
| `world2d-dragbox` | 0.0039% | 76 | yes/yes | — |
| `world2d-labels` | 0.0036% | 59 | yes/yes | — |
| `world2d-damaged-bldg` | 0.0039% | 76 | yes/yes | 0.0000% |

### `ee_render` Census Before / After R3

All new code in `crates/ee_render/src/renderer/` has **0 `unsafe`**, **0 `repr(C)`**, and **0 crust**. R3.4a's
temporary crust increase in `dx7/draw_ffi.rs` (`int_dispatch` +1, `raw_ptr_fns` +2, `ptr_casts` +2) was brought
back down in R3.4b and held flat through R3.9 + grid/specular:

| Milestone | `unsafe_blocks` | `unsafe_fn` | `unsafe_total` | `repr_c` | `untyped_fns` | `int_dispatch` | `raw_ptr_fns` | `ptr_casts` |
|---|---|---|---|---|---|---|---|---|
| pre-R0 (`57d0adb41`) | 779 | 756 | 1539 | 42 | 249 | 115 | 915 | 400 |
| pre-R3.4a (`ea7ca0c21`) | 595 | 649 | 1248 | 42 | 226 | 112 | 841 | 381 |
| R3.4a (`efc44a3ad`) | 596 | 653 | 1253 | 42 | 226 | 113 | 843 | 383 |
| R3.4b (`9fb4c2356`) | 595 | 650 | 1249 | 42 | 226 | 112 | 840 | 381 |
| R3.9 + blockers (`r3-grid-specular-inv`) | 595 | 650 | 1249 | 42 | 226 | 112 | 840 | 381 |

### `ee_game` Crust Attribution Since `efc44a3ad` (and R4 Deletion Recovery)

Between `efc44a3ad` (R3.4a) and `19b89d6df` (R3 complete), `ee_game`'s crust rose (`crust_c_types 4062 -> 4163 (+101)`,
`crust_raw_ptr_fns 1435 -> 1476 (+41)`, `crust_int_dispatch 1479 -> 1484 (+5)`, `crust_untyped_fns 1024 -> 1029 (+5)`,
`crust_ptr_casts -52`). Splitting by commit history (`efc44a3ad..b31b10e6b` vs `b31b10e6b..19b89d6df`) shows that
**100% of the rise came from non-R3 work** (Phase H1b Wave 8 `5bed16fcf` / `b31b10e6b`, which dissolved 105 internal
`EeGameCpp` `O::` ops into direct functions and burned down `-221` `unsafe` in `ee_game`), while **R3's own share
across R3.5–R3.9, grid/specular, and visual fixes was +0 on every metric**:

| Slice | `c_types` | `raw_ptr_fns` | `int_dispatch` | `untyped_fns` | `ptr_casts` | `ee_fns` | Primary files |
|---|---:|---:|---:|---:|---:|---:|---|
| Non-R3 (`efc44a3ad..b31b10e6b`, H1b Wave 8) | +101 | +41 | +5 | +5 | -52 | 0 | `gamecpp/mod.rs` (+44/+14/0/+1), `gfxops_direct.rs` (+9/+17/+5/+2), `app_direct_ops.rs` (+10/+7/0/+2), `scenario_host.rs` (+9/0/0/0), `persist_save.rs` (+7/0/0/0), + 35 other `gamecpp/` files |
| **R3 (`b31b10e6b..19b89d6df`, R3.5–R3.9 + fixes)** | **+0** | **+0** | **+0** | **+0** | **+0** | **+0** | `ro_models.rs`, `ro_views.rs`, `ro_lists.rs`, `rts/frame.rs`, `app/minimap.rs` |
| **Total (`efc44a3ad..19b89d6df`)** | **+101** | **+41** | **+5** | **+5** | **-52** | **0** | |

Every R3 bridge and classic render-glue file in `ee_game` is slated for deletion in R4 (step 5 above), which will
drop `ee_game`'s crust well below `efc44a3ad`:

| `ee_game` file slated for R4 deletion | `unsafe_total` | `c_types` | `raw_ptr_fns` | `int_dispatch` | `untyped_fns` | `ptr_casts` | Role |
|---|---:|---:|---:|---:|---:|---:|---|
| `gamecpp/effect_host.rs` | 1 | 47 | 43 | 4 | 6 | 14 | Classic effect rasterizer host / `ee_dx7r_draw_polygon_array` |
| `gamecpp/gfxops_direct.rs` | 5 | 30 | 21 | 7 | 2 | 8 | Classic 2D/3D `ee_dx7r_draw_*` shims & R3 recorders |
| `gamecpp/rast.rs` | 1 | 12 | 21 | 1 | 0 | 2 | Classic `ee_dx7r_draw_terrain`/`water`/`model` wrappers |
| `gamecpp/render_object.rs` | 1 | 25 | 22 | 1 | 2 | 10 | Classic GE render-object dispatch glue |
| `gamecpp/render_to.rs` | 1 | 13 | 5 | 0 | 0 | 5 | Classic GE render-target / surface glue |
| `gamecpp/ro_lists.rs` | 0 | 8 | 0 | 0 | 1 | 5 | Render-object list bridge |
| `gamecpp/ro_models.rs` | 3 | 0 | 0 | 0 | 0 | 0 | R3 GE->`ModelDraws`/`EffectDraws` recorder bridge |
| `gamecpp/ro_views.rs` | 2 | 22 | 18 | 1 | 0 | 6 | R3 GE->`SkyDraw`/`TerrainFrame`/`WaterFrame` bridge |
| `rts/ge_direct.rs` | 23 | 22 | 16 | 1 | 3 | 17 | Classic GE screen/view clear & device glue |
| `rts/mouse_pointer.rs` | 1 | 10 | 4 | 0 | 0 | 5 | Classic pointer thread & save-under blit glue |
| `rts/frame.rs` (classic branches) | 0 | 0 | 0 | 0 | 0 | 0 | R3 `classic(pass)` dispatch & minimap seam |
| **Total R4-deletable render glue** | **38** | **189** | **150** | **15** | **14** | **72** | |

### R4 Deletion Inventory (audited against `crates/ee_game/` under `render.engine=wgpu`)

Audit of every remaining call into `ee_render::{dx7, ge, gx}` from `crates/ee_game/src/`:

#### 1. 3D world passes — ZERO active DX7 draws under `render.engine=wgpu` (ready for R4 deletion)

| Pass | Classic DX7/GE entry points | Status under `render.engine=wgpu` | R4 action |
|---|---|---|---|
| Sky (`Pass::Sky`) | `rast.rs::draw_model` / `ee_dx7r_draw_model` via `gfx/ro_terrain.rs` | Skipped (`!sky`); drawn by `SkyPass` | Delete classic sky models/draws & `ro_views::te_sky_meshes` bridge |
| Terrain (`Pass::Terrain`) | `ee_dx7r_draw_terrain`, `ee_dx7r_draw_terrain_highlight`, `ee_dx7r_draw_terrain_grid`, `ee_dx7r_draw_grid_lines`, `ee_dx7r_draw_3d_line` | All skipped; drawn by `TerrainPass` (terrain + highlights + `Kind::Grid` lines/polylines) | Delete `dx7/draw_terrain.rs` draw calls, `rast.rs` terrain wrappers, `gfxops_direct::draw_3d_line` |
| Water (`Pass::Water`) | `ee_dx7r_draw_water` (`ro_views.rs::wa_render_scene`) | Skipped; drawn by `TerrainPass::draw_water` | Delete `dx7/draw_terrain.rs::draw_water_and_mark` & `rast.rs::draw_water` |
| Ground Shadows (`Pass::Shadows`) | `ee_dx7r_draw_model` via `gfx/shadows.rs` | Recorded to `ShadowDraws`, drawn by `ModelPass` | Delete classic shadow draw path |
| Models (`Pass::Models`) | `ee_dx7r_draw_model` (`gfxops_direct.rs:670`), `dx7/draw_ffi.rs::{GeModels, ge_model_state}` | Recorded to `ModelDraws`, drawn by `ModelPass` | Delete `dx7/draw_model.rs`, `ro_models.rs` GE bridge once models load directly into `MeshTable` |
| Effects (`Pass::Effects`) | `ee_dx7r_draw_polygon_array` (`effect_host.rs:1001`), `ee_dx7r_draw_model` | Recorded via `ro_models::record_batch` / `EffectDraws`, drawn by `EffectPass` | Delete `ee_dx7r_draw_polygon_array` & GE batch vertex/polygon arrays |
| In-world 2D (`Pass::World2d`) | `ee_dx7r_draw_rhombus` (`gfxops_direct.rs:541`), `ee_dx7r_draw_lines` (`gfxops_direct.rs:588,596`), `ee_dx7r_draw_text` | Recorded to `World2dDraws`, drawn by `World2dPass` | Delete `gfxops_direct.rs` 2D world draw shims |
| Minimap (`Pass::Overlay` / iced) | `app/minimap.rs` -> `renderer::minimap` (`MinimapDesc`) | Uploaded to GPU texture for iced HUD; classic bitmap path only when `ui_iced.hud=false` | Delete `screens/mm_direct.rs` bitmap draw after iced HUD replaces form 11 |
| Pointer (`Pass::Pointer`) | `gfx/mouse_frame.rs` save-under blits, `rts/mouse_pointer.rs` | Drawn as sprite by `PointerPass` after iced overlay | Delete `gfx/mouse_frame.rs` save-under & pointer thread |

#### 2. Non-draw GE/GX infrastructure in `ee_game` (R4 deletes or replaces)

- **Device/window/frame lifecycle**: `app_direct_ops.rs` (`ee_ge_initialize`, `ee_dx7r_activate_screen`, `ee_dx7sc_*`, `ee_ge_win_*`), `rts/graphics.rs` (`render_lobby` software blit, `gx::ffi::draw_into_frame`), `rts/ge_direct.rs`, `gamecpp/rast.rs`, `gamecpp/gfxops_direct.rs`, `gamecpp/render_to.rs`, `gamecpp/effect_host.rs` — replaced in R4 when `Renderer` owns the wgpu surface/device directly without GX.
- **Test hooks**: `fixture/poll.rs` (`gx::ffi::test_set_present_hook`, `test_read_frame`) — move directly onto `Renderer::capture`.
- **Sim/editor reads still on `ge/`**: `ge/tmobj.rs` (`EeGeTerrainMesh` visibility/stats in `ambient_io.rs`, `ro_views.rs`), `ge/physical*.rs` (model-triangle hit tests), `ge/pixel.rs` (`pack_float` in `app/minimap.rs`), `geval/values.rs` (save/load codecs in `sim_host.rs`) — keep or move to `ee_sim`/`ee_data` before deleting `ge/`.

#### 3. Old UI 2D & UI-owned draws — STAYS until `iced` Phase 3 deletes the old UI

- **Old UI 2D drawing**: `screens/editor_setlb_direct.rs` (`ee_dx7r_draw_rhombus`, `ee_dx7r_draw_bitmap`, `ee_dx7r_draw_lines`), `screens/tk_direct.rs` (`ee_dx7r_draw_rhombus`, `ee_dx7r_draw_lines`), `screens/mm_direct.rs` (`rast.draw_bitmap`), `screens/obj_direct.rs` (`rast.draw_bitmap`), `ge/list2d.rs` (`ee_dx7r_draw_{bitmap,lines,rhombus}` for `ee_ui` forms), `ge/game_hosts.rs` (`ee_dx7r_draw_text{,_clipped}`), `won_front.rs` / `won_glue.rs` (old WON lobby surfaces/bitmaps), `test_fixture.rs` (old UI widget inspection).
- **One UI-owned 3D control draw (routed in R4.3, classic fallback deleted in R4.4a)**: `screens/cu_direct.rs` (`cu_model_draw` in `EEUICCommandUnits`, the right-click command target marker drawn during `EEROUserInterface::RenderScene` UI polygon drawing) routes unconditionally through `gamecpp/ro_models.rs::draw_model` -> `Pass::Models` (`ModelDraws` / `ModelPass`). Zero 3D draws remain on DX7 anywhere in the codebase.

## Hand-off (2026-12-08, R3 complete — ready for R4)

### Where it stands

All nine R3 passes (R3.1 sky, R3.2 terrain + editor grid/polylines, R3.3 water, R3.4 models + rings + specular,
R3.5 ground shadows, R3.6 effects, R3.7 in-world 2D, R3.8 minimap GPU texture, R3.9 pointer sprite) are implemented
in `crates/ee_render/src/renderer/` with **0 `unsafe`**, **0 `repr(C)`**, and **0 crust**.

- **`render.engine: wgpu` is the default** in both `crates/ee_render/src/renderer/engine.rs` (`Engine::default()`
  and `Engine::from_index` fallback) and `crates/ee_game/src/app/settings.rs` (`mRenderEngine: 1`). `classic` stays
  selectable in `config.yaml` as the fallback for one main merge before R4 deletes it.
- **Visual parity**: `core` (27 shots) and `extended` (15 shots, covering world2d bars/placement/dragbox/labels/
  damaged-bldg, minimap check, pointer-3d, ortho, editor-grid, space/star-boxes, trilinear) all pass steady
  (`extended`: 15/15 shots `<= 0.0053%`, minimap `0.0000%`).
- **Cross-platform harness**: `world2d-dragbox` uses the game's own cross-platform fixture commands (`draghold` /
  `dragrelease` in `crates/ee_game/src/fixture/boxsel.rs`) with zero OS/X11 input injection; editor sessions park
  the pointer at `EDITOR_PARK` away from the bottom-left editor toolbar tabs so hover tooltips cannot flake shots.

### How the module is organised (`crates/ee_render/src/renderer/`)

- `engine.rs` `Engine` (`Classic | Wgpu`, default `Wgpu`, from `config.yaml` `render.engine`); `plan.rs` `Pass`
  (draw order: `Sky`, `Terrain`, `Water`, `Shadows`, `Models`, `Effects`, `World2d`, `Overlay`, `Pointer`) and
  `FramePlan` (`Pass::PORTED` includes all passes).
- `mod.rs` `Renderer`: currently co-located with GX's device (`gx::ffi::with_renderer(|r| ...)`; in R4 it takes sole
  ownership of the wgpu device/queue/surface). `begin_frame` / `end_frame` (`rts/frame.rs`), `run_pass(pass, targets)`
  draws each pass into the frame's colour/depth targets.
- `frame.rs` `FrameDesc`: typed CPU-side frame description per pass, unit-tested without a GPU device.
- `ids.rs` `Table<T>` / `Id<T>`: typed generational ids. `textures.rs` (`Textures`, PNG + MIP chains + A4R4G4B4
  cliff textures), `models.rs` (`MeshTable`, keyed by `MeshKey` with FNV-1a `content_hash`).
- Passes (each with its own WGSL and minimal pipeline state):
  - `sky.rs` (`SkyPass`)
  - `terrain.rs` + `terrain_pass.rs` (`TerrainPass`: terrain chunks, fog/ripple/wave window texture, highlights,
    `Kind::Grid` editor grid/polylines, and water)
  - `water.rs` (`WaterFrame`)
  - `models.rs` + `model_pass.rs` (`ModelPass`: GPU frame blending, instanced runs, D3D7 diffuse + Blinn-Phong
    specular, colour key, stage ops, address modes)
  - `shadows.rs` (`ShadowDraws`, rendered through `ModelPass`)
  - `effects.rs` + `effect_pass.rs` (`EffectPass`: batched camera/ground quads + 3D effect models in submission order)
  - `world2d.rs` + `world2d_pass.rs` (`World2dPass`: viewport-local HP/build bars, placement lines, selection box,
    floating labels via GPU text)
  - `minimap.rs` (`MinimapDesc` GPU texture for iced HUD)
  - `pointer.rs` (`PointerPass`: cursor sprite drawn last after iced overlay)
  - `quad.rs` (template), `capture.rs` (read-back), `stats.rs` (`EE_RENDER_STATS`).

### R4 Kickoff Checklist

Before deleting `ge/`, `dx7/`, and `gx/`, execute R4's prerequisite steps in order (see `### R4. Delete` and
`### R4 Deletion Inventory` above):
1. Load glTF straight into `MeshTable` in `openformats/` (removes `ro_models.rs` and `dx7/draw_ffi.rs` `GeModels`).
2. Move the four remaining sim/editor `ge/` reads (`ge/physical*.rs`, `ge/tmobj.rs` visibility, `ge/pixel.rs`
   `pack_float`, `geval/values.rs` save codecs) into `ee_sim` / `ee_data` and verify `oracle` seed 2 is identical.
3. Decide `screens/cu_direct.rs:173` (`cu_model_draw`): route through `ModelDraws` if R4 lands before `iced` Phase 3,
   or keep until `iced` Phase 3 deletes `cu_direct.rs`.
4. Leave old-UI 2D paths (`ee_ui` forms, `screens/*`, `ee_won_gui`, `render_lobby`) intact until `iced` Phase 3.
5. Move `Renderer` onto direct wgpu surface/device ownership and `Renderer::capture` (replacing GX present hooks),
   then delete `dx7/`, `gx/` emulation, `ge/` draw objects, the 11 `ee_game` render-glue files listed above, and
   the retired C++ goldens.

### Known Pitfalls to Watch in R4

- **Lock order**: `with_renderer` takes a mutex; read game/GE state outside it, then acquire once.
- **Depth ties**: GPU world-space depth vs classic CPU camera-space depth can differ by <0.003% where unit feet or
  building bases meet terrain.
- **Determinism (`oracle` seed 2)**: moving `ge/physical*.rs` and `ge/tmobj.rs` reads must not change any floating-
  point arithmetic or ordering visible to the simulation.
- **Cross-platform builds**: avoid redundant casts (`c_ulong as u32` breaks Windows clippy) and verify `tools/rust_build.py gate`
  plus `tools/port/unsafe_census.py --ratchet`.

### R4.3 Completion (2026-12-08, branch `r4-3-baseline-cu`)

- **Command-target 3D arrow routed to `wgpu`**: `crates/ee_game/src/screens/cu_direct.rs::cu_model_draw` was routed through `crates/ee_game/src/gamecpp/ro_models.rs::draw_model` into `Pass::Models` (`ModelDraws` / `ModelPass`) with zero added `unsafe` or crust (the temporary `classic` fallback was subsequently deleted in R4.4a). Zero 3D draws remain on DX7 anywhere in the codebase.
- **Capturing / comparing against a `classic` reference baseline (not committed)**:
  - Capture `core` (27 shots) and `extended` (15 shots) from pre-R4.4a commit `26b9d20d6` (the last commit before classic 3D removal) with `python3 -I tools/render_compare.py run --set core --label classic --config render.engine=classic --data <data-root> --into <baseline-dir>/core` (and `--set extended --into <baseline-dir>/extended`).
  - Run `wgpu` on the current build (`python3 -I tools/render_compare.py run --set core --label wgpu --data <data-root> --into <wgpu-dir>/core`) and compare with `python3 -I tools/render_compare.py compare <baseline-dir>/core <wgpu-dir>/core` (and likewise for `extended`).
- **Visual parity (`wgpu` vs saved `classic` baseline)**:
  - `extended` (15/15 steady): 14/15 shots `<= 0.0066%`, minimap `0.0000%` (3/3), `space-stars-farthest` `0.0408%`.
  - `core` (27/27 steady on Linux; `industrial-home-near` varies between ~0.002% and ~0.018% across runs and is unsteady on Windows runs from ambient animation/citizen noise): 24–25/27 shots `<= 0.0054%` (`map-sky-corner`, `map-sky-far`, `stone-fog-edge`, `stone-unexplored` `0.0000%`), `stone-home-farthest` `0.0309%`, `stone-volcano` `1.1363%` (expected particle noise floor).
- **Sim determinism**: `oracle` seed 2 exact match (`CT 3086 pt=43204 rng=65664aa9 oos=c2b4de7e`).

### R4.4a Completion (2026-12-08, branch `r4-4-delete-classic-3d`)

Deleted the obsolete classic 3D DX7/GE/GX rendering paths and `Engine::Classic` 3D fallbacks (`-5,040` net LOC across 34 files: `+227 / -5,267`) while preserving all old-UI 2D paths (`dx7/draw2d*`, `ge/list2d*`, `ge/game_hosts*`, `screens/*`, `ee_ui`, `ee_won_gui`, `render_lobby`) and `ge/`'s model store / `GameModels` / `GeModels`:

1. **`Engine::Classic` 3D fallback removal** (`a6c8341bd`, `f990f31da`): All 3D, in-world 2D, and pointer passes now run unconditionally on `wgpu` (legacy `render.engine: classic` config values remain accepted by `settings.rs` and map to `wgpu` for 3D). Deleted classic 3D/world2d `RastCmd`/`GfxCmd` variants and wrappers in `ee_game/src/gamecpp/{ro_views.rs, ro_lists.rs, ro_models.rs, ro_raster.rs, ro_units.rs, gfxops_direct.rs, rast.rs, render_object.rs, effect_host.rs}`, classic pointer save-under branches in `rts/graphics.rs`, and the classic fallback in `screens/cu_direct.rs`; routed standalone `ro_raster::model_draw` (selection rings & placement ghosts) through `ro_models::draw_model`.
2. **Dead DX7 3D modules deleted** (`1c239db58`): Deleted `dx7/draw_model.rs`, `dx7/draw_terrain.rs`, `dx7/draw_terrain/tests.rs`, all 8 dead 3D `ee_dx7r_draw_*` entry points, and 3D `DrawHost`/matrix/material helpers in `dx7/{draw.rs, draw_ffi.rs, gx.rs}`. Simplified `ee_dx7r_light_terrain` and `ee_dx7r_transform_to_camera` to gather `TerrainLights` and advance `water_time` directly with no per-frame CPU vertex transform/lighting loop.
3. **GX 3D shader/uniforms & GE terrain render buffers stripped** (`d9bfb7173`): Stripped the 8-light Blinn-Phong lighting, material, and 3D fog paths from GX's WGSL shader and uniform struct (`FixedFunctionUniform` 1,200 B -> 112 B, deleted `LightUniform`), leaving only the 2D textured/colored quad pipeline for the old UI. Removed dead classic 3D terrain render-vertex, polygon, skirt/cliff vertex, and material-list buffers/FFI from `ge/tmobj.rs` plus retired goldens (`gx/golden_{shaders,uniforms}.txt`, `ge/tmobj_golden.rs`, `ge/golden_gtm.txt`).

#### Census Before / After R4.4a (`26b9d20d6` -> `r4-4-delete-classic-3d`)

| Scope | `unsafe_blocks` | `unsafe_fn` | `unsafe_total` | `repr_c` | `test_unsafe` | `untyped_fns` | `int_dispatch` | `raw_ptr_fns` | `c_named_fns` | `ptr_casts` | `c_types` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ee_render` before | 595 | 650 | 1249 | 42 | 383 | 223 | 112 | 839 | 467 | 381 | 1386 |
| `ee_render` after | 532 (`-63`) | 631 (`-19`) | 1167 (`-82`) | 36 (`-6`) | 362 (`-21`) | 219 (`-4`) | 108 (`-4`) | 811 (`-28`) | 453 (`-14`) | 358 (`-23`) | 1359 (`-27`) |
| `ee_game` before | 2090 | 401 | 2505 | 210 | 166 | 1029 | 1484 | 1475 | 1210 | 3028 | 4163 |
| `ee_game` after | 2090 (`0`) | 401 (`0`) | 2505 (`0`) | 210 (`0`) | 166 (`0`) | 1029 (`0`) | 1478 (`-6`) | 1462 (`-13`) | 1210 (`0`) | 3024 (`-4`) | 4155 (`-8`) |
| **Workspace TOTAL** | **5729 (`-63`)** | **2356 (`-19`)** | **8159 (`-82`)** | **724 (`-6`)** | **1514 (`-21`)** | **3996 (`-4`)** | **3305 (`-10`)** | **4882 (`-41`)** | **3858 (`-14`)** | **6258 (`-27`)** | **11449 (`-35`)** |

#### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `unsafe_census.py --ratchet 26b9d20d6`, `extern_c_classify.py --check --strict`: all PASS.
- Unit tests: `ee_render` 902 passed, `ee_game` 1,521 passed, `ee_sim` 2,664 passed (0 failed).
- `tools/gates.sh`: `GATES PASS` (`tour`, `ai-game` PT 10781, `lan-game` PT 2655/2655).
- `oracle` seed 2: exact match (`CT 3086 pt=43204 tick=43204 ms=2700250 rng=65664aa9 oos=c2b4de7e units=373/e960cc94 ai=73ed1e7a inputs=3`).
- `render_compare.py` (`wgpu` vs saved classic baseline):
  - `extended` (15/15 steady `yes/yes`): 14/15 shots `<= 0.0066%`, `space-stars-farthest` `0.0408%`, minimap `0.0000%` (3/3).
  - `core` (27/27 steady `yes/yes`): 25/27 shots `<= 0.0054%` (`map-sky-corner`, `map-sky-far`, `stone-fog-edge`, `stone-unexplored` `0.0000%`), `stone-home-farthest` `0.0309%`, `stone-volcano` `0.9252%` (particle noise floor).

#### Remaining Prerequisites Before Deleting `ge/` & Old-UI 2D
- **R4.1b (renderer-owned model description walk) — COMPLETE** (see below).
- **R4.2b (sim-owned collision geometry) — COMPLETE** (`0bd050725`, `ee_sim::geom::collision::CollisionStore`).
- **R4.4b (GE model/physical bridge deletion) — COMPLETE** (see below).
- **`iced` Phase 3 (old-UI 2D retirement)**: Keep `dx7/draw2d*`, `gx` 2D textured quad/blit/text paths, `ge/list2d*`, `ge/game_hosts*`, `ee_ui`, `ee_won_gui`, `render_lobby`, and `test_fixture.rs` until `iced` Phase 3 removes the old UI.

### R4.1b Completion (2026-12-08, branch `r4-1b-renderer-model-walk`)

Moved model mesh/LOD/bounds/internal-transform hierarchy walking onto a pure safe Rust, renderer-owned `ModelStore` (**0 `unsafe`, 0 `repr(C)`, 0 crust** inside `crates/ee_render/src/renderer/`), while per-frame node draw state (graphics transforms, scales, opacities, animation frames, and material/texture overrides) is still read from GE (`EeGeModel` / `EeGeMat` / `EeGeTexture`) in `ro_models.rs` until the next step moves per-frame draw state off GE:

1. **Renderer-owned `ModelStore` & `LoadedModel` hierarchy** (`crates/ee_render/src/renderer/{gltf_mesh.rs, model_store.rs, mod.rs}`):
   - Enriched `LoadedNode` / `LoadedMaterial` with per-frame bounding radii (`frame_radii`), local bounding boxes (`frame_boxes: Vec<ModelBounds>`), per-frame internal transforms (`internal_transforms`), per-LOD ranges, and full material properties (diffuse, opacity, specular, specular power, texture, MIP bias, address mode, colour/alpha stage ops).
   - Added `ModelStore` (keyed by typed `ModelId = Id<LoadedModel>` plus opaque transition handles distinguishing static glTF models from dynamic/procedural models), `ModelView` (pure safe Rust perspective frustum & orthographic box visibility + screen `pixel_size` matching `ge/rastobj.rs` bit-for-bit), `NodeDrawState` / `MaterialDrawOverride`, and recursive `record_model` / `record_model_for` emitting `ModelPiece` directly from preloaded `MeshId`s.
2. **Lifecycle hooks, lazy procedural sync & `ro_models.rs` switch** (`crates/ee_render/src/ge/modobj.rs`, `crates/ee_game/src/gamecpp/{ro_models.rs, map.rs}`, `crates/ee_game/src/rts/frame.rs`):
   - `EeGeModel::store_loaded` registers root glTF models into `Renderer`'s `ModelStore` at load; `EeGeModel::destroy` unregisters them; `Renderer::clear_meshes` is wired into active map teardown (`gamecpp/map.rs::map_destroy` via `rts/frame.rs::clear_meshes`) to clear `MeshTable`, `ModelStore`, and GPU mesh buffers between games.
   - Removed `GeModels::new` / `model_pieces` / `piece` from `ro_models.rs` and switched all model, shadow, effect-model, and standalone `draw_model` passes to walk `ModelStore` (`record_model_for`). Static glTF models walk directly with preloaded `MeshId`s (zero `EeGeModel::mesh_key` or `EeGeModel::mesh_data` per frame; then `ge_mesh_key` / `ge_mesh_data` in `dx7/draw_ffi.rs`); procedural/dynamic models and UV-scrolled effect models reuse cached `LoadedModel` entries via `sync_dynamic_model` whenever their `MeshKey`s are unchanged and extract `EeGeModel::mesh_data` lazily on `MeshTable` misses only.
3. **Tests & Verification**:
   - Added 4 CPU + llvmpipe GPU unit tests in `crates/ee_render/src/renderer/model_tests.rs` verifying multi-node hierarchy transform/scale composition and culling, root LOD selection & orthographic culling, material/specular/override & handle lifecycle, and GPU rendering of `ModelStore` models + shadows without `GEModel`.
   - `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `extern_c_classify.py --check --strict`, `unsafe_census.py --ratchet cb11961b3` (`ee_game` `unsafe_blocks` `-1`, `unsafe_total` `-1`, `+0` crust across workspace): all PASS.
   - Unit tests: `ee_render` 907 passed, `ee_game` 1,521 (+ 6 integration) passed (0 failed).
   - `tools/gates.sh`: `GATES PASS` (`tour`, `ai-game` PT 11109, `lan-game` PT host=2669 joiner=2659).
   - `oracle` seed 2: bit-for-bit identical (`CT 3086 pt=43204 tick=43204 ms=2700250 rng=65664aa9 oos=c2b4de7e units=373/e960cc94 ai=73ed1e7a inputs=3`).
   - `render_compare.py` (`wgpu` vs saved classic baselines):
     - `extended` (15/15 steady `yes/yes`): 14/15 shots `<= 0.0066%`, `space-stars-farthest` `0.0408%`, minimap `0.0000%` (3/3).
     - `core` (27/27 steady `yes/yes`): 25/27 shots `<= 0.0054%` (`map-sky-corner`, `map-sky-far`, `stone-fog-edge`, `stone-unexplored` `0.0000%`), `stone-home-farthest` `0.0309%`, `stone-volcano` `1.0640%` (particle noise floor).

### R4.2b Completion (2026-12-08, `ee_sim` Collision Geometry)

Moved model-triangle collision/picking geometry into `ee_sim::geom::collision::CollisionStore` (world-owned with generational `CollisionModelId` handles, removing global collision state and preserving bit-exact hit-test arithmetic):

- `CollisionStore` stores per-node frame vertices, triangle indices, bounding spheres/boxes, and internal transforms keyed by generational `CollisionModelId`, with `gfx/pick_walk.rs::PickModels` reading directly from `CollisionStore` instead of `ge/physical_walk.rs`. Entries live for the lifetime of their owning `EeGeModel` (`insert_or_replace` in `EeGeModel::store_loaded`, per-model `remove` in `EeGeModel::destroy`) and are NOT cleared by `World::clear()` because persistent unit/building models outlive a single game.
- Restored synthetic LCG differential collision goldens (`golden_physical*.txt`) verifying ray/line-segment and model-vs-model hit tests against the original arithmetic across frames and sub-model hierarchies, paired with real decoded glTF differential collision tests in `crates/ee_render/src/openformats/find_tests.rs`, with `oracle` seed 2 bit-for-bit identical.

### R4.4b Completion (2026-12-08, branch `r4-4b-delete-ge-bridge`)

Deleted the retired `dx7/draw_ffi::GeModels` bridge, `ge/physical_walk` (`GameModels`), dead `ge/`/`geval/` 3D wrappers & retired goldens, and unused 3D render-glue bridges in `ee_game` (`-2,110` net LOC across 25 files: `+106 / -2,216` over `4dd7fa3b3`):

1. **`dx7/draw_ffi::GeModels` & dead DX7 3D helpers deleted** (`be66ea9f1`, 2 files, `+5 / -163`): Removed the retired `GeModels` `ModelSource` bridge, its `Host` model/material hierarchy query helpers, and the unused `ee_dx7r_set_viewport` wrapper now that `ModelStore` owns model hierarchy walking (R4.1b).
2. **`ge/physical_walk` & dead `ge/`/`geval/` 3D wrappers deleted** (`1be5c55bf`, 16 files, `+51 / -1,954`): Switched `gfx/pick_walk.rs::PickModels` directly onto `ee_sim::geom::collision::CollisionStore` and deleted `ge/physical_walk.rs` (`GameModels`, `ee_ge_physical_*`), its retired goldens (`golden_physical*`, `golden_physical_walk*`), `ee_ge_mod_triangle`, dead `ge/tmobj.rs` wrappers, dead `ge/rastobj.rs` 3D visibility methods and `golden_grast.txt`, and unused `geval/values.rs` transform/orientation codecs.
3. **Dead 3D batch polygon array & render-glue bridges trimmed** (`a719e358b`, 7 files, `+50 / -99`): Removed the unused `BATCH_POLYGONS` GE polygon array from `gamecpp/effect_host.rs` (`EffectPass` generates quad indices directly), simplified obsolete `bool` classic-fallback returns on `ro_models::{record_batch, bar_set, bar_draw, record_placement_lines, record_label}` to `()`, and narrowed internal helpers in `ro_views.rs` and `rts/frame.rs`.

#### Census Before / After R4.4b (`4dd7fa3b3` -> `r4-4b-delete-ge-bridge`)

| Scope | `unsafe_blocks` | `unsafe_fn` | `unsafe_total` | `repr_c` | `test_unsafe` | `untyped_fns` | `int_dispatch` | `raw_ptr_fns` | `c_named_fns` | `ptr_casts` | `c_types` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ee_render` before | 532 | 631 | 1167 | 36 | 362 | 219 | 108 | 811 | 453 | 358 | 1359 |
| `ee_render` after | 512 (`-20`) | 618 (`-13`) | 1134 (`-33`) | 36 (`0`) | 343 (`-19`) | 215 (`-4`) | 108 (`0`) | 796 (`-15`) | 438 (`-15`) | 350 (`-8`) | 1338 (`-21`) |
| `ee_game` before | 2089 | 401 | 2504 | 210 | 166 | 1029 | 1478 | 1462 | 1209 | 3022 | 4155 |
| `ee_game` after | 2089 (`0`) | 401 (`0`) | 2504 (`0`) | 210 (`0`) | 166 (`0`) | 1029 (`0`) | 1478 (`0`) | 1462 (`0`) | 1208 (`-1`) | 3021 (`-1`) | 4155 (`0`) |
| **Workspace TOTAL** | **5708 (`-20`)** | **2343 (`-13`)** | **8125 (`-33`)** | **724 (`0`)** | **1495 (`-19`)** | **3992 (`-4`)** | **3305 (`0`)** | **4867 (`-15`)** | **3841 (`-16`)** | **6247 (`-9`)** | **11428 (`-21`)** |

#### Verification
- `cargo fmt --all -- --check`, `cargo clippy --offline --workspace --no-deps --all-targets -- -D warnings`, `unsafe_census.py --ratchet 4dd7fa3b3`, `extern_c_classify.py --check --strict`: all PASS.
- `tools/build_game.py` & `tools/build_game.py --test-profile`: both PASS.
- Unit tests (`--test-threads=1`): `ee_data` 127 passed, `ee_game` 1,521 (+ 6 integration) passed, `ee_render` 900 passed, `ee_sim` 2,668 passed (0 failed).
- `tools/gates.sh`: `GATES PASS` (`tour`, `ai-game` PT 10979, `lan-game` PT host=2666 joiner=2666).
- `oracle` seed 2: exact match (`CT 3086 pt=43204 tick=43204 ms=2700250 rng=65664aa9 oos=c2b4de7e units=373/e960cc94 ai=73ed1e7a inputs=3`).

#### Remaining Live 3D GE Sources (NOT Old-UI 2D)
Until per-frame 3D draw state and terrain visibility move off `ge/`, these modules remain **live 3D model, texture, and terrain data sources**:
- `ge/modobj.rs`, `ge/manobj.rs`, `ge/texobj*.rs`, `ge/smallobj.rs`, `ge/cppobj.rs`, and `geval/vertarr.rs`: still hold live 3D `EeGeModel` per-frame transforms/animation/materials/textures and procedural vertex/polygon arrays read by `ro_models.rs` (via typed `EeGeModel::{mesh_key, mesh_data, build_loaded_node}` on procedural/dynamic cache misses).
- `ge/tmobj.rs`: still holds registered `GETextureSet` lookups (`db_media.rs:36`), texture-set/global water setup (`map.rs:18/88`), and the per-frame camera-frustum visible tile window (`gfxops_direct.rs:152`), plus `ge/tmobj.rs` itself until `EeGeTerrainMesh` is retired. (`effect_host.rs::volcano_light`, `db_media.rs` pixel unpacking, and `calamity_io.rs` value codecs have moved directly onto `ee_sim::terrain::TerrainField`, `ee_data::pixel`, and `ee_data::value_codecs`.)

#### Remaining Old-UI 2D Items Kept for `iced` Phase 3
- `dx7/draw2d*` & `gx` 2D textured/colored quad, blit, and CPU text surfaces.
- `ge/list2d*`, `ge/game_hosts*`, and `ge/rastobj.rs` (2D rasterizer state).
- `ee_ui` forms, `ee_won_gui`, `screens/*` (`editor_setlb_direct.rs`, `tk_direct.rs`, `mm_direct.rs`, `obj_direct.rs`, `cu_direct.rs`), `won_front.rs` / `won_glue.rs`, `rts/graphics.rs::render_lobby`, and `test_fixture.rs`.

#### Visual Parity (`wgpu` vs Saved Classic Baselines)

**`extended` (15/15 steady `yes/yes`, 14/15 `<= 0.0066%`, minimap `0.0000%` 3/3):**

| Shot | PT | Diff % | Max Δ | Steady (A/B) | Minimap Δ |
|---|---:|---:|---:|:---:|---:|
| `editor-grid-mid` | 0 | 0.0010% | 204 | yes/yes | — |
| `editor-grid-far` | 0 | 0.0006% | 147 | yes/yes | — |
| `world2d-labels` | 60 | 0.0066% | 161 | yes/yes | — |
| `ortho-home-mid` | 60 | 0.0061% | 109 | yes/yes | — |
| `ortho-home-far` | 60 | 0.0002% | 86 | yes/yes | — |
| `space-home-mid` | 60 | 0.0026% | 132 | yes/yes | — |
| `space-home-far` | 60 | 0.0006% | 95 | yes/yes | — |
| `space-stars-farthest` | 60 | 0.0408% | 29 | yes/yes | — |
| `trilinear-home-near` | 60 | 0.0020% | 144 | yes/yes | — |
| `trilinear-home-far` | 60 | 0.0002% | 86 | yes/yes | — |
| `world2d-bars` | 1000 | 0.0057% | 136 | yes/yes | 0.0000% |
| `pointer-3d` | 1000 | 0.0054% | 136 | yes/yes | 0.0000% |
| `world2d-placement` | 1000 | 0.0043% | 151 | yes/yes | — |
| `world2d-dragbox` | 1000 | 0.0057% | 136 | yes/yes | — |
| `world2d-damaged-bldg` | 1000 | 0.0057% | 136 | yes/yes | 0.0000% |

**`core` (27/27 steady `yes/yes` on Linux; `industrial-home-near` varies ~0.002%–0.018% across runs and is unsteady on Windows runs from ambient animation/citizen noise; 24/27 `<= 0.0054%`, `industrial-home-near` `0.0179%` in this capture, `stone-home-farthest` `0.0309%`, `stone-volcano` `0.9252%` particle noise floor):**

| Shot | PT | Diff % | Max Δ | Steady (A/B) |
|---|---:|---:|---:|:---:|
| `editor-mid` | 0 | 0.0003% | 23 | yes/yes |
| `editor-far` | 0 | 0.0004% | 55 | yes/yes |
| `editor-hills` | 0 | 0.0004% | 31 | yes/yes |
| `editor-brush` | 0 | 0.0003% | 71 | yes/yes |
| `industrial-home-near` | 60 | 0.0179% | 110 | yes/yes |
| `industrial-home-far` | 60 | 0.0006% | 85 | yes/yes |
| `middle-home-near` | 60 | 0.0033% | 194 | yes/yes |
| `middle-home-far` | 60 | 0.0016% | 112 | yes/yes |
| `nano-home-near` | 60 | 0.0018% | 202 | yes/yes |
| `nano-home-far` | 60 | 0.0017% | 40 | yes/yes |
| `map-coast` | 60 | 0.0019% | 52 | yes/yes |
| `map-water` | 60 | 0.0002% | 23 | yes/yes |
| `map-island` | 60 | 0.0011% | 50 | yes/yes |
| `map-sky-corner` | 60 | 0.0000% | 1 | yes/yes |
| `map-sky-far` | 60 | 0.0000% | 1 | yes/yes |
| `map-forest` | 60 | 0.0014% | 49 | yes/yes |
| `map-home-later` | 3600 | 0.0005% | 86 | yes/yes |
| `map-overview` | 3600 | 0.0006% | 82 | yes/yes |
| `stone-home-near` | 60 | 0.0020% | 144 | yes/yes |
| `stone-home-mid` | 60 | 0.0054% | 136 | yes/yes |
| `stone-home-far` | 60 | 0.0002% | 86 | yes/yes |
| `stone-home-farthest` | 60 | 0.0309% | 69 | yes/yes |
| `stone-fog-edge` | 60 | 0.0000% | 2 | yes/yes |
| `stone-unexplored` | 60 | 0.0000% | 2 | yes/yes |
| `stone-later-mid` | 1200 | 0.0054% | 136 | yes/yes |
| `stone-volcano` | 1240 | 0.9252% | 162 | yes/yes |
| `stone-volcano-later` | 1320 | 0.0001% | 52 | yes/yes |

### R4.5a Completion (2026-12-08, branch `r4-5a-draw-state-off-ge`)

Replaced address-keyed `ModelStore` handles with generational `ModelId`s stored on `EeGeModel`, introduced instance-level `ModelDrawState` + sparse `NodeOverride` with pure-safe `compose_graphics_transform`, and moved `cu_direct.rs` per-frame draw state off `GEModel` (keeping `crates/ee_render/src/renderer/` at **0 `unsafe`, 0 `repr(C)`, 0 crust**):

1. **Typed generational `ModelId` replacing `by_handle: HashMap<u64, ModelId>`** (`664041534`, refined in R4-C / R4-D):
   - Removed `by_handle: HashMap<u64, (ModelId, bool)>` from `ModelStore` (`crates/ee_render/src/renderer/model_store.rs`) and replaced handle-keyed APIs with direct generational `ModelId` (`Id<LoadedModel>`) operations (`insert`, `insert_dynamic`, `update_dynamic`, `is_static`, `is_dynamic`, `matches_keys`, `remove`, `clear_dynamic`). `update_dynamic` never overwrites or flips a static slot (allocating a distinct dynamic `ModelId` instead); `91019c9eb` fixed the `stone-volcano-later` crater regression (`0.8915% -> 0.0005%` on Windows) by preventing `RecordTarget::Effects` draws from overwriting a static model's shared `ModelStore` slot. `clear_dynamic_meshes()` drops dynamic/procedural models and their meshes on map teardown while retaining persistent static models across games; `unregister_model` removes the `ModelStore` slot immediately and leaves its CPU/GPU meshes until the next `clear_dynamic_meshes()`.
   - Added separate `render_model_id: Option<ModelId>` (static) and `dynamic_render_model_id: Option<ModelId>` (dynamic/effect) handles on `EeGeModel` (`crates/ee_render/src/ge/modobj.rs`). `store_loaded` marks root models `static_loaded = true` and registers immediately when DirectDraw is active (or lazily as static on first draw via `Renderer::register_static_loaded` if preloaded before DirectDraw exists, while keeping headless `ee-sim` allocation-free); `EeGeModel::destroy` unregisters via `with_initialized_renderer` so post-teardown destruction does not leak `ModelStore` slots.
   - `with_exposed_provenance_mut` moved into `EeGeModel::sub_model_ptrs` (`modobj.rs`); `cppobj::counted(usize)` and `tex_addr: usize` remain in `ro_models.rs` until R4.5b replaces GE handles with renderer `TextureId`s.
2. **Instance-level `ModelDrawState`, sparse `NodeOverride`, and `cu_direct.rs` off `GEModel`**:
   - Replaced per-node recursive `NodeDrawState` in `model_store.rs` with instance-level `ModelDrawState` (world/pre transform, scale, opacity, current/next frame, fraction, root material overrides, sparse `node_overrides: Vec<NodeOverride>`) and pure-safe `compose_graphics_transform` matching `model_geom::graphics_transform` bit-for-bit.
   - Simplified `ro_models.rs`: deleted `FlatDrawNode` and per-frame `NodeDrawState` tree reconstruction; static models without sub-models skip the `EeGeModel` sub-model walk, while models with sub-models still run a per-frame sub-model BFS collecting `NodeOverride`s (including non-sparse material overrides whenever sub-models have materials). Per-frame `ge_model_state`, `read_mats`, and `with_renderer` mutex locks remain until R4.5b moves per-frame draw state off GE (steady-frame `te_texture_named` string lookups and per-draw `MeshKey` vertex re-hashing were eliminated in R4.5b Step 1).
   - Added `ro_models::draw_model_with_state` and moved `screens/cu_direct.rs` (`cu_model_scale`/`cu_model_draw`) onto `CuState::model_scale` + `ModelDrawState` (removing 4 `unsafe` GE calls and the obsolete `cu_model_{frame,transform,prepare}` stubs).
   - Added `model_draw_state_propagates_animation_and_composes_sparse_overrides`, `clear_dynamic_meshes_retains_static_models_and_drops_dynamic`, `update_dynamic_never_overwrites_static_slot`, and `lazy_static_registration_and_unregister_lifecycle` unit tests in `model_tests.rs`.

#### Census Before / After R4.5a (`a59faffa3` -> `r4-5a-draw-state-off-ge`)

| Scope | `unsafe_blocks` | `unsafe_fn` | `unsafe_total` | `repr_c` | `test_unsafe` | `untyped_fns` | `int_dispatch` | `raw_ptr_fns` | `c_named_fns` | `ptr_casts` | `c_types` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ee_render` | 512 (`0`) | 618 (`0`) | 1134 (`0`) | 36 (`0`) | 343 (`0`) | 212 (`-3`) | 108 (`0`) | 765 (`-31`) | 438 (`0`) | 347 (`-3`) | 1301 (`-37`) |
| `ee_game` | 2086 (`-3`) | 401 (`0`) | 2501 (`-3`) | 210 (`0`) | 166 (`0`) | 1029 (`0`) | 1478 (`0`) | 1462 (`0`) | 1208 (`0`) | 3021 (`0`) | 4154 (`-1`) |
| **Workspace TOTAL** | **5705 (`-3`)** | **2343 (`0`)** | **8122 (`-3`)** | **724 (`0`)** | **1495 (`0`)** | **3989 (`-3`)** | **3305 (`0`)** | **4836 (`-31`)** | **3841 (`0`)** | **6244 (`-3`)** | **11390 (`-38`)** |

#### Verification
- `cargo fmt --all -- --check`, `cargo clippy --offline --workspace --no-deps --all-targets -- -D warnings`, `unsafe_census.py --ratchet a59faffa3`, `extern_c_classify.py --check --strict`: all PASS.
- `tools/build_game.py` & `tools/build_game.py --test-profile`: both PASS.
- Unit tests (`--test-threads=1`): `ee_render` 902 passed, `ee_game` 1,540 (+ 6 integration, 2 ignored) passed, `ee_sim` 2,671 (1 ignored) passed (0 failed).
- `tools/gates.sh`: `GATES PASS` (`tour`, `ai-game` PT 10888, `lan-game` PT host=2669 joiner=2669).
- `oracle` seed 2: exact match (`CT 3086 pt=43204 tick=43204 ms=2700250 rng=65664aa9 oos=c2b4de7e units=373/e960cc94 ai=73ed1e7a inputs=3`).
- `render_compare.py` (`wgpu` vs saved classic baselines at `1280x1024x24`):
  - `extended` (15/15 steady `yes/yes`): 14/15 shots `<= 0.0066%`, `space-stars-farthest` `0.0408%`, minimap `0.0000%` (3/3).
  - `core` (27/27 steady `yes/yes`): 25/27 shots `<= 0.0054%` (`map-sky-corner`, `map-sky-far`, `stone-fog-edge`, `stone-unexplored` `0.0000%`, `industrial-home-near` `0.0019%`), `stone-home-farthest` `0.0309%`, `stone-volcano` `1.0489%` (particle noise floor).

#### R4.5b Step 1 Progress (`36b992b3f` + review fixes)
- **Positive-only `TextureId` cached on `EeGeTexture` (`crates/ee_render/src/ge/texobj_tex.rs`, `crates/ee_game/src/gamecpp/ro_models.rs`)**:
  - Cached `cached_render_texture: Option<TextureId>` on `EeGeTexture` (positive-only — never negatively caches `None`, so unnamed/unloaded textures retry cleanly on subsequent frames), invalidated on `construct_on_surface`, `set_surface`, `ee_ge_tex_load`, `ee_ge_tex_recreate`, `ee_ge_tex_set_frame` (all formats), `NumMipLevelsToDrop` changes, and `destroy`.
  - Updated `ro_models::{record_for, draw_model_with_state, record_batch}` to resolve model and effect-batch material textures in O(1) via `EeGeTexture::cached_render_texture()`, eliminating per-frame `te_texture_named` string lookups and extra per-draw `with_renderer` locks on steady frames.
- **Typed `EeGeModel` mesh builders & cached `MeshKey` (`crates/ee_render/src/ge/modobj.rs`, `crates/ee_render/src/geval/vertarr.rs`)**:
  - Moved mesh key/data extraction off `dx7/draw_ffi.rs` onto typed `EeGeModel::{mesh_key, mesh_data, build_loaded_node}` shared by `record_for`, `draw_model_with_state`, and `modobj_tests`.
  - Cached `MeshKey` on `EeGeModel` against per-array write revisions on `StandardVertexArray`, `StdColorVertexArray`, and `PolygonArray` (plus explicit invalidation on `allocate`/`store_loaded`/`compute_bounding_volumes`/`compute_normals`/`remove_model_scale`) so steady dynamic/Effects/`draw_model_with_state` frames skip per-draw vertex/index hashing.
- **Regression guards**:
  - Added `stone-volcano-later` crater region assertion `[385, 200, 505, 282]` (`<= 0.50%`; a Linux-capture box that missed the Windows crater, replaced by the scene-located glow check in R4.5b Step 1 crater fix below) to `tools/render_compare.py`, `ro_models::tests::effects_target_routes_static_model_through_dynamic_slot_without_touching_static_id`, and `model_tests::two_games_clear_dynamic_meshes_preserves_static_draw_share_unlike_0acc2ec91` (proving `0acc2ec91`'s `ModelStore::clear()` drops Game 2's static draw share to `0`, failing `two-games`).

#### R4.5b Step 1 crater fix (branch `r4-crater-fix`)
- **Symptom:** on Windows `stone-volcano-later` drew the crater pale grey (`0.8621%`, all in the crater) from `36b992b3f` through `d94d72fd4`; Linux was fine. The old crater box `[385, 200, 505, 282]` was picked on Linux's 1280x1024 captures and saw grass in Windows' 1382x866 ones, so it passed every broken Windows build.
- **Bisect (Windows, `stone` session):** `88d26caef` good (`0.0005%`); `4ac12c31e` (= the iced2 merge `539745581` plus tests) bad; `ce89107de`, `bb2ef4d25`, `36b992b3f`, `d94d72fd4` bad. The culprit merge touches no renderer code, and debug logging alone flipped the result either way: the symptom followed the heap, not the code.
- **Root cause:** the effect render queues (`gfx/effect_obj.rs`, the original's `gEffectQueues`: `std::map<GETexture*, ...>`) drew a pass's effects grouped per texture in texture *address* order. In the crater's pass 6 the order was `sfx_lavaglow` (additive red glow), `sfx_smokepuff` (alpha smoke), `sfx_firetrail` when the bug showed, `sfx_smokepuff` before the glows in the reference: the smoke drawn after the glow covered its red (the frames differ only in red). A third order (`firetrail`, `smokepuff`, `lavaglow`) gave the `0.0480%` variant seen in some runs (smoke puffs over the crater grey instead of red).
- **Fix:** `EffectDraws::draw_order` draws each effects flush's additive quad batches (`Blend::Add`, no depth write) after its other draws, in submission order (they commute, so the queue order no longer matters, and it is the reference look); the queues group by texture in first-queued order instead of address order (no address orders anything). Tests: `draw_order_puts_additive_glows_after_blended_smoke_and_models`, the GPU test `additive_glow_over_blended_smoke_keeps_its_red_whatever_the_submission_order`, and `the_render_queues_keep_queue_order_not_texture_address_order_and_release_their_references` (fails on the address order).
- **Check:** `render_compare.py`'s crater check now locates the glow in the reference capture (largest glowing-red patch in the 5-80% height band) and fails above `5%` differing or when the reference has no glow; on Windows it reads `100%` FAIL on `4ac12c31e`, `ce89107de`, `bb2ef4d25`, `d94d72fd4` and the earlier `R4D` run, `0%` PASS on `88d26caef` and the fix (`tools/render_compare_tests.py`).
- **Census laundering undone:** `EeGeModel::mesh_data` is again an `unsafe fn`, the raw array dereferences in two documented `unsafe fn` accessors (`vertex_array`, `polygon_array`) shared with `mesh_key` (`ee_render` `unsafe_fn` `617 -> 620`, honest).

- **Checks (Windows, merged tip `r4-crater-fix`):** both builds link; clippy `-D warnings` and rustfmt clean; workspace tests pass except two load-sensitive tests untouched here (`gx::gpu::tests::device_dropped_bind_groups_stay_bounded_when_the_gpu_lags` passes alone and fails under concurrent load; `ee_net` `tokio_host` UDP/TCP tests fail while other harness sessions hold the LAN ports); census ratchet vs `origin/rust`: only `ee_render` `unsafe_fn 617 -> 620` (the restored boundary); `gates.sh` `GATES PASS` (tour, ai-game PT 10224 `alive_computers [2, 3]` `classic_lua` x2, lan-game PT 3209/3203); oracle seeds 2-7 equal to golden (598 digests); `two-games` PASS (static share 0.5 in both games, 0 rebuilds); editor exercise PASS. `core` vs `20261208-022505-A`: `stone-volcano-later` `0.0005%` (crater `0%` PASS, was `0.8621%`), all other shots `<= 0.0072%` but `stone-volcano` `1.4385%` (the rising cone's jitter draws a process-wide generator once per graphics queue, so its shape follows the frame count: seen on `88d26caef` too) and `industrial-home-near` `0.0237%` (an unpinned citizen animation, unsteady in both runs). `extended` vs `20261208-024233-A`: all `<= 0.0100%` but `world2d-placement` `0.4640%` (the HUD's new placement cost text, `House: Stone: 40 Wood: 50 (E)`, from `origin/rust`'s iced HUD, not the renderer).
- **`two-games` on `0acc2ec91`:** not run there: `0acc2ec91`'s renderer stats line has no `static` / `dynamic` / `dynamic_rebuilds` counters (they came with `b7d88f0d7`, after it), so `fixture_game.py`'s `assert_static_draws` could only fail with "no renderer stats lines recorded", not on the static draw share it checks. The evidence that the check catches `0acc2ec91`'s `ModelStore::clear()` stays the unit test `two_games_clear_dynamic_meshes_preserves_static_draw_share_unlike_0acc2ec91`; a live proof needs `0acc2ec91` with the counters backported.

#### Concrete Remaining R4.5b Steps (Deleting `modobj` / `manobj` / `vertarr` & 3D `smallobj` / `texobj`)
1. **Per-frame setters -> `ModelDrawState`**: switch `ee_render/src/gfx/{ro_units.rs, shadows.rs, effect_*.rs}` (via `gfx/raster_direct.rs`) from mutating `EeGeModel` transforms, frames, opacity, and sub-model offsets (`beam::stretch`/`unstretch`, `sub_model_offset`) to building `ModelDrawState` + sparse `NodeOverride` directly.
2. **Player colour & remaining `EeGeMat` reads**: resolve player-colour material indices and material overrides from `LoadedNode::materials` + `Textures` (`TextureId`), retiring `gfx/tags.rs::set_material_color`, `ro_models::read_mats`, and 3D `EeGeMat` usage.
3. **Procedural meshes through `MeshTable` / `ModelStore`**: migrate selection rings, placement ghosts, farm meshes, the command-target arrow (`screens/cu_direct.rs`), and effect quad batches (`gamecpp/{gfxops_direct.rs, effect_host.rs}`) to direct `MeshTable`/`ModelStore` builders, retiring `manobj::ee_ge_modman_create*` and `geval/vertarr`.
4. **(Done: r45i, below.) Metadata, tag points & picking off `GEModel`**: serve `Center`, `BoundingBoxes`, `FrameCount`, `FrameTagPoints`, `InternalTransforms`, `Parent`, `Name`, and `PlacedModel` visibility (`ee_game/src/gamecpp/{camera_host.rs, unit_class_host.rs, unit_gfx.rs, render_object.rs, ro_misc.rs, picker.rs, unit_objs.rs}`, `preload_media.rs`, `ee_render/src/gfx/{effect_reads.rs, gobj_media.rs, rfil.rs, units_lists.rs}`) from `LoadedModel` / `CollisionStore`.
5. **Split `smallobj` / `texobj`**: separate the old-UI 2D objects (`EeGeWin`, `EeGeText`, `EeGeFont`, 2D `texobj*` surfaces/sprites, kept until `iced` Phase 3) from the retired 3D material/texture objects (`EeGeMat`, 3D `EeGeTextureManager`).
6. **(Done for 3D: r45i, r45j below; vertarr stays for the 2D objects and the effect batches.) Delete `modobj` / `manobj` / `vertarr`**: once steps 1–5 land, delete `ge/modobj*.rs`, `ge/manobj*.rs`, `geval/vertarr*.rs`, and the remaining 3D `ro_models.rs` GE-read bridge.

### R4 Step 2 (leftover): Retiring `ge/tmobj.rs` (`EeGeTerrainMesh`) — inventory (2026-12-09, branch `r4-step2-tmobj`)

`EeGeTerrainMesh` is reached by every caller through a double box (the map's `terrain_mesh_handle: usize` -> a
boxed `GeTerrainMeshObj { rust: *mut EeGeTerrainMesh }`, read with `records::at_head_mut`), and its object reaches
its texture sets, textures and clock through a host function (`EeGeTmOp`, `tm_game_host`, `direct_op`). Every use:

| Caller | Reads / writes | Through |
|---|---|---|
| `ee_game gamecpp/map_more.rs` `terrain_mesh_new`/`terrain_mesh_delete` (map alloc/delete) | creates/destroys the object (texture sets deleted, terrain textures released) | `ge::game_hosts::ee_ge_tm_game_new`, `EeGeTerrainMesh::destroy`, `#[repr(C)] GeTerrainMeshObj` |
| `map_more.rs` `EE_UNITS_MAP_SAVE_MESH_LOAD` | the registered sets' validity (`TerrainField::load`) | `valid_texture_sets` via `records::ref_of(mesh_of(map))` |
| `map_more.rs` `EE_UNITS_MAP_SAVE_TERRAIN_LOAD`, `map.rs::terrain_mesh`, `screens/editor_selt_ffi.rs` (terrain load/unload) | a terrain's texture set by id (attach / detach textures) | the raw `GETerrainMesh*` -> `db_media::ee_gamecpp_db_terrain_mesh` -> `ee_ge_tm_texture_set` (`DbGeCmd::TerrainTextureSet`) |
| `map.rs::map_register_terrain_sets` | registers one texture set per terrain (`tset_make`, the C++-shaped `*mut *mut EeGeTextureSet`), then the global water state (`set_global_water_state`: water frames, 33x33 water texture grid, underwater colours) and the colour table | `ee_ge_tm_register_texture_set_out`, `MapCmd::{RegisterTextureSet, WaterAndColors}` |
| `map.rs::map_destroy`/`map_create_tiles` | the global water set id | `MeshRef::get(EeGeTmVal::GlobalWaterSetId)` |
| `render_object.rs::ee_gamecpp_ro_fn10e8d1` (terrain frame set-up) | sets the space-cliff textures, plans the visible frame (`update_visible_terrain`: references this frame's materials, releases the last's) | `RoCmd::UpdateTerrain`, `ee_ge_tm_set_space_cliff_textures`; `mesh_cliff_textures` (`EeGeTmVal::SpaceCliffTextureCount`) |
| `render_object.rs` (fill lists, glow, rows; 3 sites) | the visible tile rows | `mesh_visible_rows`/`mesh_visible_row` -> `RastCmd::{MeshGet, MeshVisibleRow}` -> `ee_ge_tm_get`, `ee_ge_tm_visible_row_parts` |
| `gfxops_direct.rs` `GfxCmd::{VisibleRect, GlowRows}` | bottom-left, tile dimensions, row count | `ee_ge_tm_get_pair`, `ee_ge_tm_get` |
| `rast.rs` `light_terrain`/`transform_to_camera` -> `dx7/draw_ffi.rs` | row count, visible water share | `ee_ge_tm_get(_f)` on a `*mut EeGeTerrainMesh` |
| `ro_views.rs::ee_gamecpp_te_frame_starting` | the fog of war (`update_fog_of_war`: point visibility, water/space shares) | `records::ref_mut(world_mesh())` |
| `ro_views.rs::te_terrain_frame` | the plan, the material map in draw order, the terrain window (fog + ripple), the colour table (`MeshPoints`) | `&EeGeTerrainMesh` from the snapshot's `mesh: usize` |
| `ro_views.rs::wa_water_frame` | the water materials' textures, the water colour, the plan | as above |
| `rts/render_objects.rs` (WATER, 0) | steps the water animation (shared static clock) | `EeGeTerrainMesh::update_water_animation(world_mesh())` |
| `render_object.rs::restart_frame_clocks` | TEST ONLY: restarts the shared water clock | `EeGeTerrainMesh::restart_water_animation` |
| `minimap.rs` `MiniMapIoHost::vertex_color` | the colour table | `records::at_head_mut::<EeGeTerrainMesh>` on a stored `*mut` |
| `ee_render renderer/terrain.rs::plan_window` | `EE_GE_TM_SIDE` | constant |
| `ee_render ge/tmobj_tests.rs` (7 tests, mock host) | creation, colour table, water state, frame reference/release, water steps, restart, out forms | the seams |
| `tools/harness/fixture_game.py` | comment only (`EE_SIM_CAPTURE` pins the texture order) | — |

There is no C++-captured golden left on the object (`ge/tmobj_golden.rs`/`golden_gtm.txt` were retired in R4.4a);
`ge/golden_visible.rs` pins the visible plan (`terrain_visible.rs`), which stays. The plan for this step:
`terrain_visible.rs`, `terrain_water.rs` and `terrain_volume.rs` move under `renderer/` (0 `unsafe`, used only by the
terrain's render state and the passes); the texture sets become a renderer type (`TerrainTextureSet`, texture
references through typed callbacks, not the C++ double box); the object becomes `renderer::terrain_state::TerrainRender`
owned by its map (a typed render slot on `ee_sim::world::Map`, no address), with typed accessors in place of
`EeGeTmVal` and the `ee_ge_tm_*` forwarders, the clock passed in, and its tests moved onto the new type.

### R4 Step 2 Completion: `EeGeTerrainMesh` retired (2026-12-09, branch `r4-step2-tmobj`)

What moved where:

- `ge/terrain_visible.rs`, `ge/terrain_water.rs`, `ge/terrain_volume.rs` -> `renderer/` (unchanged code; `ge/golden_visible.rs`
  still pins the plan).
- `ge/tmobj.rs` (`EeGeTerrainMesh`, `EeGeTmOp`, `EeGeTmVal`, the `ee_ge_tm_*` forwarders, `MeshPoints`) and
  `ge/texset.rs` (`EeGeTextureSet` behind a C++-shaped double box) -> `renderer/terrain_state.rs`:
  `TerrainRender` (texture sets, colour table, water animation, last visible plan, fog of war point visibility,
  material map) with typed methods; `TerrainTextureSet` (owned values, `Drop` releases); `TextureSetId`;
  `TextureRefs` (the GE texture reference counts as two safe fn pointers, `ge::game_hosts::GE_TEXTURE_REFS`;
  `unsafe` only where a texture enters: `TerrainTextureSet::set`, `TerrainRender::set_space_cliff_textures`);
  `RenderPoints` (the new renderer's `TerrainPoints`). The water clock is passed in (`update_water_animation(now)`).
  The visible rows/window/flags are read from the plan instead of being copied into fixed arrays.
- Ownership: `ee_sim::world::Map::render` (`MapRenderSlot`, an opaque `Box<dyn Any + Send>` the simulation never
  reads) replaces `terrain_mesh: usize`; `ee_game::gamecpp::rast::{attach_render_terrain, render_terrain_of[_mut],
  world_render_terrain[_mut]}` downcast it. The map drops it in `map_delete` (sets first, then the frame's
  textures, as `~GETerrainMesh`). `EeCxxTerrainMesh`, `GeTerrainMeshObj`, `tset_make`, `tm_game_host`,
  `ee_ge_tm_game_new` are gone.
- Callers: `map.rs` (registration, water state, colour table, water set id), `map_more.rs` (create/destroy, save
  load validity, terrain load), `db_media.rs` (attach/detach a terrain's textures to `&mut TerrainTextureSet`),
  `editor_selt_ffi.rs`, `render_object.rs` (visible frame, cliffs, rows, restart), `rts/render_objects.rs` (water
  step), `ro_views.rs` (fog, terrain and water frames; the snapshot keeps the map only), `minimap.rs` (colour
  table), `gfxops_direct.rs` (window, rows), `rast.rs` + `dx7/draw_ffi.rs` (light/ripple take the counts they read).
- Tests: the seven `tmobj_tests.rs` mock-host tests moved onto `TerrainRender` (`terrain_state_tests.rs`, eight
  tests: reference/release order, water state and steps, restart, frame references, fog, colours, cliffs). No
  C++-captured golden was left on the object.

Remaining GE ties: the textures are still GE texture addresses (`usize`) until GE's texture objects retire (R4.5b
step 5); `terrain_visible.rs` still uses `ge::texture::texture_set_slot` and `ge::viewport::GeViewport`.

#### Census (`origin/rust` 59bdf152c -> `r4-step2-tmobj`)

| Scope | `unsafe_blocks` | `unsafe_fn` | `unsafe_total` | `repr_c` | `test_unsafe` | `untyped_fns` | `int_dispatch` | `raw_ptr_fns` | `c_named_fns` | `ptr_casts` | `c_types` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ee_render` | 0 | -24 | -23 | 0 | -7 | -3 | -1 | -23 | -15 | -9 | -26 |
| `ee_game` | -1 | 0 | -1 | -1 | 0 | 0 | 0 | -9 | 0 | -9 | -12 |
| `ee_sim` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

Lines: `crates/` +949 / -1,459 (the moved files counted once each side).

#### Verification

- `tools/build_game.py` and `--test-profile`: both PASS. `cargo clippy --workspace --all-targets -D warnings`,
  `cargo fmt --check`: PASS. Tests: every crate passes (`ee_render` 914, `ee_game` 1,572 + 6, `ee_sim` 2,672, ...);
  two timing tests failed once under load and passed alone (`ee_net` `udp_lan_query_collect_datagrams_real_time_window`,
  `ee_render` `gx::gpu::tests::device_dropped_bind_groups_stay_bounded_when_the_gpu_lags`).
- `unsafe_census.py --ratchet origin/rust`: PASS.
- `oracle` seed 2: `sim capture: PASS (106 digests equal to golden_cpp.txt)`.
- `render_compare` against an `origin/rust` (57df47d6e) build of the same test profile, same data: every core shot
  0.0000% (`editor-*`, `map-*` incl. coast/water/island/sky, `stone-*` incl. fog/unexplored, `nano-*`,
  `industrial-home-far` 0.0001%, `map-overview` 0.0001%) except `middle-home-near` 0.0237% (a unit's animation,
  box 219,573-268,614) and the volcano shots, whose run-to-run modes are the base's own (two base runs: 0.0000% and
  1.4337% between themselves; the branch matches the second at 0.0000%). Extended: `world2d-labels`,
  `editor-grid-mid/far`, `space-home-mid/far`, `space-stars-farthest`, `ortho-home-mid/far`,
  `trilinear-home-near/far` 0.0000%. `ui-world2d` fails its PT 1000 halt on the base build too (the machine's load).
  Under load (other lanes' games on the software adapter) both builds sometimes capture a stale frame after a zoom
  (`GX: read-back ... timed out`); those shots were played again alone.
- `fixture_game.py --exercise editor`: PASS (base: PASS).
- `bash tools/gates.sh`: `GATES PASS` (`tour`; `ai-game` PT 10306, units [5, 30, 29], `classic_lua` x2; `lan-game`
  PT host=3290 joiner=3289). A first run concurrent with scene runs failed the tour's "no new frame presented"; the
  base build fails the same way under that load.

### R4.5b Steps 1–3 (2026-12-09, branch `r45b-drawstate`)

What moved:

- **Step 1, the draws' per-frame state** (`a14a3ae97`): the raster table's setters (`gfx/raster_direct.rs`:
  `model_transform`, `model_transform_scaled`, `model_pre_transform`, `model_scale`, `model_opacity`, `model_frame`,
  `model_tween`, the tracer beam's `stretch`/`unstretch`, the gate's `sub_model_offset`) and `GfxCmd::VolcanoPrepare`
  write the drawn model's root `ModelDrawState` (`EeGeModel::with_root_draw`: the setter's model's sub-model path
  up its `parent` links) instead of the GE model's `pre`/`post`/`graphics`, scale, opacity and frames. Every drawer
  (`gfx/ro_units.rs`, `shadows.rs`, `effect_*.rs`, `ro_terrain.rs`) goes through those setters, so none mutates GE
  draw fields any more. The state keeps the original's semantics, unit tested
  (`draw_state_setters_keep_the_originals_semantics_through_the_walk`): a value stays until set again (models are
  shared by every unit of a type: the original relied on it, e.g. `effect_shot` resets the opacity it set); the
  identity is stored as `None`; opacity, frames and fraction set on a node reach its own sub-models (the walk now
  inherits them from the parent node, not the root) and drop what was set below; the beam's stretch is a frame-0
  internal-transform override (`NodeOverride::internal_frame0`). `model_prepare` is a no-op: the walk composes every
  transform (`compose_graphics_transform`), for procedural models too (their explicit GE graphics transforms are no
  longer read). `ro_models::record_for` clones the root's state: no per-sub-model transform or scale reads.
- **Step 2, the colours** (`1a7ef71af`): `model_color`, `model_material_opacity` and the graphic objects' player
  colour (`EeGfxGraphicTags::set_color` -> `TagModels::set_material_color`) set `MaterialDrawOverride`s in the same
  state (`set_material_color`/`set_material_opacity`, at the material's sub-model path); `ro_models` lays them over
  the GE materials field by field (`lay_materials`). The GE material colours are written only at load.
- **Step 3, the effect quad batches** (`238afe2f1`, `fb420048d`, `40561fb7a`): `gfx/effect_batch.rs` keeps both
  batches' vertices as `EffectVertex` (packed as `StdColorVertexArray::set_vertex` packed them; unit tested against
  it), typed by `EffectBatchKind`; the raster table's `batch_draw` hands them to `ro_models::record_batch`.
  `effect_host.rs`'s GE coloured vertex arrays (`BATCH_VERTICES`, addresses in `AtomicUsize`), its
  `ee_gamecpp_fx_batch_quad/create/delete` and the table's `batch_quad` entry are gone.

Retired: `raster_direct::prepare`, `ee_ge_mod_prepare_transforms`, `ee_ge_mod_set_current_frame`, the GE model's
draw-state getters (`pre_transform`, `post_transform`, `graphics_transform`, `graphics_scale`, `opacity`,
`current_frame`, `next_frame`, `fractional`), the GE material colour/opacity writes of `raster_direct` and of
`tags::CppModels::set_material_color`, the effect batches' GE arrays.

Still on GE (the rest of steps 2 and 3):

- **Material textures and stages.** `model_texture`, `model_own_texture`, `frame_textures`, `texture_frame`,
  `texture_wrap`, `GfxCmd::ModelSetTexture` and `cu_direct`'s arrow texture still set GE material textures, and
  `ro_models::read_mats` still reads every material's texture, stage and loaded colour per draw (a sub-model walk for
  models with sub-models). A texture cannot be a `TextureId` fixed at set time: animated textures change frame after
  they are set (`texture_frame` on the GE texture; `cached_render_texture` is dropped then), so textures need a
  renderer-side animated texture (a `TextureId` per frame plus the current frame) first: with step 5 (`texobj`).
  The player colour's material indices still come from the GE material names at load (`collect`).
- **Procedural meshes.** Selection and area rings (`ro_units::load_media`, `draw_rings`' `store_mesh` per unit),
  the placement ghost (a unit model), the plane models (`effect_batch::create_planes`), shadows' quad, farm meshes
  (`effect_farm`: `create_sub_model`, `copy_vertices`, `set_vertex_point` sway), the command-target arrow
  (`cu_direct`: `vertex_set`, `ee_ge_pa_set_index`) and `ui15a_direct`'s unit direction model are GE models made by
  `ee_ge_modman_create*` over GE vertex/polygon arrays, synced into `ModelStore` by mesh key. Building them directly
  needs a non-GE model handle in the `Raster` trait (today `EeGfxModel` is a `GEModel*`): a typed procedural model
  id the table's `create_model`/`store_mesh` return and the draws take.

#### Census (merged base `373ddebc0` -> `r45b-drawstate`)

`ee_render`: `unsafe_blocks` -8, `unsafe_fn` -1 (+1 `EeGeModel::with_root_draw`, honest: it follows raw `parent`
links; -2 the retired GE setters), `unsafe_total` -9, `raw_ptr_fns` -1, `c_named_fns` -2, `test_unsafe` +1.
`ee_game`: `int_dispatch` -5, `raw_ptr_fns` -3, `c_named_fns` -3, `ptr_casts` -3, `c_types` -3. Ratchet: PASS.

#### Verification (Windows, merged tip)

- `tools/build_game.py` and `--test-profile`: both PASS. `tools/rust_build.py gate`: PASS, no failure (`ee_render`
  920, `ee_game` 1,603, `ee_sim` 2,673, ...).
- `oracle` seed 2: `sim capture: PASS (106 digests equal to golden_cpp.txt, 4 without a golden)`.
- `bash tools/gates.sh`: `GATES PASS` (tour; `ai-game` PT 10316, units [5, 30, 29], `alive_computers [2, 3]`,
  `classic_lua` x2; `lan-game` PT host=3081 joiner=3085).
- `core` vs `20261208-022505-A`: every shot as on `r4-crater-fix` (`<= 0.0072%`), `stone-volcano-later` `0.0005%`
  (crater `0%` PASS), `industrial-home-near` `0.0237%` (unsteady in both runs), `stone-volcano` `1.4385%` (the
  frame-count jitter mode; a step-1-only run read `0.0044%`, the other mode). `extended` vs `20261208-024233-A`: all
  `<= 0.0100%` but `world2d-placement` `0.4640%` (the iced HUD's placement text). Same numbers as the crater fix's
  merge, so no A/B against an `origin/rust` build was needed.
- `two-games`: PASS (static share 0.5 in both games). `fixture_game.py --exercise editor`: PASS.

### R4.5b Step 2 rest: animated textures, material textures in the draw state (2026-12-09, branch `r45c-textures`)

What moved:

- **A renderer-side animated texture** (`renderer::textures`): `AnimatedTextures` (typed generational ids) holds a
  texture's frames as `TextureId`s (`<name>`, `<name>@<k>`, decoded by name once), the frame it shows now and its
  `TextureStage` (MIP bias, addressing, colour/alpha operations: one per texture, as GE sets a format-0 texture's
  stage on every frame). A material holds a `MaterialTexture`: the texture at a fixed frame (a unit's frame textures)
  or at the frame it shows when drawn (`frame: None`); the walk resolves it at record time.
- **Material textures in the draw state**: `model_texture`, `model_own_texture` (every material of the model and its
  sub-models), `frame_textures` and `GfxCmd::ModelSetTexture` set `MaterialDrawOverride::texture` in the drawn root's
  `ModelDrawState` (`set_material_texture`), sticky like the other overrides. `texture_frame` and `texture_wrap` still
  set the GE texture, whose `SetFrame` and stage setters give the frame and stage to its renderer texture
  (`EeGeTexture::render_texture`, positive only; a reload marks it stale and refills the same id).
- **`ro_models::read_mats` retired**: the GE materials' textures, colours and opacities (written only by the loader
  now) are taken once per `ModelId` at its first draw (`ModelStore::set_loaded_materials`, again after a dynamic
  rebuild) instead of per draw with a sub-model walk. `MaterialDrawOverride`/`LoadedMaterial` lost their stage fields,
  `lay_materials` and `cached_render_texture` are gone; `cu_material_texture` (a GE material write nothing read) too.
- **A wgpu regression fixed on the way** (toward the classic baseline): a material holding a named animated
  `GETexture` resolved to frame 0's file whatever `texture_frame` had set, so fires (`sfx_fire1`, 16 frames), sparks,
  smoke trails, muzzle flashes, the click confirmation and the effect batches showed one frame. The classic drew
  `GetFrameTexture`. No core or extended shot shows an animated effect past frame 0, so the reference runs do not
  move; it is visible in play (a change toward the classic look, reported for the owner's approval).

Census vs `origin/rust` (ratchet reports FAIL; every rise is honest): `ee_game` `unsafe_fn` +2
(`ro_models::material_texture`, `db_media::texture_animation`: GE textures read by address, as `unsafe fn` with
their contracts instead of safe readers), `unsafe_blocks` -1 (the arrow's dead material write); `ee_render`
`unsafe_fn` +2 (the census counts the raster table's `unsafe fn` pointer type, `EeGfxRaster::material_texture` and
its alias), `unsafe_blocks` -3 (the GE material texture writes), `unsafe_total` not above the base.

Verification (Windows, merged with `origin/rust` 9d32ec8e9): both builds PASS; `rust_build.py gate` PASS (`ee_render`
921, `ee_game` 1,610, `ee_sim` 2,673, no failure); oracle seed 2 PASS (106 digests, 4 without a golden);
`gates.sh` GATES PASS (ai-game PT 10398, units [5, 30, 29], `alive_computers [2, 3]`, `classic_lua` x2; lan-game PT
2966/2972); `core` vs `20261208-022505-A`: all `<= 0.0072%` but `stone-volcano` 1.4385% (the jitter mode),
`industrial-home-near` 0.0237% (unsteady), `middle-home-near` 0.0305% (the citizen at 200-260, 560-640, the unit
animation r4-step2 saw), crater 0% PASS; `extended` vs `20261208-024233-A`: all `<= 0.0100%`
(`world2d-placement` 0.0071%); `two-games` PASS; editor exercise PASS. Not covered by any shot: an animated effect
past frame 0 (fires), farms, the command arrow.

Still on GE (3D): the base materials are read from the GE materials once (`record_for`), `frame_textures` reads the
GE material texture indices, the texture handles in the `Raster` trait are still `GETexture*` (`EeGfxModel`), and
`texture_frame`/`texture_wrap` write GE textures that push to the renderer. These go with step 5 (`texobj`).

### R4.5b Step 3 rest (procedural models): inventory (done below, but the farm ground and the volcano)

`EeGfxModel` (`*mut c_void`) is both the model and the texture handle of the `Raster` trait (334 uses in 19 files).
A typed procedural model needs, in order: (1) a separate texture handle type in the trait (`texture_frame`,
`model_texture`, `load_texture`, `batch_draw`, ...); (2) a model handle enum (`Ge(GEModel*)` | `Built(BuiltModelId)`,
`BuiltModelId` a generational id into a renderer table of `{ ModelId (dynamic, ModelStore), ModelDrawState, vertex
and index data }`) taken by every model setter, `model_draw` recording a `Built` model straight from the table;
(3) `create_model`/`create_sub_model`/`store_mesh`/`material_ranges`/`vertex_point`/`set_vertex_point`/
`copy_vertices`/`model_bounds`/`model_normals`/scrolls on `Built` models operating on the table (the mesh re-keyed on
change, as `sync_dynamic_model` does by content hash today); (4) the callers: `ro_units::load_media` (area and three
selection rings, `store_mesh` per drawn unit), `effect_batch::create_planes`, `effect_farm` (ground/crops, sway via
`set_vertex_point`, `copy_vertices`), `effect_quake`, `effect_weather` (rain drop), `effect_volcano` (vertex edits of
a loaded model: stays `Ge`), `shadows`' quad, `cu_direct`/`ui15a_direct::cu_model_new` (the arrow:
`ee_ge_modman_create`, `cu_point`/`cu_vertex*` vertex and polygon writes); (5) retire `GfxCmd::CreateModel`,
`ee_ge_modman_create*` callers and the `geval/vertarr` uses they leave. The placement ghost is a unit's loaded model
(stays `Ge` until step 4/6).

### R4.5b Step 3: procedural models built in Rust (2026-12-09, branch `r45d-procmodels`)

What moved:

- **A texture handle apart from the model handle** (`963aa8aa3`): `EeGfxTexture` (still the GE texture, until step 5)
  and `EeGfxObject` (a graphic object, `group_color`'s) in the `Raster` trait, the raster table, `raster_direct`, the
  effects' hosts and the units' records. `ro_units`' and `ro_terrain`'s media arrays are split into textures and
  models.
- **A model handle enum**: `EeGfxModel` is `Ge(GEModel*)` or `Built(BuiltModelId)`. `renderer::built_models` is the
  renderer's table of built models (typed generational ids, owned by `Renderer`): what `CreateModel` made of its counts
  (one frame, one material, one LOD, a vertex array with or without colours), the mesh operations the draws make
  (`store_mesh`, `material_ranges`, `set_vertex_point`, `copy_vertices`, normals and bounding volumes through
  `ge::model_geom`, the uv scrolls), sub-models, outside references (a root goes at its last dereference, its
  sub-models and store entries with it), and the root's `ModelDrawState` (a sub-model's setters write the root's at
  its path). Its draw (`Renderer::record_built_for`) rebuilds the model's dynamic `ModelStore` entry only when the
  model changed since its last draw (a revision, not a key walk). Every raster setter dispatches on the enum.
- **The callers**: the raster table's `create_model` builds in Rust, so the effects' planes, the selection and
  area-effect rings, the ground shadows' quad, rain and snow, the earthquake, the farm's draw copies and the sky's
  (undrawn) models are built models. Their statics are `BuiltSlot`s (an `Option<BuiltModelId>`); the effect head's
  plane model is an `EeGfxModel` (handed to the answers by value: one pointer read less) and is released by
  `effect_obj::release_model` (a GE model through the world, a built one in the renderer). The command arrow
  (`ui15a_direct::cu_model_new`) is built with its quad (`command_units_calls::arrow_mesh`); its record keeps the id
  as `BuiltModelId::to_raw` (0: none, as the zeroed control has it), and the eleven `cu_point`/`cu_normal`/
  `cu_coordinate`/`cu_vertex*`/range/`cu_bounds` shims are gone. `draw_model_with_state` draws only built models.
- **Retired**: the GE-model creation of every procedural model above, `ee_ge_modman_create` in `cu_model_new`, the
  arrow's GE vertex/polygon/material writes (`cu_direct`'s `model`, `model_part`, `array_rust`, `vertex_set`,
  `polygon_index`, `material_set`), `obj_direct::model_dereference`, the effects world's `model_reference`, the GE
  branch of `ro_models::draw_model_with_state`.

Still on GE:

- **The farm's ground** (`effect_farm`'s `ground` and its sub-models, the placeholder and the crops): the farm hands it
  to its unit's physical model (`set_scaled_model` -> `EE_UNITS_CU_T_PM_SET_MODEL` -> `ee_ge_pm_set_model`, a
  `GEModel*` slot in `ee_sim`'s `UnitPhysicalModel`), and its bounding radius reaches the effects' saved state (EFST).
  It is made by `Raster::create_ge_model` (the table's `create_ge_model`/`create_ge_sub_model`/`store_ge_mesh`, which
  is `GfxCmd::CreateModel` underneath); its draw copies are built and take its vertices (`copy_vertices`, GE into
  built). It moves when a unit's physical model can hold a built model (an `ee_sim` change; the collision store
  already ignores procedural models).
- **The volcano's model** (`effect_host.rs`' `volcano_build`: `gfxops_direct::create_model`, `mat_set`,
  `volcano_model_prepare`, `ge_model_radius_f`; `effect_volcano`'s vertex edits): its radius also reaches EFST.
- So `GfxCmd::CreateModel`, `ee_ge_modman_create`/`_create_sub` and `gfxops_direct::store_mesh` keep these two
  callers; `geval/vertarr` keeps the GE models' (loaded models', the volcano's, the farm ground's) uses.
- The placement ghost is a unit's loaded model (step 4/6).

Note for EE-SIM: the effects run there (oracle, `effects`, `calamity` captures) and now build their models in the
renderer's table, so `gx::ffi`'s shared state is made there on first use (no device: `Gx::with_settings` and an empty
`Renderer`). Nothing the captures read comes from a built model (the farm's radius is the GE ground's).

Census (origin/rust `a864d326e` -> `r45d-procmodels`; ratchet vs origin/rust: PASS): `ee_render` unsafe forms
unchanged, `crust_c_types` -4, `crust_int_dispatch` -4, `test_unsafe` +1 (the GE-vs-built parity test builds a GE
model through its arrays); `ee_game` `unsafe_blocks` -10, `unsafe_total` -10 (the arrow's GE shims,
`obj_direct::model_dereference`), `crust_untyped_fns` -8, `crust_ptr_casts` -3, `crust_raw_ptr_fns` -1,
`crust_c_types` -2.

Verification (Windows, merged with `origin/rust` 5b3376e66): both builds link; `rust_build.py gate` PASS (`ee_render`
929, `ee_game` 1,611, `ee_sim` 2,674, no failure); oracle seed 2 PASS (106 digests, 4 without a golden); `effects`
seed 2 PASS (3 digests: EFST equal); `gates.sh` GATES PASS (ai-game PT 10180, units [5, 30, 29],
`alive_computers [2, 3]`, `classic_lua` x2; lan-game PT 3121/3125); `core` vs `20261208-022505-A`: all
`<= 0.0072%` but `stone-volcano` 1.4385% (the jitter mode), crater 0% PASS; `extended` vs `20261208-024233-A`: all
`<= 0.0100%` (the ring shots `world2d-bars`, `-dragbox`, `-damaged-bldg`, `pointer-3d` 0.0072%, the
`stone-home-mid` difference every run has); `procmodels` A/B against an `origin/rust` build: `pm-quake` 0%,
`pm-hurricane` 0%, `pm-overview` 0.0001% (one pixel), `pm-overview-far` 0%; `two-games` PASS (0 dynamic rebuilds in
steady frames); editor exercise PASS. Not covered by a shot: the command arrow (no right-drag in the fixture), rain
drops, farms up close; the parity test covers their meshes.

### R4.5b Step 3 rest: the farm's ground and the volcano built in Rust (2026-12-09, branch `r45e-farm-volcano`)

R4.5b step 3 is now finished: the game creates no GE model. Every procedural model is a built model. The GE model
manager only loads models.

- **The farm.** Its ground and the ground's sub-models (the placeholder and the crops) are built models
  (`create_model(.., 1, "farm ground model", 0)`). The vertex sway, `copy_vertices` into the draw copies and the
  bounds now all run on the built table. The unit no longer holds the model. `set_scaled_model` became
  `set_scaled_volumes(Option<ModelVolumes>)`: the unit's GE model is released, the tile scale is set, and the
  ground's centre, frame 0 radius and box go into `UnitPhysicalModel::built_volumes` (ee_sim). That field is cleared
  whenever a GE model or no model is set. None (no ground) keeps the old "no model". The slot's readers take the
  volumes when they are set:
  - `camera_host`'s unit point (the centre, the box's height);
  - the picker's pixel size (`rastobj::volumes_pixel_size`; the pick entry carries `volumes`);
  - `render_object::drawn_complex` and `unit_class_host`'s `IN_VIEW` (`physical::volumes_visible`: `model_visible`
    with the identity internal transform);
  - combat's `Q_MODEL` (`host_fwd::unit_has_model`).

  The collision store ignored the ground before and still does. The farm's EFST radius is the built ground's
  (`model_geom`, the same `f32` order).
- **The volcano.** `effect_host::ee_gamecpp_fx_volcano_build` builds its model through the raster table: create,
  reference, material ranges, mesh, normals, bounds, the post transform, the centre from `bounding_volumes`, the
  radius, material 0's texture. A model from an earlier build (from `Repair`) is now released; the original leaked
  it. The effect head's `volcano_model` is an `EeGfxModel`, released by `effect_obj::release_model`.
- **Retired:**
  - `GfxCmd::CreateModel`, `VolcanoPrepare`, `ModelSetTexture` and `MatSet`, and `gfxops_direct::create_model`,
    `store_mesh`, `mat_set`, `volcano_model_prepare` and `model_set_texture`;
  - the raster table's `create_ge_model`, `create_ge_sub_model` and `store_ge_mesh`, and `Raster::create_ge_model`;
  - `ee_ge_modman_create` and `_create_sub`, `cppobj::made::model_make_counts`, `ee_ge_mod_new_with_counts` and the
    created-model name counter (`managers::next_created_model_name`, `MODEL_NUMBER`);
  - `BuiltModels::write_vertices`;
  - the GE branches of `raster_direct`'s procedural mesh operations (`vertex_count`, `vertex_point`,
    `set_vertex_point`, `bounds`, `normals`, `material_ranges`, `copy_vertices`), with their `vertarr` and
    `ee_ge_mat_set` uses.

  The manager golden (`golden_modman.txt`) creates the models it then loads, removes and dumps. Its `create` and
  `create_sub` steps are now the replay's own code: the `ModelNew`, `ModelNewSub`, `ModelName` and `ModelSetSub`
  ops are `#[cfg(test)]`, and the name counter is a field of the replay.
- **Also fixed** (a Wave 4 regression): `effect_reads::ghost_units` nested a world access (`ghosts::count` inside its
  own `with_world`). EE-SIM panicked in the `effects` capture.

Still on GE (3D):
- loaded models: units, the placement ghost (step 4/6), graphic objects. Their scrolls, stretches and frame
  textures in `raster_direct` keep the `vertarr` uses;
- the textures (step 5). `EeGeModel::create_with_counts` remains only as the tests' GE model factory (modobj tests,
  the GE-vs-built parity test).

ee_sim changes (for the Wave 4 merge):
- `world/unit.rs`: `ModelVolumes` and `UnitPhysicalModel::built_volumes`;
- `units/host_fwd.rs`: `cu`'s `set_unit_pm_model` closure clears `built_volumes`, and the new `unit_has_model`;
- `combat/cg_context.rs`: `EE_COMBAT_Q_MODEL` calls `unit_has_model`.

Census (origin/rust `e911f0453` -> `r45e-farm-volcano`; ratchet vs origin/rust: PASS):
- `ee_render`: `unsafe_blocks` -5, `unsafe_fn` -4, `unsafe_total` -9, `crust_c_types` -15, `crust_ptr_casts` -7,
  `crust_raw_ptr_fns` -4, `crust_c_named_fns` -3, `crust_untyped_fns` -2;
- `ee_game`: `crust_c_types` -3, `crust_raw_ptr_fns` -3, `crust_untyped_fns` -2, `crust_ptr_casts` -1;
- `ee_sim`: unchanged.

Verification (Windows, merged with `origin/rust` `e911f0453`):
- both builds link;
- `rust_build.py gate` PASS;
- oracle seed 2 PASS (106 digests, 4 without a golden);
- `effects` seed 2 PASS (3 digests: EFST equal);
- `gates.sh` GATES PASS: ai-game PT 10058, units [5, 28, 28], `alive_computers [2, 3]`, `classic_lua` x2;
  lan-game PT 2893/2895;
- `core` vs `20261208-022505-A`: all `<= 0.0072%` except `stone-volcano` 1.4385% (the jitter mode),
  `industrial-home-near` 0.0237% and `middle-home-near` 0.0305%; `stone-volcano-later` 0.0005%, crater 0% PASS;
- `extended` vs `20261208-024233-A`: all `<= 0.0100%`;
- `procmodels` A/B against an `origin/rust` build: `pm-quake`, `pm-hurricane` and `pm-overview-far` 0%,
  `pm-overview` 0.0001% (one pixel, as before), and the new `farms` session's `pm-farm-near` and `pm-farm-mid` 0%;
- `two-games` PASS.

The editor exercise FAILS on this branch and on `origin/rust` alike: a Wave 4 nested world access,
`units/player.rs:873` (`with_player_mut` inside itself). It is not fixed here: it is ee_sim's.

The `farms` session places its farms in the scenario editor, so only their ground is drawn (unbuilt, not stepped):
the crops' sway is covered by the unit tests, not by a shot.

### R4.5b Step 5 (part 1): the texture handle and its setters off GE (2026-12-09, branch `r45f`)

What moved:

- **A typed texture handle.** `EeGfxTexture` (the `Raster` trait's texture, a `GETexture*` until now) is a newtype
  over `Option<MaterialTexture>`: one of the renderer's animated textures (`AnimatedTextureId`), at a fixed frame or
  at the frame it shows when drawn. No address. `EeGfxGeTexture` (`*mut c_void`) names what is still a GE texture:
  a graphic object's media (`mTextures`, `mShadowTexture`, the effects' parts and objects, the effect queues'
  texture keys, the command arrow's `mTexture`). The draws turn one into the handle at the draw with
  `Raster::ge_texture` (the table's `ge_texture`, `ro_models::ge_texture`: the old `material_texture` resolver, now
  the one `unsafe fn` with the GE contract). `load_texture` returns the handle (the table's GE load, then
  `ge_texture`). The effects' hosts' `texture`/`texture_at`/`object_texture`/`part_texture` answer
  `EeGfxGeTexture`; the units' and shadows' records carry it; `ro_units`/`ro_terrain` keep handles (a `Mutex` of
  handles in place of the `AtomicPtr` statics).
- **The setters set the renderer's texture.** `texture_frame` is `AnimatedTextures::set_frame` (a fixed frame
  follows none, as a GE frame texture did), `texture_wrap` is `AnimatedTextures::set_address_mode(Wrap)`;
  `frame_textures` takes the frame count from the animated texture (`frame_count`; a fixed frame has none, as GE's
  frame textures had no frame array) and frame k as `{id, Some(k)}` (frame 0: the texture itself). No GE texture is
  written by a draw. The renderer's texture is the authority for frame and stage: `AnimatedTextures::refill` (a GE
  reload) keeps them.
- **References retired.** `Raster::texture_reference`/`texture_dereference`, `EeGfxTextureLoad::reference`, the
  effect batches' two references per batch (`effect_batch::end`, `ee_gfx_effect_batches_end`), the units' and the
  sky's texture releases, the ground circles' `tex_reference` and the line list's `release_counted`: the renderer
  keeps its textures for the session, so the GE references only kept GE objects the draws no longer read.
- **The area-effect texture** (`gAreaEffectTexture`, the ground circles' 3D lines) is a handle; the terrain pass
  resolves the lines' texture through `AnimatedTextures::resolve` instead of `te_texture_named` (same name and load:
  the same `TextureId`). RFIL's line digest orders the handle's id as it ordered the pointer.
- **Terrain:** `texture_set_slot` moved from `ge::texture` to `renderer::terrain_state` (its test with it;
  `texture_set_coordinate`, unused, deleted); `terrain_visible.rs`/`terrain_state.rs` take `GeViewport` from
  `geval` directly: the terrain modules import nothing from `ge::`.

Behaviour notes (no pixel change expected; see the checks):
- A texture's frame and stage now live only in the renderer. GE's frame is no longer written by the draws; it was
  read only when a renderer texture was first made (frame 0 then) or refilled (now kept).
- A texture released and loaded again (a second game) keeps the renderer's id, frame and stage instead of a fresh GE
  object's frame 0; every multi-frame texture's draw sets its frame before drawing.

Still on GE for 3D textures:
- the graphic objects' media hold GE textures (`EeGfxGeTexture`, resolved at the draw; the records are
  `preload_media`'s, a sim lane's file);
- the loader materials: `record_for` still reads the GE materials' textures, colours and opacities once per model
  (`set_loaded_materials`); `frame_textures` reads the GE materials' texture indices. Reading them from the glTF
  loader needs GE's texture manager decisions (pack substitution, `load_plan`'s drop, `NoAlpha`) made in Rust;
- every texture is still loaded by GE's texture manager (`load_texture`, `db_media`), then resolved by name;
- terrain: the texture sets hold GE texture addresses (`TerrainTextureSet`, `TextureRefs`, `db_media`'s attach) and
  `te_texture_named` reads GE texture facts for the materials;
- the split of `smallobj`/`texobj` (2D UI objects vs `EeGeMat`/3D `EeGeTextureManager`) and their deletion: not
  started.

Where a GE texture becomes the handle (each an `unsafe` block with its contract, replacing the safe readers that
hid it: `raster_direct::texture_of`/`texture`, the GE setters' blocks): the raster table's `load_texture` (the texture
just loaded), the units' and objects' records (`units_lists`: the graphic object's `mTextures`/`mTexture`), the effect
hosts' `texture`/`texture_at`/`object_texture`/`part_texture` (the effects world's `ge_texture`), the batches' queue
key (`ee_gfx_effect_queues_draw`), the shadows' records and the volcano's texture (`ee_game`). The draws themselves
(`Raster`, the effects, `ro_units`, `shadows`) see only `EeGfxTexture`.

Census (origin/rust `b895f23f2` -> `r45f`; ratchet FAIL on these honest rises only):
- `ee_render`: `unsafe_blocks` 496 -> 498 (9 explicit boundaries above, 7 hidden ones gone), `unsafe_fn` unchanged,
  `unsafe_total` 1095 -> 1098;
- `ee_game`: `unsafe_blocks` 2003 -> 2006 (the shadows' two records, the volcano), `unsafe_fn` unchanged (the
  resolver folded into one `ge_texture`).

Verification (Windows, merged with `origin/rust` `b895f23f2`):
- both builds link;
- `cargo clippy --workspace --all-targets -D warnings` clean; `rust_build.py gate` PASS;
- oracle seed 2 PASS (106 digests, 4 without a golden); `effects` seed 2 PASS (3 digests);
- `gates.sh` GATES PASS: ai-game PT 9720, units [5, 28, 27], `alive_computers [2, 3]`, `classic_lua` x2; lan-game
  PT 6170/6159;
- `core` vs `20261208-022505-A`: all `<= 0.0072%` but `stone-volcano` 1.4385% (the jitter mode) and
  `industrial-home-near` 0.0237% (unsteady); `middle-home-near` 0.0068%; `stone-volcano-later` 0.0005%, crater 0%
  PASS;
- `extended` vs `20261208-024233-A`: all `<= 0.0100%` but `world2d-placement` 0.4640%, which `origin/rust` shows
  too (the iced HUD's placement text): `ui-world2d` A/B against an `origin/rust` build is 0% on every shot;
- `procmodels` A/B against an `origin/rust` build: `pm-quake`, `pm-hurricane`, `pm-overview-far`, `pm-farm-near`,
  `pm-farm-mid` 0%, `pm-overview` 0.0001% (one pixel, as before);
- `two-games` PASS (static share 0.5, 0 dynamic rebuilds);
- the editor exercise panics on the known `ee_sim` nested World access (`units/player.rs:875` outer,
  `gamecpp/records.rs:427` inner), simfix1's; `origin/rust` panics at the same place.

### R4.5b Step 5 (part 2): textures loaded by the renderer; terrain textures by id (2026-12-10, branch `r45g`)

What moved:

- **The texture manager's decisions in Rust** (`renderer/texture_files.rs`): the cache name (`texture_stem`), the
  texture pack (`TexturePack`, `with_pack`, moved from `ge/managers.rs`; GE's manager calls them), and
  `texture_files(name, request, pack, frames_in)`: the pack's file first when the request takes the pack and the pack
  is on (never for the data pictures), else the original; the frame count from the file found; frame 0 with the
  caller's drop (a pack file's extra drop given back, as `SetTexturePackSizes` did) and the load's MIP chain (a pack
  file always gets one); with one texture per frame, frame k is `<name>@k` loaded bare (no drop, no MIP chain: the
  frame textures `Load` made); `no_alpha` only for a 32-bit surface without alpha. Each is pinned against GE:
  `no_alpha` against `surface_format`, the pack choice against `load_plan`/`pack_sizes`, and the frame loads against
  a GE texture's own facts after `ee_ge_tex_load` (`texobj_tex_tests.rs`). The renderer decodes from the cache name's
  files whether or not the pack had the texture, as it did when it read GE's facts (no pixel change; see below).
- **Loaded textures by name with use counts** (`AnimatedTextures::{use_loaded, insert_loaded, release_loaded,
  loaded_as}`): a name's first load decides its files until its last use is released (GE's cache dropped a texture
  at its last dereference); the name and load a texture was loaded as stay known for the session.
- **The raster table's `load_texture`** (sky stars and clouds, area-effect, line and command textures, weather) is
  `ro_models::load_texture` -> `load_animated`: no GE texture, no unsafe boundary (`EeGfxRaster::load_texture` is a
  safe `fn(&str, &EeGfxTextureLoad) -> EeGfxTexture`); `ee_gamecpp_ro_load_texture` is gone.
- **Terrain textures by id.** The terrains' textures (`EeGameTerrainMembers::mTextures`, now a
  `Vec<Option<AnimatedTextureId>>`) and the space-cliff textures (`CLIFF_TEXTURES`) are loaded by the renderer;
  `TerrainTextureSet::set` and `set_space_cliff_textures` are safe and take ids; the visible plan keys a texture by
  its raw id (`terrain_state::texture_key`, 0 none) where it keyed the GE address; `material_map_in_order` and
  `water_textures` answer ids; `te_texture_named` reads `loaded_as` instead of GE's facts (`db_media::texture_facts`
  deleted). `TextureRefs`, `GE_TEXTURE_REFS`, the frame materials' references and the terrain's texture releases are
  gone; the terrain's unload releases its loads.
- Deleted: `GfxCmd::LoadTexture`, `gfxops_direct::load_texture`, `render_object::TextureDescription`,
  `db_media::new_array`.

Behaviour notes:
- The live game's terrain draw order (`TextureOrder::Address`, the material map's order) now follows the renderer's
  allocation order instead of GE's heap addresses (already run-dependent). The reference scenes use the ranked
  order (`EE_SIM_CAPTURE`), which depends only on which tiles share a texture: unchanged.
- With the 4x pack on and a pack file present, GE's facts (and so the renderer's load) gave the original's file a
  MIP chain; `texture_files` keeps that. The 3D renderer still decodes the original `Data/Textures` files, not the
  pack's (it did before too): drawing the pack's files in 3D would be a visible change for the owner to approve.
- The editor's terrain-list previews stay GE textures (the old UI's list draws them; until iced Phase 3).

Still on GE for 3D textures:
- the graphic objects' media (`gobj_media.rs` loads; the records in `preload_media.rs`, simids' file): units' skins,
  shadows, effects' parts and objects, the effect queues' texture keys, the command arrow's `mTexture`; they reach the
  renderer through `ro_models::ge_texture` (the GE facts, `db_media::texture_animation`);
- the loader materials (`record_for` / `set_loaded_materials`, `frame_textures`): GE model loads
  (`EeGeModel::load_textures` through the GE texture manager); moving them needs the model loader's description per
  load and the glTF material data in `ModelStore`;
- `smallobj`/`texobj` split and deletion: not started (`EeGeMat` is still read by the loader materials and
  `tags::set_material_color`).

Census (origin/rust `3aa929721` -> `r45g`; ratchet PASS):
- `ee_render`: `unsafe_blocks` 498 -> 495, `unsafe_fn` 593 -> 591, `unsafe_total` 1098 -> 1092, `test_unsafe` 359 -> 357;
- `ee_game`: `unsafe_blocks` 2001 -> 1997, `unsafe_total` 2416 -> 2412, `repr_c` 203 -> 202, `c_types` 4023 -> 4011,
  `raw_ptr_fns` 1419 -> 1414, `ptr_casts` 2798 -> 2794; `[world]` unchanged.

Verification (Windows; branch checks on `origin/rust` `3aa929721`, then on the tip merged with `origin/rust` `080fbd7aa`: both
builds, clippy, the ratchet, the gates (PT 9936, lan 2930/2925), `core` and the oracle/effects captures again, same results):
- both builds link (`tools/build_game.py`, release and `--test-profile`);
- `cargo clippy --workspace --all-targets -D warnings` clean; `rust_build.py gate` PASS (a first run under load failed
  `gx::gpu::device_dropped_bind_groups_stay_bounded_when_the_gpu_lags`, a GX timing test this lane does not touch;
  it passed on the idle machine);
- oracle seed 2 PASS (106 digests, 4 without a golden); `effects` seed 2 PASS (3 digests);
- `gates.sh` GATES PASS: ai-game PT 9936, units [5, 28, 28], `alive_computers [2, 3]`, `classic_lua` x2; lan-game
  PT 2887/2887;
- `core` vs `20261208-022505-A`: all `<= 0.0072%` but `stone-volcano` 1.4385% (the jitter mode); `industrial-home-near`
  0.0017%, `middle-home-near` 0.0068%, crater PASS;
- `extended` vs `20261208-024233-A`: all `<= 0.0100%` (`world2d-placement` 0.0071% this run: the iced placement
  text is timing-dependent; the base build's run showed it); `ui-world2d` A/B against an `origin/rust` build 0% on
  every shot;
- `procmodels` A/B against an `origin/rust` build: 0% but `pm-overview` 0.0001% (one pixel, as before);
- the 4x pack present (a test pack of the 109 textures this lane moved, upscaled 4x, `texture_resolution: 4`): `core`
  A/B against an `origin/rust` build 0% on every shot but `industrial-home-near` 0.0222% (unsteady in both);
- `two-games` PASS (static share 0.5, 0 dynamic rebuilds); the editor exercise PASS.

### R4.5b Step 5 (part 3): graphic objects' media and loader materials off GE; GEMaterial split (2026-12-10, branch `r45h`)

What moved:

- **Graphic objects' textures are renderer ids.** `EEGraphicObject`'s `mTextures[14]`, `mTexture` and `mShadowTexture`
  (`preload_media::EeGameGraphicObject`) are `Option<AnimatedTextureId>`. `gobj_media::ee_gfx_gobj_load` loads them
  through the host's `load_texture` (`ro_models::load_animated`: `texture_files`' decisions, the stage the load asks for:
  modulated, the record's MIP bias, wrapped) and `ee_gfx_gobj_unload` gives each use back (`release_loaded`; a part
  without a texture name of its own shares `mTexture` and takes no use). Every reader takes the id: the units' and
  objects' records (`units_lists`, through `Gobj::texture` / `shared_texture` / `shadow_texture`), the ground shadows
  (`ro_views`), the effects' object and part textures (`texture_at`, `part_texture`), the effect model texture
  (`effect_host`), the effect queues' keys (`Option<AnimatedTextureId>`) and the RFIL maps' keys (the raw id,
  `terrain_state::texture_key`). `EeGfxGeTexture`, the raster table's and the effects world's `ge_texture`,
  `ro_models::ge_texture` and `db_media::texture_animation` are gone.
- **The facing arrow's texture** ("Unit Facing Arrow", `EEUICCommandUnits`) is loaded by the renderer
  (`obj_direct::cu_load_texture`, no texture pack as its description asked) and held as a raw id in the control's zeroed
  record. `EeGfxTextureLoad` gained `use_pack` (the description's `mUseTexturePack`); every other load keeps `true`.
- **The old UI's epoch backgrounds** (the main game form's bitmaps 0x64..0x7c, `mf_bg_texture`) took the graphic
  object's GE texture: they now load a GE texture of the same file with `LoadMedia`'s description and stage
  (`preload_media::ui_texture`, unreferenced: the bitmap references it). Old UI only, until iced Phase 3.
- **Loader materials.** GE's materials never get a texture in the game (`LoadTexturesForScreen` and
  `GEModel::SetTexture` have no caller) and keep the constructor's white colour and opacity 1: exactly
  `LoadedMaterial`'s defaults, which the glTF loader (`parse_materials`) and `build_loaded_node` give. So
  `set_loaded_materials` (record_for's walk of the GE materials at a model's first draw) wrote back what was already
  there: it is deleted with `ModelStore::{loaded_materials, needs_loaded_materials, set_loaded_materials}`,
  `BaseMaterial` and `Renderer::set_loaded_materials`; `build_loaded_node` no longer reads GE's colour and opacity.
- **GE textures no longer reach the renderer**: `EeGeTexture`'s `render_texture` link (`push_render_texture`, the
  invalidations), `EeGeTStage::render_stage`, `AnimatedTextures::refill`, the texture manager's `name_of`/`entries` are
  gone, with the GE-link test.
- **The split.** `GEMaterial` (3D) moved from `ge/smallobj.rs` to `ge/material.rs`; `smallobj.rs` keeps the old UI's
  `GEFont`, `GEText`, `GEWindow`. The GE texture manager (`texobj*.rs`) now serves only 2D (the old UI's bitmaps,
  buttons, the editor's terrain-list previews, the epoch backgrounds).

Behaviour notes:
- Unit/object draw order within a pass follows the RFIL maps' keys, now the renderer's texture ids (allocation order)
  where they were GE heap addresses (already run-dependent); the RFIL digest is order-independent (unchanged).
- A graphic object's texture now shares one renderer texture with any other renderer load of the same name (the raster
  table's, the terrain's), as GE's cache shared them before r45g; the last load's stage applies, as GE's setters did.
- The epoch backgrounds' GE texture: when the GE cache already holds the file (the UI's own `UIManager::LoadTexture`,
  clamped, biased -0.75), `ui_texture` keeps its stage, as the shared GE texture had it (a first version set
  `LoadMedia`'s wrap again and showed one wrapped column at x=690 of the bottom bar: fixed, 0% against `origin/rust`).

**The 4x pack in 3D (owner approval, 2026-12-10).** The owner approved the 3D drawing the texture pack's files (the
one visible change of this round, its own commit after the no-visible-change work). `texture_files` gives, beside
GE's facts (`frames`: the original's name and size, which `loaded_as` keeps), the files the renderer decodes
(`decode`: `<packed>`, `<packed>@k` with every level GE's load dropped from the pack file, `pack_decode_loads`) when
the pack is on, the request takes it and the pack has the texture; else the original's. Every 3D texture the renderer
loads goes through `load_animated`: terrain, the raster table, graphic objects' media (the loader materials have no
texture); the arrow (`use_pack` false, as its description) and data pictures never take the pack.

Still on GE:
- `EeGeMat` readers outside GE: `raster_direct::frame_textures` (the materials' texture index) and
  `tags::CppModels::material_names`; plus GE's own (`store_loaded`, `build_loaded_node`, picking's polygon ranges).
  They go with step 4: the same facts are in `LoadedNode::materials`, but a GE model's `LoadedModel` is registered
  lazily at its first draw when it was loaded before DirectDraw (`render_model_id` None until `record_for`'s
  `RegisterStatic`), so step 4 first needs every loaded model's `LoadedModel` (or a GE-free metadata record) made at
  load, headless included.
- Step 4 (model metadata off `GEModel`): not started this round (done in r45i, below).
- 2D: the GE texture manager, `EeGeWin`/`EeGeText`/`EeGeFont`, `GEBitmap` (iced Phase 3).

Census (origin/rust `34236dfc1` -> `r45h` before the merge; the ratchet is run again on the merged tip below):
- `ee_render`: `unsafe_blocks` 495 -> 483, `unsafe_fn` 591 -> 589, `unsafe_total` 1092 -> 1076, `test_unsafe` 357 -> 355,
  `c_types` 1250 -> 1249;
- `ee_game`: `unsafe_blocks` 1992 -> 1991, `unsafe_fn` 401 -> 399, `unsafe_total` 2407 -> 2404, `c_types` 3997 -> 3992,
  `ptr_casts` 2773 -> 2771, `untyped_fns` 1017 -> 1016; nothing rose.

Verification (Windows; the no-visible-change work on `origin/rust` `34236dfc1`, A/B against an `origin/rust` build of
the same test profile and data):
- `core` vs `20261208-022505-A`: the same figures as r45g (all `<= 0.0072%` but `stone-volcano` 1.4385%, the jitter
  mode; `industrial-home-near` 0.0237% unsteady; `middle-home-near` 0.0068%; crater PASS); `core` stone A/B 0% on
  every shot (the 4x commits included, without the pack);
- `extended` vs `20261208-024233-A`: all `<= 0.0100%` but `world2d-placement` 0.4640% (the iced placement text, the base
  shows it too); `extended` A/B (incl. `ui-world2d`) 0% on every shot;
- `procmodels` A/B 0% on every shot; `two-games` PASS (static share 0.5, 0 dynamic rebuilds);
- oracle seed 2 PASS (106 digests, 4 without a golden); `effects` seed 2 PASS (3 digests);
- the 4x pack (`open-textures-4x-cb74e27`, `graphics.texture_resolution: 4`): before the pack commits the pack changed
  only the old UI's 2D frame (HUD, minimap: GE textures); after, `core` shows the pack's files on the terrain, units,
  buildings and trees (`stone-home-mid` 21%, `middle-home-near` 28% of pixels, ...), the HUD and minimap frame
  unchanged, the sky shots 0% (the pack has no sky texture), the crater check PASS.

### R4.5b Step 4: model metadata off GEModel; step 6 (part): GEModel slimmed, GEMaterial deleted (2026-12-10, branch `r45i`)

What moved:

- **The loaded record** (`openformats/model_info.rs`, `ModelInfo`): what `GEModel` kept beside its meshes, as plain
  immutable data: the name, the centre, the counts, each frame's internal transform, bounding radius, box and tag
  points (a shared frame reading its source frame's array, as the GE arrays aliased), the tag point names, the
  materials' names, texture file names, texture indices and ranges, the sub-models (by slot) and the parent (a
  `Weak` link). `ModelInfo::from_cem` makes it from the decoded model in `store_loaded` for every root, **headless
  `ee-sim` included** (no renderer, no device); each GE node holds its node (`Arc`). The values are those
  `AllocateInternalData` + `StoreLoaded` left in the GE arrays, bit for bit: pinned by
  `the_loaded_record_equals_the_ge_arrays` on the commit that added it (tag points, a shared frame, two levels of
  detail, short boxes, a refused and a missing sub-model), then by `model_info_tests` and `find_tests`' retail
  differential after the arrays went.
- **Every metadata reader reads the record** (no `ee_ge_mod_get` / `ee_ge_mod_ptr` caller is left; both are deleted):
  the units' and effects' hosts (`unit_gfx`: boxes, internal transforms, frame counts, tag points; `gfxops_direct`:
  a graphic object's frame count and the weapon tag chain; `unit_class_host`: the launch tag chain, whose parent walk
  is now `ModelInfo::chain_at`), the camera's unit point, the orbitals' speeds and the wheels (`preload_media`), the
  tag point scan (`tags::CppModels`: names, points, transforms, frame counts, boxes, **material names**), the part
  scan (`gobj_media`), the RFIL model names, the units' centres (`units_lists`), the effects' reads
  (`effect_reads`), the rasterizer's pixel sizes (`rastobj`), the placed models' visibility (`ee_ge_pm_visible`),
  and the raster table's `frame_textures` (**the materials' texture indices**), `own_texture`, `bounding_radius`,
  `stretch` and `sub_model_offset`. The two `EeGeMat` readers outside GE are gone; `LoadedNode`s built from GE
  meshes (`build_loaded_node`, `mesh_key`) take the centre, names, materials and volumes from the record too.
- **What stays a GE handle:** the C++-shaped records still hold `GEModel*` (the graphic objects' `mModels`, the tag
  points' `mModel`, the turrets, orbitals and wheels, the units' `GEPhysicalModel`), so a reader turns the handle into
  the record once (`modobj::info_of`, `gamecpp::model_info`); the parent and sub-model *handles* the simulation's
  tag-point walk (`EE_UNITS_LF_PARENT`) and the tag scan's lists hold stay the GE model's links
  (`parent_handle`, `sub_model_handles`).

Step 6 (part), deleted:

- `GEModel`'s metadata arrays and state: the internal transforms, boxes, radii, frame and current tag points, the
  name and texture file name strings, the centre, the materials, the graphics/pre/post transforms, scale, opacity,
  fraction, current/next frame, clip flags. The model keeps its meshes (vertex arrays, a shared frame's its source's;
  the polygon arrays: the effects' UV scrolls and the tracer beam still write them, and the Effects target rebuilds
  its dynamic entry from them), the sub-models, the parent, the record, the collision and renderer handles and the
  draw state. `modobj.rs` 2070 -> 1092 lines, `modobj_tests.rs` 1625 -> 686.
- The members no game code called: `create_with_counts`, `ComputeBoundingVolumes` / `ComputeBoundingBoxes`,
  `ComputeModelNormals`, `RemoveScale`, `SortTagPoints`, `LoadTexturesForScreen`, `SetTexture`, `PrepareTransforms`,
  the frame and opacity setters, the header's get/getf/ptr/set accessors, `GEPhysicalModel::operator=`, the host's
  string, material, texture and screen operations; the C++ class's golden replay (`golden_gmod.txt`,
  `modobj_cemgen.rs`) and the GE-vs-built procedural parity test went with them (`built_models` keeps its own tests).
- `GEMaterial` whole (`ge/material.rs`, `ee_ge_game_mat_new`, `cppobj::made::material_make`, `EeRefKind::GeMaterial`
  / `GeMaterialRust`, `texture::material_size_of`, its test).
- `vertarr_capture.rs`, the store gate's shadow of every array keyed by the array's address (no switch was left: the
  C++ store gate does not build since the cargo-only build).
- The rasterizer's unused `ModelGraphicsRadius` op; ee_game's `HostCmd::{ModGet, ModPtr, OrbitalSpeed}`.

Behaviour notes (no pixel or sim change expected; see the checks):
- The manager's `SizeOf` estimate (summed into its footprint, which nothing shows) counts what the model still holds
  and the record's names; `Verify` (the manager's, uncalled in the game) reads the record's material ranges.
- A reader asked for a frame or tag point past the model's (which read past the GE arrays) gets the arrays' default.

Still on GE:
- The records' `GEModel*` handles and the model manager (`manobj.rs`: the cache by name, the references); the mesh
  arrays (`vertarr`): the loaded models' vertex and polygon arrays (UV scrolls, the tracer beam's stretch, the
  Effects target's dynamic rebuild), the 2D objects' (`bmpobj`), the effect batches' colour array. Deleting
  `modobj`/`manobj`/`vertarr` needs: the scroll and stretch as draw-state overrides (no mesh writes), then typed
  handles in place of the GE addresses in the graphic objects, tag points, parts and placed models (the simulation's
  tag walk included), then the loaded models' cache in Rust.
- A loaded model's `LoadedModel` is still registered at its first draw when it was loaded before DirectDraw
  (`RegisterStatic`): nothing reads it for metadata any more (the record does), so registering it at load in headless
  `ee-sim` would only spend memory on meshes nothing draws.
- 2D: the GE texture manager, `EeGeWin`/`EeGeText`/`EeGeFont`, `GEBitmap` (iced Phase 3).

Census (origin/rust `b683bbcfd` -> `r45i`; ratchet PASS, nothing rose):
- `ee_render`: `unsafe_blocks` 483 -> 465, `unsafe_fn` 588 -> 552, `extern_c_fn` 12 -> 11, `repr_c` 36 -> 35,
  `unsafe_total` 1075 -> 1021, `test_unsafe` 358 -> 322; crust `untyped_fns` 206 -> 202, `int_dispatch` 103 -> 101,
  `raw_ptr_fns` 735 -> 710, `c_named_fns` 416 -> 390, `ptr_casts` 330 -> 319, `c_types` 1249 -> 1218;
- `ee_game`: unsafe forms unchanged (1989 / 399 / 2402); `ptr_casts` 2764 -> 2758, `c_types` 3987 -> 3985;
  `[world]` unchanged.

Verification (Windows, on `origin/rust` `b683bbcfd`; A = an `origin/rust` test-profile build, same data):
- both builds link (`tools/build_game.py`, release and `--test-profile`); `cargo clippy --workspace --all-targets
  -D warnings` clean; rustfmt clean; `rust_build.py gate` PASS;
- `RETAIL_GLTF_DIFF: PASS (3 models)` (the GE-side reference now reads the record);
- oracle seed 2 PASS (106 digests, 4 without a golden); `effects` seed 2 PASS (3 digests);
- `gates.sh` GATES PASS: ai-game PT 9858, units [5, 28, 28], `alive_computers [2, 3]`, `classic_lua` x2; lan-game PT
  3118/3107;
- `core` vs `20261208-022505-A`: r45h's figures exactly (all `<= 0.0072%` but `stone-volcano` 1.4385%, the jitter
  mode; `industrial-home-near` 0.0237% unsteady; crater 0% PASS); `core` A/B 0% on every shot but
  `industrial-home-near`/`-far` 0.0002%/0.0001% (unsteady in both runs);
- `extended` vs `20261208-024233-A`: all `<= 0.0100%` (`world2d-placement` 0.0071% this run); its first session
  failed once under load (`halt at PT 1000: the simulation is at PT 1020`, clippy and the captures running) and
  passed played again;
- `procmodels` A/B 0% on every shot; `two-games` PASS (static share 0.5 in both games);
- an EE-SIM headless game (seed 2, 1,200 game seconds, release `EE-SIM.exe`): exit 0, both computers growing (49
  units each at the end).

### R4.5b Step 6: the model cache in Rust by typed handle; GEModel and GEModelManager deleted (2026-12-10, branch `r45j`)

In r45i's order:

1. **The scrolls and the stretch in the draw state.** `model_scroll_u/v` + restores, `model_shift_v` (the nuclear
   cloud's, kept) and the tracer beam's `model_stretch` / `unstretch` no longer write the loaded model's vertex array:
   they set a frame-0 *vertex edit* in the root's `ModelDrawState` (`vertex_edits`: `push_vertex_edit` /
   `pop_vertex_edit` / `set_vertex_uvs`, per node path, the root's `[]` included). The mesh key and the mesh build
   apply the edit to frame 0 and to the frames sharing frame 0's array, hashing exactly as the written array did
   (test: an array written and an edited copy give the same key and mesh). The built models keep their kept scroll per
   model; the raster table's `KEPT_U`/`KEPT_V`/`KEPT_BEAM` statics are gone.
2. **Typed handles.** `ee_sim::geom::model_handle::ModelHandle` (an index and a `NonZeroU32` generation;
   `Option<ModelHandle>` is 8 bytes) replaces every `GEModel*`: the graphic objects' `mModels`/`mModel`/`mShadowModel`,
   `EETurretPart`/`EEOrbital`/`EEWheel::mModel` and the units' orbital and wheel copies, the tag points
   (`EeGfxTagPoint { model, index }`), the units' `physical_model.model`, the picker's entries, the render units' part
   models; `EeGfxModel::{None, Loaded(ModelHandle), Built(BuiltModelId)}` replaces `Ge(*mut c_void)`. The sim's host
   ops that pass a model as an integer carry `ModelHandle::to_raw` (0: none). The tag lists key by the root's handle
   and walk the record (`TagModels::chain`, `root`); **the simulation's tag walk** (`EE_UNITS_LF_POINT_MODEL` +
   `EE_UNITS_LF_PARENT`) is one host call (`LfHost::tag_chain` -> `ee_units_tag_chain` -> `ModelInfo::chain_at`).
   The placed models' visibility and pixel size are `model_cache::PlacedModel::visible` and
   `rastobj::placed_pixel_size` over the record (the rasterizer's model ops went).
3. **The cache in Rust** (`ee_render/src/model_cache.rs`): a generational table of nodes (record `Arc<ModelInfo>`,
   meshes `Arc<NodeMesh>` stored once at the load, parent and sub-model handles, the reference count, the collision
   id, a root's renderer entries and draw state, the cached mesh key) and the roots by name. `load` (the data path
   passed by the graphic object's load), `reference`, `dereference` (the original's counting: the cache's reference on
   a root, a parent's on a sub-model; the last outside reference uncaches the root), `remove`, `remove_all`,
   `dump_text`, the walks and `draw_view` (a draw's state, entries, node keys and its `LoadedModel`). The table lock is
   a leaf; loads are serialized by their own lock; collision removals and renderer unregistrations are done after the
   table lock is released. The cache is the one `static` replacing `gModelManager` (the global pointer and its heap
   object are gone; the tests' threads each have their own cache). `LoadedModel` is still registered lazily at a
   model's first static draw when no device was up at its load (headless `ee-sim` never holds one).
4. **Deleted:** `ge/modobj.rs` + tests, `ge/manobj.rs` + tests and `golden_modman.txt` (the model manager's C++
   replay; the cache's tests cover the counting, the dump and the walks; the texture manager keeps the shared ops in
   `texobj.rs` and the trace helpers in its tests), `ge/model_ffi.rs`, `cppobj::made::{model_make_empty,
   polygon_array_make/free}`, `EeRefKind::{GeModel, GeModelRust}`, the rasterizer's model and placed-model ops, the
   effects' `model_release` hook, `HostCmd::{ModParent, ModInfo}`, `gModelManager`, vertarr's polygon arrays and the
   arrays' write revisions.

Pinning: the cache's meshes and mesh keys were compared node for node with `EeGeModel`'s arrays (fixtures with shared
frames, two levels of detail, sub-models, and the retail differential's three models) on the commit that added the
cache (`2b2e417cf`); the comparison went with `modobj.rs`. The collision differential (`find_tests`) now reads the
cache's meshes.

Behaviour notes (no pixel or sim change expected; see the checks):
- Loads read `gDataPath` at the load (the manager kept its own reference to the path `ManagersSetPath` gave it, always
  `gDataPath`).
- The manager's footprint (`SizeOf` sums, shown nowhere) and `VerifyModels` (uncalled) went.
- A model's identity in the RFIL digests is its handle (was its address); the tag lists' release walks roots in handle
  order (was address order).
- A sub-model beyond the slots its counts made is no longer stored (the original stored it and held it nowhere).

Still on GE (2D, iced Phase 3): the texture manager (`texobj`, `texobj_tex`), `EeGeWin`/`EeGeText`/`EeGeFont`,
`GEBitmap` (`bmpobj`) and the 2D bitmaps' and effect batches' vertex arrays (`vertarr`'s vertex arrays), the editor's
terrain previews and the epoch backgrounds.

Census (origin/rust `ad4e68f74` -> `r45j`; ratchet PASS, nothing rose):

| Crate | `unsafe_blocks` | `unsafe_fn` | `repr_c` | `unsafe_total` | `test_unsafe` | `untyped_fns` | `raw_ptr_fns` | `c_named_fns` | `ptr_casts` | `c_types` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ee_render` | 465 -> 432 | 552 -> 500 | 35 -> 34 | 1021 -> 936 | 322 -> 295 | 202 -> 189 | 710 -> 681 | 390 -> 368 | 319 -> 294 | 1218 -> 1169 |
| `ee_game` | 1989 -> 1988 | 399 | 202 -> 201 | 2402 -> 2401 | 166 -> 164 | 1016 | 1410 -> 1409 | 1199 -> 1198 | 2758 -> 2747 | 3985 -> 3961 |
| `ee_sim` | 56 -> 55 | 25 -> 24 | 3 | 93 -> 91 | 9 | 1667 | 413 | 786 | 169 -> 168 | 1283 -> 1278 |

`[world]` unchanged (ee_render 12). Lines: `crates/` +2,758 / -11,794 (`golden_modman.txt` included).

Verification (Windows; A = an `origin/rust` `ad4e68f74` test-profile build, same data: the main checkout's open tree):
- both builds link (`tools/build_game.py`, release and `--test-profile`); `cargo clippy --workspace --all-targets
  -D warnings` clean; `rust_build.py gate` PASS; `RETAIL_GLTF_DIFF: PASS (3 models)` (now over the cache's meshes);
- oracle seed 2 PASS (106 digests, 4 without a golden); `effects` seed 2 PASS (3 digests);
- `gates.sh` GATES PASS: tour; ai-game PT 9936, units [5, 28, 28], `alive_computers [2, 3]`, `classic_lua` x2; lan-game
  PT 2913/2914;
- `core` vs `20261208-022505-A`: r45i's figures exactly (all `<= 0.0072%` but `stone-volcano` 1.4385%, the jitter
  mode, and `industrial-home-near` 0.0237%; crater 0% PASS); `core` A/B 0% on every shot but `stone-volcano` 1.4337%
  (the base's own run-to-run mode, r4-step2);
- `extended` vs `20261208-024233-A`: all `<= 0.0100%` (`world2d-labels` 0.0100%, `world2d-placement` 0.0071%);
- `procmodels` A/B 0% on every shot; `two-games` PASS (static share 0.5 in both games);
- an EE-SIM headless game (seed 2, 1,200 game seconds, release `EE-SIM.exe`): exit 0, both computers at 49 units.

### R4 step 5 (part 1): what the 3D world and its glue no longer need (2026-12-10, branch `r4del`)

Audited `dx7/`, `gx/`, `ge/`, `geval/`, the `Raster` trait, the render glue in `ee_game/src/gamecpp` and `rts/` against
their readers under the wgpu renderer. Almost nothing was dead by name (a one-reference scan found only test helpers):
what could go was what still had a writer but no reader.

Deleted (one commit each):
- `dx7/digest2d.rs` and `EE_DRAW2D_DIGEST` (the HUD 2D lane's check; nothing runs it).
- The classic sky: the sky, star and cloud *models* `ro_terrain` still built and refilled every frame for a
  `Raster::draw_sky` that drew nothing (the sky pass builds its meshes from the frame's facts, `sky_meshes`);
  `Raster::draw_sky`, `Raster::rear_clipping` (it bracketed the sky draw alone) and `ee_gamecpp_ro_rear_clipping`;
  the terrain scene's highlight, grid, grid-run and line hooks (no-ops since `TerrainPass` draws them) and the scene
  facts only they read. The sky and area-effect textures are loaded and released as before. The sky meshes' test now
  pins them against the frame's facts (`sky_frame`, `cloud_layer`) instead of the classic models.
- The scene's lights off DX7 and GX: `renderer::lights::SceneLights` (eight slots: add to the first free, update one
  in use, clear; the light as the device stored it) replaces DX7's `gLightsInUse` + `AddLight`/`UpdateLight`/
  `RemoveLight`/`RemoveAllLights` (and their 13 golden cases in `golden_raster.txt`), the `Gx` trait's
  `device_set_light`/`device_light_enable`, the GX device's light table and switches, and `device_light{,_specular}`.
  `ge_model_state` and `ee_dx7r_light_terrain` read the renderer's slots. Also deleted: the GX device's material
  (`SetShadingColorSource`'s white material: written, never read), `GxLight`, `GxMaterial`, `GxColorValue`,
  `GxVector`. The scene light's record is a `Mutex` (was an `UnsafeCell` with an `unsafe impl Sync`).
- `RTSGraphics::Render`'s test-only save-under pointer branch (production draws the sprite, `renderer::pointer`) with
  its `GraphicsCpp` shims (`mouse_begin_frame`, `mouse_save_under`, `mouse_draw`, `mouse_restore_under`,
  `mouse_end_frame`, `u38`) and `ge_direct`'s three origin-less wrappers.
- `Raster::model_prepare` (GE's `PrepareTransforms`, a no-op since R4.5b step 1) and its 43 calls.
- `ee_dx7r_clear` (no caller since the classic 3D clears went).

Left, and who deletes it:
- **Still live for the 3D world (the next R4 steps, each a port, not a deletion):**
  - *The 3D draw state.* `ge_model_state` reads GE's per-screen render state (blend, depth, depth range, alpha test,
    fog, the lighting flag, colour source, culling, specular, colour key) and GE's ambient; the `Raster` setters, the
    lighting set-ups (`gfx/lighting.rs`) and the render objects write it through `gamecpp/rast.rs` and the DX7 `Set*`
    filters into the GX device's render states. The old UI's 2D draws use the same records, so moving the 3D state into
    a renderer-owned draw state (written by the setters, read by the recorders) is its own step; after it, DX7's state
    filtering and GE's screen records serve 2D only.
  - *The `Raster` trait* is the effects' and units' draw API (two impls: the production table and the tests'
    `LogRaster`, which pins every effect's call sequence). It goes when the effects emit typed draw lists.
  - *The render glue* (`gamecpp/render_object.rs`, `ro_views.rs`, `ro_models.rs`, `ro_lists.rs`, `ro_units.rs`,
    `ro_raster.rs`, `rast.rs`, `effect_host.rs`, `gfxops_direct.rs`, `render_to.rs`): every function has a caller;
    they are the render objects' scene bodies that fill the frame description, the recorders, the GE state access
    and the screenshot / post-game map capture over GX surfaces. They shrink as the two items above land.
  - *GX as the device owner.* The `Renderer` gets its colour and depth targets from GX (`gx::ffi::draw_into_frame`,
    `with_renderer`); the swap chain, present, adapter selection and the `EE_WGPU_*` switches are GX's. The renderer
    can own them once nothing draws through GX surfaces (after iced Phase 3).
  - `ge/physical.rs` (the volumes' visibility tests), `ge/model_geom.rs` (the built models' bounds and normals),
    `geval/` (the viewport, the value codecs, `vertarr`'s 2D and effect-batch arrays), `ge/light.rs` (the light's
    record), the DX7 water clock (`ee_dx7r_transform_to_camera`).
- **Old UI 2D, deleted by iced Phase 3 with `ee_ui`:** `dx7/` (screens, surfaces, `draw2d`, text, filters, the
  rasterizer's activation, scene and 2D/3D transforms, `scrobj_replay`, `surfstore`), `gx/` (surfaces, blits, the 2D
  pipeline and its keys, present, `EE_GX_STATS`, `EE_GX_CHECK_PRESENT`, `EE_GX_RENDER_SCALE`, `EE_GX_LOG`,
  `EE_GX_STDERR`, `EE_GX_NOVSYNC`), `ge/`'s texture manager, textures, bitmaps, fonts, windows, primitives, `list2d`,
  `game_hosts`, `cppobj`, the GE rasterizer object, `render_lobby`, the `GraphicsCpp` `cpp_shims!` (RTSGraphics' loop,
  the lobby's), `screens/cu_direct.rs`, the editor's terrain previews, the epoch backgrounds, and the pointer thread
  (`rts/mouse_pointer.rs`, `gfx/mouse_frame.rs`: it draws on the primary while the old UI waits; the sprite needs a
  frame, winit's hardware cursor is MODERNIZATION_PLAN E2).
- **Found:** `EE_GX_NULL3D` (`--no-render`) only skips GX's draws, which are now the old UI's 2D: the wgpu passes
  ignore it, so `--no-render` games draw the whole 3D world. A successor (the renderer skipping its passes between
  key scenes) is a test-speed change for the gates' AI games; not made here.

Census (origin/rust `05b3b3a04` -> `r4del`; ratchet PASS, nothing rose; `[world]` unchanged):

| Crate | `unsafe_blocks` | `unsafe_fn` | `unsafe_impl` | `repr_c` | `unsafe_total` | `raw_ptr_fns` | `c_named_fns` | `ptr_casts` | `c_types` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ee_render` | 432 -> 428 | 500 -> 493 | | 34 -> 30 | 936 -> 925 | 681 -> 670 | 368 -> 366 | 294 -> 293 | 1169 -> 1158 |
| `ee_game` | 1988 -> 1987 | 399 | 9 -> 8 | 201 | 2401 -> 2399 | 1409 -> 1405 | 1198 -> 1197 | 2747 -> 2746 | 3961 -> 3957 |

Lines: `crates/` +285 / -1,235.

Verification (Windows; A = an `origin/rust` `05b3b3a04` test-profile build, same data: the main checkout's open tree):
- both builds link (`tools/build_game.py`, release and `--test-profile`); `cargo clippy --workspace --all-targets
  -D warnings` clean; `rust_build.py gate` PASS; `RETAIL_GLTF_DIFF: PASS (3 models)`;
- oracle seed 2 PASS (106 digests, 4 without a golden); `effects` seed 2 PASS (3 digests);
- `gates.sh` GATES PASS: tour; ai-game PT 10082, units [5, 28, 28], `alive_computers [2, 3]`, `classic_lua` x2;
  lan-game PT 2962/2965;
- `core` vs `20261208-022505-A`: r45j's figures exactly (all `<= 0.0072%` but `stone-volcano` 1.4385%, the jitter mode,
  and `industrial-home-near` 0.0237% unsteady; crater 0% PASS); `core` A/B 0% on every shot but `industrial-home-near`
  0.0002% (unsteady in both runs);
- `extended` vs `20261208-024233-A`: all `<= 0.0100%` (`world2d-labels` 0.0100%, `world2d-placement` 0.0071%);
- `procmodels` A/B 0% on every shot; `two-games` PASS (static share 0.5 in both games, 0 rebuilds);
- an EE-SIM headless game (seed 2, 1,200 game seconds, release `EE-SIM.exe`): exit 0, both computers at 49 units.

### R4 step 5 (part 2): the 3D scene's draw state in the renderer; `--no-render` in the renderer (2026-12-10, branch `r4ds`)

Done (one commit each):
1. **The 3D scene's draw state is the renderer's** (`renderer::scene_state::SceneState`, a field of `Renderer`): the
   lighting flag, the ambient colour and intensity (and their product), the fog (state, kind, colour, range and
   scale), the blend pair, depth mode and compare, the alpha test (on, compare, reference), the shading colour source,
   culling, specular, colour keying, the 3D viewport's view rectangle and depth range, and the water's ripple and
   clock. Each field holds the last value set, as GE's record did.
   - Writers: the lighting set-ups (`render_object::apply_lighting`), the effects' and units' raster table (its
     setters, `raster_direct::scene`), the water scene, the picker's `GetFogFactor`, the depth range, the camera's
     viewport, the command units' arrow (`cu_direct`), the start-up states and the render objects' alpha reset.
   - Readers: `Renderer::model_state` (the models', effects' and shadows' recorders; was `ge_model_state` over GE's
     record), `Renderer::gather_terrain_lights` (was `ee_dx7r_light_terrain`), `SceneState::transform_to_camera`
     (was `ee_dx7r_transform_to_camera` with DX7's `WATER_TIME` static), the raster table's getters, the 3D goal
     text's clip.
   - Both: the UI's polygons scene (its 2D polygons, and the command units' arrow, a 3D model drawn among them) and
     the start-up states write the rasterizer and the scene state. The 3D scenes keep setting the viewport on the
     rasterizer too: the old UI reads it (the minimap, the pointer's view test).
   - The effects' screen lines (`Raster::screen_line`: the marching order lines) are still drawn by DX7's 2D lines
     inside the effects' scene: they set the scene's states on the rasterizer first (`Rast::set_scene_states`).
   - Deleted: `ge_model_state`, `ee_dx7r_light_terrain`, `ee_dx7r_transform_to_camera`, DX7's water clock static,
     GE's water ripple, DX7's unread debug colour, the forwarders the raster table used (`ee_dx7r_set`,
     `ee_dx7r_set_float`, `ee_dx7r_set_color`, `ee_dx7r_set_culling`, `ee_dx7r_set_fog_range`, `EeDx7RastSet`,
     `EeDx7RastColor`), `raster_direct::Rast`, the gamecpp `Rast` getters and setters only the 3D world used, and
     the raster table's rasterizer/screen entries (one `can_modulate_alpha` entry: a card capability, not a state).
   - **Proof:** a throw-away diagnostic build kept a third record written by every writer, as the shared one was,
     and compared it at each 3D read with the scene state and at each DX7 2D draw with GE's record, over `core`,
     `extended` and the orders exercise. No 3D read differed. The 2D bitmaps differed only in fog attributes and
     ambient, which GX's 2D pipeline never reads (its uniform takes the alpha test, colour key and stage states; its
     pipeline key the blend, cull, depth and shade mode). The marching lines differed in blend, depth and alpha test:
     hence `set_scene_states`. PORT_LEARNINGS "R4 step 5, part 2".
2. **`EE_GX_NULL3D` (`--no-render`) in the renderer.** GX still decides the key scenes at `BeginScene` and tells the
   renderer (`Renderer::set_world_drawn`); between key scenes the renderer skips its world passes
   (`Pass::draws_world`: sky, terrain, water, shadows, models, effects) and drops their recorded draws. The in-world
   2D and the pointer still draw; a key scene draws everything, as before.
3. **`ge/golden_model_geom`'s three functions deleted** (`scale_removal`, `tag_point_order`, `frame_is_sound`; their
   class `GEModel` went in r45j) with their golden cases: the golden lines keep the C++'s first three digests (the
   volumes, the normals, the graphics transform; the four printed lines' columns are the C++'s, the header digest
   recomputed over the 500 truncated lines).

Left, and who deletes it:
- **The `Raster` trait and typed draw lists (not started here).** The effects (~30 `gfx/effect_*.rs` kinds), the
  units' scene (`gfx/ro_units.rs`), the ground shadows and the terrain's scene still draw through the trait's 88
  methods; `LogRaster` pins each effect's call sequence. The next step (a lane of its own): an effect draw list type
  (model draws with their `ModelDrawState`, quad batches, sprites, screen lines, labels, the state changes as
  values) that the effects push into and the renderer's recorders consume; first a test helper turning such a list
  into today's `LogRaster` lines, so the pins carry over unchanged; then the effects kind by kind; then the trait.
- **The render glue** shrinks with that: `rast.rs` keeps the 2D rasterizer calls and the scene accessor,
  `ro_models.rs` the recorders, `ro_raster.rs` the table.
- **DX7's state filters, GE's screen records and the GX device's render states** serve the old UI's 2D only: iced
  Phase 3 deletes them with `ee_ui`; `set_scene_states` goes when the marching lines move to `Pass::World2d` (a port
  with its own captures).
- `ge/rastobj.rs` keeps the base's ambient and culling (DX7's filters read them), `geval::vertarr::float_to_long`
  (the ambient's byte rounding) and `ge/light.rs` (the light record).

Census (origin/rust `2eac7ab39` -> `r4ds`; ratchet PASS, nothing rose; `[world]` unchanged):

| Crate | `unsafe_blocks` | `unsafe_fn` | `unsafe_total` | `raw_ptr_fns` | `c_named_fns` | `int_dispatch` | `untyped_fns` | `c_types` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `ee_render` | 428 -> 415 | 493 -> 476 | 925 -> 895 | 670 -> 653 | 366 -> 350 | 101 -> 100 | 189 -> 188 | 1158 -> 1156 |
| `ee_game` | 1987 -> 1983 | 399 | 2399 -> 2395 | 1405 -> 1404 | 1197 | | | 3957 -> 3954 |

Verification (Windows; A = an `origin/rust` `2eac7ab39` test-profile build, same data: the main checkout's open tree):
- both builds link (`tools/build_game.py`, release and `--test-profile`); `rust_build.py gate` PASS (workspace tests,
  `clippy --workspace --all-targets -D warnings`, rustfmt); `RETAIL_GLTF_DIFF: PASS (3 models)`;
- oracle seed 2 PASS (106 digests, 4 without a golden); `effects` seed 2 PASS (3 digests);
- `gates.sh` GATES PASS: tour; ai-game PT 9765, units [5, 28, 27], `alive_computers [2, 3]`, `classic_lua` x2 (the
  first `--no-render` game with the world passes skipped between key scenes; the log's `GX: null 3D device, one
  scene every 1000 ms`); lan-game PT 3016/3017. The ai-game alone on A and B the same evening: A PT 9713, units
  [5, 28, 27]; B PT 9936, units [5, 28, 28] (r4del's B: 10082, [5, 28, 28]): the same outcome;
- `core` A/B: 0% on all 27 shots (crater 0% PASS). Against `20261208-022505-A`, A and B give the same figures, which
  are p3a's (`371d5a075` turned every `ui_iced` switch on: the iced HUD differs from the old one the reference shows,
  0.50-17.91%), not this branch's;
- `extended`: with the iced HUD on, `ui-world2d`'s box select does not settle on A either (p3a); with
  `--config ui_iced.hud=false` every session passes. Against `20261208-024233-A`: all `<= 0.0100%` but `editor-grid`
  17.64% (the iced scenario editor's panel, p3a, the same on A) and `ortho` 0.0266%/0.0205% (the strip below). A/B
  (HUD off): 0% on every shot but that strip in B's first `ortho` run; three reruns of `ortho` on B: 0% vs A;
- `procmodels` A/B: 0% on every shot in most runs (the strip below); `two-games` PASS (static share 0.5 in both
  games, 0 rebuilds);
- an EE-SIM headless game (seed 2, 1,200 game seconds, release `EE-SIM.exe`): exit 0, both computers at 49 units.
- On the tip with `origin/rust` `1d6757196` merged (p3-0, p3-5a, p3-6a, p3-6b): both builds link, `rust_build.py
  gate` PASS, the census ratchet PASS, `gates.sh` GATES PASS (ai-game PT 9944, units [5, 28, 28], `alive_computers
  [2, 3]`; lan-game PT 2998/2998). Flakes met on the way, each passing on its rerun: the tour's view-move frame
  byte-identical to the one before (a stale read-back: no null 3D device in its log), the lan-game joiner's time-out
  (twice), `ee_net` `udp_lan_query_collect_datagrams_real_time_window` and `ee_won_net` `golden_asyncop`'s
  "wait time below an hour+1" under load.
- **Open: an intermittent one-row strip** (row 814, x 0..241, and 8 pixels of row 24: the view's edges under the
  HUD's left panel) in some B sessions (`ortho` 1 of 4, `procmodels` 2 of 8); A showed it in none of 12 runs. A
  session has it on every shot or on none, and B's other runs are pixel-identical to A. Making the UI scene start
  from the 3D states (a trial) did not remove it (1 of 4). In the same series one B run lost a camera step (another
  session-level timing slip of the harness under load). Not explained: reported, not hidden.

### R4 step 5 (part 3): typed draw lists for the effects, the shadows and the terrain scene; render_compare pins the iced HUD off (2026-12-11, branch `r4dl`)

Done (one commit each):
1. **`render_compare` pins the in-game iced screens off** (`RENDERER_PINS`: `ui_iced.hud`, `scenario_editor`,
   `editor_subscreens`, `editor_triggers`, `campaign_editor` = false, before the session's and the run's own pins, so
   a later pin wins; `--iced` keeps the game's defaults). The references (`20261208-022505-A` core,
   `20261208-024233-A` extended) show the old HUD and editor; since p3a turned every switch on, renderer runs differed
   there and `ui-world2d`'s box select did not settle. Tests: `render_compare_tests.py` `IcedPinsTest`.
2. **The draw list** (`gfx/draw_list.rs`): `DrawList` holds `DrawItem`s in order: the state changes (alpha
   reference, fog, ambient, z-buffer and compare, blending, shading source, alpha test, culling, a lighting set-up),
   `FogFactor` (its answer the list's; the fog turned off as the call does), the depth range, a model's operation or
   draw (`ModelOp`: opacity, transforms, scale, textures, colour, frame, tween, scrolls, stretch, `Draw`), a texture's
   frame or wrap, and the batches' `Sprite`, `GroundQuad` and `GroundStrip`. What a draw reads is answered from a
   `SceneReads` taken before it (the renderer's `SceneState` as the draw found it, followed through the list's own
   changes, a lighting set-up's included via `lighting::lighting`'s ops; the camera, its inverse, yaw and pitch; the
   standing plane; the lighting inputs; the fog factor computed as `picker::fog_factor` does). Recording touches
   nothing outside the list. `DrawList::replay` hands the items in order to a `Raster`: the raster table (the
   production recorders) or `LogRaster`, whose lines are therefore every pin's as before (`log_lines`, the test
   helper). The bridge while dispatchers still hold a rasterizer: `drawn_into(x, op.draws(), |l| kind(.., l))`
   (reads only for the draw passes: `EeGfxEffect3DOp::draws`). `Raster` gained `scene_reads`, the raster table
   `lighting_inputs`.
3. **Kinds converted** (each takes `&mut DrawList`, no `R: Raster`): 2D: confirmation, shockwave, parts, trail,
   vortex, marching icons, light glow, decal, sprites; 3D: rising, follow, shot, beam, aged, additive, orbit,
   hurricane, blast, multi, energy wall, damage vent, tracer. Then the ground shadows' scene (one list, replayed
   before the effects' draw) and the terrain scene's states (three lists around its two draws).

Left, and who deletes it (the next round of this lane):
- **Kinds still on `Raster`** (they build or query models, or draw screen-space): the effect batches
  (`effect_batch.rs`: the planes, the batch quads and their flush), farm, earthquake, volcano, weather (built
  meshes: `create_model`, `store_mesh`, vertex reads, bounds), icon/goal (`screen_point`, `draw_text`), particles
  (`screen_point`, `screen_line`); the units' scene (`ro_units.rs`: labels, bars, screen lines, the selection rings
  built in Rust); `ro_terrain`'s sky model and texture loads. They need two more list parts: model building as
  values on the renderer's `BuiltModels` (the effect owns the `BuiltModelId` it gets back; the tests' `LogRaster`
  `built` table becomes the list's), and the screen-space reads (`screen_point` from the frame's viewport, as
  `SceneReads` carries the camera).
- **Then the trait**: the dispatchers (`effect2d`, `effect3d`, `ee_gfx_effect_queues_draw`) make the list and hand it
  to the recorders directly (`ro_models`), `LogRaster`'s formatting moves into `log_lines`, and `Raster`,
  `impl Raster for &EeGfxRaster` and most of `EeGfxRaster` go; `rast.rs` keeps the 2D rasterizer calls and the scene
  accessor, `ro_models.rs` the recorders, `ro_raster.rs` the table's remaining entries.

Census (`origin/rust` -> `r4dl`): ratchet PASS; `ee_render` and `ee_game` unchanged in every column (`ee_render`
`unsafe_total` 895, `crust_int_dispatch` 100: a `kind: u32` on the list's `sprite` had raised it to 101, fixed by
`SpriteKind`).

Verification (Windows; A = an `origin/rust` `6b3838013` test-profile build from a clean worktree, B = this branch;
the main checkout's open tree; iced pinned off by `render_compare`):
- every `LogRaster` pin unchanged (`ee_render` lib: 779 passed with `gx::gpu` and `renderer::` skipped; the GPU tests
  ran in `rust_build.py gate`); `rust_build.py gate` PASS (workspace tests, clippy `-D warnings`, rustfmt); both
  builds link (`tools/build_game.py`, release and `--test-profile`);
- oracle seed 2 PASS (106 digests, 4 without a golden); `effects` seed 2 PASS (3 digests);
- `core` A/B: 0% on every shot but the strip (below), `stone-volcano` (1.45%: A in the volcano's jitter mode, B in
  the reference's, 0.0044% from `20261208-022505-A`) and `industrial-home-*` (unsteady in both runs). Against
  `20261208-022505-A`, B's figures are r45j's/r4del's (all `<= 0.0072%`): the pins remove p3a's 0.5-17.9% HUD
  differences;
- `extended` A/B (`labels`, `ortho`, `editor-grid`, `space`, `trilinear`): 0% but the strip; against
  `20261208-024233-A` all `<= 0.0302%` (`world2d-labels`, the same on A). `ui-world2d` fails on A and B alike with
  the HUD pinned off (the box select's selection stays empty): not this branch's;
- `procmodels` A/B: 0% but the strip;
- `gates.sh` GATES PASS (on the tip with `origin/rust` `1bb786e5d` merged): tour; ai-game PT 9814, units [5, 28, 28],
  `alive_computers [2, 3]`, `classic_lua` x2; lan-game PT 3270/3269;
- harness flakes met (each on A as well): "the frame is blank" at a shot's second capture (`pm-quake` on A and B,
  `middle-home-near` and `map-coast` on B), passing on rerun.

**The strip** (row 814, x 0..241) is not B-only: with r4ds in `origin/rust` it shows in A's sessions as well (A: 4
of 10 HUD sessions: `stone`, `revealed`, `nano`, `space`; B: 2 of 10: `industrial`, `procmodels`). It is one HUD image
row in one of two variants (the reference's red/dark/light row or a lighter one), identical on every shot of a
session whatever the camera, so the world (the z mask under the panels, the frame viewport, the scissor) is ruled
out. A throw-away build logging every GX stage-state write and each textured 2D draw's sampler showed a strip
session and a clean one draw every HUD texture clamped with the same filters, and the blits always sample clamped
(`GxCore::blit_draw`): the device's sampler states are ruled out too. Not found: the old UI's composition of the two
HUD images that share that row at session start (their order, or a dirty-rectangle redraw at the first frames). It
goes with the old HUD in iced Phase 3; until then a renderer comparison reads a 0.0202% `0, 814, 241, 814` box as
this strip.

#### render_compare and the iced switches: re-baselining before P3-7

P3-7 deletes the toolkit, after which `RENDERER_PINS` cannot draw the old HUD and editor. Before it, the references
are taken again with the iced screens on, and the new ones are proved equal to the old ones outside the UI:
1. On one `rust` tip, run `core`, `extended` and `procmodels` twice with the pins (`render_compare.py run --set S`)
   and twice with `--iced`; each pair must compare 0% (the build is steady both ways).
2. Compare a pinned run with an `--iced` run of the same build. Every difference must lie inside the UI regions: the
   top bar, the bottom panel and the minimap, the editor's side panel (measured from the two HUDs' layouts at the
   capture size and recorded as named boxes in `render_compare.py`, as the crater region is). A new `--mask` option
   of `compare` reports the share outside the boxes; it must be 0% on every shot (the world under a transparent part
   of a panel included: a strip there is a renderer difference, not the UI's).
3. Shots whose world differs (the box select of `ui-world2d`, which does not settle under the iced HUD) are fixed in
   the scene script (the iced HUD's drag) before the re-baseline, not masked.
4. The `--iced` runs become the references (`build/render_compare/runs/<date>-A-iced`), named in this document with
   the build they came from; `RENDERER_PINS` and `--iced` go with the toolkit in P3-7 (iced on is then the only way).

### R4 step 5 (part 4): screen-space reads, icon/goal and particles, the units' scene on draw lists (2026-12-11, branch `r4dl2`)

Done (one commit each):
1. **The list's screen-space reads and the units' scene parts.** `SceneReads` gains `screen` (`ScreenAnswer`: the
   main viewport and the orthographic flag, projected by `units::screen_point` as `GetScreenPoint` does),
   `can_modulate_alpha` and `models` (`ModelAnswer`: a loaded model's sub-model offset read from the cache). New items:
   `ScreenPoint` (kept for the log), `ScreenLine`, `Text`, `Label`, `BarSet`/`BarDraw`, `ScreenLines`, `GroupColor`,
   `SubModelOffset`, `StoreMesh` (a built mesh stored in the list's order, the units' rings), the fog type, colour and
   range and the ambient intensity; `ModelOp::FrameTextures`. Bars are named by `BarSlot`, the fog's attributes set back
   as one value (`set_fog_attributes`). The raster table's `screen_point` (raw pointers) became
   `frame_view` (the viewport by value); `ee_gamecpp_ro_screen_point` went.
2. **Icon/goal and particles** draw into lists (`effect3d` replays them).
3. **The units' scene** (`ro_units::render_scene`): three lists around its two hosts' calls (the models' recording
   begun and ended, the effects' pass 5), and the labels (`draw_labels`) one list. `load_media`/`release_media` stay
   on `Raster` (model building).

Left on `Raster` (next round): model building as list values on `BuiltModels` for the effect batches' planes, farm,
earthquake, volcano and weather, `ro_units`' media and `ro_terrain`'s sky model and texture loads; then the
dispatchers hand lists straight to `ro_models`, `LogRaster`'s formatting moves into `log_lines`, and the trait goes.

Census: ratchet PASS; `ee_render` unchanged in every column (`crust_int_dispatch` 100, `crust_raw_ptr_fns` 653: the
table's raw-pointer `screen_point` went, the list's typed `frame_view` came).

Verification (A = `origin/rust` `a7c598447`, B = this branch with `origin/rust` merged; iced pinned off):
- `ee_render` lib 779 passed (`gx::gpu`/`renderer::` skipped; the GPU tests in the gate); `rust_build.py gate` PASS;
  both builds link;
- `core` A/B: 0% but the strip (`middle`), `stone-volcano` (the jitter mode, 1.43%) and `industrial-home-near`
  (unsteady in both runs, 1 pixel); `procmodels` and `extended` (`labels`, `ortho`, `editor-grid`, `space`,
  `trilinear`) A/B: 0% but the strip. A's `ortho` and `space` met "the frame is blank" once each and passed on rerun;
- `gates.sh` GATES PASS: tour; ai-game PT 9944, units [5, 28, 28], `alive_computers [2, 3]`, `classic_lua` x2;
  lan-game PT 3005/3006;
- oracle and `effects` seed 2 **did not run**: EE-SIM stops at "timed out waiting for the lobby's combos (top form 26
  none)" on A's EE-SIM as well: p3-2b (`7fa6b0aad`) made the random map form model-backed and the headless lobby
  driver still waits for the toolkit's combos. Not the renderer's; reported to the iced lane.

### R4 step 5 (part 5): model building and texture loads in the draw list (2026-12-11, branch `r4dl3`)

Done (one commit each):
1. **One test table.** The tests' `LogRaster` builds its models in the test thread's built-model table
   (`raster_direct`'s), which the draw lists use too; its own `BuiltModels` went.
2. **Model building and texture loads in the list.** `DrawList` carries `Resources`: `Live` (the renderer's built
   models through `raster_direct`, `load_texture` and the screen's 32-bit support from the raster table, read only
   when asked) or, in the tests, `Log` (`LogRaster`'s answers: models built in the shared table but neither
   referenced nor bounded, test texture 0x7700, radius 2, a loaded model's vertices the log's). A model made,
   referenced or dereferenced, a vertex moved, vertices copied, a texture loaded happen at once (their answers are
   read) and are kept as `BuildOp` items for the log (`Raster::built`: nothing in production, the line in the
   tests). Material ranges, bounds and normals are list items in order (after the mesh stored before them), so a
   stored mesh and its bounds keep their order. `create_model` takes `ModelCounts`.
3. **Converted:** the terrain's sky and area-effect texture loads (`create_sky_model`, `frame`), earthquake,
   volcano, weather, and the units' media (`load_media`, `release_media`).

Left on `Raster` (next round): the effect batches (`effect_batch.rs`: the planes, the batch quads and their flush,
which the table's `sprite`/`ground_quad`/`ground_strip` run), farm, the C++-side builds in `ee_game`
(`effect_host`'s volcano build); then the dispatchers hand lists straight to `ro_models`, `LogRaster`'s formatting
moves into `log_lines`, and the trait goes.

Census: ratchet PASS; `ee_render` unchanged in every column (a four-`u32` `create_model` had raised
`crust_untyped_fns` to 189: the list's takes `ModelCounts`).

Verification (A = `origin/rust` `5a3dfe52c` built in a clean worktree, B = this branch; iced pinned off):
- `ee_render` lib 779 passed (`gx::gpu`/`renderer::` skipped); both builds link;
- oracle seed 2 PASS (106 digests, 4 without a golden; the game to the 2700 s cap: units 5/105/108) and `effects`
  seed 2 PASS (3 digests), on the tip with `origin/rust` `3e7664e1e` (the EE-SIM lobby fix) merged;
- `core` A/B: 0% but the strip (`middle`, and `industrial`, unsteady in both runs); `stone-volcano` 0% (the volcano
  now builds and draws through lists); `procmodels` A/B: 0% on every shot (earthquake, weather, farm); `extended`
  (`labels`, `ortho`, `editor-grid`, `space`, `trilinear`) A/B: 0% but the strip;
- `gates.sh` GATES PASS: tour; ai-game PT 9906, units [5, 28, 28], `alive_computers [2, 3]`, `classic_lua` x2;
  lan-game PT 3160/3159;
- `rust_build.py gate`: the known flake `device_dropped_bind_groups_stay_bounded_when_the_gpu_lags` (930 passed, 1
  failed); the rerun below.
  The second run met `ee_net`'s `tcp_listen_accept_connect_send_recv_close_with_events` (a socket under the
  machine's load; `ee_net` untouched here); the third run: `rust_build.py gate` PASS.

### R4 step 5 (part 6): every kind's draw and build in lists (2026-12-11, branch `r4dl4`)

Done (one commit each):
1. **A list's model building all at once.** The mesh stored, its material ranges, bounds and normals happen when
   recorded (logged as `BuildOp`), so a reader after them (the volcano build's `bounding_volumes`) sees them; the
   units' area rings, refilled between their draws, use `refill_mesh` (stored on replay, in order with the draws).
2. **Farm** builds and draws into lists.
3. **The shared planes** (`effect_batch::create_planes`/`release_planes`) and **the ground shadows' quad** made and
   released through lists.
4. **The volcano's mesh build** in `ee_game` (`effect_host`) goes through a list.

Every effect kind, scene and media load now records into a `DrawList`. What `Raster` still is:
- **the production replay target**: `replay` hands items to the raster table, and the table's `sprite`,
  `ground_quad`, `ground_strip` and `effect_batch::flush`/`flush_all` turn the list's sprites into batch quads with
  the scene's states (they are the batch recorder);
- **the tests' log**: `LogRaster` answers the reads (`scene_reads`, `resources`) and prints each replayed item;
- the generic parameter of the dispatchers (`effect2d`, `effect3d`) and the scenes' entry points, which make the
  lists and replay them.

Deleting it (next round): `replay` takes the table (and the scene state) concretely; `effect_batch`'s sprite, quad,
strip and flush become a concrete batch recorder over the scene state (its tests pin the batch quads through a test
recorder instead of `LogRaster`); `log_lines` formats each item itself (the `BuildOp` lines already are), and
`LogRaster` shrinks to the tests' answers; the dispatchers take `&mut DrawList` and their callers make it from
`SceneReads`/`Resources`; `EeGfxRaster` keeps only the entries replay needs.

Census: ratchet PASS; `ee_render` and `ee_game` unchanged in every column.

Verification (A = `origin/rust` `9614f9cb1` built in a clean worktree, B = this branch with `origin/rust` `f1a7b50ec`
merged; iced pinned off):
- `ee_render` lib 779 passed (`gx::gpu`/`renderer::` skipped); both builds link; `rust_build.py gate` PASS on its
  second run (the first met `ee_net`'s `tcp_listen_accept_connect_send_recv_close_with_events` again, a socket under
  the machine's load);
- oracle seed 2 PASS (106 digests, 4 without a golden; the 2700 s cap: units 5/105/108); `effects` seed 2 PASS (3);
- `core` A/B: 0% but the strip (`revealed`, `industrial` unsteady in both runs); B's first `nano` lost its far zoom
  step (the near frame taken at the far shot: a harness slip under load) and was 0% on its rerun; `procmodels` A/B:
  0% on every shot (A's first run met "the frame is blank" at `pm-quake.again`, passing on rerun); `extended`
  (`labels`, `ortho`, `editor-grid`, `space`, `trilinear`) A/B: 0% but the strip;
- `gates.sh` GATES PASS: tour; ai-game PT 9936, units [5, 28, 28], `alive_computers [2, 3]`, `classic_lua` x2;
  lan-game PT 2891/2893.

### R4 step 5 (part 7): the `Raster` trait deleted (2026-12-11, branch `r4dl5`)

Done (one commit):
- **Replay takes the table.** `DrawList::replay(self, &EeGfxRaster)`: the state items set the 3D scene's draw state
  (`raster_direct::scene`), the model and texture items go to `raster_direct`, the lighting set-ups, model draws,
  depth range, screen texts, lines, bars, labels to the table's entries; the read-only items (`ScreenPoint`,
  `SubModelOffset`, `Built`) hand nothing on. A `FogFactor` turns the scene's fog off itself (linear fog only), so
  the table's `fog_factor` entry went with `picker::fog_factor` and `ee_gamecpp_ro_fog_factor`.
- **The batch recorder.** `effect_batch::BatchRecorder` (concrete; `new(&EeGfxRaster)`): the list's sprites, ground
  quads and strips into batch quads, a full or ended batch flushed with its states, over the scene state as replay
  left it; the lighting set-ups, camera and batch draw are the table's. Its pins use a test target
  (`BatchRecorder::log`: a line per state change, lighting set-up, `batch quad`, `batch draw`) over the test thread's
  scene state.
- **`log_lines` formats every item** (`DrawItem::log`, the lines `LogRaster`'s trait methods printed) and keeps what
  the log kept (the models made, a loaded model's vertices, a refilled mesh stored). `LogRaster` is the tests'
  answers: `scene_reads`, `resources`, `list(draws)`, `drawn(draws, f)` (the old `drawn_into`).
- **The dispatchers take `&mut DrawList`** (`effect2d`, `effect3d`); their callers make it with the table's
  `list(op.draws())` / `drawn(op.draws(), f)`. The scenes' entry points (`ro_terrain`, `shadows`, `ro_units`
  `render_scene`) take a `drawn: FnMut(bool, &mut dyn FnMut(&mut DrawList))`, the table's `drawn` in the game and
  `LogRaster::drawn` in the tests, so the hosts' calls between the lists stay in order; `draw_labels` records into a
  list. ee_game's direct trait calls (the command units' arrow model, the volcano build) go through lists.

`EeGfxRaster` keeps what replay hands on (`lighting`, `model_draw`, `depth_range`, `draw_text`, `screen_line`,
`bar_set`, `bar_draw`, `screen_lines`, `label`, `batch_draw`) and what a list answers (`camera`, `camera_inverse`,
`camera_yaw`, `camera_pitch`, `frame_view`, `can_modulate_alpha`, `lighting_inputs`, `load_texture`,
`texture_32bit`): every entry is used; only `fog_factor` went.

Left (next round):
- the table's raw-pointer entries typed (`draw_text`/`label` text as `&[u8]`, `bar_set`'s `Option`s with a
  `BarSlot`, `screen_lines` as a slice): ee_game's `ee_gamecpp_ru_bar_set`, `_label`, `_screen_lines` and
  `ee_gamecpp_ro_draw_text` take them as given (only `ro_raster.rs` calls them);
- the glue's split as planned (`rast.rs` the 2D rasterizer calls and the scene accessor, `ro_models.rs` the
  recorders, `ro_raster.rs` the table): not started.

Census (`origin/rust` -> `r4dl5`): ratchet PASS; `ee_render` `crust_int_dispatch` 100 -> 84, `crust_untyped_fns`
188 -> 185 (the trait's `u32` methods); `ee_game` `crust_raw_ptr_fns` 1396 -> 1395, `crust_c_named_fns` 1184 -> 1183
(`ee_gamecpp_ro_fog_factor`); `unsafe_total` unchanged (895, 2360).

Verification (A = `origin/rust` `35d11e447` built in a clean worktree, B = this branch, `origin/rust` unchanged
since; iced pinned off):
- `ee_render` lib 779 passed, as before the change (`gx::gpu`/`renderer::` skipped); clippy `-D warnings` on
  `ee_render` and `ee_game` (all targets) clean; both builds link (`tools/build_game.py`, release and `--test-profile`);
- oracle seed 2 PASS (106 digests, 4 without a golden); `effects` seed 2 PASS (3 digests);
- `core` A/B: 0% on every shot but the strip (17 shots, `stone` and `revealed`). First runs met two harness slips under
  load, each passing on rerun: B's `stone` lost its zoom steps (the near frame at `stone-home-mid`/`-far`/`fog-edge`)
  and A's `revealed` took `map-home-later` at another camera place; `middle-home-near` (a 0.0007% run on row 814) was
  0% on A's rerun;
- `extended` (`labels`, `ortho`, `editor-grid`, `space`, `trilinear`) A/B: 0% but the strip; A's `ui-world2d` failed
  ("halt at PT 1000: the simulation is at PT 1470", known with the HUD pinned off) and stopped A's set, so the other
  five ran again into it;
- `procmodels` A/B: 0% on every shot;
- `rust_build.py gate` PASS on its second run (the first met the known flake
  `device_dropped_bind_groups_stay_bounded_when_the_gpu_lags`: 930 passed, 1 failed);
- `gates.sh` GATES PASS: tour; ai-game PT 9945, units [5, 28, 28], `alive_computers [2, 3]`, `classic_lua` x2;
  lan-game PT 2925/2931.

### R4 step 5, typed replay callbacks (2026-12-12)

The raster table receives byte slices for both kinds of text, references for label clipping, a slice for line
batches and a typed bar slot with optional geometry and colours. The bar and line callbacks now point directly at
the recorders. Replay retains the first-NUL text boundary and avoids allocating a terminated copy of each string.
The glue split and pixel comparison remain open.

### R4 step 5, raster callback consolidation on Linux (2026-12-12)

In `7c7ea3cb6`, the depth, goal text and label callbacks live in `ro_raster.rs`. The table uses the lighting
enum directly, hands batches to the recorder and sends single lines to the screen drawing function. The
unit opacity host moved to `ro_units.rs`. A label borrows one or both clipping rectangles for the duration
of the call, preserving view-before-strip order at both boundaries. The rest of the terrain and viewport
helpers in `rast.rs` remain in place.

Linux release comparison with iced on, `0a5c1fa0b` against `2d038af21`, seed 7 under Xvfb. All ten
`extended:labels` and `core:stone` shots were steady within each run. At tolerance 8, nine shots had no
differing pixels, including the later crater. The rising volcano differed by 1.5811% at PT 1240. Repeating
both runs reproduced that difference on the baseline alone. Its second capture matched both new captures
at tolerance 8. Evidence in `build/p3-render-comparison` and `build/p3-stone-{before,after}-repeat`.
The 10 game render-object tests and 379 graphics tests passed, as did workspace Clippy and the unsafe
ratchet. The other renderer sessions and the Windows gates have not run for this change.

### R4, lane r4-gx: GX's typed ids, its owner in the renderer, no C layouts (2026-12-16, branch `r4-gx`)

The scope is GX (`gx/`) and the 2D side of `dx7/` (`gx.rs`, `surfobj.rs`, `scrobj.rs`, `draw2d.rs`). The base is
`origin/idiomatic-render` 14dd6eec2c.

What changed:
- **Typed ids, safe entry points** (`98b98b327e`). `gx/ffi.rs` no longer exports `gx_*` C functions; every one
  of them is deleted (the last C caller had gone).
  - The display, device and vertex-buffer tables hand out `DirectDrawId`, `DeviceId` and `VertexBufferId`
    (`NonZeroUsize`). Surfaces are `SurfaceId`.
  - Calls return `Result`/`Option` (`dd_create`, `dd_create_surface`, `surface_lock -> Result<GxSurfaceDesc, _>`,
    `surface_get_attached -> Option`) instead of filling out-params.
  - `game_size` returns a pair.
  - Pixels are read through `with_surface_bytes(id, f)`, not a pointer.
- **The owner moved to the renderer.** `renderer::system` holds the one `System { renderer, display }` behind a
  re-entrant lock. Before this, GX owned the renderer.
  - `with_renderer`, `with_active_renderer`, `with_initialized_renderer`, `draw_into_frame` and `draw_overlay` live
    there.
  - `gx::ffi` re-exports them, so other lanes' callers did not change.
  - The present hook is `fn(PresentedFrame)`. `PresentedFrame` is an opaque surface, and the fixture reads it
    through `read_frame -> Option<FrameImage>`. Before, the hook took a C pointer, a pitch and a size, under the lock.
- **Adapter and device selection** (`5bfc7f9ecd`) moved to `renderer::gpu`. It contains `GpuConfig::from_env`
  (EE_WGPU_BACKEND, _FLAGS, _DX12_COMPILER, _FALLBACK), `Gpu::new`, `GpuError` and `AdapterInfo`. GX's
  `StartConfig`/`StartError` and its own env parsing are gone.
- **No C layouts** (`f8f260fa19`). Every `#[repr(C)]` in GX is gone.
  - The uniforms write their bytes field by field (`FixedFunctionUniform::to_bytes`, `BlitUniform::to_bytes`)
    instead of being cast.
  - `GxBltFx`, `GxDeviceIdentifier` and `GxVertexBufferDesc` are deleted, as is the layout test.
- **DX7 2D objects** (`f523c33edc`, `9b0428a694`, `77478d1cef`). A surface or screen holds an `Objects` value. Its
  typed unsafe methods replace the integer `EeDx7ObjOp` dispatch at each call site: `surface_new`,
  `surface_reference`, `surface_metrics`, `probe_window`, `window_os`, `dispatch_events` and the rest.
  - The game host is a `OnceLock` (it was a `static mut`).
  - The screen list is test-only (`e1b00eb50b`).
  - `dx7/gx.rs` converts between `H` and the typed ids at one boundary: `surface`, `surface_h`, `device`,
    `vertex_buffer`, `status`.
- **Deleted**: `dd_enumerate`, `surface_render_scale` (unused, `c91b7af903`), `Surface.handle`,
  `surface_of_handle`.

Counts, all of GX plus the four DX7 2D files plus the new `renderer/{system,gpu}.rs`, at 14dd6eec2c and then at
the tip:

| | 14dd6eec2c | tip |
|---|---|---|
| `unsafe {` | 41 | 32 |
| `unsafe` | 83 | 74 |
| `*mut`/`*const` | 179 | 79 |
| `fn gx_` | 14 | 1 (the log) |
| `fn ee_` | 3 | 3 |
| `repr(C)` | 17 | 0 |

Unsafe census, ee_render, against 14dd6eec2c (the ratchet passes):

| | 14dd6eec2c | tip |
|---|---|---|
| blocks | 300 | 291 |
| total | 626 | 617 |
| repr_c | 27 | 11 |
| raw_ptr_fns | 452 | 408 |
| ptr_casts | 210 | 193 |
| c_types | 785 | 699 |

ee_game, against 14dd6eec2c:

| | 14dd6eec2c | tip |
|---|---|---|
| blocks | 50 | 49 |
| extern_c_fn | 3 | 2 |

Checks:
- Both builds link (`build/b-release.log`, `build/b-test.log`).
- `rust_build.py gate` PASS (`build/gate.log`); ee_render's 231 tests pass.
- Oracle seed 2 is identical to the ref.
- render_compare `core`: B run `build/render_compare/runs/20261216-051806-r4gx`, A run `â€¦/20261216-040956-base-14dd6eec2c`,
  comparison `build/render_compare/r4gx-vs-base`. Every shot is 0.0000% (max channel difference 1), except the eight
  `map-*` shots, which carry the known 0.0202% `0, 814, 241, 814` HUD strip above (step 5 part 2), not a change.
- Under load from five lanes, the first B run failed `stone-home-near.again` and `editor-brush.again`, with "no frame
  presented" or "the frame is blank". Each failure followed a `GX: read-back of 1382x866 timed out` (the 10 s GPU wait
  in the fixture's read-back).
  - The A exe logged the same timeout: in `industrial`, which then failed, and twice in a passing `stone`.
  - Both sessions passed on a rerun into the B run.
  - The read-back and the GPU wait did not change. It is GPU contention, not this branch.
- `gates.sh` GATES PASS on the tip's test exe (`build/gates/`): tour; ai-game PT 9614, units [5, 28, 27], alive
  [2, 3], classic_lua x 2; lan-game PT 2896/2902. The WARP fallback (`EE_WGPU_FALLBACK`) was not run.

Remaining in this scope:
- **The effects' screen lines are GX's last fixed-function draw.** They go `draw_screen_line` â†’ `ee_dx7r_draw_lines`
  â†’ `draw2d::draw_lines` â†’ D3D `DrawPrimitive`. Moving them to the renderer's 2D list (other lanes' files) lets GX's
  device, its uniforms, colour keys and fixed-function shaders go.
- The `Gx` trait in `dx7/api.rs` still has DirectDraw-shaped calls (status ints, tuples), and `H` is untyped; the
  typed ids stop at `dx7/gx.rs`.
- Still unsafe: `draw2d.rs`, and the `Objects` methods (C++ objects).
- Present/swap and the surfaces are still GX's, under `renderer::system`. The `CAPTURE` global remains.

### R4, lane r4-gx round 2: the present in the renderer, typed surface calls (2026-12-16, branch `r4-gx`)

Base `5831782e76` (round 1 merged), with `origin/idiomatic-render` `763f5bbfb4` (r4-gfx) merged in.

- **Present ownership.** The present has moved out of GX into `renderer/present.rs`, which now owns:
  - the swap chains, keyed by the window's native handle;
  - the copy pass, with its own WGSL, gamma and filters;
  - the frames in flight (at most 2);
  - the frame limiter;
  - the `EE_GX_NOVSYNC` switch;
  - the capture hook.

  GX keeps two steps. `Gx::prepare_present` checks the source, submits it and returns a `PresentFrame`. `Gx::presented`
  counts the presents. `renderer::system::present` runs, in order: the hook (nothing borrowed), GX's prepare, the
  presenter, then GX's count. GX's `Backend` lost every `swap_*` method, and its fake lost the swap fakes. The present
  tests now test `prepare_present`, and `present.rs` tests the mode and format choice, swap state, limiter, native
  handles and the shader (naga).
- **No global capture count.** The screens' `CAPTURE` static is now `Display.capture` (`CaptureState`), reached
  through the `Gx` trait (`capture_state`/`set_capture_state`). The replays' and tests' recorders keep a test-only
  static, so the golden traces did not change.
- **Typed surface calls.** `dx7/api.rs` now has `GxSurface(NonZeroUsize)` (the same number as the old handle, so
  traces did not change), `GxError` and `SurfaceLock`, plus typed `Gx` methods returning `Result`:
  `release/attach/detach/attached/fill/copy/flip/lock/unlock/set_surface_key/restore/create_surface`.
  - Each has a default that calls the old `H` method, so the Recorder and r4-dx7's `ReplayGx` work unchanged.
    `RawGx` overrides them with direct calls.
  - `dx7/surface.rs`, `surfobj.rs`, `screen.rs` and `scrobj.rs` use only the typed calls. `LockOutcome` is gone.
- **Unsafe.** `ScreenRef` reaches the screen's state and its surfaces through one audited accessor each
  (`screen()`, `surface()`) instead of an `unsafe` block per call. `Objects::dispatch_events` is safe.
- **The fixed-function deletion is prepared, not landed.** It is commit `575d52d492` on branch `r4-gx-ffdel`
  (+100/-2262), on top of a local merge of r4-dx7's unlanded `d1695458eb`.
  - It deletes `dx7/draw2d.rs` and its golden, plus GX's vertex buffers, transforms, render and stage states,
    textures, fixed-function shaders, pipeline keys, vertex/index rings, `GxMatrix` and the dead D3D constants.
  - The device keeps its target, viewport, scenes and clears; `EE_GX_STATS` counts scenes and clears.
  - `RawGx`'s `vb_*`, `dd_create_vertex_buffer` and `device_set_transform/render_state/stage_state` become
    `unreachable!` until r4-dx7 deletes them from the trait.
  - Merge that branch after r4-dx7 lands.
- **Counts** (`ee_render`; the census and `git grep`):

  | measure | `14dd6eec2c` | `763f5bbfb4` | tip |
  |---|---|---|---|
  | unsafe total | 626 | 586 | 578 |
  | unsafe blocks | 300 | 271 | 264 |
  | raw-pointer fns | 452 | 353 | 354 |
  | `fn ee_` | 237 | 219 | 219 |
  | `*mut`/`*const` lines | 1262 | 1051 | 1052 |

  The ratchet against `14dd6eec2c` passes.
- **Checks** on tip `323769394b`:
  - both builds;
  - `rust_build.py gate` PASS (`build/r2-gate.log`);
  - oracle seed 2 identical, 7879 lines (`build/r2-oracle.log`);
  - `gates.sh` GATES PASS on the tip's test exe (`build/r2-gates.log`):
    - tour PASS;
    - ai-game PT 10380, units [5, 30, 29], alive [2, 3], classic_lua x 2;
    - lan-game PT 3057/3050.
- **render_compare `core`** against `20261216-040956-base-14dd6eec2c` (`build/render_compare/r4gx-r2-vs-base`):
  - Every shot is 0% apart from the known 0.0202% HUD strip at row 814.
  - The exception was `stone-volcano` at 1.45%: the lava's red pattern on the cone, steady within the run. On a rerun
    of `stone`, both the tip and the pre-merge exe matched exactly (`build/render_compare/vol-*`), so it was a
    one-off in the lava's animation phase.
  - The machine's adapter is WARP (Microsoft Basic Render Driver) for the baseline and every run, so these runs are
    themselves the WARP path.
- **Left for r4-dx7 to delete from `dx7/api.rs`** (its `ReplayGx` and the Recorder still implement them):
  - `surface_release`, `surface_add_attached`, `surface_delete_attached`, `surface_get_attached`;
  - `surface_blt`, still called by r4-dx7's `raster.rs`;
  - `surface_flip`, `surface_lock`, `surface_unlock`, `surface_set_color_key`, `surface_restore`;
  - `dd_create_surface`;
  - once the fixed-function branch lands: `vb_*`, `dd_create_vertex_buffer`, `device_set_transform`,
    `device_set_render_state`, `device_set_stage_state`. `state.rs`'s `Device` trait then has no impl.
- **Remaining:**
  - `Objects`' other methods are still `unsafe fn`. Each one reaches a live C++ object by a `H` that the caller
    vouches for.
  - `EeDx7Surface`'s pointer-taking methods and `copy_filtered` remain unsafe. The latter writes the two locked
    surfaces through raw pixel pointers at indices computed by the filter.
  - `H` itself stays untyped until the C++ screen and surface objects go.

### R4 steps 1-2 leftovers: geval, openformats, gestate, records (lane r4-geval, 2026-12-16)

R4 step 1 was already done before this lane: `find_model_in_path` preloads a glTF model straight into the
renderer's mesh table, and `GeModels` is gone. This lane made the remaining modules plain Rust.

- `geval/vertarr.rs`: the `EeGeVertexArray` record, its field-code dispatcher and the `ee_ge_va_*` exports are
  gone. They are replaced by `enum VertexKind { Standard, Color }` and `enum VertexArray`, which has typed
  getters, setters and `copy_from`. GE's `cppobj`/`bmpobj` hold a `Box<VertexArray>`. `#[repr(C)]` stays only on
  the two GPU vertex layouts.
- `geval/values.rs`, `io.rs` and `viewport_ffi.rs` are deleted. The callers in ee_game call `GeViewport`'s own
  methods. The point and colour codecs are now in `ee_data::value_codecs`, and their tests went with them.
- `openformats/ffi.rs` is deleted; the texture-info records moved to `ge/texobj_tex.rs`. `find_model` and
  `find_texture` return `Result<_, FindError>` (`NotFound`, or `Invalid { file, problem }`). The host is a trait,
  `OpenFormatHost`, with one method: `read(name) -> Option<Vec<u8>>`.
- `openformats/surface_file.rs` keeps only what the game reaches: loading a PNG into a surface, saving a BMP or
  JPEG screenshot, and reading a PNG's size. It reads and writes through a `SurfFile` trait, not the C stream.
  The JPEG readers, JPG2, the CRT extern and the thread-local stream are gone. A locked surface is lent as one
  slice together with its pitch. The pitch must be read while the surface is locked; reading it earlier blacked
  out the terrain in the first render_compare run.
- `gestate.rs`: the eleven GE enums that nothing read are deleted. The eight still in use keep their names
  because other lanes and the cpp_consts tests read them. `records.rs` was empty and is deleted.

Census against `origin/idiomatic-render`:
- ee_render: unsafe blocks 291 -> 275, `unsafe fn` 323 -> 319, C-named fns 236 -> 208, C types 699 -> 663,
  raw-pointer fns 408 -> 392, extern-C blocks 3 -> 2, test unsafe 276 -> 256;
- ee_game: C types 1164 -> 1158.

In the five modules themselves:
- `unsafe` blocks 37 -> 1;
- `unsafe fn` 4 -> 0;
- `fn ee_` 28 -> 0;
- `thread_local` 1 -> 0.

Checks:
- both builds link;
- `rust_build.py gate` passes;
- the ratchet passes;
- `RETAIL_GLTF_DIFF: PASS`;
- oracle seed 2 is identical;
- render_compare `core` shows 0% against 14dd6eec2c, except for two shot groups whose differences repeat
  between two runs of the same exe:
  - the lower panel's 1-px row 814, which differs between two baseline runs;
  - `map-home-later` and `map-overview`, which differ between two runs of the new build.

What remains:
- the `k`-named GE enums in use;
- `CemModel.result` (ee_sim);
- `VertexArray::as_mut_ptr` for GE's C++-shaped array.

### R4 idiomatic gfx lane (`r4-gfx`, 2026-12-16)

Scope: the non-effect part of `ee_render/src/gfx/` and its ee_game callers. Base `14dd6eec2c`.

- Deleted: the pointer thread (`rts/mouse_pointer.rs`) and its save-under frame (`gfx/mouse_frame.rs`), with
  `gMousePointer`, the thread's name, the pointer surfaces' loads (`ro_views.rs` `MouseLoad`), the ge_direct mouse
  surface shims and every pointer post or wait in the screens (`ui_calls`, `ui_game` op 44, `ui_thread` events 14/15).
  The renderer's pointer pass draws the pointer each frame; `rts/mouse.rs` keeps the input mouse (`update` over a
  `MouseInput` trait).
- Converted:
  - the fill host to a safe `FillHost` (writes `&mut EeGfxListUnit`, Option results, an owned picked list);
  - the opacity, volcano and scene hosts from fn-pointer tables over a null context to traits and `&dyn Fn`;
  - the RFIL / units' lists view to a borrowed `EeGfxRfilFrame<'a>` lent by `ro_lists::with_view`;
  - the picker's player to `Option<u64>`; a render unit's graphic objects to `Option<Gobj>`;
  - the ground circle to a value return;
  - the main viewport registry (no live reader) retired;
  - the `ee_gfx_*` pass-throughs (ffi.rs, terrain, shadows, units' media, volcano) inlined at their callers.
- Counts (unsafe census, `14dd6eec2c` -> lane tip): `ee_render` unsafe 626 -> 595, raw-pointer fns 452 -> 397,
  C-named fns 236 -> 218; `ee_game` unsafe 59 -> 58, pointer casts 575 -> 556, raw-pointer fns 349 -> 312,
  repr(C) 72 -> 70. Ratchet against `14dd6eec2c`: PASS.
- Checks: both builds link; `rust_build.py gate` PASS; `ee_render` 917 and `ee_game` 2239 lib tests pass; oracle seed 2
  PASS (106 digests, 4 without a golden); `core` against r4-dx7's `14dd6eec2c` run `20261216-040544-A-base`: 0% on
  every shot but the known strip (`industrial-*`, `nano-*` 0.0202%, row 814). A first `core` run under heavy load
  captured `middle-`/`nano-home-near` over the civilization builder (99.9%); the rerun alone matched. The tour alone
  PASS with the F3 check (a tour under the same load failed with no new frame presented).
- Remaining: `goal_markers.rs` (raw Box and `*mut c_void` target; its callers are the sim agent's `ffi_manager.rs`),
  the farm terrain callbacks in `ffi_mesh.rs` (sim agent's callers), `raster_direct.rs`'s thread-local state (needs a
  renderer-owned context through `DrawList`), the gobj layout reads in `rfil.rs`/`units_lists.rs`, and the ground
  shadows' scene still reading map entries by address.

### R4 lane r4-ge: GE draw objects retired, hosts typed (2026-12-16)

Base `origin/idiomatic-render` 14dd6eec2c. Deleted, because nothing drew them any more:
- `GEBitmap` (`bmpobj.rs`, its golden), `GEFontBitmap` (`fbobj.rs`, its golden), `GEFont`/`GEText` (`font.rs`,
  `font_ffi.rs`, `golden_font.*`), `bitmap.rs` (the bitmap and rhombus corners);
- the scene's unread `SCENE_BITMAP`, `GEVertexHost`/`GEObjectHost`, the primitives' constructors.

Converted to typed values or traits:
- the 2D screen line is `prim::ScreenLine` (its vertices and the `GELine*` shell the DX7 line path reads);
- the game window is `smallobj::GameWindow` over a `WindowPlatform` trait, with methods and a `Drop`;
- `GETexture` and `GETextureManager` call a `TextureHost` and a `ManagerHost` trait (`GameTextureHost`,
  `GameManagerHost` in the game) instead of `EeGeTexOp`/`EeGeManOp` codes. They have methods and accessors and
  return `Result`/`Option`. The C++ golden replays (`golden_gtex.txt`, `golden_texman.txt`) drive the same traits
  through fakes that write the original trace lines;
- `GERasterizer`'s base calls a `RasterizerHost` trait (`EeGeRastOp` is gone), is made by `EeGeRasterizer::new`
  and freed by `Drop`. Its list is `rastobj::list::{clear, add, count, get}`, replacing `ee_ge_rast_list(op, ..)`.

Left for the owning lanes (the old names still compile):
- `ee_ge_tex_get`/`EeGeTexVal`, `ee_ge_tex_stage`, `ee_ge_tex_corner`, `ee_ge_tex_frame_uv_size`,
  `ee_ge_tex_set_stage(_bias)`, `ee_ge_texman_set_screen`, `ee_ge_rast_get`/`ee_ge_rast_set`/`EeGeRastVal`,
  `ee_ge_prim_*` (dx7, `gamecpp/rast.rs`; r4-dx7);
- `ee_ge_light_set_*` and `ee_ge_win_*` (`gfxops_direct.rs`; the methods exist);
- `ee_ge_surf_*` (`openformats/surface_file.rs`, r4-geval).

Sim data still under `ee_render::ge`, to move to `ee_sim` (not moved here):
- `ge::physical` re-exports `ee_sim::geom::visibility`, and `model_store` re-exports `ee_sim::geom::model_store`;
- `golden_visible` tests the terrain's visibility;
- `rastobj::placed_pixel_size` and `volumes_pixel_size` serve the picker.

The unsafe census over the lane's GE and glue files went from 130 to 75 `unsafe` blocks, 219 to 64 `unsafe fn`,
764 to 294 raw-pointer uses and 139 to 51 `fn ee_` names. The crate ratchet against the base still rises in one
form: ee_render's `unsafe` blocks went from 300 to 334. In exchange, its `unsafe fn` fell from 323 to 185 and all
its `unsafe` from 626 to 522. Each typed game host (texture, manager, rasterizer) is a set of safe methods with one
small block per handle dereference, where the integer host was one `unsafe fn`. ee_game also rises by one block:
`db_media`'s two GE calls are now separate functions.

Verification (base 14dd6eec2c; then merged with `origin/idiomatic-render` 763f5bbfb4):
- `rust_build.py gate` PASS; both game builds (`tools/build_game.py`, release and `--test-profile`) with no warnings;
- oracle seed 2 identical to 14dd6eec2c (7879 lines), before and after the merge;
- render_compare `core` against the r4-dx7 lane's 14dd6eec2c run: 0% on every shot except the one-row strip (row
  814, x 0..241, 0.0202%). The two lanes' runs of 14dd6eec2c differ on that same strip, so it varies from run to
  run;
- `gates.sh` GATES PASS: tour; ai-game PT 9858, units [5, 28, 28], `alive_computers [2, 3]`, `classic_lua` x2;
  lan-game PT 3000/3002.

### R4 lane r4-ge, round 2: GE's shells as typed handles, the start-up shim gone, no `fn ee_` left in `ge` (2026-12-16)

Base `origin/idiomatic-render` 2966a255b9, then merged with r4-geval (5237198e7d), r4-gx rounds 2 and 3, r4-dx7
(46e4caab89) and r4-gfx round 2 (0b06b44c33).

Done:
- `ge::startup`: the `cpp_shims!` `GeStartCpp`, its `direct` module and `GeStartLists` are one plain trait, `GeStart`
  (`GameStart`, a test fake). The T&L rasterizer is a typed `rastobj::RasterizerRecord`, leaked for the program. The
  rasterizer host's `activate` reads its plug-in through the record, not at `owner + 1`. The record keeps
  `repr(C)` because `gamecpp/rast.rs` (`GeRasterizerCxx`) reads the same two fields.
- `cppobj`: `Shared` (the counted header), `TextureShell`, `SurfaceShell` and `ScreenShell` are `NonNull` handles,
  each with one `from_handle` and one audited dereference. `SurfaceShell` also carries `copy_to`, `copy_with_filter`
  and `allocated_size`. The texture, manager and rasterizer hosts and `rts/ge_direct.rs` use them in place of
  per-call casts. (At 2966a255b9, `CppCounted` and `CppSurface` kept `repr(C)` because ee_base's refcount
  `release` read their header; on rust the header is an `Arc`, and round 3 dropped both.) The screen record is a plain `GameScreen` (`CppScreen` stays as an alias for other lanes' callers).
  `CppArray`, `vertices` and the vertex-array make/free are gone.
- Deleted wrappers, whose callers use methods now (caller edits committed apart):
  - `ee_ge_light_set_*`, `ee_ge_win_size`;
  - `ee_ge_win_origin`, `ee_ge_win_os`, `ee_ge_texman_set_screen`;
  - `ee_ge_rast_set_active` (now `rastobj::set_active`).
- Deleted, with no caller left after r4-dx7:
  - the screen line (`prim.rs`) and its `GELine` reader pair;
  - `ee_ge_rast_get`/`_set` with `EeGeRastVal`;
  - the `ee_ge_tex_*` readers and setters with `EeGeTexVal` and `EeGeTexStageField`;
  - `ee_ge_surf_row_in`.
- The other `ee_ge_surf_*` rows are `surface_px::row_out`, `store_png` and `RowOrder`.

Left for other lanes: cppobj's free `counted`/`plain`/`reference`/`release`/`reference_count`/`surface_logical_size`
(callers in dx7, `gamecpp/rast.rs`, `gamecpp/mod.rs`, `gfxops_direct.rs`) and the `CppScreen` alias. The sim-data
list above is unchanged.

Census over the lane's GE and glue files, from 2966a255b9:

| Form | Before | After |
|---|---|---|
| `unsafe` blocks | 75 | 67 |
| `unsafe fn` | 64 | 50 |
| raw-pointer uses | 288 | 234 |
| `fn ee_` | 51 | 29 (none left in `ge/`) |
| `repr(C)` | 13 | 11 |

Against the final base, ee_render's crate ratchet holds. ee_game's `unsafe` blocks rise by one:
`rts/ge_direct.rs` had used `records::ref_of(x as *const T)`, a safe call that dereferences an integer. It now
uses an honest `SurfaceShell`/`ScreenShell::from_handle` block.

Verification on the final tip (all five merges in):
- `rust_build.py gate` PASS. Both game builds (`tools/build_game.py`, release and `--test-profile`) have no warnings.
- Oracle seed 2 is identical to 14dd6eec2c (7879 lines).
- render_compare `core` against r4-geval's c01d612ff9 run: every shot 0%, or the known row-814 strip (0.0202%).
  Earlier runs had two run-to-run outliers, both 0% when replayed:
  - `stone-volcano` at 1.43% (the lava's glow);
  - `industrial-home-far` at 81.9%, captured at the near zoom.
- `gates.sh` GATES PASS:
  - tour;
  - ai-game PT 10386, units [5, 30, 29], `alive_computers [2, 3]`, `classic_lua` x2;
  - lan-game PT 2881/2878.

### R4 idiomatic dx7 lane (`r4-dx7`, 2026-12-16)

Scope: the DX7 3D side (`dx7/rastobj.rs`, `state.rs`, `draw_ffi.rs`, `raster.rs`, `scrobj_replay.rs`) and its ee_game
glue (`rast.rs`, `ro_models.rs`, `ro_views.rs`, `ro_lists.rs`, `render_to.rs`, `render_object.rs`,
`gfxops_direct.rs`). Base `14dd6eec2c`.

- The last D3D7 draw moved: the effects' marching-order screen line (`GfxOps::draw_screen_line`, `ee_dx7r_draw_lines`)
  is a world2d line (`World2dDraws::push_effect_line`: white, alpha 1.0 -> 0.3, depth tested against 0, alpha
  blended), flushed at once as the placement lines are, in the effects' scene viewport. The DX7 device draws nothing
  any more; it only clears and presents.
- Deleted with it: `dx7/draw_ffi.rs`; the GE -> D3D render-state mapping, the texture-stage cache, the 2D/3D mode
  switches, the vertex buffers and the activation's default states (`raster.rs`, `state.rs` 805 -> 50 lines,
  `golden_raster.txt` sections); the rasterizer setters `startup.rs` called (fog, lighting, culling, ...: the
  renderer's `SceneState` holds them); GE's write-only ambient colour; unused GX consts in `api.rs`.
- Converted:
  - `dx7/rastobj.rs`: the `EeDx7RastOp` host dispatcher and the `ee_dx7r_*` exports became `EeDx7Rasterizer`
    methods (`activate_screen`, `deactivate`, `begin_scene`, `end_scene`, `clear`, `clear_z`, `show_scene`,
    `total_video_memory -> Result`) over typed screen and surface functions; `ScreenState` has Rust field names
    and no layout;
  - `Rast` (`rast.rs`): the `RastCmd` dispatcher and the unconstrained `dx7()` borrow became per-call borrows
    (`with_dx7`, `with_base`); GE reads through accessors instead of the integer-coded `ee_ge_rast_get`;
    a texture's stages set through one borrow with typed `StageSetting`s;
  - `GfxCmd` (`gfxops_direct.rs`) and `RvCmd` (`ro_views.rs`) inlined at their callers;
  - the windowed present (`raster::show_scene`) copies through GX's typed `copy_surface`, not `surface_blt`;
  - the render objects' bodies lost their `ee_gamecpp_*` prefixes (`raster_table`, `release_scene`,
    `terrain_render_scene`, `fill_render_lists`, `render_to`, ...).
- Counts (the docs/idiomatic.md scan over the 12 files, `14dd6eec2c` -> lane tip before the merges): `unsafe {`
  92 -> 94, `unsafe fn` 27 -> 25, raw pointers 154 -> 93, `fn ee_` 29 -> 0, lines 9553 -> 7720. Census:
  `ee_render` unsafe 626 -> 618, raw-pointer fns 452 -> 430; `ee_game` `unsafe {` 50 -> 52 (one blanket block per
  dispatcher split into one per raw call, each with its SAFETY note), C-named fns 530 -> 505.
- Checks (after merging `origin/idiomatic-render` with r4-gx, r4-gfx, r4-ge, r4-geval and r4-gx round 2):
  both builds link; `rust_build.py gate` PASS; oracle seed 2 PASS (106 digests, 4 without a golden);
  `gates.sh` GATES PASS (tour; ai-game PT 10239, units [5, 30, 29], `alive_computers [2, 3]`, `classic_lua` x2;
  lan-game PT 3122/3129); `core` against `20261216-040544-A-base` (run `20261216-095028-B4`): 0% on every shot
  but four with the known strip (row 814, 0.0202%). Earlier `core` runs under five lanes' load lost frames
  (`stone`: GX read-back timed out; `stone-volcano-later` captured the PT 1240 picture; `stone-volcano` 1.45%,
  the rising volcano's known run-to-run difference); the final run matched.
- Remaining: `scrobj_replay.rs` (58 blocks: the replay of r4-gx's screen and surface objects, which change with
  them); `gRasterizer`'s two-pointer record (`GeRasterizerCxx`, made by `ge/startup.rs`); `EeGeRasterizer::activate`
  over a raw self; the render target's surfaces as reference-counted addresses (`begin_scene` is `unsafe`);
  `game_viewport()`; the map handles (`terrain_of_mut`); `draw2d.rs` has no production caller left.

### R4, lane r4-gx round 3: GX's fixed-function path and the untyped surface calls deleted (2026-12-16, branch `r4-gx`)

Base `cdfbbd1081` (round 2 merged), then `origin/idiomatic-render` `46e4caab89` (r4-dx7) merged in.

- **Fixed-function draw deleted.** `575d52d492` from `r4-gx-ffdel`, cherry-picked as `f075adbb11`. The prepared
  branch also carried a local r4-dx7 merge, so only that commit was taken.
  - Gone: `dx7/draw2d.rs` and its golden, GX's vertex buffers, transforms, render and stage states, textures,
    fixed-function shaders, pipeline keys, vertex and index rings, `GxMatrix` and the dead D3D constants.
  - GX's device keeps its render target, viewport, scenes and clears; `EE_GX_STATS` logs scenes and clears.
- **The `Gx` trait (`dx7/api.rs`) lost its untyped surface calls.**
  - Deleted: `surface_release`, `surface_add_attached`, `surface_delete_attached`, `surface_get_attached`,
    `surface_blt`, `surface_flip`, `surface_lock`, `surface_unlock`, `surface_set_color_key`, `surface_restore`,
    `dd_create_surface`.
  - Also deleted, as they have no callers since r4-dx7: `vb_release`, `vb_lock`, `vb_unlock`,
    `dd_create_vertex_buffer`, `device_set_transform`, `device_set_render_state`, `device_set_stage_state`,
    `device_validate`.
  - The typed surface calls are now required methods. `RawGx` calls GX by id. The tests' `Recorder` and the replays'
    `ReplayGx` keep their untyped bodies as inherent methods behind the typed ones, so every golden trace is
    unchanged.
  - `dx7::state::Device`, which no longer had an impl, is deleted.
- **The filtered surface copy (`EeDx7Surface::copy_filtered`) is safe.**
  - It takes the source by `&mut` and the target as `Option<&mut>`. `None` means a copy within one surface, which
    GX allows to be locked twice.
  - Each lock's pixels are reached through one audited accessor (`locked_cells`) as `Cell` slices, so one image can
    be read and written at once.
  - Reads outside the image give 0 and writes outside it are dropped. In the original that was out-of-bounds memory
    access, which neither the replay goldens nor the `core` scenes reach.
- **Counts** (`ee_render`, `46e4caab89` -> tip):
  - unsafe 446 -> 437; unsafe blocks 277 -> 270; `unsafe fn` 167 -> 165;
  - raw-pointer fns 212 -> 207; untyped fns 137 -> 120;
  - pointer-type lines 596 -> 578; `fn ee_` 98 -> 98.

  The ratchet against `origin/idiomatic-render` passes.
- **Checks** on tip `0795cdd9c1`:
  - both builds;
  - `rust_build.py gate` PASS (`build/r3-gate.log`);
  - 243 tests in `dx7`, `gx`, `ge` and `renderer::present` pass, with the golden replays unchanged;
  - oracle seed 2 identical, 7879 lines (`build/r3-oracle.log`);
  - render_compare `core` against `20261216-040956-base-14dd6eec2c` (`build/render_compare/r4gx-r3-vs-base`): all six
    sessions pass, and every shot is 0% except the known 0.0202% HUD strip at row 814. The safe filtered copy alone
    (`build/render_compare/r4gx-r3copy-vs-base`) gave the same result.
  - `gates.sh` GATES PASS on the tip's test exe (`build/r3-gates.log`):
    - tour PASS;
    - ai-game PT 10113, units [5, 28, 28], alive [2, 3], classic_lua x 2;
    - lan-game PT 2893/2892.
  - The adapter is WARP throughout.
- **Remaining:**
  - The other `EeDx7Surface` raw-pointer methods (`destroy`, `attach`, `detach`, `clear`, `copy_to`,
    `copy_with_filter`, `allocated_size`, `object_of`) and the `Objects` methods. Their callers are in
    `scrobj_replay.rs`, `rastobj.rs`, `ge/` and ee_game, and they take C++-owned objects by `H`.
  - The `Gx` trait's DirectDraw and device calls still use status ints and `H` (`dd_*`, `device_*`).
  - CLAUDE.md's `EE_GX_STATS` line still says "draw summaries"; it counts scenes and clears now.

#### Round 2 (`r4-gfx`, 2026-12-16)

- `raster_direct.rs`: the model, material and texture operations are methods of `RasterTables<'a>` (the built
  models, animated textures, scene state, model store and render-object media, borrowed together:
  `Renderer::raster_tables`). A draw list takes them per call or per replayed item (`DrawList::tables`, live through
  `raster_direct::with_live`); a test `LogRaster` owns its own `TestTables`, shared by its lists. The test
  thread-locals for the built models and animated textures are gone; `Renderer::dereference_built` folded into the
  tables. Left: `raster_direct::scene` keeps a test thread-local for effect_batch.rs's tests (sim agent's file).
- `rfil.rs` / `units_lists.rs`: a unit's or object's model, texture, bar, record and file-name hash are read from its
  `EeGameGraphicObject` row in the session's `GraphicLibrary` (lent by `ro_lists::with_view` as
  `EeGfxRfilFrame::graphics`), under the row's lock, instead of at registered offsets. The lists' pool indices come
  from the frame's entries (`unit_index` / `shadow_index`), not address arithmetic.
- `input_views`: the mouse registry static is gone; the mouse's owner (ge_direct's `MouseOwner`) is the one way to its
  `MouseSignals` (`rts::mouse::signals` / `with` / `position`).
- `ro_media.rs`: the units', terrain's and shadows' media (five statics) are the renderer's `RoMedia`, reached through a
  draw list (`DrawList::media`) or `ro_media::live`; their tests no longer serialize on a lock.
- Remaining for the sim agent: `goal_markers.rs` (`ee_gfx_goals_new/free/update` over `*mut EeGfxGoalMarkers` and
  `*mut c_void` targets: `ffi_manager.rs` should own the markers by value and pass `&mut`, `effect_host.rs` /
  `fx_world.rs` name targets by a typed id); `ffi_mesh.rs`'s `EeGfxFarmTerrain` (a `*mut c_void` context with fn
  pointers: a `&dyn` terrain trait at `effect_farm.rs`, `effect_rising.rs`, `effect_obj.rs`); the gobj layout
  (`EeGfxObjectLayout`'s `gobj_*` offsets: `Gobj`'s reads in `effect_reads.rs` could become row reads the same way);
  `raster_direct::scene`'s test thread-local (effect_batch.rs's tests).

### R4 dx7 lane, round 2: the rasterizer record, activation, render target, viewport (`r4-dx7`, 2026-12-16)

Base `46e4caab89`.

- The effect line's alpha test. The classic device drew the marching-order line under the scene's alpha test
  (`kCompareGreater`, on since start-up) with the effect's reference: `dbgraphics.csv` `marching_line` has
  `mAlphaReference` 50, i.e. 0.5. So the classic line ended where its alpha fell through 0.5, about 5/7 of the way
  along, and round 1's world2d line (no alpha test) drew the faint tail. `World2dLine` now carries the scene's
  alpha test (`SceneState::alpha_test`) and `alpha_tested` cuts the line at the bound (position, colour and uv
  interpolated) before the vertices are built; unit test `an_alpha_tested_line_keeps_only_the_part_that_passes`.
- `gRasterizer`'s two-pointer record: the repr(C) `CppRasterizer` / `GeRasterizerCxx` read by field offset is gone.
  The record is r4-ge's `RasterizerRecord { rust, dx7 }` (round 2's `GeStart`), without `repr(C)` or the unchecked
  `from_owner`: `ge/startup.rs` keeps the address it handed out (`TNL`), and `game_rasterizer(address)` returns
  the record only for that address (the GE host's `activate`, `rast.rs`, `app_direct_ops.rs`).
- `EeGeRasterizer::activate(&mut self)`: the GE host's `activate` no longer re-enters the GE rasterizer through a
  raw self to add screens; the DX7 plug-in's `activate_rasterizer` returns the screens it found and the GE side adds
  them (`RasterizerHost::activate -> (status, Vec<EeGeRastScreen>)`: the host wraps them as screen records and
  `add_screen` is gone).
- The render target: `begin_scene(&mut self, screen)` targets the screen's own secondary surface
  (`target_secondary`: release the old target, reference the new one), so no surface address comes from the
  caller and `set_render_target` (`unsafe`) is gone. The C++ entry asserts the address it is given is that surface.
- The game viewport: the byte-storage `gViewport` global (`viewport_ref`, `game_viewport_ref`, its `global_objects`
  entry) is a `GAME_VIEWPORT: RwLock<GeViewport>` in `rast.rs`; readers take a copy (`game_viewport()`), writers
  one closure (`update_game_viewport`). `set_world_camera` no longer takes the viewport; `RoCmd::VolumesVisible`
  and `rear_clipping` were inlined.
- The map terrain helpers (`terrain_of`, `terrain_of_mut`, `world_terrain`) left `rast.rs` for the map modules
  (`rts::map::terrain` / `terrain_mut`, `gamecpp::map::world_terrain`). They still borrow through the maps'
  transitional handles: that ends with the World-owns-state work, not here.
- `scrobj_replay.rs` (after r4-gx round 3): the untyped `impl ReplayGx` twin is gone; the typed GX surface methods
  trace as the driver's `gx_surface_*` did themselves, the fill and the copy through one `blt`. The golden
  digests (`golden_scrobj.txt`, sequences 1..300) are unchanged. Its 58 `unsafe` blocks are the calls into the
  screen and surface objects (`EeDx7Screen`, `EeDx7Surface`, the `EeDx7ObjOp` host): they go when r4-gx types those.
- After r4-gx round 4 and r4-ge round 2 (the coordinator's list):
  - the `Gx` trait's untyped `dd_*` / `device_*` calls are gone: `raster.rs` and `rastobj.rs` call
    `create_display`, `direct3d`, `create_device`, `begin_scene`, `clear_device`, ... with `GxDisplay`, `GxDevice`
    and `GxSurface`; the typed calls are required methods, RawGx's adapters went, and the recorder and the screen
    replay trace the typed calls under the old lines (`golden_raster.txt`, `golden_scrobj.txt` unchanged);
  - `ScreenState` holds `Option<GxDisplay>` / `Option<GxDevice>`; `EeDx7Screen` keeps a `GxDisplay` (no `dd`);
    `raster::show_scene` takes typed surfaces;
  - `EeDx7Surface`'s by-pointer wrappers (`clear`, `copy_to`, `copy_with_filter`, `allocated_size`, `attach`,
    `detach`, `destroy`) are gone; callers use `fill`, `blit_to`, `filter_to`, `size_in_bytes`, `attach_surface`,
    `detach_surface`, `delete`;
  - the rasterizer's objects, the surfaces' host calls and the game's glue (`rast.rs`, `mod.rs`, `db_media.rs`) go
    through `ScreenShell`, `SurfaceShell`, `Shared` and `TextureShell`; cppobj's `reference`, `release`,
    `reference_count`, `surface_logical_size` and `CppScreen` are deleted. `counted` and `plain` stay: the path
    objects (`EeFsPath`, through `mod.rs`'s `cppobj_counted`), the windows (`EeGeWin`: `rastobj.rs`, `surfobj.rs`,
    `gfxops_direct.rs`) and the texture managers have no typed shell yet.
- Counts (the same scan, 11 files + `ge/startup.rs`, `ge/rastobj.rs`, `46e4caab89` -> tip): `unsafe {` 100 -> 95,
  raw pointers 105 -> 74, `unsafe fn` 28 -> 23, `fn ee_` 3 -> 0, `repr(C)` 2 -> 0, lines 8406 -> 8382 (the tip
  includes the other lanes' rounds in these files). Census: `--ratchet origin/idiomatic-render`
  PASS (the `Vec<*mut c_void>` the first activate change added went with the screen records).
- Checks, on the final tip `6dade2d98e` (after merging r4-gx rounds 3 and 4, r4-gfx round 2 and r4-ge round 2):
  both builds link; `rust_build.py gate` PASS; census `--ratchet origin/idiomatic-render` PASS; oracle seed 2 PASS
  (106 digests, 4 without a golden); `gates.sh` GATES PASS (tour; ai-game PT 10570, units [5, 30, 30],
  `alive_computers [2, 3]`, `classic_lua` x2; lan-game PT 2838/2836). The two earlier tips of the round passed the
  same set. render_compare `core`: the round-1 baseline (`A-base`, in the base worktree) had been deleted in the
  disk clean-up, so run `20261216-134419-R5` was compared with round 1's final run `20261216-095028-B4` (itself 0%
  against `A-base` but the strip): 0% on every shot but the row-814 strip (x 0-241, 0.0202%), which takes one of
  two fixed contents per session (both appear within B4 and within each later run), so it is run-to-run and not
  this lane's. No core shot differs elsewhere, so none shows a
  marching line; the alpha cut is covered by its unit test only.
- Remaining: `scrobj_replay.rs`'s object calls (above); `ScreenState::screen` and the GE screen records' surface
  addresses (`GEScreen*` / `GESurface*` handles); typed shells for windows, texture managers and path objects
  (then `cppobj::counted` / `plain` go); the maps' handles behind `terrain_mut`.

### R4, lane r4-gx round 4: typed display and device calls, typed DX7 surface methods (2026-12-16, branch `r4-gx`)

Base `f56adbbcaf` (round 3 merged), then `origin/idiomatic-render` `0b06b44c33` (r4-gfx round 2) merged in.

- **The `Gx` trait's DirectDraw and device calls are typed.** `dx7/api.rs` adds:
  - `GxDisplay`, for a `GXDirectDraw` or its Direct3D interface;
  - `GxDevice`;
  - `DisplayModeRequest`.

  The ids are the same numbers as the old handles, made by one `gx_id!` macro that `GxSurface`'s shape follows.
  The typed methods return `Result<_, GxError>`: `create_display`, `release_display`, `direct3d`, `display_caps`,
  `available_video_memory`, `device_identifier`, `devices`, `create_device`, `release_device`, `begin_scene`,
  `end_scene`, `set_render_target`, `set_viewport`, `clear_device`, `display_modes`, `display_mode`,
  `set_display_mode`, `set_cooperative_level`, `test_cooperative_level`, `restore_all_surfaces`, `device_caps`,
  `texture_formats`.
  - Eight untyped calls had callers only in `screen.rs` and left the trait, as the surface calls did in round 3:
    `dd_enum_display_modes`, `dd_get_display_mode`, `dd_set_display_mode`, `dd_set_cooperative_level`,
    `dd_test_cooperative_level`, `dd_restore_all_surfaces`, `device_get_caps`, `device_enum_texture_formats`.
    The two recorders keep those bodies as inherent methods behind the typed ones, so the traces are unchanged.
  - The others keep typed defaults over the untyped calls, which `raster.rs` and `rastobj.rs` still make. `RawGx`
    implements the typed methods by id and keeps the untyped ones as one-line adapters.
- **`screen.rs` takes the display as a `GxDisplay` throughout.**
  - `capture` and `release` follow the cooperative-level calls' `Result`s. Each branch keeps its effects on the
    full-screen flag and the capture count.
  - `create_surface` takes a `GxDisplay`.
  - `EeDx7Screen::display()` gives the typed id of the `dd` field, which stays a handle while `rastobj.rs` reads it.
- **Typed `EeDx7Surface` methods.**
  - New methods: `fill` and `blit_to` (`&self`), `filter_to` (`&mut self`, target `Option<&mut Self>`),
    `size_in_bytes` (`&self`), `attach_surface(&mut self, other: &Self)`, `detach_surface(&mut self, index)` and
    `delete(self)`.
  - A surface's metrics are its own pixel size plus its owner's logical members. `Objects::surface_logical` reads
    only the `GESurface` record, so no method reads a surface it holds mutably through a second pointer.
  - The pointer functions (`clear`, `copy_to`, `copy_with_filter`, `allocated_size`, `attach`, `detach`, `destroy`)
    are now wrappers for `scrobj_replay.rs`, and its golden replay still matches bit for bit.
  - Every other caller moved: `ge/texobj_tex.rs`, ee_game's `rts/ge_direct.rs` (whose `surf_copy` is now safe) and
    `gamecpp/mod.rs`, `scrobj_tests.rs`, and `ee_dx7sf_destroy`.
- **Counts** (`origin/idiomatic-render` -> tip):
  - `ee_render`: unsafe 435 -> 435 (blocks 268 -> 268); untyped fns 117 -> 115; raw-pointer fns 207 -> 206; pointer
    casts 99 -> 97; pointer-type lines 576 -> 573; `fn ee_` 98 -> 98.
  - `ee_game`: unsafe blocks 51 -> 50.

  The new methods' audited blocks were offset by two redundant inner blocks in `unsafe fn`s and one merged block.
  The ratchet passes.
- **Left for r4-dx7** (callers only in `raster.rs`, `rastobj.rs` and `scrobj_replay.rs`):
  - The untyped `dd_create`, `dd_release`, `dd_query_interface`, `dd_get_caps`, `dd_get_available_vid_mem`,
    `dd_get_device_identifier`, `dd_enum_devices`, `dd_create_device`, `device_release`, `device_begin_scene`,
    `device_end_scene`, `device_set_render_target`, `device_set_viewport` and `device_clear`. After they move to the
    typed calls, these leave the trait, the two recorders and `RawGx`.
  - `EeDx7Surface::{clear, copy_to, copy_with_filter, allocated_size, attach, detach, destroy}`, used only by
    `scrobj_replay.rs` (and `attach` by `rastobj.rs`).
  - `ScreenState`'s `direct3d`/`device` and `EeDx7Screen::dd` as handles.
- **Checks** on tip `fdc042db29`:
  - both builds;
  - `rust_build.py gate` PASS (`build/r4-gate.log`);
  - 243 tests in `dx7`, `gx`, `ge` and `renderer::present` pass, with the golden replays unchanged;
  - oracle seed 2 identical, 7879 lines (`build/r4-oracle.log`);
  - render_compare `core` against `20261216-040956-base-14dd6eec2c` (`build/render_compare/r4gx-r4-vs-base`): all
    six sessions pass, and every shot is 0% except the known 0.0202% HUD strip, apart from `stone-volcano` at 1.43%.
    That is the rising volcano's known run-to-run difference: the same exe's rerun of `stone` matched exactly
    (`build/render_compare/r4gx-r4-vol`).
  - `gates.sh` GATES PASS on the tip's test exe (`build/r4-gates.log`):
    - tour PASS;
    - ai-game PT 10407, units [5, 30, 29], alive [2, 3], classic_lua x 2;
    - lan-game PT 2852/2855.
  - The adapter is WARP throughout.
- **Remaining:** `Objects` stays the one boundary to the C++ objects. Each method takes a `GESurface`, screen,
  window or name handle that only its caller can vouch for, and they are now called only from inside the typed
  methods and `ScreenRef`.

### R4 dx7 lane, round 3: the DX7 object host as a trait, the screens and surfaces as shells (`r4-dx7`, 2026-12-16)

Base: round 2's tip `ce013e50ad` merged with `origin/rust` (`e3ca04faf5`, then `0bbfe8822c`, `59593393fe` and
`dd53a38cd0`).

- The object host. `EeDx7ObjOp`, `EeDx7ObjHostFn`, the game's registered host (`set_game_obj_host`,
  `dx7_game_obj_host`) and the `Objects` wrapper are gone. A `DX7Screen` and a `DX7Surface` hold a
  `&'static dyn DxObjects`: `surface_new`, `surface_reference`, `surface_dereference`, `surface_gx`,
  `surface_allocated_size`, `surface_logical`, `push_attached`, `probe_window`, `window_os`, `window_delete`,
  `dispatch_events`. Nothing hands back a pointer to another surface's Rust object (`surface_object`, `object_of`
  and `sf` are gone; detach asks for the child's GX surface, the screen's chain for `push_attached`). The game's
  implementation is `GameObjects` (cppobj's `SurfaceShell`, game_hosts' `create_game_window` /
  `delete_game_window`); `cppobj::made::surface_make` / `screen_make` take no host and are safe.
- `EeDx7Screen`: `create` is safe and takes the name as `&str` (kept as a `String`: no `UString` copy through a
  host), `start(&mut self)`, `destroy(self)`, `capture` / `release(&mut self, ...)` (still `unsafe`: the window is
  a handle); the constructor's probe borrows the screen (`Probe { screen: &mut EeDx7Screen }`) instead of
  re-reading a raw pointer per call; `monitor` (always null) is gone. `EeDx7Surface::create` returns the value.
- The game's screen name: the game's host answered `NameNew` with null, so `dx7_screen_info` (the settings'
  video-card box) read an empty name. It now reads the display's description, as the original did. No
  `render_compare` set shows the settings screens.
- `scrobj_replay.rs` owns its objects by number: a surface's handle is its serial (`without_provenance_mut`, never
  followed), its `EeDx7Surface` sits in the replay's map and is taken out for a call on it (`with_object`,
  `with_pair`), windows and screens are numbers too. The `UString copy` / `dtor` lines the host printed are traced
  at the replay's call sites. `unsafe {` 58 -> 2 (the `capture` / `release` calls); `golden_scrobj.txt` and
  `golden_raster.txt` unchanged. `scrobj_tests.rs` the same way (`unsafe {` 59 -> 4).
- Item 2, the screens and surfaces: `ScreenState::screen` is `Option<ScreenShell>`; the GE screen record's `screen`
  is a `ScreenShell` and its `primary_surface`, `secondary_surface`, `render_target` are `Option<SurfaceShell>`.
  `EnumerationHost` names its screen type (`type Screen`: the tests keep numbers, the game a `ScreenShell`);
  `screen_make` returns the shell and `screen_free` takes it. The DX7 rasterizer's screen calls and its record's
  surface calls are safe; the activation's surface handles (`RasterHost` still passes `H`, as its golden fakes
  do) become shells at one checked boundary (`made`). ee_game's `rast.rs` accessors answer the shells, so
  `with_display` and `raster_create_surface` no longer rebuild a screen from its address
  (`ge_direct::screen_create_surface` and `db_media::surface_size` are gone).
- Item 3, the map terrain: not changed (the owner's correction: no ee_sim restructuring now). The World already
  owns the maps (`World::maps: Vec<Box<Map>>`, `map_by_handle`), so terrain needs no new owner: the unchecked
  part is that `rts::map::{map, map_mut, terrain, terrain_mut}` and `gamecpp::map::world_terrain` turn the
  transitional handle (the `Box<Map>` address) back into a reference without asking the World. Retiring them takes
  `&World` / `&mut World` at their 43 call sites in ee_game (the render-side readers through a published read, the
  editor's writers through the world update), then `map_by_handle(_mut)` or `map()`.
- Cross-lane edits (minimal, signature changes): `ge/cppobj.rs` (`surface_make`, `screen_make`, `screen_free`,
  `SurfaceShell::{handle, logical_members}`, `ScreenShell::handle`), `ge/game_hosts.rs` (the op host removed),
  `ge/rastobj.rs` and `ge/rastobj_tests.rs` (the record's typed fields; test fakes through `fake_screen` /
  `fake_surface`); ee_game `gfxops_direct.rs`, `rast.rs`, `rts/ge_direct.rs`, `db_media.rs`, `mod.rs`,
  `render_to.rs`, `startup.rs`, `won_glue.rs` (callers of the typed accessors).
- Counts (dx7 `surfobj`, `scrobj`, `scrobj_replay`, `scrobj_tests`, `rastobj`, `state`, `raster`, ge `cppobj`,
  `rastobj`, `game_hosts`; `ce013e50ad` -> tip): `unsafe {` 175 -> 55, `unsafe fn` 88 -> 81, `*mut c_void`
  57 -> 38, `isize` 40 -> 7. Census `--ratchet origin/rust` PASS.
- Checks, on `e496900817` (+ `87bc0dfb88`, the tests' `c_void` import), after merging `origin/rust` `bcb3b103fa`:
  both builds link; `rust_build.py gate` PASS (on `87bc0dfb88`; the first run hit the import the merge had put
  under `cfg(not(test))`); census `--ratchet origin/rust` PASS; oracle seed 2 PASS (106 digests, 4 without a
  golden); `gates.sh` GATES PASS (tour; ai-game PT 9918, units [5, 28, 28], `alive_computers [2, 3]`,
  `classic_lua` x2; lan-game PT 3515/3526). render_compare `core` run `20261216-205132-R8` against round 2's
  `20261216-134419-R5`: 0% on every shot but the known row-814 strip (x 0-241, 0.0202%). An earlier run under
  heavy load (three lanes' gates at once) stopped at `stone-home-near.again: no frame presented within 15 s`; the
  rerun presented every frame.
- Remaining: `RasterHost`'s surfaces are still `H` (its golden fakes number them, and `activate_screen` passes a
  failed creation's null on as the original did): an associated surface type with `Option` needs the golden's
  null cases spelled out first; the window and texture-manager handles (`GEWindow`, the record's `window` and
  `texture`, `join_texture_manager`) wait for r4-ge's shells; `EeDx7Surface::attached` / `owner` / `parent` and
  the `DxObjects` handles are `H` (the trait's methods are `unsafe` for that); the terrain handles (above).

### R4 idiomatic gfx lane, round 3: goal markers, farm terrain, graphic records, the effect manager (`r4-gfx`, 2026-12-16)

- Goal markers: the effect manager owns its `EeGfxGoalMarkers` by value and runs them by `&mut` (`update_in`,
  `clear_in`). `ee_gfx_goals_new/free/update` are deleted. A goal step's target is a `UnitId`, not a
  `*mut c_void`. The host's `target` and `ground` are typed functions (`effect_host::goal_target`, `goal_ground`).
  The goal location answers an `Option<Ge3DPoint>`.
- Farm terrain: `EeGfxFarmTerrain` (a context plus fn pointers) is deleted. The farm, rising and object effects
  take a `&dyn FarmTerrain`: `FarmWorldTerrain` in the game, `FlatTerrain` in the tests.
- Graphic objects: `EeGfxObjectLayout`'s `gobj_*` offsets are gone.
  - `Gobj` reads the typed `EeGameGraphicObject` record its handle names: models, textures, shadow, points, tags
    and fields. `group_color` reads the record's tags.
  - These are typed record reads, not locked row reads. The render queue and the closure-context hosts that read
    them have no library session to lock a row through, and passing one to the ~45 call sites was out of
    proportion.
- Batch recorder: the test build's thread-local `SceneState` in `raster_direct::scene` is gone. The recorder's test
  log carries its own scene state, and the test build's `scene` is unreachable, like `with_live`.
- Effect manager:
  - `EeGfxEffectManager` keeps its store and markers in `RefCell`s, because effects create and destroy effects
    while the manager runs them. Every call takes `&self`.
  - The raw-pointer `ee_gfx_manager_*` calls (new, free, create, find, destroy, first/next, count, clear, repair,
    load, save, update, replace_unit, elevation_changed) are methods.
  - The game's slot is a typed `Option<Box<EeGfxEffectManager>>` behind one accessor, `fx_world::manager_in`.
  - The manager world's `current` returns an `Option<&EeGfxEffectManager>`.
  - `fx_world`'s one-variant command dispatcher is gone.
- Remaining:
  - The effects themselves are still `EffectPtr` raw pointers with `ee_gfx_effect_*` calls (effect_obj.rs,
    ffi_effect.rs).
  - The gameops `Eff*` entries still pass handles as `*mut u32`.
- Merged onto rust's effects arena (2026-12-16): rust's `EffectId` arena, `effect_common`/`manager_obj` names,
  storm ownership and `register_*_world` setters are the base (this lane's `set_world` is dropped). This lane's
  manager by `&self`, typed manager slot, goal markers by value, `FarmTerrain` object, typed `Gobj` records and the
  recorder's own test scene state are re-applied on top. The effects area stays with this lane (the other machine
  left render).


### R4 lane r4-ge, round 3: the sim's geometry by its own name, one counted type, typed slots (2026-12-16)

Base: origin/rust, merged as it moved, last at bcb3b103fa.

Done:
- `ge::physical` and `ge::model_store` were re-exports of `ee_sim::geom::{visibility, model_store}`. Their callers
  name ee_sim directly and both re-exports are deleted. The callers are render_object, eemodel_gate, model_cache,
  openformats find/import, and renderer gltf_mesh/model_tests.
- The visible-terrain golden (`ge/golden_visible.{rs,txt}`) is now `renderer/terrain_visible_golden.{rs,txt}`, with
  the CRLF golden byte-identical. It stays in ee_render because most of its cases test `renderer::terrain_visible`,
  and ee_sim cannot reach that.
- `placed_pixel_size`/`volumes_pixel_size` (and their projection helpers) moved from `ge/rastobj.rs` to
  `ee_sim::geom::visibility`. They are pure geometry over ee_sim's `ModelInfo` and viewport, and siblings of
  `frame_visible`/`model_visible`/`volumes_visible`. The move is small and self-contained. The picker calls them
  there.
- `cppobj`: `CppCounted` is one `Arc`-held object, without `repr(C)`. It holds a kind (borrowed, texture, surface),
  the Rust object and the surface's logical shift, and drops by kind. `CppSurface` is gone, and so are the free
  `counted`/`kind_of`/`reference`/`release`/`reference_count`. Their callers use `Shared`, `TextureShell` and
  `SurfaceShell` methods.
- `cppobj::plain` is gone. A generic `Slot<T>` reads a `T*` slot; `WindowShell` (the GE window) and `ManagerShell`
  (the texture manager) are aliases of it. The callers are dx7 rastobj/surfobj, gfxops_direct, app_direct_ops,
  scenario_host and texobj_tex. `gamecpp` reads `gGameWindow` through one `game_window()`.
- Merged with r4-dx7 round 3 (f134e28225): its `DxObjects` trait and typed shells sit on the one counted type.
  `SurfaceShell::handle` is the `Shared` handle; `logical_members` is `(0, 0, shift)` (nothing sets a logical width or
  height); `surface_make` stays safe, adopting the new surface into the counted object; dx7's `window_os`,
  `join_texture_manager` and `window_origin` read the `WindowShell`/`ManagerShell` slots.
- Paths: the texture manager host takes rust's `SharedPath` (304ceff780). This round's own path handle was dropped
  in the merge.

Census over the lane's files, origin/rust bcb3b103fa -> this round:

| Form | Before | After |
|---|---|---|
| `unsafe` blocks | 63 | 62 |
| `unsafe fn` | 39 | 34 |
| raw-pointer uses | 188 | 182 |
| `fn ee_` | 29 | 29 |
| `repr(C)` | 10 | 8 |

`unsafe_census.py --ratchet origin/rust`: PASS.

### R4 lane r4-ge, round 4: GE's `unsafe fn`s (2026-12-17)

Base: r4-ge round 3 (8b64240dc2), merged with origin/rust d217ddc91e. The `CppScreen` alias was already gone on rust.

Done:
- The rasterizer owns its name as a `UString`. Before, its host copied and freed a `UString*` (`name_new`/`name_delete`).
  With that gone, `gamecpp`'s `ustring_bytes` and every cppobj string helper had no caller left, and are deleted:
  `owned::*`, `str_*`, `wstr_*`, `USTRING_SIZE` and the tests' string makers.
- Textures:
  - `EeGeTexture::destroy` takes the texture by value.
  - `Promote` and `Dereference` run on `TextureHandles`, the handles and flags copied out of the texture
    (`EeGeTexture::handles`). The manager may write or free the texture, so no borrow of it is held across the call.
- `CppCounted::make(kind, rust)` builds the `Arc`, hands its handle to the Rust object's maker, and returns a `Shared`.
  `adopt` is gone. The texture maker keeps its typed shell, so `texture_make_on_surface` (now taking a `SurfaceShell`)
  needs no `from_handle`.
- Two makers and a wrapper:
  - `create_game_window` takes its out slot by reference and is safe.
  - `probe_new_window` is a safe fn; it coerces to the DX7 screen's `unsafe fn` callback type.
  - `game_hosts::new_dx7_rasterizer` is gone: the T&L record calls `EeDx7Rasterizer::create`.

Left, with reasons:
- The five `from_handle`s (`Shared`, `TextureShell`, `SurfaceShell`, `Slot`, `ScreenShell`) are the audited entry
  from an address.
- `made::screen_free` and `game_hosts::delete_game_window` free an object named by a copyable handle.
- `dx7_window_error` reads a C string. It would go if dx7's `EeDx7WindowErrorFn` took a `&str` (r4-dx7's file).

Census over the lane's files, round 3's tip -> this round:

| Form | Before | After |
|---|---|---|
| `unsafe` blocks | 64 | 56 |
| `unsafe fn` | 31 | 8 |
| raw-pointer uses | 159 | 144 |
| lines | 10530 | 10199 |

`unsafe_census.py --ratchet origin/rust`: PASS.

### R4 idiomatic gfx lane, round 4: effect methods, hooks by reference, typed regions, typed effect entries (`r4-gfx`, 2026-12-17)

- World hooks by reference:
  - The effect world's hooks take no `c_void` context.
  - Points pass as `&Ge3DPoint`, and answers come back as return values: the weapon point is `(Ge3DPoint, bool)`,
    the wall gate posts are `Option<(Ge3DPoint, Ge3DPoint)>`, the wall piece is `Option<f32>`, the farm drop site
    is `Option<(i32, i32)>`, and the ground point is a value.
  - The hosts' `context`, `terrain_z`, `space_tile`, `particle_ground` and `draw_blood` fields are gone.
- Region tables: the map's `effect_regions` is an `Option<EffectRegionsId>` (a `NonZeroU32`), made and freed by
  `EffectRegions::create` and `EffectRegions::free`.
- Effect entries:
  - `fx_world::create(graphic, EffectSite)` returns `Made { result, handle: Option<u32> }`. `EffectSite` is one of
    Unit, BetweenUnits, UnitToPoint, Placed or Weather.
  - `fx_world::destroy`, `find` and `set_local` take typed values.
  - The gameops `Eff*` slot entries, their test stubs and every `*mut u32` handle out-pointer are gone.
- Methods:
  - Every `ee_gfx_effect_*` call on an effect is an `EffectId` method (`new`, `new_loaded`, `begin`, `attach`,
    `reference`, `release`, `load`, `save`, `repair`, `set_up`, ...).
  - `base_queue` and the storm, rain and ambient entries are `EeGfxEffectRecord` methods.
  - The decal entries are `EeGfxDecalHost::impact` and `EeGfxDecalHost::track`.
  - The layout registers with `EeGfxObjectLayout::install`, and the particle ground is
    `EeGfxParticleGround::terrain()`.
  - The queue and sweep functions drop their C prefix.
  - No `fn ee_gfx_*` is left in `gfx/effect_*`.
- Remaining:
  - The region tables are still a static slot table keyed by the id.
  - Unit and graphic-effect handles are still plain `u64`/`usize`.

### R4 idiomatic gfx lane, round 5 (first slices): effect_common's contexts, the tiles' unsafe, the last C names (`r4-gfx`, 2026-12-17)

- effect_common: the smoke and emitter hosts had no users, so they are deleted along with their `c_void`
  contexts. effect_common has no `c_void` left.
- Weather tiles:
  - `EeGfxEffectArgs<'a>` borrows its weather tiles as `&'a [[i32; 2]]` instead of a raw pointer and a count.
  - effect_ctor's `from_raw_parts`, its one `unsafe`, is gone.
- gfx outside the effects:
  - Graphic object media load and unload are the `GraphicMedia::load_media` and `unload_media` methods.
  - effect_obj calls effect_batch directly, and `ffi.rs` is deleted.
  - The unused `unsafe` `ee_gfx_tags_find` is deleted.
  - No `fn ee_` is left in gfx outside the tests.
- Not done (reported):
  - `Gobj::record`'s `unsafe` (effect_reads): a handle is the exposed address of its graphic row's record.
    Removing it means reading through `GraphicLibrary::lookup` (a lock per read on the draw path). It also
    means replacing the `&'static` returns (`fields`, `tags`) with closures, across about 20 ee_game draw
    callers.
  - `REGION_TABLES`: the natural owner is the map record in ee_sim. ee_sim cannot name the ee_render table type,
    so ownership there needs more than a field-type change: a type-erased slot, its accessors, and a downcast.
    The effect manager could own it instead, but the map makes its regions before the game's manager exists.

### R4, lane r4-gx round 5: GX's window as a GameWindow, the swap chain over the window (2026-12-16, branch `r4-gx`)

Base `origin/rust` `e3ca04faf5`, with `origin/rust` merged on the way, last at `3fc06734fc`.

- **A surface's logical members: dropped at the last merge.** This round moved them from `cppobj::CppSurface` into
  `EeDx7Surface`. r4-dx7's round 3 then replaced `Objects` with the `DxObjects` trait, whose `surface_logical` reads
  the shell on purpose (a method holding the surface mutably may ask). The merge takes r4-dx7's `surfobj.rs`,
  `scrobj_replay.rs` and `scrobj_tests.rs` and origin's `cppobj.rs` whole, so the logical members stay in the shell.
- **GX keeps the game window as ee_base's `GameWindow`:**
  - the display object's and the primary surface's `window`;
  - `set_cooperative_level` in the `Gx` trait, the gx ffi, DX7 `capture`/`release` and `DxObjects::window_os`;
  - `CreateAWindow`'s `WindowCalls`;
  - the presenter's swap-chain key;
  - ee_game's POSIX smoke test.

  The recorder and replay traces print the same numbers.

  The number form is left only where ge's `GEWindow` constructor (`game_hosts.rs`) takes it, and in
  `smallobj::GameWindow::window`.
- **The swap chain holds its window.**
  - ee_base's `GameWindow::surface_window` gives a `SurfaceWindow`: ee_base's typed `NativeWindow` (from
    `f8d86ee96a`), read on the event thread when the window is made, together with the winit window's `Arc`. The
    snapshot keeps only a `Weak`.
  - The presenter keeps the `SurfaceWindow` in the swap chain beside the surface it made from those handles, so the
    window cannot close under its swap chain. Before, that rested on the game releasing the primary first.
  - The first version gave wgpu the window itself for its safe `create_surface`. That failed on Windows: winit
    hands out a Win32 window's handles only on the event thread, and the graphics thread got none, so nothing was
    presented (render_compare: "the window capture is blank"). The handles are read on the event thread again, and
    `create_surface_unsafe` stays.
  - `GameWindow::client_size` and `surface_window` answer for that window only: 0 x 0 and `None` for a stale
    handle.
- **Census items in `gx/` and `renderer/`:**
  - `Surface` and `System` are `Send` without the two `unsafe impl`s now that no raw window pointer is in them.
  - Lock answers `LockedMemory` instead of a `GxSurfaceDesc` with `lpSurface`, so `GxSurfaceDesc` has no pointer and
    derives `Default`.
  - The test-only `PlatFontTarget` is gone.
  - The `EE_GX_STDERR` redirect is ee_base's `plat_core::message::redirect_stderr`, over a std `File`. The
    `CreateFileA`/`open` externs and their C types are gone, and the unused `system_version` is dropped.
- **Counts** (`origin/rust` `46818febdb`, the render batch -> tip):
  - `ee_render`: unsafe blocks 80 -> 78, `unsafe impl` 2 -> 0, extern blocks 1 -> 0, the word `unsafe` 156 -> 152;
    raw-pointer fns 41 -> 29, C types 163 -> 138, untyped fns 113 -> 112, int dispatch 65 -> 64.
  - `ee_base`: unchanged (unsafe 39; the redirect's block is offset by `GetVersion`'s).
- **Checks** (tip `241bb10073`; per the owner's lane rule, the Rust gate and the ratchet only):
  - `rust_build.py gate` PASS through the shared gate queue (`build/r5-gate10.log`). Earlier attempts died of
    rustc out-of-memory and `STATUS_STACK_BUFFER_OVERRUN` under six lanes' load: load, not the code.
  - `unsafe_census.py --ratchet origin/rust` PASS.
  - Before the last two merges, tip `a7d8be366a` also passed both game builds (0/0), oracle seed 2 (identical,
    7,879 lines) and `gates.sh` (tour; ai-game time-cap, `alive_computers [2, 3]`; lan-game; `build/r5-gates.log`).
  - render_compare `core` on `a7d8be366a`: `stone-home-mid` 74.66% (a camera framing difference) and `revealed`
    "no frame presented" with GX read-back timeouts. A control run of r4-ge's exe on `revealed` under the same load
    did not reach the main menu. Left for the coordinator's batch run.
- **Remaining:**
  - The attached surfaces are counted `GESurface` shells reached through `DxObjects` handles. Single ownership
    there needs the counted shell (`cppobj::CppCounted`, r4-ge's) to become a Rust `Rc`, so that a surface can hold
    its children directly.
  - The screen's `ScreenRef::surface` is the same boundary.
  - In ge (r4-ge's): `smallobj::GameWindow::window` (a `*mut c_void` holding the number), its `Platform` taking
    `usize`, the `GEWindow` holder `Box<*mut GameWindow>` (`game_hosts.rs`, `probe_new_window`, `WindowDelete`),
    and `EeDx7NewWindowFn`'s `*mut c_void` window, which could all be `GameWindow` and a plain `Box`.
  - The statics in `gx/` and `renderer/` are the renderer's one system (`SYSTEM`), the display settings, the device
    lock and the `log` crate's logger, all `OnceLock`/`Mutex`/`AtomicBool`, with no `static mut`.

### R4, lane r4-gx round 6: typed GX backend calls, and step (a) of the graphics system without a global (2026-12-17, branch `r4-gx`)

Base: the round 5 tip merged with batch 4 (`render-batch` `412e6e31f0`), at `f9ba1400bf`.

- **The blit sampler is a `BlitFilter`.**
  - Every sampler GX makes is a blit's: clamped to the edge, one level, by point or linearly.
  - The packed `GXSamplerKey` `u32` (Direct3D's address, filter and MIP states), its C++ golden
    (`golden_samplers.txt`) and the `GXT*` constants are replaced by `keys::BlitFilter`. It keys the samplers and
    the bind groups, and makes its own `wgpu::SamplerDescriptor`, unchanged from the key's.
  - GX's copy of the texture filtering setting only reached that key, where a blit's missing MIP levels made it a
    no-op. It is gone, with ee_game's `preferences.rs` call that set it. The 3D passes read the preference directly
    (`TerrainSampler::for_settings`).
- **The backend's sizes and kinds are typed.**
  - `create_texture` takes a `TextureDesc`: a `TexSize` and a `TextureKind` (colour with its MIP levels, or
    depth). It replaces width, height, levels and an `is_z` flag.
  - `upload_level`, `read_texture` and `BlitDraw` carry a `TexSize`.
  - A depth texture is made with one level. The game's one Z surface (the dx7 screen's Z buffer) asks for none.
- **The display object's mode is a `DisplayMode`.** It describes itself for `EnumDisplayModes`/`GetDisplayMode`, and
  `dd_set_display_mode` takes it.
- **The CPU blit works over a `PixelLayout`.**
  - A surface's pitch, size and format are its `PixelLayout`, which finds and reads a pixel.
  - `cpu_blt` takes a `CpuTarget` beside the source's `CpuView`, without `too_many_arguments`.
  - The C++ `CPUBlt` golden is unchanged.
- **Step (a) of "Design note: the graphics system without a global"** (r4-dx7's note; the owner decides (b) to (d)):
  - `System` holds the renderer, the display and the presenter as plain fields behind a `parking_lot::Mutex`. The
    `RefCell`s and the `ReentrantMutex` are gone.
  - `present`, `draw_into_frame`, `device_begin_scene` and a primary's release borrow the fields they need from the
    one guard.
  - The lock was re-entered in one place: the test capture hook read the frame back through `gx::ffi::read_frame`,
    which locked again inside a present. The hook now gets a `PresentedFrame` that reads itself back with the display
    the present holds (`Gx::read_frame`). ee_game's fixture calls `frame.read()`.
  - The other renderer closures were checked: the `scene`/`with_live`/`media` closures, the model loads and the iced
    overlay touch only the renderer or wgpu. A nesting across fields was all the old lock allowed: a nested borrow of
    the same field already panicked on its `RefCell`.
  - Locking twice on one thread now panics with a message instead of deadlocking.
- **Counts** (ee_render, `render-batch` `412e6e31f0` -> `f9ba1400bf`, the GX slice):
  - unsafe blocks 45 -> 43, `unsafe impl` 2 -> 0, extern blocks 1 -> 0, the word `unsafe` 54 -> 50;
  - untyped fns 110 -> 95, int dispatch 64 -> 63, raw-pointer fns 23 -> 11, C types 98 -> 73.
- **Where the rest lies:**
  - No int dispatch is left in `gx/` or `renderer/`: the crate's are r4-gfx's effects.
  - `gx/` has no C type but a comment's. The rest are ge's, gfx's and dx7's. The renderer's terrain keeps
    `c_long`/`c_ulong` on purpose (the original's `unsigned long` quirks).
  - The 8 untyped fns left in `gx/` are natural APIs: a rectangle's and a pixel format's constructors,
    `write_pixel(x, y, pixel)`, the stats line and a test helper.
- **Checks:** per slice, the Rust gate through the shared queue and the ratchet (`build/r6-gate*.log`).

### R4 lane r4-ge, round 5: Rust names, no stray `repr(C)`, typed handles for files, windows, rasterizers and the checksum (2026-12-17)

Base: round 4 (c94584dc4b), merged with origin/rust and with r4-dx7's rounds 5 and 6 (3f1b748135, 2b03b93ede).

Done:
- Names:
  - The last 29 `fn ee_` in the lane's files have Rust names: db_media's tables, utilities and preferences.
  - Their callers changed in gamecpp, preload, test_fixture and screens.
- `repr(C)` removed where nothing crosses a C or GPU layout:
  - db_media's five records, `EeGamecppVideoMode` and `EeGeSurfaceDescription`;
  - dx7 `api.rs`'s layout-pin block.
  
  `InfluenceTableObj` keeps its `repr(C)` (the coordinator's call).
- Texture manager host:
  - `ManagerHost::Lock` and `ManagerHost::File` are associated types: the game's `ReentrantMutex` and `PngTexture`, or
    the Mock's numbers.
  - A `TextureFile` trait gives the loader a file's info and frames as slices.
  - `find_file` returns `Result<File, FindError>`. `ReloadTexture` keeps its file-system codes (3, 9) from the
    error's kind, so `FindError::status()` went (r4-dx7).
  - The pack is the manager's (r4-dx7).
- Textures:
  - `texture_make` and `texture_make_on_surface` return a `TextureShell`.
  - The rasterizer's drawing lock is gone. Nothing took it.
- Windows:
  - A `GEWindow*` is its boxed `GameWindow`, not a slot holding a pointer to one.
  - `WindowShell::get()` gives `&mut GameWindow`, and `handle()` gives the address for the delete.
  - `dx7_window_error` went with r4-dx7's `EeDx7WindowErrorFn(&str)`.
- Rasterizers:
  - `RasterizerId(NonZeroUsize)`, the address of a start-up record, is what the rasterizer list, `active` and
    `set_active` hold.
  - `list::rasterizer` is gone.
  - The `gRasterizer` global is now `gamecpp::rast::current()` / `select()`.
- The world checksum passes `&mut ErrorChecksum`: `world_checksum`, `report_load_failure` (`Option<&ErrorChecksum>`),
  `RTSWorld::GetChecksum`. The player's part is a closure, so the seam calls and the `ESChecksum**` cast went.
- The pick functions take references: `point_tile_xy`, `point_unit_or_tile`, `order_at_cursor`, `make_click_effect`.

Census over the lane's files, round 4's tip -> this round:

| Form | Before | After |
|---|---|---|
| `unsafe` blocks | 56 | 51 |
| `unsafe fn` | 8 | 7 |
| raw-pointer uses | 144 | 92 |
| `fn ee_` | 29 | 0 |
| `repr(C)` | 8 | 1 |

`unsafe_census.py --ratchet origin/rust`: PASS. One more unsafe block went from `rts/world.rs`, outside the lane's
files.

### Design note: the graphics system without a global (proposal, lane r4-dx7 with r4-gx, 2026-12-17)

Not started; for the owner's decision. Today `renderer/system.rs` keeps
`static SYSTEM: OnceLock<ReentrantMutex<System>>`. `System` holds `renderer`, `display` (GX) and `presenter`, each in
a `RefCell`. The lock exists because entry points reach it with no context. It is re-entrant because the present is
reached from inside a display call, so the presenter is borrowed while the display already is. Every GX call through
`RawGx` takes the lock in `gx/ffi.rs`.

**What owns it.**
- One plain `Graphics { renderer: Renderer, display: Display, presenter: Presenter }`, with no lock and no `RefCell`.
- It is owned by the graphics thread's frame driver (`rts/graphics.rs`: `render`, `handle_message`, the iced lobby
  frame) as an `Option<Graphics>`.
- It is made when the display starts (`dd_create`). It is `None` in headless ee-sim, which replaces
  `with_initialized_renderer` returning `None`.
- `with_active_renderer` becomes `graphics.as_mut().filter(|g| g.display.active())`.
- It never leaves the graphics thread, so it needs no `Send` (the `unsafe impl Send for System` is already gone in
  r4-gx 0225a90fd6, batch 4: no raw window pointer is left). AppKit swap chains must be made on that thread anyway.
- Two things stay outside it:
  - `gx::ffi::settings()`, an `Arc<DisplaySettings>` of atomics that the UI thread writes. It is handed to `Graphics`
    at construction and to the settings code, and is not a global.
  - The test capture hook (`set_capture_hook`), which becomes a field of the `Presenter` set at construction.

**How the frame passes it.**
- `rts::graphics::render(c, graphics, ..)` gets `&mut Graphics`. `frame::begin`, `run_pass`, `flush_world2d`,
  `draw_pointer`, `overlay` and `end` take `&mut Graphics` instead of calling `with_renderer` and `draw_into_frame`.
- The render objects' draws (`c.render_scene` → `ro_models`, `ro_views`, `rast`, `render_object`) get
  `&mut Renderer`.
- Re-entrancy goes through split borrows:
  - `present(display: &mut Display, presenter: &mut Presenter, request)` is a free fn over disjoint fields.
  - `draw_into_frame` becomes `display.gx.draw_into_frame(|t| draw(&mut renderer, t))`.
  - The presenter's `forget(window)` is an explicit call where the primary is released, not a hook.
- GX: `RawGx` becomes `RawGx<'a> { display: &'a mut Display, presenter: &'a mut Presenter }`.
  - It is built where a dx7 screen or rasterizer call starts. The dx7 objects are already generic over `G: Gx`, so
    they only need a `&mut G` parameter in place of the unit `RawGx`.
  - `gx/ffi`'s `with`/`with_gx` go away, and each `dd_*`/`surface_*` fn becomes a `Display` method.

**Call sites today** (non-test; `lock`, `with_renderer`, `with_active_renderer`, `with_initialized_renderer`,
`draw_into_frame`, `draw_overlay`, `present`, `set_capture_hook`, `log_line`):

| crate | module | sites |
|---|---|---|
| ee_game (61) | `gamecpp/ro_models.rs` | 32 |
| | `rts/frame.rs` | 14 |
| | `gamecpp/ro_views.rs` | 10 |
| | `gamecpp/rast.rs` | 2 |
| | `gamecpp/render_object.rs`, `preferences.rs`, `gfxops_direct.rs` | 1 each |
| ee_render (15) | `gx/ffi.rs` (every GX call, the present, the capture hook) | 7 |
| | `renderer/system.rs` (internal) | 2 |
| | `model_cache.rs` | 2 |
| | `gfx/raster_direct.rs` | 2 |
| | `openformats/find.rs`, `dx7/rastobj.rs` | 1 each |

**The real blockers** are the callers with no frame to take `Graphics` from. Each needs its caller given a context
first, or the work queued for the frame:
- `model_cache.rs`:
  - `Node::drop` unregisters a model's renderer entries whenever the last reference drops, from any thread.
  - The model load registers a static entry.
  - Option: queue the ids and registrations in the cache and drain them at `frame::begin`.
- `openformats/find.rs`: the texture-load preload, reached from loads off the frame. The same queue works.
- `gamecpp/preferences.rs` `render_stats`, a settings apply: put it in `DisplaySettings`, or apply it at frame start.
- `gamecpp/gfxops_direct.rs` `rast_light` and `render_object.rs`'s light clear: scene lights that the sim's effects
  set. Move them into the render snapshot (`rts/render_objects.rs`) that the frame reads.
- `gamecpp/map.rs` `map_destroy` → `frame::clear_dynamic_meshes`, on the sim side at map teardown: set a flag the
  frame drains.
- `dx7/rastobj.rs` `deactivate`, a mode switch: the dx7 rasterizer gets `&mut Graphics` from the screen call that
  deactivates it.

**Staging** (each step is one merge with no change to the look or the sim; the global stays as a shim until (d)):
- (a) r4-gx: `present` over split fields, so the presenter and display borrows no longer nest. Then the
  `ReentrantMutex` becomes a plain `Mutex` and the `RefCell`s are dropped inside the still-global `System`.
- (b) r4-gx and r4-dx7: `RawGx<'a>` carries `&mut Display` and `&mut Presenter`.
  - r4-gx turns `gx/ffi`'s functions into `Display` methods.
  - r4-dx7 threads the `&mut G` through the screen and rasterizer methods (they are generic already).
  - `system::lock()` stays a thin shim for the callers above.
- (c) gfx and ee_game's render glue:
  - the blockers' queues and flags first (model cache, preload, lights, map teardown, stats);
  - then `rts/graphics.rs` owns `Option<Graphics>`;
  - then `&mut Renderer` is passed down `frame`, `ro_models`, `ro_views` and `rast`.
- (d) delete the `OnceLock`, `lock()` and the `with_*` entry points; `gx::ffi`'s re-exports of them go too.

Risk: the iced overlay (`frame::overlay` from `iced_ui::runtime`) and the minimap poll run inside `draw_frame` on the
graphics thread, so they get `&mut Graphics` from `render`. They are not blockers, but `iced_ui` signatures change in
(c).

### R4 idiomatic gfx lane, round 5 (more slices): typed graphic effects, the out-params (`r4-gfx`, 2026-12-17)

- `GraphicEffectId(NonZeroUsize)` in `gfx::effect_reads` replaces the plain `usize` graphic-effect handles inside
  the effects. It is used in the effect head, the decals' linked variants, the sweep and goal arguments, and the
  damaged-tick hook. `None` is the original's 0. `from_handle` and `handle` sit only at the record and C edges.
- The 13 out-params in gfx outside the effects are return values or methods now:
  - The goal marker's `target` hook returns `(UnitId, Ge3DPoint)`.
  - `PickModels::intersects` returns `Option<f32>`, the hit's distance.
  - The mouse's smallest moves (`sMinXValue`, `sMinYValue`) are a `SmallestMove`. It goes into `update_move` and
    `MouseSignals::move_by` and comes back updated in `EeGfxMouseMove::smallest`.
  - `unit_opacity_from_facts` returns a `UnitOpacity { opacity, translucent }`.
  - The sway clock is a `SwayClock` with a `tick(now)` method.
  - The volcano's dropped colors are counted from the `Option` lookups.
  - The effect manager capture hashes with a small `Fnv` value.
- Remaining:
  - Unit handles inside the effect arguments, head and hooks are still `u64`; they are to become ee_sim's
    `UnitId`.
  - ee_game's `unit_opacity` wrapper still writes into its caller's field.

### R4 idiomatic gfx lane, round 5 (unit slots): an effect's units as one typed slot (`r4-gfx`, 2026-12-17)

- `EffectUnitSlot { Empty, Saved(u32), Held { handle: NonZeroU64, id: Option<UnitId> } }` in `gfx::effect_obj`
  holds each of an effect's units: the attached unit, the tracer beam's target and the marching line's two ends.
  - It replaces each raw `u64` beside its `Option<UnitId>`, the shared `unit_is_saved_id` flag and the
    `NO_TARGET_SAVED` sentinel. A saved "none" is `Saved(u32::MAX)`.
  - `Load` writes `Saved`, and `RepairPointers` turns it into `Held` (or `Empty`). Release, replace and save
    match on the slot.
- The damaged tick takes the unit's `Option<UnitId>`. These read-only fx hooks look the unit up by its id:
  - farm variant and farm doppelganger, both kinds;
  - farm opacity;
  - area effects;
  - icons selected.
- ee_game's `unit_opacity` (gamecpp) returns its `UnitOpacity`; the fill writes the opacity itself.
- Follow-up for an ee_sim owner: ee_sim's effect-unit API takes a unit as a handle and generation pair, so
  `Held` keeps the handle. With id-only entries, `Held` could drop its handle and the args could carry `UnitId`:
  - `retain_effect_unit(handle)`
  - `release_effect_unit(handle, Option<UnitId>)`
  - `restore_effect_unit(saved) -> (u64, Option<UnitId>)`
  - `WorldRead::project_retained_unit(handle, id, ..)` and `UnitView::retained_in`
  - `release_unit_ref_in(owner, handle)` (the marching line's ends)
  - `EffectPlace`'s unit handles
- Remaining in gfx: the effect args (`EeGfxEffectArgs.unit`, `to_unit`) and the hooks that hand the unit to
  handle-based helpers (`complex_of_in`, `with_unit_in`, `unit_graphic`, the doppelganger hook) still carry
  handles.

### R4 idiomatic gfx lane, round 5 (typed parameters): gfx's untyped and code-dispatch signatures (`r4-gfx`, 2026-12-17)
### Plan: the model cache as owned state, not a process global (lane r4-dx7, 2026-12-17)

- The slices below avoid raster_direct, ro_raster and the replay path (the coming `&mut System` slice).
- Goal markers:
  - A marker's type is a `MarkerType`: `LINE` and `ALL`, ordered for the maps.
  - A goal is addressed by `GoalSlot { unit, queue, goal }` in the hooks, the trait and the mock.
  - A step's kind is a `GoalKind` enum: Location, AttackUnit, LoadGarrison or Other, from `GoalKind::of`.
- The volcano's vertex colours take a `Corner` enum, and its `vertex_offset` is the map's corner rule.
- The mini-map's transforms take one `MapExtent { height, width, size }`.
- The marching line's two ends are a `LineEnd` enum, in load, save and the hosts.
- Picking:
  - `pick_scale` and `is_large` take a tree flag; `PRIORITY_TREE` is 2.
  - The unit-type filters of `pick_units`, `pick_units_of_type` and `pick_units_in_rectangle` are `Option<u32>`
    (None: any type).
- `Mesh::triangle` and the weather's `triangle` take their vertex indices as one array, as ee_sim's farm mesh
  trait already did.
- The fill replay's `mem::zeroed` head is `EeGfxFillUnit::default()`.
- gfx outside the tests:
  - untyped_fns: 35 to 22;
  - int_dispatch: 61 to 43;
  - `unsafe`: 2 to 1, the audited `Gobj::record`.
- What remains: mostly the effects' `kind: i32` class codes, which `effect_obj` and the effect records share, and
  the file functions' `major`/`minor` version pairs, called from `effect_obj`'s file ops. Both are for a later
  round, after the `&mut System` slices.
- Round 5, second tip:
  - Effect kinds: `EffectKind`, a newtype in `effect_kinds.rs`.
    - The record's `kind`, the kind constants, the manager host's `kind`/`new_loaded` and the constructors use it.
    - `is_2d` and `loadable` are methods; `graphic()` gives ee_sim's `GraphicKind`.
    - effect_2d's literal arms are `is_parts` / `is_trail`.
    - It is not an enum: a modded graphic effect row may carry a kind outside the stock ones.
  - The effects' and manager's Load/Save take one ordered `SaveVersion { major, minor }`.
    - The original's tests are comparisons: `major > 0 || minor >= n` is `version >= SaveVersion::minor(n)`.
    - ee_game's `fx_world` and `persistent` build it at the boundary.
  - ee_render, round 5 in all: untyped_fns 89 to 69, int_dispatch 62 to 24.
Today `model_cache::cache()` is a process `static ModelCache` (a thread-local leaked one under `cargo test`). It holds:
- the model table (`ModelLibrary`, shared with the sim through `ModelReader`);
- the draw nodes (meshes, renderer entries);
- the released renderer entries.

It is `Sync` (internal locks) because three parties use it:
- the UI/sim thread loads models (`gfx/gobj_media.rs`) and places them (`picker.rs`, `cu_small` through the reader);
- the sim `World` reads the table through the `ModelReader` it is built with (`sim_world.rs`);
- the graphics thread draws (`ro_models`, `gfx/raster_direct.rs`) and releases renderer entries at `frame::begin`.

**Owner.** The game session owns one `Arc<ModelCache>`:
- it is made at start-up (`gamecpp/startup.rs`, where `remove_all` already runs at shutdown);
- it is kept with the session's other top-level state, not in a static;
- headless ee-sim makes its own, or only a `ModelLibrary`, since it never draws.

**How each user reaches it.**
- The sim, unchanged: `World::with_models(cache.model_reader())`. Placements and the table reads (`info`, `reference`, `dereference`, `frame`, `tag_chain`) are already `ModelReader` methods, so sim-side callers use the World's reader.
- The graphics thread: the frame driver that will own the `Graphics` (design note step (d)) is also handed the `Arc<ModelCache>`.
  - `frame::begin(g, models)` calls `models.release_retired()` and `models.release_entries(g.renderer())`.
  - The render-object draws (`ro_models`, `raster_direct`'s `with_root_draw`, `mesh`, `render_entries`) get `&ModelCache` with the `&mut Renderer` the frame passes down.
- The loaders: `gobj_media`'s load and release get the cache from their caller's context, the graphic-object media load the session runs. `effect_reads` and `raster_direct`'s `info` and `sub_model(s)` read the table, so they can take the `ModelReader` they already reach through the World.
- The dump (`app_direct.rs`) and the shutdown (`startup.rs`) use the session's handle.

**Order.**
1. Done (48efa28459): model_cache.rs no longer calls its own global. `ModelCache::set_placed_model` is a method, `PlacedModel::visible` takes the cache, and the callers (picker.rs, render_object.rs) name `cache()`.
2. After r4-gx's step (d), the frame driver takes the `Arc<ModelCache>` with the `Graphics`. `frame::begin` and the draw path stop calling `cache()`. This is r4-gx's frame code with my model_cache side, done together.
3. gfx (r4-gfx's files): `effect_reads` and the `raster_direct` table reads move to the World's `ModelReader`. `gobj_media`'s load and release and `effect_obj`'s dereference take the cache from their context.
4. The session makes the cache. `sim_world.rs`, `app_direct.rs` and `startup.rs` use its handle, and `cache()` is deleted. The tests already build their own `ModelCache::new()`.
- Round 5, the System slice, part 1 (r4-gfx): the raster table's replay in the held graphics system.
  - `DrawList::replay(table, system)` hands its items to the renderer's tables in the system the caller holds.
  - The table's replay callbacks take `&mut System` first: lighting, model_draw, depth_range, draw_text,
    screen_line, bar_set, bar_draw, screen_lines, label (now one `EeGfxLabel`) and batch_draw.
  - `BatchRecorder` carries the system.
  - ro_raster calls ro_models' `held` draws, `apply_lighting_kind_in`, `rast::scene_in` and a new
    `Rast::set_viewport_in`, over `SystemGx`.
  - The top-level callers lock once: `EeGfxRaster::drawn` (only for a list with items), the effect queue's flush
    (only with quads pending) and ee_game's four direct replays.
  - The tests have no graphics system: `gfx::raster` has an uninhabited stand-in `System`.
  - Still per call: a list's record-time builds and reads (`raster_direct::with_live`, `scene`, `reference`,
    `dereference_built`, `ro_media`). They go with the effect queue draw slice, which hands the system to the
    recording too.
- Round 5, the System slice, part 2 (r4-gfx): the effect queues drawn in the held graphics system.
  - `effect_obj::queues_draw(system, pass)`: ee_game's `EffectQueuesDraw` locks the system once around the whole
    pass.
  - Each queued effect draws through `EeGfxRaster::drawn_in(system, ..)`. `DrawList<'s>` made with
    `DrawList::held` builds and reads models in the held renderer, through a `RefCell` lent per call. Its reads
    are the held renderer's scene state, and `replay_held` replays it there.
  - The batches flush in the same system.
  - The queued host's command textures are read from the held renderer's media before the pass. Before, they went
    through `ro_media::live`, which locks.
  - Lock audit of the pass, every path from `queues_draw`:
    - the queued host: snapshot reads, `Gobj` reads (the model cache's lock, not the system's) and the settings;
    - the effects' draw ops: the list and the host only;
    - the table's reads: the render snapshot, the frame viewport, the environment, the DX7 capability flag (no GX
      call), the plane models;
    - `load_texture` (the texture library's lock, taken after the system's, as `raster_tables` takes it);
    - the replay (part 1).
  - Nothing reached locks the system again.
  - Test guard: `gfx::raster::no_system::held` lends a stand-in system (a bare `Renderer`). The test builds'
    `with_system`, `raster_direct::with_live` and `scene` fail inside it with the game's "locked again"
    message.
    - `a_held_list_builds_reads_and_replays_in_its_system_without_locking` covers a held list's build, read and
      replay.
    - `a_lock_inside_a_held_system_fails_the_test` proves the guard fires.
  - Still locking per call, outside the passes:
    - lists made by `EeGfxRaster::list`/`drawn`: the effects' steps, set-ups and loads, the render objects' media
      loads, the terrain and units views;
    - `ro_media::live`, `raster_direct::reference`/`dereference_built` (an effect's begin and release).
  - Their callers are not handed the system yet: ro_views' and ro_units' frames, and the effect manager's update.
- Round 6 (r4-gfx): the effect queue fill and the units' passes in the held graphics system, then typed items.
  - `render_object::queue_effects(g, ..)`: the frame's Effects/FrameStarting arm locks once around it.
    - `effect_obj::queues_fill(system, ..)` threads the system through `call_at`, so each effect's Queue list is a
      held list (`drawn_in`).
    - It also goes through `clear_queues` -> `destroy_removed` -> `destroy` -> `release_model`: a retired effect's
      built models go back to the held tables.
    - `call_op`, `step_at` and `queues_clear` keep the locking way (`None`).
  - `ee_gamecpp_ru_draw(g, ..)` and `ee_gamecpp_ru_frame_done(g, ..)`: the Units/RenderScene and Units/FrameDone
    arms lock once each.
    - `units_lists::draw_lists(raster, system, ..)` uses `drawn_in`.
    - `ro_units::render_scene(s, system, drawn)` hands the system to every list, to the models' block
      (`models: fn(&mut System, bool)`, r4-gx's `ro_models::held::scene_models`) and to the effects' pass
      (`draw_effects: &dyn Fn(&mut System)`: `flush_world2d(g)`, then `effect_queues_draw_in(g, 5)`).
  - Lock audit of the new passes:
    - the Queue ops' hosts: sim reads, the model cache and the media rows (graphic unload goes through the
      model cache and GOBJ_HOST, not the system);
    - a retired effect's release, now on the held tables;
    - `ro_lists::with_view` (the render pools' lock, now taken inside the system's: single graphics thread);
    - the scene's settings reads.
    - The live 2D host's `command_texture` still uses `ro_media::live`. It is reached only from DrawPass4, which
      the queued host (with its pre-read textures) answers.
  - Tests: the queue test and the units-scene cinematics test run inside `no_system::held`.
  - Typed items:
    - `EffectBatchKind` names the effect batches. The `EE_GFX_BATCH_CAMERA/GROUND` numbers,
      `EffectBatchKind::from_batch` and `batch_kind` are gone.
    - `TagKind` is the tag point kind, with named constants.
    - `confirm_goal` takes its tile as `[i32; 2]`.
    - `area_effect` takes its spot as a `Ge2DPoint`.
    - Track decals take `TrackAnimal` and a heading pair.
    - The effect sweep's `Case` is a struct, and `GraphicEffect::set_kind` takes a `GraphicKind`.
  - Still locking per call: the effects' steps, set-ups and loads (`call_op`, `step_at`), the effect manager's
    update, `ro_media::live` (the terrain views, `shadow_model`), `raster_direct::reference` (an effect's begin).

### Step (d), state at handoff (lane r4-gx, 2026-12-17, tip after 04217c2963)

**Done.** The render-object passes take the graphics system once per arm and hand `&mut System` down:
- In `rts/render_objects.rs` `pass`:
  - the terrain preamble (sky and terrain placement, `Pass::Sky`);
  - Terrain, GroundShadows, Water and Units RenderScene;
  - Effects FrameStarting (r4-gfx's `queue_effects(g, ..)`) and SceneStarting;
  - Units FrameDone and UI SceneStarting.
- The gfx scenes `EeGfxTerrainScene<'_, C>` and `EeGfxShadowScene<'_, C>` take a caller context. Their raster replays are `drawn_in(g, ..)`.
- Effect queues: `effect_queues_draw_in(g, EffectQueue::..)`, with the queue kind typed.
- Scene blocks: `ro_models::held::scene_*`. Depth clears: `Rast::clear_z_on(gx, ..)`. The units' draw: r4-gfx's `ru_draw(g, ..)`.
- `ro_models`' locking wrappers are gone: the eight draw wrappers, the three scene-block wrappers and `effect_queues_draw`.
- The lobby frame (`render_iced_lobby`) holds the system across the frame.
- The TextureLibrary and the ModelCache live in `media::GameMedia` (r4-dx7). The System's renderer is built with its textures.

**Left: global entry points still called.**
- `rts/graphics.rs` `render()` (game frame) takes the system per phase: `frame::begin`, `iced_ui::draw_frame`, `draw_pointer` and `frame::end`. The render-object passes between them each take it again (the `with_system` arms in `render_objects::pass`). Next: one `with_system` around the frame, then pass `g` into `pass`.
- Water FrameStarting keeps `rast::scene` per call, so the world-terrain lock stays outside the system.
- `with_renderer`:
  - `ro_views`: `te_sky_meshes` and `te_terrain_frame` (four calls; FrameStarting);
  - `render_object`: `frame_clocks_and_camera` (two) and `terrain_setup`;
  - `rast::scene` (via `scene_in`);
  - `ee_render`'s `gfx/raster_direct.rs`: raster tables and scene state.
- `with_system`:
  - raster replays in `effect_host` (volcano build), `screens/ui15a_direct` (arrow model) and `screens/obj_direct` (reference arrow);
  - `ee_render`'s `gfx/raster.rs` `drawn` and `gfx/draw_list.rs`;
  - `gx::ffi` re-exports `with_renderer`, and its `lock()` user.
- `RawGx` (the unit GX that locks per call) is lent by `rts/graphics.rs` `with_lent_gx`:
  - `gamecpp`: `app_direct_ops` (5), `gfxops_direct` (3), `startup` (4), `utilities` (2), `graphics`, `mod`, `render_to` and `texture_manager`;
  - `screens/input_direct`;
  - the `Release` queue's run.
- `RawGx` is also used directly by `rast::with_dx7` / `with_dx7_base` and by `raster_restore_all`. `restore_surfaces` runs after the system is let go.
- r4-ge's 153d3c4f4e changes `Release` to `Surface(HeldSurface)` and the trait to `Option<RasterizerId>`.
- r4-dx7 asks that the Renderer keep the `Arc<ModelCache>` beside the textures when it is built from GameMedia. `raster_tables()` still reads `media::current().models` (TODO in `renderer/mod.rs`).

**Agreed order.**
1. `render()` holds the system for the whole game frame, and `pass` takes `g`. The FrameStarting callers above (`te_*`, `frame_clocks_and_camera`, `terrain_setup`) take `g`. Water FrameStarting's terrain lock moves before the frame's hold, or reads the scene from `g`.
2. The remaining replay sites take `g` from their caller, or run under one `with_system` at their entry. Then `gfx::raster::drawn` (the locking form) goes.
3. Retire `with_lent_gx` / `RawGx`: start-up, mode change and capture take the System from the frame driver or the start-up owner. `rast::with_dx7` takes a `gx`.
4. The frame driver (`run_aoc` / `run_sim`) owns the `System` and the `GameMedia` (the Renderer keeps both Arcs) and hands them down.
5. Delete the `OnceLock`, `lock()`, `with_system` / `with_renderer` and `gx::ffi`'s re-exports. Also delete `media::current()` / `install()`.

### R4 lane r4-ge, round 9: GE surfaces and rasterizers typed end to end (2026-12-17, gated tip 153d3c4f4e)

Done:
- `cppobj::HeldSurface` (like `HeldTexture`: one owned reference, its address in an atomic).
- The surface maker returns `(status, Option<HeldSurface>)`. The palette and volcano loaders and the tiled screen
  capture (`CreatedSurface`) hold one. A viewport capture names its screen.
- `ge_direct`'s lock, size, copy, PNG, save and text-unlock calls take shells. The graphics seam takes
  `RasterizerId` and `SurfaceShell`. `Release::Surface` replaces `Release::Counted`.
- `Shared`, `TextureShell` and `SurfaceShell::from_handle` are deleted: no address is turned back into a GE shell.
  cppobj's `unsafe fn`s went from 3 to 0.

Left of the proposal:
- The graphics record's `mRasterizer` and `mSurface` are still raw pointers. They are only converted at the seam,
  and `mSurface` is used for identity only (`raster_begin`'s check). They could become an `Option<RasterizerId>`
  and be dropped, once step (d) settles the record.
- The 0x407 message and `post_set_rasterizer` carry the rasterizer as a message integer. That is the thread
  message's boundary.
- ee_render's remaining untyped and int-dispatch functions outside gfx (dx7, renderer, gx, openformats) were the
  fallback area, not started.
