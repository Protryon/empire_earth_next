# Classic production queues

## Two free Barracks, two orders, one busy building

In the AI rematch on the [third playtest map](CLASSIC_GAME_3.md),
the second player ordered a Spearman and a Maceman at 77:09.257.
Both Barracks were free. Classic paid 30 food and 30 iron for
each unit. It queued both at (51,30) while (69,35) stood idle.
The second soldier had to wait for the first.

[Classic's resource module](../../data/ai/classic_lua/resource.lua)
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
| Gross resource credits | 44,097 | 42,527 |
| Worker deliveries | 42,413 | 40,973 |

The [recruit probe](../../tools/classic_ai/pilots/recovery/recruit.lua)
sampled both queues and units within six tiles on each production
update. The first Maceman appeared in those samples **31.806 seconds
earlier**. Times have the resolution of the 1.026-second samples.
Training the units at different places also changes where they
fight. The [whole game](results/classic_queue_high.csv) includes a loss
of 1,140 wood in deliveries, 55 more food and 23 fewer destroyed
buildings. These are results from one AI opponent on the High
map. The human playtest has different orders and no queue probe.

Both versions played from Prehistoric. Each matched its own
replay from 72:00 for 1,298 simulation ticks. The earlier game
with the [reserve trace](CLASSIC_RESERVES.md#reading-a-human-playtest)
matched the same 6,369 ticks as the uninstrumented control.
Adding the recruit probe preserved all replay ticks and all
16,456 and 13,986 existing non-profile events respectively.

## Counting the missed queues

Four [selected Copper positions](results/classic_barracks.csv) include
multiple orders for the same buildings in one update. Before
taking the first unit of each soldier request, the [probe](../../tools/classic_ai/pilots/recovery/watchbarracks.patch)
read each producer directly and compared it to the snapshot used
for sorting. The [other version](../../tools/classic_ai/pilots/recovery/freshbarracks.patch)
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

These are [request counts](results/classic_barracks_orders.csv). Each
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
tick. In [14 short replays](results/classic_queuefix.csv) it changed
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

| Map, seat, start | Land lost | Boats lost | Army lost | Buildings lost | Gross credits | Military exchange | Net advantage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 431 p2 88:00 | −4 | −5 | −2 | +6 | −769 | +130 | −87 |
| 478 p1 76:00 | +1 | 0 | +3 | −5 | +503 | −620 | −442 |
| 478 p1 98:00 | +15 | +3 | −28 | +3 | −968 | +2,260 | +15 |
| 494 p2 72:00 | +2 | −1 | +2 | −1 | +55 | −690 | −1,026 |
| High p2 72:00 | +5 | +1 | −6 | −23 | −1,570 | +900 | +666 |
| All 14 | +19 | −2 | −31 | −20 | −2,749 | +1,980 | −874 |

The updated seats ended with 15 more land workers and 37 fewer
army units. [Worker deliveries](#refunds-and-worker-output) fell by
2,660. This includes 1,037 less food, 663 less wood, 820 less gold
and 470 less iron. The later start on 478 accounted for 15 of the
19 additional worker losses. The difference on the High map
accounted for the entire reduction in building losses.

## Four fresh maps

The [pilot](results/classic_queue_pilot.csv) started from Prehistoric on
500–503 with Low resources, random civilizations, Medium difficulty
and the Small Continental map. Both sides ran Classic. Each map
had one control game and two games that changed a single seat,
up to 110 minutes. We checked 92,638 simulation ticks across
these 12 games. Compare only the tested seat against that same
seat in the control. The two comparisons on a map share a game.

Three pairs stayed identical. In four of the other five, the
[first different batch](results/classic_queue_pilot_orders.csv) ordered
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
| Gross credits | 549,146 | 542,567 |
| Food delivered | 211,404 | 212,332 |
| All deliveries | 542,381 | 535,428 |
| Enemy deliveries | 542,381 | 558,845 |
| Military exchange | 0 | +4,815 |
| Net advantage | 0 | −27,076 |
| Net advantage from deliveries | 0 | −26,977 |

On **502 p2** the first different order was a Maceman purchased
alongside a Samson at 56:05.796. The purchase at the other
Barracks preceded the first changed checksum by 142.273 seconds.
The control won at 108:32.081. At the shared 108:30.029 sample
the opposing player had one land worker and no army against
170 land workers and 24 army units in the trial. Each still
had seven boats. This one pair accounts for 23,965 of the net
decline. On **503 p2** wood deliveries fell by 6,533. At 110
minutes there were 61 citizens on build or repair goals for a
town with two unfinished buildings. The control had zero builders.
One [blocked settlement](CLASSIC_BLOCKED_STORAGE.md) accounted
for all 61 at the 109-minute inspection.

### Was the lost win on 502 a timeout?

Yes. At 150 minutes seat one had three land workers, seven boats
and no army. Seat two had 229 land workers, 14 boats and 111
military units. Seat two won at **167:07.841**, 58:35.760 later
than in the control. The pilot table keeps the original time
limit. Both [longer runs](CLASSIC_SUPPLY_TESTS.md#following-the-late-win-on-502)
reproduced every earlier tick and non-profile game and AI event.
The first extension matched 7,737 ticks and 42,661 events.
The second matched 10,544 ticks and 65,772 events.

[Recreate the probes and replays](CLASSIC_SUPPLY_TESTS.md#checking-producer-queues)
or [run fresh games](CLASSIC_SUPPLY_TESTS.md#starting-the-queue-tests-from-prehistoric).

## Refunds and worker output

On 505 p2 both versions ordered a citizen at 79:57.521. The
refreshed AI saw the pending order, canceled it to put research
first, then reissued it. Both versions ended that update with
ten food. The game reported 70 food income in the next sample
for the refreshed AI and 20 for the original. **The difference
was a 50-food refund.** The two logs have identical worker
deposits and the same simulation checksums. The training
receipts distinguish them.

[The game counter](../../crates/ee_sim/src/world/game_log.rs)
records every positive addition to stock. A canceled order can
increase `got` even when there is no extra output. The difference
between total credits and deposits can include other sources.
Keep the older `gathered` column to compare against earlier
reports. Use [the delivery columns](CLASSIC_LOCAL_DUEL.md#measuring-resource-production)
to measure actual production, with fishing and storage bonuses.
Keep the army, worker and building counts alongside both balances.

| Test | Change in total credits | Change in deposits | Other credits | Net advantage from deliveries |
| --- | ---: | ---: | ---: | ---: |
| High rematch, whole game | −1,570 | −1,440 | −130 | +796 |
| Selected saves, including High | −2,749 | −2,660 | −89 | −870 |
| Four Low pilot maps | −6,579 | −6,953 | +374 | −26,977 |

Rows can overlap. The change in other credits only compares
the tested seat. The last column adjusts both the tested seat
and its opponent.

## Sixteen new maps

Keep the queue refresh. It corrects a reproducible idle-building
error. The larger test supports using it, with a small loss of
worker output and mixed results on age progression. It does not
establish a general win-rate increase.

The [full comparison](results/classic_queue_final.csv) uses 504–519 with
the same rules as the pilot and a 150-minute limit. Start each
game from Prehistoric. Each map supplies one unmodified game
and two games changing only one seat at a time. All 48 runs
passed checks for the actual AI modules, match settings, outcome
and coverage through the last tick, **461,911 ticks** in total.
Scores use the last shared sample for each pair. Age timestamps
and results use each full game. The paired seats share controls.

The [training receipts](results/classic_queue_final_orders.csv) show 16
first differences in the selected producer and ten in the orders
themselves. The latter include the refunded citizen on 505.
Six pairs kept every training batch. Seven pairs matched every
simulation tick. In all 25 changed games the first different
order came before or at the first different tick.

| Across 32 seat comparisons | Previous | Refresh |
| --- | ---: | ---: |
| Wins / losses / time limits | 5 / 5 / 22 | 6 / 5 / 21 |
| Reached Copper / Bronze / Dark / Middle | 28 / 25 / 19 / 16 | 27 / 24 / 19 / 14 |
| Land workers lost / left | 3,863 / 5,199 | 3,557 / 4,906 |
| Killed by the opponent on land, excluding off-map removals | 3,287 | 2,960 |
| Of those, within 12 tiles of town | 1,713 | 1,421 |
| Boats lost | 383 | 311 |
| All gatherers at cutoff | 4,874 | 4,838 |
| Army lost / left | 4,810 / 1,590 | 4,745 / 1,567 |
| Buildings lost | 1,370 | 1,409 |
| Raids sent | 299 | 312 |
| Food delivered | 1,215,822 | 1,208,207 |
| All deliveries | 3,106,210 | 3,098,221 |
| Enemy deliveries | 3,106,210 | 3,091,932 |
| Military exchange | 0 | −5,635 |
| Net advantage from deliveries | 0 | +38,004 |

The [land army check](results/classic_queue_land.csv) uses the last
paired army view within a minute of the cutoff. Armed land
units rose from 1,386 to 1,400. Their combined strength rose
from 10,595,550 to 11,993,037. Count the loss of land workers
alongside that improvement. Fewer deaths can also mean fewer
workers trained. Production fell 0.26% overall. The relative
balance after deliveries and losses improved on nine of the
16 maps when summing both seats.

On 24 pairs that reached Bronze both ways, five got there
earlier, five later and 14 at the same time. The median shift
was zero. Three examples explain much of the variation.

- **507 p2** stayed in Stone, lost all its land workers and
  delivered 84,896 fewer resources. The control reached Dark
  with 237 land workers left. This accounts for the missing
  Copper and Bronze advances.
- **511 p2** reached Dark, lost 190 fewer land workers to the
  opponent and delivered 48,801 more resources. Its opponent
  delivered 13,516 fewer.
- **512 p2** turned a time limit into a win at 128:02.576 and
  delivered 29,164 more resources. The control reached Middle
  at 147:09.416, after the trial had already won. The other
  lost Middle advance was on 517 p1, with two time limits.

On both 507 and 512 the first change was skipping one more
Stone fishing boat. The AI had just filled the queue. A single
purchase can lead to either outcome. Keep looking for decisions
that can be verified inside the match.

[Reproduce the validation](CLASSIC_SUPPLY_TESTS.md#validating-the-queue-and-drop-site-changes).
