# Native WebAssembly client

**[Play the hosted client](https://play.eenext.workers.dev/)**. To build and serve a local copy, follow the steps below.

## Play a skirmish

Use the [setup below](#setup) and the same installed open data as `tools/sim.py`. Run from the checkout root.

```powershell
python -I tools/wasm/client.py build
python -I tools/wasm/client.py serve
```

Press Alt+Enter to toggle fullscreen from a menu or during play. Esc leaves fullscreen.
F11 toggles fullscreen in menus. In a match, F11 cycles through game time, FPS and hidden clock. F5 changes building transparency.
On touch devices open **Game Settings**, choose **Display: Full Screen**, then press **OK**.
Fullscreen support depends on the browser. Rotate to landscape to give the menus more room.
Tap a text field to bring up the phone keyboard. In a match, tap to select, drag to select a group
and hold for half a second to give a right-click order. Use two fingers to pan and pinch to zoom.
Tap the top-left menu button to pause, save or change settings.

Open [the local game](http://127.0.0.1:8787/). Choose **Single Player**, then **Play Random Map**.
Game Setup shows all 16 player slots at once. Change **Closed** to **Computer** to add an opponent.
Pick the map type, starting epoch, difficulty and each computer's AI. Press **Start Game**.
The title, single-player, setup, settings and pause screens, confirmations, save dialog, file pickers
and in-game HUD use the desktop game's Iced views, layout, art, text and events.
The game starts with the same choices as a fresh desktop installation, including Classic AI.
To switch languages, choose **Game Settings** → **Interface** → **Language**, press **OK**,
then reload the page. The browser remembers your choice on that device. The game and lobby
use the same 11 translations as desktop. Korean and Chinese fonts download only for the active region.
You can play against someone using a different language or open an existing save.

Pick the map, size, resources, epochs, speed, rules and computer seats in Game Setup.
Each match gets a fresh local seed. Restart keeps your choices and generates new terrain.

The build exports the main menu version and Iced setup form from an isolated desktop configuration.
The version includes the same source and installed data checksum as the desktop menu. Use
`--exe build/rust/release/ee-sim.exe` on Windows to reuse a matching native build.
The form and the installed map scripts, civilizations, palettes, database, models and AI
files ship as game data. The browser runs the desktop random map generator and Lua in a
Web Worker, starting the world at tick zero. The site contains no starting saves.

- Click or box-select citizens and right-click terrain or resources. Choose a building
  button and move the mouse to see the building and its footprint. Red edges mark
  blocked tiles. Left-click to place it. Select the Capitol to train citizens. Hold Shift to
  train five. Click the portrait to cancel current production. Right-click a training button
  to remove its last queued order.
- Hover over the age button at a Capitol or town center to see your progress. Hover over a
  technology to see whether it counts toward the next age. For example, build a
  settlement and a barracks, then gather food to advance from Prehistoric to Stone Age.
- Right-click a drop site to return resources. Use Garrison explicitly to add a citizen
  to a building. Right-click a transport to board it. Use Unload to pick a landing point
  or click one passenger's portrait to disembark just that unit.
- Choose a military unit to improve its class. Each button lists the next price. Pending
  upgrades can be cancelled for a refund. A Prophet's powers show their cost and use a
  unit or map location as the target. A market, when available, quotes trades in gold.
- Select an airport for fighter or bomber orders. Click a parked plane to launch it.
  With no conflicting training key, F selects a fighter at a base or in the air. Right-click to direct it.
- Use Stance and Formation for military groups. Choose Patrol and Shift-click to add points.
  Select two ends to build a wall. To add a gate, select the wall, choose the gate and
  click a highlighted section. Gates align automatically across five level, completed wall segments.
- F2 cycles through Normal, Epic and Isometric camera modes. Pan with the arrows or middle
  drag. Zoom with the wheel or brackets. Hold the backquote key
  to rotate, with Shift for the other direction. Shift and the wheel also rotate.
  Right-click on the minimap to move.
- Tab cycles idle citizens, nearest to the view first. Comma cycles idle military, H selects a
  town center or Capitol, and period follows the selected unit. Shift adds to the selection.
  Ctrl-click Idle to select all idle citizens if your browser reserves Ctrl+Tab. Browser and OS shortcuts can take priority.
- Ctrl + a digit assigns a group, Shift adds units to that group and Alt adds a saved group to
  the selection. Tap a digit twice to center. Production and unit commands use the database keys
  shown in the hover help. Delete removes one unit and Shift+Delete removes the selection.
- Enter opens **Chat**. Tab and Shift+Tab cycle recipients. Use **Diplomacy** to select the
  players for **Custom** chat. Page Up opens the message history.
- Press Alt+F or click **Flare**, then click the map or minimap to mark a location for allies.
  When your opponent is an enemy, only you see the marker.
- F3 pauses the game. F10 or Esc opens the menu. F4 saves in IndexedDB on the
  current browser origin. Shift+F4 loads that quick save with confirmation. Choose **Save Game**
  in the pause menu to create a named save. Camera, selection, follow mode and
  control groups are kept with each game. Use **Single Player** and **Play Saved Game** to load one.
  The **Interface** tab in **Game Settings** also sets an autosave interval and count. Autosaves
  are off by default. Ctrl+F4 loads the latest autosave. The count applies only to automatic saves.
- To play on another device or origin, select a game in **Play Saved Game** and press Ctrl+S
  to export. At the title screen, use **Single Player**, **Play Saved Game**, Ctrl+O to open
  that file, or drop it on the title screen. The `.eeweb` file keeps the seed,
  rules, input history and a simulation checkpoint when available. Rust verifies the state
  on restore. Games created with local generation can replay the commands recorded
  before the civilization and timer fixes. Games created with a hosted opening require
  a compatible complete checkpoint because a command log alone lacks the original world.
  Opening an exported game leaves existing saves intact.
- Original textures load first. Under **Video** in **Game Settings**, choose **2x Upscale** or **4x Upscale**
  and press **OK** to stream upgrades. Both load the same 4x pack. As on desktop, 2x skips the
  largest mip level, saving graphics memory while using the same download. Returning to Original
  cancels pending upgrades. A missing upgrade leaves the original in place. The builder
  finds `data/Textures-4x` automatically, or use `--upscale PATH`.
- With hardware WebGPU the map, menus and HUD share one device. On software WebGPU adapters
  and WebGL 2, Iced draws the same screens in software. Append `?renderer=gl` to force WebGL 2.
  Use HTTPS or loopback.

## Play another browser or desktop player

Open [the hosted client](https://play.eenext.workers.dev/) or the matching desktop version. Choose **Multiplayer**.
Select **Play as Guest** for a temporary name. Enter a nickname first or leave the username blank
to get one automatically. Guest names start with `~`. You can also create an account or log in.
One player chooses **Host Game**. If hosting on desktop, check **Browser crossplay**.
A desktop player joining a browser game can join directly. The host and game names appear in the public list
even for password-protected games. Share any password privately. Each guest selects the game,
joins and clicks **Ready**. The host then clicks **Start Game**.

The game list and staging room use the desktop Iced screens. Choose the random map, size,
resources, epochs, speed, population limit, starting citizens and player colours there.
Crossplay supports 2 to 16 human players. The host can fill remaining seats with computers.
Use **Players 1–8** and **Players 9–16** to switch pages. Try **Huge** or **Gigantic** for a full room.
Crossplay has no observer slots, saves or reconnect.

Each client generates the map locally from the same game ID and checks the initial settings.
All run the same Rust simulation. Before each six-tick turn the host collects every player's orders,
simulation checksum, tick number and input count. Once the checks match, the host sends the orders
to everyone in the same seat order. The binary relay forwards these messages unchanged.
F3 pauses or resumes everyone. Quitting or disconnecting ends the session. Use **Resign** to
concede and stay connected until the other players finish.

### Desktop Internet lobby

The [play Worker](https://play.eenext.workers.dev/v1/info) also serves the desktop
[version 1 protocol](../../docs/lobby/openapi.yaml). New desktop installations use it automatically.
Older versions wrote an empty `server`. To switch those installations to Cloudflare, remove the
`server` key under `lobby` in `config.yaml`, or set it to the base URL below, without `/v1`.

```yaml
lobby:
  server: "https://play.eenext.workers.dev/"
```

Use **Multiplayer** to play as a guest, create an account or sign in. **Remember Password** stores a
rotating refresh token for accounts only. Guests receive no refresh token. Signing out removes a
guest's temporary identity. The hosted service does not send verification or password reset emails.
An empty `server` keeps LAN-only play. Self-hosted lobbies are supported.

Desktop and browser clients use the same `/v1` accounts, lobby, event stream and WebSocket relay.
The game list checks crate version, Git commit, simulation content and active simulation mods
including their settings. The browser checks the simulation packs.
The desktop game checks its local simulation files against the browser release when opening the
Internet lobby. The crossplay option appears when that check succeeds and simulation mods are off.
All players need the same commit. Texture quality can differ. A desktop host can leave the box
unchecked to play standard desktop matches with the full desktop setup options.

Crossplay uses the same random-map rules, Rust simulation and Iced HUD on all machines. The desktop
client reads the media index from the play service and uses its own installation for simulation.
The same `ee-aoc` binary runs one local match in a child process, isolated from the lobby.
The relay forwards orders, pause state and checksums.

When updating an installation for 16 players, rebuild the Worker lobby module, simulation worker,
page, setup catalog and desktop client from the same commit. Publish the complete web bundle together.
Earlier v1 lobby servers reject rooms above eight players. Crossplay identities include the
`ee-lockstep-3` protocol name and simulation data hash, so older two-player clients cannot join.
Desktop LAN games use the host's embedded server and require no hosted service.

To test a matching local build with Wrangler running, use the desktop fixture and Playwright.
Run a second time with `--native-host` to swap the host. Add `--ai-players 14` to the desktop-hosted
run to fill all 16 seats. Each test creates a temporary private game and compares both simulations
at pause and after resignation.

```powershell
python -I tools/wasm/crossplay_test.py http://127.0.0.1:8795/ --exe build/rust/release/ee-aoc.exe --data build/sim/stage/web-ci --slot 7
```

For a local server on port 8795, run `cargo test --locked -p ee_lobby_edge --test desktop -- --ignored`.
The tests run desktop clients through account and guest sign-in, SSE, private staging, scenario transfer,
launch, both binary relay channels, ticket reuse, disconnect and cleanup. A full room test connects
16 desktop clients and exchanges game frames between the host and every guest. These tests connect
only to loopback.

For local multiplayer, use Wrangler in place of `client.py serve` after building the client.
The Python server only handles static files.

```powershell
npm.cmd ci --prefix tools/wasm --no-audit --no-fund
tools/wasm/node_modules/.bin/wrangler.cmd dev --local --config tools/wasm/wrangler.jsonc --port 8795
```

Open [the local Worker](http://127.0.0.1:8795/) or test it from another terminal with
`node tools/wasm/client/multiplayer-test.cjs http://127.0.0.1:8795/ build/wasm-client`.
Pass `<crate-version>@<full-commit>` as the third argument to check the build identity the browser sends
when it hosts a game.

## Shared Rust code

| Package | Responsibility |
| --- | --- |
| [ee_match](../../crates/ee_match/src) | Runs the same game session in a browser worker and a desktop child process. Standalone simulation tests load only `ee_match::catalog` with default features disabled. |
| [ee_match_api](../../crates/ee_match_api/src) | Defines requests, orders, snapshots and the multiplayer lockstep protocol. |
| [ee_play](../../crates/ee_play/src) | Handles input, the camera, world rendering and texture upgrades on both clients. |
| [ee_web](../../crates/ee_web/src) | Connects the shared game and Iced UI to browser APIs, including texture downloads, caching and decoding. |
| [ee_web_probe](../../crates/ee_web_probe/src) | Exercises graphics, keys and downloads in a separate test page. |

The worker entry point is in [ee_game](../../crates/ee_game/src/match_worker.rs). The deployed
files keep their existing names `ee_web_sim.js` and `ee_web_sim.pack`.

## Verify a build

```powershell
python -I tools/wasm/static_site_tests.py
python -I tools/wasm/client.py verify
python -I tools/wasm/client.py test --all-maps
```

The default test drives commands, economy, age advancement, AI, fog, game results and checkpoint
recovery in Chromium. It exercises deployment changes, corrupt and missing assets, retries and
compressed WASM. It clicks the actual interface with both graphics backends, tests all three texture resolutions,
saves, reloads and continues. `--all-maps` checks seed reproducibility and runs every installed
generator with both 2 and 16 players. Each player must start with population and a distinct color.
Pass `--exe` with the path to `ee-sim` and the same `--data` as the build
to compare the setup and first five and a half minutes of a seeded Classic game against the desktop simulator.
CI checks each turn, including the AI's civilization upgrades, movement and the civilization timer.
The default test also restores a 16-player checkpoint with both Classic and Age of AI opponents.
Add `--full-matches` to play through victory and defeat and check autosave rotation.
The desktop runner generates each test game locally, including both seats of a duel and players
1, 9 and 16 of a full human roster. It replays
the same orders and checks ticks, clock, inputs, checksum and outcome after every batch.
Screenshots and generated data stay in `build/wasm-client`.

Use `build --only worker shell` or `build --only page shell` for code changes. Rebuild the
catalog with `build --only catalog` after changes to setup, map scripts or simulation data.
Use a complete build for a new checkout or release.

## Continuous deployment

On every push to `main`, the [release workflow](../../.github/workflows/release.yml) builds Windows, Linux
and macOS packages in parallel. Once all three succeed, it runs the [Cloudflare workflow](../../.github/workflows/wasm.yml)
and publishes the desktop downloads after the live check. Crossplay checks the full Git commit, even for
documentation changes. A running release finishes before the newest queued one starts. Publishing a version
tag leaves the live site alone.

The job builds the native setup exporter, the browser and lobby WASM modules and the full static site.
It tests the lobby in workerd, runs the Chromium suite and plays a two-browser match through a local Worker.
Before publishing, it checks the browser's lobby identity against the `ee_game` version and the pushed commit,
then checks the deployment with a Wrangler dry run.
The [asset fetcher](fetch_assets.py) downloads the browser subset of the project's pinned releases.
It verifies SHA-256 digests even when restoring the cache. Run it once on a clean checkout, then pass
`--data build/wasm-source` to `client.py build` to use the same inputs as the runner.

Only `main` can deploy through the `wasm-production` GitHub environment. Set its two secrets
`CLOUDFLARE_ACCOUNT_ID` and `CLOUDFLARE_API_TOKEN` for the account that owns `play`.
Use a dedicated [account API token](https://developers.cloudflare.com/fundamentals/api/get-started/account-owned-tokens/).
The deployment uses Workers Scripts Write on the hosting account. For a token issued through the dashboard,
prefer [Editor access](https://developers.cloudflare.com/workers/authorization/workers/) limited to the existing
`play` Worker. Only the publish step passes credentials to Wrangler. A rolling release checks both
secret names before building the web client. [GitHub requires the caller to pass them](https://docs.github.com/en/actions/how-tos/reuse-automations/reuse-workflows#using-inputs-and-secrets-in-a-reusable-workflow)
even though the called jobs select the environment. A manual run without credentials can still check the bundle.
Wrangler deploys the static game and the lobby together. [The live check](check_live.py)
checks the desktop lobby API version and compares the runtime, manifests and sample game data against the tested files.
Run `python -I tools/wasm/check_live.py` from a checkout containing the published build to repeat it.

## Cloudflare hosting

Only `build/wasm-client/site` is served. Keep game data out of Git. The [Wrangler configuration](wrangler.jsonc)
serves static files directly. The [lobby Worker](lobby/index.js) handles `/v1/*` for both clients. Old tabs that still
use `/api/rooms` receive a refresh notice. One SQLite Durable Object manages accounts, staging rooms, event streams
and temporary scenario files. Each launched game has its own binary WebSocket relay. The Worker
runs [the desktop room rules](../../crates/ee_lobby_rooms) through a small server-only WASM module.
A full build includes it. Use `python -I tools/wasm/client.py build --only lobby` to rebuild it alone.
The simulation, its Lua AI and the rendering
all run on the player's computer. `verify` checks file types, asset hashes, referenced files and
the [free static limits](https://developers.cloudflare.com/workers/platform/limits/) of 20,000 files and 25 MiB per file.
[Static requests are free](https://developers.cloudflare.com/workers/static-assets/billing-and-limitations/).
The lobby uses [Workers](https://developers.cloudflare.com/workers/platform/limits/) and
[Durable Objects](https://developers.cloudflare.com/durable-objects/platform/pricing/) quotas.
The free plan has daily limits. No R2 bucket is needed. A deployment distributes the installed game media.
Check distribution rights before publishing.

The following local check uses Wrangler's dry run. It doesn't publish.

```powershell
npm.cmd ci --prefix tools/wasm --no-audit --no-fund
tools/wasm/node_modules/.bin/wrangler.cmd deploy --dry-run --config tools/wasm/wrangler.jsonc --outdir build/wasm-client/dry-run
```

Deploy the complete generated site as one version. The build records a revision of the runtime,
media and match catalog. An open menu that sees a different revision at game start prompts for
a refresh. Hashed objects under `assets/` use immutable caching. After a successful catalog or
media build, older verified objects are preserved under `build/wasm-client/retired`. Verification
itself is read-only and rejects extra files. If using a separate media host, build with `--assets https://assets.example.org/game/`
and serve the contents of `assets/` there with cross-origin GET enabled for the page's origin.

## Earlier experiments

The [research notes](../../docs/WASM_CLIENT_PLAN.md) cover the portability experiments.
Use `probe.py` for the lower-level checks below.

## Setup

Tested on Windows with the repository's Rust 1.99.1, Python 3.12, Node 26.14.0, Emscripten 7.0.5,
wasm-bindgen 0.2.100 and Playwright Core 1.66.1. Run these commands from the checkout root in PowerShell.
Skip tools you already have. The CLI version must match `wasm-bindgen` in `Cargo.lock`.

```powershell
rustup target add wasm32-unknown-unknown wasm32-unknown-emscripten
cargo install wasm-bindgen-cli --version 0.2.100 --locked --root build/wasm-tools --target-dir build/wasm-tools/bindgen-build
git clone https://github.com/emscripten-core/emsdk.git build/wasm-tools/emsdk
git -C build/wasm-tools/emsdk checkout 8a318c8b9a41a21936328f0fdff3498d46b7b518
python -I build/wasm-tools/emsdk/emsdk.py install 7.0.5
python -I build/wasm-tools/emsdk/emsdk.py activate 7.0.5
npm.cmd install --no-audit --no-fund --no-save --prefix build/wasm-tools playwright-core@1.66.1
$env:PLAYWRIGHT_BROWSERS_PATH = Join-Path (Resolve-Path build/wasm-tools).Path 'browsers'
node build/wasm-tools/node_modules/playwright-core/cli.js install chromium --only-shell
```

The runner also accepts an activated `EMSDK` and `wasm-bindgen` on PATH. It uses the SDK's `emcc.exe`
and `emar.exe` on Windows. The Lua source builder already enables WASM long jumps during compilation.
The runner passes the [same setting to the linker](https://emscripten.org/docs/porting/setjmp-longjmp.html).
Emscripten 7.0.5 warns about Rust's deprecated `WASM_BIGINT` flag.

## Run

```powershell
cargo test --locked -p ee_play -p ee_web_probe --lib
python -I tools/wasm/test_catalog.py
python -I tools/wasm/probe.py ids
python -I tools/wasm/probe.py core
python -I tools/wasm/probe.py sim
python -I tools/wasm/probe.py inventory
python -I tools/wasm/probe.py catalog
python -I tools/wasm/probe.py test
python -I tools/wasm/probe.py test --with-sim --skip-build --texture sfx_nukeblast
python -I tools/wasm/probe.py serve --skip-build
```

- **`ids`** runs Rust tests from `ee_data` and `ee_sim` as wasm32 binaries under Node. This covers
  high catalog and serial numbers, table isolation, object layouts, saved class replacements, AI
  records and isolation between worlds that share handle values. It also runs the full
  [standalone unit archive suite](../../crates/ee_sim/tests/standalone_units.rs). It needs Rust,
  Emscripten and Node. It can run without a browser or installed game media.
- **`core`** expands `ids` to the single-threaded `ee_data` and `ee_sim` library tests. The
  [Node runner](core.cjs) copies the needed source, table, language and Lua fixtures into the WASM
  filesystem. The desktop gate covers the 13 tests that start OS threads and two Lua tests that
  compare exact heap sizes on a 64-bit machine. The browser's Lua job separately checks that the
  VM rejects an oversized allocation and remains usable.
- **`sim`** builds native and Emscripten versions of [standalone physics](../../crates/ee_sim/examples/standalone_physics.rs).
  The desktop parent verifies its child processes and exports eight pairs of input/output files under
  `build/wasm/fixtures`. Each Chromium worker receives only its input. The runner compares every result
  byte against native, including the checkpoint at the end of each interval. An additional worker runs
  [object lookup checks](../../crates/ee_sim/examples/support/handles.rs), the in-memory physics trace
  and two interleaved offline sessions. Workers mount the checkout's English
  strings and metadata under `/Data/lang/en` before starting. No WebGPU or texture pack is required.
- **`inventory`** counts the local PNGs and checks the dimensions of matching 4× files.
- **`catalog`** performs the same checks, hashes the installed PNGs and writes an index per tier to
  `build/wasm/catalog`. The local `index.json` maps tiers to their content-addressed JSON files.
  Each entry maps a lowercase stem to width, height, byte count and SHA-256. Identical PNGs share
  an object key. The `animations` maps list frames in numeric order. Incomplete upgrades and data
  pictures are excluded from the 4× index. No PNGs are copied. `test_catalog.py` checks these
  rules with synthetic headers. The renderer still needs logical surface sizes, atomic animation
  swaps and a queue that prioritizes visible art.
- **`test`** builds a small release Lua job for native and the worker, then a separate Rust WebGPU page.
  It opens a disposable Chromium with SwiftShader. The tests check production keys through a JS
  `BigUint64Array`, including the highest catalog and serial. They click real iced buttons, compare pixels,
  verify network ordering and cache reuse, resize the canvas, interrupt transfers and inject failures.
  Use `test --hardware` to require a non-fallback adapter without software testing flags.
- **`test --with-sim`** runs the page and the physics replay in the same tab. It checks that the
  first 4× fetch starts between worker initialization and the end of the physics run, then compares
  the trace to native. The timing uses the browser's resource and worker clocks. Run this after
  `sim` and `test` with `--skip-build`, or omit the flag to build both experiments.
- **`serve`** prints the preview URL. Open it in a browser with WebGPU enabled. Stop with Ctrl+C.
  Use `build` to compile just the page and Lua worker. `--skip-build` reuses previous artifacts after
  a successful build of the corresponding experiment. Omit it after changing Rust code.

The page uses `data/Textures/basegrass_1_1.png`, its counterpart in `data/Textures-4x`, and
`toolchain/fonts/LiberationSans-Regular.ttf`. A worktree can use the main checkout's media and fonts.
Override with `--data DIR`, `--texture STEM` or `--font FILE`. The interactive preview also accepts
an original without a 4× match. The automated upgrade test needs a pair with visibly different pixels.

### Replay a desktop save in Chromium

Use an EE-SIM save and its EEIT recording from the same run. The browser needs the exact `Data`
directory from the stage. A save alone lacks the subsequent inputs. For an existing recording,
run the `match` command below with its three paths. To make a fresh one on Windows, use an installed
open data tree with [the headless runner](../sim.py). Its `--data` option accepts a tree containing
`Data` if you keep the files outside the default location.

```powershell
cargo build --locked -p ee_game --bin ee-sim
$game = (Resolve-Path build/rust/debug/ee-sim.exe).Path
$run = (New-Item -ItemType Directory -Force build/wasm/recording).FullName
$stage = "build/sim/stage/wasm-match/Data"
python -I tools/sim.py --slot wasm-match --keep-stage --exe $game -- --seed 2 --difficulty Hard --engine ageofai --game-seconds 180 --cheats none --save-at "60000=$run/match.ees" --input-tape "$run/inputs.eeib" --checksum-trace "$run/continued.txt"
python -I tools/wasm/probe.py match --data $stage --save "$run/match.ees" --tape "$run/inputs.eeib"
```

The runner builds [native_match](../../crates/ee_sim/examples/native_match.rs) for desktop and
wasm32. It runs the desktop example, then starts two [workers](match-worker.js). One replays
the recording directly. The other restores the first advancing turn's portable checkpoint in
a fresh world before continuing. [Playwright](match.cjs) compares every line with the desktop
trace, including the loaded sample. The reference stays outside the browser. Use `--skip-build`
to reuse both executables when changing recordings.

The worker receives one local pack with the save, tape, database tables, AI modules, unit
scripts, game text and model geometry. The pack excludes textures and other saves. This is
test input for the standalone loader. It does not measure the eventual game download.

For an independent comparison against the full game, reload the same save and check all three
traces with [the replay oracle](../../docs/progress/ee-sim-native-replay.md). The next `match`
invocation replaces `build/wasm/native-match.txt`.

```powershell
python -I tools/sim.py --slot wasm-match --keep-stage --exe $game -- --seed 2 --difficulty Hard --engine ageofai --game-seconds 180 --cheats none --load-save "$run/match.ees" --checksum-trace "$run/reloaded.txt"
python -I tools/sim_oracle.py native-trace build/wasm/native-match.txt "$run/continued.txt" "$run/reloaded.txt"
```

To repeat the longer check, use `--game-seconds 1200` for both runs. The save at 60 seconds
exercises three later inputs with this seed. A second recording with `--save-at "1000000=$run/match.ees"`
starts after units have left play while other units still reference them. Keep each recording
with its own tape and traces.

### Repeat the upload measurements

After `test` builds the page, this exercises a 2048² texture, a 4096² texture, an animation frame
and a terrain tile. Each invocation uses a fresh browser context.

```powershell
foreach ($name in 'bld_priesttower_03t','sfx_nukeblast','bld_house_06t@1','basegrass_1_1') {
    foreach ($run in 1..3) {
        python -I tools/wasm/probe.py test --skip-build --texture $name
        if ($LASTEXITCODE) { throw "Texture test failed for $name" }
    }
}
```

`responseToSubmitMs` starts at the end of the download and ends after the first draw of the
replacement. `maxGapMs` reports the longest animation callback gap from the click through two more
frames. `drawMs` covers the final frame's Rust draw call. For images over 4 MiB decoded, the test
also observes the GPU queue and checks the uploaded bands against Chromium's decoder.
`WASM linear memory` reads the page and decoder's `memory.buffer.byteLength` after each tier is
drawn. These figures measure allocated WASM capacity. They exclude the simulation, JS buffers,
the browser's own memory and GPU resources.

Only the selected PNGs and a generated one-entry manifest are served from a second local origin.
The runner serves static code and the font from the first. Screenshots (`build/wasm/original.png`
and `build/wasm/4x.png`), traces, SDKs and compiled artifacts stay under ignored `build/`. Keep them
out of source control. These loopback checks do not measure a CDN or GPU hardware performance.
