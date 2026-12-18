# Retiring unbounded record references

## Result

The first target in the [simulation safety plan](sim-zero-unsafe.md#next-work) was the set of game adapters which took an address and returned a reference with a lifetime chosen by the caller. At `1020ac5f42` there were 39 calls to `at_head_mut`, 20 to `ref_of` and 12 to `ref_mut`, including calls inside forwarding methods. All 71 calls and all three definitions are gone. The old unit, class, town, statistics and map reference accessors were deleted too. The previous offset-only unit test was replaced with an arena removal and replacement test.

Use these commands from the repository root to repeat the inventory and compare the same source census. The first search should return no matches.

```sh
rg '\b(at_head_mut|ref_of|ref_mut)\b' crates/ee_game/src
python3 -I tools/port/unsafe_census.py --ratchet 1020ac5f42
```

The baseline includes the upstream renderer safety work. The six C-style metrics count overlapping patterns. The accepted Lua runtime is outside this inventory.

| Scope | Unsafe blocks before | Unsafe blocks after | C-style matches before | C-style matches after |
| --- | ---: | ---: | ---: | ---: |
| ee_game | 35 | 30 | 1,484 | 1,474 |
| ee_sim | 0 | 0 | 1,212 | 1,212 |
| ee_render | 0 | 0 | 96 | 96 |
| Total | 35 | 30 | 2,792 | 2,782 |

The five deleted unsafe blocks created unbounded references (two), reconstructed the ambient sound vector, and reclaimed the effects and mouse allocations. Game raw pointer signatures fell from 52 to 49 and pointer casts from 83 to 79. There are still two unsafe functions and one unsafe implementation in the game census. The signature counts miss many address-like integers, so the removed call paths are a separate measure.

## Ownership and lifetime

- [Arena records](../../crates/ee_game/src/gamecpp/records.rs) resolve against the supplied simulation world. The network name edit receives the world already held by the session. Editor terrain writes resolve the published map key in that world, since the world can own a second map during loading. Tile teardown detaches the list of units before releasing references and reacquires the map after callbacks.
- [Render lists](../../crates/ee_game/src/gamecpp/render_object.rs) write through the pool by index. Addresses used for selection and sorting remain identity values. Labels are collected during fill and published after releasing the pool lock. Graphics worker waits and rasterizer calls use snapshots outside the graphics record lock.
- [Save chunks](../../crates/ee_game/src/gamecpp/persistent.rs) use a tag and a checked payload type. The tag written to a file is independent of the runtime key. Retiring a key prevents new readers while an existing snapshot can finish. Object transfer and staged calamity teardown still require exclusive ownership. A live reader at these transfer points is a logic error.
- [Owned slots](../../crates/ee_game/src/gamecpp/slots.rs) give each allocation a fresh, nonzero key. The table releases its mutex before operations on a value. Headers, locks, graphics workers, mouse state, effects, storm links and cheats have typed owners. Effects share an owned manager with short locks for its store and goal markers. Releasing an effects manager requires its outstanding operations to finish.
- [Ambient audio](../../crates/ee_game/src/gamecpp/ambient_io.rs) owns a vector of sounds and lends each slot through the host borrow. The cliff table owns its rows. The two fixed thread names and the ambient manager no longer occupy legacy global storage.

## Remaining boundary

Some [legacy operations](../../crates/ee_game/src/gamecpp/global_objects.rs) still take a numeric address supplied by the game. Map and tile operations share one access lock. Wide and narrow string edits share another. Their callbacks cannot return a borrow. These locks prevent overlapping edits through those accessors. They cannot verify that the caller supplied a live address or protect independent access outside the lock. The caller must still keep the record alive and avoid retaining the address across replacement. The next storage work should move these callers to owners, beginning with the remaining map and tile hosts and string slots.

## LAN launch

The first two-client validation timed out during launch. A host thread stack capture showed a local connection request inside a world edit waiting for the communications tick lock. The remote request held that lock while waiting for the same world. [Local input filtering](../../crates/ee_game/src/gamecpp/session_objs.rs) and [remote connection handling](../../crates/ee_net/src/net/server.rs) now acquire the reentrant tick guard first, then enter the world. A retired server skips the edit and releases the message.

A repeat run exposed an outer lock in the [window pump](../../crates/ee_game/src/gamecpp/window_pump.rs). The command had released its world borrow, but the writer guard was still live when the deferred local join ran. The pump now queues local delivery around the entire command. It releases the writer before delivering the join and reacquires the thread message lock last. Exercise this path with two clients joining at nearly the same time. A single successful launch missed the race during diagnosis.

## Validation

The six-crate test run covering ee_net, ee_lua, ee_sim, ee_data, ee_game and ee_render passed 9,315 tests with five ignored. The final pump change at `984527eb7a` is compiled only outside unit tests. Workspace checks for tests and examples passed with warnings. Formatting, generated records, global access checks, C interface classification and the unsafe census against `1020ac5f42` passed.

The [release checks](screens.md#reproducing-the-checks) use the same executable for both LAN clients. The build script reported an unavailable Git revision and seeded the lobby checksum with `unknown`. These runs exercise same-build play only.

The ee_game rerun passed 2,415 tests with three ignored. The 45-minute replay matched all 3,086 checksum ticks byte for byte. Reloading the save from minute ten matched all 2,400 remaining ticks. The editor script matched all 9,358 lines from version 287 and all 25,315 ordered Rust view records. The live tour passed its input and view checks and matched all 54 distinct records.

Three two-client LAN sessions passed staging chat, launch and 15 seconds of play. Two ran concurrently and finished at host/joiner physics ticks 795/794 and 735/735. The separate run finished at 771/769.
