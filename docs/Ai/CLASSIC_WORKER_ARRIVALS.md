# Where replacement workers go

The [job count](CLASSIC_WORKFORCE.md#hiring-against-current-jobs)
tells Classic how many citizens it can employ. A replacement
still needs time to train, a way out of the building, work
and a trip to a drop site. On 518, 94 of 178 new arrivals
died on the map before their first deposit. On the High
rematch all 11 made a delivery.

The [follow-up on idle centers](CLASSIC_HIRING_CENTERS.md)
checks both exits on the original timeline before rerouting
any purchases. It also tracks each worker after the change.

The [follow-up](CLASSIC_FIRST_DELIVERY.md) uses actual creation
times and samples the next five minutes of each worker's route.

## Counting arrivals

These [saved games](CLASSIC_SUPPLY_TESTS.md#training-centers-and-woodcutters-under-attack)
start at minute 110 on Low or 81 on High. Both seats play
Classic. Only the test seat is changed. The observation
script `exitwatch` matched every communication tick of all
six verified continuations. The four separate observations
of available trees matched too.

The [reader](../../tools/classic_ai/pilots/recovery/arrivals.py)
checks each ordinary purchase against its training building
and time. On 511, research moved one paid order behind the
epoch. The [order counts](results/classic_workforce_worksites_labor.csv)
include that second acceptance. The [arrival report](results/classic_workforce_arrivals.csv)
counts it as a restoration. The arrival clock starts when a
land citizen first appears after the initial census. A worker
can be new to the census because it left a garrison. Training
could also have begun before the save or still be under way
at cutoff. These two sets of counts cannot identify a specific
order as the source of a particular casualty.

## Choosing the training building

With `exitpost`, skip a producer with an armed enemy visible
within eight tiles of its center when another built producer
has none. Keep the original queue ordering among the remaining
buildings. Check exposure again at each citizen's actual
location on first sighting. Both checks use the AI's own
visibility. Deaths before delivery exclude off-map losses.

| Map | Rule | Exposed orders / ordinary orders | Exposed arrivals / total | Delivered | Died before delivery | First-minute deaths / observed minute | Median time to first delivery |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| High | Control | 0 / 8 | 0 / 11 | 11 | 0 | 0 / 11 | 6:31 |
| 511 | Control | 0 / 48 | 1 / 51 | 44 | 7 | 1 / 51 | 3:34 |
| 504 | Control | 1 / 76 | 1 / 75 | 68 | 1 | 0 / 70 | 3:52 |
| 504 | Skip | 0 / 70 | 0 / 70 | 67 | 2 | 0 / 70 | 4:09 |
| 506 | Control | 10 / 162 | 23 / 162 | 102 | 46 | 7 / 162 | 3:14 |
| 506 | Skip | 0 / 144 | 8 / 140 | 75 | 40 | 7 / 133 | 5:22 |
| 514 | Control | 55 / 75 | 57 / 75 | 23 | 41 | 22 / 72 | 4:27 |
| 514 | Skip | 35 / 62 | 38 / 51 | 0 | 40 | 29 / 51 | — |
| 518 | Control | 147 / 188 | 131 / 178 | 49 | 94 | 53 / 173 | 3:44 |
| 518 | Skip | 0 / 96 | 11 / 96 | 69 | 25 | 4 / 96 | 3:29 |

Use the last common sample, minute 126 on 514 and the time
limit elsewhere. A new citizen can still be alive without a
delivery at cutoff. Medians include only those with a delivery.
The first-minute columns require a full minute of observation.
No new arrival with a full minute observed made a deposit
that quickly.

On **518**, [home combat deaths](results/classic_workforce_worksites_defense.csv)
fell from 213 to 137. The tested seat lost 86 fewer land
citizens overall and six fewer soldiers. It delivered 1,397
more resources and finished with 13 soldiers against 90,
compared with 17 against 121. Training far fewer citizens
still put more productive workers in the field.

On **514**, 33 of 55 exposed orders had a clear alternative.
Of those, 28 had just one. The changed seat sent 17 orders
to building 16779519 when it was the only clear choice.
All 51 new arrivals died, including 11 recorded off the map.
The town lost at 126:30 instead of 132:54. On **506** it
lost 27 fewer land citizens but 31 more soldiers and made
almost exactly the same total deliveries. Its new citizens
took two minutes longer to deliver.

I also tried requiring **two clear producers**. On 504,
506 and 518 `exitpair` reproduced the exact ticks of
`exitpost`. On [514](results/classic_workforce_exitpair.csv) the
town survived until 128:53. At the common cutoff of 128:30
it had [ordered 77 citizens](results/classic_workforce_exitpair_labor.csv)
against 80 for the control. Of [74 arrivals](results/classic_workforce_pair_arrivals.csv)
eight delivered anything, against 23 of 79. [Home combat
deaths](results/classic_workforce_exitpair_defense.csv) rose from
100 to 123. Neither skip rule is a default. A useful next
check is whether the exit and the walk to the first job
remain covered through training.

## Choosing the work site

On 506, [201 accepted orders](CLASSIC_WORKFORCE.md#what-happened-to-the-missing-workers)
sent cutters to tree 317 during the last five minutes. In
`woodsurvey` at 149:43, the tree at (74, 51) had 14 gatherers
and a drop site two tiles away. It was reachable from town.
All six nearest trees had armed enemy influence. The temporary
danger marker was clear at that instant. Ten seconds later it
was set for all six trees.

[The wood trials](results/classic_workforce_worksites.csv) changed
one choice at a time. Values are differences from playing out
the same save with `jobplan`.

| Map | Change | Land deaths | Military deaths | Food delivered | Wood delivered |
| --- | --- | ---: | ---: | ---: | ---: |
| 504 | `timbercrew` | +10 | 0 | −4,578 | −1,499 |
| 506 | `timbercrew` | +19 | +13 | +310 | +5 |
| 504 | `timberjobs` | +31 | 0 | −2,696 | −855 |
| 506 | `timberjobs` | +50 | +46 | +1,487 | +1,118 |
| 504 | `timberpost` | +47 | +39 | −6,375 | −3,544 |
| 506 | `timberpost` | −46 | +20 | −2,155 | +3,617 |
| 511 | `timberpost` | +39 | +21 | +524 | −1,235 |
| High | `timberpost` | +5 | −12 | +798 | −1,250 |

* `timbercrew` doubles room for cutters in the demand split
  below the low wood threshold from Copper through epoch 13.
* `timberjobs` also counts at least two crews in the hiring
  calculation while wood is scarce and a forest or crew exists.
* `timberpost` changes the destination when the first tree
  carries a recent danger warning. Search up to 36 trees
  within 24 tiles of town. Prefer one outside recent danger
  and enemy influence, near an existing drop site within
  eight tiles, with access and tower checks. Keep the
  ordinary choice if there is no replacement.

Keep these pilots separate from the hiring rule. More
cutters did little for the shortage on 506. Moving the job
helped wood there but cost most on 504, where Classic
missed Middle with all three changes.
