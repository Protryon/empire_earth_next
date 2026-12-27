# Getting both kinds of guns into an attack

[Equal-cost battles](CLASSIC_BATTERY_MIX.md) favored a mix of
Bombards and faster guns. The first attempt to ask for both classes
sent the same single type to the front. Factory receipts and the
roster at departure explain the difference.

## Two attacks with one factory each

An Imperial attack on 3649 requested three Basilisks and three
Bombards. The request had the right proportions. The production
queue grouped the three faster guns first. After 198 seconds the
31 soldiers who set out included one Basilisk. The town had paid
for all six weapons.

[The new queue](../../data/ai/classic_lua/purchasing.lua) alternates
the two adjacent siege orders. Each payment must fit the current
stock, reserve and available population. This keeps the original
request and the reason for its priority. A rejected command leaves
the unpaid part in the queue. Only the order of work changes. In
a resource shortage this can also change how many guns get funded.

| Seed | Factory order before → after | Departure time from request | Troops | Faster guns | Bombards |
| --- | --- | ---: | ---: | ---: | ---: |
| 3649 | QQQBBB → QBQBQB | 198 → 211 s | 31 → 33 | 1 → 2 | 0 → 1 |
| 3686 | QQQB → QBQBQ | 346 → 208 s | 29 → 29 | 3 → 3 | 0 → 1 |
| 3695 | none → none | 182 → 182 s | 28 → 28 | 1 → 1 | 0 → 0 |

Q marks the quicker gun and B a Bombard. The comparison uses
[the typed departures](results/classic_battery_orders.csv). Read
`orders` as payments by that town from request up to departure.
A payment has no permanent link to an individual soldier. The
`army.march` and `army.roster` records must agree on the identity
and order of every member. An empty departure time means the
observed request had no matching departure by the shared cutoff.

[The formation planner](../../data/ai/classic_lua/army.lua) counts
the existing guns toward the mix. It chooses the shorter range
Basilisk in Imperial or Serpentine in Industrial alongside the
Bombard when both can be made. If only one is available it can still
fill the request. Unit movement never spends resources.

## Separate recognition, composition and payment

The [eight selected starts](results/classic_battery_queue_trials.csv)
are 3649, 3686, 3695, 3700, 3707, 3710, 3713 and 3716. Each reached
a late opportunity with the old strategy. These are sensitivity
checks on a specific problem. They do not estimate its frequency.

| Trial | Reference | Mean lead excluding wood | Mean military exchange | Towers down | Gun last hits |
| --- | --- | ---: | ---: | ---: | ---: |
| Recognize more classes, then choose newest | original | −1,238 | −809 | 66 → 58 | 41 → 31 |
| Request a mix | original | −441 | +633 | 65 → 52 | 40 → 32 |
| Alternate payments | request a mix | +4 | +446 | 52 → 57 | 32 → 39 |
| Recognize, mix and alternate | original | −438 | +1,079 | | |

The first two rows compare different shared durations on one map.
The queue change affected two starts and improved military exchange
by 1,410 and 2,160. In the other six the order of payments did not
change play. The first two lines and the combined line share maps.
Do not add their changes. Class recognition also corrects how
Classic and the scoring scripts count artillery.

## Check the full change

On [the second replacement panel](results/classic_replacement_panels.csv)
compare `balancedpair` against `gunbase` for all 16 starts. This
combines [role balancing](CLASSIC_REPLACEMENT_ORDER.md), gun
recognition, mixing and factory order. Per game the change in lead
excluding wood was +6,396 mean, zero median. Seven starts rose,
five stayed even and four declined. Removing the best pair gives
+3,769. Raw military exchange improved 2,694 mean, zero median.
Adjusted exchange improved 3,723 mean, 590 median. Civilian combat
deaths fell 21.1 per game. The extra effect of the gun changes
against role balancing alone was +258 mean lead excluding wood and
+172 mean military exchange. Eleven games scored identically.

Over the shared intervals the full change paid for 158 guns against
134, had 45 armed departures against 38 and scored 356 confirmed
hits against 345. Towers destroyed fell from 78 to 60. One map,
3747, accounted for 16 of those 18 fewer towers. It won at minute
177 in the original and minute 236 in the extended combined game.
This is a slower finish even with the extra firepower.

The [seven additional four-hour replays](results/classic_battery_extensions.csv)
matched all 88,550 recorded ticks and 627,461 events of their
three-hour runs. The original also won on 3750 and 3753 at minutes
186 and 199. The combined change won at minutes 190 and 199.
The other two extended games of the new version reached the cap.
On 3743 it still had 140 workers and 92 soldiers facing 107 and
18. On 3754 it had 155 and 86 facing 126 and 48. Both armies had
reached the Atomic Age (World War II) in both games.

## What can still block a request

On 3695 the town was saving iron for Industrial. On four other
maps the town had between 1 and 67 iron when the plan arrived.
In the next three minutes 3710 received 850 iron and still ordered
no guns. The cheaper infantry fit each small delivery first.

* `oldergun` lets a waiting attack compete with the next epoch
  for its first guns through Industrial. Across six selected maps
  it raised armed departures from 19 to 27, tower kills from 35 to
  49 and mean lead excluding wood by 1,431. Raw exchange fell
  1,320 and civilian deaths rose 6.2 per game.
* `ironhold` holds short payments for one gun while an attack
  needs it and a factory is idle. On 3700, 3707, 3710 and 3716
  it raised armed departures from 13 to 19 and towers from 17
  to 20. Mean lead excluding wood fell 3,394 and raw exchange
  fell 1,148. Recheck this when the choice of infantry changes.
* On 3671, 3668, 3675 and 3695 an extra home allowance when other
  guns were away gained 1,542 mean lead excluding wood but gave
  up 3,501 in exchange. Scaling to four guns by escort numbers
  lost 2,948 in mean lead. Keep the pair as the ordinary minimum
  for a sufficiently large force with a known fortified opponent.

## Reproduce

Use the same simulator and clocks as the [role study](CLASSIC_REPLACEMENT_ORDER.md).
The eight selected starts use its resource rule. For seeds below
3704 keep the opposing seat on `4c400bc082`. The other starts
use `dacee81b3c` as the opponent. The two extra home allowance
tests use high resources throughout. Use the references below as
starting points for [each pilot patch](../../tools/classic_ai/pilots/campaign/).

| Starting point | Patches applied separately |
| --- | --- |
| `dacee81b3c` | `gunformation`, `gunreserve`, `mortars` |
| `mortars` | `mixedcolumns`, `cleanqueue` |
| `mixedcolumns` | `pairedqueue` |
| `pairedqueue` | `oldergun` |
| `cleanqueue` | `ironhold` |

`mortars` sets three entries on the tested seat's tactics table
to keep the opponent unchanged. In the game the shared class list
itself contains those entries. The final queue order in `cleanqueue`
reproduced all 37,599 ticks of the three initial `pairedqueue`
games. Apply the `mortars` and `cleanqueue` changes on top of
`lineclass` for `balancedpair`. Use
[battery_muster.py](../../tools/classic_ai/pilots/recovery/battery_muster.py)
with the run root, a new output file and the paired scores. Keep
the two rows of each comparison together.
