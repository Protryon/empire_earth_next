# Keeping a Space Age turn within the instruction limit

On 60007 P1 at 225:48.788 the Classic step exceeded its allowance
of two million instructions. This happened in all three games of
the tower attack comparison, including the original mirror. The
player resumed issuing commands 5.130 seconds later and won the
mirror. Exclude all three results from the strategy test. Keep
the map for a separate rerun with the correction in both seats.

## What happened

The last pre-failure sample had 197 buildings, 180 citizens including
nine boats, and 92 military units. When the farms automated, the food
crew dropped from 64 to nine and the idle count climbed from 35 to 91.
The last stack frame was inside the farm census. Two costs coincided.

* Every ten seconds Classic checks whether a stationary worker needs
  help to leave a town blocked by trees, mines or other buildings.
  The old test looked up buildings for each distinct idle tile and,
  where a town was near, queried the map separately for each of four
  resource kinds. On the failing turn worker assignment used
  1,421,615 instructions. By the end of the economic pass the meter
  read 1,548,950.
* The building planner counted the whole player by class, then asked
  the engine to scan the whole player again for each building type.
  After the first count the meter already read 1,987,300.

## Changes

`3244a717c5` reuses the existing census and counts unfinished plots of
the active farm class separately. The census alone gave this player
enough room to finish the game at 250:10.781. The first 15,864
checksums and the first 20,184 commands and 904 samples agreed with
the original through the failing turn.

`5828e0a04d` bounds the rescue search. Only a completed own Town
Center or Capitol can form the town edge of the pocket. The search
can visit a tile three steps away and inspect its neighbor, so a
worker more than four tiles beyond the footprint cannot need this
rescue. Share those bounds for one step. Within them, read all
resources in the same radius once and keep only trees, iron, gold and
stone. The rescue still checks dry land, access to the tree or mine,
existing jobs, mine capacity and rally safety.

## Matched replay

Use the same [paid PGO runner](CLASSIC_RELEASE_CLAIMS.md) and the
`d590fc1589` mirror on the original High start. Compare simulation
checksums, both players' accepted and rejected commands, including their
resource balances, and both players' population samples. Ignore the extra
print statements. The counter reports the cumulative charge at each
marker, including instrumentation. It measures the Lua budget, not
elapsed time.

| Policy | Checks through trigger | End of economic pass | End of purchasing | Result |
| --- | ---: | ---: | ---: | --- |
| Trace original | 15,864 | 1,548,950 | exceeded limit | interrupted |
| Census only | 15,864 | | | completed game |
| Exit search enabled at the failed turn | 15,864 | 914,280 | 1,484,215 | completed turn |
| Exit search from start | 15,804 | 912,540 | 1,491,840 | completed turn |
| Both changes from start | 15,804 | | | completed game |
| Additional shared area cache | 15,804 | 855,630 | 1,433,440 | completed turn |

The first differing record when the narrower search runs throughout is
at 224:57.488, 51.300 seconds before the failure. An earlier command
changes the ensuing fight. Measure the saving with the search first
enabled at the failure itself. It saved 634,670 instructions through
the economic pass and left about 26% of the allowance at the end of
purchasing. The full corrected mirror finished at 252:39.551. P1 won.
The optional larger area cache required filtering each site back to
the original radius for a further 58,400 instructions on a different
state from the failure. Leave it out.

The [blocked hire tests](../../tools/classic_ai/cutter_exit_tests.lua)
cover the edge of the search, a Capitol, a mixed resource site, and
workers well away from a town. Also run the
[home](../../tools/classic_ai/home_tests.lua) and
[robotic farm](../../tools/classic_ai/robotic_farm_tests.lua) checks.
See [replay comparisons](results/classic_pace_budget_replays.csv)
and [instruction readings](results/classic_pace_budget_profile.csv).
