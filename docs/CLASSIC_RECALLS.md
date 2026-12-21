# Assigning workers during a raid

A worker can be ready for a new job and still be standing where
the militia will recall them. The economy checks jobs about every
ten seconds. The danger check runs on each AI step. A safe mine or
tree can therefore lose its new worker before they have gone a tile.

[Game three](CLASSIC_GAME_3.md#did-a-new-job-trigger-an-immediate-recall)
had 14 withdrawals within three seconds of a gather order from the
first Copper sample onward. In the [16 militia controls](classic_militia_final.csv)
the count was 2,138 from each seat's first Copper sample through the
common cutoff. Of those, 1,939 were automatic danger-zone recalls.
Only ten of the 1,939 had a hit logged on that worker in the preceding
three seconds. This is a count of selections. A worker can appear
many times and can be in danger without a recent hit.

## Where the order failed

We added [position logging](../tools/classic_ai/pilots/recovery/watchzone.patch)
to seven saved situations on six maps. We selected places with
repeated withdrawals, including two windows on 491 and an AI
rematch in the second seat on the player's map. From the
[accepted orders](classic_recall_orders.csv) we counted **548**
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

[The reader](../tools/classic_ai/pilots/recovery/recalls.py) joins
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

The [position results](classic_recall_sites.csv) cover 29 trials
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

| Change on [492–495](classic_recall_openings.csv) | `sparecrew` | `sparebatch` |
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
