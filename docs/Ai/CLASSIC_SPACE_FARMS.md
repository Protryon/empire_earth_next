# Space Age farms and workers

**Current rule.** When automatic food runs low, give one granary
up to three minutes of wood priority. Stop for unfinished plots
or a granary under construction. [The integrated comparison](#results-with-the-ship-reserve-and-corrected-construction)
kept combat ships in production and improved match results.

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

### Budget results before the fixed-site change

**Six maps improved and 18 tied.** The seat records at 300
minutes changed from 16 wins, 16 losses and 16 unfinished games
to 21, 12 and 15. All 48 seats changed orders. The mean change
in the two-seat result per map was +0.188 on the −1 to +1
scoring scale. The median and the mean of the weakest quarter
were both zero. The two-sided sign test on the six non-ties gives
0.031. Omitting any one map left +0.152 to +0.196. Three maps
improved in each terrain and three in each starting budget.

| 12 maps each | Mirror W/L/open | Reserve W/L/open | Mean change | Median |
| --- | ---: | ---: | ---: | ---: |
| Continental | 8/8/8 | 10/6/8 | +0.167 | 0 |
| Planets Earth | 8/8/8 | 11/6/7 | +0.208 | 0 |
| Standard High | 7/7/10 | 12/7/5 | +0.208 | 0 |
| Standard Low | 9/9/6 | 9/5/10 | +0.167 | 0 |

All 84 games matched their instrumented repeats on 1,069,931
checks and 2,209,617 commands. The largest step charged 1,685,305
instructions. All eight control comparisons were identical.
[The premature timing rejection on 49246](CLASSIC_COVERAGE.md)
was resolved from the original driver report and repeated game.
Both changed seats stayed open on that map. Excluding it leaves
15/15/16 against 21/12/13. The mean is +0.196 across 23 maps,
with six improvements, 17 ties, median zero and no losses by map.

Read the [paired observations](results/classic_granary_budget.csv)
as mirror → reserve. Each column sums 48 paired seats, except
for the percentage of active samples with a building after minute
ten. Use the earlier of the two finishes and the column horizon.
Allow the first second after a minute boundary for a sample.
Orders count accepted requests. Spending uses actual debits
through the last spending report. Civilian losses count citizen
kills on the map by the other seat. Ships seen counts seats that
had a corvette, capital ship or fighter, including parked fighters.
The last three rows recompute the income adjustment after
discounting the named stock increases on both sides. The tables
round from the exported observations.

| Two seats per map | 30 min | 90 min | Common finish |
| --- | ---: | ---: | ---: |
| Active samples below 50 food | 96.2% → 88.0% | 52.4% → 30.6% | 32.1% → 15.9% |
| Granary orders | 93 → 163 | 140 → 241 | 176 → 268 |
| Settlement orders | 298 → 318 | 581 → 571 | 980 → 928 |
| Citizen orders | 2,895 → 3,655 | 6,658 → 6,486 | 12,208 → 11,448 |
| Land workers | 2,970 → 3,612 | 3,668 → 3,846 | 2,725 → 3,135 |
| Army | 653 → 855 | 2,746 → 4,099 | 3,146 → 5,527 |
| Food earned | 126,657 → 188,060 | 762,789 → 1,374,389 | 1,687,752 → 2,900,230 |
| Food in store | 2,217 → 10,205 | 91,517 → 543,640 | 162,630 → 1,122,287 |
| Food spent | 153,310 → 205,425 | 698,918 → 858,849 | 1,555,762 → 1,808,113 |
| Food spent on soldiers | 19,640 → 36,590 | 383,526 → 549,580 | 979,629 → 1,262,838 |
| Wood in store | 6,394 → 12,335 | 664,336 → 830,408 | 894,998 → 1,280,066 |
| Wood spent | 262,655 → 297,307 | 1,208,547 → 1,269,141 | 2,245,191 → 2,051,341 |
| Gold earned | 68,570 → 77,126 | 548,863 → 627,641 | 1,278,484 → 1,376,941 |
| Iron earned | 107,957 → 111,786 | 606,038 → 675,357 | 1,336,824 → 1,475,795 |
| Gold spent | 51,310 → 54,601 | 471,849 → 516,691 | 1,139,215 → 1,095,582 |
| Iron spent | 79,040 → 89,127 | 598,408 → 668,865 | 1,331,793 → 1,461,635 |
| Soldier spending | 139,960 → 168,790 | 1,552,437 → 1,828,926 | 3,727,176 → 3,968,714 |
| Opponent soldier spending | 139,960 → 133,525 | 1,562,169 → 1,452,475 | 3,976,730 → 3,524,648 |
| Hulls ordered | 0 → 0 | 17 → 13 | 26 → 24 |
| Fighters ordered | 0 → 0 | 4 → 5 | 14 → 10 |
| Seats with combat ships seen | 0 → 0 | 4 → 5 | 8 → 10 |
| Citizen deaths | 33 → 60 | 2,397 → 1,904 | 8,056 → 6,755 |
| Opponent citizen deaths | 33 → 72 | 2,348 → 3,264 | 6,422 → 7,569 |
| Military exchange | 0 → 615 | 8,225 → −75,135 | 168,450 → −252,945 |
| Adjusted for income | 0 → 4,587 | 3,843 → 279,984 | −37,768 → 354,344 |
| Discount stored wood | 0 → 4,587 | 5,554 → 247,699 | 10,304 → 318,942 |
| Discount stored wood and food | 0 → 4,608 | 5,815 → 126,434 | 10,380 → −31,741 |
| Discount all stored gains | 0 → 4,997 | 6,252 → 111,098 | 66,892 → −23,415 |

**The useful gain came early.** At 30 minutes the new towns
spent 52,115 more food and hired 760 more citizens. By 90
minutes about 73% of extra food had accumulated in storage, but
spending on soldiers was up 18%. The opponent had 848 fewer
workers and spent 109,694 less on soldiers. The reserve
armies lost an additional 131,100 in military value and killed
916 more citizens. The income-adjusted trade was still positive
after discounting stock gains at 90 minutes. At the common
finish that no longer held. Across the whole match, opponent
soldier spending fell by 452,082. There was less enemy military
investment available to destroy. Keep the worse raw exchange
visible as a tactical cost.

**Five ties conceal changes of outcome.** On 49241 and 49246
the old winner and loser both stayed open. On 49251 and 49254
a pair of open results became a win and a loss. On 49255 the
winner flipped in each direction. In seat one at the 90-minute
check the reserve had 158 more citizen deaths, 103 fewer soldiers
and 11,718 less metal. Seat two killed 207 more citizens while
losing 39 fewer. The strongest clean turnarounds were 49252 seat
two and 49253 seat one. The latter went from a loss at minute
60 to a win at minute 294. On 49235 both open seats became wins.

On 49233 seat one a fighting ship appeared at minute 141 instead
of 75. On 49235 seat two and 49249 seat one the reserve won
without matching the earlier ship. It also had fewer hull orders
in total. Check for lost ships again on the repaired planner.

### Budget results with repaired construction

**Seven maps improved, 15 tied and two declined.** The record
changed from 12 wins, 12 losses and 24 open games to 16, 10
and 22. The map mean rose by 0.125. The median stayed at zero.
The weakest quarter averaged −0.167 and dropping any map
left +0.087 to +0.152. The two-sided sign probability was 0.180.
This suggests a benefit with considerable uncertainty. Both
terrains contributed but on planets the AI also dropped five
first combat orders.

| 12 maps each | Mirror W/L/open | Reserve W/L/open | Mean change | Median |
| --- | ---: | ---: | ---: | ---: |
| Continental | 5/5/14 | 5/2/17 | +0.125 | 0 |
| Planets Earth | 7/7/10 | 11/8/5 | +0.125 | 0 |
| Standard High | 4/4/16 | 7/5/12 | +0.083 | 0 |
| Standard Low | 8/8/8 | 9/5/10 | +0.167 | 0 |

All 48 test seats changed orders. The 84 ordinary games and
their instrumented repeats agreed on 1,158,580 checks and
2,333,148 commands. The peak step was 1,608,612 instructions.
The eight control comparisons were identical. On 50310 seat two
the old collector rejected the last census. The original
report and final check give 3,540,416 ms and a win. The census
was 30,361 ms earlier. The [terminal check](CLASSIC_COVERAGE.md)
accepted the preserved game and repeat. Dropping the entire
map gives +0.109 on 23 maps.

| Two seats per map | 30 min | 90 min | Common finish |
| --- | ---: | ---: | ---: |
| Active samples below 50 food | 96.7% → 86.9% | 48.0% → 30.4% | 26.2% → 13.1% |
| Granary orders | 85 → 159 | 143 → 230 | 176 → 241 |
| Settlement orders | 326 → 333 | 600 → 589 | 1,034 → 1,048 |
| Citizen orders | 2,961 → 3,665 | 6,047 → 5,969 | 11,696 → 11,922 |
| Land workers | 2,989 → 3,604 | 3,378 → 3,801 | 2,406 → 3,010 |
| Army | 585 → 911 | 2,492 → 3,294 | 3,329 → 4,334 |
| Food earned | 121,842 → 182,035 | 767,041 → 1,363,476 | 1,910,883 → 3,264,022 |
| Food in store | 1,347 → 8,083 | 102,648 → 558,731 | 244,434 → 1,234,973 |
| Food spent | 149,025 → 201,802 | 691,913 → 833,725 | 1,695,089 → 2,059,969 |
| Food spent on soldiers | 15,700 → 36,360 | 414,314 → 554,652 | 1,155,266 → 1,497,826 |
| Wood in store | 10,748 → 9,367 | 769,144 → 952,819 | 1,107,998 → 1,364,642 |
| Wood spent | 269,922 → 300,386 | 1,203,896 → 1,288,497 | 2,327,248 → 2,415,584 |
| Gold earned | 74,193 → 80,305 | 606,668 → 674,849 | 1,609,265 → 1,790,114 |
| Iron earned | 103,575 → 112,390 | 591,622 → 659,563 | 1,579,032 → 1,722,068 |
| Gold spent | 57,008 → 55,765 | 518,951 → 567,266 | 1,431,492 → 1,578,663 |
| Iron spent | 80,285 → 93,130 | 586,574 → 654,203 | 1,575,156 → 1,717,144 |
| Soldier spending | 143,170 → 180,100 | 1,605,303 → 1,846,816 | 4,398,863 → 5,045,559 |
| Opponent soldier spending | 143,170 → 145,135 | 1,594,098 → 1,507,316 | 4,603,390 → 4,359,687 |
| Hulls ordered | 0 → 0 | 10 → 9 | 28 → 28 |
| Fighters ordered | 0 → 0 | 6 → 2 | 14 → 20 |
| Seats with combat ships seen | 0 → 0 | 3 → 2 | 9 → 9 |
| Citizen deaths | 70 → 79 | 1,992 → 1,403 | 7,636 → 7,070 |
| Opponent citizen deaths | 70 → 44 | 1,987 → 3,112 | 7,108 → 10,180 |
| Military exchange | 0 → 1,050 | −12,975 → −104,800 | 104,890 → −425,145 |
| Adjusted for income | 0 → 4,361 | −10,244 → 252,713 | −66,247 → 360,274 |
| Discount stored wood | 0 → 4,334 | −9,748 → 209,483 | −33,518 → 319,613 |
| Discount stored wood and food | 0 → 4,317 | −9,966 → 79,882 | −51,714 → −137,927 |
| Discount all stored gains | 0 → 4,461 | −9,671 → 64,243 | −1,793 → −77,601 |

At minute 90 the reserve produced 596,435 extra food. About
76% accumulated in stores. The towns also spent 141,812 more
food and 241,513 more on soldiers. At this point they lost
589 fewer civilians and killed 1,125 more. At the common finish
they still had more workers and soldiers. Their armies had
lost 454,290 more and destroyed 75,745 less in military value.
Even the income adjustment was worse at the end after subtracting
stored gains. Part of the difference in targets is visible in
the opponent’s 243,703 lower spending on soldiers.

**The changes of result on individual seats matter.** The
second player on 50301 lost a win and the first gained one.
On 50302 and 50304 both previous decisions became time limits.
Two open games became wins on 50307. The second seat on 50310,
50312 and 50313 also converted a time limit into a win. On
50315, player one went from open to lost. On 50320, player one
went from a win to a loss and player two from a loss to open.
On 50321 and 50322 the second player held out to the limit
instead of losing. On 50323, two open games became a win for
the first player and a loss for the second. Player one on
50324 converted an open game to a win.

**Nine first combat orders on each side hid five losses.**
50301 P2, 50311 P2, 50313 P1, 50315 P1 and 50319 P2 no longer
reached one by the common finish. The gains were 50301 P1,
50311 P1, 50315 P2 and both players on 50323. The same seats
lost and gained an observed combat vessel. The reserve still
produced the first citizen and barracks orders on every seat.
The latest barracks order moved from the opening to minute 24.
Keep the first ship budget in the integrated check.

### Results with the ship reserve and corrected construction

**Use the granary reserve in Standard games with automatic farms.**
The [new panel](results/classic_granary_budget.csv) has 24 independent
maps and two candidate seats per map. The mirror produced 13 wins,
13 losses and 22 time limits across those seats. The trial produced
19 wins, nine losses and 20 time limits. Twelve maps improved, ten
tied and two declined. The mean map score rose 0.208, median +0.25,
with a two-sided sign probability of 0.0129. Leaving out any one map
gave +0.196 to +0.239. The weakest six averaged −0.167.

| Twelve maps per row | Prior W/L/open | Trial W/L/open | Mean | Median |
| --- | ---: | ---: | ---: | ---: |
| Continental | 7/7/10 | 10/7/7 | +0.125 | 0 |
| Planets Earth | 6/6/12 | 9/2/13 | +0.292 | +0.5 |
| Standard High | 6/6/12 | 8/4/12 | +0.167 | +0.25 |
| Standard Low | 7/7/10 | 11/5/8 | +0.250 | +0.25 |

Both map types and both resource settings improved in aggregate.
Seven time limits became wins and three became losses. Five losses
and three wins became time limits. Three losses became wins and
one win became a loss. The remaining 26 results held. All 48
scored seats changed commands. Eight control seats repeated 18,304
ticks and 38,782 orders. All 168 runs including instrumented repeats
completed without a script or budget failure.

The following totals use the same paired cutoffs as the earlier tables.
All pairs reached minute 30, 42 reached minute 90 and 12 ran together
to minute 300. Earlier endings stay in the totals at the shared finish.

| Two seats per map | 30 min | 90 min | Common finish |
| --- | ---: | ---: | ---: |
| Active samples below 50 food | 95.3% → 57.6% | 48.3% → 16.1% | 28.2% → 6.7% |
| Granary orders | 89 → 218 | 134 → 245 | 190 → 255 |
| Settlement orders | 365 → 370 | 637 → 631 | 1,134 → 1,038 |
| Citizen orders | 3,094 → 4,618 | 6,273 → 6,177 | 12,888 → 12,825 |
| Land workers | 3,129 → 4,501 | 3,483 → 3,984 | 2,557 → 3,351 |
| Army | 720 → 1,108 | 2,577 → 3,920 | 3,593 → 7,270 |
| Food earned | 138,037 → 284,590 | 796,670 → 1,653,807 | 2,013,897 → 3,841,825 |
| Food in store | 1,742 → 38,341 | 103,246 → 752,806 | 256,079 → 1,657,934 |
| Food spent | 164,885 → 273,119 | 721,984 → 928,829 | 1,787,948 → 2,214,291 |
| Food spent on soldiers | 20,585 → 56,670 | 422,577 → 629,544 | 1,170,923 → 1,590,408 |
| Wood in store | 8,349 → 10,783 | 675,459 → 983,894 | 1,083,251 → 1,535,868 |
| Wood spent | 272,207 → 335,434 | 1,195,445 → 1,304,823 | 2,302,422 → 2,284,638 |
| Gold earned | 77,415 → 95,247 | 613,747 → 735,647 | 1,643,662 → 1,956,054 |
| Iron earned | 105,480 → 118,054 | 624,653 → 704,981 | 1,567,512 → 1,857,594 |
| Gold spent | 53,399 → 56,214 | 521,576 → 591,241 | 1,327,978 → 1,380,651 |
| Iron spent | 77,447 → 90,829 | 615,561 → 697,191 | 1,537,647 → 1,691,886 |
| Soldier spending | 148,420 → 184,770 | 1,660,474 → 2,025,198 | 4,296,145 → 4,905,484 |
| Opponent soldier spending | 148,420 → 158,405 | 1,698,284 → 1,573,057 | 4,566,163 → 4,108,509 |
| Hulls ordered | 0 → 1 | 33 → 26 | 55 → 40 |
| Fighters ordered | 0 → 0 | 25 → 27 | 48 → 51 |
| Seats with combat ships seen | 0 → 0 | 21 → 22 | 23 → 24 |
| Citizen deaths | 51 → 79 | 2,153 → 1,377 | 8,632 → 7,640 |
| Opponent citizen deaths | 51 → 43 | 2,035 → 3,711 | 6,978 → 9,460 |
| Military exchange | 0 → 2,730 | 22,180 → −140,025 | 171,610 → −358,780 |
| Adjusted for income | 0 → 11,429 | 36 → 366,773 | −22,204 → 751,510 |
| Discount stored wood | 0 → 11,429 | 383 → 303,221 | 4,112 → 708,585 |
| Discount stored wood and food | 0 → 11,051 | −430 → 101,679 | −22,532 → 143,585 |
| Discount all stored gains | 0 → 10,358 | −3,000 → 66,674 | 43,264 → 89,901 |

At minute 90 the reserve added 857,137 food, of which much remained
in storage. The actual increase in food spending was 206,845.
Soldier purchases across all resources rose by 364,724. By the
common finish, soldiers still lost more value than they killed.
This is an economic win. The raw exchange remains a warning about
how those troops fight.

These totals use the economy samples, including food credited
automatically by robotic farms. The deposit log alone misses most
of it. As a sensitivity check, counting only logged deliveries
and discounting all gains in storage gave a worse adjusted
exchange at the common finish, +23,151 to −98,659. It still
gave a better net lead after losses, −72,211 to +91,266.
The actual match outcomes use neither valuation.

All 23 planet seats with a previous combat order kept one by
the common finish and 51115 p1 gained one. All 24 also showed
a combat vessel. Median first order fell from 45.3 to 40.4
minutes, including the additional seat. Three orders slipped by
at least fifteen minutes. On 51103 p2 and 51123 p2 the delays
were roughly 45 and 61 minutes and both pairs ran to the limit.
On 51111 p1 the delay was eighteen minutes and the loss became a
time limit. The first citizen and first barracks orders survived
in all 48 comparisons. Eleven barracks orders came later, the
latest at 32.2 minutes. This is a real opening cost.

The comparison uses Standard Space starts. The rule also applies
when a town advances into these conditions. The result gives no
estimate for that transition. Deathmatch, fishing economies
and ordinary manual farms keep their existing budgets.
