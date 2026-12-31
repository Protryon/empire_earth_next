# Let a cutter finish a trip until another job is ready

Classic now offers real vacancies to surplus cutters first. See
the [24-map result](#result-on-all-24-maps). The [earlier transfer
study](CLASSIC_CUTTER_TRANSFERS.md) tried the same idle-first idea
at `3daf66ff1f`. Food deposits fell 9.3% across 24 maps and the
army shrank. Check whether a town can still start new granaries
and fill fields as demand changes. The second policy gives a
cutter the first available job even when idle workers could take
it, leaving those workers available for construction.

## Work order

Classic can want another miner or farmer while every remaining
deposit is full or unsafe. Calling an active cutter home to fill
that opening can lead to a second order to gather at the very
same tree. The [single-worker test](CLASSIC_GATHER_RESETS.md)
showed how an extra stop can destroy a haul. Exempting active
cutters from reassignment altogether [cost games](CLASSIC_REASSIGNMENTS.md).

In the [economy](../../data/ai/classic_lua/econ.lua), offer a
productive surplus cutter to an actual vacancy. The first trial
let idle workers choose first. Leave the current job and position
counted at the old site until a new gather order succeeds. A
missing or unsafe job and a rejected order all leave the cutter
at work. Drop that offer at the end of this assignment pass. A
fallback job, boat trip or unfinished field cannot take it.

Use the existing limit on workers changing jobs. Retain wood
demand and one extra cutter. Skip workers already escaping shore
fire. The change starts in Copper for the ordinary land economy.
The [assignment tests](../../tools/classic_ai/cutter_jobs_tests.lua)
exercise the full pass, including the order receipt and both sites'
worker counts.

## Six selected trials

Compare `2f751e9ad7` with `3e3e92b977` against the same
`5303cb261f` opponent on 56902 P1, 56905 P2, 56907 P2, 56913 P1,
56920 P2 and 56922 P1. These starts were available from the gold
and metal studies. They end at 130 minutes or earlier victory.

In the first twenty minutes after the first change, stops went
from 817 to 166. Stops immediately followed by the same gathering
job went from 364 to 41. Of these, repeats within twelve seconds
without a deposit fell from 222 to 31. These comparisons use the
[accepted order history](../../tools/classic_ai/pilots/recovery/job_reassignments.py).
The engine can pick another tree on its own.

| At the last common sample | Mean change | Median | Pairs higher / lower |
| --- | ---: | ---: | ---: |
| Food | +3,301 | +3,129 | 4 / 2 |
| Wood | −1,585 | −2,027 | 2 / 4 |
| Gold | +1,352 | +1,269 | 5 / 1 |
| Iron | +1,830 | +1,249 | 4 / 2 |
| Deposits less stores | +10,347 | +7,991 | 6 / 0 |
| Workers | +26.8 | +30 | 5 / 1 |
| Army | +6.2 | +14.5 | 5 / 1 |
| Land citizen deaths | −17.7 | −14 | 3 / 3 |
| Military exchange | +5,132 | +5,125 | 6 / 0 |
| Exchange adjusted for income less stores | +7,890 | +6,355 | 6 / 0 |

At 56907 P2 an early loss became an unfinished game. Five pairs
stayed unfinished. At 56920 P2 the army shrank by 61 despite
improved exchange. These examples warrant fresh games.

## Comparison on 57901–57924

Run `071396c2e1` against `e14da131e0` with one reference mirror
and each replacement seat. Play Small Continental, balanced,
Medium, random civilizations, Standard Prehistoric, alternating
pairs of Low and High, through victory or minute 300. Keep the
PGO binary, game data, language and trace selection fixed.

* Confirm that first orders change in Copper or later. At twenty
  minutes after that change compare accepted stop and gather orders,
  repeats to the same site, and repeats without intervening deposits.
  Count all pairs again at their common finish.
* The main strategic measure is deposits less stores at common
  time. Separate each resource, metal and wood retained. Also check
  each town at fixed clocks, progress to Bronze and later ages,
  workers, civilian losses by job, army and raw and adjusted exchange.
* Keep all starts. Compare outcomes through minutes 150, 210 and
  300, map means and medians, uncertainty and the effect of removing
  either extreme. Inspect losses of army or sustained production even
  where other measures improve.

## Does the next job go to a cutter or an idle citizen?

The initial test changes both the stop order and the order in
which workers get a new job. Separate those decisions. In
`30fbfff04d`, offer still working cutters first. They originally
came from the end of the wood list. Skip this group for unfinished
farms, ferries and fallback jobs. Keep active cutters on the wood
list until the game accepts their transfer. Do not increase the
limit on workers changing jobs.

Use the six selected starts above again. Against the original
control, giving cutters first choice reduced rapid unpaid repeats
from 222 to 44 over the first twenty minutes. At equal time, it
improved iron plus gold in all six games and lost fewer citizens in all six. Five pairs finished at the time limit
in both runs. The defeat in the sixth became an unfinished game.

| Cutters first at matched time | Mean against original | Median against original | Mean against idle first | Median against idle first |
| --- | ---: | ---: | ---: | ---: |
| Iron plus gold | +2,907 | +2,876 | −160 | +282 |
| Deposits less stores | +6,195 | +4,750 | −4,856 | −3,130 |
| Workers | +42.5 | +39 | +12.8 | +24 |
| Army | +38.8 | +26.5 | +31.8 | +28.5 |
| Civilian combat deaths | −49.2 | −22 | −38.8 | −43 |
| Military exchange | +4,777 | +4,360 | −69 | +638 |
| Exchange adjusted for income less stores | +7,363 | +5,938 | −303 | +1,796 |

Each column uses the earlier end for the two specific policies.
Both versions that kept people at work reached minute 130 in
all six games. The original control lost 56907 before minute 130.
Compare the two directly instead of subtracting columns with
different endpoints.

Military losses were worth 2,664 less and payments for citizens
fell by 1,425 on average against idle first. Those two numbers
cannot identify purchases made to replace losses. In particular
the opponent also lost 2,733 less in military units, and one
game missed a large age payment. Keep separate measures of
spending, deaths, income, progression and army size.

### Second assignment order on the same 24 maps

Compare `2c16ce2927` to `e14da131e0` using the same specification
and seeds as the idle-first version. We had already seen one whole
map from the first test, 57907, when choosing this comparison.
Report all maps and a sensitivity check leaving 57907 out. Check
that the reference games match before comparing the two assignment
orders directly. Score each against the same original opponent and
then score their difference per seat through the earlier finish.
Use all three versions at a shared time for the spending breakdown.

Compare repeated orders, deposits, gold plus iron, civilian deaths
by job, workers, army, payments and military replacement costs.
Show a version of deposits less stocks that also deducts military
losses and the listed food price of killed land citizens. This
quantity cannot distinguish surviving buildings from ones already
destroyed or include the lost time of workers. Report the underlying
components, the three win horizons, separate means and medians and
sensitivity to individual maps.

## Where the difference comes from in the six selected starts

The first [changed orders](results/classic_pace_cutter_order_first.csv)
removed stops for 14 people. Of those, eight had received their
last order only 10.2 seconds earlier. Only one had last deposited
wood, and one had no previous deposit. In eight cases both versions
sent the same person to the same next job. Over the following twenty
minutes, [these people](results/classic_pace_cutter_order_workers.csv)
delivered 1,403 before and 1,197 with idle workers first. Their
deaths rose from three to five. The town's overall improvement
doesn't come from an immediate gain by those 14 workers.

A control at `03e97b18a5` keeps idle workers first and reintroduces
a stop before a confirmed transfer. The [orders over twenty
minutes](results/classic_pace_cutter_order_repeats.csv) count
every stop followed by the same gathering job. The short subset
has at most twelve seconds between orders and no intervening
deposit.

| Assignment | Stops | Same job | Short subset |
| --- | ---: | ---: | ---: |
| Original | 817 | 364 | 222 |
| Idle first | 166 | 41 | 31 |
| Cutters first | 186 | 65 | 44 |
| Stop before transfer | 252 | 32 | 27 |

The [pairwise comparisons](results/classic_pace_cutter_order_selected.csv)
use the earlier finish of each pair. For the next table, end all
four games at the same sample per start. Subtract military losses
at list price and 50 food per land citizen killed by an enemy
from deposits less stores. This is a rough measure of what
remains after losses. The [spending breakdown](results/classic_pace_cutter_order_spending.csv)
also lists actual payments.

| Mean through shared time | Deposits less stores | Military loss | Citizens killed | After losses | Paid for ages |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original | 80,228 | 22,249 | 99.5 | 53,004 | 20,344 |
| Idle first | 90,576 | 19,941 | 81.8 | 66,543 | 29,782 |
| Cutters first | 86,423 | 17,705 | 50.3 | 66,201 | 27,054 |
| Stop before transfer | 85,151 | 19,542 | 63.5 | 62,434 | 25,668 |

The mean gap between the two direct transfers shrinks from 4,153
to 342 after losses. Cutters first leads in four of six comparisons
after losses, with a median advantage of 2,892. Both improve on
the original in all six starts. Reintroducing a stop gives the
lowest short-repeat count but lowers military exchange in every
pair against idle first.

[Granary decisions](results/classic_pace_cutter_order_granaries.csv)
are a warning. From minutes 90 to 120 the original made 26 requests,
idle first 20, cutters first five and the stop control ten. A town
already farming enough may need fewer requests. Check actual plots,
staffing and food deposits on the independent panel before deciding.

## Result on all 24 maps

**Use the surplus cutter first** when the new job is real. If the new
order fails the cutter keeps working at the old tree. That change
eliminated about 85% of the short repeats and left more food and
metal available. The win rate remains uncertain.
A smaller army in some of the late games needs a separate response.

The frozen versions were `c898fc3cb5` for idle first and `f120ee0017`
for cutters first. The documentation commits leave the registered
scripts intact. Both trials repeated the original 24 games and
played two replacements on each map. The
[reference histories](../../tools/classic_ai/policy_ledgers.py)
matched in scripts, ticks and events. All 48 seats in each
comparison changed orders in Copper before Bronze. For cutters
first, the earliest difference was at minute 40.2, the median at
48.8 and the last at 66.8.

| Orders in the first 20 minutes after the change | Original | Idle first | Cutters first |
| --- | ---: | ---: | ---: |
| Stops | 8,380 | 1,823 | 2,220 |
| Stops followed by the same gather job | 3,529 | 278 | 495 |
| Within twelve seconds with no deposit | 2,484 | 198 | 362 |
| Fourth or later rapid repeat | 505 | 3 | 10 |

At the [matched finish](results/classic_pace_cutter_choice_repeats_end.csv)
short repeats fell from 9,444 to 805 with idle first and from 9,383
to 1,433 with cutters first. The original totals differ because
each replacement has its own end time. Counting only
[orders](results/classic_pace_cutter_choice_repeats20.csv)
would favor idle first.

### Where the workers went

At the [first different assignment](results/classic_pace_cutter_choice_first.csv)
both variants omitted a stop for the same 99 workers across the 48
seats. Over the [next twenty minutes](results/classic_pace_cutter_choice_receipts.csv)
those workers deposited 7,899 food in the original, 5,865 with idle
first and 8,116 with cutters first. Total deposits by the 99 were
12,211, 12,103 and 12,300. Nine, eleven and fourteen died. Tracking
these particular workers cannot explain the full town's later gain.

The [farm samples](results/classic_pace_cutter_choice_plots.csv)
contradict the worry raised by the six selected cases. From game
minute 90 to 120 the towns with cutters first requested 73 additional
granaries and placed 67 paid foundations, compared with 58 requests
and 63 foundations in the original. Some foundations fill earlier
requests or come from other buying rules. In this table each row
uses only seats where all three games reached the same sample.

| Minute | Seats | Staffed plots, original | Idle first | Cutters first | Food in preceding interval, original | Idle first | Cutters first |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 90 | 48 | 53.9 | 52.7 | 56.3 | 9,012 | 8,877 | 9,168 |
| 120 | 42 | 53.9 | 57.3 | 57.0 | 21,307 | 21,907 | 21,860 |
| 150 | 37 | 50.9 | 46.8 | 56.1 | 22,281 | 21,501 | 24,014 |
| 180 | 26 | 41.5 | 41.2 | 51.2 | 20,910 | 20,112 | 23,582 |

The first food interval starts at minute 75. Later intervals cover
30 minutes. Food includes fishing and hunting. At minute 120 the
three towns had 60.6, 63.6 and 63.4 completed plots on average.

### Towns at the same time

Each cell gives the mean change and the median map change. Average
the two seats on each map. The last column directly compares the
two replacements against their common opponent through the earlier
end of those two games. The first two columns stop at the earlier
end of the replacement and the original game. Each has 24 maps.

| Metric | Idle vs original | Cutters vs original | Cutters vs idle |
| --- | ---: | ---: | ---: |
| Deposits | −3,442 / +794 | +11,977 / +9,045 | +15,299 / +15,594 |
| Food | −3,620 / −1,645 | +6,499 / +2,461 | +8,856 / +7,579 |
| Gold | −585 / −20 | +969 / +360 | +1,941 / +1,007 |
| Iron | −196 / +334 | +719 / +777 | +1,599 / +1,439 |
| Wood in store | +321 / +2,137 | +2,244 / +3,631 | +1,408 / +731 |
| Deposits less stores | +1,415 / +2,540 | +2,651 / +2,804 | +1,100 / +1,059 |
| Workers | −3.3 / −3.25 | +4.1 / +4.25 | +10.1 / +13.25 |
| Army | −9.0 / −9.5 | −5.7 / −4 | +13.0 / +12.75 |
| Land citizen combat deaths | +14.6 / +23.5 | −12.6 / −23.75 | −28.4 / −20.5 |
| Military exchange | +807 / +1,383 | +945 / −849 | −882 / −2,911 |
| Exchange adjusted for income less stores | +74 / +1,846 | +1,389 / −1,778 | +551 / −1,742 |

Most extra deposits stayed in store. Against the original, cutters
first added 9,325 stored resources on average. Even with all stores
subtracted, the gain was positive on 15 maps. The 95% map bootstrap
interval is −2,101 to +7,340. Leaving out any one map gives means
from +1,429 to +4,003. Without 57907 the mean is +2,538 against
the original and +1,135 against idle first.

With [all three at a shared time](results/classic_pace_cutter_choice_direct_shared.csv),
cutters first gained 2,860 in deposits less stores relative to the
original. After subtracting military losses and 50 per civilian
combat death the mean gain was 3,393, median 2,825. On this clock
the military exchange fell on 17 maps, even though its mean rose
185. The army was nearly unchanged on average. At the
pairwise finish the smaller army matters. Keep the clocks separate.

Review the [paired data](results/classic_pace_cutter_choice_effects.csv),
[map estimates](results/classic_pace_cutter_choice_summary.csv),
[direct data](results/classic_pace_cutter_choice_direct_effects.csv)
and [direct estimates](results/classic_pace_cutter_choice_direct_summary.csv).
In the direct files previous means idle first. In the shared file
first means idle first and second means cutters first.

### Outcomes and the worst reversal

| Minute | Original wins / losses / open | Idle first | Cutters first |
| --- | ---: | ---: | ---: |
| 150 | 3 / 3 / 42 | 2 / 4 / 42 | 3 / 5 / 40 |
| 210 | 13 / 13 / 22 | 10 / 11 / 27 | 10 / 9 / 29 |
| 300 | 19 / 19 / 10 | 18 / 21 / 9 | 19 / 18 / 11 |

The [outcome scores](results/classic_pace_cutter_choice_outcomes.csv)
for cutters first rose on five maps, tied on 14 and fell on five.
See the [games](results/classic_pace_cutter_choice_games.csv).
At the pairwise [clock marks](results/classic_pace_cutter_choice_clock.csv)
the army was down 1.7 at minute 90 and up 4.5 at 120 on the
43 seats still playing at that mark. Each version reached
[Bronze](results/classic_pace_cutter_choice_ages.csv) in 47 seats.
At the finish, [combat deaths](results/classic_pace_cutter_choice_jobs.csv)
while cutting wood fell from 1,781 to 1,514, farming from 1,301
to 1,238, and mining metal from 1,299 to 1,147.

On 57921 P2 a win became a loss. At minute 90 the two armies were
both at 42. At minute 120 the replacement had lost 56 citizens to
combat against 72 in the original. It still had 39 troops against
63. By the shared finish the replacement had lost 369 more citizens
and had 177 fewer workers.

At [minute 154](results/classic_pace_cutter_choice_alarm21.csv)
the replacement had 14 troops, 1,085 gold and 1,770 iron. While
the home alarm was live, the age reserve blocked 33 orders on iron
and one on gold. At 160 it had one soldier and 24 blocked orders.
The reserve does not explain all the losses. The first Barracks
loss in that interval came at 157.6 and training continued at
other sites. Check whether paying defenders earlier helps.

A [screen for follow-up](results/classic_pace_cutter_choice_alarms.csv)
found 23 seats on 20 maps with a home alarm while advancing from
Bronze through Industrial, fewer than 24 troops, at least 12 land
workers, at least 200 food and 150 of each metal, and at least
three requests blocked by reserves. This counts opportunities.
An order still needs a suitable producer and a useful class.

### Check on the current policy

Replay 57901 P1 to 57906 P2, alternating seats, through minute 120
with Hafts and local hunts in both versions. Against `e04fb1f5dd`,
`056916279f` reduced [short repeats](results/classic_pace_cutter_choice_replay_jobs.csv)
from 326 to 107. [Food](results/classic_pace_cutter_choice_replay.csv)
rose on five seats, mean +3,611. Deposits less stores rose on four,
mean +1,802. Army size fell by 8.8 on average and one at the median.
All six pairs remained open. The shipped scripts at `5db434d842`
match the tested assignment logic.

Check `056916279f` against `e04fb1f5dd` on 58201–58224 using the
same 72-game design. Repeat the order checks, farm and job counts,
deposits less stores, raw and adjusted exchange, army and outcome
scores. Pay particular attention to age reserves during a losing
defense.

### Follow-up on 58201–58224

The command fix held up. Of [48 seat pairs](results/classic_pace_cutter_final_effects.csv),
47 changed. In those 47, the [short repeats](results/classic_pace_cutter_final_commands.csv)
fell from 7,019 to 2,205. Fourth or later repeats fell from 1,544
to 67. Each short repeat issues the same gather order again within
12 seconds of the previous one, with an intervening stop and no deposit.

At 150 minutes the candidate had four wins, six losses and 38 open
games. At 210 that was 16, 18 and 14. At 300 it was **22, 20 and six**.
[Three maps improved and two worsened](results/classic_pace_cutter_final_outcomes.csv)
by the last cutoff. The match results give little evidence either way.

| Measure at the paired end | Mean per map | Median per map |
| --- | ---: | ---: |
| Metal collected | +1,742 | +742 |
| Wood left in storage | +726 | +698 |
| Resources used | +3,824 | −176 |
| Land workers | −0.6 | +6 |
| Army | −6.7 | −5.8 |
| Civilian combat deaths | +5.6 | +8.8 |
| Military exchange | −1,215 | −676 |
| Exchange adjusted for resources used | −282 | −1,027 |

Count both seats on a map before taking the mean or median.
At minute 120 the 45 seats still comparable averaged 6.9 fewer
troops and 0.4 fewer staffed plots. At minute 150 only 34 remained.
Keep the [farm readings](results/classic_pace_cutter_final_fields.csv)
at their own horizons. The later survivors were a different group.

[The same alarm screen](results/classic_pace_cutter_final_alarms.csv)
found 260 qualifying reviews in 22 candidate seats on 19 maps.
Only two of those seats had fewer than six troops at the first
qualifying review. These are repeated opportunities during alarms,
not 260 distinct emergencies. Keep the job assignment fix and assess
reserve spending separately. See the [first orders](results/classic_pace_cutter_final_orders.csv),
[games](results/classic_pace_cutter_final_games.csv) and
[all paired statistics](results/classic_pace_cutter_final_summary.csv).
