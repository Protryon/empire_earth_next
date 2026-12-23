# Fishing, forage and reassignment after a raid

These are short experiments following the [third playtest](CLASSIC_GAME_3.md).
The [replay schedule](../../tools/classic_ai/pilots/recovery/coast.txt)
and [measurements](results/classic_coast_trials.csv) include comparison
scripts as well as challengers. Use the [replay guide](CLASSIC_SUPPLY_TESTS.md)
to recreate them. Different scripts often share one start.
Positive losses mean more deaths for the tested side. Collection
and military exchange are measured through the same sample in
each pair. Net advantage takes account of both economies and
the material cost of casualties.

## Keeping the fishing boats working

All six variants change Continental play in Copper through epoch 5.
Use `control` for the same starting sample, end sample and seat.
On 353 the fishing trials end at 4,350 seconds, a minute earlier
than the mining trials. `bay` played four windows. Other variants
played two apiece.

| Change | Land workers lost | Boats lost | All food | From fishing | Own collection | Military exchange | Net advantage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `shoal` | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `bay` | −35 | −19 | +893 | −300 | +1,893 | +1,400 | +5,231 |
| `cove` | −9 | −16 | +211 | +100 | +820 | −1,140 | −25 |
| `anchovy` | −13 | −3 | +899 | −180 | +3,335 | −1,340 | +2,925 |
| `escort` | +3 | −7 | +110 | +260 | +189 | +820 | +1,827 |
| `frigate` | +2 | −7 | −40 | +140 | +69 | +25 | −886 |

`shoal` required open water. On 344 a boat in the shallows
reported both a continent and a sea. No boat withdrew in either
trial. `bay` checked the same sea at the start, midpoint and
destination and tested shorter moves too. It moved boats within
11 tiles of a hostile armed ship. Of 525 withdrawals, 474 were
followed by another fishing order within 15 seconds. In 311
cases the boat moved again within 15 seconds of being sent back,
with no intervening food deposit. On 353 alone the counts were
176, 136 and 111. Rely on the [ship order reader](../../tools/classic_ai/fisheries.py)
for this check. The overall food gain came from land.

`cove` shortened the trigger distance to nine and held boats
out of the idle assignment pass for 15 seconds. `anchovy` tried
another school away from the fight before withdrawing. Both cut
the repeated moves. Both saved workers on 353 but cost extra
workers and military value on 344.

`escort` tried to organize nearby ships and ordered Fire Galleys
when at least four fishing boats faced an armed ship. It ordered
four in the second seat on 388, first at 5,128.919 seconds with
seven boats exposed. `frigate` required five boats, one local
defender at a time and 180 seconds between orders. It ordered
two. Neither experiment produced a `sea.guard` attack. Other
ship managers can take control first. The regular AI reached
Bronze at 5,799.809 seconds. At 5,940 both variants remained
in Copper, holding 1,044 and 1,139 of the 1,320 iron required.
They had used the epoch reserve. Neither changed the result
on its 382 window. Keep the existing naval orders. If revisiting
this, coordinate with the existing manager and measure delivered
food, the age payment and the full cost of the new ships.

## Can available workers take a local mine?

Compare against `recover`, which includes the [home mine warning
change and field check](CLASSIC_SUPPLY.md). `homeminer` looked
for a nearby drop site and an open mining slot before sending
an idle citizen to wood. When at least 20 workers were on wood
and that metal was below 200, it reconsidered active home mines
excluded by enemy influence. It checked range, the worker, the
destination and the midpoint. `coveredore` additionally required
three soldiers within ten tiles or an armed building within eight.

Both had the same totals over five windows. They added 1,742 food
and 660 metal, losing 48 extra citizens, 15 extra boats and 11
extra buildings. Seed 394 accounted for 50 of the extra citizen
deaths. Military exchange fell 1,955 and net advantage fell 5,775.
Neither rule established that we should expand access to mines
in enemy influence.

## Does refusing a trip to a bush save citizens?

`orchard` checked recent hits at the bush. `crossing` also rejected
a trip if a danger zone's center was within six tiles of the direct
segment between worker and bush, projected between its endpoints.
That extra check applied to trips longer than 12 tiles to bushes
more than 18 tiles from town. It left existing crews alone.

On 351, 353 and 389, `orchard` saved seven citizens but lost eight
extra boats and 11 extra military units against `recover`. Only
353 changed. `crossing` cost 21 extra citizens, six extra boats
and 17 extra military units. Food rose 310 but net advantage
fell 2,144.

The ten-minute replay on 351 shows why we need to check the
whole town. Compare `crossing` against `recover` and `homewalk`
against `homecrew`. The second pair includes current targeted
retreats and the large-group [destination check](CLASSIC_RETREAT_DESTINATIONS.md).

| Seed 351 in seat two | Orders to bush 283 | Workers given those orders | Workers delivering food | Food during those orders | Town combat deaths |
| --- | ---: | ---: | ---: | ---: | ---: |
| `recover` | 24 | 23 | 3 | 75 | 92 |
| `crossing` | 6 | 6 | 5 | 120 | 120 |
| `homecrew` | 30 | 30 | 6 | 270 | 30 |
| `homewalk` | 14 | 14 | 2 | 30 | 63 |

Use `worker_orders.py --player 2 --targets 283` on each replay.
Sum `res=2` deposits by that worker strictly between `start` and
`end`. The first load can include older cargo. The restriction
reduced traffic to the bush on both comparisons, but the town
lost more people in both. The transfer and withdrawal order
matters even far from a patch.

## Why miners changed jobs

In the 32 full controls on seeds 376–391 and 408–423, there
were 512 [confirmed changes](CLASSIC_SUPPLY.md#which-miners-switched-to-wood)
from iron or gold to trees after reaching Copper. This covered
44 seats on 28 maps. Use the control scripts for the earlier
[targeted retreats](CLASSIC_TARGETED_RETREATS.md) and later
[raid tests](CLASSIC_METAL_TESTS.md#requiring-enough-raiders-for-a-guard).
Run `worker_orders.py --transfers` on both seats and keep `ms`
from the first sample at epoch two or later through game end.

* At 300 or more wood and under 200 of the metal, 80 transfers
  remained across 21 seats on 18 maps.
* Requiring a reported target of zero for that metal left 15
  transfers on five maps. Just one of those was below 150 food,
  in the second seat on 421. The [human game](CLASSIC_GAME_3.md#where-the-miners-went)
  had five such orders. There is no deposit trace for the human
  game, where the patch locations and IDs are known independently.

The following variants preserved existing mining orders while
the economy looked for another job. The four comparison windows
on 394, 396, 397 and 406 have the newer retreat destination
check in both seats. On 345 and 353 use `homecrew` and `homeoffer`
to see the effect with the newer check. Compare the rest to
`recover`. The `homecrew` run on 384 stayed in Stone through
elimination, so it provided no Copper test.

| Rule | Windows | Land lost | Boats lost | Buildings lost | Food | Gold and iron | Military exchange | Net advantage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `steward` | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `offer` | 6 | −8 | +3 | +7 | −15 | +162 | −380 | +695 |
| `homeoffer` | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `steady` | 2 | −10 | −2 | +5 | −858 | +288 | +390 | +840 |

`steward` stopped rebalancing active miners when stock was below
200, at least 20 were on wood and wood jobs exceeded the target
by ten. `offer` let an active miner take a new job after the
idle workers, keeping the old job if only fallback work remained.
`steady` limited that choice to a zero target, low metal and
at least 300 wood.

On 414 three miners continued mining gold at 19 gold and 705
wood. They made 13 more gold deposits before a new assignment
or cutoff. Total gold gained 210, but food fell 510 and three
more citizens died. On 421 one worker continued mining iron
at 11 food, 42 iron and 2,352 wood. Food fell 348 and 13 fewer
workers died. The two windows disagree on survival and both
lost food. We kept the current rebalancing rule.

## Avoiding a retreat to an outpost

`backstop` reconsidered a fallback to a remote drop site even for
a small group. It looked for another drop on the workers' side
of the fight. Compare its six windows to `core`. It saved 23 land
workers and four boats overall, but lost 19 more soldiers and 16
more buildings. Military exchange fell 335 and net advantage
rose 2,062. One map, 369, saved 30 people and lost nine more
buildings. Keep the existing large-group check until there is
better evidence for changing the small groups.

## Reserving the field check for larger shortages

`severe` changes the [farm rule](CLASSIC_SUPPLY.md#which-fields-reopen)
from two to four wood jobs per food job. The four short comparisons
against `control` saved eight citizens and gained 2,076 food
and 363 metal. They lost five additional military units and five
buildings. The tested towns finished with 16 more troops and
net advantage improved 1,263. The only food gain came on 397.
Of 33 return orders, 13 had a food deposit during the order,
totaling 1,755. These four pressure tests overlap earlier tests.
