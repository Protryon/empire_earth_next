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

- `dx7/`, `gx/` (but for what the new renderer reuses: adapter selection, `EE_WGPU_*` switches), `ge/`'s objects,
  `geval/` where unused, the `Raster` trait, the 12 host-op enums, `ge/game_hosts.rs`, the render `cpp_shims!`
  (`GraphicsCpp` and friends), the render glue in `ee_game/src/gamecpp` (`rast.rs`, `ro_*.rs`, `gfxops_direct.rs`,
  `render_to.rs`, `effect_host.rs`, ...) and `rts/ge_direct.rs`, `render_lobby` (with the old lobby), the
  surface-based text, `mouse_frame.rs` and the pointer thread, `EE_GX_*` switches without a successor,
  `EE_DRAW2D_DIGEST`, the retired goldens.
- `openformats/` loads straight into GPU-ready meshes and textures.
- The census should show ee_render's unsafe near zero (the wgpu API is safe).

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
- `gates.sh` (the tour's rendering checks run on whichever engine is the default; add a tour with
  `render.engine: wgpu` from R2 on).
- The scene references (R1) with the report attached to the merge notes; every difference explained.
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
- **One UI-owned 3D control draw (flagged)**: `screens/cu_direct.rs:173` (`cu_model_draw` in `EEUICCommandUnits`, the right-click command target marker drawn during `EEROUserInterface::RenderScene` UI polygon drawing). It still calls `rast.draw_model` -> `ee_dx7r_draw_model` when the old UI's `CommandUnits` control renders; it retires with `ee_ui` in iced Phase 3 (or can be routed through `ModelDraws` if R4 precedes iced Phase 3).

## Hand-off (2026-12-07, end of lane `r1-renderer` round 4)

### Where it stands

Under `render.engine: wgpu` the new renderer draws the sky (R3.1), the terrain (R3.2), the water (R3.3) and the
units' scene's models (R3.4, first part); everything else is the classic path, in the same frame, into the same
targets. `render.engine: classic` (the default) draws as before; the oracle cannot see either (seed 2 identical to
origin/rust). Reference report: the Status above and `build/render_compare/r4-classic-vs-wgpu/report.md` (retail
media: under `build/` only, never committed).

Open items, in the order they bite:
- **R3.4's rest**: the selection and area rings (`ro_units.rs` `draw_selection`, `draw_rings`,
  `draw_object_selection`, `draw_selection_rings`: model draws too, but `draw_rings` stores the ring mesh again per
  unit with that unit's segment colours, so the mesh key needs the content, e.g. a hash of the vertex colours for
  small meshes, in `ge_mesh_key`); the placements (`draw_placement`: a model, then screen lines: record the model,
  flush before the lines); then `models(true)` can open before the rings and the classic units' scene only sets
  states. The effects' models (projectiles, calamities) belong to R3.6.
- **Terrain**: each chunk's tile layers resident on the GPU (today the visible plan's polygons are rebuilt and
  uploaded each frame: cheap enough on the reference scenes, the next performance step); the editor's grid
  (`mGridMode`) and the map's grid runs (`te_grid`, `te_grid_lines`: lines textured with the area-effect texture)
  still classic after the new terrain.
- **Not covered by a scene**: the star boxes (no space map in set `core`), the textures' trilinear path (the test
  profile is bilinear), the orthographic view. Add a `space` session and a trilinear config run before trusting them.
- **Models**: texture packs (`Textures-4x`) are not searched by the new path (the classic may use the pack); the
  texture stage is taken as modulate (colour and alpha) and the address mode as wrap for every model texture; colour
  keying (GX discards a keyed texel) and specular are not done (neither appeared in the scenes); the mesh table never
  forgets a mesh (a new game keeps the last game's meshes on the GPU).

### How the module is organised (`crates/ee_render/src/renderer/`)

- `engine.rs` `Engine` (classic | wgpu, from `config.yaml` `render.engine`); `plan.rs` `Pass` (draw order) and
  `FramePlan` (each pass's `Path`; `Pass::PORTED` is the list the wgpu engine draws new).
- `mod.rs` `Renderer`: lives with GX's device (`gx::ffi::with_renderer(|r| ...)`, a lock: never call it inside
  itself). `begin_frame` / `end_frame` (`rts/frame.rs`), `run_pass(pass, targets)` draws a ported pass into the
  frame's targets; `rts::frame::classic(pass)` is what the classic code asks at a pass's place (true: draw classic;
  false: the new pass was just drawn, through `gx::ffi::draw_into_frame`, which submits GX's work first).
- `frame.rs` `FrameDesc`: the frame's description, one typed field per pass (`sky`, `terrain` (+ `water`),
  `models`), built on the CPU, tested without a device.
- `ids.rs` `Table<T>` / `Id<T>`: typed generational ids. Textures (`textures.rs`, by name and load, decoded from the
  game's PNGs, MIP levels made as the classic made them), meshes (`models.rs` `MeshTable`, by `MeshKey`).
- Passes, each its own WGSL and the few states it needs: `sky.rs` (`SkyPass`), `terrain.rs` + `terrain_pass.rs`
  (points texture by chunk, window texture for fog/ripple/wave; also the water's draw), `water.rs`, `models.rs` +
  `model_pass.rs` (storage lists of pieces and states, instanced runs), `quad.rs` (the template), `capture.rs`
  (read-back), `stats.rs` (`EE_RENDER_STATS`).
- The bridges from the classic objects: `ee_game` `gamecpp/ro_views.rs` (`te_sky_meshes`, `te_terrain_frame`,
  `te_place_*`, `wa_water_frame`), `gamecpp/ro_models.rs` (the model recorder), `ee_render` `dx7/draw_ffi.rs`
  (`GeModels`, `ge_mesh_key`, `ge_mesh_data`, `ge_model_state`), `ge/tmobj.rs` (`MeshPoints`, `terrain_window`).
  They go with R4.

### Adding a pass: the playbook

1. **Study the classic**: the render object's `RenderScene` (`ee_game` `rts/render_objects.rs`, `gamecpp/ro_*.rs`,
   `ee_render` `gfx/ro_*.rs`) and its DX7 draw (`dx7/draw_*.rs`). Write down what it draws and the few states that
   matter (GE's screen state at the draw; GX's fixed-function shader in `gx/shaders.rs` is the arithmetic).
2. **Describe it**: a typed list in `FrameDesc`, built from the same facts the classic used, at the same moment of
   the frame (frame start vs scene: clocks and animations step in between). Unit tests on the description.
3. **The pass**: its pipeline(s) keyed by what changes, its WGSL reproducing the classic's per-vertex results
   (bytes where the classic rounded to bytes, D3D7's pixel centres), pixel tests on the fallback adapter
   (`test_gpu::fallback`).
4. **Switch it**: add it to `Pass::PORTED`; at its place in the classic scene ask `rts::frame::classic(pass)` and skip
   only that draw: never the whole RenderScene (the effects' queues are drawn inside them).
5. **Compare**: build the test profile, copy the exe aside (`build/r4-exe/...`: a rebuild during a run would mix
   builds), `render_compare.py ab --set core --b-config render.engine=wgpu -- --exe <copy>`, read every shot's
   three-panel PNG; explain every difference above the noise floor; a wgpu tour (`fixture_game.py --exercise tour
   --config render.engine=wgpu`), and look at its `gameplay.bmp`, not only the RENDER CHECK line.

### The reference scenes

`tools/render_compare.py` (`run`, `compare`, `ab`) over `tools/harness/render_scenes.py` (set `core`: 12
sessions, 27 shots). Each shot: the simulation halted at its PT (fixture `halt`), the graphics clock frozen
(`freeze`: also restarts the water, ripple, cloud, grid and sway clocks), the camera placed and updated (`camera`),
the pointer held, the colour fractal seeded (`EE_SIM_CAPTURE`), the terrain textures ordered by rank; frames are
taken until two in a row agree (`SETTLE_FRAMES`). Read a report against the noise floor (two classic runs): the
volcano's particles (up to 1.5%), the later ages' ambients (<0.1%), the minimap's corner (<0.1%), units' edges
where the classic itself is unsteady (<0.1%). A shot at 80%+ is not a rendering difference: look at it (a dialog, a
stale picture, another zoom).

### Pitfalls met

- Depth ties: the GPU's world-space depth and the classic's CPU camera-space depth round differently: a few pixels
  where a unit's feet or a building's base meet the ground (<0.003%).
- Addresses as order (the terrain textures' map): pin it (TEST ONLY) or the classic differs from itself.
- Clocks that accumulate real time (clouds, water, grid, sway) and the water animation's shared last-step time.
- 59b022549's blank view (the clears' rectangle order): references taken on rust between it and b74a06659 are
  invalid; the old tour check passed it. `view_moves` now catches it.
- A frame begun before the camera command (busy machine): the settle loop.
- Lock order: `with_renderer` is a lock; read the GE objects (walks, names) outside it, then take it once.
- Windows Python writes CRLF: strip CRs before staging.

### The rest of R3, with notes

- **R3.5 ground shadows** (`ro_views.rs` `ee_gamecpp_gs_render_scene`, `gfx/shadows.rs`): textured quads on the
  ground per static shadow and per unit (the shadow model or texture at the unit's ground z); depth tested, not
  written, blended; the effects' ground queue (2) is drawn inside the scene: keep it classic in place.
- **R3.6 effects**: ~40 kinds in `gfx/effect_*.rs`; their state code stays, their `Raster` calls become instance
  lists (sprites, ground quads/strips, 3D lines, models). Do them by draw primitive, not by kind: a sprite list, a
  ground-quad list, the model recorder (already there) for the effects' models. The volcano scene is the noise
  floor's largest: pin its particles first (their random draws per frame).
- **R3.7 in-world 2D**: bars (`draw_bars`: rhombi with border colours, depth range 0..0), labels (GPU text),
  placement lines, the selection box. Today they are drawn after the models' flush: keep that order.
- **R3.8 the minimap** as a texture for the iced HUD (`gamecpp/minimap.rs`); its corner is in the noise floor now.
- **R3.9 the pointer** as a sprite drawn last (`gfx/mouse_frame.rs` save-under goes).
