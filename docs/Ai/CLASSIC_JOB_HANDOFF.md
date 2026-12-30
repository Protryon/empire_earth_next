# When a gatherer changes jobs

## Correction and test plan

A food shortage can make Classic stop an iron miner, then choose
another worker for the mine in the same update. Before `0234ee6795`,
[the rebalancer](../../data/ai/classic_lua/econ.lua) marked a worker
idle without checking the stop receipt. If the stop succeeded after a
count of occupied places, that count could still include the miner.
A later accepted gather order could correct the count, too late for
a worker already looking for an opening. The old approach could also
leave the prior trip in the response to danger at a field or a tree.

The rebalancer now uses the existing worker recall routine. It waits
for acceptance of exactly one stop before releasing a job and retiring
its trip, invalidating the worker record and putting the worker on
the idle list. A refusal ends that search for surplus workers so it
cannot keep picking the same worker. A completed builder uses the same
rule. Only an accepted release counts for the miner-to-wood trace.

[The worker test](../../tools/classic_ai/crew_orders_tests.lua) checks
a refusal, a success code with nobody stopped and a single accepted
stop. Read the crew count before the stop and check it immediately
afterwards, then again when the worker starts another job. Check the
other miner and the trace too. The old behavior fails this test.
The scripts at `26051d4499` keep the same worker and spending targets.

## Fresh game check

Compare with `cd72942ed4`, the paid working crew release. Use the
[release protocol](CLASSIC_ROLL_PROTOCOL.md) on 53801–53824. For
each map play the previous version against itself, then change
each seat separately against the previous version. Start in
Prehistoric on Small Continental with random civilizations, Medium
difficulty, Standard rules, 600 population per player, twelve Low
starts and twelve High. Keep the PGO simulator, game data and
permissions fixed. Stop on a result or at 300 game minutes.

The primary check is agreement between the accepted order, occupancy,
worker record and next placement. An accurate count can change the
distribution of labor. Check whether releasing places immediately
causes repeated stops and orders for the same site, particularly
before a delivery. Compare stops and repeated orders from Copper
through the last common sample. Report the number of affected seats
and check five and twenty minutes from the first differing command.
Check for stalls and callback failures.

Report food, metals, staffed fields, workers, army and citizen combat
deaths at 90 and 120 minutes where available and the common endpoint.
Keep production separate from growth in stores and actual payments.
Check raw military exchange and military exchange relative to production.
For each map compare the mean win margin of the two changed seats
to the mirror, scoring wins +1, losses −1 and open games zero.
Keep the median, weaker quarter and effect of omitting one map.
Treat these games as a check for side effects. A better count remains
useful even if the resulting orders need adjustment.

Development games on 53101–53116, the restricted Game 6 start and
other three-player checks are separate. Changes to which workers
to move or which jobs to buy need their own evaluation.

## Farm and hiring alternatives

Use the [development duels](results/classic_pace_handoff_dev.csv)
to distinguish the first change of work from the later fighting.
For the first two policies use 53101–53116. The others use 53101–53108.
The first granary release is the fixed opponent. Substitute Classic in
seat two on odd seeds and seat one on even seeds, always against the
same opponent as the unchanged working crew version. Each pair runs
from Prehistoric to the earlier last sample through 120 minutes.
One game, 53107, ends before the time limit in both arms.
All seven policies below were tested separately.

* **Protect** leaves a farmer gathering on a field when the resource
  review would have interrupted that job. Stop looking for surplus
  food workers on that pass. **Low** does this only below 1,000 food.
* **Cutter** offers the closest excess cutter within twelve tiles to
  an available finished field, below 500 food with more than 20
  cutters. Check the route and limit the switch to one per pass.
* **Near** checks up to twelve idle workers to find the closest safe
  approach to an available field. Only remove a worker from the idle
  list on acceptance.
* **Hire** offers one citizen at an idle center while others are
  training. Require ordinary hiring, room for the worker, fewer than
  ten paid trainees and more openings than the spare allowance after
  counting those trainees.
* **Plan** protects the existing food crew and open fields up to
  calculated capacity during a food shortage. Use unallocated labor
  before drawing on stone and wood. Leave at least three stone and
  twelve wood places if already planned.
* **Count** applies only the stop correction above.

The first table gives median changes **twenty game minutes after the
first differing order**, among changed games. The income window starts
at the last identical sample before the change. Both sides are sampled
at the same time. The second table uses totals across **all** pairs
at their common endpoints. Positive deaths mean more citizens killed
in combat. The last column subtracts positive stock growth per resource
up to the amount collected. It cannot credit unused wood as spending.

| Policy | Changed / played | Land workers | Staffed fields | Food delivered | Army |
| --- | ---: | ---: | ---: | ---: | ---: |
| Protect | 11 / 16 | +1 | +5 | +545 | −3 |
| Low | 8 / 16 | +6.5 | +6.5 | +275.5 | −3 |
| Cutter | 7 / 8 | +7 | −2 | +5 | −12 |
| Near | 8 / 8 | +5 | +3.5 | +401 | −6.5 |
| Hire | 6 / 8 | +9 | +5.5 | +89.5 | −2 |
| Plan | 4 / 8 | +3 | +3 | +126 | −5.5 |
| Count | 6 / 8 | −0.5 | +3 | +122.5 | −16.5 |

| Policy | Land workers | Food | Army | Deaths | Deposits less stock growth |
| --- | ---: | ---: | ---: | ---: | ---: |
| Protect | −3.1% | +2.0% | −3.6% | +3.6% | −0.8% |
| Low | −4.0% | +0.7% | −8.5% | +5.2% | +0.5% |
| Cutter | −11.3% | −2.9% | +8.9% | +23.0% | +3.5% |
| Near | −6.6% | −1.1% | +13.1% | +12.2% | −2.0% |
| Hire | −12.3% | −1.9% | +14.3% | +2.9% | +3.3% |
| Plan | −8.5% | 0.0% | +15.0% | +8.1% | −0.3% |
| Count | −9.8% | −3.6% | +32.2% | +35.9% | +1.9% |

The short-term gain in hiring was real in these games. All six changed
towns had more land workers at twenty minutes. Five of the six had fewer
at the end. Protecting farmers helped food deliveries in nine of eleven
changed games within two minutes. By the common endpoint that split
was seven to four. A collapsed defense could cost a town its farmers
regardless of its earlier assignments. Use these screens to choose
what to investigate, without attributing all later deaths to farm work.

### Restricted Game 6 start

Use the [same Blue seat](CLASSIC_GAME_6_REMATCH.md) with two fixed
opponents and restricted information. All three versions paid for
Irrigation at the same time. The [replays](results/classic_pace_handoff_pressure.csv)
below are separate from the duels. The correction here uses
`0234ee6795`. The final miner trace edit changed no measured result in
the eight development duels.

| At 150 minutes | Land workers | Staffed | Army | Citizen deaths | Food | Gold | Iron | Wood stock | Deposits less growth |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Working crew | 179 | 76 | 184 | 73 | 71,607 | 23,839 | 30,162 | 10,881 | 147,147 |
| Low | 173 | 66 | 104 | 66 | 71,883 | 23,288 | 29,422 | 13,200 | 144,432 |
| Count | 195 | 78 | 302 | 50 | 77,930 | 23,974 | 30,231 | 20,502 | 142,314 |

Low had 184 land workers against 152 at 75 minutes. By minute 150
it had spent 59,030 on military training against 49,186 for the
unchanged town. It was still in Imperial while the unchanged town
had reached Industrial. The correction ended in Industrial with 177
military losses against 272. The [epoch numbers](../../data/db/epochs.yaml)
start at zero for Prehistoric. Both the extra force and the amount
left unused in stock are worth checking on more maps.

## Why hiring waited

The [training log](CLASSIC_SUPPLY.md#why-did-a-town-with-food-leave-jobs-open)
and reader are included for future playtests. Replaying the eight
development duels on the corrected scripts with and without the
minute log produced no differing commands. The report records only
one decision per minute. It cannot count all hires or identify the
cause of an entire minute without a payment.

Of [505 samples](results/classic_pace_handoff_hiring.csv), 87 showed a
gap larger than twelve after subtracting land workers at the census
and already paid trainees. The census and worker decisions can be
a fraction of a second apart. In those 87 checks, five paid a worker,
23 lacked food at that check, 22 protected food for an advance, one
protected mining, and one had no idle site. Six had other trainees
in progress without a new offer. The remaining 29 had ordinary hiring
disabled and a home alert. Twenty of those 29 came from 53103 alone.
Median food during those 29 checks was 6,852. Giving a town another
production site would rarely resolve these shortages.

## Results on fresh maps

All [72 games](results/classic_pace_handoff_games.csv) completed
without a callback error or setup discrepancy. The correction changed
orders in 35 of 48 seats. Both versions paid for Irrigation in every
seat reaching Copper (46 of 46). The other two towns, 53805 and
53823 in seat one, fell before Copper. The training log also left
the restricted Blue replay unchanged through 150 minutes.

### Did a new job stick?

Count [orders](results/classic_pace_handoff_stops.csv) from the first
Copper sample to each pair's earlier last sample. The
[order reader](../../tools/classic_ai/pilots/recovery/job_reassignments.py)
checks the sum of deposits against the release score for every seat.
A rapid repeat means the same worker got another order for the same
target within twelve seconds of the last one, immediately after a stop
in the same tick, without an intervening deposit. This identifies
avoidable orders to investigate. It cannot tell how much the worker
would have delivered.

| Orders across 48 seats | Previous | Corrected |
| --- | ---: | ---: |
| Gather by one worker | 78,936 | 73,701 |
| Stop followed by gather in the same tick | 29,835 | 27,139 |
| Back to the same target | 17,880 | 15,091 |
| Rapid repeat | 14,565 | 11,860 |
| Fourth and later repeat in a run | 5,368 | 4,004 |

Rapid repeats fell in 18 seats, rose in 17 and held in 13. The median
change was zero. A few long runs explain much of the aggregate fall.
Check woodcutters separately before crediting the correction for the
lower total.

The [first changed command](results/classic_pace_handoff_windows.csv)
gives a common starting point with matching censuses just before the
change. Take the first sample at or after the requested interval.
Each cell gives the average difference followed by the median.

| Minutes later | Pairs | Land workers | Staffed farms | Army | Food collected | Metals collected |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 5 | 35 | +0.6 / +1 | −0.6 / 0 | −1.1 / −1 | −6 / −15 | +7 / 0 |
| 20 | 33 | +0.1 / −2 | −0.6 / −1 | +2.3 / +3 | −64 / −37 | −32 / +38 |

### Towns and fighting

The [censuses](results/classic_pace_handoff_towns.csv) include
unchanged seats. Compare aggregate totals within the pairs that
reach each time. The shared endpoint is the earlier last sample
for each pair, including early defeats. Citizen losses count workers
killed by the opponent on land. A missing fields line means no granary
or farm, as specified by the [logger](../../crates/ee_game/src/game_log.rs).

| Time | Pairs | Land workers | Staffed | Army | Citizen deaths | Food | Iron | Gold |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 90 | 48 | −0.7% | −2.5% | −4.7% | +0.7% | −1.7% | −0.5% | −1.3% |
| 120 | 38 | −3.5% | −3.1% | −4.0% | +6.4% | −2.0% | +0.1% | −2.6% |
| Shared | 48 | +4.4% | +2.2% | −1.0% | −8.0% | −2.1% | +1.0% | −1.5% |

At the shared endpoint the [seat scores](results/classic_pace_handoff_effects.csv)
give a mean change in raw military exchange of +127 and a map median
of −158. Adjusting for production after stock growth gives −1,019
and −103. The [map summaries](results/classic_pace_handoff_summary.csv)
use equal weights for the two seats. Ignore percentage changes for
exchange because a signed balance can pass through zero.

Deposits less growth in stores rose 0.3%. This measure subtracts
positive stock growth in each resource up to the amount deposited.
Wood left over fell by 524 per seat. The [payments](results/classic_pace_handoff_payments.csv)
averaged 118,531 against 118,609. The town table uses the simulation's
collection totals. On 53804 seat one, robotic farms added 5,336 food
in the previous game and 3,136 in the corrected game beyond the
worker deposits used for the release scores. All other totals matched.

### Decision

The [results](results/classic_pace_handoff_outcomes.csv) through
300 minutes were **19 wins, 20 losses and nine unresolved** against
the earlier scripts. The mirror gave 22 wins, 22 losses and four
unresolved seat results. Three maps improved, three declined and
18 tied. The mean margin was −0.021, median zero, bottom six −0.333,
and the range after omitting one map was −0.043 to +0.022. The
two-sided sign test gives 1.0. On 53822 seat two the corrected town
had no land workers or buildings for the last 95 minutes. The game
stayed unresolved.

On 53814 seat one, a win became a loss. At minute 75 the corrected
town had 46 troops against the previous 28 and 51 staffed farms
against 44. By minute 90 it had six gold workers left, down from 18.
The previous town retained 30. Pressure shut down the other mines.
The corrected town requested Dark at 79.6 minutes, spent another
3,795 gold on soldiers by minute 130 and never paid for Dark.
Rapid repeats fell from 914 to 466. Omitting this map changes the
mean army difference from −1.0% to +9.2% and the adjusted exchange
from −1,019 to +39. Keep the loss in the result. It gives a test case
for military purchases when a mine becomes unsafe.

**Keep the assignment correction and hiring trace.** The order test
establishes why the correction is needed. These games leave overall
strength unresolved. Test repeated wood orders and purchases during
a gold shortage independently.
