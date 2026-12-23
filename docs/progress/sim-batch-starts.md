# What a game costs around the game itself, in a batch (2026-12-23)

`sim_bench --batch` plays several games in one EE-SIM process. These notes say where a later game's time goes outside
its ticks, now that the threads wait for events instead of sleeping (`7622c2d781`, `5ebe89c6d3`), and what is still
open.

## Clock per phase

Release build of `5ebe89c6d3`; games of 900 seconds, Classic against Classic, Hard, Small, seeds 16 to 25. The mean of
the nine later games of a process, 18 games in each column. The machine was busy with other builds, so the second
column is partly their doing.

| phase | one game at a time | ten processes at once |
|---|---|---|
| leaving the last game | 96 ms | 613 ms |
| menus | 7 ms | 25 ms |
| lobby | 38 ms | 194 ms |
| loading | 172 ms | 469 ms |
| the game, first tick included | 6,653 ms | 6,093 ms |
| all, with the time between the phases | 6,995 ms | 7,548 ms |

The two columns come from different runs; compare the phases, not the games. What stands around a game does not grow
with its length: a 45 minute game pays the same.

## What works meanwhile

From 358 snapshots of the whole process over the starts of 18 later games, played one at a time and one game second
long. Every thread is stopped at the same moment, so the shares are of clock time. The ms are rough: they spread the
start's measured 194 ms of processor time over the snapshots in which a thread worked.

| share | about | what |
|---|---|---|
| 33% | 75 ms | the random map's generator; `Clumps::pick_direction` is half of it |
| 12% | 28 ms | compiling the AI's Lua modules, in the first tick |
| 10% | 24 ms | the rest of the first tick: other Lua, then the simulation |
| 13% | 29 ms | other work of the pre-loading thread: reading files, creating the world and its players |
| 8% | 19 ms | the path finder's regions |
| 8% | 17 ms | the interface's own work: closing the last game's Lua, the forms |
| 8% | 18 ms | nobody works: the driver has set a lobby line or clicked, and the interface has not looked yet |
| 7% | 16 ms | nobody works: hand-overs between the threads |

So loading and the first tick are work, and there is little waiting left when one game runs alone. With ten processes
the same steps take three to six times as long, probably because each hand-over waits for a processor.

## Open suggestions

None of these has been built or timed.

- **The interface looks once a millisecond.** `sed_run::on_ui` posts an action that does not end the interface's pause
  (`UiPosts::wait`). If it did, most of the 8% above would go: at best about 18 ms a game.
- **Compiled Lua modules.** Each game compiles the same modules again. Keeping them needs Lua's binary chunks, which
  means new unsafe code and a store that outlives a game, for about 28 ms.
- **The map generator** is the largest piece. It draws random numbers all the way, so a change must keep every draw
  and its order.
- **The simulation's thread runs above everything else.** It is `TimeCritical` (`crates/ee_game/src/physics.rs`), which
  Windows turns into base priority 15 even in a process below normal; a normal program has 8, the other threads of
  EE-SIM have 6. This was read from a running game. So `sim_bench`'s "below normal" does not hold for the thread that
  does the work, and a game that starts probably waits behind the ticks of the others. A normal priority in EE-SIM
  should be kinder to the starts and to everything else on the machine. The benches themselves could then take longer
  beside a build. That is a choice, not only a speed-up.
- **`ee_sim` at opt-level 2.** A tick misses the first-level code cache about three times as often as the data cache
  (sim-cache-misses.md), so smaller code could win more than the extra inlining. To try it, add
  `[profile.release.package.ee_sim]` with `opt-level = 2`. Time it with ten processes at once as well as one, and
  compare the checksums of seeds 2 to 7. A build was started and stopped before it finished, so nothing is known about
  its size or speed.
