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

None of these has been built or timed. (The thread priority below has been tested.)

- **The interface looks once a millisecond.** `sed_run::on_ui` posts an action that does not end the interface's pause
  (`UiPosts::wait`). If it did, most of the 8% above would go: at best about 18 ms a game.
- **Compiled Lua modules.** Each game compiles the same modules again. Keeping them needs Lua's binary chunks, which
  means new unsafe code and a store that outlives a game, for about 28 ms.
- **The map generator** is the largest piece. It draws random numbers all the way, so a change must keep every draw
  and its order.
- **`ee_sim` at opt-level 2.** A tick misses the first-level code cache about three times as often as the data cache
  (sim-cache-misses.md), so smaller code could win more than the extra inlining. To try it, add
  `[profile.release.package.ee_sim]` with `opt-level = 2`. Time it with ten processes at once as well as one, and
  compare the checksums of seeds 2 to 7. A build was started and stopped before it finished, so nothing is known about
  its size or speed.

## The simulation thread's priority: tested, left as it is

The simulation's thread is `TimeCritical` (`crates/ee_game/src/physics.rs`). Windows turns that into base priority 15
even in a process below normal; a normal program has 8, a build below normal and the other threads of EE-SIM have 6.
So `sim_bench`'s "below normal" does not hold for the thread that does the work. The same exe was played with that
thread lowered from outside, ten games at once, whole rounds in turns. The machine ran up to eight compilers besides,
and in the rows "busy" also eight processes below normal that only compute. Clock and processor time are per game,
without a process's first game. "Late" is how late a normal program wakes from a sleep of 1 ms.

| thread | load | clock, unchanged -> lowered | processor time | late, worst 1% begin at | late, worst |
|---|---|---|---|---|---|
| Normal (6) | builds | 7.9 -> 13.9 s | +13% ±1.4 | 15 -> 3 ms | 5.0 -> 0.5 s |
| Normal (6) | busy | 8.7 -> 20.8 s | +14% ±1.0 | 6 -> 1 ms | 2.2 -> 0.07 s |
| Above normal (7) | builds | 9.1 -> 8.8 s | +7% ±1.5 | 19 -> 2 ms | 3.4 -> 0.04 s |
| Above normal (7) | busy | 8.3 -> 9.4 s | +13% ±1.6 | 2 -> 3 ms | 0.6 -> 0.1 s |

- One game at a time beside 3 to 11 compilers, Normal: 6.7 -> 12.3 s (5 games each).
- Below normal (5): on the full machine the games were starved. The round was stopped after ten minutes.
- Above normal stays above the builds and below normal programs. A whole round of ten processes took longer in three of
  four pairs (58.6 -> 69.9 s with builds, 65.0 -> 70.5 s busy, two rounds each). That is too few rounds to settle it,
  but it does not show that the benches lose nothing.
- No round ran on a quiet machine. Every game played out the same with every setting that finished.
