# How many citizens can Classic put to work?

## Why the old rule kept buying

The [third playtest rematch](CLASSIC_SINCE_GAME3.md) with the
shipped scripts had a population cap of 540 and
`citizen_k=450`. In `ab0824fb50` the
[unit manager](../data/ai/classic_lua/units.lua) started the
target at 45% of the cap. It could raise that number to fit the
untapped resource sites, up to the personality ceiling, 70% for
Balanced. Even if it lost every field and mine, the target was
still 243 workers. Its worker count includes fishing boats.

At minute 81 there were 114 citizens on land. At 109 there
were 171. In between, the town [ordered 75](classic_workforce_cost.csv)
at 50 food each, consuming 3,750 food. That is gross spending
on accepted orders. It covers growth and replacements. Sixty-two
purchases left less than 30 food. In seven steps eight subsequent
training orders failed the affordability check. Other costs can
also cause a refusal.

At 104:13.187 the town received 15 food and had 60. At
104:13.415 it paid for citizen tech 1074, leaving 10 food,
7,126 wood and 30 iron. The very next command failed to train a
Short Sword, tech 4023. It costs 30 food and 30 iron. The town
had enough of both before buying the citizen.

The [16 shipped Low seats](classic_workforce_old.csv)
ordered 4,994 citizens. Of those, 1,551 were in orders that
left less than 30 food. On 879 of 2,233 planning reports the
AI had at least 400 wood and at least ten more woodcutters
than requested. These reports run roughly once a minute. The
thresholds describe the observations.

There is a second use of the population cap. Every 30 seconds
the [army manager](../data/ai/classic_lua/army.lua) compares
citizens, fishing boats and outstanding worker requests with
the population share. On 507, 508, 510, 516 and 519 it issued
44 accepted delete commands for 46 workers. All 44 were
followed in the same step by a population count more than
50 below the cap. On 508 at 94:39.368 the removed unit was
cutting wood. The population immediately afterwards was
287 of 540.

The counts use the whole games and one test seat per map.
The [reader](../tools/classic_ai/pilots/recovery/labor.py)
pairs each announcement with the actual deletion command.
A citizen order is an accepted queue addition. Cancels and
unpaid requests removed by the AI are reported separately.

## How big is a useful spare crew?

The [workload report](classic_workforce_load.csv) pools time
from the 16 Low controls. Fifteen seats were still playing at
minute 80. In [the simulator trace](../crates/ee_sim/src/ai/next_trace.rs),
a building or repair goal counts while the worker is on the
way to the site too. The table shows the median and 90th
percentile across those checks. Wood crews come from the
economy samples every 30 game seconds.

| Game minutes | Building or repairing, median / p90 | Cutting wood, median / p90 | Wood gathered / min | Net use / min | Wood per cutter-minute |
| --- | ---: | ---: | ---: | ---: | ---: |
| 0–20 | 0 / 1 | 6 / 9 | 32.88 | 27.31 | 5.83 |
| 20–50 | 1 / 2 | 13 / 20 | 93.61 | 101.62 | 7.00 |
| 50–80 | 2 / 7 | 24 / 71 | 210.39 | 185.54 | 6.06 |
| 80–120 | 2 / 8 | 82 / 123 | 465.46 | 190.47 | 6.12 |
| 120–150 | 1 / 7 | 103 / 137 | 628.14 | 176.41 | 6.33 |

The [reader](../tools/classic_ai/pilots/recovery/workload.py)
estimates net use as collection less the change in inventory.
Refunds and other stock changes can affect it. It weights
production by the observed game time and estimates cutter
time from the average of the two endpoints of each interval.
An interval belongs to the band where it starts.

At the 80–120 average, 32 woodcutters would have covered net
use. The High control had a median of 81, gathered 453 wood
a minute, and used about 110. A fixed crew of 15 could struggle
to fund construction. Counting every worker sent to a tree
can turn a temporary shortage into permanent growth.

The first reserve to test was **12 people**. That leaves four
for replacements even with eight building or repairing. They
can gather in between projects. This is a headcount allowance.
There is no dedicated group ordered to stand idle. Large
repairs still need other workers.

## What the pilots change

On ordinary land games using the demand planner, count each
active patch with resources remaining up to the mining limit
(six here). Use the full limit if the route from town is
open. When a patch is threatened, count only the occupied
places, up to the same limit. Count one worker for a finished
safe or occupied farm, and up to 12 nearby huntable animals.
Boats are included on both sides of the comparison. A lost
fishing boat does not by itself call for a new land worker.
The original worker share serves as a ceiling in these trials.

* `jobcrew` uses 12 spares and the planner's 15 wood slots
  when a forest or crew is known. `jobhalf` uses six spares.
* `jobtrim` also subtracts citizens already in production
  before dropping excess unpaid requests from the queue and
  its cost ledger. `jobtrim24` doubles the spare crew.
* `jobwood` includes wood jobs during the opening and counts
  the crew above 15 while wood is below the personality's
  surplus threshold of 1,000. `jobsteady` remembers the peak
  total in the current and previous two-minute blocks. The
  hiring allowance can last two to four minutes. Assignment
  still checks each destination.
* `jobfresh` and `freshsteady` repeat the two wood rules with
  a private count of assigned gatherers. The first pass had
  filled the assignment cache too early. In the High rematch
  at 35:18.545, releasing three miners in the same step left
  the old count in that cache. The next assignment changed
  from gold mine 307 to gold mine 232. The corrected versions
  both kept the original Copper time of 47:38.565.

The earlier [High replay](classic_workforce_high.csv) from
minute 81 also tried holding citizen orders when at least
50 land workers were alive, at least ten more than wanted
were cutting wood and the stock could cover four Granaries.
`woodpause` held while that lasted, `bankcrew` released at
ten citizens' worth of food and `mealcrew` at two. The
[order counts](classic_workforce_high_labor.csv) show how
different this is from a limit on the number of jobs.
`mealcrew` bought 83 citizens against 75 in the control,
but only nine of those orders left less than 30 food against
62 in the control.

The [minute-110 saves](classic_workforce_guards.csv) on 506
and 511 use the earlier Granary control from the builder
experiments. On 506, [cutting orders](classic_workforce_guards_labor.csv)
from 279 to 65 with `jobtrim` cost 7,125 food deliveries.
On 511, the same policy placed zero new orders, saved 30
land citizens and gained 1,902 total deliveries. On 506
[allowing a larger wood crew](classic_workforce_wood506.csv)
raised [orders](classic_workforce_wood506_labor.csv) to 107.
An inherited surplus can hide the cost of a slow opening.

## From Prehistoric on High

Same seed, same civilizations, same first player as the
[script comparison](CLASSIC_SINCE_GAME3.md). Each row is a
separate start. “Other” covers delivered food, gold, stone
and iron. Orders cover the full game, including units still
queued at the end. Deaths in this table exclude boats.

| Challenger | Bronze | Citizen orders | Land deaths | Wood delivered | Other delivered | Army left |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [Control](classic_since3_high.csv) | 81:16 | [233](classic_workforce_original_high_labor.csv) | 88 | 23,589 | 35,141 | 5 |
| [`jobtrim`](classic_workforce_jobtrim_high.csv) | 93:10 | [143](classic_workforce_jobtrim_high_labor.csv) | 89 | 10,515 | 29,423 | 5 |
| [`jobtrim24`](classic_workforce_jobtrim24_high.csv) | 91:24 | [128](classic_workforce_jobtrim24_high_labor.csv) | 47 | 17,235 | 36,448 | 21 |
| [`jobwood`](classic_workforce_jobwood_high.csv) | Missed | [170](classic_workforce_jobwood_high_labor.csv) | 69 | 18,310 | 32,518 | 33 |
| [`jobfresh`](classic_workforce_jobfresh_high.csv) | 80:28 | [194](classic_workforce_jobfresh_high_labor.csv) | 123 | 14,354 | 33,341 | 2 |
| [`freshsteady`](classic_workforce_freshsteady_high.csv) | 81:14 | [177](classic_workforce_freshsteady_high_labor.csv) | 118 | 15,669 | 31,651 | 3 |

The first changed order with `jobtrim` was already at
00:31.250. It started seven citizens where the control started
ten before the opening forest was known. With `jobfresh`
the first changed order came at 48:45.530 and with
`freshsteady` at 78:42.623. A nearly identical Bronze
time still left an exposed town later on.

## Four Low starts

The small panel uses 506 and 508 for high throughput, 511
and 517 for pressure. Only one side changes. Each pair ends
at its last common sample. The [first job cap](classic_workforce_jobtrim_low.csv)
lost on 511 at 134:57, reached Dark on 517 where the control
stayed in Copper and cost more than 24,000 food on 506.
The [order audit](classic_workforce_jobtrim_low_labor.csv)
counts unpaid requests dropped separately from accepted orders.

| Change from control | [`jobfresh`](classic_workforce_jobfresh_low.csv) | [`freshsteady`](classic_workforce_freshsteady_low.csv) |
| --- | ---: | ---: |
| Lost land citizens | −304 | −174 |
| Lost boats | −36 | −10 |
| Military deaths | +8 | −69 |
| Military exchange | −7,150 | −4,270 |
| Wood deliveries | −46,992 | −42,787 |
| Wood in stock | −45,794 | −28,456 |
| Other deliveries | +7,232 | −56,170 |
| Food deliveries | −687 | −46,222 |

Both reached Bronze on 517 and missed on 511. On 511 the
[immediate policy](classic_workforce_jobfresh_low_labor.csv)
lost at 140:39. The [remembered peak](classic_workforce_freshsteady_low_labor.csv)
survived to the time limit but reached Middle on neither 506
nor 508. The control reached Middle on both. The earlier
finish on 511 means the two columns cover different amounts
of time. A large reduction in wood can be harmless when it
comes out of inventory. A fall in food, a weaker army or a
lost town needs investigation even if the aggregate is good.

On 511 at 33:00.386 the control had 42 land workers and nine
boats. Its demand calculation allowed 750 food for 15 more
citizens. `jobfresh` counted 25 patch jobs, 15 wood jobs
and 12 spares. With ten openings, the allowance fell to 500.
At 33:15.742 the first changed order was a gatherer stop.
The spending policy can change assignments before a single
citizen order is skipped.

## Making room for the army

With the demand planner enabled, [the army](../data/ai/classic_lua/army.lua)
now waits until population is full before deleting a worker
for space. The [regression test](../tools/classic_ai/defense_tests.lua)
puts the same six workers into a ten-slot town with nine and
then ten slots occupied.

[On 508](classic_workforce_armyspace_low.csv) this change
alone [removed all 11 deletion commands](classic_workforce_armyspace_low_labor.csv)
for 12 workers. Bronze was unchanged. The town lost 14 fewer
land citizens, eight fewer boats and 20 fewer military units
and had 15 more military units at the end. Military exchange
fell by 785. This is one example of the direct correction.
The combat results on a single map do not establish a general
win rate.

See [the reproduction steps](CLASSIC_SUPPLY_TESTS.md#measuring-job-based-hiring)
for the controls, script changes, checkpoints and score files.
