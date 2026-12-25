# The renderer on a real GPU: handoff to an agent on a Mac

**Merged into `rust` on 2026-12-24** (see "Status"); new work starts from there. This is the record of the round.

Branch `rust-gpu`, from `rust` at `553a8ea76d`. Written 2026-12-23 on a Windows machine without a GPU: everything here
was drawn by DX12's software adapter (WARP) or by no adapter at all. The pictures are proven; **no speed is**, and
nothing has run on Metal. Your work: run it on Metal, measure commit by commit, fix what Metal does differently, drop
what does not pay, and say what you found.

Read `CLAUDE.md` first ("macOS (and Linux)", "Data and release rules", "Git"). Commit to this branch and push it to
`origin`; never to `upstream`, and not to `rust` or `main`: the coordinator merges it after the Windows gates.

## Set up

```
git fetch origin && git worktree add ../ee-gpu -b rust-gpu origin/rust-gpu && cd ../ee-gpu
PY="/opt/homebrew/bin/python3.12 -I"
$PY tools/fetch_posix.py fonts fonts-cjk
$PY tools/fetch_data.py                      # the media into data/ (1.3 GB of it the 4x textures); makes build/data-root
$PY tools/xbuild.py game -j 12               # the plain game
cargo build --release -p ee_game --bin ee-aoc --features ee_game/test_profile --target-dir build/cargo-test
```

The last one is the test image, `build/cargo-test/release/ee-aoc`: only it has the test driver's commands and the frame
timer (`EE_RENDER_STATS=1`). Cargo's `CARGO_PROFILE_RELEASE_DEBUG=1` gives it symbols for Instruments.

First check that the base works: `$PY tools/harness/posix_game.py --exercise random-game --exe <test image>`. Build one
test image of `553a8ea76d` too and keep it: it is the "before" of everything below.

## The test scenes

The numbers should come from a saved game with much in view. The saves are not in git (they are generated game data);
the simulator makes them again in some minutes. The game plays out the same for the same seed, but the moments and
places below were found with Windows builds: look at the picture (`--shots`) before you trust a scene.

```
$PY tools/build_game.py --bin ee-sim
$PY tools/sim.py -- --seed 3 --ai 7 --map-size "#2" --lobby 183=#9 --lobby 181=#last --game-seconds 780     --save-at 720000=$PWD/build/fb/battle.ees --dump-at 720000=$PWD/build/fb/battle.txt
$PY tools/sim.py -- --seed 2 --ai 7 --map-size "#1" --lobby 183=#8 --lobby 181=#last --game-seconds 2200     --save-at 2160000=$PWD/build/fb/crowd.ees --dump-at 2160000=$PWD/build/fb/crowd.txt
$PY tools/frame_bench.py --find build/fb/battle.txt          # the places with the most movable units
```

| Save | Camera | In view |
|---|---|---|
| `battle.ees` | 68,112, zoom 200 (and 100) | a battle: about 40 soldiers of two players, artillery, tanks, explosions, buildings, forest, sea |
| `crowd.ees` | 45,69, zoom 200 | the most units in one place: 124 within 8 tiles, nearly all of one player |

These are the largest fights computer players had in four games. A player's own battle of several hundred units is not
covered; if you can stage one, do.

`tools/frame_bench.py --save build/fb/battle.ees --at 68,112 --zoom 100,200 --gpu --shots --exe <test image> --data build/data-root`
loads the save, times every frame with the simulation held and then running, and prints draws, render passes and submits.
It was written for both systems and has only run on Windows: expect to fix something. Without `--gpu` it uses wgpu's empty
backend and measures the game's own processor work alone.

## How to look at the GPU

- `MTL_HUD_ENABLED=1`: frame rate, GPU time and memory over the picture. The quickest before and after.
- `MTL_CAPTURE_ENABLED=1` and Xcode's GPU frame capture: the number of render encoders, each attachment's load and
  store action, bandwidth, overdraw, whether hidden-surface removal works.
- Instruments, "Metal System Trace": processor and GPU time a frame, waits for the drawable, stalls at first use.
- `EE_GX_NOVSYNC=1`: no waiting for the display. `EE_RENDER_STATS=1`: the game's own times and counts.
- Test at the display's full Retina size, windowed and full screen, and note the model of the Mac.

## What changed, and how to see it

Measure `battle.ees` and `crowd.ees` at zoom 200 before and after each commit.

| Commit | What it does for the GPU | What to look at |
|---|---|---|
| `35fd0813aa` | counts render passes and submits (iced's own not) | the "before" numbers |
| `028c61b0dc` | selection rings, area rings and placement ghosts are drawn in the models' passes, no pass each | select one unit, then fifty: the frame's encoders must not grow |
| `1a4bd158d5` | **the main one**: the world of a frame in one encoder and one pass; depth cleared by the pass and dropped at its end | encoders a frame; the depth attachment `Clear`/`DontCare`; bandwidth |
| `9a040ad7a9` | the copy to the window in one submit with the pointer | submits |
| `4b25da4f48` | a **bug fix**: without v-sync, or with a frame limit, the window got an sRGB swap chain and was too bright | compare the window with v-sync on and off: the same brightness (a frame read back never showed it) |
| `74c6630e7c` | models whose every pixel is opaque: no blending, no `discard` | hidden-surface removal: fragment shader invocations and overdraw where units and buildings overlap |
| `f46b27405d` | the terrain's opaque base without blending | the same, for the ground under models |
| `ab7c878ede` | the model shaders read only the used fields, and no buffer per pixel | shader time a vertex and a pixel |
| `f10edeae68` | waiting for the GPU sleeps, no polling | processor use of the drawing thread with v-sync on; wgpu's own wait on Metal is a loop with 1 ms sleeps, so look at frame pacing |
| `88a8788c3e` | the render-resolution setting works at the display's own size: at 75% and 50% the 3D scene has a smaller target of its own, the interface stays sharp; at 100% nothing changes | **probably the largest gain on a Retina display**: GPU time at 100, 75 and 50% (`EE_GX_RENDER_SCALE=0.5` forces it; the log says `GX: the 3D scene at WxH`) |
| `434c043106` | the 3D world's 22 pipelines are made while a match loads | hitches at the first explosion, first selection; the log's `GX: ... pipeline ... made at its first draw` lines name what the list misses |

Render passes a frame (medians, WARP; before, a submit each; now 2 submits):

| Scene | before, held / running | now |
|---|---|---|
| towns of two players, zoom 100 | 40 / 44 | 3 / 4 |
| the same, zoom 200 | 59 / 62 | 3 / 4 |
| a late game's towns, zoom 200 | 52 / 70 | 3 / 4 |

The passes left are the world, the pointer, the copy to the window, and the minimap when it changed; iced's come on top.

The renderer's code is `crates/ee_render/src/renderer/`: `commands.rs` owns the frame's encoder and open pass,
`upload.rs` the buffers written during a frame, `pipelines.rs` the pipelines made ahead. PORT_LEARNINGS.md has two notes
at its end about what went wrong on the way.

## Check these first on Metal

1. No `GX: wgpu error` in `game.log`, in a match, the menus, the scenario editor and after a restart of a match. A wrong
   command now spoils the whole frame, not one draw.
2. The picture: tours at near and far zoom, fog edges, water, sky at the map's corner, shadows, placement, bars, labels,
   the selection box, the minimap. `positions are declared invariant` in the model and terrain shaders: if Metal ignored
   it, the terrain's blended border tiles would flicker against their base.
3. A minimized window, a window resized or moved to another display, full screen (needs a manual start), v-sync on and off.
4. Pacing: the world is submitted before iced draws and before the window's image is acquired. Look for waits on the
   drawable and for added latency.
5. The time the match takes to load, with the pipelines made ahead.
6. Render resolution 75% and 50%: no dark edge around the view, bars and rings at their units, picking and the selection
   box where the pointer is, the panels in front of the world. The percentage
   is of the frame's size: if a Retina window's frame already has fewer pixels than the display, the two reductions add
   up, so compare `GX: the 3D scene at WxH` with the window's pixels first. Then propose a default for Retina displays; it
   is still 100%. Textures look a little softer below it, because their detail level is not adjusted.
7. One of 13 window captures without v-sync was mostly black here, a half-drawn frame. Probably the capture's moment, but
   unproven: watch for a flicker.

## Results on Metal (2026-12-24)

MacBook Pro Mac17,8 (M5 Pro, 20 GPU cores), macOS 26.6.2, built-in 3456x2234 display at 120 Hz, a window, no v-sync,
`tools/frame_bench.py --gpu --hud`, zoom 200, simulation held, medians. Nothing measured made a commit worth dropping.

**GPU time under a heavy load** (a 3456x2234 frame at `EE_GX_RENDER_SCALE=2.3`: 41 million pixels; repeated runs agree
to 0.02 ms). One run each where no second is named; the two lines of commits were measured before their merge.

| Build | `battle` | `crowd` |
|---|---|---|
| `35fd0813aa`, before | 8.25 ms | 9.51 ms |
| `028c61b0dc`, rings in the models' passes | 6.49 ms | |
| `9a040ad7a9`, one pass, two submits | 2.66 ms (2 runs) | 2.55 ms |
| `b73fb4aa8e`, with the opaque pipelines and smaller shaders | 2.41 ms (4 runs) | 2.33 ms |
| the same without `ab7c878ede` | 2.44 ms (2 runs) | |

The opaque pipelines gain nothing before the passes are merged (`f46b27405d` alone: 8.21 ms) and 9% after.

**The game's own window** (1382x892 frame, two runs): the processor is the limit here, not the GPU.

| | `battle` before | now | `crowd` before | now |
|---|---|---|---|---|
| processor, a frame | 3.7 ms | 1.7 ms | 6.2 ms | 1.7 ms |
| GPU, a frame | 2.9 ms | 0.9 ms | 4.2 ms | 1.0 ms |
| render passes / submits | 56 / 56 | 3 / 2 | 97 / 97 | 3 / 2 |

Most of the processor's gain is `028c61b0dc`: 6.2 to 2.0 ms in `crowd`.

**Render resolution** (`88a8788c3e`, `battle`, 3456x2234 frame, one run each): 1.63 ms at 100%, 1.62 at 75%, 1.58 at 50%;
before this branch 3.6 ms. That is a fifth of a frame at 120 Hz, so there is no reason here for a default under 100%. A
smaller GPU may differ: not measured.

**A game in a window is not drawn at Retina resolution**, with or without this branch: the frame has the window's size in
points (1382x892 in a 2764x1786 window) and is enlarged. `render_scale` only applies where the frame has the mode's size.
So in a window the render-resolution setting reduces a frame that already has a quarter of the pixels. Full screen at
the default mode is drawn at the display's pixels.

**The picture is not exactly the same on Metal; the owner accepted these differences on 2026-12-24.** `battle.ees` at tick 11700, the 735,000
pixels below the shore (the water moves by the real clock and was not compared). Two runs of the base are identical.

| Cause | Pixels changed | By more than 8 levels | Shown by |
|---|---|---|---|
| `@invariant` positions | about 10,000, nearly all by 1 | 4 | the base with only `@invariant` added |
| models without blending and `discard` | about 280, on units and buildings | 32 | what is left of `f46b27405d` after that |
| the passes merged into one | about 560, on trees | 42 | `1a4bd158d5` with its passes split again has none over 8 levels |

The merged pass's trees look the same at six times their size. The last two are perhaps surfaces of nearly the same depth;
that is a guess.

**Checked:** no `GX: wgpu error` in the menus, random games, the tour, the scenario editor and an AI game to its end (only in
test frames above 8192 texels a side). `RESULT PASS` for `fixture_game.py`'s tour, editor and AI game at `74cc57d036`'s
drawing code. The window's mean brightness is the same with and without v-sync; before
`4b25da4f48` it was half as bright again without. The 31 device tests of `ee_render` ran on Metal for the first time (they were
skipped on macOS, and counted as passed) and pass. The 22 pipelines take 0.37 to 0.46 s while a match loads.

**A crowd of up to 200 units** (`crowd.ees` at 55,55: 200 units and 96 buildings within 16 tiles; 1382x892, one run each,
simulation held): processor 3.2 to 1.6 ms a frame, GPU 2.6 to 0.9 ms. My saves hold no larger battle.

**V-sync and pacing** (`battle`, 1382x892, one run each, Metal's HUD): 8.33 ms between frames before and now, 120 Hz. The six
gaps over 12 ms are the same number in both runs, menus and loading included. The wait for the drawable grows by what the
frame got shorter (3.0 to 5.0 ms). The delay from input to picture was not measured.

**Load time** (`battle.ees`, from the click on Load to the running game, two runs each): 2.5 s before, 2.5 to 2.6 s now.

**Render resolution, the picture** (`battle`, 3456x2234, 75% and 50%): no dark edge, the panels and the minimap in front and
sharp, everything at the same place as at 100%; the world is softer. Bars, picking and the selection box were not checked.
An explosion on the ground is cut along a straight line, in the base build too.

**Texture memory** (`battle`, 3456x2234, one run each; wgpu's own counter reads 0 on Metal, so Metal's HUD):

| `graphics.texture_resolution` | GPU memory | the whole process |
|---|---|---|
| 0, the original textures | 314 MB | 0.9 GB |
| 2 | 386 MB | 1.2 GB |
| 4 | 735 MB | 2.1 GB |

So the 4x pack costs about 420 MB on the GPU and about 700 MB more outside it. **Most of that is the interface**: of the
420 MB only about 170 are the world's textures (a log of every upload: 142 textures, 64 MB as BC7, about 230 MB as RGBA). iced's
pictures at four times their size, on the device and decoded beside it, are the likely rest; they were not logged.

**AddressSanitizer** (the pinned toolchain with `RUSTC_BOOTSTRAP=1`, no nightly): no error in a computer players' game (3 minutes of
game time), nor in `crowd.ees` loaded and drawn for some seconds with the simulation held.
At `e0bf564d55` the 701 tests of `ee_render` and 2,477 of `ee_game`, clippy and formatting pass.

**BC7, a sample for quality** (2026-12-24; nothing in the game or the release changed). The 286 textures of the 4x pack that
`battle` and `crowd` load were compressed with bc7enc (MIT, `richgel999/bc7enc_rdo` `b9438627ee`), decoded again and drawn by
the unchanged game; only the top level went through BC7, the game made the MIP levels from it.

- `battle` at tick 11700, 3456x2234, rows 360 and below: over 8 levels off are 1,536 pixels of 6.5 million at zoom 200
  and 6,053 at zoom 70. Enlarged two to four times, the pictures look the same.
- The error of the whole pack (2,636 textures): median 45 dB, 139 under 40 dB, worst 33 dB (small sea plants, flowers, sand).
- **The pointers must stay uncompressed**: their colour key is an exact blue, and BC7 made it a blue box.
- **An opaque texel must stay 255**: the encoder's default gave 254 in 1,364 opaque textures, which would drop them from the opaque
  pipelines. Blocks that are opaque throughout are encoded again in mode 1 when that happens; it costs 0.2 dB.
- All sizes are multiples of 4. The whole pack encodes in 36 s on ten threads. By arithmetic, with MIP levels: 501 to 125 MB for
  these 286 textures, 4.8 to 1.2 GB for the pack. Memory in the game and load time with real BC7 files are not measured.

**The BC7 pack in the game** (2026-12-25, `80c7dfab15`; docs/DATA_FORMATS.md "Compressed files", `tools/upscale/bc7.py`). 1,452
textures as `.dds`, 1,184 left as PNG (interface, pointers, space cliffs); median 45 dB; the zip is 1.07 GB, before 1.3 GB. The
encoder is `intel_tex_2` in place of the sample's bc7enc: on the sample's textures 44.6 dB in the middle, before 44.2.
`battle`, 3456x2234, one run each:

| | PNG pack | BC7 pack |
|---|---|---|
| GPU memory at 4x (Metal's HUD) | 735 MB | 575 MB |
| the whole process at 4x | 2.05 GB | 1.57 GB |
| the same at 2x: GPU, process | 386 MB, 1.24 GB | 343 MB, 1.03 GB |
| loading the save at 4x (3 runs) | 3.5 to 3.6 s | 2.9 to 3.0 s |

`RESULT PASS` for the tour (without `--input-check`, which macOS lacks) and the editor with the pack, no wgpu error, and no AddressSanitizer error in `crowd.ees`.
GPU and processor time a frame stay within these runs' spread. The picture, over 8 levels off below row 360: 1,450 of 6.5 million
pixels at zoom 200, 4,722 at zoom 70. The pack is not
released. A game without this change finds no PNG for the compressed names and draws the originals, so it must not go out under
the tag prefix `open-textures-4x-` before the branch is merged.

**The interface's pictures** (2026-12-25). `malloc_history` on `battle` showed what the 4x pack held beside the world: four
full-screen backgrounds of closed screens, 50 MB each (splash, main menu, single player, load game), and on the device iced's
atlas, which only grows, with the buffers its pictures were uploaded through. Now a screen gives its background up when it closes
(`Runtime::arrange`), and the overlay makes its renderer anew, on the same engine, once 16 MB of uploaded pictures are gone
(`ee_iced::overlay`). `battle`, 3456x2234, 4x, two runs each, the BC7 pack:

| | before | now |
|---|---|---|
| GPU memory (Metal's HUD; 314 MB with the original textures) | 574 MB | 347 MB |
| the whole process (`footprint`) | 1.42 to 1.51 GB | 1.18 to 1.19 GB |
| large allocations in use | 242 MB | 48 MB |
| reading a background's 12 tiles | 150 to 168 ms, once a screen | 14 to 15 ms, each opening |

- The new renderer takes 1 to 2 ms and the background's upload 10 to 13 ms (it was uploaded at each opening before, too).
- macOS keeps freed blocks for the process and counts them: "MALLOC_LARGE (empty)" went from 157 to 264 MB, so about half of what
  the backgrounds held does not show in the process's number. The game uses these blocks again.
- Load time and frame times are unchanged. The main menu, single player, random map and in-game settings pictures are
  those of the build before, but for the build number and 2 pixels one level off.
- `RESULT PASS`: every screen (menus, save), the editor, the tour (without `--input-check`); no wgpu error, and no AddressSanitizer
  error in the menus' run.
- What is left on the processor's side: about 109 MB of compressed world textures that are loaded and not drawn yet, and 35 MB of the
  HUD's pictures.

**Not checked:** full screen, a minimized, resized or moved window, the menus' and a restarted match's pictures, anything
that needs Xcode's tools (load and store actions, overdraw, bandwidth).

## Not done; in the order I would try them

- **World textures loaded and never drawn.** About 109 MB (BC7) or four times that (PNG) wait in memory for their first draw.
- **Pipelines and textures at first use.** Textures, meshes and iced's own pipelines are still made when first drawn.
- **Memoryless depth.** The depth is never loaded or stored now, so on Metal it could live in tile memory alone. We
  found no usage flag for it in wgpu 27.
- **The sky behind the terrain.** It is drawn first, and hidden by the terrain after it. The terrain's border tiles
  blend over what is there, so the order can't simply change.
- **The colour is still loaded** at the start of the world's pass: the interface's bars and the letterbox stay from frame to
  frame. A frame known to be covered fully could use `DontCare`.

## Processor time, for comparison

A frame's processor time without any GPU (wgpu's empty backend, a quiet Windows machine, game running, two runs each;
median, and what 95% of the frames stay under). The simulation is not in it, nor a driver.

| Scene | before | with this branch |
|---|---|---|
| `battle.ees`, zoom 100 | 4.0 ms, 6.0 | 3.8 ms, 5.7 |
| `battle.ees`, zoom 200 | 7.9 ms, 10.8 | 7.1 ms, 9.7 |
| `crowd.ees`, zoom 200 | 8.8 ms, 11.9 | 6.6 ms, 9.1 |

### The processor's round (2026-12-24, branch `rust-render-cpu`)

Less processor time for the same picture, on top of this branch. Both builds ran at the same moment, six pairs a scene
(runs one after the other were off by up to 30% on this machine); zoom 200, wgpu's empty backend; a frame's median, the
mean change and its standard error. `moving` scrolls the camera to and fro.

| Scene | State | before | after | change | the slowest 5% |
|---|---|---|---|---|---|
| `battle` | running | 6.6 ms | 3.1 ms | -54% ±0.4 | -49% |
| `battle` | moving | 6.7 ms | 3.4 ms | -49% ±1.2 | -37% |
| `crowd` | running | 6.8 ms | 2.8 ms | -59% ±0.8 | -55% |
| `crowd` | moving | 6.5 ms | 3.0 ms | -54% ±1.3 | -43% |

- The ground's corners, textures and minimap rows are kept while nothing they come from changes.
- The interface's drawing is presented again from what iced holds while the HUD is the same.
- Models keep their bind groups over the frames, a unit's setters run under one lock, and its draw state is not cloned.
- Effects of a pass share their reads; each buffer is written once a submit; a state already set is not set again.
- mimalloc is the game's allocator on Windows (macOS and Linux keep the system's). Alone, on the finished round: -9% ±2
  (`battle`, running) and -6% ±3 (`crowd`, running). At the round's start it had shown nothing in a running game;
  the reason is not known.

Everything together, as merged into `rust`'s new drawing code: `rust` at `3813d438a8` against `7050432d65`, measured the
same way (`rust`'s build got the empty backend and the `pan` command for it: without the first it draws with the
software adapter, and the comparison means nothing).

| Scene | State | `rust` before | merged | change | the slowest 5% |
|---|---|---|---|---|---|
| `battle` | running | 6.7 ms | 3.0 ms | -55% ±1.4 | -52% |
| `battle` | moving | 6.7 ms | 3.2 ms | -51% ±2.6 | -43% |
| `crowd` | running | 8.0 ms | 2.9 ms | -64% ±1.4 | -64% |
| `crowd` | moving | 6.3 ms | 3.0 ms | -51% ±1.9 | -50% |

What was left before that merge, by profile: the units' render lists (about 12% of a running frame before the last commits), copying effect
records (2.5 to 3%), the minimap's composition (about 5%), and the corners remade while the camera moves.

## Rules that matter here

- The same picture. A change that alters pixels needs the owner's word. Two runs of the *same* build can differ by one
  level in some 20 to 250 pixels of the interface's stone; nothing else may.
- The renderer reads the World and never changes it; the game is played in lockstep, so nothing the renderer measures or
  decides may reach the simulation.
- No new `unsafe`, no global mutable state. `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
  warnings` and the tests of `ee_render` and `ee_game` pass before a commit. One concern a commit.
- Never commit media, saves, captures or anything made from the retail data; keep evidence under `build/`.
- Report numbers with the Mac's model, macOS version, window size in pixels, v-sync state and the commit.

## Status

Everything in the table is merged here. On Windows with the software adapter, at `e4096ba1e3`: clippy, formatting, the
unsafe ratchet, 3,186 tests of `ee_render` and `ee_game`, and `tools/gates.sh` (tour, computer players' game, LAN game)
pass. The pictures were compared one merge earlier (`0a2e0fd9e3`, the same drawing code): of 33 shots 21 are identical
to the base, and 12 differ by one level in the same 213 pixels of the interface.

- The session `ui-world2d` of `tools/render_compare.py --set extended` stops with `drag-stalled`, with the base build
  too: its script's fault, not the renderer's.
- The test `every_waiter_on_the_queue_waits_for_its_own_request` (`ee_game`) hung once on a very busy machine and passed
  every other time. Its order of two threads probably depends on 50 ms being enough.
- On Metal: see "Results on Metal". On Windows the branch `rust-render-cpu` holds them, up to
  `af34295bc6`, with the processor's round: at `ca75ceda0b` 3,289 tests of `ee_render`, `ee_game` and `ee_iced`, the pictures of
  the core and procmodels sets and `tools/gates.sh` pass. `tools/gates.sh --iced` fails, in the same 22 screens and the
  same lobby timeout before the round (`39e365a3cb`) and after it. The BC7 pack itself was not run on Windows.
- Merged into `rust` on 2026-12-24. `rust` had meanwhile made every model's draw one value with its own pose, state and
  pass (`PosedModel`, `ScenePass`). Its design stands; the savings that still apply were put into it, and those for the
  raster table's locks and the area rings' recolouring went with the code they were for.
  - At `7050432d65` (`rust` at `3813d438a8` merged in): 10,600 tests of the workspace, `tools/gates.sh`, and 150 shots of
    `tools/render_compare.py`'s sets (without `ui-world2d`, `two-games` and the surveys) against `rust`'s own build. They
    differ in the main menu's version number and in up to 213 pixels of the interface by one level.
  - `tools/gates.sh --iced` fails there, and in `rust`'s own build in the same screens: 4 of 8 of the tour, 18 of
    70 of the interface, and the lobby's run, which waits for a unit limit of 500 that its click does not set.
  - Later commits of `rust` were merged with a build and the tests of `ee_render`, `ee_iced` and `ee_game`, without the
    live gates.
- The compressed 4x pack must not be released before this is in `main`: older builds can't read it.
