# Assigning workers during a raid

A worker can be ready for a new job and still be standing where
the militia will recall them. The economy checks jobs about every
ten seconds. The danger check runs on each AI step. A safe mine or
tree can therefore lose its new worker before they have gone a tile.

[Game three](CLASSIC_GAME_3.md#did-a-new-job-trigger-an-immediate-recall)
had 14 withdrawals within three seconds of a gather order from the
first Copper sample onward. In the [16 militia controls](results/classic_militia_final.csv)
the count was 2,138 from each seat's first Copper sample through the
common cutoff. Of those, 1,939 were automatic danger-zone recalls.
Only ten of the 1,939 had a hit logged on that worker in the preceding
three seconds. This is a count of selections. A worker can appear
many times and can be in danger without a recent hit.

## Where the order failed

We added [position logging](../../tools/classic_ai/pilots/recovery/watchzone.patch)
to seven saved situations on six maps. We selected places with
repeated withdrawals, including two windows on 491 and an AI
rematch in the second seat on the player's map. From the
[accepted orders](results/classic_recall_orders.csv) we counted **548**
danger-zone recalls within three seconds of a gather order. None
had a deposit from that worker between the orders. Three had a hit
in the preceding three seconds.

| Check for the same worker | All seven windows | 478, first seat | 491, first seat, earlier window |
| --- | ---: | ---: | ---: |
| Quick danger-zone recalls | 548 | 327 | 73 |
| Wood orders | 504 | 315 | 49 |
| Worker already inside a recall radius at assignment | 478 | 285 | 65 |
| Job target inside a recall radius at assignment | 241 | 203 | 1 |
| Worker on the same tile at recall | 374 | 217 | 56 |
| Town center inside the zone that caused the recall | 127 | 19 | 39 |
| Triggering zone created after the assignment | 16 | 5 | 4 |

These checks overlap. On 478 there were 198 distinct workers in
those 327 selections between minutes 138 and 150. There were only
65 deposits by the whole seat in that time. It collected 863
resources, including 60 food. At the first sample it had 236
citizens including boats, 149 idle, and 18,809 wood in stock.
The first zone covering the worker came from warship fire in 317
of the 327 cases. Six came from the militia and four predated the
available zone records. On 491 the destination of the recall was
often inside the zone. In the earlier window on that map the
resource itself was almost always outside.

[The reader](../../tools/classic_ai/pilots/recovery/recalls.py) joins
the worker, job target and order time in `recall.job` to the
accepted command. It matches `recall.site` by worker and withdrawal
time and checks the requested town tile. It uses the center, time
and radius of the first matching zone to look up its origin.
The probes use the four- or eight-tile recall radius. The separate
ten-tile check for assigning a new farm or mine is wider. A command's
target and the worker's actual route can differ.

## Who should get the next assignment?

We tried four changes from Copper onward, outside Deathmatch.
The [seven positions](CLASSIC_SUPPLY_TESTS.md#checking-the-workers-position-at-assignment)
are the current-script windows from the retreat comparison.
`watchzone` reproduced every one of the 6,524 loaded ticks.
The other changes run without its extra logging.

* `crewfirst` sorts the idle list into two groups. Workers clear
  of all recall zones come first. The order within each group
  stays the same.
* `sparecrew` leaves out workers inside the recall zones when
  at least 12 others are available. This is enough to fill the
  entire pass for extra jobs. The earlier passes for unmet
  resource demand also see the shorter list.
* `sparebatch` only changes the extra jobs. When 12 workers are
  clear it uses the first 12 of those in the original order.
  Food and mining targets have already had their ordinary pass.
* `walkclear` keeps an existing gather job when a worker within
  three tiles of home is heading away from every covering zone,
  the job is outside the wider danger areas and home itself is
  inside every zone that would recall the worker.

The [position results](results/classic_recall_sites.csv) cover 29 trials
and 27,148 ticks. Twelve trials were identical to their controls,
including the seven logging checks. The first and last policies
in the table ran on 478, the earlier 491 window, 485 and the High
rematch. The middle two ran on all seven positions. Each row shows
changes from that policy's own controls. The quick count includes
all withdrawals within three seconds of a gather order. The danger
count includes all selections in automatic danger-zone moves.

| Policy | Quick | Danger | Land lost | Boats lost | Military lost | Buildings lost | Food | Gold and iron | Gathered | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `crewfirst` | −279 | −198 | +1 | +9 | −2 | −3 | +208 | −76 | +470 | −1,000 |
| `sparecrew` | −282 | −423 | −48 | 0 | −15 | −1 | −202 | −117 | +1,900 | +830 |
| `sparebatch` | −207 | −237 | −10 | −7 | −7 | +11 | +227 | +208 | +1,998 | +155 |
| `walkclear` | +51 | +46 | +41 | −6 | −1 | −33 | +351 | −690 | −889 | +760 |

On 478 alone `sparecrew` cut quick danger-zone recalls from 327
to 58 and raised collection from 863 to 2,204, while losing
eight more fishing boats. Across the seven positions it gained
2,058 wood, more than the increase in total production. On 486
it saved 28 land workers. In the earlier 491 window, changing
only the last batch cost 28 additional land workers. The High
rematch matched all four alternatives throughout.

## The next four maps

**Keep the existing assignment order.** Both ways of skipping
workers exposed to a recall showed gains on the selected saves.
Neither reduced quick recalls from fresh openings across four
maps. We checked 135,515 ticks in 20 games. The four controls
are the same as those in the [retreat study](CLASSIC_RETREAT_ORDERS.md#fresh-starts-on-four-low-maps).
The other 16 games started in Prehistoric and changed one seat
at a time. Nine of those games were identical to their controls.
There was no change to outcomes through 110 minutes. Six of the
eight tested seats reached Bronze in each case.

| Change on [492–495](results/classic_recall_openings.csv) | `sparecrew` | `sparebatch` |
| --- | ---: | ---: |
| Quick recalls | +14 | +31 |
| Automatic danger selections | +182 | +405 |
| Land citizen losses | −4 | 0 |
| Boats lost | +1 | −4 |
| Buildings lost | +15 | −7 |
| Military losses | −8 | −19 |
| Land workers remaining | −55 | +6 |
| Food | −7,204 | −2,093 |
| Gold and iron | +401 | +91 |
| Gathered | −4,370 | −3,960 |
| Enemy collection | −5,102 | −13 |
| Military exchange | −490 | +1,825 |
| Net production advantage | +142 | −2,122 |

On 494 the first seat with `sparecrew` ended with 153 land workers
versus 214 and 60 military units versus 27. Land losses rose by
just one. The shortfall in workers was mostly a difference in
recruitment. The second seat reached Bronze 149 seconds sooner
but collected 4,404 less food. Changing only the last batch
left the first seat on that map unchanged. In the second seat,
`sparebatch` increased quick recalls by 53 and cost 4,242
resources. The 22 fewer quick recalls on the second side of 492
did not offset that increase.

[Reproduce the fresh games](CLASSIC_SUPPLY_TESTS.md#fresh-assignments-after-copper)
to check the seat differences. A decision to leave out workers
can change the idle list without changing which jobs are assigned.
We matched each run through the last tick before such a decision
and kept runs with no later change in the totals.

## A large idle workforce under fire

`twojobs` repeats `sparecrew` only with two entire batches
available. At least twelve idle workers must be inside a
recall radius and at least twelve outside. We added three
positions to the first seven. One was the [repaired save on
479](CLASSIC_FARM_HEIGHTS.md). The [19 replays](results/classic_recall_relief.csv)
cover 19,156 ticks, including 3,158 matching observer ticks.
The extra cases let us check the two earlier rules on new
positions as well.

| Rule | Windows | Quick | Land lost | Boats lost | Soldiers lost | Buildings lost | Food | Gathered | Net advantage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `sparecrew` | 3 new | −214 | +12 | −4 | +6 | −2 | +509 | +934 | +2,093 |
| `sparebatch` | 3 new | −112 | −14 | +1 | −15 | +1 | +577 | +1,394 | +2,551 |
| `twojobs` | All 10 | −340 | −30 | −4 | +24 | −20 | −299 | +708 | +1,575 |

Only three of the ten windows changed with `twojobs`. On 479
it saved 22 citizens and gained 4,113 resources but lost 30 more
soldiers. On 476 it cost 3,750 resources, including 770 food.
On 478 there were 45 fewer gatherers working at the end despite
four more workers surviving.

[From Prehistoric](results/classic_recall_siege.csv), seven of eight
trials matched their controls. In the second seat on 492, quick
recalls fell by 23. Deaths did not change. Classic gained 170
wood and lost 15 food, two more buildings and 5,366 army
strength. There is little evidence of a general emergency
food supply benefit.

## Was the ship close enough to hit the worker?

A [probe at the hit](../../tools/classic_ai/pilots/recovery/watchfire.patch)
recorded the ship position available to the defender, its attack
range and the victim. We joined this to the first matching
warning that caused each recall. The [six selected windows](results/classic_ship_orders.csv)
include two different periods on 491. They cover 2,293 automatic
withdrawal selections. Of 776 within three seconds of a new order,
578 were from naval hits, 194 from militia decisions and four
from warnings without an observed start. This sample was chosen
for frequent raids. It is not a fleet frequency estimate.

Of those 578 naval recalls, the original hit was on a citizen
415 times, a soldier 141, a ship or boat seven and another type
of object 15. At the time of recall 520 workers were outside the
ship's recorded attack range. After allowing two more tiles and
always covering the original impact distance, 386 remained
outside. Of these, 242 were gathering and 28 would move closer
to that ship by going home. The ship may have moved in the
meantime. A different threat may also be in range.

* `shipreach` skips that warning when a worker is outside this
  larger radius. It still checks every other applicable warning.
* `shipjob` only does this when the current action is `gather`.
  Both start in Copper outside Deathmatch. Neither changes the
  initial evacuation, the duration of the warning or its effect
  on job selection.

The [18 replays](results/classic_ship_reach.csv) cover 18,102 ticks.
All 6,034 observer ticks matched. Each [fresh comparison](results/classic_ship_openings.csv)
uses the same four Prehistoric starts, switching one side at a
time. Three of eight trials for each policy matched throughout.

| Test | Rule | Quick | Land lost | Boats lost | Soldiers lost | Buildings lost | Food | Gathered | Net advantage |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Six windows | `shipreach` | −510 | −42 | +4 | +1 | −54 | +2,637 | +5,637 | +7,903 |
| Six windows | `shipjob` | −414 | −72 | +13 | +20 | +3 | +2,682 | +10,579 | +13,312 |
| Eight fresh seats | `shipreach` | +49 | +207 | −36 | −26 | +17 | −4,290 | −14,145 | −18,116 |
| Eight fresh seats | `shipjob` | +41 | +213 | −26 | −21 | +21 | −8,288 | −20,328 | −25,721 |

The earlier 491 window alone accounts for 65 of the 72 citizens
saved by `shipjob`. The later one saved none. On 493 in the
second seat, land losses went from 50 to 249 and 255. All three
games reached the time limit. Combat deaths 13–24 tiles from
home went from 27 to 191 and 183. With `shipreach` the side
finished with no soldiers. With `shipjob` only 20 workers were
working, versus 238 in the control. Even excluding that map,
both rules cost eight more citizens in the remaining comparisons.
The ship's last known position alone is insufficient grounds
to cancel the recall.

## Choosing a different tree during a raid

A [forest search](../../data/ai/classic_lua/resource.lua) tests up
to twelve known trees in order of distance from the town. It
takes the first reachable tree that passes the tower check. It
can therefore send workers to a destination from which the
militia will immediately order them back.

From the first nine verified `watchzone` windows we took the
four with more than 50 wood assignments to a tree inside an
active recall radius. The counts below include **all** accepted
wood orders observed while a warning was active, without the
three-second cutoff. The same person can receive many orders.
The last two columns count distinct citizens and orders for the
most frequently chosen tree on each map.

| Map, seat | Wood orders | Inside recall radius | Most used tree | Citizens sent there | Orders to that tree |
| --- | ---: | ---: | ---: | ---: | ---: |
| 478, 1 | 988 | 455 | 328 | 243 | 652 |
| 488, 2 | 166 | 94 | 403 | 37 | 146 |
| 476, 1 | 819 | 168 | 477 | 150 | 343 |
| 486, 2 | 251 | 69 | 631 | 77 | 134 |

The [alternative](../../tools/classic_ai/pilots/recovery/safetree.patch)
looks among the same twelve trees for one outside all active
recall radii, four or eight tiles depending on the warning.
Leave the first choice in place if no reachable alternative
passes the tower check. Run this only from Copper and outside
Deathmatch. The [four replays](results/classic_recall_trees.csv) cover
3,790 communication ticks. Each matched until at least the first
alternative tree was found.

| Map | Quick recalls | Land lost | Soldiers lost | Workers left | Working | Food | Wood | Gathered | Net advantage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 478 | −82 | +38 | 0 | −25 | −94 | +33 | +1,223 | +1,211 | −1,609 |
| 488 | −39 | −5 | +5 | +13 | +18 | +396 | +532 | +1,175 | +1,928 |
| 476 | −82 | +6 | −5 | +1 | 0 | +30 | +1,296 | +1,072 | +2,944 |
| 486 | +3 | +5 | 0 | 0 | +8 | −398 | −900 | −1,377 | −1,591 |
| Total | −200 | +44 | 0 | −11 | −68 | +61 | +2,151 | +2,081 | +1,672 |

On 478, combat deaths 13–24 tiles from home went from eight to
54. Crossbows killed 46 citizens instead of thirteen. Of the 71
citizens lost, 30 were listed as idle, 20 moving, 14 building,
six on wood and one fighting. These are their reported activities
before death. The figures do not establish that the replacement
tree was where they died. When we matched the last
accepted order before contact, 46 had received a militia move
and five a gather order to one of the alternative trees. Collected wood increased by more than
the entire production gain across the four trials. Fewer recalls
did little to restore food, and losses rose in three windows.
Keep the original choice of tree.
