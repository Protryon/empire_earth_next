# The last opponents on the shore

The [method review](CLASSIC_METHOD_REVIEW.md) asked why apparent
wins stay open. [3047 had nine warships](CLASSIC_GENERATIONS.md#what-kept-3047-alive).
In the [December release games](CLASSIC_RELEASE_2026_12_28.md#why-games-stayed-open),
48017 seat two actually went more than an hour with the opponent
out of buildings and eleven living Emissaries.

## How common is this?

For each clean game, take the final run of 30-second censuses
starting after minute three with no buildings or unfinished sites
on one side and at least one citizen, boat or military unit at the
first sample. Report time from that sample to the result. This
misses short gaps between censuses and understates the full delay.
Count the simulation's own winner only.

Of 159 games, 31 had such a finish across 17 maps. After merging
identical simulations on each map, 24 distinct games remained.
In 22 the subsequent recorded unit deaths on that side were all
warships. The other two had an Emissary or Priest. Eighteen took
at least a minute, eleven at least five minutes and five at least
ten. This describes **finished** games. The 48017 extension above
begins after the registered cutoff and falls outside these counts.

Inspect both delays over 30 minutes as separate development cases.
On 48008 a Barbarian killed the Emissary after 2,004 seconds.
On 48010 a submarine sank the Copper galley after 4,413 seconds.
Both delays run through the engine result, which falls slightly
after the final kill.

## Development on 48017

The restored game at 18,180,012 ms matched the original for 1,500
simulation checks through 19,440,012. The ship in the home guard
was a battleship. A frigate sailed past the shore. The enemy units
were visible on some passes and on different land from the army.
They can keep the player alive and the frigate can damage them.

* Sending the battleship to the water by the first remembered enemy
  left it offshore without a kill in the next 15 minutes.
* Ordering the nearby frigate to attack visible opponents killed ten.
  The last escaped while it pursued another target. Resuming patrol
  when idle let it find the last one and win in 215 seconds. This
  diagnosis picked the ship from the replay.
* The frigate was missing from Classic's scout list. Adding it back
  by hand on the checkpoint without changing the attack rule gave
  zero kills in 21 minutes. With a pilot for shooting from patrol,
  the restored scout finished in 157 seconds. Check the real scout
  assignment from the opening before accepting this result.

## Fresh check plan

Keep two questions separate. Can an upgraded explorer still be
accounted for after a long pause in recruitment? If yes, can an
armed sea scout resolve an exposed shore target once the last
opponent has no known buildings? The tests must prevent duplicate
assignments, commands to converted scouts, attacks into fog and
diversions during a home alarm. Neither change can authorize purchases.

Use the original Prehistoric start on 48017. Check the first changed
command against the complete baseline. Compare the scout list
correction alone with the correction plus local fire. Inspect the
actual kills and result by minute 324. A ship ordered from the
wrong role or a target unavailable under normal vision invalidates
the test.

For breakage outside the diagnosis, play both sides on the same
version against itself on the following starts. Compare the default
at `38f3effca9` to the frozen candidate. Use the same binary, normal
privileges, random civilizations, balanced personality and callback
meter as the [coverage check](CLASSIC_COVERAGE.md#reproduce). Repeat
each game with the meter and require the same ticks and commands
before quoting charged instructions.

| Seed | Map | Difficulty | Start | Resources | Minutes |
| --- | --- | --- | --- | --- | ---: |
| 48301 | Small Continental | Medium | Prehistoric | Low | 150 |
| 48302 | Small Continental | Medium | Prehistoric | High | 150 |
| 48303 | Small Small Islands | Hard | Bronze | High | 90 |
| 48304 | Medium Large Islands | Medium | Bronze | High | 90 |
| 48305 | Small Large Islands | Medium | Imperial | High | 75 |
| 48306 | Small Continental | Hard | Imperial | High | 75 |
| 48307 | Small Small Islands | Hard | World War II | Deathmatch | 45 |
| 48308 | Small Planets Earth | Hard | Space | Deathmatch | 30 |

Use two players throughout. Look for script or engine failures,
ten-minute gaps in orders or deposits in live towns and signs of
abandoned ships. When play differs, report the first order, losses,
activity and outcomes. Keep every start. The primary tactical
evidence is the original encounter and its follow-through. Treat these games as a
check for regressions. Win-rate claims would need a separate test.

### Candidate to check

Freeze `3a2ceb794b` for the fresh games. The additional 48008
diagnosis showed a land scout close enough to intercept a lone
Emissary. Include armed land scouts that can reach their target.
After a chase the scout checks its own starting point once. Keep
the home guard, purchasing rules and population counts fixed. The
previous release's [ship purchase fix](CLASSIC_COVERAGE.md#space-production-results)
is present on both sides of the comparison.

```bash
python3 -IB tools/classic_ai/coverage_check.py "$runs" "$runs/games" \
    --exe "$exe" --data "$data" --profile --seeds {48301..48308}
```
