# Native WebAssembly client plan

**[Play single-player or online](https://play.eenext.workers.dev/), 26 December 2026.** [Build, test and play](../tools/wasm/README.md).
The original plan below used the desktop branch at `f4dc066251` as the reference.

- [ee_match](../crates/ee_match/src/lib.rs) runs a locally generated game in a browser worker or
  a desktop child process. The two hosts start the same Rust simulation with the selected game rules,
  map and seed. A new game defaults to Classic AI. The renderer receives visible units and model geometry.
  Orders address saved unit IDs. Native object handles stay in the simulation.
- [Shared Rust controls](../crates/ee_sim/src/controls/mod.rs) decide what an order on a unit
  means. Both clients use these rules and the same movement, construction and production
  messages. The browser sends the picked target, point, modifiers and saved IDs to the worker
  so it can consult the live world. The page owns its camera, hit testing and presentation.
- [ee_hud](../crates/ee_hud/src/lib.rs) contains the command button numbers, hotkey unit
  filters and cycling rules used on desktop and in the browser. The worker provides eligible
  unit IDs in player order. The browser can cycle and issue orders even while paused. Both
  views read production and command keys from the game database. Browser events and key
  reservations are handled by the host. [Button tests and sends](../crates/ee_hud/src/buttons.rs),
  [cargo orders](../crates/ee_hud/src/cargo.rs) and economy prices are shared. The two clients also use the same
  [command layout](../crates/ee_game/src/hud/panel_layout.rs). Parked aircraft participate in keyboard selection at their
  base while only flying aircraft are drawn on the map.
- [ee_play](../crates/ee_play/src/game.rs) handles the camera, selection and world rendering for both
  crossplay hosts. [The browser host](../crates/ee_web/src/ui.rs) runs the desktop Iced screens.
  On hardware WebGPU, Iced and the world share one device. [The canvas adapter](../crates/ee_web/src/ui/canvas.rs)
  presents the same Iced layers in software on fallback adapters and WebGL 2.
- The [desktop form controller](../crates/ee_game/src/iced_ui/worker.rs) reads the local player's
  selection between turns. It supplies resources, commands, prices, labels and tooltips to the same
  [Iced HUD](../crates/ee_game/src/iced_ui/hud.rs) used for desktop games. Local form reads
  leave the next turn, network selection and saved game untouched. The renderer supplies the minimap
  and camera outline. The [input adapter](../crates/ee_web/src/ui/hud.rs) translates pointer coordinates
  and displays the widgets. The browser streams original images first and upgrades them on opt-in.
- Local saves in IndexedDB include a portable checkpoint when the engine can encode it, plus an
  input history for recovery. The loader checks the restored state before resuming.
- [The Cloudflare lobby](../tools/wasm/lobby/index.js) serves the desktop [v1 protocol](lobby/openapi.yaml).
  Compatible browser and desktop clients can host or join random maps for 2 to 16 humans,
  with computers optionally filling the remaining seats.
  Each device simulates the game locally. The [clients](../crates/ee_match_api/src/duel.rs)
  check the previous state before processing the next turn through the WebSocket relay.
- The [deployment workflow](../.github/workflows/wasm.yml) builds from `main`, exercises both
  WebAssembly modules, plays a two-browser game and checks the bundle before publishing.
  No R2 bucket or game account is required. Campaign and editor parity remain separate work.

## Original scope

**Run the entire client on the player's device.** Compile Rust simulation, Lua, rendering and UI to
WebAssembly. Use JavaScript only for browser integration. Cloudflare serves versioned static assets.
Local play must work without any remote simulation process. Original textures are the default. A saved,
explicit 4× choice enables streamed upgrades while the originals stay usable.

**Start with a small, local skirmish on a desktop browser with WebGPU.** One human plays one bundled Lua
opponent on a fixed map. The player can scroll, select, move, gather, build, fight, finish and restart. The
simulation runs in the browser. A static site and an authorized data pack should be enough to play.

**Continue with a local simulation worker and a Rust WebGPU page.**
The [reproducible checks](../tools/wasm/README.md) exercised Lua, the key representation,
the simulation, a game draw pass, the iced overlay and one streamed texture at a time. A fresh browser
worker matched the native output of each of eight checkpoint segments. The production issuer now
keeps all 64 bits of an object key on both targets. Chromium replayed desktop recordings for
Classic and Age of AI, including a checkpoint restore. The next client milestone is drawing
the worker's first world frame on the page.

The initial estimate was **11–22 engineer-weeks** for the first playable build, including 1–2 weeks
for feasibility. The timeline depends most on how many live-object handles and world reads cross the
new boundary. Re-estimate when the page can display the worker's world and measure the data it
needs per frame. Internet play and general release work come later.

| Milestone | Evidence needed to continue | Effort |
|---|---|---|
| 0. Feasibility | Lua runs locally, issued IDs keep their full value, a game pass and iced render, textures upgrade on demand | 1–2 weeks |
| 1. Portable core | The page and simulation worker link independently and desktop results stay identical | 2–4 weeks |
| 2. Browser replay | A real recorded match agrees with native through its final tick and after a restore | 2–4 weeks |
| 3. Interactive replay | The player can inspect a rendered match without affecting its outcome | 3–6 weeks |
| 4. Local skirmish | A fresh match accepts player orders, ends against the AI and restarts | 3–6 weeks |

## What the branch already gives us

The [modernization plan](MODERNIZATION_PLAN.md) flagged threading and integer width. The
[desktop event loop](progress/winit-loop-audit.md#desktop-implementation) now uses winit, and
[standalone replay](progress/ee-sim-native-replay.md) can advance a private world without a renderer.
These are useful starting points. Both [desktop executables](../crates/ee_game/Cargo.toml) still link the
whole game, including graphics, networking, audio and platform services.

### Branch baseline on Rust 1.99.1

| Check | Observed result | Consequence |
|---|---|---|
| Native [standalone physics](../crates/ee_sim/examples/standalone_physics.rs) | All three 4,096-tick checks passed. The physics fixture delivered 1,782 ordered events, lockstep `4b82355e`, trace `a27725ecb25ceb02`. | Reuse these constructed tests first. A real match needs a second comparison. |
| `ee_lobby_api` on `wasm32-unknown-unknown` | Passed. An isolated WASM module in Node also passed 72 [relay codec](../crates/ee_lobby_api/src/relay.rs) round trips, a keepalive and an oversized-payload rejection. | Keep the wire types. Live networking remains untested. |
| Graphics | `wgpu` 27.0.1, `iced_wgpu` 0.14.0 and `iced_widget` 0.14.2 are available. The desktop game's feature set omits `webgpu`. | Enable the web backend in the page only. |
| `ee_base` and `ee_sim` | Desktop clipboard, URL opening and host lookup pull in `arboard`, `open` and `gethostname → rustix → errno`. The simulation also requires `ee_lua`. | Separate platform services even for headless replay. |
| [`ee_lua`](../crates/ee_lua/Cargo.toml) | `mlua-sys` 0.13.0 uses vendored Lua 5.5. Its `lua-src` 551.0.2 build script rejects `wasm32-unknown-unknown`. | Test a separate simulation target immediately. Turning off AI in a match still links the VM. |
| `ee_game --lib` | Also failed in `mio`, `socket2`, both `getrandom` versions and native locale/stdio. The local `ring` build separately lacked Clang. | Give the browser its own entry point and dependency graph. |

Reproduce the baseline from the repository root. The final command targets bare WASM and is expected to
fail. The relay check used a temporary harness. The worker uses a different target.

```sh
rustup target add wasm32-unknown-unknown
cargo run --locked -p ee_sim --example standalone_physics
cargo test --locked -p ee_data --lib keys::tests
cargo check --locked --target wasm32-unknown-unknown -p ee_lobby_api --lib
cargo tree --locked --target wasm32-unknown-unknown -p ee_game -e normal -i wgpu --format "{p} {f}"
cargo check --locked --target wasm32-unknown-unknown --lib --keep-going -p ee_base -p ee_lua -p ee_sim -p ee_game
```

### Object identity on wasm32

[`KeyIssuer::issue`](../crates/ee_data/src/keys.rs) puts the kind in bits 48–63, the catalog in bits 32–47
and the serial in bits 0–31. The original cast to `usize` erased the first two fields on wasm32.
The [identity check](../crates/ee_web_probe/src/identity.rs) now uses the production issuer for all four
keys, passes them through a JavaScript `BigUint64Array` and checks their values back in Rust.

| Key kind, catalog and serial | Windows x64 and Chromium now | Chromium before migration |
|---|---|---|
| Unit, 0, 1 | `0x0f000000000001` | `1` |
| Unit, 1, 1 | `0x0f000100000001` | `1` |
| Player, 0, 1 | `0x10000000000001` | `1` |
| Player, 65,535, 4,294,967,295 | `0x10ffffffffffff` | Untested |

Issued keys and [opaque handles](../crates/ee_sim/src/ids.rs) store `NonZeroU64`. Their raw form is `u64`
and zero still means no object. [HandleMap](../crates/ee_sim/src/world/handle_map.rs) subtracts the first
key at full width before converting a checked offset to `usize`. Graphics, buttons and playlists keep the
full identity through lookup. Save records still use their existing slot numbers and saved unit IDs.

The [worker check](../crates/ee_sim/examples/support/handles.rs) attempts to access and remove a live unit
using an ID from another catalog and a player ID with the same serial. It also replaces the unit and
looks up a tile from map 1 on map 257. [Tile keys](../crates/ee_sim/src/world/map.rs) reserve 24 bits for
the tile number, so these two tiles differ only above bit 31. The stale lookups must all miss.

**Desktop compatibility.** Build the untouched `rust` revision and the migrated one against the same
game data. With seed 2 and Hard difficulty, each three-minute match produced an identical 206-line
checksum trace across builds. Saves loaded in both directions for both AIs. All four continuations
matched the original 137 turns. A 20-minute Age of AI run matched all 1,372 turns through tick 19,208.
The saved player and world sections were byte-identical. Dates, timing samples, transport counters
and empty zero-tick batches can differ across runs. The [replay oracle](../tools/sim_oracle.py)
compares the advancing turns and accounts for the input counter reset at a save.

**Older saves.** The current revision writes 0.303. An Age of AI recording from 0.302 also
matched on desktop and in Chromium. A Classic 0.302 recording loaded with the checkout's scripts
reported Lua errors and diverged from uninterrupted play. The executable that wrote it, the unmodified
`rust` build and the migrated build produced identical reload traces and errors. Keep versioned
fixtures with their matching data. This check does not establish universal compatibility with 0.302.

## Proposed runtime

**Use two WASM targets because the pinned toolchains have different requirements.** The Lua source builder
recognizes Emscripten. The `wgpu` 27.0.1 build script explicitly excludes Emscripten from its browser WebGPU
backend. Putting Lua and the simulation together also keeps all per-unit script callbacks inside one module.

| Owner | Responsibility |
|---|---|
| Browser page and new `ee_web` crate | A small JS loader, WASM bindings, input, camera, WebGPU, iced, sound and storage. Use `wasm32-unknown-unknown` and match the `wasm-bindgen` CLI to the lockfile. |
| Simulation worker and new `ee_match` host | Use `wasm32-unknown-emscripten` for the session, data catalog, ordered inputs, fixed-step clock and Lua VMs. Run short batches and yield. Keep browser and transport dependencies outside `ee_sim`. |
| Decode worker | Start with a second instance of the page's compiled module. Verify and decode PNGs there, then transfer the resulting byte buffers. Keep its queue independent of simulation ticks. |
| Shared Rust code | Retain the simulation, data compiler, model decoding, game rules, draw passes and protocol. Extract only the types and code needed on both sides. Keep desktop startup and native tools working throughout. |

The page sends sequenced player commands. The worker validates them and passes a batch to
[`NativeSession::step`](../crates/ee_sim/src/units/saving/world_save/native_session.rs) once, then uses `None` to drain
remaining ticks. A paused batch can still carry commands. Publish a player-visible view with a tick number.
The page can replace an obsolete visual update. Preserve every command, dialog receipt, alert and result
in order. Resolve [outputs that refer to live objects](../crates/ee_sim/src/world/outputs.rs) inside the
worker while valid.

Use bounded queues and a small pool of [transferable buffers](https://developer.mozilla.org/en-US/docs/Web/API/Web_Workers_API/Transferable_objects).
Start with complete visible snapshots and static terrain. If copying out of WASM memory is expensive, send
changes relative to the last acknowledged snapshot. Request a full refresh on a gap. Encode IDs as fixed-width
bytes. Keep GPU handles on the page and live objects in the worker. This avoids a shared-memory requirement.

## Implementation order

The estimates assume familiarity with this branch and reuse of the existing simulation, draw passes and UI.
Rendering can proceed alongside replay using a recorded scene.

### 0. Results of the feasibility experiments

The [test runner](../tools/wasm/probe.py) uses the pinned Rust toolchain, Emscripten 7.0.5,
wasm-bindgen 0.2.100 and headless Chromium 161.0.8219.4 on Windows. Run the following after
[setup](../tools/wasm/README.md).

```sh
python -I tools/wasm/probe.py ids
python -I tools/wasm/probe.py core
python -I tools/wasm/probe.py test
python -I tools/wasm/probe.py sim
python -I tools/wasm/probe.py test --with-sim --skip-build --texture sfx_nukeblast
python -I tools/wasm/probe.py inventory
```

- **Lua passed.** The [same release job](../crates/ee_lua/examples/wasm_probe.rs) in a dedicated
  worker and on Windows returned key `0f000100000001` and sort checksum `5642779355348` for 4,096
  values. Both handled a protected callback error, an instruction limit and memory refusal, reused
  the VM and started a second one. Keep the [Rust/C ABI](https://doc.rust-lang.org/rustc/platform-support/wasm32-unknown-emscripten.html)
  and [longjmp settings](https://emscripten.org/docs/porting/setjmp-longjmp.html) pinned when upgrading.
- **Constructed simulation passed.** The browser ran `ee_sim` for 4,096 physics ticks with the native
  trace `a27725ecb25ceb02`, lockstep `4b82355e` and 1,782 ordered events. The in-memory offline
  server also compared two sessions' checkpoint bytes on every tick. A separate
  [cross-target check](../tools/wasm/sim.cjs) compared **35,392,447 bytes** from eight fresh browser
  workers with the native [child-process outputs](../crates/ee_sim/examples/support/process.rs).
  This covers selected frame fields and the final checkpoint of each interval, including a two-seat
  scenario with a scripted [Lua opponent](../crates/ee_sim/examples/support/opponent.rs).
  Physics resumed at ticks 24, 1,027 and 3,072. The scenario added ticks 8 and 12. Both ended at tick
  4,096. English metadata and strings had to be mounted in the worker before starting the scenario.
- **Recorded simulation passed for the sampled games.** The [match test](../tools/wasm/README.md#replay-a-desktop-save-in-chromium)
  started at tick 966 in real EE-SIM saves. Classic and Age of AI each matched all 137 advancing
  batches through tick 2,884. The second worker created a fresh world from the first turn's portable
  checkpoint and repeated the comparison. Both paths agreed with the game's continued trace.
  Starting the longer Age of AI recording at tick 966 covered 1,303 advancing turns, three
  subsequent inputs and the endpoint at tick 19,208. The final unit and AI checksums were
  `52b84337` and `e8767046`. The game itself, desktop replay and both browser runs agreed.
  A second save at tick 16,002 kept a reference to a unit that had left its tile. Restoring
  its last tile without placing it back on the map preserved all 229 remaining turns on both paths.
- **Simultaneous texture loading passed.** The browser started a 4× request while the 4,096-tick
  physics worker was running in the same tab. Both the 512² grass tile and 4096² effect tests
  retained the native trace. In one run the 4096² request started 57 ms into a 165 ms replay.
  The page still shows a diagnostic scene. It does not yet display the worker's world or issue orders.
- **Identity has a separate regression check.** The initial replay passed even while three keys collapsed
  to `1`. The `ids` command passed 94 tests on wasm32 under Node, including object layouts, table
  isolation and load-time rebinding. Swapping two object IDs in a copy of the save caused both the
  desktop and browser readers to reject it before publishing a loaded world.
- **The wider `core` check passed 5,604 wasm32 tests.** It includes the focused tests above.
  The [Node runner](../tools/wasm/core.cjs) mounted the checkout fixtures for 163 data tests,
  5,413 simulation tests and 28 standalone unit tests. One test was already ignored. Run the
  desktop gate for the 13 tests that start OS threads and two that compare exact Lua heap sizes.
- **Canvas passed on software WebGPU.** The [page](../crates/ee_web_probe/src/page.rs) drew the
  [game quad pass](../crates/ee_render/src/renderer/quad.rs) with diagnostic vertices and the actual
  [iced overlay](../crates/ee_iced/src/overlay.rs) on one surface. Clicks, resize and texture changes
  worked. The [wgpu web backend](https://docs.rs/wgpu/27.0.1/wgpu/#backends) needs a usable adapter
  in a [secure context](https://developer.mozilla.org/en-US/docs/Web/API/WebGPU_API). This VM needed
  SwiftShader. Run `test --hardware` separately on a target laptop. No terrain, model or fog pass ran.
- **Texture streaming passed for individual PNGs.** Two loopback origins simulated a client and
  asset host. [Chromium tests](../tools/wasm/test.cjs) verified rendered pixels, request order,
  preference persistence, cancellation, missing or corrupt upgrades, cache repair and quota errors.
  The initial 128² PNG used 49,835 bytes. Its 512² upgrade used 655,330 bytes after opt-in.
- **Desktop regression checks passed.** `python -I tools/rust_build.py gate` reported 10,626
  passing tests and 10 ignored, then passed standalone replay, Clippy and formatting. Separate
  Clippy runs with warnings denied passed for the WebGPU page, Lua worker and both simulation
  examples on their WASM targets.

The release builds measured as follows. Compression used local gzip level 6.

| WASM artifact | Raw bytes | Gzip bytes |
|---|---:|---:|
| WebGPU page and decoder, one compiled module | 3,060,514 | 983,858 |
| Standalone physics and scenario worker with Lua | 9,009,171 | 3,458,556 |
| Recorded-match worker with Lua and catalog loader | 10,131,433 | 3,876,552 |
| Isolated Lua diagnostic | 279,893 | 114,834 |

The page plus one simulation worker totals **4.24 MiB compressed** for the constructed run or
**4.64 MiB** with the recorded-match executable. The separate Lua diagnostic is only for testing.
The figures exclude JS, fonts, the data pack, real game screens and the rest of the renderer.
Use the first linked game build for a shipping download estimate.

### 1. Make the shared code portable

- Keep the 64-bit key checks above on both builds. Audit remaining saved counters, offsets, sentinel
  values and length arithmetic. Use fixed-width binary fields at the worker boundary.
- [`ee_base`](../crates/ee_base/src/lib.rs) now omits desktop window, input, host lookup and UI
  dependencies on Emscripten. Its builds skip the desktop icon and embedded fonts. `ee_sim` passes
  `cargo check` on that worker target. Continue the split for bare WASM and replace the probe's
  source-path imports with portable dependencies. Emscripten also sets `cfg(unix)`. Audit every
  reachable path for OS assumptions before treating it as a supported runtime.
- Cover config paths, file replacement and local time. [`util/fp.rs`](../crates/ee_base/src/util/fp.rs)
  relies on [WASM's fixed nearest-even rounding](https://webassembly.github.io/spec/core/exec/numerics.html).
  The [Rust web target](https://doc.rust-lang.org/rustc/platform-support/wasm32-unknown-unknown.html)
  cannot provide the desktop filesystem or spawn the game's OS threads.
- Check the actual Cargo tree for each web module. [`ee_render`](../crates/ee_render/Cargo.toml) currently
  pulls in `ee_sim` and Lua. Move shared geometry, viewport and terrain descriptions down to portable
  modules and separate world-dependent frame preparation from GPU passes. Keep a single implementation
  of each pass. The page should link neither the VM nor the desktop host.

**Pass when** both hosts link for their chosen targets, the key tests pass, and the existing native simulation
checks stay identical. Keep `python -I tools/rust_build.py sim-deps` passing.

### 2. Replay a real match in the worker

- Keep `standalone_physics` and the eight fresh-worker restores as a regression suite. They use
  constructed worlds and a small set of scripted inputs. They do not prove arbitrary match parity.
- The [`native_match`](../crates/ee_sim/examples/native_match.rs) worker now loads EE-SIM saves and
  EEIT input tapes. Its [save reader](../crates/ee_sim/src/units/saving/world_save/native_chunks.rs) checks database
  row IDs against the installed catalog before binding references. It consumes class replacements
  and restores AI danger grids. Reapplying civilization purchases to the loaded world preserved
  building hit points in Classic. Keep the matching scripts and data with each fixture.
- The [test worker](../tools/wasm/match-worker.js) loads a whole local pack into memory.
  The short Classic recording used 126,306,264 bytes across 1,928 files, including 1,722 model files.
  The worker and native replay share the [catalog loader](../crates/ee_match/src/catalog/mod.rs).
  The worker reads its mounted Data directory. Drive [`NativeSession::replay_batch`](../crates/ee_sim/src/units/saving/world_save/native_session.rs)
  incrementally and include paused batches. Expand coverage to late battles and more seeds.
- Generate a versioned manifest locally from the staged data. Normalize case and separators, reject
  collisions, sort entries and verify sizes and hashes. Load all simulation inputs before the first tick.
  Besides tables, rules and AI modules, include unit `.tai` scripts and
  [gameplay geometry](../crates/ee_match/src/catalog/native_geometry.rs) derived from the models.
  Test any precomputed geometry against the native decoder. A graphical placeholder cannot determine
  collision or animation timing.

**Pass when** the worker matches the native trace at every advancing communications tick through the
recorded endpoint. Compare completed physics ticks, time, RNG, processed inputs, unit count and checksum,
AI checksum and out-of-sync checksum. Fail on an incomplete tape. Restore on a fresh worker and continue
with the same results. Keep counters and tape position alongside the checkpoint. Follow the
[native replay procedure](progress/ee-sim-native-replay.md) for fixtures and first-difference reporting.

### 3. Render and interact with the replay

- Add a read-only presentation export at a drained session boundary. Today the
  [frame fill](../crates/ee_render/src/frame/fill.rs) reads world views and the
  [game passes](../crates/ee_game/src/rts/render_objects.rs) still enter `WorldCell`. Build a compact view
  from those reads and resolve resource IDs into [frame descriptions](../crates/ee_render/src/renderer/frame.rs)
  on the page. Include fog, picked units, HUD data and minimap changes.
- Replace [blocking adapter/device setup](../crates/ee_render/src/renderer/gpu.rs) with async initialization
  on a canvas. Keep device, surface and iced state local to the browser event loop to avoid desktop
  `Send + Sync` assumptions. Replace [sleep and GPU waits](../crates/ee_render/src/renderer/present.rs) with completion
  callbacks and an in-flight limit. Make readbacks asynchronous. Check supported surface formats, limits
  and optional texture compression. Use standard textures first.
- Drive presentation via [requestAnimationFrame](https://developer.mozilla.org/en-US/docs/Web/API/Window/requestAnimationFrame).
  Pause local play when hidden and reset the wall-clock baseline on return. Test high-DPI coordinates,
  right click, drag selection, wheel zoom, hotkeys, text entry and clearing held input on blur.

**Pass when** the same replay shows terrain, animated units, fog, selection and a working iced overlay.
Compare recorded views and reference frames. Throttle rendering, resize and hide the tab during replay.
The simulation trace must stay identical.

### 4. Make a fresh skirmish playable

- Add a fresh-game path for one fixed map, seed, ruleset and two seats. Extract the required setup from
  the desktop session, including terrain, starting units, visibility, diplomacy, AI initialization and
  victory. A restored save skips startup work that a new game needs.
- Adapt [game actions](../crates/ee_game/src/commands/game_actions.rs) into the same ordered game
  messages used by native play. Implement local admission and any host approvals before submitting a
  [batch](../crates/ee_sim/src/units/driver/offline_server.rs). The [recording](../crates/ee_game/src/sim_driver/input_tape.rs)
  starts **after** admission, so replay alone cannot verify click-to-command handling.
- Port the minimum HUD, pause, speed, result and restart controls. Begin silent. Add sound effects through
  [Web Audio](https://developer.mozilla.org/en-US/docs/Web/API/Web_Audio_API/Best_practices) after a user
  gesture, keeping the native [device thread](../crates/ee_audio/src/mixer/device.rs) off the web path.

**Pass when** a browser test starts from a clean profile, issues real orders, sees resources and unit
positions change, finishes against the Lua opponent, and starts a second match without a page reload.
Replay the admitted commands on native from the same start. Require matching checksums.

## Stream textures from Cloudflare

Measurements from the installed `open-media-bf3053b49` and `open-textures-4x-cb74e27` data sets.
File sizes exclude transport overhead. RGBA sizes assume four bytes per pixel before mipmaps, staging
buffers or additional CPU and GPU copies.

| Texture tier | PNG count | PNG MiB | RGBA MiB | When to fetch |
|---|---:|---:|---:|---|
| Original | 2,666 | 97.48 | 214.16 | Menu, HUD, first view, then on demand |
| 4× | 2,636 | 1,242.99 | 3,422.41 | Only after opt-in, for visible or soon-visible art |

All matched files have exactly 4× the width and height. Thirty originals have no 4× counterpart.
One further file, `volcano.png`, must stay original because its pixels are data.
Tables, AI and all translations take another 8.98 MiB and the models 113.33 MiB. Load required simulation
inputs, one locale and gameplay geometry before the first tick. Stream visual meshes and textures by
visibility and epoch. Download timing must never affect game logic or the simulation checksum.

The local `catalog` experiment built two deterministic JSON indexes. An independent check verified
all 5,301 entries against file dimensions, byte counts and SHA-256 digests. The 4× index excludes
data pictures. Use separate indexes so a player who stays on Original can skip the second entirely.

| Index | Logical entries | Distinct objects | PNG MiB after deduplication | JSON bytes | Local gzip bytes |
|---|---:|---:|---:|---:|---:|
| Original | 2,666 | 2,525 | 94.54 | 364,464 | 134,013 |
| Optional 4× | 2,635 | 2,539 | 1,210.40 | 367,484 | 135,935 |

The indexes include **74 animations with 235 frames** per tier. All have matching frame sets in
these packs. The [catalog tests](../tools/wasm/test_catalog.py) also remove one upgrade frame
and check that the entire animation stays original. Use numeric order for the 16 frames of
`sfx_fire3`. Keep dimensions per frame. The two `iwo_jimat` originals are 256² and 64². Their
4× files are 1024² and 256². A single size for the whole set would be wrong.

These are local measurements at gzip level 6. The interactive probe uses a one-entry manifest
containing both variants' metadata. It never serves the whole installed directory. Swapping
multiple frames together in the live renderer remains to be tested.

### Loading and switching

1. Reuse [`texture_resolution`](../crates/ee_game/src/app/settings.rs) with Original (`0`) as the
   default and 4× (`4`) as a saved choice. Show the download and memory tradeoff. The
   [desktop 2× mode](../crates/ee_game/src/gamecpp/preferences.rs) reads the 4× pack and drops one mip.
   Omit it from the first web release. A clean profile must issue **zero** 4× requests.
2. Extend the tested indexes with logical surface sizes, offsets, formats and release versions.
   Normalize separators and case. Reject duplicate keys.
   Follow [pack selection](../crates/ee_render/src/renderer/texture_files.rs) for mod overrides and
   data pictures. `colorpalette`, `waterpalette` and `volcano` stay original. Preserve `@1` and later
   frames, transparency and logical UI sizes. Switch animated sets together.
3. Replace the synchronous reads behind [`TextureLibrary`](../crates/ee_render/src/renderer/textures.rs)
   and [iced theme loading](../crates/ee_game/src/iced_ui/theme.rs) with stable logical handles.
   A pending download must stay distinct from a cached miss in `named_as`. Start with the
   [tested state machine](../crates/ee_play/src/stream.rs). Show an original first, keep it until
   a verified upgrade is ready and swap at a frame boundary. Never block input or the simulation.
4. Prioritize missing visible originals, visible upgrades and then nearby art. Coalesce duplicate
   requests. Cancel obsolete work and ignore stale completions using request generations. Missing,
   corrupt or interrupted upgrades retain the original. Opting out drops high-resolution handles.
   Failed originals need an explicit retry path and a safe placeholder.
5. Bound in-flight bytes, decoded image memory and GPU allocations separately. Pin the visible working
   set and evict least recently used upgrades first. Release decoded buffers after upload. Use
   [Cache Storage](https://developer.mozilla.org/en-US/docs/Web/API/CacheStorage) for verified compressed
   objects with version cleanup, quota handling and repair on failed validation.

### What the stress test changed

The first build decoded a 4096×4096 texture on the page and saw a 449 ms gap between animation frames.
The largest encoded file (6.33 MiB) also downloaded again on reload despite immutable HTTP headers.
The [revised path](../crates/ee_web/src/download.rs) transfers compressed buffers to a
[decoder worker](../tools/wasm/site/decode-worker.js) and reuses verified PNGs via Cache Storage.
This left an 82 ms gap in one 4096² run. The remaining problem was uploading 64 MiB of RGBA in one go.

The [upload experiment](../crates/ee_web_probe/src/page/upload.rs) now uses iced's atlas for small
images and uploads larger ones into a separate WebGPU texture in strips of at most 4 MiB per animation
frame. The last write makes the replacement eligible to draw. The browser tests observed each GPU
write, compared rendered bands with Chromium's PNG decoder and interrupted an upload midway. All
four pairs reloaded without a PNG request.

The [shared PNG reader](../crates/ee_base/src/png.rs) was converting each decoded row into a second
buffer, even for tightly packed RGB8 or RGBA8 pixels already in the right layout. It now reuses the
first buffer in those cases. A local comparison against the branch reader found identical pixels,
channels, frame dimensions and logical surface sizes for all **5,302** source PNGs across both packs.
The decoder's WASM linear memory after the 4096² upgrade fell from **138.6 to 70.4 MiB**.
The page remained at 10.3 MiB. These figures exclude JS buffers, GPU storage and the simulation.

| Test texture | 4× size | Upload steps | Response end to draw submission, median | Longest frame gap, range | Decoder MiB at 4× |
|---|---:|---:|---:|---:|---:|
| `basegrass_1_1` | 512² | 1 | 39 ms | 19–21 ms | 3.6 |
| `bld_house_06t@1` | 512² | 1 | 30 ms | 19 ms | 3.5 |
| `bld_priesttower_03t` | 2048² | 4 | 232 ms | 19–29 ms | 38.8 |
| `sfx_nukeblast` | 4096² | 16 | 495 ms | 18–22 ms | 70.4 |

All 12 cold runs passed. Each pair ran in three new Chromium profiles on a VM with concurrent
compilation and SwiftShader. The response-to-submission time excludes the network transfer and GPU
completion. The gap measurement covers the click through two frames after submission. The 4096²
median with staged writes and the previous reader was 756 ms. Start with one decode worker and a
shared upload budget across all textures. Test simultaneous loads on physical GPUs before setting
production limits. For 3D art where
the adapter supports BC compression, compare the game's [BC7 DDS path](../crates/ee_render/src/renderer/texture_blocks.rs)
with PNG. Retain PNG for unsupported formats, alpha-sensitive UI and CPU readers.

### Proposed Cloudflare layout

- Host the HTTPS loader and versioned WASM bundles on a static site. Put approved media in R2 behind
  a [custom asset domain](https://developers.cloudflare.com/r2/buckets/public-buckets/) with Cloudflare
  caching. Keep private content behind an access check if distribution requires one. Keep media out
  of Git under the [project distribution rules](../CLAUDE.md#data-and-release-rules).
- Address immutable objects by hash, for example `/original/<sha256>.png` and `/4x/<sha256>.png`.
  Use `Cache-Control: public, max-age=31536000, immutable` on public immutable objects only. Serve
  correct MIME types, including `application/wasm`. Configure [cache eligibility](https://developers.cloudflare.com/cache/how-to/cache-rules/settings/)
  on immutable paths because [default behavior](https://developers.cloudflare.com/cache/concepts/default-cache-behavior/)
  depends on file extension and skips JSON. Keep the mutable release pointer short-lived or revalidated.
- Allow the client origin via [R2 CORS](https://developers.cloudflare.com/r2/buckets/cors/) for GET
  and HEAD. Expose ETag if needed and set `Timing-Allow-Origin` for cross-origin measurements. Verify
  cold and warm loads, headers, cache hits, ranges if introduced, and rollback on a staging domain.
- Publish objects first, then immutable manifests and matching modules. Flip a single release pointer
  last. Pin one revision per running client and retain the old revision for existing sessions and
  rollback. Keep cache rules separate from authenticated APIs and saves.

The probe only served a local pair from an allowlist. No Cloudflare configuration, public buckets or
asset uploads were made.

## Persistence and release

Before wider testing, add versioned IndexedDB saves, preferences and export/import.
Handle [quota and eviction](https://developer.mozilla.org/en-US/docs/Web/API/Storage_API/Storage_quotas_and_eviction_criteria).
Test missing packs, a mismatched data version, failed writes, interrupted downloads and GPU device loss.
Serve WASM as `application/wasm`. Keep the loader, both modules and the manifest on the same release.

**Proposed performance gate.** On a named reference laptop at 1080p, target at least 30 fps during a
10-minute small match at normal speed with no growing tick backlog. Record cold and warm time to first
order, compressed bytes, peak memory for both modules, GPU allocations, frame times and worker message
volume. Set download and memory budgets from the first real map. Repeat starts to detect retained worlds.

## Internet multiplayer after replay parity

1. Start as a **joiner with a native host**. Reuse [build, data and mod checks](../crates/ee_lobby_api/src/game.rs)
   and the [lobby contract](lobby/openapi.yaml). Use browser HTTPS and
   [streaming Fetch](https://developer.mozilla.org/en-US/docs/Web/API/Fetch_API/Using_Fetch#streaming_the_response_body)
   for the authenticated event stream, preserving bearer headers and `Last-Event-ID`. Prefer same-origin
   hosting for the page and lobby.
2. Connect a browser WebSocket to the existing [ticketed relay](../crates/ee_lobby_server/src/relay/socket.rs)
   at `/v1/games/{gameId}/relay`. Reuse the binary codec, keepalives and
   [peer admission rules](../crates/ee_net/src/net/relay_host.rs). Separate the lockstep protocol from
   native sockets, Tokio tasks and blocking waits. Bound queues and [watch buffered bytes](https://developer.mozilla.org/en-US/docs/Web/API/WebSocket).
3. Extend [`sim_xplat.py`](../tools/sim_xplat.py) with browser-produced traces for the same revision, data,
   seeds and end times. Compare against Windows, Linux and macOS. Test browser-to-native and browser-to-browser
   games, including tab suspension, a slow peer, expired tickets, disconnect and mismatched content. Report
   the first divergent tick. Never skip lockstep ticks to catch up.

**Release gate.** Require full trace agreement and a completed mixed-platform match before allowing
cross-play. Include scripts that approach their memory limit. The same Lua VM uses fewer bytes for
some structures on wasm32. Two deliberate allocation failures in the [Lua tests](../crates/ee_sim/src/ai/lua_host.rs)
occurred at different instruction counts. A script could finish on just one platform near the limit.
Keep direct TCP/UDP, LAN discovery, editors, campaigns, arbitrary mods and mobile controls outside the first release.

## Original implementation sequence for the `rust` branch

1. Export a small view of a recorded game to the page. Pass stable IDs and presentation data,
   then render terrain and selectable units with original textures.
2. Prove that changing texture quality and cache state leaves the trace unchanged while the
   browser draws the replay. Measure frame transfer cost and peak memory on a physical GPU.
3. Add separate browser builds and a headless replay comparison to CI. Run the visual test on a
   WebGPU-capable runner and flag missing GPU coverage explicitly. Retain the desktop
   [Rust gate and live game checks](../CLAUDE.md#gates) for shared code.
