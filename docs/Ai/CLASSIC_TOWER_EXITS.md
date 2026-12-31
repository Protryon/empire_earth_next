# Leave a way out for mine-tower builders

Classic now prefers a tower site that leaves an exit from a small
pocket on the shore. It still faces the threat, keeps its spacing
and reserves room for the settlement. Only an outpost or a new mine
claim tries the next legal site in the same ring. If every site
has the problem, keep the original defense.

The check in [build.lua](../../data/ai/classic_lua/build.lua)
starts at the edges of the proposed footprint. Look for a small
enclosed area on one side and open land on another. The existing
search stops after twelve squares or at unexplored terrain. For
mine towers count the nearby known building footprints as occupied.
A small island alone is insufficient evidence of a blocked route.
This is a local check, with no claim of finding a complete path.

## Two trapped crews

Replay the [paid mine trials](CLASSIC_MINE_CREWS.md) from Prehistoric
with both optional permissions off. Keep the other seat on
`0a7198ab75` and compare with the same promotion and replacement
rules in `06be6ebc17`. Compare both players' commands, samples and
outpost locations up to the change. A build command can carry exactly
the same class, foundation and builder IDs even when the location changes.

| Seed and seat | Time of order | Site before → after | Tower ready sooner | Garrison orders to original builder | Resources delivered by original builder after the order |
| --- | ---: | --- | ---: | ---: | ---: |
| 59207 P2 | 46:02.090 | (94,64) → (91,62) | 9.2 s | 616 → 0 | 0 → 930 |
| 59212 P1, change at construction only | 76:17.444 | (92,57) → (95,51) | 6.2 s | 137 → 0 | 0 → 445 |

On 59207, the same citizen built both towers. The old location
left it at (94,65) between water, a tree and the new tower. Issuing
149 orders to cut the tree failed to recover a single delivery.
Moving the tower let the builder complete 62 trips. The old tower
recorded five hits and the replacement three, including upgrades.

On 59212, checking terrain alone from the moment of construction
repeated the original game. The settlement at (93,53) blocked part
of the apparent exit. Including its footprint exposed a four-square
pocket. Both orders protected mine 103, but the new site drew a
different builder. The original citizen had already delivered 315
and went on to deliver 445 more. The substitute delivered 197 after
the order, down from 375. Together they delivered **267 more**.
The new tower recorded three hits, the original none.

This replay changed the rule starting at the second incident so the
two workers and the mine were still comparable. The shipping rule
has no clock or map condition. The two replays showed fewer troops at
the last common sample before the cap or the earlier finish, 64 → 44 and 164 → 86 respectively. The direct
gain here is getting a worker out while protecting the same mine.

## With the rule active from the opening

Compare `66ca904e2a` with `06be6ebc17`. This applies the same build
change as `7b08625c12` to the paid mine trial, including the occupied
squares from the start. Neither the trial purchases nor the permission
settings change in the release.

On 59207 the first change was still the placement at 46:02.090.
Ignoring the coordinates, the first changed command appeared 11.2 seconds later.
On 59212 the runs diverged at 25:09.973. Two foundations at (67,86)
had already failed. When claiming mine 101, Classic recognized a
single enclosed square and used (65,83). The tower was ready at
27:11.628 instead of 33:51.630. The citizen who later got stuck in
the control went inside a building at 29:12.715. The builder of the
new tower at (89,53) delivered 390 resources after that order by
minute 126. Classic won both runs of 59212, taking about 8½ minutes
longer in the trial.

On 59210 the old site enclosed eight squares. The worker returned
to work with either placement, delivering 375 versus 379 after
construction. The new tower dealt 300 damage versus zero. On 59205
there was no detected change.

At the last shared sample of each full run, three had fewer troops
and one tied. Citizen combat deaths rose by 20 across the four,
24 of the increase on 59210. Treat those longer outcomes as a risk to monitor.
The choice to keep the change rests on preventing the reproduced
traps while still defending the mine. A further test on 24 fresh
maps uses the ordinary lobby permissions.

| Seat | Deposits | Resources used | Military | Citizens killed | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: |
| 59205 P1 | 115,483 → 115,483 | 95,364 → 95,364 | 145 → 145 | 1 → 1 | +10,070 → +10,070 |
| 59207 P2 | 90,097 → 113,653 | 63,206 → 74,179 | 65 → 44 | 12 → 13 | +2,165 → −4,625 |
| 59210 P2 | 89,451 → 89,988 | 77,608 → 69,856 | 68 → 38 | 61 → 85 | −6,875 → −1,140 |
| 59212 P1 | 113,946 → 108,431 | 97,562 → 86,199 | 164 → 112 | 21 → 16 | +7,360 → −120 |

The table includes a 135:00 sample on 59207 just after the worker
ledger stops. At 134:30 the original army had one fewer unit.
Military exchange is enemy losses less own losses at listed costs.
Resources used are cumulative deposits less current reserves.

[Worker and tower records](results/classic_pace_tower_exits_jobs.csv) ·
[Selected starts](results/classic_pace_tower_exits_starts.csv)

The worker records include all credited deliveries through the
earlier end or 135 minutes, whichever came first. The last common
economic sample can be up to 30 seconds earlier. Tower totals follow
the original foundation through upgrades. They repeat for each
worker on a site. `matching` counts both sides' commands, samples
and outpost records up to the first difference. `after` counts the
worker's income after that mine order. An off-map entry counts as
`entered`, separate from combat losses. Blank change times mean
no difference in the compared records.

## Checking the other builders

Trace all 5,652 build orders in the 48 trial seats of the
[blocked hires comparison](CLASSIC_BLOCKED_HIRES.md). Of 5,313 with
another ten minutes of play, nine met the following screen.
At least twenty subsequent assignments to gather, build, repair
or garrison went to the lead builder without a recorded deposit,
entry into a building or death during those ten minutes. Eight
distinct citizens met the screen. Four orders were for towers.

* On 59308, two of those builders repeated orders to the same
  [stalled tree](CLASSIC_STALLED_CUTTERS.md).
* On 59313, the builder moved through several squares while
  repeatedly receiving orders to mine iron. The local terrain
  did not show the same closed pocket.
* On 59321, one worker appeared twice. It was already failing
  to reach its next job after finishing a dock. A later order to
  build a tower cannot explain the start of that delay. It next
  delivered about two hours of game time after the tower order.

[Orders that met the screen](results/classic_pace_tower_exits_flags.csv)
include four other building classes. The screen alone does not
establish that a site trapped the builder.
