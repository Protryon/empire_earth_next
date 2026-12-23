# Where the time of a unit's turn goes

Notes from the performance work of 2026-12-22 and 23, for whoever looks for the next shorter unit turn. All shares are
of processor time. No unit's turn changes nothing: an idle unit moves at least its next trigger time. So a unit can
get a shorter turn, as the fish did (`4aae4d6082`), but it can't be skipped.

## A four-player game of one hour

One profile of a release build (LTO, `10cf7a01aa`): four Classic players, Hard, Medium Continental, seed 8, 3600 game
seconds. It has 3,263 samples of the simulation thread, so a row of 1% is good to about 0.2 points.

| part | share of the thread |
|---|---|
| Lua, with the bindings it calls | 29.5% |
| the unit's steps after its AI step (`Sequence::run`), in all | 20.4% |
| - physics, with contacts | 9.0% |
| - citizens: work timer and production | 2.9% |
| - animation | 1.6% |
| - effects | 1.2% |
| - camouflage timer | 1.1% |
| - reads between the steps | 1.0% |
| - animals | 1.0% |
| - buildings | 0.9% |
| - armed buildings | 0.6% |
| - the loop itself, turrets and wheels, timers, sound | 1.2% |
| the visual effects manager (`gfx::effect_manager`) | 13.7% |

The functions that only aircraft use take about 0.25%. A profile by function can't tell a standing soldier from a
fighting one, so this table does not say which kind of unit costs most.

The camouflage timer took 0 to 0.3% in two-player games. Here about two thirds of it is the search for enemy units that
could see through a unit's cloak (`detected` in `cls_status_host.rs`).

## A citizen who stands and gathers

From a quick build (no LTO) of `d86dfce04c` with a clock around every step: seeds 16 and 18, two players, 1800 game
seconds, 1.07 million turns. The clocks are about a tenth of the total. Use the shares only roughly.

| step | share of the turn |
|---|---|
| AI step: conditions, command, goal | 45% |
| contacts | 15% |
| the rest of physics | 8% |
| reads between the steps | 8% |
| work timer and production | 7% |
| animation | 7% |
| effects, camouflage, sound | 6% |
| dispatch and end, mostly the clocks | 3% |

- In 67 of 68 sampled turns the AI step changed nothing.
- 40% of the turns resolve contacts, and 71% of those contacts push a neighbour. Only 1.3% of the turns end in a move.
  The contacts still can't be left out: the push written to the neighbour stays until the neighbour's own turn.

These citizens were the largest group: about 45% of the time of all unit turns, and walking citizens 18% (an earlier
quick build with such clocks, two-player games and one with four computer players on a Large map).

## Tried or looked at, and dropped

| idea | why not |
|---|---|
| Keep the answer to "is this unit on water" (about 0.95% of the thread) | Four places in the game set a tile's terrain: `gamecpp/map.rs`, `native_terrain.rs`, `offline_terrain.rs`, `world_save.rs`. The first also serves the cliff update, so terrain may change after loading and a kept answer could be stale. Not written. |
| A short turn for idle buildings | They take 0.74% of the thread, in about a dozen small parts. Perhaps 0.3% could be won. Not written. |
| One borrow for all steps after physics | Those steps take about 6.6% without the citizens' work. Lookups and the loop are at most 2.4%, and part of that is the first touch of the record, which stays. Under 1% expected. Not written. |
| Fields read every turn moved together in `complex` | Slower: +2.7% ±0.9 alone, +0.9% ±0.6 with ten games at once (quick builds; see `sim-cache-misses.md`). |
| Unit ids in a dense table instead of the hash map | No gain: -0.8% ±1.0 and -0.0% ±0.9 alone, +0.2% ±0.5 with ten games at once (quick builds), for about 50 more lines. |

The shares in the first three rows are from release builds of two-player games of 30 minutes.

A walking land unit's step is 4.7% of the thread there and has no single large part: the move to a new tile 1.4% (half
of it sight), speed 1.0% (mostly the slope of the ground), turning 0.65%, clipping 0.4%.

## Next step

Split the four-player hour by kind of unit and by state (standing, walking, fighting, dead), with soldiers, aircraft,
ships, walls and towers apart. That needs a temporary build with a clock around each turn and each step, which also
compares the unit before and after some of the turns. It was not run on this game. A short turn is worth writing where
one read decides it, nothing but the unit's own timers changes, no random number is drawn, and the kind takes at least
1% of the thread. Time it with release builds: one gain of 1.7% in a quick build was 0.9% there.
