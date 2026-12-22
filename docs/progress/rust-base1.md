# rust-base1: the lower crates' process state

The lane takes the process-wide statics out of `ee_audio`, `ee_net`, `ee_net_tcp`, `ee_data` (hand-written files) and
`ee_base`, and the C-style code beside them. One section per crate: the census (each static, who writes it, which threads
touch it, its verdict), then what changed.

## ee_audio

15 mutable statics before, 1 after.

| Static | Written by | Threads | Verdict |
|---|---|---|---|
| `mixer/real.rs` `MIXER`, `OUTPUT_DEVICE` | start, settings, every sound | UI, physics, scavenger, device | owned: `OutputMixer` (the mixer, its device, its name) behind `Arc<dyn MixerPlugin>`, in its mixer's entry |
| `mixer/device.rs` `DEVICE` | open, close, the headless clock | UI, physics | owned: `Device`, held by the `OutputMixer`; its drop joins the thread |
| `sound/objects.rs` `SAMPLES` | load, play, scavenger | UI, physics, scavenger, device | owned: the mixer's own samples, under the lock its channels have |
| `sound/objects.rs` `NODES`, `POOL`, `POOL_LOCK` | play, scavenger, game records | UI, physics, scavenger | one `NodePool` in the engine, one lock |
| `sound/objects.rs` `SCORES`; `dmusic/seam.rs` `LOADERS`, `SEGMENTS`, `PERFS` | the conductor | UI, music, device | owned: a `Score` holds its segment, a running conductor its loader and performance, the music source the performance it renders |
| `sound/conductorobj.rs` `CONDUCTORS` | the start | UI, music, device | owned: a mixer's entry holds its conductor |
| `sound/mixerobj.rs` `MIXERS`; `sound/managerobj.rs` `MANAGERS` | start, shutdown | UI, physics, music | in the engine: `Mixers`, `Managers` |
| `sound/managerobj.rs` `ON` (`EE_SOUND_STATS`) | first use | scavenger, device | gone: read when a manager is made |
| `sound/engine.rs` `ENGINE` (new) | the above | UI, physics, music, scavenger; never the device's thread | stays: the game names mixers, conductors, managers and nodes by `Copy` handles, nodes in its records too, and none of its callers has a borrow of the engine |

The game would have to hand the engine down for `ENGINE` to go: about 60 calls in `ee_game`, 35 of them
`managerobj::current()`, in files of four lanes. The place for it is the session's shared state.

What changed beside the statics:

- **The device's thread takes no table lock.** It held the mixer's lock and then the global sample table's, looked the
  conductor up by a number, and wrote the statistics to the terminal from the audio callback. It now takes the mixer's
  channels, then its music source and the performance; the scavenger's pass writes the statistics.
- **The plug-in's function table** (32 `Option<fn>`s, their names, integer codes, out parameters) is the trait
  `MixerPlugin`: `Result<(), MixerCode>`, `ChannelState`, returned values. The entries nobody used (the processor's load,
  the DirectSound interface, the timer delay, mixing ahead, the window's messages) are gone.
- **No poisoning.** `parking_lot` locks: a panic on one thread no longer stops the next one that plays a sound.
- **The lock order** is a manager's menu music, its state, then leaves (the sound path, a node, the mixer's channels). No
  lock of the engine is held across a call into a mixer, a conductor or a manager.
- **A free node cannot be freed twice**: a reference too many given back put the node into the pool twice, and two sounds
  then shared it.

The goldens (`golden_*.txt`, `mixer/golden.txt`) are unchanged. Events only the C++ had (the pool's own lock, the dead
plug-in entries) are printed by the replay itself and marked "gone" there. The test of the reentrant section went with
the section: the manager's state is a plain lock now, and a call from inside would already have panicked before.

Left: a load still finds, reads and decodes its file under the manager's lock, as the original did, so a play waits for
it.

## ee_data

10 mutable statics before, none after (`ee_data_startup`, the program that measures the loader, keeps its allocator's
counters; `media.rs` has two in a test).

| Static | Written by | Threads | Verdict |
|---|---|---|---|
| `ffi.rs` `GAME_RULES` | the load, a mod's rules, EE-SIM | loader, UI, physics | gone: the rules are in `SimulationData` |
| `rules.rs` `OVERRIDES` | EE-SIM's `--set` | start, loader | owned: an `Overrides` value in the `Content` that reads the documents |
| `tables.rs` `WEAPON_TO_HIT_FACTORS`, `AI_TARGETING`, `WORLD`, `CP_BEHAVIORS`, `TABLES` | the load | loader, UI, physics | gone: `SimulationData` has each table |
| `db_tables.rs` `ANIMALS`, `BUTTONS`, `MEDIA` | the load and the unload | loader, UI, render | gone: what the simulation reads is in `SimulationData`, the images and media the game holds in the game |

There were two copies of the tables: these statics, and the `SimulationData` a world reads. `SimulationData` is the only
one now. `ee_game::gamecpp::database` publishes it as an `Arc`: a reader takes the current snapshot and holds no lock
while it reads, the loader replaces what it changes, and a session's world keeps the reference it got. That module has
the one static left, in `ee_game`; it goes when the session hands its tables to the screens.

`content.rs` and `text.rs` no longer switch `needless_range_loop` off; their index loops are iterators.

## ee_base

37 statics with a lock or an atomic before (outside tests), 25 after, and 24 once `ee_net` stops recording its socket
errors here.

Gone or changed:

| Static | Written by | Threads | Verdict |
|---|---|---|---|
| `input/system.rs`, six: both devices, their buffered events, the double press delay, the window flag | start, window events, settings | UI, physics | one `SYSTEM`: a device and its events change together under one lock |
| `time/mod.rs` `TIME` | start, shutdown | all | gone: `current_time()` reads the monotonic counter; a `TimePoll` is a value |
| `error/mod.rs` `FILTERS` | start, shutdown | all | `OnceLock`, read by the first message |
| `error/mod.rs` `NATIVE_ERROR` | file, socket and COM failures | all | goes with `ee_net`'s change: an error carries its own code |
| `ustring/startup.rs` `STARTUP_PATHS` (two locks) | start | all | one `OnceLock` |
| `plat_core/path.rs` `VOLUMES` | only tests | all | gone: every volume is the root |
| `plat_core/sim.rs` `SIM_SEED_SET`, `SIM_SEED` | EE-SIM's start | start, simulation | one `Option<u32>` |
| `plat_winit/window.rs` `HAS_DEFERRED_VISIBLE` | the event loop | UI, main | gone: the window's snapshot has the same field |
| `plat_winit/services.rs` `APP` | start | main | `OnceLock` |

Staying:

| Static | Written by | Threads | Why |
|---|---|---|---|
| `input/system.rs` `SYSTEM`; `input/bindings.rs` `KEYS` | window events, settings | UI, physics | the process has one keyboard, one mouse and one set of keys, read all over the game |
| `plat_core/config.rs` `STORE` | settings | all | the one `config.yaml`: a second copy would write over the first |
| `plat_winit` `OWNER`, `INPUT`, `WINDOW`, `NEXT_ID`, `native.rs` `WINDOW`; `message.rs` `HANDLER` | the event loop | main, UI | a process has one event loop, on the main thread; the others reach it only through these |
| `fs/handle.rs` `FILES`, `IDLE` | file open and close | all | files are named by a number in the game's records |
| `ts/mod.rs` `SCHEDULER` | thread start and end | all | the register of the process's threads |
| `util/system.rs` `SHUTDOWN`, `IN_PROGRESS`; `error/mod.rs` `IN_VERIFY` | start, exit, a failed check | all | the process's exit and its abort report |
| `plat_core/sim.rs` `SIM_MODE`, `SIM_RUN`, `SIM_SEED`, `SIM_PORT_OFFSET`, `DEBUG_HANDLER`; `sim_clock.rs` `ACTIVE`, `CURRENT` | EE-SIM's and the harness's start | all | test switches; the clock is read by every thread, without a lock while no factor is set |
| `plat_ui/font.rs` `REGISTRY` | start | UI, loader | the fonts by family, filled once |
| `ts/held.rs` `STATE` | first use | all | whether locks are traced, read once from the environment |
| `game_file.rs` `COUNTER` | a new temporary file | all | makes the names of one process differ |

The `OnceLock`s (`QUANT_TABLE`, `CATALOG`, `STANDALONE`, `ADDED`, `DRIVER_PATHS`, `ORIGIN`, the font and message
constants) are set once and stay.

Beside the statics:

- **Text searches answer `Option` and slices.** `ustring::find` and `find_backwards` gave the text's length for "not
  found", `tokenize` gave pairs of first and last positions; the comparisons gave C's signed integers. They are
  `Option<usize>`, the tokens themselves and `Ordering`. `plat_core/string.rs`, a second set of names over `utf8.rs`, is
  gone; the UCRT's golden rows run on `utf8.rs`.
- **Code nobody called is gone**: the UTF-16, UTF-32 and to-1252 conversions, FILETIME, the quantized vector's index,
  `retry_replace`, the volume map and others.

Left, in other lanes' files: `util::fp::set_precision` does nothing on the systems we build for and has about 20
callers; `fs::effect_file::EffectFile` has integer statuses and out parameters, with its users in about 50 files of
`ee_render::gfx`.
