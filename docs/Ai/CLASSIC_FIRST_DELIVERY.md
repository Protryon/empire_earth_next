# Can a replacement citizen get a load home?

The answer depends on where the attack is. On 518, 48 of the
94 recruits who died before delivering appeared near an armed
enemy without a soldier or tower covering the exit. On 506, only
four of 46 started in that position. Another 24 started clear
and reached an uncovered fight before taking their first hit.

We tested the [job-based workforce](CLASSIC_WORKFORCE.md#hiring-against-current-jobs)
in the [same six positions](CLASSIC_WORKER_ARRIVALS.md#counting-arrivals).
Both sides play Classic. The test seat uses the default modules.
The [commands](CLASSIC_SUPPLY_TESTS.md#from-creation-to-first-delivery)
include the observer checks and the saved-game comparisons.

## Counting trained citizens

Start at the simulation's `created` time for either citizen type,
even when the militia has already taken control before the next
ordinary update. On 518 the idle handoff missed nine such workers.
End at the first positive deposit, on-map death, off-map removal
or last shared sample. A garrison can take a worker off the map
during an upgrade. Someone still waiting at cutoff could deliver
later. First-minute rates require 60 seconds of follow-up even
when the outcome is already known.

[Control results](results/classic_workforce_control_paths.csv) start at
minute 110 on Low and minute 81 on the High playtest map.
The Low control on 514 ends at 132:54. The final regular sample
at 132:30 includes 88 creations and 65 losses before delivery.
The complete log includes one more creation and one more loss.

| Map | Created | Delivered | Died before delivery | Off map | Still waiting | First-minute deaths / observed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 504 | 75 | 68 | 1 | 1 | 5 | 0 / 70 |
| 506 | 162 | 102 | 46 | 0 | 14 | 7 / 162 |
| 511 | 51 | 44 | 7 | 0 | 0 | 1 / 51 |
| 514 | 88 | 23 | 65 | 0 | 0 | 28 / 85 |
| 518 | 178 | 49 | 94 | 0 | 35 | 53 / 173 |
| High | 11 | 11 | 0 | 0 | 0 | 0 / 11 |

The [order reader](../../tools/classic_ai/worker_orders.py) includes
every identified member of an accepted group order. The
[creation report](../../tools/classic_ai/pilots/recovery/arrival_paths.py)
rejects a withdrawal missing its roster. The following counts
include only workers lost before delivery. First hit means the
first recorded opponent hit after creation. A quick recall
occurred within ten seconds after the first gathering order.
Three withdrawals can represent three separate threats.

| Map | Lost | Hit in 20 s | Died within five tiles of first sighting | Repair first | Quick recall | Withdrew at least three times |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 506 | 46 | 3 | 5 | 13 | 4 | 27 |
| 514 | 65 | 25 | 32 | 8 | 32 | 38 |
| 518 | 94 | 36 | 32 | 19 | 42 | 68 |

## Following the walk

The [route observer](../../tools/classic_ai/pilots/recovery/roadwatch.patch)
samples each recruit at the first update and every five game
seconds for up to five minutes. It uses the AI's visibility.
An **exposed** location has at least one visible armed enemy
within eight tiles. **Uncovered** also requires no own soldier
within eight and no built armed tower with nominal range reaching
the worker. These circles approximate help. They cannot tell us
whether a soldier can reach the worker, or whether a nearby
armed citizen will attack.

Of [the recruits lost before delivery](results/classic_workforce_routes.csv),
the following appeared exposed without cover, or started clear
and reached such a position before the first hit. The last
column counts a tree as the first target seen on a gathering
or building job. Sampling can miss jobs between observations.

| Map | Lost | Exposed on arrival | Exposed without cover on arrival | Clear then uncovered before first hit | Tree first / any job seen |
| --- | ---: | ---: | ---: | ---: | ---: |
| 506 | 46 | 8 | 4 | 24 | 15 / 41 |
| 514 | 65 | 51 | 29 | 6 | 26 / 39 |
| 518 | 94 | 78 | 48 | 16 | 27 / 49 |

For example, at 111:18.692 on 506, center 16779349 at
(69,63) had four nearby soldiers and no visible armed enemy
within eight tiles of its center. At 111:44.000 citizen
16779393 was created. Its first observed tile was (69,62),
where the AI saw 11 armed enemies and no soldier or tower cover.
A group order sent it toward town 285 ms after the observation.

The simulation does not provide a producer ID on the creation
event. The [location comparison](../../tools/classic_ai/pilots/recovery/arrival_routes.py)
counts a possible match only when there was one purchase
in the preceding 40 seconds at the building origin one tile
south of the observation and its queue had been empty. On 506,
16 of 92 quiet matches were exposed at first sighting. On 518
it was two of 30. The purchase and arrival checks use different
points, and other placements and longer queues are missing.
The [first observed tiles](results/classic_workforce_origins_paths.csv)
also show why proximity alone can mislead. On 518, nine of 12
at (57,65) died within a minute and none ever delivered. On
506, ten of 25 at (88,46) were exposed but none died in the
first minute.

## Four changes at the exit

These [comparisons](results/classic_workforce_entry.csv) change one
seat from the same verified checkpoint. Negative losses mean
fewer deaths. Income excludes wood in this table. See the
[hiring](results/classic_workforce_entry_labor.csv),
[defense](results/classic_workforce_entry_defense.csv) and
[first delivery](results/classic_workforce_entry_paths.csv) counts
for each policy and its own control cutoff.

| Rule | 506 land deaths | 506 income | 514 loss time | 514 delivered recruits | 518 land deaths | 518 income |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `handlane` | −22 | −1,756 | 130:08 | 0 | +24 | −2,073 |
| `slotclear` | −17 | −2,150 | 129:19 | 15 | +45 | −1,475 |
| `exitloss` | −12 | −1,058 | 133:27 | 6 | +40 | −1,965 |
| `homeward` | −27 | −3,063 | 132:54 | 23 | +34 | −2,329 |

* `handlane` orders an idle recruit in estimated weapon range
  to a reachable quiet drop site away from the threat.
* `slotclear` swaps the last partial round of purchases onto
  quiet centers with equal queues where possible.
* `exitloss` records a warning for 90 seconds if a recruit is
  killed in its first minute. Use the closest remaining
  producer within five tiles of the first sighting. Skip that
  site only while an armed enemy is visible nearby and another
  center is clear.
* `homeward` keeps all centers within twelve tiles of town.
  Skip threatened outer centers only with a quiet inner option.

All four cut overall land deaths on 506. Military losses rose
by 10 to 33 and deliveries excluding wood fell in every case.
On 514, 23 control recruits had delivered by each comparison
cutoff. The extra 32 seconds under `exitloss` came with 17
fewer productive recruits. No rule improved the three fights
consistently. Keep them as experiments.

## Sharing a stand of trees

Classic can send the whole demand batch to one tree. In
[`splitlog`](../../tools/classic_ai/pilots/recovery/splitlog.patch)
a tree already at the mining limit, normally six gatherers,
triggers a search for another within four tiles. Use the first
reachable tree with room, no recent danger, no visible armed
enemy within eight tiles and no known tower risk. Keep the
original tree when none qualifies. Check both the demand
and fallback passes in the ordinary land economy from Copper.
The [hiring targets](results/classic_workforce_split_labor.csv) use
the original job count.

The [saved-game results](results/classic_workforce_split.csv)
mix a large reduction in deaths on one map with a loss of
food and military strength on another. All changes are
against the same save at the last common sample. Wood per
cutter-minute divides deposits by time reported gathering
wood, estimated between half-minute samples. The measure
includes time spent walking on a gathering order.

| Map | Land deaths | Military deaths | Building losses | Food | Wood | All deliveries except wood | Wood per cutter-minute, before → after |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 504 | +4 | +17 | +38 | −3,432 | −237 | −7,907 | 5.15 → 4.86 |
| 506 | −5 | +34 | −16 | +2,575 | −78 | +3,228 | 3.35 → 3.42 |
| 514 | −4 | −4 | +2 | −160 | −85 | −47 | 3.71 → 3.04 |
| 518 | −191 | +3 | −3 | +1,522 | +5,462 | +5,965 | 7.24 → 7.23 |

On 518, between minutes 120 and 130, the town lost 151 land
workers in the control and 33 in the trial. The [five-minute
intervals](results/classic_workforce_forest.csv) show why deliveries
rose despite similar average cutter productivity. From minute
110 to 150, the trial recorded 1,807 cutter-minutes compared
with 1,049. The town finished with 14,419 wood and reached
Middle. Its [first replacement](results/classic_workforce_split_paths.csv)
appeared at 147:39. None of the 22 new recruits delivered
before the cutoff. Existing workers accounted for the gain.

On 514, the loss moved from 132:54 to 138:45. At 132:30 the
trial had 28 productive recruits instead of 23. Deaths before
delivery fell from 65 to 56. On 504 the town missed Middle
and its army ended at 16 against 75, compared with 35
against 39. See the [defense counts](results/classic_workforce_split_defense.csv)
for the withdrawals in each game.

## Hiring during a home evacuation

An outnumbered withdrawal near town already signals the army
to delay a raid. The same event can tell Classic when to move
citizen production. Both versions use the first 30 seconds
after that signal to check the built producers. When at least
two have no visible armed enemy within eight tiles of their
center, distribute purchases among the quiet producers. Keep
the least busy queues first. Leave the job target, existing
paid training and army requests alone.

* `evaclook` ends the check after 30 seconds even if the
  batch is still training.
* `evacchain` keeps the check active while a sheltered batch
  is being trained and for 30 seconds afterward. It checks
  the current sites again before buying. A return to ordinary
  training ends the extension.

On 518 the first emergency purchase was at 125:39. After
another ten hires at 127:33, it took until 129:26 to start
the next batch. By then 76 seconds had passed since the
last evacuation signal. The brief check expired while
production continued. The longer check reproduced every
tick of [the earlier broad rule](CLASSIC_WORKER_ARRIVALS.md#choosing-the-training-building)
on this save.

| 518, minutes 110–150 | Control | Brief check | Through training |
| --- | ---: | ---: | ---: |
| [Citizen purchases](results/classic_workforce_alarm_labor.csv) | 188 | 120 | 96 |
| [Created](results/classic_workforce_alarm_paths.csv) | 178 | 120 | 96 |
| Exposed at first sighting | 131 | 28 | 11 |
| Made a delivery | 49 | 50 | 69 |
| Lost before delivery | 94 | 45 | 25 |
| First-minute deaths / observed | 53 / 173 | 20 / 120 | 4 / 96 |
| [All land deaths](results/classic_workforce_alarm.csv) | 281 | 226 | 195 |
| Buildings lost | 55 | 51 | 65 |
| Military lost | 87 | 103 | 81 |
| Army left, own / enemy | 17 / 121 | 17 / 110 | 13 / 90 |
| Military exchange | +875 | −805 | +2,245 |
| Food delivered | 8,668 | 7,894 | 8,426 |
| Deliveries excluding wood | 15,461 | 14,917 | 16,183 |
| All deliveries | 23,057 | 22,603 | 24,454 |

The [defense report](results/classic_workforce_alarm_defense.csv)
covers the same intervals. The brief check did not change
a single tick on the 506 or 514 save. The new trigger can
still be too late for the first workers hit by a raid.
A replay from minute 110 says little about how often that
situation arises from Prehistoric.

## Starting the emergency rules from Prehistoric

On 517 both rules moved the same purchases. At 119:46.049
Classic wanted ten citizens from nine buildings. One building
at (59,30) had ten visible armed enemies and four soldiers
nearby. Skipping that one site changed six orders in the
round-robin schedule. A second batch changed later.

The [position samples](results/classic_workforce_517_routes.csv) explain
why the first warning was misleading. At 120:14.150 the control
created citizen 33557010. The first observation at (59,29) showed
16 visible enemies within eight tiles, no soldiers and **one
tower** in range. At 120:16.829 the citizen got a garrison
order with another worker. It stayed in tower range for the
next three observations. At 120:49.661 it received an iron
assignment and at 123:54.398 it delivered 19 iron to building
33555713, the very site the new rule had skipped.

| 517, minutes 110–150 | Control | Either emergency rule |
| --- | ---: | ---: |
| [Citizens created](results/classic_workforce_alarm517_paths.csv) | 39 | 67 |
| Delivered | 38 | 59 |
| Lost before delivering | 0 | 7 |
| [Land workers lost](results/classic_workforce_alarm517.csv) | 67 | 100 |
| Military lost | 66 | 85 |
| Army left | 22 | 17 |
| Deliveries excluding wood | 19,640 | 17,661 |
| Final age | Dark | Bronze |

[Purchases](results/classic_workforce_alarm517_labor.csv) and
[defense actions](results/classic_workforce_alarm517_defense.csv)
cover the same interval. The extra hires produced more
first deliveries but the town needed many more replacements
and collected less. The purchase history can identify the
start of the divergence. It cannot attribute every later
death to that one order.

In the [four brief checks from Pre](results/classic_workforce_early_alarm.csv)
the two other starts, 511 and 514, matched every control tick.
The [longer check](results/classic_workforce_long_alarm.csv) also
matched the control on 506 and the High rematch. On 517 both
versions missed Dark and added 33 land deaths. On 518 the longer
rule saved 86 citizens instead of 55 but cost ten buildings.
It reduced [full-game purchases](results/classic_workforce_long_alarm_labor.csv)
on 518 to 281 from [305 with the brief rule](results/classic_workforce_early_alarm_labor.csv).
Neither version is a general improvement.

A save at 127:00.161 on 518 preserved the continuing emergency
through the next purchase. All 1,614 recorded ticks after
reload matched uninterrupted play. The replay starting at
minute 110 with the creation observer also matched all 2,807
ticks of the corresponding interval from Pre.

## How close is the fighting?

The [local check](results/classic_workforce_local_alarm.csv)
requires a scheduled producer with more than four visible armed
enemies outnumbering friendly soldiers within eight tiles.
Once that starts the longer emergency rule, the AI continues
to check for clear producers. The threshold comes from the
militia's own evacuation decision. Both sides of the estimate
are capped at 32. The AI can see the soldiers and the enemies
when it orders the citizen. It cannot know who will still
be there at the end of training.

The local check reproduced the bad 517 result exactly.
It left 514 unchanged and on 518 it saved 76 land citizens.
There, [102 recruits](results/classic_workforce_local_alarm_paths.csv)
produced 67 first deliveries, with 29 losses before delivery
and six pending. The [hiring](results/classic_workforce_local_alarm_labor.csv)
and [defense](results/classic_workforce_local_alarm_defense.csv)
reports cover the same windows.


The [town check](results/classic_workforce_core_alarm.csv) uses the same
test within twelve tiles of the original town. This is half
the radius used to tell a home evacuation from a remote one.
Only an evacuation during the last 30 seconds can start a
change. Require more than four visible armed enemies and fewer
local soldiers than enemies. During an active emergency, use
at least two clear centers and check each one's exposure again
when starting the next batch.

That narrower trigger reproduced the improvement on 518
and matched every control tick on 506, 514 and 517. See
[recruits](results/classic_workforce_core_alarm_paths.csv),
[purchases](results/classic_workforce_core_alarm_labor.csv) and
[defense](results/classic_workforce_core_alarm_defense.csv). Only one
of those four positions changed. They were chosen for diagnosis.

### When there is only one quiet building

In the third playtest, all 153 paid citizen orders in the log
used just two buildings. Nineteen orders were within 30 seconds
after a home evacuation, 14 at building 33554432 and five at
33554568. This counts actual producers used. It does not
establish how many alternatives the AI had or which sites
were still safe by the end of training.

The [single-order trial](results/classic_workforce_solo_alarm.csv)
allows a lone quiet producer when its queue is empty and the AI
is buying only one citizen. This preserves parallel production
for larger batches. On 506 and 518 the ticks matched the town
check. On 514 it sent the orders at 111:53.576 and 112:19.226
to building 16779519. The town lasted until 144:03 instead of
132:54. It had no army at the last shared sample of 132:30.
Only [11 of 83 recruits](results/classic_workforce_solo_alarm_paths.csv)
had delivered against 23 of 88, and 70 died before delivery
against 65. Food deliveries fell by 215, wood by 402 and nine
more buildings were lost. See [orders](results/classic_workforce_solo_alarm_labor.csv)
and [withdrawals](results/classic_workforce_solo_alarm_defense.csv).
Treat the extra time as a delayed defeat.

### A change of work sites

Starting 517 with the [wood change](CLASSIC_TREE_CREWS.md)
produced a different attack. From its own minute 110 save,
[the same town check](results/classic_workforce_tree_alarm.csv)
matched every control tick. Of [112 recruits](results/classic_workforce_tree_alarm_paths.csv),
41 delivered, 25 died first and 46 were still waiting.
Just five of the 25 losses were exposed when first observed.
See [purchases](results/classic_workforce_tree_alarm_labor.csv)
and [defense](results/classic_workforce_tree_alarm_defense.csv).
Moving the training site alone has limited scope in a fight
like this.


## Is the training rule worth shipping?

Keep the town check as an experiment. Starting from
[Prehistoric on 517 and 518](results/classic_workforce_core_pre.csv)
confirmed the exact control ticks on 517 and the exact longer
emergency result on 518. The [purchase counts](results/classic_workforce_core_pre_labor.csv)
cover the full games. Only one position has shown a gain.

Changing the earlier [hiring policy](CLASSIC_WORKFORCE.md#when-a-job-reopens)
gives another fight on 518. Under `jobreopen` the town kept
the withdrawn part of a training batch until all training
finished. The same emergency check from its minute 110 save
matched [all 2,807 ticks](results/classic_workforce_other_alarm.csv).
Of [75 new citizens](results/classic_workforce_other_alarm_paths.csv),
60 delivered and 15 died before delivery. None died in the
first minute. See [orders](results/classic_workforce_other_alarm_labor.csv)
and [defense](results/classic_workforce_other_alarm_defense.csv).
This tests sensitivity to an earlier decision on the same map.

Finally, I checked [four complete games](results/classic_workforce_combined_alarm.csv)
with the wood change active. On 506, 518, the High rematch
and 520 against current Classic, the town check reproduced
every control tick. These towns did [buy replacements](results/classic_workforce_combined_alarm_labor.csv)
soon after a home evacuation. The narrower trigger or the
availability of safe alternatives prevented any measurable
change. This includes 518, where the wood change alone had
already prevented most of the original losses.

The useful distinction for future tests is whether the
town can cover the trip after training. An enemy visible
now is a poor predictor on its own. On 517 a tower covered
a recruit even after the soldiers left. On 506 the army
was gone at the time the recruit appeared, and many more
workers reached danger later.
