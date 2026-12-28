# How many citizens can Classic put to work?

The [ordinary land rule](#hiring-against-current-jobs) hires for
available jobs plus 12 citizens for building, repairs and
replacements. The [16 Low starts](#sixteen-low-starts) include
the four development maps. The [High rematch](#starting-from-pre)
starts with the player's map, civilizations and resource setting.

## Why the old rule kept buying

The [third playtest rematch](CLASSIC_SINCE_GAME3.md) with the
shipped scripts had a population cap of 540 and
`citizen_k=450`. In `ab0824fb50` the
[unit manager](../../data/ai/classic_lua/units.lua) started the
target at 45% of the cap. It could raise that number to fit the
untapped resource sites, up to the personality ceiling, 70% for
Balanced. Even if it lost every field and mine, the target was
still 243 workers. Its worker count includes fishing boats.

At minute 81 there were 114 citizens on land. At 109 there
were 171. In between, the town [ordered 75](results/classic_workforce_cost.csv)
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

The [16 shipped Low seats](results/classic_workforce_old.csv)
ordered 4,994 citizens. Of those, 1,551 were in orders that
left less than 30 food. On 879 of 2,233 planning reports the
AI had at least 400 wood and at least ten more woodcutters
than requested. These reports run roughly once a minute. The
thresholds describe the observations.

There is a second use of the population cap. Every 30 seconds
the [army manager](../../data/ai/classic_lua/army.lua) compares
citizens, fishing boats and outstanding worker requests with
the population share. On 507, 508, 510, 516 and 519 it issued
44 accepted delete commands for 46 workers. All 44 were
followed in the same step by a population count more than
50 below the cap. On 508 at 94:39.368 the removed unit was
cutting wood. The population immediately afterwards was
287 of 540.

The counts use the whole games and one test seat per map.
The [reader](../../tools/classic_ai/pilots/recovery/labor.py)
pairs each announcement with the actual deletion command.
A citizen order is an accepted queue addition. Cancels and
unpaid requests removed by the AI are reported separately.

## How big is a useful spare crew?

The [workload report](results/classic_workforce_load.csv) pools time
from the 16 Low controls. Fifteen seats were still playing at
minute 80. In [the simulator trace](../../crates/ee_sim/src/ai/next_trace.rs),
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

The [reader](../../tools/classic_ai/pilots/recovery/workload.py)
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

The earlier [High replay](results/classic_workforce_high.csv) from
minute 81 also tried holding citizen orders when at least
50 land workers were alive, at least ten more than wanted
were cutting wood and the stock could cover four Granaries.
`woodpause` held while that lasted, `bankcrew` released at
ten citizens' worth of food and `mealcrew` at two. The
[order counts](results/classic_workforce_high_labor.csv) show how
different this is from a limit on the number of jobs.
`mealcrew` bought 83 citizens against 75 in the control,
but only nine of those orders left less than 30 food against
62 in the control.

The [minute-110 saves](results/classic_workforce_guards.csv) on 506
and 511 use the earlier Granary control from the builder
experiments. On 506, [cutting orders](results/classic_workforce_guards_labor.csv)
from 279 to 65 with `jobtrim` cost 7,125 food deliveries.
On 511, the same policy placed zero new orders, saved 30
land citizens and gained 1,902 total deliveries. On 506
[allowing a larger wood crew](results/classic_workforce_wood506.csv)
raised [orders](results/classic_workforce_wood506_labor.csv) to 107.
An inherited surplus can hide the cost of a slow opening.

## From Prehistoric on High

Same seed, same civilizations, same first player as the
[script comparison](CLASSIC_SINCE_GAME3.md). Each row is a
separate start. “Other” covers delivered food, gold, stone
and iron. Orders cover the full game, including units still
queued at the end. Deaths in this table exclude boats.

| Challenger | Bronze | Citizen orders | Land deaths | Wood delivered | Other delivered | Army left |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [Control](results/classic_since3_high.csv) | 81:16 | [233](results/classic_workforce_original_high_labor.csv) | 88 | 23,589 | 35,141 | 5 |
| [`jobtrim`](results/classic_workforce_jobtrim_high.csv) | 93:10 | [143](results/classic_workforce_jobtrim_high_labor.csv) | 89 | 10,515 | 29,423 | 5 |
| [`jobtrim24`](results/classic_workforce_jobtrim24_high.csv) | 91:24 | [128](results/classic_workforce_jobtrim24_high_labor.csv) | 47 | 17,235 | 36,448 | 21 |
| [`jobwood`](results/classic_workforce_jobwood_high.csv) | Missed | [170](results/classic_workforce_jobwood_high_labor.csv) | 69 | 18,310 | 32,518 | 33 |
| [`jobfresh`](results/classic_workforce_jobfresh_high.csv) | 80:28 | [194](results/classic_workforce_jobfresh_high_labor.csv) | 123 | 14,354 | 33,341 | 2 |
| [`freshsteady`](results/classic_workforce_freshsteady_high.csv) | 81:14 | [177](results/classic_workforce_freshsteady_high_labor.csv) | 118 | 15,669 | 31,651 | 3 |

The first changed order with `jobtrim` was already at
00:31.250. It started seven citizens where the control started
ten before the opening forest was known. With `jobfresh`
the first changed order came at 48:45.530 and with
`freshsteady` at 78:42.623. A nearly identical Bronze
time still left an exposed town later on.

## Four Low starts

The small panel uses 506 and 508 for high throughput, 511
and 517 for pressure. Only one side changes. Each pair ends
at its last common sample. The [first job cap](results/classic_workforce_jobtrim_low.csv)
lost on 511 at 134:57, reached Dark on 517 where the control
stayed in Copper and cost more than 24,000 food on 506.
The [order audit](results/classic_workforce_jobtrim_low_labor.csv)
counts unpaid requests dropped separately from accepted orders.

| Change from control | [`jobfresh`](results/classic_workforce_jobfresh_low.csv) | [`freshsteady`](results/classic_workforce_freshsteady_low.csv) |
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
[immediate policy](results/classic_workforce_jobfresh_low_labor.csv)
lost at 140:39. The [remembered peak](results/classic_workforce_freshsteady_low_labor.csv)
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

With the demand planner enabled, [the army](../../data/ai/classic_lua/army.lua)
now waits until population is full before deleting a worker
for space. The [regression test](../../tools/classic_ai/defense_tests.lua)
puts the same six workers into a ten-slot town with nine and
then ten slots occupied.

[On 508](results/classic_workforce_armyspace_low.csv) this change
alone [removed all 11 deletion commands](results/classic_workforce_armyspace_low_labor.csv)
for 12 workers. Bronze was unchanged. The town lost 14 fewer
land citizens, eight fewer boats and 20 fewer military units
and had 15 more military units at the end. Military exchange
fell by 785. This is one example of the direct correction.
The combat results on a single map do not establish a general
win rate.

See [the reproduction steps](CLASSIC_SUPPLY_TESTS.md#measuring-job-based-hiring)
for the controls, script changes, checkpoints and score files.

## Planning food for replacements

The limit on hiring caused a second problem. When every job
was filled, Classic dropped the food allowance for replacements
and could decide it already had enough farms. Keep the first
tier of food demand at the cost of 15 citizens, 750 food in the
test fixture. [The gatherer planner](../../data/ai/classic_lua/econ.lua)
uses that number when choosing crops and fields. The allowance
neither places an order nor locks food in storage.

We [replayed the High game](results/classic_workforce_budget.csv)
from minute 81. `jobmeal` keeps the recent peak in `freshsteady`
and adds this food allowance. It [cut purchases](results/classic_workforce_budget_labor.csv)
from 75 to 14 and purchases leaving under 30 food from 62 to
12. Food deliveries fell from 7,225 to 6,150. The final army
grew from five to 13.

Two alternatives limited wood jobs during a shortage.
`jobfixed` counted up to two crews of 15. `jobrate` divided
recent net wood use per minute by six, rounded up, added
a crew below 150 wood and clamped the result to 15–60.
It needed at least two one-minute intervals and kept at
most three. Both policies returned to 15 at 1,000 wood.
In this replay both produced identical ticks and bought 13
citizens. Adding replacement food to each, `fixedmeal` and
`ratecrew`, again produced identical ticks and bought just
one. The group finished with three military units in all
four cases. This one crowded starting position says little
about how quickly a new town will grow.

## Hiring against current jobs

The new rule in [`27006e662e`](../../data/ai/classic_lua/units.lua)
is `jobplan`. It applies to ordinary land games with the demand
planner. The original planner, islands, planets and Deathmatch
keep their own hiring rules.

* [Count jobs](../../data/ai/classic_lua/resource.lua) from the
  current position, with the private assignment count described
  above. Require a route from town for a vacant field. Stop
  counting food jobs after epoch 13. An active warning can
  prevent hiring a replacement at a mine without removing the
  miners who are still there.
* Allow a wood crew in Pre before the first trees are scouted.
  Later require a known accessible forest or an existing crew.
  Below 1,000 wood, count the current woodcutters between one
  and four crews. At 1,000 or above, count one crew. On these
  maps this gives 15–60 possible wood jobs when a crew is needed.
  A worker temporarily cutting wood can still take another job.
* Add 12 land citizens for construction, repair and casualties.
  Include the boats in both the target and the count of workers.
  The old 45% share is an upper bound on their combined number.
  Doubling a large population cap leaves the hiring target
  unchanged in [the fixture](../../tools/classic_ai/workforce_tests.lua).
* Count finished citizens and **both** kinds of paid training.
  [Production](../../crates/ee_sim/src/units/unit/cu_body/mod.rs) can change
  the tech from 1074 to 1451. Earlier pilots counted only 1074
  when trimming the queue. On 517 at 29:54.063 the new rule saw
  six requests and two paid citizens and withdrew two requests.
  The queue and cost ledger shed only unpaid requests. A falling
  job count does not delete citizens.
* Plan food for the next batch even when there are no openings.
  Keep the population guard in `94f63669da` for the army.

The minute report now compares land citizens to the land
target in `cit`. It lists fishing boats separately. For example,
on 3923 at 4,020 seconds the summary reads `cit=133/105` and
`boats=12`. The target agrees with `land_target=105` in
`labor.jobs`. The combined hiring budget is still 117. The
budget can fall below the number of boats if the population
ceiling changes. In that case the land target is zero.

In older logs without `boats` on the `classic_lua t=` line,
the same sample reads `cit=133/117`. Only the denominator
includes boats. Use the matching `labor.jobs` line to read the
land target. The labor and food-loss reports accept both formats.
The labor report preserves the combined `last_target` and
reports the land target separately as `land_last` with
`--check-jobs`.

`labor.trim` reports outstanding requests,
paid units and requests withdrawn. Use `labor.py --check-jobs`
to check each target against the jobs and boat count and to
count how often the population ceiling actually reduces it.

## Starting from Pre

These are new games with one changed seat, the same incumbent
as before and the same simulator as the supply tests. High is
the AI rematch on the player's map. Each Low pilot covers 506,
508, 511 and 517. `freshmeal` adds replacement food to `jobfresh`.
`jobspend` uses the same rules as `jobplan` except that it sets
the wood crew from recent spending as in `jobrate`.

| High policy | Bronze | Citizens ordered | Land lost | Boats lost | Military lost | Food delivered | Other than wood, including food | Army left |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| [Control](results/classic_since3_high.csv) | 81:16 | [233](results/classic_workforce_original_high_labor.csv) | 88 | 15 | 142 | 21,131 | 35,141 | 5 |
| [`jobrate`](results/classic_workforce_jobrate_high.csv) | 81:13 | [162](results/classic_workforce_jobrate_high_labor.csv) | 99 | 11 | 130 | 20,699 | 34,243 | 9 |
| [`jobmeal`](results/classic_workforce_jobmeal_high.csv) | 81:13 | [197](results/classic_workforce_jobmeal_high_labor.csv) | 140 | 37 | 111 | 18,683 | 31,005 | 5 |
| [`freshmeal`](results/classic_workforce_freshmeal_high.csv) | 80:28 | [179](results/classic_workforce_freshmeal_high_labor.csv) | 107 | 18 | 150 | 19,914 | 32,655 | 6 |
| [`jobspend`](results/classic_workforce_jobspend_high.csv) | 88:12 | [176](results/classic_workforce_jobspend_high_labor.csv) | 133 | 39 | 180 | 17,904 | 30,670 | 7 |
| [`jobplan`](results/classic_workforce_jobplan_high.csv) | 81:01 | [169](results/classic_workforce_jobplan_high_labor.csv) | 71 | 25 | 157 | 23,884 | 41,038 | 21 |

On High, `jobplan` reached Dark at 110:46. The control was
still in Bronze at 120 minutes. Citizen orders leaving less
than 30 food fell from 152 to 100, same-step military or
other training refusals from 20 to five. The median land
target was 92 and the peak was 128. The old ceiling did
not limit any of the 115 reports. Delivered wood fell by
4,618 but the wood remaining fell by 5,639. Total deliveries
rose by 1,279. Military exchange improved by 100, while the
final economy excluding wood in stock fell by 1,469.

| Change on four Low maps | Bronze | Land lost | Boats lost | Military lost | Food delivered | Wood delivered | All deliveries except wood | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| [`jobrate`](results/classic_workforce_jobrate_low.csv) | [3/4](results/classic_workforce_jobrate_low_labor.csv) | −170 | −76 | −14 | +1,538 | −52,980 | +4,029 | −8,830 |
| [`jobmeal`](results/classic_workforce_jobmeal_low.csv) | [4/4](results/classic_workforce_jobmeal_low_labor.csv) | −278 | −74 | +22 | −32,247 | −32,497 | −30,695 | −6,440 |
| [`freshmeal`](results/classic_workforce_freshmeal_low.csv) | [4/4](results/classic_workforce_freshmeal_low_labor.csv) | −391 | −58 | +73 | −8,222 | −52,551 | −852 | −6,500 |
| [`jobspend`](results/classic_workforce_jobspend_low.csv) | [3/4](results/classic_workforce_jobspend_low_labor.csv) | −366 | +31 | −109 | −10,224 | −55,306 | −8,645 | +6,185 |
| [`jobplan`](results/classic_workforce_jobplan_low.csv) | [4/4](results/classic_workforce_jobplan_low_labor.csv) | −312 | −11 | −133 | +2,904 | −54,093 | +9,452 | +2,605 |

All four control games ran to the time limit, as did the
changed seats here. The control reached Bronze in three.
The spending rule helped a strong 508 but `jobspend`
reached Copper at 114:40 on 511 and missed Bronze. With
the current crew rule all four reached Bronze. On
511 it arrived 294 seconds later than the control. On 517
it reached Dark while the control stayed in Copper. The
22,328 gain in food on 517 outweighed losses on the other
three maps. The four totals depend heavily on this one game.

## Sixteen Low starts

We replayed 504–519 from Pre through 150 game minutes or a
decision, alternating the changed Classic seat. One side used
the new hiring and army rules, the other retained the fixed
opponent scripts. The [paired results](results/classic_workforce_jobplan_low.csv)
and [orders](results/classic_workforce_paired_orders.csv) use the
same final sample in each pair. Ages are completions through
that sample. Results use the actual game ending.

| On the test side | Control | `jobplan` |
| --- | ---: | ---: |
| Bronze / Dark / Middle or later | 14 / 12 / 8 | 15 / 13 / 9 |
| Wins / losses / time limits | 1 / 1 / 14 | 1 / 2 / 13 |
| Citizen orders | 4,938 | 3,438 |
| Orders leaving under 30 food | 1,551 | 1,149 |
| Later training refusals in the same step | 311 | 170 |
| Workers deliberately deleted by the army | 46 | 0 |
| Land citizens lost | 1,770 | 1,694 |
| Boats lost | 297 | 297 |
| Military lost | 2,857 | 2,557 |
| Buildings lost | 932 | 923 |
| Army at cutoff | 660 | 709 |
| Enemy army at cutoff | 740 | 1,012 |
| Military exchange at resource cost | −4,055 | +28,530 |
| Food delivered | 629,535 | 597,353 |
| Gold delivered | 151,900 | 148,859 |
| Iron delivered | 176,187 | 171,633 |
| Stone delivered | 87,416 | 88,649 |
| Wood delivered | 652,030 | 403,734 |
| Wood in stock | 353,845 | 122,551 |
| All deliveries | 1,697,068 | 1,410,228 |
| Deliveries excluding wood | 1,045,038 | 1,006,494 |

Of 286,840 fewer deliveries, 248,296 were wood. Wood in
inventory fell by 231,294. Net wood use estimated from
collection less the stock change still fell by 25,918.
The [workload](results/classic_workforce_jobplan_load.csv) shows
the median wood crew from minutes 80–120 falling from 82
to 45. The new towns gathered 294 wood a minute and used
about 183. They still had scope to reassign workers.
After removing wood stock from the recorded economy, the
total fell 12.4%. That measure includes the capital value
of the workers themselves.

The [complete hiring logs](results/classic_workforce_jobplan_low_labor.csv)
have 2,178 reports. None needed the 45% ceiling. The
median of the 16 median land targets was 102. The largest
single target was 199. On 1,264 reports the town had enough
land citizens to cover the counted jobs and on 784 enough
for the entire reserve too. These counts compare headcounts
to openings. They say nothing about arrival at a particular
job. In 729 reports the current population exceeded the
target. A raid can close many jobs at once. Already paid
workers can also finish training after demand has fallen.

The new seat reached Bronze sooner on eight of the 14
shared Bronze maps. The median change was 13 seconds
earlier. On 509 it won in 98:54 versus 142:38. On 513 it
still lost in Stone. On 514 it lost at 132:54 where the
control survived. That map alone cost 50,972 in nonwood
deliveries. With 514 removed, those deliveries rose from
963,843 to 976,271 and food changed by only −265. The
full comparison keeps 514.

**The twelve other maps deserve a separate look.** Removing
the four development maps leaves 11 Bronze finishes on both
sides, ten Dark on both, and eight Middle against six.
Orders fell from 3,347 to 2,468. Land deaths rose by 236,
including increases of 231 on 514 and 182 on 518. The army
lost 167 fewer units, gained 44 at the cutoff and improved
its exchange by 29,980. The opposing army grew by 234 and
food deliveries fell 35,086. Across all 16 maps the AI
launched 163 raids against 175 and the opposing side lost
434 fewer citizens. A better exchange does not by itself
establish a stronger position.

### Separating the army rule from hiring

The [five maps with deletions](results/classic_workforce_armyspace_five.csv)
were 507, 508, 510, 516 and 519. [Changing only the army](results/classic_workforce_armyspace_five_labor.csv)
stopped all 44 deliberate deletion commands. Compared with
the control, these seats lost 45 fewer land citizens, 11 fewer
boats and 50 fewer soldiers. Bronze times were identical.
The surviving armies had 18 fewer units, including a fall
of 60 on 519.

[Adding the hiring rule](results/classic_workforce_jobplan_five.csv)
on top of that same army guard cut another 36 land deaths
and 105 military deaths but added 36 boat losses. Military
exchange improved by 17,995. Food deliveries rose by 511
and total nonwood deliveries fell by 1,603. A reduction of
111,946 in wood deliveries accounted for almost all the
113,549 decline in total deliveries.

### What happened to the missing workers?

[From minute 110](results/classic_workforce_exposed.csv), many of
the workers who died near home had already received an
order to retreat. These counts use all observed time to
each game's end. A home death is within twelve tiles. An
order before contact does not tell us what would have
happened if the worker had stayed.

| Map under `jobplan` | [Citizen orders](results/classic_workforce_exposed_labor.csv) | Home combat deaths | Moving at contact | Withdrawal last before contact | Killed by field weapons at any distance |
| --- | ---: | ---: | ---: | ---: | ---: |
| 506 | 162 | 44 | 27 | 27 | 29 |
| 514 | 91 | 141 | 107 | 114 | 0 |
| 518 | 188 | 213 | 202 | 202 | 0 |

On 506, [the last 30 minutes](results/classic_workforce_506_windows.csv)
started with 113 land citizens and two military units.
By minute 130 it had lost 37 buildings, including 20
completed farms. Between 145 and 150 the town logged about
88 cutter-minutes and received only 54 wood. It issued 201
accepted orders to 70 different citizens to cut tree 317.
Worker 16780239 got that order at 148:10, 148:21 and 148:31.
It received a move order toward town at 148:57 and died to
a longbow at 149:03, 13 tiles from home. Check the destination
before assuming that a low stock means too few workers.

The High save at minute 81 matched all 2,737 remaining
communication ticks on reload. On 511 the minute 110 save
matched all 2,807. All 15 Lua modules in each of the 17 test
seats matched the committed scripts after applying the seat's
module prefix. See [the commands](CLASSIC_SUPPLY_TESTS.md#hiring-against-current-jobs)
to rebuild the runs.

The [arrival study](CLASSIC_WORKER_ARRIVALS.md) follows newly
observed workers to their first delivery. It tests safer training
centers on 514 and 518, and compares hiring more woodcutters
with choosing a different tree on 506.

## When a job reopens

On 514 at 33:07.040, `jobplan` trimmed three of eight
pending orders. One citizen was already paid for. At
33:10.111 there was room for those three again, with four
requests pending and two workers paid for. Letting the
shortage expire with the batch meant waiting for paid
training to finish before asking again. The first extra
accepted order with restoration was at 34:50.439. The
[queue test](../../tools/classic_ai/pilots/recovery/reopen_tests.lua)
checks both policies against the original batch size,
available jobs, the cost ledger and the population limit.

* `jobreopen` tracks the withdrawn part of a batch until
  both paid and unpaid training run out.
* `jobrefill` forgets that number when the last **unpaid**
  request goes away. It can top up an open request. It cannot
  restart a batch while a paid citizen is still in training.
* Both policies keep the same job counts and twelve spare
  places. They must still afford the citizen. Restoring a
  request costs no food until the purchase is accepted.

The [rematch](results/classic_workforce_jobrefill_high.csv) used the
third playtest map on High. On Low, 506, 514 and 517 came
first. The second group was 508, 511 and 518. Each group
includes different towns, so compare policies within a
group. The linked hiring logs cover the entire run. The
other columns show differences from `jobplan` at matching
times. Military exchange is the cost of military units
lost by the opponent less that lost by the test seat.

| Start | Policy | Land deaths | Boat losses | Military deaths | Army left | Food | Nonwood including food | Military exchange |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| High | [`jobreopen`](results/classic_workforce_jobreopen_high.csv) · [hiring](results/classic_workforce_jobreopen_high_labor.csv) | +54 | +18 | −27 | −14 | −3,656 | −9,501 | −4,640 |
| High | [`jobrefill`](results/classic_workforce_jobrefill_high.csv) · [hiring](results/classic_workforce_jobrefill_high_labor.csv) | −10 | −17 | −10 | +9 | +291 | −564 | −35 |
| First three | [`jobreopen`](results/classic_workforce_jobreopen_low.csv) · [hiring](results/classic_workforce_jobreopen_low_labor.csv) | −250 | −42 | +155 | +16 | +18,606 | +34,070 | −11,850 |
| First three | [`jobrefill`](results/classic_workforce_jobrefill_low.csv) · [hiring](results/classic_workforce_jobrefill_low_labor.csv) | −338 | −13 | +92 | +40 | +14,913 | +30,460 | −6,030 |
| Second three | [`jobreopen`](results/classic_workforce_jobreopen_extra.csv) · [hiring](results/classic_workforce_jobreopen_extra_labor.csv) | −156 | −4 | −4 | +5 | +168 | +6,022 | −2,230 |
| Second three | [`jobrefill`](results/classic_workforce_jobrefill_extra.csv) · [hiring](results/classic_workforce_jobrefill_extra_labor.csv) | −5 | −9 | +18 | +21 | −1,929 | +2,529 | −2,705 |

On High, `jobplan` reached Bronze at 81:01 and Dark at
110:46. `jobreopen` reached Bronze at 93:44 and missed Dark.
`jobrefill` reached Bronze at 85:52 and Dark at 115:54.
Its army had more units but less strength, 138,982 against
254,340. On 517 it reached Bronze 20:07 later yet reached
Dark 13:19 earlier. On 506 it went on to Middle. On 514,
keeping the seat alive through minute 150 still left it
in Bronze with no gold or iron gatherers at minute 148.
It had seven military units against 121 at the limit.

On 508 the two restoration rules produced identical ticks.
On 511 neither changed the game. On 518 the wider rule put
a request back at 85:20.198 when three workers were paid
and no unpaid requests remained. Its land deaths fell from
311 to 160. It had one military unit left against 58. The
narrower rule restored nothing and matched `jobplan` on
every tick. See [the commands](CLASSIC_SUPPLY_TESTS.md#reopening-jobs-during-a-training-batch)
for the isolated module changes and save checks.

### Ten more maps and the full comparison

**Keep `jobplan`.** The [ten other Low maps](results/classic_workforce_jobrefill_held.csv)
show a real benefit for production and a large military
cost. Of the 358 fewer land deaths across all sixteen,
338 came from the first three. On the other ten the new
army was smaller in six and tied in four. The opponent
lost 116 fewer land citizens. Its deliveries rose 76,465
against an increase of 32,399 for the test side.

| At the common sample | Other ten, `jobplan` | Other ten, `jobrefill` | All 16, `jobplan` | All 16, `jobrefill` |
| --- | ---: | ---: | ---: | ---: |
| Bronze / Dark / Middle or later | 9 / 9 / 8 | 9 / 8 / 7 | 15 / 13 / 9 | 15 / 12 / 9 |
| [Citizen orders](results/classic_workforce_refill_orders.csv) | 1,842 | 1,903 | 3,438 | 3,268 |
| Reports with enough land citizens for the jobs | 720 | 734 | 1,264 | 1,291 |
| Reports with a full reserve too | 448 | 479 | 784 | 841 |
| Food delivered | 379,686 | 395,196 | 597,383 | 625,877 |
| Deliveries excluding wood | 661,047 | 678,639 | 1,006,524 | 1,057,105 |
| Land citizens lost | 566 | 551 | 1,694 | 1,336 |
| Fishing boats lost | 138 | 116 | 297 | 253 |
| Buildings lost | 373 | 319 | 924 | 795 |
| Military lost | 1,644 | 1,747 | 2,557 | 2,770 |
| Military exchange | +6,590 | −8,640 | +28,530 | +4,565 |
| Army left | 596 | 440 | 709 | 614 |
| Opposing army left | 399 | 477 | 1,036 | 1,039 |
| Raids sent | 118 | 117 | 163 | 168 |

The cutoff on 513 moves from minute 67 against the earlier
population rule to minute 71 here. This explains the small
changes in `jobplan` totals. The [full hiring logs](results/classic_workforce_jobrefill_held_labor.csv)
continue through each game's ending even when the control
ended first.
Across all 16 runs the paired windows had 2,177 reports per
rule. Neither hit the ceiling. `jobrefill` restored 193
unpaid requests. A restored request could be withdrawn again.
On 504, 507 and 516 it restored 35, five and one respectively
without changing a simulation tick or a command by either seat.

On 509, both won, in 98:54 and 142:51. At the common cutoff
`jobrefill` still needed Dark. On 505 it missed Middle and
had two military units against 136 where `jobplan` had 29
against 51. On 519 it delivered 9,662 more food and lost
17 fewer land citizens but had 61 fewer soldiers left.
The comparisons cannot establish that assigning a particular
citizen caused a military loss.
All six minute-110 saves in the second group matched 2,807
ticks each.
