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

## Second eight and combined results

The same [two tables](results/classic_pace_guard_pilots.csv) now cover
54501–54516. The second eight used the same opening builds, opponent,
seat rule and cutoff as the first eight. They all improved metal, army
size and deposits less stock. The military exchange rose on seven. The
new policy won on 54515 and 54516 where the original games stayed open.
Both won 54512. In total, the earlier policy won one, lost one and left
14 open. The new policy won three with 13 open. The high fraction of
unfinished games limits conclusions about winning.

| Change | Second eight mean / median | Combined mean / median | Higher / level / lower across 16 |
| --- | ---: | ---: | ---: |
| Gold + iron | +3,076 / +2,189 | +2,929 / +1,998.5 | 14 / 1 / 1 |
| Workers | +23 / +21.5 | +22.25 / +17 | 11 / 0 / 5 |
| Army | +33.6 / +32 | +14.25 / +19 | 13 / 0 / 3 |
| Citizen combat deaths | −28.9 / −4 | −16.1 / −1.5 | 7 / 0 / 9 |
| Military exchange | +3,018 / +3,397.5 | +1,368 / +1,965 | 11 / 0 / 5 |
| Deposits less stock | +11,433 / +11,048 | +9,764 / +6,488.5 | 14 / 0 / 2 |

Between minutes 40 and 80, metal crews grew in 14 seats. The [53 accepted
placements](results/classic_pace_guard_sites.csv) include 16 towers with
recorded hits. Across all 16 pairs, 304 metal miners died in combat before
the change and 194 after. The largest remaining increases were at stone
(32 to 62) and wood (130 to 142). Builder losses went from 17 to 24.
Follow these jobs when testing earlier construction and extra stone crews.

### Matching the location of an order

In a separate comparison of early sites against worked sites on 54504,
seat 2 used builder 33554495 at 1,212,573 ms for foundation 33554534 in
both runs. The two coordinates were (41,43) and (45,48). The first
different simulation sample followed at 1,212,858 ms. The command line
alone omitted the site. [Release scoring](../../tools/classic_ai/release_panel.py)
now includes coordinates when the two accepted commands have matching
foundation receipts on that step. A missing note or a different worker
count in a note cannot by itself establish a different order. Earlier
simulation samples and the opponent's orders still have to agree.

## Twenty-four new maps

**Keep the placement rule.** It put towers over real jobs. Troop
strength by head count, military exchange and citizen survival at home
generally improved. Counting all deliveries at the paired endpoint,
the large metal gain in development did not repeat.

Start from Prehistoric with the same PGO runner, Classic settings
and civilizations on each map. Play one reference mirror and change
one seat at a time. The 48 changed seats finished 20–19 with nine
still open at 300 minutes. At minute 150 it was 10–6 with 32 open.
The two changed seats split wins and losses on 16 maps. On four,
one won while the other reached the limit. Two maps ended with
both games still open, one had a loss and an open game and one
had two losses. Keep
the unplayed time out of economic comparisons by sampling through
the earlier finish on each pair. Combine the two seat differences
per map before taking the mean and median.

| Change | Mean | Median | Maps higher / lower |
| --- | ---: | ---: | ---: |
| Gold and iron | −400 | +1,238 | 14 / 10 |
| Iron alone | +187 | +803 | 15 / 9 |
| Deliveries excluding wood | −596 | +1,934 | 14 / 10 |
| Wood in store | +104 | −928 | 9 / 15 |
| Deliveries less all stock | +1,130 | +2,406 | 15 / 9 |
| Workers | +3.54 | +9.5 | 13 / 11 |
| Soldiers | +8.23 | +10.25 | 16 / 8 |
| Citizen combat deaths | +3.29 | −24 | 11 / 13 |
| Military exchange | +733 | +921 | 14 / 10 |
| Exchange adjusted for production | +573 | +1,682 | 13 / 11 |

The six weakest maps on metal averaged 10,070 less per seat.
Omitting the weakest map gives a mean of +525. Omitting the best
gives −911. Use the [full distribution](results/classic_pace_guard_summary.csv)
when comparing this result with the development set. The intervals
for military exchange and metal both span zero.

### What the towers covered

* There were 863 guard starts against 844 in the reference. The new
  rule logged [188 accepted outpost sites](results/classic_pace_guard_posts.csv).
  All 178 with ten minutes of follow-up had a worker assigned or sent
  to the deposit. Of 149 with a crew observation at ten to eleven
  minutes, 139 still had a worker there and 114 had at least six.
* At least 63 of those tower IDs fired and hit, with 1,217 hits in
  total. The earlier policy did not identify outposts this way.
  This counts direct evidence of use and cannot measure deterrence.
* Through the shared endpoints, deaths at 16 tiles or less fell
  from 2,732 to 2,484. Beyond 25 tiles they rose from 2,047 to 2,369.
  Deaths of metal miners fell from 1,335 to 1,300, builders from
  248 to 204 and farmers from 1,159 to 1,046. Woodcutters rose from
  2,416 to 2,789, enough to account for more than the net increase
  of 158. This does not establish that attackers switched jobs.
  Test refusing another trip to a stand occupied by troops when
  the town has ample wood.

[Games](results/classic_pace_guard_games.csv) ·
[Outcomes at three deadlines](results/classic_pace_guard_outcomes.csv) ·
[Paired seats](results/classic_pace_guard_effects.csv) ·
[Crew reports and casualties by job](results/classic_pace_guard_crews.csv)

On 55109 seat 2 the trace gave the same builder, class and building
ID on the first different placement. A repeat with coordinate logging
matched the mirror for 1,901 checks and 408 commands, through 1,620,651 ms.
The tower at 1,488,986 ms went to (88,69) in the mirror and (88,70)
in the trial. Only the verified coordinate receipts were added to the
temporary scoring input. The recordings and checks for earlier differences
were unchanged.

See [earlier claims and quarry guards](CLASSIC_QUARRY_GUARDS.md)
for the tests of extra coverage and stone supply.
