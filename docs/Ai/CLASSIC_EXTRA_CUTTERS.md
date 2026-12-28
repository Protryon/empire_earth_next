# Extra cutters during a home attack

Classic counts a limited set of forest jobs when deciding how many
workers to train. A second pass assigns idle workers to any available
resource. In a rich town with busy or unsafe mines, the last choice
is often wood. The number already cutting can be several times the
target. On 3886 the first check found 67 cutters for a target of 15.

## Two pilots

Both started with the same four difficult positions from the broad
[volley comparison](results/classic_volley_scope.csv). These were
full Prehistoric starts with the same opening on both sides of each
pair. The first changed wood decisions came much later. Both trials
start at Bronze or later during a home alarm, with a surplus of wood
and the requested cutter count already filled. Neither changes an
existing job, the worker target, or spending.

* [Hold the fallback](../../tools/classic_ai/pilots/campaign/guardwood.patch)
  skips the extra trip. The worker can still take a different job.
* [Check the approach](../../tools/classic_ai/pilots/campaign/guardroom.patch)
  keeps the normal search and rejects an extra trip toward a visible
  land threat within nine tiles of the destination or straight route.
  A longer weapon keeps its normal margin. An escape in the opposite
  direction remains available. The segment is an estimate of the walk.

[Full results](results/classic_extra_cutter_pilots.csv) and
[matched windows](results/classic_extra_cutter_windows.csv) include
both sides. Each trial has a different intervention clock. Compare
within a row. A new decision is logged once per pass, so its count
is neither the number of people involved nor actual lost trips.

| First ten minutes | Idle workers per sample | Non-wood deliveries | Civilian combat deaths | Military exchange |
| --- | ---: | ---: | ---: | ---: |
| Hold the fallback | 0.81 → 6.93 | 29,017 → 29,868 | 44 → 61 | −2,445 → −2,355 |
| Check the approach | 1.24 → 1.78 | 25,975 → 26,903 | 69 → 58 | −4,300 → −4,630 |

Across the full games, the fallback hold averaged +17,538 in lead
without wood with a median of −65. On 3882 alone it gained 91,878.
It gained military exchange on all four but saved fewer civilians
on the median map. On 3885 both towns had zero land workers at the
last common sample. An unfinished game can still be a collapse.

The approach check averaged +12,255 in lead without wood, median
+14,751. Raw exchange gained 9,765 on average and 9,430 at the
median. Adjusting for both economies excluding stored wood gave
+9,252 and +9,771. Three games had fewer civilian deaths. A loss
on 3883 became a timeout with 92 land workers still alive at the
common clock.

## Sending new workers and protecting old ones

Twenty minutes after the first approach check, total civilian deaths
rose from 101 to 127. On 3886 alone, cutter deaths rose from 30 to
69. Of those 69, 63 had delivered at least once. Matching the ID to
a previous delivery or the first ID of an accepted order showed that
68 were already present when the test began. A missing delivery does
not establish that a worker was new. Longbows accounted for 21 deaths.
A change to idle assignments cannot by itself protect an active crew.

For reproduction apply the patches to `guardaim` in the [table
study](CLASSIC_TABLE_STARTS.md), using 3882, 3883, 3885 and 3886.
Run [wood_fallback.py](../../tools/classic_ai/pilots/recovery/wood_fallback.py)
on the run directory, a new output path and the paired results.
It verifies the ticks up to the first `wood.hold` and uses the
same end for both seats. Job columns sum observations every 30 game
seconds. Divide by observations for average headcount. Civilian
counts exclude off-map deaths and require an enemy killer. A worker
can change jobs during the interval. These are pilot results on a
discarded movement rule. The check needs a separate trial with the
current formation orders.

## Retest after changing the rider orders

The [same nine-tile margin](../../tools/classic_ai/pilots/campaign/tableroom.patch)
was also tested on `aeb969a57e` under the [table study](CLASSIC_TABLE_STARTS.md)
settings, seeds 3880–3887. The ordinary check already considers a
dangerous destination and the worker's route. This change widened it
for surplus assignments to wood during a home alarm.

Seven pairs reached the branch. In the [first ten
minutes](results/classic_extra_route_windows.csv) the candidate had
129 civilian deaths against 102, including 66 cutters against 35.
Every dead cutter in both arms had already delivered. Other deposits
rose by 1,401 in total but fell by 83 on the median map. At twenty
minutes civilian deaths were 215 against 195. This is weak evidence
for changing how a new cutter walks, and a reason to investigate
what happens to workers who are already gathering.

Across [eight common clocks](results/classic_extra_route.csv),
civilian deaths rose by 20.1 on average and 13.5 at the median.
Military exchange fell by 2,044 and 1,995 respectively. Adjusting
for economic strength excluding stored wood gave −1,347 and −493.
The lead excluding all wood changed by +1,331 and +8. Removing the
best map gave −1,327. A loss on 3885 became a timeout. On 3886
a timeout became a loss. The wider margin remains experimental.

## Extra trips during a raid

The economy can give a surplus citizen a wood job when all the
preferred jobs are full. On 3929 seat one with the
[larger archer quota](CLASSIC_BOW_VOTES.md), 49 of 69 citizens
lost between minutes 180 and 191 were woodcutters. Wood stocks
exceeded 15,000 while the town was losing its army. This is a
different problem from the [first ship alarm](CLASSIC_SHORE_WATCH.md).

Use the existing warning within ten tiles of a recent attack.
Apply it only to new jobs from Bronze on, with at least 1,250
wood and the desired cutter count already filled. Keep the
four starts and both sides of each [comparison](results/classic_inland_raid_jobs.csv).
Start from `704fb2105e` with `midvote`. Apply
[warstand](../../tools/classic_ai/pilots/campaign/warstand.patch)
to skip the trip or
[warquiet](../../tools/classic_ai/pilots/campaign/warquiet.patch)
to try a different stand first. Use the [sixteen-start schedule](CLASSIC_BOW_VOTES.md)
for resources and opponents. These are selected positions.

| Ten minutes from the first warning | Ordinary | Skip | Try a different stand |
| --- | ---: | ---: | ---: |
| Orders to the original tree, all citizens | 82 | 63 | 25 |
| Deaths among the same seven citizens | 2 | 2 | 1 |
| Their wood deposits | 135 | 135 | 120 |
| Their other deposits | 219 | 252 | 165 |
| All civilian combat deaths | 50 | 76 | 44 |
| Military exchange | +785 | −3,545 | −1,480 |

The [first seven](results/classic_inland_raid_crews.csv) are
the people actually assigned to the risky tree in the control
at the first warning on each start. The experimental log uses
the same `shore` field for this tree on land. A warning or an
alternative in that log records a search. Use the accepted
orders to measure actual trips. On 3929 seat one the first
three people survived in all cases. The rest of the town sent
far fewer workers to that patch.

Over [twenty minutes](results/classic_inland_raid_orders.csv)
the alternate stand saved four citizens and gained 2,575 in
raw exchange. It turned one loss into a timeout. At each pair's
last common sample it gained 29.8 workers on average, 27.5 at
the median. Civilian combat deaths also rose by 20.2 on average
and 4.5 at the median. Compare within each pair, as the
[exposure times](results/classic_inland_raid_contacts.csv)
differ when one side survives longer. Skipping cost 11.2
workers on average. The alternate stand merits a repeat on the
current purchasing policy.

### Repeat after reserving metal for artillery

Apply [midquiet](../../tools/classic_ai/pilots/campaign/midquiet.patch)
to `704fb2105e`. This version keeps its candidate list separate
from the normal search after a cutter dies. Repeat the four
starts against the same opponents. The
[first seven people](results/classic_inland_raid_repeat_crews.csv)
lost one citizen in ten minutes under normal orders and none
when trying the alternate stand. Their wood income was 180 either
way. The different purchase schedule changed the decision on two
maps. The [first 20 minutes](results/classic_inland_raid_repeat_orders.csv)
had 25 fewer civilian deaths, ten fewer enemy civilian deaths
and 2,845 less military exchange.

At the [common samples](results/classic_inland_raid_repeat.csv)
the median change in lead excluding wood was still +2,900.
The mean was −9,048. The change from a timeout to a loss on
3929 seat one cost 50,187 of that lead. All four lost
more citizens and had worse military exchange. Only three
[cutters died to ships](results/classic_inland_raid_repeat_contacts.csv)
in the trials, down from four. The wider risk on land warrants
keeping this out of the general job search.
