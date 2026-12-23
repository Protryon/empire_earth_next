# What long and large games pay per tick (2026-12-23)

Headless Classic games (EE-SIM, Hard, release build), after the performance batches b1 to b9. This is what is left, in
order of size, for whoever goes on.

## Cost of a tick by game and period

Wall time in ms per tick, about 16 ticks a game second. One run each, two games at a time, with traces of checksums and
AI lines on, while other work ran on the machine. So read it as the shape, not as a benchmark; islands ran beside a
build in its last half hour. (The build: `d1b877558c` with `d93da04002`, `85bd1c4e96` and `81ed720fdb`.)

| game | seed | first | second | third period |
|---|---|---|---|---|
| 6 players, Large Plains, 90 min in periods of 30 | 6 | 1.72 | 3.52 | 4.97 |
| 4 players, Medium Continental, Age of AI and Boom, 90 min | 7 | 1.23 | 2.71 | 2.67 |
| 4 players, Medium Small Islands, 90 min | 5 | 0.97 | 2.90 | 7.43 |
| 4 players, Medium Continental, starts in the Atomic Age, 60 min in periods of 20 | 8 | 3.96 | 4.50 | 3.31 |
| 4 players, Large Continental, starts in the Nano Age, 80 min in periods of 40 | 9 | 5.94 | 7.31 | |

## Where the time goes

Share of the tick in the Atomic Age and Nano Age games above, each sample given to its innermost function that names a
subsystem (2,022 and 4,743 samples, release build of b8, so before the last two commits; about one point of error on
the large rows).

| part | Atomic | Nano |
|---|---|---|
| Lua: virtual machine, tables, collector | 19.0 | 14.3 |
| physics step (`units::pm`) | 12.7 | 15.7 |
| effects (`ee_render::gfx`, stepped in the tick) | 10.7 | 8.9 |
| Lua: host calls (`units_bind`, `units_state`) | 10.1 | 9.4 |
| goals and scripts (`AiStep`, `GoalCall`) | 8.0 | 9.2 |
| rest of the unit update (sweep, `update_steps`) | 7.0 | 6.5 |
| `UnitPhase::prepare` | 5.0 | 6.7 |
| path search, waypoints | 4.6 | 7.1 |
| target search, combat | 5.8 | 4.0 |
| animation, class updates | 5.2 | 4.8 |
| strategy outside Lua (views, roster) | 4.0 | 4.2 |
| conditions | 3.8 | 4.9 |
| area effects | 1.2 | 1.7 |
| group validation | 0.5 | 0.8 |

## Notes on what is left

- **Effects.** About 1,300 are stepped in a tick of the Atomic Age battle, each 2 KB. The first touch of each one's
  memory (`EffectRef::cell`) is 1.7% of the tick; only smaller records or stepping fewer effects would help there. A queue
  by end time for the particles is possible, since a particle compares an absolute clock, but saves must then write
  the same ages and the displayed game must take the same path.
- **Emitters** (about 12 live): 1.5% of the Atomic Age tick, more than half of it for creating the particles they
  emit, the rest spread over tag points and sound. No single hot spot; at most 0.5% to win, so left alone.
- **`UnitPhase::prepare`.** Half of its time with what it calls is its own code. The profile has functions, not lines.
  The only bulk work there is the walk over all units with the inlined test for swimming animals, so this is probably
  the first read of each unit's memory in the tick (see `sim-cache-misses.md`), not computation.
- **Group validation** (`first_invalid_in`) reads two cache lines per member and tick. No cheap flag was found that
  every change of a member would clear, so there is no safe cache for it yet.
- **Farms** matter on islands only: every farm effect installs its field on the unit each tick, changed or not.

## Why the third half hour on Small Islands costs so much

The game of the table (seed 5), profiled per half hour with the release build of b9. The rise is real: it shows in three
builds, and in steps of ten minutes the tick costs 0.8, 1.1, 1.5, 2.2, 2.8, 4.2, 6.0, 7.6 and 7.5 ms. Most of it is a
larger game: a computer player goes from about 100 units at minute 49 to 150 to 215 at minutes 69 to 79, and the
buildings of the game from 23 to 80. The tick costs 2.56 times the second half hour. These parts grow faster than that:

| part | second, us a tick | third, us a tick | share of the third |
|---|---|---|---|
| effects manager | 124 | 574 | 7.7% |
| path search steps (`PathSearch::expand`) | 20 | 290 | 4% |
| conditions (`ask`), with the paths they finish | 62 | 280 | 3.8% |
| the scripts' `ai.find_site` | 2 | 159 | 2.1% |

- **Path searches.** The two large callers are the queue pass of the tick (1.5% of the tick) and `waypoint_step`
  (1.6%). The second finishes a unit's queued search at once, because the unit has reached its last point; the original
  does the same, and doing it later would change the game. From reading the code, not from a count: whether searches
  repeat or fail across water is still open. `sim.tile_searches.profile` lists every search with its steps and is the
  next thing to run.
- **Effects.** Ripples (423 at minutes 80 to 85) have a fixed life in the code, so they do end; there are many because
  many are made. The 117 farm effects live as long as their farms. No effect was found that never ends, but nobody
  has listed the live effects by kind and age.
- **`ai.find_site`** with a margin checks whole blocks, and neighbouring sites share most of their tiles, so a search
  that finds nothing checks one tile up to (size + 2) squared times. Half of its cost (1.1% of the tick) is in there.

## The random byte per tile in a save

Two runs of one game gave saves that differed in one byte for thousands of terrain points. That byte is the ground's
shade (`GeTmPoint::color_table_index`), from a fractal that was seeded with the clock, as in the original. Only drawing
reads it: the terrain renderer, the minimap and the volcano's mesh colours. Units, AI, combat, paths and checksums do
not, and the fractal has a random stream of its own, so machines could not come apart through it. The
fractal now takes the game's own seed (read, nothing drawn): one game always looks the same, two maps still differ.
Two saves of the same game now differ only in their date and the times in the multiplayer part.
