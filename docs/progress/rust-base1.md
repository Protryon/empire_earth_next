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
