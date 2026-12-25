# Where Classic sends the next woodcutter

The [later rule for repeated deaths](CLASSIC_CUTTER_LOSSES.md)
leaves busy trees alone until two recent losses point to
the same destination.

The [fresh comparison](#sixteen-starts-against-job-based-classic)
left the original wood policy in place. A separate
[Granary test](#opening-more-fields-when-a-ring-is-unsafe)
follows a food shortage on 517.

## What changes

Classic can send an entire batch of citizens to one tree.
On 511 the first affected tree already had 19 assignments.
An [assignment](../../crates/ee_sim/src/ai/units_bind.rs)
counts a worker with that gathering goal, including workers
on the way. The [simulation](../../crates/ee_sim/src/units/searches/uu_gather_tree.rs)
can change a worker's tree again if it cannot find room.

The [wood experiment](../../tools/classic_ai/pilots/recovery/splitlog.patch)
keeps the usual forest choice until the first tree has a
full crew. It uses the personality's mining limit, six in
these games. From Copper on, in the ordinary land economy,
it then looks for space on another tree within four tiles.

* Check at most twelve trees. Share the list within the
  decision step. Drop locations with recent danger or a
  visible armed enemy within eight tiles.
* Check reachability and known tower risk for each worker.
  Count a new assignment only when the game accepts it.
  Keep the first tree when there is no usable alternative.
* Apply the same check to requested wood and the idle
  fallback. Leave existing workers at their posts. The
  [hiring rule](CLASSIC_WORKFORCE.md#hiring-against-current-jobs)
  still counts available jobs plus twelve spares. No extra
  workers are requested just to fill the neighboring trees.

`splitwood` changes only `econ.lua`. The
[assignment tests](../../tools/classic_ai/pilots/recovery/cutter_tests.lua)
include a refusal, two workers with different access to the
same tree, a different crew size, full trees and unsafe sites.
The [saved-game trials](CLASSIC_FIRST_DELIVERY.md#sharing-a-stand-of-trees)
used `splitlog` with an extra observer for new citizens.

## How to read the results

Every full game starts in Prehistoric. Compare one changed
seat against the same opponent on the same map with the
same civilizations and bonuses. Even Low seeds test player
one and odd seeds test player two. Low games run to 150
minutes, High to 120. Use the last common half-minute sample
of each pair for losses, deliveries and surviving forces.
Report actual game results separately. Reaching the time
limit with a town still alive counts as a time limit.

The [commands](CLASSIC_SUPPLY_TESTS.md#comparing-one-changed-module-from-prehistoric)
use the same simulator, seat assignments and script versions
as the [workforce experiment](CLASSIC_WORKFORCE.md#sixteen-low-starts).
The old opponent uses `livecash`, which still hired toward
the population share. The new opponents use `jobplan`,
the same job-based rule as the test seat. The two groups
have different maps. Differences between groups cannot
isolate the opponent's effect.

## Original sixteen Low starts

The [paired scores](results/classic_workforce_forest_low.csv)
include all sixteen tests, even 513 where the town fell
in Stone and every tick matched. Six maps had already been
examined for worker losses or used in pilots. The final two
columns show the other ten on their own.

| Measure | Original 16 | Split 16 | Original 10 | Split 10 |
| --- | ---: | ---: | ---: | ---: |
| Wins / losses / time limits | 1 / 2 / 13 | 1 / 1 / 14 | 1 / 1 / 8 | 1 / 1 / 8 |
| Bronze / Dark / Middle or later at cutoff | 15 / 13 / 9 | 15 / 13 / 9 | 9 / 9 / 8 | 9 / 8 / 7 |
| Land citizens lost | 1,694 | 1,041 | 555 | 528 |
| Land combat deaths | 1,356 | 696 | 337 | 303 |
| Boats lost | 297 | 303 | 181 | 161 |
| Military lost | 2,557 | 2,735 | 1,698 | 1,718 |
| Buildings lost | 924 | 649 | 355 | 321 |
| Army left | 709 | 650 | 632 | 530 |
| Opposing army left | 1,036 | 672 | 397 | 275 |
| Food delivered | 597,383 | 625,593 | 398,309 | 411,435 |
| Wood delivered | 403,734 | 441,727 | 284,655 | 285,573 |
| All deliveries except wood | 1,006,524 | 1,054,142 | 689,804 | 699,322 |
| Military exchange | +28,530 | +9,305 | +5,240 | +5,350 |
| Value of surviving assets | 352,464 | 379,310 | 257,147 | 255,433 |
| Assets plus stock | 696,395 | 829,985 | 526,551 | 557,902 |

The six development maps were 504, 506, 511, 514, 517 and
518. They accounted for 626 of the 653 fewer citizen losses.
On the other ten the change saved 27 land workers in total.
Four improved, four worsened and two tied. Deliveries outside
wood rose 1.4% despite falling on six maps. The opponent also
lost troops, but the changed army finished smaller on six of
these ten maps. The balance of deposits less worker, military
and support losses relative to the opponent fell by 34,454
across the ten. The full sixteen improved by 91,056.

The [full-game delivery audit](results/classic_workforce_before_delivery.csv)
found 298 on-map deaths before a first deposit in the controls
and 122 in the changed games. Of those, 297 and 121 were
attributed to the opponent. This count includes the starting
citizens. A worker may have built or repaired something before
dying. We can count these losses from a full game without having
to infer when the worker was born.

On 514 the count fell from 81 to two and on 518 from 95 to
one. Together these two changes account for 173 of the 176
fewer losses before delivery. On the ten maps held back from
development the count rose from 43 to 57. The distinction
matters for interpreting the overall survival result.

* **514** survived the time limit after losing at 132:54
  in the control. At 132:30 the changed town had 132 workers
  and 22 soldiers. At 150 it had reached Middle, with 112
  workers and eight soldiers against 61.
* **518** lost 272 fewer land workers but 67 more soldiers.
  Its army fell from 17 to six. The opponent's strength
  fell from 2,465,430 to 201,329.
* **509** won in 113:45 instead of 98:54. At the common
  sample of 98:30 it was 4.4 seconds short of Dark.
* **517** lost 26 more land citizens and 18 more boats.
  Both versions reached Dark. Its surviving army fell
  from 22 to five.

Across the fifteen games that reached Bronze, the median
paired change was 26 seconds later. Bronze came earlier
on six maps, later on eight and at the same time on one.
Of the thirteen pairs where both reached Dark, nine were
faster and the median change was 153 seconds earlier.

### Where the income went

The [matched purchase logs](results/classic_workforce_forest_low_paid.csv)
use the last complete `cp spend` interval before the common
sample. Both seats being compared have exactly the same report
times. The interval can end up to 27.2 seconds before the
sample. The citizen order counts include receipts through the
sample. The [complete hiring histories](results/classic_workforce_forest_low_labor.csv)
also check every reported target through the actual end.

| Original sixteen | Control | Split |
| --- | ---: | ---: |
| Citizen orders | 3,438 | 3,050 |
| Orders leaving less than 30 food | 1,149 | 1,134 |
| Paid for citizens | 167,340 | 149,110 |
| Paid for soldiers | 278,643 | 296,324 |
| Paid for buildings | 277,246 | 268,101 |
| Paid in the epoch category | 349,248 | 340,536 |
| All recorded payments | 1,099,292 | 1,080,781 |
| Food in stock | 168,210 | 225,573 |
| Wood in stock | 122,551 | 154,988 |

Deliveries rose by 85,611, including 37,993 wood. Net wood
use rose by 6,051. That measure uses opening stock plus
credited income minus closing stock and includes refunds
in the income. Most of the extra wood stayed in stock.
Soldier purchases rose by almost as much as citizen
purchases fell. The [payment categories](../../crates/ee_sim/src/cp/player_ops.rs)
and the loss values measure different things. Pricing
units lost at replacement cost, the town lost 32,350 less
in citizens and boats and 24,705 more in military units.

### The food shortfall on 517

Of the 18,363 missing food deliveries, 1,560 were fish.
The [fifteen-minute windows](results/classic_workforce_tree_food.csv)
show the gap opening well before the late deaths. At minute
75 the control had 50 completed farms, all staffed, and
eight unfinished plots. The changed town had 32 completed,
also all staffed, and seven unfinished. It had 67 cutters,
1,810 wood and just 514 food. The control had 39 cutters,
105 wood and 2,164 food. From minutes 75 to 90, land food
deliveries fell from 9,064 to 4,050.

The end-of-step report at 70:00.389 marked all seven
unfinished sites unsafe. At 70:02.441 the planner reported
`granary=unfinished`. Four unfinished plots can hold up
another Granary even when none of the old ones is safe
to finish. That is a separate question from having too few
citizens. From [minute 110](CLASSIC_FIRST_DELIVERY.md#a-change-of-work-sites)
the changed town also lost 25 recruits before they delivered.
Across the full game the count rose from five to 29.

### What the first orders tell us

The [receipts](results/classic_workforce_forest_low_trees.csv)
confirm all 7,346 redirects through the common cutoffs.
One citizen can be redirected more than once. Compare the
33 workers in the first affected batch of each game with
those same workers assigned to the original trees in
the controls. The [reader](../../tools/classic_ai/pilots/recovery/tree_choices.py)
checks the original target and the changed target, worker
and order time. Credit wood delivered after the order and
strictly before the next known accepted worker command.
The deposit can include an earlier load.

Within five minutes, ten of the original cutters returned
240 wood before reassignment. Eleven redirected cutters
returned 330. The whole town did less well in those
[opening windows](results/classic_workforce_tree_starts.csv).
Across the fifteen active maps, wood deliveries per
cutter-minute fell from 5.56 to 5.47 in the first five
minutes. Over the full observation periods the rate rose
from 6.15 to 6.39. Cutter time rose from 65,647 to
69,104 minutes. The evidence supports a longer-run
difference in what happened to these towns. It does
not establish that a new cutter gets home any faster.

## High rematch

On [the player's map](results/classic_workforce_split_high.csv)
the new seat reached Bronze 4:37 later and missed Dark
by the two-hour cutoff. Land losses fell from 71 to 62,
military deaths from 157 to 147 and the army grew from
21 to 36 against 109. Deliveries outside wood fell by
4,817, including 2,762 food. The
[wood receipts](results/classic_workforce_split_high_trees.csv)
show 682 more wood delivered but 1,297 less used.
[Citizen purchases](results/classic_workforce_split_high_labor.csv)
fell by eight. [Recorded spending](results/classic_workforce_split_high_paid.csv)
fell by 6,617. Keep this regression in view for the
next human playtest.

## Sixteen starts against job-based Classic

**Keep the existing wood orders.** The first four
[current-opponent games](results/classic_workforce_current_forest.csv)
were encouraging. All four had faster Bronze times and fewer
land and military losses. The other twelve reversed much of
the gain. Changing which tree a worker takes also changes
future fights. Neither group establishes a consistent return
on the extra search for a nearby tree.

| Measure | Control 16 | Split 16 | Control 524–535 | Split 524–535 |
| --- | ---: | ---: | ---: | ---: |
| Wins / losses / time limits | 2 / 1 / 13 | 2 / 1 / 13 | 1 / 1 / 10 | 1 / 1 / 10 |
| Bronze / Dark / Middle or later at cutoff | 15 / 13 / 11 | 14 / 14 / 9 | 11 / 9 / 7 | 10 / 10 / 5 |
| Land losses | 1,259 | 1,457 | 1,013 | 1,269 |
| Combat deaths on land | 952 | 1,124 | 808 | 1,037 |
| Died before a first delivery | 135 | 154 | 122 | 143 |
| Boats lost | 198 | 125 | 143 | 119 |
| Military lost | 2,850 | 2,772 | 2,072 | 2,145 |
| Buildings lost | 967 | 857 | 800 | 736 |
| Army left | 732 | 789 | 416 | 337 |
| Opposing army left | 960 | 1,013 | 821 | 949 |
| Food delivered | 606,711 | 577,606 | 415,482 | 382,868 |
| Wood delivered | 450,377 | 436,931 | 332,780 | 296,747 |
| All deliveries except wood | 1,061,147 | 1,034,767 | 728,840 | 686,206 |
| Military exchange | +6,665 | +4,580 | +8,910 | −380 |
| Value of surviving assets | 369,257 | 359,028 | 242,193 | 220,960 |
| Assets plus stock | 814,333 | 747,329 | 568,568 | 452,896 |

Nine maps lost fewer land workers, six lost more and 524
ended in Stone with identical ticks. The largest swings
matter in both directions. Against the original opponent
two towns accounted for nearly all the improvement before
first delivery. Here 532 and 534 accounted for 277 extra
land losses and 25 more deaths before a first deposit.
The other fourteen saved 79 land workers. The deposit
balance after losses relative to the opponent improved
by 7,335 over sixteen, driven by a gain of 101,831 on the
first four and a decline of 94,496 on the other twelve.

* On 532 Bronze was 7:37 later and food fell by 20,453.
  The army went from 103 against 50 to seven against 65.
* On 534 Bronze was 26:47 later. Food rose by 3,775 but
  the AI ended without soldiers against 101 enemies.
* On 535 both towns ran out of land workers. The control
  reached Bronze while the trial remained in Copper.
* On 521 and 533 the wins came 154 and 276 seconds sooner.
  Of the 14 pairs where both reached Bronze, ten got
  there earlier. The median change was 79 seconds earlier.
  The median change to Dark across 13 pairs was 143
  seconds earlier.

[The orders](results/classic_workforce_current_forest_trees.csv)
show 8,120 accepted redirects. The first changed batches
involved 43 workers. In each version only six made a wood
delivery before the next order within five minutes.
They returned 120 wood in the control and 135 in the trial.
The [first five minutes](results/classic_workforce_tree_starts.csv)
across each affected town gave 6.30 wood per cutter-minute
in the controls and 6.26 in the trials. Over the full games
the rates were 6.61 and 6.60. Net wood use rose by 4,424.
The expected improvement in wood productivity did not
repeat, even before most of the later casualties.

The [hiring check](results/classic_workforce_current_forest_labor.csv)
verified the original workforce targets. The
[matched spending](results/classic_workforce_current_forest_paid.csv)
shows 3,130 versus 3,202 citizen purchases at common cutoffs.
Recorded payments for citizens rose by 4,220 and payments
for soldiers by 14,338. Across all categories spending rose
by 7,074. Stock alone understates spending on the army.

## Opening more fields when a ring is unsafe

The [next trial](CLASSIC_SUPPLY_TESTS.md#extra-fields-when-the-last-ring-is-unsafe)
starts with the wood change and the original Low opponent.
Seven of the sixteen towns sometimes reported an unfinished
ring, no open plot, and at least 1,000 wood. We took the
three longest runs of those reports. On 512 the longest
spanned 8½ minutes, on 518 it spanned 4½, and on 517 it
spanned 2½. These are selected cases with a known problem.

The [additional rule](../../tools/classic_ai/pilots/recovery/spareplots.patch)
uses the ordinary land planner's check for a food shortage,
at least ten spare workers, full safe fields, and no Granary
already queued, under construction or on cooldown. It allows a
[backup near home](../../tools/classic_ai/pilots/recovery/clearplots.patch)
with three or more plots when there is surplus wood and none
of four to eleven unfinished fields are safe to finish.
[Tests](../../tools/classic_ai/pilots/recovery/spareplots_tests.lua)
cover the limits and the second check for reopened plots
or vacancies before construction.

Each town asked once. In [the next fifteen minutes](results/classic_workforce_spareplots_food.csv)
all three delivered more food from land. Start the interval
at the half-minute sample just before the request.

| Map | Request | New plots | Staffed at end, before → after | Land food | Fish | Land losses | Boat losses | Soldiers lost |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 512 | 109:21 | 3 | 24 → 27 | +277 | 0 | 0 | 0 | +6 |
| 517 | 71:45 | 5 | 27 → 31 | +707 | +120 | −2 | −3 | −6 |
| 518 | 106:01 | 5 | 47 → 52 | +611 | 0 | +2 | 0 | −4 |

At 75–90 on 517, the original interval of interest, food
from land rose from 4,050 to 4,997. That closes 947 of the
5,014 gap to the original town before changing the wood orders.
Land losses fell from seven to six. The rest of the drop
from 13 to six citizen losses came from fishing boats.
This window overlaps the one above.

The three [new drop sites](results/classic_workforce_spareplots-sites.csv)
took 840, 2,025 and 1,935 food respectively before the cutoff.
These are deliveries at those buildings. Some of that food
could have reached a different drop site without the change.
The [full pairs](results/classic_workforce_spareplots.csv) measure
the change across the town. All six games hit the time limit.
[Hiring](results/classic_workforce_spareplots_labor.csv) still used
the ordinary job count and twelve spares.

| Three selected starts | Split | Split with backup |
| --- | ---: | ---: |
| Food delivered including fish | 101,104 | 114,890 |
| All deliveries except wood | 179,200 | 197,789 |
| Land losses | 271 | 195 |
| Land combat losses | 199 | 133 |
| Lost before a first delivery | 31 | 4 |
| Boats lost | 52 | 29 |
| Soldiers lost | 614 | 579 |
| Buildings lost | 165 | 127 |
| Own army left / enemy army left | 26 / 203 | 72 / 245 |
| Military exchange | −225 | −3,575 |
| Reached Middle | 1 | 2 |

The change recovered 11,746 of the 18,363 missing food
deliveries on 517. At 150 minutes the town still had 21,838
food, 1,359 gold and 1,766 iron. It lost its last soldiers
and ended with none against 83. On 512 the army went from
15 to 46 against four. On 518 it went from six to 26
against 158. The extra fields helped food production on
each map. All three military exchanges worsened.


## Separating extra fields from the wood rule

The [next ten pairs](CLASSIC_RESERVE_TESTS.md#extra-fields)
start from Prehistoric. We selected the longest periods of
blocked field requests in the existing logs. The selection
favors towns that have a problem this rule can address. Six
maps appear only once. Two appear under both wood policies.
These are diagnostic comparisons.

| Candidate and control | Seeds | Change in food with fish | Change in deliveries excluding wood | Land deaths | Soldiers lost | Buildings lost | Final army |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [Current vs current](results/classic_workforce_baseplots.csv) | 520, 525, 531, 534 | −3,072 | −1,869 | −8 | −80 | −2 | +36 |
| [Same with the tree change](results/classic_workforce_selfplots.csv) | 525, 527, 531 | +4,308 | +3,424 | −8 | −36 | −4 | −8 |
| [Current vs earlier Classic](results/classic_workforce_aloneplots.csv) | 511, 514, 518 | −1,325 | −3,509 | −176 | +96 | −23 | −15 |

Each row changes only the backup Granary rule in the test
seat. Negative deaths mean fewer losses. See the placement and hiring records for
[current sites](results/classic_workforce_baseplots-sites.csv) and
[orders](results/classic_workforce_baseplots_labor.csv),
[split sites](results/classic_workforce_selfplots-sites.csv) and
[orders](results/classic_workforce_selfplots_labor.csv), and the
[sites](results/classic_workforce_aloneplots-sites.csv) and
[orders](results/classic_workforce_aloneplots_labor.csv) against the earlier opponent.

On the four current maps, the [ten-minute windows](results/classic_workforce_freshplots_food.csv)
begin at the half-minute boundary immediately before or at
the first backup request. At the end of those windows Classic
staffed 5, 5, 10 and 0 extra fields. Over those ten minutes
land food changed by −30, +15, +229 and +351. Towns took time
to build and staff the new fields. The extra 565 food across
all four games is small. All four reached Middle with either
rule and played to 150 minutes. The entire improvement in
final army came from 520, up 57 soldiers. That town ended
4,290 food behind its control. In contrast, with the tree
change active, extra fields improved total food on all three
starts and 527 reached Middle.

On 511 the initial ten minutes brought 315 more land food
and four fewer recorded citizen losses. The full game missed Bronze and
lost 112 more soldiers. On 514 Classic requested a backup
twice and failed to place one. The cooldown changed the
recorded reason for waiting. All 9,345 ticks still matched
the defeat at 132:54. On 518 losses before the first
delivery fell from 95 to four. Combat losses among all land
workers fell from 284 to 105. The army left fell from 17
to one.

A blocked field can be a real production problem, especially
after a change in how woodcutters work. Keep the extra site
as an experiment. The four current maps alone give little
evidence of a lasting food gain. The [defender tests](CLASSIC_RESERVE_DEFENSE.md)
take the food-rich town on 517 as a separate problem.
