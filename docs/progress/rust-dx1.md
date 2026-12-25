# rust-dx1: retiring `dx7/`, `gx/` and `ge/`

Lane `rust-dx1`, base `183c9ea6aa`. It finishes "Delete the retired emulation layers" (step 5 of R4) of
[renderer-simplification-plan.md](renderer-simplification-plan.md). R0-R3 and R4.1-R4.5 are done: every 3D pass, the
world's 2D and the pointer are drawn by `renderer/`, the models and textures they use are the renderer's, and the
graphics system is an object (`renderer::system::System`), not a global. What is left of the three layers draws
nothing: it owns the textures the passes draw into, puts them on the window, and keeps records nobody reads.

## Survey (at the base)

Size: `wc -l crates/ee_render/src/{dx7,gx,ge}/*.rs` = 20,858 lines, tests included (`dx7` 7,159, `gx` 6,110, `ge` 7,589).

### What the layers still do that `renderer/` does not

| Need | Where it is | Who needs it |
|---|---|---|
| The frame's colour and depth textures, at the mode's size x the render scale | `dx7::raster` activation, `gx::directdraw::create_surface` (`render_scale`) | every pass |
| Clear colour and depth, inside the view | `dx7::raster::clear`, `clear_z`, `gx::device` | `rts/graphics.rs`, `change_screen` |
| Put the frame on the window: v-sync, frame limit, gamma, overlay | `show_scene` -> `gx::gx` `flip`/`blt` -> `renderer::present` | the frame, the iced overlay |
| Read the frame back | `gx::gx::read_frame`, a surface lock | the capture hook, screenshots, `render_to` |
| Modes, the game's size, the window | `gx::modes`, `dx7::screen`, `dx7::scrobj`, `ge::smallobj` | the settings, the start-up, `window_pump` |
| Frames a second | `raster::update_frame_stats` | the HUD's frame rate text |
| `--no-render` (`EE_GX_NULL3D`): 3D only in key frames | `gx::device` | the AI gates |
| Two pictures read as data (`ColorPalette.png`, `Volcano.png`) | SystemMemory surfaces, locked | `db_media`, `effect_host` |
| `strtoul`, `atof`, `%g` | `gx::cformat` | the EE-SIM options, the editor; nothing graphical |

EE-SIM has no null device of its own: it runs the same start-up on the same GX (hence the Vulkan adapter it needs),
with a window that is never shown, and `next_frame` never draws.

### What they do that nothing uses

- **The GE texture manager and `GETexture`** (`ge/texobj.rs`, `texobj_tex.rs`, `texture.rs`, most of `managers.rs`).
  Its only loader is `db_media::button_load_texture`, and nothing ever reads a button's texture: the HUD's icons are
  iced's (`iced_ui/hud.rs`). It decodes the PNG and uploads it under the graphics lock, from the physics thread too.
- `dx7::raster::Flavor::Hal` and the card quirks: only `Tnl` is made. Direct3D's device list has one entry, always.
- About 30 render states of `EeGeRastScreen`, written and never read (the scene's are `renderer::scene_state`).
- GX text (`cfg(test)`), the surfaces' text locks, colour keys, partial blits to the window (`window_image`): the
  save-under pointer and the old UI's 2D draws needed them.

### What stays, elsewhere

- The bilinear reduction (`dx7::filter`) builds the renderer's MIP levels, so the 4x textures' pixels depend on it bit
  for bit. It moves beside `renderer/textures.rs`, unchanged. The pack's rules (which file, how many levels dropped, the
  logical size) are already `renderer::texture_files`; `ge::texobj_tex` called them, it did not own them.
- `gx::modes`, `gx::cformat`, the log, `DisplaySettings`, `ge::smallobj` (the published window size), `ge::light`,
  `ge::model_geom`, `ge::pixel`: live code in the wrong folder.
- `golden_math.txt` checks `ee_base::math`, which the simulation uses: its test moves, it does not go.
- `gestate.rs` (typed enums) is outside the three folders and in use all over `gfx/`.

## Slices

Each deletes something. The order goes from what has no reader to what every frame needs.

1. **The texture manager** (done, below). `GETexture`, `GETextureManager`, their shells, the button textures. The two
   data pictures become decoded pixels, without a surface or the graphics lock.
2. **The dead paths**: `Flavor::Hal`, quirks and device list, the unread render states, GX text, text locks, colour
   keys, window blits.
3. **A frame target in `renderer/`**: colour, depth, clear, present, read-back; the screenshots and `render_to` read
   it. Deletes the surfaces, the rasterizer and screen objects (`dx7/`), `ge::{cppobj,rastobj,startup}`, most of `gx/`.
4. **The survivors move** to where they belong and the three folders go.

Not in the lane: `gfx/`, except where it calls the three.

## Done

### Slice 1: the texture manager

`wc -l` over the three folders: 20,858 -> 16,641. `git diff --shortstat` of the slice: 219 insertions, 26,088 deletions
(20,856 of them the two golden traces of the C++ manager, whose subject is gone).

- Gone: `ge/{texobj,texobj_tex,texture,managers}.rs`, the texture shells of `ge/cppobj.rs`, `ee_game`'s
  `gamecpp/texture_manager.rs`, the settings' "MIP filter" call that told only this manager, the PNG loading of
  `openformats/surface_file.rs` (only screenshots are left there).
- A button no longer decodes and uploads a picture nobody draws. Its `load_media` only counts its uses, for the debug
  media dump. The rest of that chain (`ee_sim`'s `upgrade_media.rs`, `uc_media.rs`, `node_media.rs`) feeds nothing else
  and can go with `units/`.
- `ColorPalette.png` and `Volcano.png` are decoded by `openformats::find::find_data_picture`. Building a volcano during a
  cast no longer locks the graphics system.
- The pack (which file, how many MIP levels dropped) was already `renderer::texture_files`; its tests and
  `gamecpp/texture_pack_scan_tests.rs` stay. The settings no longer keep a second copy of the pack's state.
- The debug media dump lost its "Texture Manager - Current Loaded Files" section.

Checked:

- Pictures: `tools/render_compare.py run --set core` under Xvfb with lavapipe, the base's build against the slice's
  (before the merge of origin/rust at `2e1867c3c2`): all 27 frames of the 6 sessions 0.0000% different, largest channel
  difference 7. The base against itself: 21 frames, 0.0000%, largest 8 (its editor session timed out on a busy machine).
- `lobby::shell::tests` has a race that is older than this lane: `a_run_ends_once_and_a_launch_returns_once` and
  `dialogs_are_answered_by_their_own_kind` both `reset()` the process-wide shell. The two alone, on 2 threads, failed
  220 runs of 400; on 1 thread, none.
- After the merge of origin/rust: `cargo check` and clippy over the workspace, rustfmt, the library tests of `ee_game` (2,405)
  and `ee_render` (836) pass. The merged build's pictures: all 27 frames 0.0000%, largest
  channel difference 7. Its editor session needed four tries ("no frame presented within 15 s" on a busy machine, as the
  base's had).
- Not checked: the 4x texture pack (not on the machine), Windows, macOS.

### Slice 2: the dead paths

`wc -l` over the three folders: 16,639 -> 15,268. Nothing here was reachable in a game.

- GX: text (built only for its tests), colour keys and the premultiplied blend, partial blits to the window and the CPU
  copy of the window's picture, `EE_GX_STATS`, `EE_GX_CHECK_PRESENT`, the golden files no test read. A whole frame
  blitted to the primary surface still becomes a present, as before.
- The rasterizer: `Flavor::Hal`, the card quirks (alpha modulation is always there), the device identifier, and the
  video-memory query. That one always answered 512 MB, so the settings never left a mode out because of it.
- `EeGeRastScreen`: the 20 or so states that were written and never read. `wait_for_vsync` stays.
- `ee_game`: the graphics messages 0x40b, 0x40e and 0x40f (vsync, overdraw, no textures), which nothing sent.
- `ge::pixel`: storing a frame into a locked surface (nobody called it).
- Left for slice 3, which deletes their files whole: the surface objects' colour key, text lock and restore. The golden
  replay of those objects keeps a digest for every step, made by the C++, so they cannot go one by one.
- `CLAUDE.md` still names `EE_GX_STATS`; only the owner changes that file.
- Pictures against the base: all 27 frames of the 6 sessions identical, largest channel difference 0. The editor session
  passed on its second try, with the longer wait for a scene's frame.

### Slice 3: the frame target

`dx7/` and `gx/` are gone, and the surface, screen, rasterizer and start-up objects of `ge/`.

- `renderer/display.rs` owns the frame: a colour and a depth texture, the clears between the passes, the read-back.
  `renderer/system.rs` joins it to the renderer and the presenter: `open_display`, `attach_window`, `make_frame`,
  `begin_scene`, the draws, `show`, `close_display`.
- `renderer/settings.rs` holds what other threads read (the modes, the frame's size, the view, the frame rate) behind its
  own small lock. A reader no longer needs the graphics system. No other lock is taken under it.
- `window.rs` has the game window, `openformats/screenshot.rs` the picture files, `renderer/filter.rs` and `modes.rs` the
  MIP reduction and the video modes, moved with their golden files.
- There are no surfaces to lose, restore, lock or count: the graphics thread's release queue and its restore path went
  with them.

What differs, on purpose:

- The first frame after a change of screen shows the UI one frame earlier.
- A screenshot in a 16-bit mode keeps 8 bits a channel; the 565 surface it came from is gone.
- Frames that are not shown (a minimized window) wait for the GPU like the shown ones, two in flight; GX allowed eight
  submissions.

Checked (d4fec742cd's build against the slice before its merges, 6150b8e871, under Xvfb with lavapipe):

- Pictures, core set at the default size: all 27 frames within tolerance; one channel value in one frame differs by 1.
- The render scale off and forced to 2, `stone` and `revealed`: all 17 frames within tolerance at each scale, largest
  channel difference 7. The window must have the desktop's size (`--config display.window_width=1024 --config
  display.window_height=768` on a 1024x768 screen), or the game draws unscaled whatever `EE_GX_RENDER_SCALE` says: the
  first runs lacked that and proved nothing. The two scales differ from each other in 1.4 to 4.5% of the pixels.
- A window resized to 800x600, 1200x900, 1000x500 and 1024x768: both builds stretch the game's picture over the window.
- F9 twice in a live game, on the merge with be85afd5a3 (adcbc1dac8): each file has the picture shown at that moment, and
  the game goes on.
- Not checked: pictures of the merged code, F9 after the second merge, full screen (the test build is never full screen),
  the 4x texture pack (not on the machine), Windows, macOS.

### Slice 4: the survivors move

`ge/` and `geval/` are gone, so none of the three folders is left.

- The GE math's golden test sits beside the math it checks (`ee_base/src/math/`), the pixel formats are
  `ee_data::pixel` (with tests of their own), the viewport is `ee_sim::geom::viewport`, which the simulation already had.
- `gfx/light.rs`, `renderer/model_geom.rs` and `renderer/vertex_color.rs` hold the light, the frames of a model and the
  packed colours.

### Slices 5 and 6: owners instead of statics

`ee_render` had 23 statics outside its tests. Three are left, all of the `EE_TEXTURE_PACK_LOG` diagnostic
(`renderer/texture_pack_log.rs`): the texture lookup and the UI theme that write to it have no owner at hand.

- `GameMedia` (reached through `Graphics` without the graphics lock) owns the fill capture and the live effects:
  the effect arena, the map's effect regions and the render queues, with the game's answers they were made with.
  `LiveEffects::new` takes those answers, so an effect can no longer run before they are registered.
- The effect batches belong to the `Renderer`, the planes' models to the `GameScene`, the window's size to the window.
- An effect is named by an `EffectRef` (its id and the live effects it is in); a holder outside the frame, such as a
  storm, keeps an owned `EffectLink`.

### Slice 7: handles and names

- Textures of the terrain plan and the render queues are `Option<AnimatedTextureId>`. The plan still orders them by the
  id's number, as before.
- The fill, the capture, the picker and the effects name units, players, classes and graphic objects by `UnitHandle`,
  `PlayerHandle`, `UnitClassHandle` and `GraphicObjectHandle`; an effect's sounds are `SoundNode`. The capture's digests
  still write the numbers, so its records keep their meaning.
- `EeAppCameraFields` and `EeAppCameraKey` were the last records of the crate with `mFoo` names.
- ee_sim's own calls (`retain_effect_unit`, `farm::install`, `UnitView::from_world_handle`) still take a `u64`; the
  effects convert where they call them.

### The texture tables' lock

The graphics thread held it through every pass, the submit included, and a submit can take as long as the GPU does. A
loading thread waited for it, and the tick waited for the loader (sim-no-locks' stacks). A pass now takes the views of
its textures first (`TextureLibrary::views`, which also uploads new ones) and draws with its own copies, so no pass
holds the lock while it records or submits. A texture dropped meanwhile is still drawn, as wgpu keeps it alive.

### Checks of slices 4 to 7 and the lock

- Pictures at 036d9fe1d9 (slices 4 to 7, the lock, landing 942f1ee738), core set at the default size: all 27 frames
  within tolerance of the build before slice 3 (d4fec742cd), largest channel difference 5. This also covers slice 3 as it
  landed. Against slice 3's own merged build: 21 of 21 frames within tolerance; that build's editor session failed.
- That failure is "no frame presented within 90 s" for the second picture of an editor scene: see "The editor's missing
  frames".
- Not checked: pictures after the merge with f1392b0a54, a live game, Windows, macOS, the 4x texture pack.

## The editor's missing frames

The scenario editor showed a frame every few seconds, or none for minutes. Its load thread slept one millisecond a round
inside a command on the World, that is under the World's write lock (since 76194087f7). New readers wait behind waiting
writers, so the graphics thread, which only tries for its read lock, seldom got it. The software driver was idle.

Now the thread waits on its queue and enters the World only for a job. The time from the harness asking for a frame to
getting it, over the eight pictures of the core set's editor session, on the same busy machine:

| Build | Sessions | Time for a frame |
|---|---|---|
| 036d9fe1d9, before | 3, one of them failed | 2.8 s to more than 90 s |
| ae12fbad5d, sleeps without the World | 3 | 0.5 to 0.9 s |
| b6c98a4dd2, waits on its queue | 2 | 0.5 to 0.8 s |

The editor exercise without its test game (b6c98a4dd2: opened, used, closed, then the campaign editor) passes, so the
request to quit reaches the waiting thread. With its test game it stops at Return to Editor, with either build: another
bug, in the wait for the media loader.

## Reading an effect's head

`EeGfxEffectAsk::head` lent the head, and an `if let` kept the loan for its whole block: an emitter with a sound read it
again there and the game stopped (1d609c9de3, fixed in ee83d20bd0). `head` now gives a copy without a way to write to
it, and `edit_head` changes the effect's own. Three tests step
an emitter, an impact and rain through the game's own answers.

An emitter's test fails with "RefCell already borrowed" when `head` lends again, and passes with the copy.

## Uploads outside the texture tables' lock

The first use of a texture read its file, built its MIP chain and uploaded it while it held the lock that every loader
needs. `TextureLibrary::named` and `TextureLibrary::views` now hold it only to look a texture up and to put the finished
one in. When two threads load one name, the first texture stays.

How long threads waited for the tables and how long one of them held them, with a test-only log around the lock, in
two windowed games each (seed 5, two computer players, Small, 480 game seconds at twice the speed, software driver):

| Build | Two loader threads waited, all together | Longest wait | Longest hold by the graphics thread |
|---|---|---|---|
| Without the lock change and this slice | 260 ms and 246 ms | 52 ms and 51 ms | 130 ms and 109 ms |
| With both | 0 and 0 | 0 | below 0.1 ms |

The loader threads asked about 595 times a game. A third thread never waited in either build. With both changes the
graphics thread waited once for 32 ms in one game, although no thread held the tables longer than 0.1 ms: most likely
the busy machine had taken a thread off its processor.

Pictures, 0246f1ec3c against the same base without the lock change and this slice: the 9 stone frames and the 8 of the
revealed map agree (largest channel difference 6). Against 036d9fe1d9 all 27 core frames
agree but stone-later-mid, stone-volcano-later (its crater check fails) and map-home-later. The next section says why.

## Three core frames changed with a computer player's script

In stone-volcano-later the lava pool is the same, the rock above it hangs a little higher, and a second rock with its
flames and smoke is missing. No drawing code did it. `render_compare` plays with the checkout's `data/ai`, and ebc298f42b
(Classic staffs berry bushes that share a drop site) lets the computer player send two citizens elsewhere at 130 s of
game time: another game from there on. The likely link to the rocks is the random series that both draw from; that link
was not traced.

One build (38a031aec3), only `data/ai` exchanged; "old" is the run of 036d9fe1d9, "new" the later base's:

| `data/ai` of | stone-later-mid, stone-volcano-later | map-home-later |
|---|---|---|
| 036d9fe1d9 | old | not played |
| 97e9ea6695, the commit's parent | old | old |
| ebc298f42b | new | new |
| 38a031aec3 | new | not played |

Each entry means equal to that run within 0.0001% of the pixels (largest channel difference 8) and different from the
other. So the code between the two builds changes none of the three frames.

## Locks, atomics and statics of ee_render

Every one outside the tests, with its threads and verdict. "Graphics" is the graphics thread, "sim" the physics thread
that runs the tick, "UI" the UI thread, "loaders" the threads that load a session's media.

### Gone

| Was | Now |
|---|---|
| Six mutexes of `GameScene` (environment, clocks, light, light slot, area textures, cliffs) and its `Arc` | A plain struct in `Renderer`. The sim's resets and fades arrive as messages (`SceneChange`), and the frame copies what the terrain needs (`FillScene`) |
| `FillCapture`: a `OnceLock` around a `Mutex<File>` | An enum in `Renderer` |
| The camera's locks for its fields, its path and its last values | One, `GameCamera::record`: a reader no longer sees the fields of one step with the path of another |
| The effect manager's lock for the goal markers | One lock for both. The markers are taken out while they call the game, so no lock is held there |

### Kept

| Lock or atomic | Written by | Read by | Why it stays |
|---|---|---|---|
| `Graphics::system` (`renderer/system.rs`), `Mutex` | graphics, for a whole frame; loaders and UI between frames | the same | One GPU device, and media are loaded beside it. The holder below stops a second lock by the same thread |
| `Holder` (`holder.rs`), `AtomicUsize` | whoever takes `Graphics::system` or the texture tables | the same | Turns a thread waiting for itself into a panic with a name |
| `TextureLibrary::tables` (`renderer/textures.rs`), `Mutex` | loaders, the "graphic media" thread, graphics | the same | Loaders add textures while frames look them up. Held only for a lookup or an insertion, below 0.1 ms measured |
| `BuiltCounts` (`renderer/built_models.rs`), `Mutex` | sim and loaders queue the changes of a model's use; graphics applies them | graphics | A model's holders are dropped on threads that may not wait for the renderer |
| `GameMedia::scene_started` (`media.rs`), `AtomicBool` | the start and the end of a scene | the preload thread, which waits for it | One flag, no lock |
| `ModelCache` (`model_cache.rs`), three `Mutex`, one `RwLock` | loaders, the "graphic media" thread, graphics | the same | Models are loaded while a frame draws others. Not looked into further: the fuzz lane works there |
| `GraphicMedia::loader`, `loaded` (`gfx/gobj_media.rs`), `Mutex`; `asked`, `AtomicBool` | loaders, the "graphic media" thread | graphics | The first drawing of a graphic asks for it, another thread loads it. Not held during a load |
| `TICKING`, `TOLD` (`media.rs`), `thread_local` | the thread that runs a tick | the same | Refuses a tick that waits for one of the renderer's tables |
| `LiveEffects::arena`, `regions` (`gfx/effect_arena.rs`), `Mutex` | sim; loaders of a saved game | sim, graphics | The sim makes and moves effects while a frame walks the last tick's |
| An effect's cell (`gfx/effect_arena.rs`), `ReentrantMutex<RefCell>` | sim | graphics | Locked one effect at a time, so a frame that draws one does not stop the others |
| `LiveEffects::queues` (`gfx/effect_arena.rs`), `Mutex` | graphics; whoever ends a scene empties them | graphics | Whoever ends a scene holds the World and must not wait for the renderer, so the renderer cannot own them |
| `EeGfxEffectManager::containers` (`gfx/manager_obj.rs`), `Mutex` | sim, UI (the orders' markers) | sim, UI | Never held over a call into the game |
| `GameCamera::record` (`camera.rs`), `Mutex` | UI and input, the sim's cinematics | sim, graphics, UI | The camera is moved by input and by scripts |
| `GameCamera`'s viewport and projection, `RwLock` with a number each; `zoom`, `AtomicU32` | graphics | sim, UI | The sim refreshes its copy only when the number has changed |
| `GameWindow` and its size (`window.rs`), `Mutex` and `AtomicU64` | the main thread, UI | graphics, UI | winit's events and the frames are on two threads |
| `DisplaySettings` (`renderer/settings.rs`), atomics and one `Mutex` for the screen mode | UI | graphics | Settings changed while frames are drawn |
| `MouseSignals` (`view/cursor.rs`), atomics and one `Mutex` for the motion | the main thread, input | graphics, input | The pointer moves while a frame is drawn |
| `done` flags (`renderer/present.rs`, `renderer/display.rs`) | wgpu's callbacks | graphics | wgpu calls back on a thread of its choice |
| `LEVEL`, `PACK`, `SEEN` (`renderer/texture_pack_log.rs`), statics | the texture loader, the interface's theme | the same | The texture pack's report, off by default. The theme and the fallback pictures report without an owner to ask; passing one to them only for a diagnostic is not worth it |

`openformats/find.rs` borrows a lock of its caller (the data path) and has none of its own.

### Checks

At bc694d2715 (with landing-b16 c22d5319ed), on Linux:

- Core pictures against rust with the menu's repair, the same scripts (0a768e61): 26 of 27 frames equal. In
  `stone-volcano-later` 560 colour bytes differ by one level, at the volcano; that frame also varied between runs before.
- A tour in a window, seed 4: menu, a random map, input, selection, orders, scrolling, a volcano and a hurricane. No
  graphics error.
- Tests: all of `ee_render` (676), `ee_game`'s for start-up, loops, camera and input (415). Clippy of the workspace.
- Not checked: Windows, macOS, the 4x texture pack, a game over the network.

## Numbers that stood for something

### The effects' files

An effect's `load` and `save` took `EeGfxEffectFile`, a table of six functions over a raw context, and gave the
original's error numbers. They are generic over `ee_base::fs::FileIo` now (`FsFile` and `FsWrite`, what every open file
and memory buffer has) and give `ee_base::fs::Result<()>`, so an error ends a load with `?`. The numbers stay in the
error (`Error::code`) for the save's messages. A save writes the same values in the same order.

- `ee_base/src/fs/effect_file.rs`, the six wrappers in `fx_world.rs` and the two that only its tests used are gone.
- The tests' three files (`gfx/effect_file_mock.rs`) give the real errors: `EndOfFile` for a read past the end.
- One difference, in a damaged file only: a whole number that ends in the middle of its four bytes is an error at once.
  Before, the missing bytes were zero and the next read failed.

### The scene's states

- Lighting, fog, alpha tests, specular light and colour keys are `bool`s; what a vertex's colour comes from is
  `ShadingSource`; a blend's factors are `BlendFactor`s, and a depth test and culling the enums of `gestate.rs`. The
  pipelines' keys hold the same types (`renderer/model_pass.rs`, `effect_pass.rs`).
- A lighting set-up is a list of `LightingOp`s, each with its values. It was one struct with a number for the operation
  and fields that meant something only for some of them.
- The labels' font is a `LabelFont` and the frame rate setting a `FrameLimit`. The settings file keeps its numbers.

### The effects' operations

- An operation gives `OpResult`: done, or a `Stop` (`Ended`, `Unseen`, `NothingShown`, `NotMade`, `Failed` with the
  file error). It was 0, 7, 9, 10 or an error's number. The manager looks at `Ended` only.
- `aged_step` gives the simulation's `AgeStep`, `timed_step` whether the effect moved.
- `EffectStore` is generic over its owner's id of an effect: the renderer's `EffectId`, the headless server's own
  `HeldKey`. `EffectKey` was a `usize` with 0 for none; an absent neighbour, head or lookup is `None` now.
- The pointed-at unit and object of a frame, a tile's water off the map, a marching line's end unit without one: `None`,
  not -1.

Left as numbers: a goal marker's effect handle (0 when none was made: the destruction queue is saved with it), an
effect's region (-1, in saves), `MouseSignals`' pictures (the
owner of the pointers' list is `ee_game`).

### Checks of the results, states and ids

At a6b911c930 (landing-b20 931f3da5e6 merged), on Linux: `ee_render` 684 tests, `ee_sim`'s for storm, weather, effects
and environment 332, `ee_game`'s for `gamecpp`, preload, input and the fixture 436 (1 ignored), clippy of the workspace
without warnings.

The core pictures of this slice and of step 1 below, as one program (a30a8f7c0e) against the one before them
(20261223-164916 against 20261223-115853, scenes stone, industrial, middle and revealed): 20 of 21 pictures are the same
byte for byte. `stone-volcano-later` differs in 1,495 bytes by 2 levels at most, which it does between runs of one
program too (below). The editor's four and the nano scenes' two pictures are the same byte for byte.

## The volcano's puffs vary by themselves

`stone-volcano-later` is the one core frame that differs between runs of the same program. All of the difference is in
two smoke puffs over the crater; every other pixel was the same in all 15 runs looked at (2026-12-23).

| Program | Runs | Lower puff: form A | form B |
|---|---|---|---|
| landing-b17 at the set's speed (4x), three of them with a frame limit of 12, 25 and 60 | 6 | 6 | 0 |
| landing-b17 at half speed | 2 | 0 | 2 |
| the locks' slice merged with it, 4x | 3 | 1 | 2 |
| the same at half speed | 2 | 1 | 1 |
| two older builds, 4x | 2 | 2 | 0 |

The upper puff had 10 forms in the 15 runs. The largest difference of a colour byte over all 105 pairs is 6, below
`render_compare.py`'s tolerance of 8.

- Ruled out: the drawing rate as such. A run at 12 frames a second gave the same bytes as one without a limit. The locks'
  slice is not the cause either: the older program makes both forms.
- Not shown: that both forms are equally frequent at 4x, where the older program made only A.
- The cause is not known. Not looked into: a particle joins its map region when a drawn frame has moved it
  (`particle_step` in `gfx/effect_state.rs`, `move_to_region` in `gfx/effect_obj.rs`), so the order in which puffs
  over each other are drawn may depend on timing.
- So compare this frame by several runs of each program, not by one.

## Half-transparent texels follow the drawing order

A frame's units are drawn in the order of their texture's id. A half-transparent texel (a pitchfork's tines) blends with
what is drawn already and writes the depth, so what comes later behind it stays hidden.

- Repaired: a mod's textures got their ids from the threads that load and make them, so the same start could give
  either picture. Units are ordered by their graphic's own texture now, as without mods.
- Left: the own ids are fixed for one start (one thread, one list), but not between games. A technology's graphics come
  when it is researched, a few at their first drawing, and a second match may reuse freed ids. So the same scene can
  show the building or the ground behind such a texel. It is the original's rule, and only the picture is concerned.
- The remedy, for the new renderer: draw the half-transparent parts after the opaque ones, by depth.
- Models that are seen through as a whole (a cheat, a cloaked unit) are drawn after the others, from far to near, since
  "Blend what is seen through from far to near". That doesn't help a half-transparent texel of a solid model.

## Next: the old style inside `gfx/`

`gfx/` itself is gone since the last step (25 December 2026). Its files are in two folders: `scene/` has the draw list
and what is put into it (units, map objects, shadows, sky), `effects/` the effects, without `effect_` in their names
(`gfx/effect_smoke.rs` is `effects/smoke.rs`). These files got another name: `effect_batch.rs` is `scene/quad_batches.rs`,
`effects.rs` `scene/quads.rs`, `models.rs` `scene/rings.rs`, `raster.rs` `scene/draw_names.rs`, `raster_direct.rs`
`scene/tables.rs`, `ro_units.rs` `scene/units.rs`, `effect_obj.rs` `effects/effect.rs` and `manager_obj.rs`
`effects/live_effects.rs`. The types lost their prefix `EeGfx`. This text and the other documents keep the names of their
time; `git log --follow` finds a file's history.

The folders are gone; what is left is how the draws reach the renderer. One step a batch, each against its own base's
pictures, and each commit says what a mod could do or no longer do after it.

1. Done. `gestate.rs`: `SurfaceType` and `StageOperation` are gone (a texture load says what it wants as the renderer's
   own `TextureRequest` and `TextureStage`), `TextAlignment` is the scenario editor's.
2. Done. The recorders of `ee_game`'s `ro_models.rs` (`held`), which existed only outside the tests, are methods of the
   graphics system (`renderer/recorders.rs`), with tests that run them.
3. Done. The raster table (`EeGfxRaster`, 16 function pointers) is gone: a draw list's replay calls the recorders. The
   view's projection, the units' lighting and the zoom lock are values of the frame (`SceneSettings`), and the texture
   library knows its own source of pictures (`TextureSource`, `gamecpp/pictures.rs`).
4. Done. The effects' answer tables (`EeGfxEffectWorld`, the 3D and 2D answers, `EeGfxManagerWorld`) are gone: what only
   reads the World reads it (`gfx/effect_world.rs`, `goal_reads.rs`), and the rest, sounds, the player's settings and the
   pictures, is one trait of 11 functions, `EffectGame` (`gfx/effect_game.rs`), which `ee_game` implements once.
5. Done. A draw carries its whole state (`ModelState`), and a batch states its own. Every effect starts from what its
   pass sets, not from what the effect drawn before it left. `gfx/effect_states_tests.rs` lists what each kind takes
   from its pass; the rest it says itself. Two draws can look different by it:
   - The exhaust trail (kind 0x3) and the virus (0x42) never said how they are shaded: they took what the effect
     drawn before them had left, and which that was is not known. They now say it: the material's colour, as the
     other effects of their pass.
   - What is drawn after a volcano in its pass keeps the pass's depth range. The volcano left its own there.
6. Done. A draw of a unit, an object, a ghost, a ring or a shadow is one value, `PosedModel`: the model with its whole
   pose and states (`renderer/posed_models.rs`). The bars are rectangles with their own colours. Two faults ended with
   it: a foundation, a ghost or a remembered building showed the turret's turn or the gate's slide of the last building
   of its model, and the scene lost its fog from the outline of a building being placed until the end of the frame.
7. The sky, clouds and stars were the renderer's already.
8. Done. Each pass of the 3D scene starts from its own states (`renderer/scene_pass.rs`). The shared `SceneState`, the
   model operations of the draw list and what gave a model back after a draw are gone.
9. Done. An effect is what all have (`EffectBase`) and its kind's own state (`EffectState`, one variant for each family
   of kinds). The save format is the same.
10. Done. The fill makes a value for each unit and object of the frame (`RenderUnit`, `RenderObject`, `RenderGhost` in
    `frame/render_lists.rs`) and the drawing takes it as it is, without the World or the table of graphics. The pools,
    whose entries kept what an earlier frame had left, are gone: a remembered building stood in the scaffolding of
    another player. The recorder of the fill (`EE_RENDER_CAPTURE`, RFIL, `tools/rfil.py`) went before: it compared the
    fill with the C++ one, which no longer exists.
11. Done. What reckons without drawing is out of `gfx/`: the camera's math, sight, picking, the selection box, the pointer
    and the mini map in `view/`; the scene's clocks and environment, the walk over the tiles and the fill of the units
    in `frame/`. Files moved, nothing else.
12. Done. An effect is drawn from what its queueing took of it (`gfx/effect_draw.rs`): its state, the facts of its graphic
    effect and the pictures of its graphic objects (`EffectPictures`). A draw cannot ask the World or change the effect,
    and it is not one of the effect's operations any more. Each kind says in one place in which part of the frame it is
    drawn (`EffectKind::queue`). `EffectPictures` has no answer of its own for anything: a program that lacks one does
    not compile. The fault under the rally flags was such a missing answer.
    - For a mod later: a kind's draw needs only the snapshot, so a kind that is described by data can be drawn beside
      the built-in ones. It can choose its part of the frame, but it cannot look at the World while it is drawn.
    - Gone, because nothing reached it: the goal's time left over its icon (nothing ever set the time, in the original
      either), the shells' second way to be drawn, and the queue drawn with the units' labels.
13. Done. The states that an effect is drawn in have names (`Look` in `gfx/effect_draw.rs`): added to what is behind it,
    blended over it, or solid. A draw says its look and changes only what differs from it. Nobody asks for the current
    states any more: a draw's fog is its pass's, whatever its pieces have switched off before.
    - For a mod later: a look is a value of four parts (depth, blending, shading, light), which a table can hold.

14. Done. What an effect asks the World is written beside the effect. Two traits had 46 and 84 questions for all kinds
    together, nearly all with an answer of their own, and each test's host had to answer eight questions that its effect
    never asks. Now there is one trait for what every effect does, eight for the questions of several families
    (`gfx/effect_host.rs`) and one for each family's own, none with a default answer. One type answers them all in the
    game (`LiveHost` in `gfx/effect_live.rs`), for flat and standing effects alike, and one function there hands an
    operation to its family. Each family's `Load` and `Save` stand beside its state.
    - For a mod later: a family's trait is the list of what its kinds may learn from the World. A kind described by data
      gets the questions of the family it is built on, and no others.
    - Gone, because nobody asked: the vent's lists and the flat effects' point on the ground.
15. Done. What can happen to an effect is `EffectOp` (`gfx/effect_op.rs`): it starts (`EffectStart`: on a unit, at a
    point, along a line, at a transformation, between two points, at a mouth), is set up, repaired, rebuilt, stepped or
    queued. One enum had mixed that with the constructors of the original's classes and with the save's two halves, and
    every family ended in `_ => Ok(())`. Now each names what it does nothing for, so a new operation does not compile
    until every family has an answer. A load and a save are tasks of their own (`EffectTask`).
    - For a mod later: the six operations and the six ways to start are what a kind described by data has to answer.
16. Done. The kinds of graphic effects have one name each, in one place (`GraphicKind`, `ee_sim`'s
    `world/graphic_kinds.rs`). They had up to three in `gfx/`, one more in `ee_sim`, and were bare numbers in the tables
    of entry points, saves and queues; two kinds were both called LINEAR_PROJECTILE. It stays a number, since a mod's row
    may name a kind that the game does not know.
17. Done. The game's answers to the effects are methods of `LiveHost` themselves. Twenty-six functions in
    `gfx/effect_obj.rs` stood between, left over from a table of function pointers; that file now holds the effect as an
    object, not what its families ask.
18. Done. What a goal marker shows, which command a confirmation answers and whether a saved effect had a unit are types
    (`MarkerType`, `Confirms`, `CommandPicture`, `Option`); they were numbers with a meaning of their own.
19. Done. Each family's state, steps and save are in the family's own file. `gfx/effect_state.rs` held those of nine
    families in 1,900 lines; it holds now what every effect saves. New: `effect_particle.rs` (one flying particle) and
    `effect_damage.rs` (a damaged unit's fires). `effect_common.rs` is gone.
20. Done. The numbered columns of a row (`mParam1` to `mParam11`, `mIntParam1` to `mIntParam3`, the two flags) have a name
    where a family reads them: a tracer's `leave_age`, a particle's `gravity`. The row itself keeps its columns.
    `docs/DATA_FORMATS.md` section 3.4 has what each kind reads in them, for who changes `dbgfxeffects.csv`.
21. Done. The scene's own textures and models have names (`SceneMedia` in `gfx/ro_media.rs`) where a table had numbers.
    Two textures that were loaded at every start and never drawn are not loaded any more. A built mesh's vertex holds
    its values as `Option`s instead of a number whose bits said which of them count.
22. Done. The last numbers and bits of a frame's values are types: the bars over units (`Bar`), the outline of a building
    being placed, whom a label goes to (`LabelTargets`), how buildings that hide units are drawn (`HiddenUnits`, whose
    setting is called `hidden_units` in the frame's environment as well), which way the light fades and the film's bars
    move. A model that is not there is `None` everywhere. The render states' enums have no numbers of the old driver any
    more, and seven blend factors that no draw asks for are gone. The comments of the scene and the effects say what the
    code does; the addresses and class names of the original are gone where they explained nothing.
    - For a mod later: nothing changes. No table names any of these values.
23. Done. The game's camera holds its two units by their ids (`CameraSlot`, `Option<SavedUnitId>`), and its update says
    what is left to do (`CameraUpdate`) instead of a number and a size beside it.
24. Done. What an effect may lack is an `Option` or a variant instead of a flag beside a value that then means nothing:
    a tag point, the icons' unit, a goal's target. The rain's thunder and a unit's command have types as well.
25. Done. The terrain plan of a frame (`renderer/terrain_visible.rs`) says what it holds: a corner is a point of the window,
    of the skirt or of a cliff, a row of tiles is a `TileRow`, the cliffs' directions and the ground's sets are types.
    The click's choice ranks by `PickPriority`, an effect's region is an `Option`.
26. Done. The detail of a model is a `ModelDetail`, and the selection rings are lists of their shades instead of arrays with
    a count. A smoke's tick has its unit as `Option<SmokeUnit>`.
27. Done. The lints against needless casts run on every system in `ee_render`. They were off outside Windows because of
    `c_long`; nothing uses it any more, and only GitHub's Windows job showed the faults.

Before 5, `render_compare.py` gets a set of its own for the effects: each kind once, a fixed seed, a frame at a fixed
tick, and first the spread of the old program over a few runs. A kind the fixture cannot place is listed here.

## The effects' reference scenes

`tools/render_compare.py run --set effects` plays five sessions (45 pictures; two or three ages of each group) with the
effects made by the fixture's commands `effect` and `unit` (`crates/ee_game/src/fixture/effect.rs`).

- Every one of the 59 kinds that the code knows (`gfx/effect_kinds.rs`) is made at least once. Rows of
  `dbgfxeffects.csv` made directly: 1, 2, 5, 7, 8, 10, 13, 15-17, 19-21, 35-37, 40-42, 48, 50, 52, 55, 63, 64, 81, 83, 84,
  86, 90, 91, 94, 96, 99, 100, 107, 108, 117, 119, 123, 130, 149-151, 153, 156, 157, 172, 175, 184, 190, 203, 205, 210,
  212-214, 245, 247, 254, 259, 271, 278, 285. The farm (67) and the energy walls (274, 275) come with finished units.
- Kinds 0x31 (vortex), 0x43 (pulse cannon ball) and 0x44 (time warp) have no row: the fixture lends the kind to
  another row. Row 23 (kind 0x1f) and row 0 (kind 0x11) have a kind without code, so nothing can be made of them.
- One row, sometimes two, stands for its kind. The other rows differ in media, numbers and flags; where a flag chooses
  another branch of the code, that branch may be missing from the pictures.
- `effects-turning` has the graphics with parts that circle around them: the rally flags of a building and of four sorts
  of aircraft, and the swirl of the priest tower. The program that draws must supply each part's model. Without it the
  ring under a flag is a pale square (PORT_LEARNINGS.md, "A square without ground under every rally flag").
- The hurricane covers much of the pictures after `fx-storms`; what stands under it is compared less well.
- `paced=True` (the halt command's second number): on the way to a halt every tick is drawn exactly once. Particles, the
  nuclear cloud's texture and what is carried by a unit move on in each drawn frame, so without it a run's pictures
  depend on how many frames the machine drew.

### Rain and snow

`tools/render_compare.py run --set weather` plays the same game three times. At PT 60 it creates rain (row 84),
snow (172) or neither. The camera and the five capture ticks match across the games. The hurricane in the
effects set can hide both kinds of precipitation.

On Linux at 1024×768, 25 December, the first three snow pictures matched clear skies exactly. After 330 and
600 ticks of the effect, snow changed 975 and 1,297 pixels respectively. Rain was visible in all five pictures.
All fifteen captures matched their immediate repeats. These counts describe this run and impose no new limits.

### Steps 5 to 9 against the old way

Paced, the same scripts and data, both programs on the same base (753d0f9e15), compared byte for byte:

- `effects`: 38 of 42 pictures are the same. The other four:
  - `fx-shots-2`, `-10`, `-30`: the ring under a unit hit by the pulse cannon calamity. The command confirmation draws the
    same plane model and left its colour and its fading opacity there, so the ring turned pink and then vanished. It now
    keeps its own look. The old program without a confirmation in the script gives the new pictures, byte for byte.
  - `fx-nuclear-30`: 5 pixels by 1 level. The cloud's texture has moved by a sum that the effect keeps; before, each draw
    moved the model's vertices a little further. It is taken for rounding.
- `core`: 23 of 27 pictures are the same. `stone-volcano-later` stays within its own spread (above, "The volcano's puffs").
  The three pictures of water in the revealed map (`map-coast`, `map-water`, `map-island`) showed a fault, see below.
- `buildings` (walls with a gate, an airport, 6 pictures): the same.
- `placing` (a building being placed, 3 pictures): only the edges of fish out of sight differ, see below. The repair of
  the fog (the rings of aircraft beside a building being placed) does not show there and rests on its unit test. So does
  the slide of a gate's door: the gate stays shut in `buildings`.
- `remembered` (buildings that are only remembered, 4 pictures): only the radar dish of the remembered building differs.

**The fish.** Food of nature is drawn out of sight too, and its remembered copy stood in the same place: a school was
drawn twice, in the original as well. The copy took the turning of the school drawn just before it and so lay in it
unseen. With a pose of its own for each draw it stood in the model's rest position, a second school. The fill now leaves
a copy out where the unit itself is drawn (`picker::draws`). The proof: the old program with only this repair gives all
eight pictures of the revealed map byte for byte as the new one. Against the old program without it up to 732 pixels
differ by up to 16 levels, the fish's half-transparent edges, which were blended twice.

**The turning of what is remembered.** A copy of a unit held its frame but not the angles of its turrets, wheels and
turning parts. It was drawn with what the last unit of the same model had left there: a remembered radar dish turned
along with one in sight. The copy now takes the unit's angles when it is made (`PartAngles` in `ee_sim`), and saves
carry them from version 0.303 on. In an older save it stands in the rest position until the building is seen again. The
angles are the simulation's own, the same on every machine. The checksums compare which units a tile remembers, not how
they look.

### The mods' textures, the fill, the values and the order

The second and third group, against the first, paced, on the same base:

- `effects`: 42 of 42 pictures are the same. `core`: 26 of 27; `stone-volcano-later` differs by 1 level in 351 pixels,
  where runs of one program differ too (above). `buildings` 6 of 6, `remembered` 4 of 4.
- `remembered` with a mod that changes a player's textures: three pictures differ on purpose. A remembered building keeps
  the mod's texture now.
- `seen-through`: only `seen-through-mid` differs (9694 pixels, at most 50 levels), on purpose: what is far is blended
  first. The owner has seen the pair of pictures and said yes.
- The scaffolding of a remembered building shows in no picture; it rests on its unit test.

Steps 14 to 20 against the flag's repair (505ef0e8f9), paced, on the same base: all sets, 89 pictures, are the same, with
the editor, `seen-through` and `remembered` with the mod's textures.

Steps 21 to 27 against the same pictures (25 December 2026, with everything of batch 32 in the program): 91 of 92 pictures
are the same, those of units and buildings being placed among them. `stone-volcano-later` differs in 843 pixels by at most
3 levels. It is the variation described above: of three runs of the new program one is byte for byte the old picture, and
the program without step 26 makes the other form as well. Two games of 45 minutes (seeds 2 and 3) have the same
checksums as batch 32's.

The set `effects` did not notice that the turning parts of effects had lost their models (PORT_LEARNINGS.md, "A square
without ground under every rally flag"). Both sides had the fault, and a comparison shows only what changed. So a new
session needs a look at its pictures, not only a comparison: `effects-turning` shows the flags and the swirl now.
