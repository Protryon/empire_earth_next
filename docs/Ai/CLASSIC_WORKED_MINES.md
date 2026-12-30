# Guard a working metal outpost

**Default from `1f3e78d6bf`.** A paid tower can secure both the miners and
the nearby drop site. In [game seven](CLASSIC_GAME_7.md) Yellow held two
forward deposits long enough to pay for storage but lost the ground to Blue.
Which deposits a player holds can change the income available for the next age,
the army and the defenses for further expansion.

## Decision

In a Standard Prehistoric land opening with job-based hiring, keep the first
tower for the usual defense plan. From Stone, reconsider an unplaced guard
tower when [purchasing](../../data/ai/classic_lua/purchasing.lua) can actually
build it. Keep explicit coordinates. [Placement](../../data/ai/classic_lua/build.lua)
looks for a stocked gold or iron site with workers, a nearby drop, at least
ten tiles from town, outside the reach of existing towers. The drop can be
under construction. A worked site qualifies beyond the starting claim radius.

Prefer the mine nearest a known enemy town. Before contact, prefer one far
from home. Check up to three candidates, each with eight possible positions
facing the approach. Require room, reachability and a clear site. Retain
the regular builder and dispatch checks. If none fits, return to the
requested crew, gate or routine placement. The [dispatch tests](../../tools/classic_ai/field_tower_tests.lua)
include the first tower, explicit coordinates, a range upgrade, unworked
sites and contested ground.

This changes the location of ordinary orders. It cannot guarantee a tower
before miners arrive. No change to prices, range upgrades, worker assignments
or the number of tower requests. Early claims, extra stone crews, second towers
and military reinforcement are separate tests.

## First eight comparisons

[Pilot seats](results/classic_pace_guard_pilots.csv) ·
[Accepted outpost foundations](results/classic_pace_guard_sites.csv)

Use maps 54501–54508 from the state-based opening pilots. Change seat 1 on
odd seeds, seat 2 on even seeds, against fixed Classic `9bd3b9ebf7`.
Apply the placement change to `8597944240` for this comparison. The shipped
version also has the subsequent Fortress fixes. Measure both games through
minute 120 or the earlier finish. These development games inform strategy.
They cannot establish a win rate. One earlier loss stayed open, the other
seven pairs stayed open both ways.

| Change in the tested seat | Mean | Median | Higher / level / lower |
| --- | ---: | ---: | ---: |
| Gold + iron deposited | +2,782.6 | +1,726 | 6 / 1 / 1 |
| Food deposited | +7,214.1 | +6,378.5 | 8 / 0 / 0 |
| Workers | +21.5 | 0 | 4 / 0 / 4 |
| Army | −5.1 | +6 | 5 / 0 / 3 |
| Citizen deaths in combat | −3.25 | +5 | 6 / 0 / 2 |
| Enemy military losses less our losses, at cost | −281.25 | −130 | 4 / 0 / 4 |
| Deposits less stock on hand | +8,096 | +2,245 | 6 / 0 / 2 |

The 54501 collapse accounts for 14,155 of 22,261 additional metal and
116 fewer citizen deaths. Across the other seven, metal still rose by
8,106 but combat deaths rose by 90. Keep this case in the averages.
Inspect vulnerable wood and stone crews alongside the new placements.

* Miners on gold or iron lost to combat fell from 104 to 64. Woodcutters
  rose from 67 to 95 and stone miners from 16 to 29. Deaths among builders
  rose from seven to ten. Classification uses the last logged job. A
  worker may be in transit. Location and movement columns overlap job counts.
* Across minutes 40–80, seven of eight seats had more metal gatherers,
  up 3.12 on average and 1.24 at the median. The mean tower count over
  the shared horizon fell by 0.14. The tests do not isolate the cause
  of each later raid or loss.
* 25 of 119 guard starts selected a mine via this rule. Six foundation
  IDs later registered a hit, 65 hits in total. A tower can cover a
  quiet approach or change ID on an upgrade. Missing hits are inconclusive.

`orders` counts all logged guard starts. `placed` counts those with the new
`tower.outpost` receipt. The earlier policy has no such receipt. `assigned`
is read after assigning the builder. `due10` counts starts with another
ten minutes to observe. `used10` requires an assigned worker at the start
or a successful gather order in that window. `crew10` samples the first
available site report ten to eleven minutes later. Empty fields indicate
no observation. `miners40/80/120` average the assigned crews in successive
40-minute windows and suffix 0 covers the shared horizon. Time fields
are in game milliseconds.

## Follow-up decided before confirmation

Report 54509–54516 separately. Keep the default through adverse outliers
while checking for regression patterns. On fresh seeds 55101–55124 compare
this release against `3152361d63`, both seats and a reference mirror, through
300 minutes. Use the paired map as the unit of comparison. Retain caps and
collapsed towns. Check the military exchange and its income-adjusted version,
metal, unspent stocks, per-job casualties and how often the next raid hits
a different part of the workforce. This is a verification of the change in
play, with no winner selected from multiple variants on these seeds.
