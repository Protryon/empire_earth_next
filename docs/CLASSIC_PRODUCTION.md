# Classic production queues

## Two free Barracks, two orders, one busy building

In the AI rematch on the [third playtest map](CLASSIC_GAME_3.md),
the second player ordered a Spearman and a Maceman at 77:09.257.
Both Barracks were free. Classic paid 30 food and 30 iron for
each unit. It queued both at (51,30) while (69,35) stood idle.
The second soldier had to wait for the first.

[Classic's resource module](../data/ai/classic_lua/resource.lua)
keeps the first record it reads for each unit during an update.
After an accepted training order the building's queue changes
in the simulation. The Lua record still reports the old queue
length. A second request in the same update sorts the same
buildings in the same order, with the lower ID first in a tie.

The change in `e895f9c1fa` invalidates the producer's record after
training succeeds. Only a later read has to fetch it again. This
also covers the direct orders for a scouting dog, reinforcements
against siege and citizens for an island garrison. An unsuccessful
order leaves the building available. The existing priority,
affordability checks and round robin within a single batch remain
in place.

| Second player on map 1323416794 | Previous | Refresh |
| --- | --- | --- |
| Barracks for Spearman / Maceman | 33554451 / 33554451 | 33554451 / 33555325 |
| First changed simulation tick | — | 77:41.861 |
| First new Spearman seen | 77:42.089 | 77:42.089 |
| First new Maceman seen | 78:13.895 | 77:42.089 |
| Third new Maceman seen | 79:17.507 | 78:45.701 |
| Bronze reached | 81:06.833 | 81:06.833 |
| Farms / Granaries lost by 90:30 | 24 / 3 | 1 / 0 |
| Land workers lost / left | 48 / 147 | 53 / 155 |
| Army lost / left | 104 / 56 | 98 / 43 |
| Resources collected | 44,097 | 42,527 |

The [recruit probe](../tools/classic_ai/pilots/recovery/recruit.lua)
sampled both queues and units within six tiles on each production
update. The first Maceman appeared in those samples **31.806 seconds
earlier**. Times have the resolution of the 1.026-second samples.
Training the units at different places also changes where they
fight. The [whole game](classic_queue_high.csv) includes a loss
of 1,250 wood in collection, 75 more food and 23 fewer destroyed
buildings. These are results from one AI opponent on the High
map. The human playtest has different orders and no queue probe.

Both versions played from Prehistoric. Each matched its own
replay from 72:00 for 1,298 simulation ticks. The earlier game
with the [reserve trace](CLASSIC_RESERVES.md#reading-a-human-playtest)
matched the same 6,369 ticks as the uninstrumented control.
Adding the recruit probe preserved all replay ticks and all
16,456 and 13,986 existing non-profile events respectively.

## Counting the missed queues

Four [selected Copper positions](classic_barracks.csv) include
multiple orders for the same buildings in one update. Before
taking the first unit of each soldier request, the [probe](../tools/classic_ai/pilots/recovery/watchbarracks.patch)
read each producer directly and compared it to the snapshot used
for sorting. The [other version](../tools/classic_ai/pilots/recovery/freshbarracks.patch)
also refreshed trained buildings in `units.lua`. The observer
alone matched all 4,211 ticks in the original replays. With the
refresh the two changed replays were 478 and 494.

| Map and player | Requests checked | Stale lists | Too many idle | Checked after refresh | Stale after refresh |
| --- | ---: | ---: | ---: | ---: | ---: |
| 478 p1 | 9 | 2 | 2 | 9 | 0 |
| 480 p2 | 19 | 1 | 0 | 19 | 0 |
| 491 p1 | 9 | 3 | 2 | 9 | 0 |
| 494 p2 | 12 | 1 | 1 | 14 | 0 |
| Total | 49 | 7 | 5 | 51 | 0 |

These are [request counts](classic_barracks_orders.csv). Each
list can contain multiple producers and each request can buy
multiple units. On 491 there was only one Barracks to choose.
On 478 at 76:40.016 the AI could afford only the fallback of
one Spearman from a request for 44. Seven Samsons went to those
same five Barracks. Previously the first Samson waited behind
the Spearman. Now it starts at the next building. After the
next 14 Macemen, all 22 orders were accepted by both versions.

| Orders by building ID, smallest first | Previous | Refresh |
| --- | --- | --- |
| First eight | 3 / 2 / 1 / 1 / 1 | 2 / 2 / 2 / 1 / 1 |
| All 22 | 6 / 5 / 4 / 4 / 3 | 5 / 5 / 4 / 4 / 4 |

## Selected replays

The four-module update repeated the same four results tick for
tick. In [14 short replays](classic_queuefix.csv) it changed
five timelines. Nine still matched. The 14 controls covered
100,988 original ticks and 15,088 ticks after reload. The
replays include the four above and the High map. Map 478
contributes two different starting times. These positions
were chosen for pressure on production.

Each row subtracts the same player's control at the shared
cutoff. Positive losses mean more deaths or buildings destroyed.
Military exchange values enemy military losses less our military
losses at listed cost. Net advantage compares income after
worker, support and military losses between the two sides.

| Map, seat, start | Land lost | Boats lost | Army lost | Buildings lost | Gathered | Military exchange | Net advantage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 431 p2 88:00 | −4 | −5 | −2 | +6 | −769 | +130 | −87 |
| 478 p1 76:00 | +1 | 0 | +3 | −5 | +503 | −620 | −442 |
| 478 p1 98:00 | +15 | +3 | −28 | +3 | −968 | +2,260 | +15 |
| 494 p2 72:00 | +2 | −1 | +2 | −1 | +55 | −690 | −1,026 |
| High p2 72:00 | +5 | +1 | −6 | −23 | −1,570 | +900 | +666 |
| All 14 | +19 | −2 | −31 | −20 | −2,749 | +1,980 | −874 |

The updated seats ended with 15 more land workers and 37 fewer
army units. Food fell by 1,037, wood by 706, gold by 847 and
iron by 458. The later start on 478 accounted for 15 of the
19 additional worker losses. The difference on the High map
accounted for the entire reduction in building losses.

## Four fresh maps

The [pilot](classic_queue_pilot.csv) started from Prehistoric on
500–503 with Low resources, random civilizations, Medium difficulty
and the Small Continental map. Both sides ran Classic. Each map
had one control game and two games that changed a single seat,
up to 110 minutes. We checked 92,638 simulation ticks across
these 12 games. Compare only the tested seat against that same
seat in the control. The two comparisons on a map share a game.

Three pairs stayed identical. In four of the other five, the
[first different batch](classic_queue_pilot_orders.csv) ordered
the same classes and counts at the same time at different
buildings. On 503 p2 the first difference was a Javelin Thrower
order at 79:05.195, 26.676 seconds before the next one in the
control. The AI checks pending production again after the unit
manager finishes. This matters even with a single producer.

| Over eight seat comparisons | Previous | Refresh |
| --- | ---: | ---: |
| Wins / losses / time limits | 1 / 1 / 6 | 0 / 1 / 7 |
| Reached Bronze / Dark | 7 / 3 | 7 / 3 |
| Land workers lost / left | 390 / 1,437 | 390 / 1,438 |
| Boats lost | 31 | 30 |
| Army lost / left | 900 / 357 | 886 / 367 |
| Buildings lost | 224 | 249 |
| Food collected | 213,009 | 213,871 |
| All resources | 549,146 | 542,567 |
| Enemy resources | 549,146 | 566,083 |
| Military exchange | 0 | +4,815 |
| Net advantage | 0 | −27,076 |

On **502 p2** the first different order was a Maceman purchased
alongside a Samson at 56:05.796. The purchase at the other
Barracks preceded the first changed checksum by 142.273 seconds.
The control won at 108:32.081. At the shared 108:30.029 sample
the opposing player had one land worker and no army against
170 land workers and 24 army units in the trial. Each still
had seven boats. This one pair accounts for 23,965 of the net
decline. On **503 p2** wood collection fell by 6,412. At 110
minutes there were 61 citizens on build or repair goals for a
town with two unfinished buildings. The control had zero builders.

[Recreate the probes and replays](CLASSIC_SUPPLY_TESTS.md#checking-producer-queues)
or [run fresh games](CLASSIC_SUPPLY_TESTS.md#starting-the-queue-tests-from-prehistoric).
