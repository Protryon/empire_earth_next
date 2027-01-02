# A known tower on the route to work

On 62304, seat 1 recorded a tower at (65,71) at 12,186,887 ms.
The warning expired two minutes later. Just 441 ms after expiry
Classic sent six workers to tree 341. The tower killed all six
within 56 seconds.

## Use the player's map

With `b03feacfb4` and `3934edbbed`, check for the tower when the
existing warning has ten seconds left. A visible empty tile clears
it. A visible upgrade updates the tower identity and range. Under
fog, only a remembered armed guard tower on the same tile can renew
the warning. Recheck its owner against current alliances. A nearby
tower or fortress cannot stand in for it. Recheck a renewed warning
every ten seconds. The separate timeout for a specific mine stays
in place. The test uses the player's observations and leaves the
orders of workers outside the danger area alone.

On 62304 the original warning stayed on the map. Five of those
six workers received gold orders immediately and the sixth followed
20.5 seconds later. Four lived through the first minute. None made
a delivery in ten minutes. Four eventually died to warships.
Through the earlier end of the pair, that tower problem largely
disappeared. Across the whole seat, towers killed 62 woodcutters
in the original and zero with the change. The player still lost
231 workers and metal deliveries fell from 5,256 to 2,517.

[Warnings and orders](results/classic_pace_known_tower_orders.csv) ·
[The six workers](results/classic_pace_known_tower_six.csv)

## Sixteen exposed positions

Replay from Prehistoric with one policy changed, on the paid PGO
engine. Select the two losses in the Granary study, then fourteen
more seats with tower kills of woodcutters in six other studies.
The [manifest](results/classic_pace_known_tower_memory_test.csv)
gives each reference, seat, cutoff, pilot commit and matching prefix.
In the Bronze tools study use the original mirror seat.
These replays measure a known hazard. They cannot establish a win rate.

Checking visible tiles alone in `23b8a74c60` left the first two
replays [unchanged](results/classic_pace_known_tower_visible.csv).
In all sixteen, letting a remembered tower renew the warning
changed play. A final check using `9de2e3cdaf` with the diplomacy
test matched the first two pilots in both versions over 32,685
state checks and 59,131 command and sample records per version.
[Replay checks](results/classic_pace_known_tower_confirmation.csv) ·
[Renewals](results/classic_pace_known_tower_towers.csv)

Measure from the first different command or sample and stop at
the earlier end. Follow the same worker identities whose orders
differed on that step. Count enemy kills on the map. A worker
leaving the map to enter a building is recorded separately.

| First ten minutes | Previous | Remember tower |
| --- | ---: | ---: |
| Woodcutters killed by towers | 44 | 2 |
| Woodcutters killed by any enemy | 102 | 35 |
| All workers killed by towers | 76 | 32 |
| Workers killed by any enemy | 326 | 295 |
| Lost among the 60 workers with changed orders | 28 | 16 |
| Those 60 making a delivery | 17 | 30 |
| Resources they delivered | 910 | 1,400 |
| Stop orders for them | 60 | 139 |
| Whole seat wood deliveries | 41,571 | 40,171 |
| Gold and iron | 48,968 | 47,894 |
| Food | 76,705 | 72,232 |

Tower kills of woodcutters fell in seven cases, tied in nine and
rose in none. Worker losses fell in twelve, tied in two and rose
in two. On 61924 they rose by 55. Marines killed 86 workers
instead of 25. The one worker whose first command changed survived
the ten minutes in both versions. The
[raid deaths](results/classic_pace_known_tower_raids.csv) show why
the immediate order and subsequent defense need separate checks.

In the fifteen pairs with twenty full minutes, wood rose from
74,079 to 78,636, metal from 95,875 to 96,997 and food fell from
147,205 to 142,467. Revisit the increase in stop orders and the
quality of the next job. Keep the tower check as the default.

[Worker identities](results/classic_pace_known_tower_memory_first.csv) ·
[Losses and deliveries](results/classic_pace_known_tower_memory_workers.csv) ·
[Armies and economies](results/classic_pace_known_tower_memory_games.csv) ·
[Totals, mean, median and signs](results/classic_pace_known_tower_summary.csv)

## Blocking a grove

A separate experiment remembers the origin of a woodcutting job
when the worker strays into tower range and gets called back. It
also blocks trees within eight tiles of that origin. It changed
seven of 22 selected positions. In the six with ten full minutes
the first workers delivered 890 instead of 975 resources and
tower deaths among all workers rose from 10 to 14. By twenty
minutes tower deaths had fallen from 36 to 24 but overall deaths
rose from 240 to 321. Leave this broader rule off. The samples
overlap and the two rules were tested independently.

[Trials](results/classic_pace_known_tower_grove_test.csv) ·
[Workers](results/classic_pace_known_tower_grove_first.csv) ·
[Losses](results/classic_pace_known_tower_grove_workers.csv) ·
[Economies](results/classic_pace_known_tower_grove_games.csv)

## Fresh comparison

Freeze `3934edbbed` against `e7075ab72b` on 62801–62824. Use
[paid Classic on PGO](CLASSIC_RELEASE_COLUMNS.md), random civilizations,
Low, Low, High, High in order. Play the reference in both seats
then change one seat at a time. Start in Prehistoric and run to
defeat or minute 300. Count unchanged games and report interruptions.
Keep open games separate. Compare both seats at matched samples and
average their changes per map. Report mean, median and signs.

Track renewals, orders on the first changed step and the workers'
next deliveries, stops and deaths at two, ten and twenty minutes.
Count tower kills by job alongside all worker losses, food, metal,
wood, production after stores, military exchange and exchange
adjusted for production after stores. Report the largest reversals
separately. In replay tables 300 marks the common end.

[Results on 24 fresh maps](CLASSIC_THREE_RECHECKS.md#known-towers)
