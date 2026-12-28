# Space Age farms and workers

The [fleet check](CLASSIC_FLEET_POPULATION.md#fresh-maritime-games)
left a puzzle on 48407. Italy had 156 citizens and 15 army units
after 55 minutes. Of its workers, 127 were cutting wood and 19 were
mining gold or iron. The army soon fell. Simply keeping more workers
alive had not protected the town.

## The class the engine creates

[Granary placement](../../crates/ee_sim/src/units/classes/uc_create/farms.rs)
checks technology 15036. If researched, the granary creates robotic
plots. [Completed plots](../../crates/ee_sim/src/units/classes/update.rs)
credit food automatically. Classic always looked for ordinary farms,
even if all the finished and unfinished plots were robotic.
Every building count found zero and could ask for another granary.
On 48407, Italy ordered 45 in 55 minutes. On the same run, the
worker deposit trace reported zero food. Use `got` in the game
census to include automated income.

## Development games

Replay 48407, 48408, 48108 and 48308 on the earlier guided simulator
with the fleet scripts at `4b6c990427`. Follow the changes in order. First
correct the class. Then ask for another plot below the existing
15-citizen food budget. Finish old foundations before trying a new
granary. Finally, hold enough wood for one new granary when no
foundations remain. A settlement can still use that wood.
Treat the job-based hiring pilot as a separate question.

With Deathmatch resources on Earth, changing just the class used in
the building count gave identical tick and order histories to changing
the farm type throughout the planner. These are totals for eight
seats at minute 20. All eight had the upgrade. Army and unfinished
buildings are current counts. The remaining columns are cumulative.

| Policy | Granaries ordered | Unfinished buildings | Food | Gold + iron | Army | Citizen deaths |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Previous | 142 | 355 | 45,502 | 5,166 | 427 | 25 |
| Count robotic plots | 24 | 31 | 20,728 | 15,351 | 350 | 39 |
| Also expand on shortage | 32 | 38 | 22,585 | 13,925 | 403 | 39 |
| Also reserve wood | 32 | 35 | 22,610 | 13,982 | 401 | 37 |

The original overbuilding eventually produced a lot of food. The
correction exposed how little the normal count alone provided.
The extra request improved food and restored most of the army
count on these maps. Reserving wood added little here.

For Standard High resources, keep both 484xx maps on Earth. Use
Continental for 48108 and 48308. At minute 30 these eight seats
also all had the upgrade.

| Policy | Granaries ordered | Unfinished buildings | Food | Gold + iron | Army | Citizen deaths |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Previous | 29 | 96 | 21,193 | 24,878 | 119 | 19 |
| Count robotic plots | 15 | 36 | 21,238 | 31,769 | 118 | 19 |
| Also expand on shortage and hire for jobs | 21 | 54 | 23,610 | 33,095 | 118 | 23 |
| Also reserve wood | 26 | 57 | 27,992 | 32,418 | 140 | 20 |

In Standard, reserving the wood improved food on all four maps.
On 48308 player one had eight plots by minute 15, then bought
towers while waiting until minute 28 for the second granary.
Removing the hiring change from the final row reproduced every
order and tick on all four starts.

### Worker demand

The land opening already limits hiring to jobs plus a reserve.
The original Deathmatch and planet rules aim at a share of maximum
population. On the Deathmatch replay of 48407, holding wood and
expanding farms still left player one with 210 woodcutters among
253 citizens at minute 55. Enabling the land job count brought that
to 75 out of 105. The same player's army shrank from 83 to 64
while the opponent's rose from 3 to 38. These mirror replays do not
tell us which side benefits from changing its hiring rule.

## Advancing and starting in Space

A Space start and a Nano start on the same map can leave different
farm jobs. Across four 40-minute Nano starts, six players reached
Space. Five still lacked technology 15036 when the game stopped.
One of them had 23 completed ordinary plots. The old rule set
food demand to zero as soon as the age changed, with or without
the upgrade.

Read the upgrade before forecasting spending and assigning workers.
Share the decision with the building count, the normal and demand-based
worker splits, the job census and the check for vacant fields.
Include a field with a builder as unfinished until construction ends.
An automated plot with no worker is doing its job.

### Replaying both states

Play Hard with Deathmatch resources. Keep the opponent at
`97074154e1` and change only player one. Use Small Continental
for both Nano starts and Small Planets Earth for the Space start.
The three old runs and three corrected runs matched their respective
profiled repeats. Each arrow compares player one before and after.
Use the end of minute 40 on Continental and minute 30 on Earth.

| Seed | Upgrade | Granaries ordered | Credited food | Gold + iron | Citizens left | Army left | Citizen deaths |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 48108 | Missing | 3 → 7 | 940 → 11,847 | 10,708 → 8,885 | 78 → 219 | 9 → 28 | 36 → 17 |
| 48512 | During play | 10 → 4 | 5,742 → 6,422 | 2,459 → 3,015 | 18 → 27 | 65 → 51 | 17 → 8 |
| 48407 | At start | 12 → 3 | 3,478 → 4,087 | 2,588 → 4,606 | 72 → 85 | 16 → 28 | 6 → 17 |

On 48108 the planner asked for food workers at 0 of 70 samples in
Space with ordinary plots. With the fix it asked at all 70. Of 61
censuses from minute ten, 37 had less than 50 food on the old path
and zero did on the new one. By minute 39 the new path also had
108 citizens assigned to wood. The lost metal and the number of
cutters merit a separate trial on hiring. On 48407 the town ended
with one unfinished building, down from 45. It still dipped below
50 food on 22 samples, up from 16. Total earnings hide those gaps.

## Fresh check of the correction

Use the [aircraft simulator](CLASSIC_AIRCRAFT.md#frozen-inputs)
with SHA-256
`9ec10009657fe2480e35bc7dfdbc11a486d7883c516a81bf476b7cc54330019b`
on both sides and keep `97074154e1` on the other seat. Stage only
the three changed Classic files (purchasing, resource and econ)
over the previous scripts. Use both seat orders and require the two
control games to agree on ticks and commands. Repeat every game
with the callback and farm meters and report any discrepancies.

* 48601–48604 start in Space on Planets Earth with Deathmatch resources.
  Odd seeds are Hard, even seeds Medium.
* 48605–48608 alternate Earth and Continental on Standard High, Hard.
* 48609–48612 use the same map types and difficulty starting in Nano,
  with Deathmatch resources. Play 40 minutes here and 30 elsewhere.
* 48613 and 48614 start in Space on Continental with Deathmatch
  resources on Hard and Medium. 48615 and 48616 check Bronze and
  Prehistoric starts at Medium on Standard High and Low.

All maps are Small. Use `tools/classic_ai/coverage_check.py` as in
the [fighter comparison](CLASSIC_AIRCRAFT.md#isolate-the-fighter-budget)
with `--seeds {48601..48616}`. The primary measurement is how often
Classic chooses a plot class inconsistent with the live upgrade
at the 30-second observations. Separately count the fraction of
observations with food jobs requested in Space with ordinary farms
and no upgrade. A shortage can be absent. A zero demand sample by
itself need not be a mistake.

Include orders for granaries, unfinished buildings, food, metal,
citizen losses, army, worker count and periods below 50 food.
Report map medians and totals, hold both early controls to the same
standard and check callback cost. The experiments on expansion,
wood and additional hiring limits above are **excluded** from this
correction. Test their value on the corrected baseline.

## Results on fresh maps

The 64 ordinary games and their 64 profiled repeats agreed on orders
and tick hashes, including both copies of each control. The first
changed order belonged to the seat under test in all 24 changed
pairs. Eight pairs were unchanged, including all four early controls.
No script failed. The largest measured step on the seats under test
fell from 1,585,715 to 1,129,856 instructions. The largest micro
callback fell from 95,515 to 88,965.

* In Space starts the wrong class was requested in **1,210 of 1,210**
  observations before the fix and **zero of 1,210** after it.
* In Nano starts with a later advance to Space there were 221 samples
  with ordinary fields and no upgrade on each path. Requests for food
  workers rose from **0 to 221**. Requests measure demand. An assigned
  worker still has to reach the plot.

These are totals for the player under test across both seats per map.
Army, citizens and all unfinished buildings are end counts. Food and
metal are credited resources. Low food counts active observations
with a town below 50 food from minute ten. DM means Deathmatch.

| Start | Seats | Granaries ordered | Unfinished | Food | Gold + iron | Army | Citizen deaths | Citizens | Low food |
| --- | ---: | --- | --- | --- | --- | --- | --- | --- | --- |
| Space DM | 12 | 256 → 40 | 467 → 40 | 150,011 → 66,235 | 33,316 → 47,632 | 587 → 799 | 173 → 114 | 926 → 962 | 32 → 50 of 492 |
| Space Standard | 8 | 25 → 15 | 77 → 35 | 24,032 → 22,275 | 31,995 → 33,043 | 118 → 119 | 19 → 23 | 622 → 599 | 315 → 318 of 328 |
| Nano DM | 8 | 33 → 34 | 39 → 45 | 62,021 → 76,453 | 54,501 → 51,464 | 270 → 248 | 121 → 190 | 860 → 804 | 43 → 20 of 488 |
| Bronze and Prehistoric | 4 | 2 → 2 | 4 → 4 | 13,211 → 13,211 | 2,607 → 2,607 | 38 → 38 | 7 → 7 | 246 → 246 | 100 → 100 of 164 |

Median changes per map, averaging the two seat differences first.

| Start | Orders | Unfinished | Food | Gold + iron | Army | Deaths | Citizens | Low food |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Space DM | −17 | −36.5 | −6,369.5 | +898.75 | +18 | −3.75 | +6.75 | +1.5 |
| Space Standard | −1 | −2.75 | −302.25 | +106 | +0.75 | +0.5 | −1.5 | 0 |
| Nano DM | 0 | 0 | +1,130.5 | −337 | 0 | +2.5 | +0.75 | −2 |
| Bronze and Prehistoric | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

Correct the class and the jobs by default at `d3b19f8557`. In Space
Deathmatch the army grew on five of six maps. Even there the previous
excess of finished automatic fields had been feeding the town.
Standard still spent almost the entire window below 50 food. Test the
price and timing of one additional granary on that baseline.

In Nano starts, 56 of the 69 extra citizen deaths came from 48612
player one. Its food rose from 4,185 to 12,530 while its army fell
from 33 to 10 and its citizen count from 178 to 93. Inspect the
attack and the workers' jobs before attributing those deaths to
farming. These are short operational checks. They cannot establish
a gain in wins.

## Completing robotic foundations

### What changed on the selected starts

A granary can have room for eight plots and finish very few of
them. A worker pays for a plot [when starting
work](../../crates/ee_sim/src/units/goals/build.rs), with
[affordability checked on site](../../crates/ee_sim/src/units/goals/build_site_check.rs).
On 49250 seat one, testing an extra local builder every 30 seconds
sent three different workers to plot 16777224 at 31, 61 and 92
seconds. The town had zero wood at each order. No plot was
complete at minute four. A robotic plot normally costs 50 wood.
The game can accept a repair order even if the worker will have
to leave without constructing the plot.

Use a separate building pass to help one unclaimed robotic plot
at most every 30 seconds. Run the ordinary two-minute builder
pass on its original schedule. Require the current wood price
and less food than the usual 15-citizen batch. Leave Deathmatch
alone. Keep the same checks for enemy activity, access and safe
dispatch. Use a builder within eight tiles, the same distance
that distinguishes a short trip for [the field crew](../../data/ai/classic_lua/resource.lua).
Skip the extra search if the step already used 80% of its budget.
This rule issues an order. It does not reserve wood against
later purchases or pay for a new granary.

The following development results used the price and interval
checks before the callback guard. Change one player at a time,
ending after 21 minutes. On 49250 the tested seat already had
the granary reserve and neither player had the fixed-site
repair. On 50203 both had the repair and neither had the reserve.
The columns count completed plots at 15 minutes, credited food
and accepted citizen orders at 21 minutes.

| Seat | Plots | Food | Orders |
| --- | ---: | ---: | ---: |
| 49250 first | 5 → 13 | 1,176 → 2,325 | 33 → 52 |
| 49250 second | 4 → 13 | 584 → 2,203 | 21 → 51 |
| 50203 first | 3 → 8 | 513 → 1,154 | 25 → 36 |
| 50203 second | 2 → 2 | 528 → 528 | 19 → 19 |

On 50203 seat two the granary at (37,48) was close to home
(36,52). All 37 checks on unfinished plots in the first 14
minutes reported enemy influence. An eight-minute replay found
no visible opposing units or remembered armed units at the
builder checks. The original 564 checks and 135 orders matched.
Classic can sense danger through fog even when it sees no
specific target. This example cannot establish that it would
be safe to ignore the alarm.

### Local builder confirmation plan

Compare `d2c006a047` against `4f84609720`. Neither has the
extra granary reserve. Run the 16 fresh `PLOT_CREWS` maps
50401–50416 in [the coverage runner](../../tools/classic_ai/coverage_check.py).
Use the same PGO executable and settings as the fixed-site
comparison, including the mirror's civilization and upgrades
for both seat changes. These are 45-minute Space starts on
Hard Small, alternating Planets Earth and Continental. Use
Standard High on remainders three and zero modulo four and
Low on the others. Keep 50417–50420 separate. Check for an
unexpected activation there, including a possible upgrade from
Digital. Repeat all three games with profiling. Require the
same openings, scripts, simulation checks, commands and results
as in the [construction comparison](CLASSIC_PURCHASING.md#check-before-changing-the-default).
Flag every failure and exclude the map from the comparison.

**Primary measure** is the change in finished plots at minute
15. Include quiet games. Compare both seats against the same
mirror, then average their changes per map. Use the last sample
in the common window through the first second of that minute.
Flag early finishes. Report the mean, median, sign counts,
two-sided sign test and range on dropping one map. Check that
the change starts with an accepted repair to the logged plot
after an identical prefix. Check repeat visits and the fraction
of targeted plots that receive work.

Require positive mean after dropping the best map, more maps
up than down, and evidence of food reaching purchases. Check
workers, food balances, gold and iron, military spending and
civilian losses at 15 and 45 minutes. A safety or dispatch
failure needs investigation. This is a construction test. A
strategic claim needs long games with the selected budget.

The profiling replay also reports each robotic plot's ID,
first observed hit points, progress past one hit point and
completion or disappearance. Check for progress and completion
on the same plot within 60 seconds after its first local order.
Separate plots already in progress and requests too near the
end to observe. This establishes whether anyone did the work,
not which citizen finished it.

### Local builder results

**Default.** Earlier help finished more plots when food was scarce.
At minute 15 the two versions had ordered the same 32 granaries.
Both had 251 plots on the map, counting foundations. The extra
builder moved 38 of that total into the finished column. Across
the 16 maps the average gain per seat was 1.19 finished plots,
the median was 0.5 and the mean ranged from 0.97 to 1.27 on
leaving out one map. Eleven maps improved, five tied, none fell
(two-sided sign test `p=0.00098`). The totals went from 103 to
118 on Planets Earth and 99 to 122 on Continental. They went
from 103 to 121 on Low and 99 to 119 on High.

Each total below covers the same 32 seats. Each median is the
median of 16 map differences after averaging the two seats.
[Per-seat results](results/classic_plot_crews.csv) use `a` for
the mirror and `b` for the changed player.

| Measure | Minute 15 | Median change | Minute 45 | Median change |
| --- | ---: | ---: | ---: | ---: |
| Finished plots | 202 → 240 | +0.5 | 547 → 540 | 0 |
| Unfinished plots | 49 → 11 | −0.5 | 25 → 9 | 0 |
| Granary orders | 32 → 32 | 0 | 78 → 70 | −0.25 |
| Food credited | 20,889 → 26,514 | +198 | 180,598 → 197,831 | +552 |
| Food in store | 719 → 744 | +5.25 | 8,734 → 9,863 | −21.25 |
| Food spent | 40,450 → 46,090 | +197.5 | 190,104 → 205,774 | +610 |
| Wood spent | 69,325 → 70,851 | +45.25 | 365,350 → 377,920 | +460.5 |
| Citizen orders | 845 → 945 | +3.5 | 3,113 → 3,283 | +5.5 |
| Land workers | 945 → 1,052 | +3.25 | 2,870 → 3,100 | +5.5 |
| Gold and iron credited | 20,561 → 21,992 | +41.25 | 269,626 → 288,020 | +561.5 |
| Military spending | 12,195 → 14,160 | +50 | 283,383 → 308,198 | +507.5 |
| Army | 64 → 86 | +0.5 | 1,029 → 1,179 | +3 |
| Citizens killed by opponent | 3 → 1 | 0 | 276 → 221 | −1.75 |
| Military exchange | 0 → 250 | 0 | 0 → 3,855 | +212.5 |
| Adjusted for income | 0 → 284 | 0 | 0 → 8,991 | +531.75 |

The earlier plots had longer to produce food. Summing finished
plots at half-minute samples gives about 12,796 → 13,992 plot
minutes through minute 45, even though the last count fell by
seven. Robot farms produce food [one unit at a time](../../crates/ee_sim/src/units/classes/update.rs).
Worker deposits alone show only 5,260 → 5,940 food at 45
minutes. The table counts positive stock credits, including
other sources such as refunds. We also measured actual spending.
Food credits and spending both rose on all 16 maps by minute
15. At minute 45 credits rose on 14, spending on 13. Low food
persisted. Among the 2,272 half-minute samples per arm from
minute ten, 1,976 → 1,869 had less than 50 food in stock.

All 120 runs passed, including the profiled repeats. The first
changed order in all 32 comparisons sent a worker to the logged
plot, between 31 seconds and 13m49s. The eight control comparisons
had identical commands, checks and results. The most expensive
profiled step cost 879,322 instructions. Both sides had normal
Hard vision and garrison assistance. Each game reached its limit.
The four control limits were 35, 35, 30 and 25 minutes. For them
only, the 45-minute columns use the final sample.

There were 287 extra orders to 264 distinct plots. We count a
plot once per game and follow it for one minute after the first
order. One interval ended too soon. Of 263 remaining plots,
243 progressed and 226 finished in that minute. Work by other
builders counts too. The longest dispatch was eight tiles.
No extra builder was killed by the opponent in the following
minute. Overall, citizen combat losses at minute 45 rose on
seven maps and fell on nine. This evidence supports the small
construction change. The effect on long games and the separate
proposal to reserve wood for more granaries still need testing.

## The price of a granary

### Development with the corrected class

The automatic plots create no jobs. They can all be complete
while the town is waiting for food to train workers. Another call
to staff farms cannot help. In the [purchasing pass](../../data/ai/classic_lua/purchasing.lua),
try protecting enough wood for one granary when the following
conditions hold.

* The town uses robotic fields in a regular game, does not rely
  on fishing, and has less food than the existing budget for 15
  citizens. Check the local cost, including civilization discounts.
* No granary or robotic field awaits completion, and another
  granary can be built. Leave unfinished work to the normal crews.
* Give the town at most three minutes to save the wood. Once the
  price is available allow up to 65 seconds for two building passes,
  within the original deadline. Stop protecting wood if the price
  cannot be spent. Wait for the shortage to clear or a foundation
  to appear before starting a new attempt.

Keep orders and payments in the ordinary queues. The reserve can
delay settlements or other purchases that cost wood. It cannot cause
a second request while a granary is already queued. Tests cover
[the spending check, timing and exclusions](../../tools/classic_ai/robotic_farm_tests.lua).

Use 48605–48608 again, a mirror of `dfc83bc86f` and a change
in one seat at a time. Each comparison stops at the earlier
finish or report time. First play to 30 minutes. Confirm that
the orders recur when playing to 90 minutes. These numbers pool
eight seat comparisons on **four known maps**.

| Measure | 30m original | 30m reserve | 90m original | 90m reserve |
| --- | ---: | ---: | ---: | ---: |
| Accepted granaries | 15 | 28 | 18 | 37 |
| Active samples below 50 food | 316/328 | 268/328 | 543/1,252 | 312/1,252 |
| Food credited | 22,540 | 35,093 | 124,894 | 220,567 |
| Food in store | 190 | 1,138 | 16,586 | 83,067 |
| Recorded food payments | 28,220 | 39,005 | 114,168 | 143,400 |
| Payments for soldiers, all resources | 28,535 | 38,050 | 270,551 | 320,720 |
| Gold and iron credited | 32,266 | 34,103 | 196,917 | 211,109 |
| Workers excluding boats | 603 | 704 | 568 | 647 |
| Army | 134 | 206 | 505 | 498 |
| Citizens killed on the map by the opponent | 3 | 7 | 317 | 171 |
| Opposing citizens killed on the map | 3 | 12 | 318 | 474 |
| Raw military exchange | 0 | +735 | −490 | −19,480 |

Use `EE-GAME sample got` for credits because automatic food
does not require a worker deposit. Compare `cp spend` directly.
The sample and payment clocks can differ by one report. Count
citizen combat deaths with a named enemy player and a valid
map position. Count accepted build commands, excluding repair
orders. Use the [exchange values](../../tools/classic_ai/exchange.py)
for raw military losses.

Food rose on all four maps. Of 95,673 additional food, 66,481
remained in store. The income-adjusted military exchange rose
from −737 to +42,402 in total, but gives the same weight to
unspent food as to scarce resources. The army advantage at
minute 30 was gone by the common 90-minute cutoff. In a variant
allowing more exceptions for other purchases, food reached
225,770 with 88,870 still in store at its own common cutoffs.
Take the simpler rule to fresh games.

### Confirmation plan

Compare `0caa021e4f` against `93b5f935b7` with the same PGO
executable, AI settings and privileges as the
[second release comparison](CLASSIC_RELEASE_COVERAGE.md#registration).
Use the `AUTO_FOOD` starts in
[coverage_check.py](../../tools/classic_ai/coverage_check.py).
Play 49201–49224, Hard Small Space Age, Planets Earth on odd seeds
and Continental on even. Use Standard High for remainders zero and
three modulo four and Low otherwise. For each map play the original
mirror, then change each seat separately against the fixed opponent.
Use natural draws. Play to a decision or 300 minutes. Repeat with
callback profiling. Match opening, scripts, commands and checks,
preserve interruptions and report incomplete maps. Play the four
short controls 49225–49228 separately to check Deathmatch,
earlier epochs and other inactive conditions.

**Primary outcome** is the change in the win margin at 300 minutes
averaged over both seats per map. Score a victory +1, defeat −1
and unresolved game zero. Report the counts separately. Use the
mean and median, two-sided sign test over non-tied maps, worst
quarter, sensitivity to removing one map and splits by terrain
and resource level. Any failure in the original or either changed
game or its repeat excludes that map from the primary comparison.

Check the mechanism at 30 and 90 minutes or the earlier finish
on each pairing. Compare low food after minute ten, paid food,
food and wood stock, actual spending on soldiers, gold and iron,
settlements, ships, workers, armies, civilian casualties and both
exchange measures. Inspect the largest reversals and the games
where the opponent won before the purchase could pay back.
A stockpile gain alone cannot justify the purchasing rule.
Require stronger results across maps, stable under removing one
map, together with evidence that the food financed useful work.
Keep harms to other purchases and any failures visible.

### Opponent selection and restart

**Exclude the first confirmation batch.** On 49201 the first
player changed an order early enough to
[change the opponent's starting civilization](CLASSIC_ROLL_PROTOCOL.md#hold-the-opponent-civilization-constant).
The mirror played Japan against France. Changing player one
produced Japan against Russia. Changing player two kept France.
The mirror and the changed first seat both ended in a player-two
win, while the changed second seat reached the limit. The two
wins involved different opponents. Do not count a result from
this batch.

Stop the batch after 34 completed games, including all 24 short
controls. Retain the partially recorded games on 49202 and 49203
and leave the rest of this range unused. None of the earlier
development comparisons on 48605–48608 changed civilization or
upgrades on either side.

Keep the original scripts, comparison, primary outcome and
secondary checks. Shift **every** seed by 32 to preserve the
rotation of terrain and resources. Use 49233–49256 for the full
games and 49257–49260 for the short controls. In each comparison
take the premade opponent's name from the ordinary predecessor
mirror and freeze it for both candidate seats and their repeats.
Check the full starting state and the first changed command.
Use `--match-opponent-civ` with
[the coverage runner](../../tools/classic_ai/coverage_check.py)
and `--candidate-seat 1` or `--candidate-seat 2`. The same
mirror can be reused for both, so each seed needs six games
including the profiling repeats.

### Confirmation with construction fixed

The comparison on 49233–49260 exposed a [stale settlement
request](CLASSIC_PURCHASING.md#fixed-plots-that-stop-being-available).
A rule that changes the first building could gain by avoiding
that mistake or by using the resources released when it is fixed.
Measure the reserve on the repaired planner before deciding whether
it belongs in a release. Register this follow-up while the first
panel is running. The first eleven complete full maps had three
better margins and none worse. Credit only the new maps here.

Compare `384a2c8005` with `99c7d84e4f`. Each has the fixed-site
change. Only the candidate has the automatic granary budget.
Use the [same executable and settings](#confirmation-plan), the
opponent selected by the original mirror, both seat changes and
the three matching profiling replays. The `REPAIRED_FOOD` entries
in [coverage_check.py](../../tools/classic_ai/coverage_check.py)
repeat the design with fresh seeds. Use 50301–50324 for Hard
Small, Space Age at Standard High and Low, 300 minutes. Use
50325–50328 separately to check inactivity in Deathmatch and
earlier epochs. Report any interruption. Require all six clean
games for a map, matched opening and scripts, and matched checks,
commands and outcome on each profiling replay.

Use the same primary outcome and summaries. Treat a zero median
as evidence that the typical map is unchanged. Report every
reversal and how much the largest one matters. For the decision
on the integrated rule, require a positive margin after dropping
any one map in this panel, identifiable purchases beyond stock
growth, and no repeated failure to start a ship or hire workers.
Check the first panel separately, including any disagreement.
A weak sign test limits confidence even with a favorable mean.

Alongside the 30 and 90 minute comparisons above, check whether
discounting unused supplies on **both** sides changes the apparent
ability to replace losses. Count positive stock growth since the
opening, capped at observed income for each of the five resources.
Report the exchange after subtracting stored wood, then stored
wood and food, then growth in all five. This last check is
deliberately conservative about income saved for future purchases.
Use actual payments for the spending comparison.

### Integration with the first ship and plot completion

A conflict with ship production was already visible before the
second comparison finished. On 50301 player two the previous
policy fielded a combat ship and won. The reserve never fielded
one and lost. On 50315 player one it went from open to lost, also
without matching a ship. This does not establish the cause of
either loss. Test a new comparison with the [first ship
budget](CLASSIC_COVERAGE.md#standard-ship-plan) and
[local plot completion](#local-builder-results) on both sides.

Freeze **`f92626db38`** against **`d497302689`**, changing
only the wood reserve. Use the same PGO build, fixed civilizations,
Classic settings, profiling checks, cutoffs, decision statistics
and two seats as for 50301–50328. Rotate terrain and starting
resources identically on 51101–51124. Play the four controls on
51125–51128. Use `GUARDED_FOOD` with the
[coverage runner](../../tools/classic_ai/coverage_check.py).
Retain all failures separately. Keep earlier panels separate.

For each map, take the average of the two results at 300 minutes.
Check the mean after dropping any one map. Require it to stay
positive and check the median and exact two-sided sign probability.
Show ties, reversals, the weakest quarter and results on both land
and planets. Look for greater payments for food and soldiers by
minute 90 at the common cutoff. Compare losses and both economies,
including the discount for each side’s growth in stores.

On planets, check whether the seat that previously reached a
first combat order still does so before the common finish. Count
a missing first order even if the reserve won the game sooner.
A carrier alone is insufficient. Check fielded vessels, the
first citizen order, the first barracks and early shortages too.
If repeated lost combat orders remain, examine the spending and
availability at those sites before recommending a default.
Exclude the four controls from scoring and require them to be
unchanged. The separate fighter launch test is outside this
comparison.
