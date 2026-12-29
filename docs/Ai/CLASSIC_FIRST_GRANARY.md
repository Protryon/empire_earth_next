# Pay for Irrigation at the first granary

## Decision and test plan

Irrigation is a standing order. Classic used to put it ahead of ordinary
training only at twelve staffed fields, and only in peacetime. A farmer
who starts work on the first plot can already use the bonus. Keep the
standing order. Check the payment and the timing directly. If another
policy pays for the speed with a serious loss elsewhere, revise the
savings or staffing policy and retain the purchase.

Compare `49da63bca0` with `606a379cee`, the [paid release](CLASSIC_PAID_UPGRADES.md).
Both use the same simulator, game data, script library and permissions.
The earlier free conversions are outside this comparison. Additional
mining and university priorities stay out of this change. Freeze before
opening maps 53401–53424. Use Small Continental, Standard starts from
Prehistoric, 600 population per player, random civilizations, twelve Low
and twelve High. Play the previous policy against itself, then replace
each seat separately against the same opponent. Keep both seats and
every map, including early losses and games without a granary. Check
the starting state, shared orders and checksums through the last sample
before the first different order. The map is the sampling unit.

* Compare accepted Irrigation orders by five minutes after Copper.
  Separate towns that never reach Copper or have a shorter observation
  window. Verify receipts, the time from the first ready granary and
  the quoted price. Report missed orders and refusals.
* Check food deliveries and worker survival at minutes 90 and 120.
  In particular the hold could delay hiring or keep new fields idle.
  Check progress through ages, iron, actual spending, unspent wood,
  army size and strength, and both raw and economy-adjusted military
  exchange at matched game times. Report reductions even if more
  food came in.
* Compare outcomes at 150, 210 and 300 minutes. Keep each timeout
  open. Report mean and median effects, direction counts, weakest
  quarter, resampling interval, sign test and the range omitting one
  map at a time. Separate evidence of a better opening from any
  claim about wins.

The short development tests use 53101–53116 with alternating changed
seats and a 120-minute cap. The restricted three-player checks use
52401–52408 and the [Game 6 start](CLASSIC_GAME_6_REMATCH.md).
Those checks do not contribute to the 24-map result.

## Rule

[Purchasing](../../data/ai/classic_lua/purchasing.lua) checks for
Irrigation before routine orders on each pass, even with no farmers,
a home alert or another age planned. It uses the player's actual
technology, producer, price and queue. It retries after a refusal or
loss of the producer. Only completed research ends the check.

During a Standard land opening, after paying for Copper, allow up
to three minutes to save the cost of a granary plus Irrigation.
Release the building cost when construction begins. A foundation can
protect the technology budget for up to 90 seconds. At a ready granary,
protect enough for the purchase, except for worker recovery below twelve
land citizens and the cost of starting farms. The simulator charges
for [the first work on a new plot](../../crates/ee_sim/src/units/goals/build.rs).
If the town has the food and lacks the wood, give research up to 90
seconds before sending builders to start more fields. Keep working
completed fields and plots already underway.

See the [first granary tests](../../tools/classic_ai/irrigation_tests.lua)
and the [log reader](../../tools/classic_ai/upgrade_orders.py).
`irrigation.ready` records the stock and price. The reader matches
`irrigation.paid` to an accepted order for the same seat, technology and
millisecond. A zero `irrigation_wait_ms` means the first opportunity.
An empty column means the order had no such notice.

### Check a playtest

Use the AI's player number in the log. For example, for player two
in a local game, run

```sh
python3 tools/classic_ai/upgrade_orders.py --irrigation --seat 2 game.log
```

Each `irrigation.ready` begins a row. This keeps the first opportunity
visible even when the player loses a granary and starts over. The
reader checks the payment notice against an accepted order and the
reported wait. An unpaid row keeps its initial conditions and refusals.

* `wait_ms` measures the full time from readiness until payment.
* `funded_wait_ms` starts at the first observed affordable food and
  wood balance during that window. It can include a later shortfall.
  A zero means both events happened on the same game tick. A blank
  means the log lacks one of the observations.
* `charged_food` and `charged_wood` report the observed balance change
  only when both snapshots come from the payment tick. A blank
  requires a separate spending check. It says nothing about the price.

The [working crew comparison](CLASSIC_WORKING_TOOLS.md) also works
with `--irrigation --panel` and the path to the scored games directory.
The reader agreed with the archived payment times in all 96 seats.
In each arm 34 of 48 had same-tick balances, all showing 75 food and
75 wood. The separate spending check covered the other 14. On the
restricted Game 6 replay the wait was 17,365 ms in all and 567 ms
from the first affordable balance.

## Competing budgets

On the Game 6 start two reservations could each keep the other from
spending. With the university fund active at Copper, the construction
queue could reject the first granary even though it had enough wood.
[The regression case](../../tools/classic_ai/irrigation_tests.lua)
holds 140 wood and asks for a 100-wood granary. Let that building use
the fund set aside for it. Keep saving for the university afterwards.

Check the corrected code at `e1133327cd` against the same paid release
on eight additional maps, 53501–53508, under the same protocol. Report
separately. Check time from Copper to the start of the granary as well
as time to pay for Irrigation once it is ready. An earlier granary may
delay the university and Bronze. The original 24 maps remain a test of
the first version.

## What took so long?

On the [development starts](results/classic_pace_irrigation_pilot.csv),
15 of 16 towns reached Copper. A standing request alone still waited a
median 205 seconds after the first ready granary. Most towns spent
their food on workers and their wood on plots as it arrived.

| Savings rule | Towns reaching Copper | Median wait after granary | Paid within five minutes of Copper |
| --- | ---: | ---: | ---: |
| Request at first ready granary | 15 | 205 s | 9 |
| Protect the price from the foundation | 15 | 64 s | 14 |
| Also defer new plots briefly when only wood is short | 15 | 37 s | 15 |
| Protect the price from the advance, leave plots alone | 15 | 17 s | 14 |
| Combine both on the first eight starts | 7 | 0 s | 7 |

## First comparison

[All 48 changed seats](results/classic_pace_irrigation_first.csv) reached
Copper, ordered Irrigation and paid the normal 75 food and 75 wood.
There were no refusals. The previous strategy paid in 45 seats. Purchases
in the first five minutes of Copper rose from **1 to 47**. Among buyers
the median time from Copper fell from 926 to 62 seconds.

* At the first ready granary 20 could pay immediately. The other 28
  needed wood. The median wait was 2.55 seconds, the maximum 109.30.
  All orders came within 965 ms of the first affordable logged balance.
* [The receipts](results/classic_pace_irrigation_receipts.csv) match
  an accepted research order for the same player, technology and time.
  [Balances](results/classic_pace_irrigation_balances.csv) fell by the
  quoted price in all 48. The previous balance had the same timestamp
  in 30 cases. In the other 18 it was up to 965 ms earlier. Of those,
  17 also had a spending interval with exactly that research debit.
  One interval included other research.
* [Replay 53411, second seat](results/classic_pace_irrigation_retest.csv)
  isolated the university conflict. The first different command started
  the granary 114 seconds after Copper, down from 647. Payment came at
  174 seconds instead of 682. On 53419, second seat, both versions
  started the granary in under a second and waited 109 seconds after
  completion for wood. The orders and recorded checksums matched through
  minute 90.

### Does a farmer actually gain?

[The installed effect](../../data/db/dbeffects.csv) subtracts 15% of
the class farm gathering time. The [attribute mapping](../../crates/ee_sim/src/tech/effects.rs)
selects [the farm slot](../../crates/ee_sim/src/units/classes/unit_class_fields.rs).
Travel and other delays still count toward the time between deliveries.

Use the previous policy to observe farmers already at work before
Irrigation. Compare consecutive full loads of 15 food from the same
citizen to the granary that accepted research. Require at least two
complete intervals in each of two ten-minute windows, ending at the
order and starting one minute later. Stop at the next plow order or
the common game cutoff. [All 138 workers](results/classic_pace_irrigation_trips.csv)
across 24 seats on 20 maps had shorter median intervals afterwards.
There were 568 intervals before and 796 after. The median reduction per
worker was **17.16 seconds**. This is a check on the local effect.
The sample selects continuing workers and says little about how many
plots the strategy keeps staffed.

### What do the duels say?

[The first two hours](results/classic_pace_irrigation_rollup.csv) show
little aggregate food change. Five pairs ended before minute 120.

| Game minute | Seats | Food delivered | Iron delivered | Land citizens | Army | Citizens killed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 90 | 48 | +0.9% | −0.1% | +1.0 | −0.02 | −0.67 |
| 120 | 43 | +0.02% | −0.1% | −2.7 | +2.1 | +0.9 |

At the last [common samples](results/classic_pace_irrigation_effects.csv),
food fell 2.2%, iron rose 1.0%, gold rose 1.4% and unspent wood
rose 10.2%. Deliveries less stock growth rose 1.3%.
[Gross payments](results/classic_pace_irrigation_payments.csv) rose
1.7%, with 6.6% more on advances and 1.4% less on soldiers.
The map mean and median gains in raw military exchange were 1,714 and
1,183. After adjusting for relative production less stock growth they
were 2,065 and 1,129. Raw exchange rose on 14 of 24 maps. The weakest
quarter averaged a loss of 4,884 on that measure.

Workers fell 1.8%, army size fell 3.3% and reported strength fell
43.1%. Three long games (53401 second seat, 53422 first seat and
53417 second seat) account for 88% of the net strength decline.
The first two timed out with 16 and 10 troops. The last was a loss.
[Map summaries](results/classic_pace_irrigation_summary.csv) include
median, direction, leave-one-out and weakest-quarter results.

| Minute | Wins | Losses | Open | Mean margin | Median |
| --- | ---: | ---: | ---: | ---: | ---: |
| 150 | 7 | 6 | 35 | +0.021 | 0 |
| 210 | 14 | 13 | 21 | +0.021 | 0 |
| 300 | 17 | 18 | 13 | −0.021 | 0 |

The final [map margin](results/classic_pace_irrigation_outcomes.csv)
had a 95% resampling interval of −0.167 to +0.125, with three positive
maps, 17 ties and four negative. [The 72 games](results/classic_pace_irrigation_games.csv)
include the unchanged mirrors. Wins remain unresolved.

## Corrected release

On the eight additional maps, all **16 of 16** bought within five
minutes of Copper, compared with zero on the paid control. Median
time from Copper to construction fell from 39.4 to 1.6 seconds, and
time to payment fell from 973 to 46.5 seconds. The slowest payment
came after 127.2 seconds. Eight towns had the funds at completion. The
other eight needed wood. Median wait at the building was 3.06 seconds.
Every receipt matched a 75 food and 75 wood debit within 965 ms of the
first observed affordable balance. There were no refusals. The command
and previous balance shared a timestamp in 12 cases.

| Game minute | Seats | Food delivered | Iron delivered | Land citizens | Army | Citizens killed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 90 | 16 | +0.3% | +0.1% | −3.8 | +4.4 | +4.8 |
| 120 | 14 | +0.3% | −0.6% | −1.1 | −18.1 | +7.1 |

At 120 minutes the two panels had 4.47 and 3.21 fewer staffed fields
per seat respectively. [Field counts](results/classic_pace_irrigation_towns.csv)
are snapshots at the named minute. Faster work on the occupied plots
can coexist with flat food totals. Review jobs and access to fields
before drawing any conclusion about a player's overall food supply.

At the last common sample on these eight maps, iron rose 2.8%, gold
1.8%, nonwood deliveries 1.0%, net spending 2.2% and gross payments
2.3%. Unspent wood rose 20.8%. The army was 9.1% smaller and reported
strength more than doubled. This reversal from the first panel argues
for looking at composition and losses as well as the strength score.
Raw military exchange fell on seven maps (mean −586, median −2,255).
Adjusted exchange rose by 295 on average but fell by 3,268 at the
median. Just two maps improved on that measure.

The corrected policy had one win, one loss and 14 open at minute 150,
then 3, 6 and 7 at 210 and **5, 7 and 4** at 300. Final map margin
averaged −0.125, median zero, with a 95% interval of −0.50 to +0.25.
All 96 games across the two panels ran without script errors or
starting-state mismatches. Read the rows marked `corrected` for this
version. Keep the purchase for its direct effect. Neither panel
establishes better chances of winning.

## Restricted Blue and the defense problem

Use [the same Blue seat](CLASSIC_GAME_6_REMATCH.md) with automatic
garrison filling and unrestricted map sight turned off. The two
computer opponents kept their normal permissions and the paid
release. These are simulated games with the same start.
The [matching reports](results/classic_pace_irrigation_restricted_orders.csv)
use `control` for the paid predecessor and `before_fix` for the first
Irrigation version. Both compare against the corrected version.

The first report used total positive stock credits in this section.
These include [queue refunds](CLASSIC_GAME_6_REMATCH.md#distinguishing-food-collection-from-queue-refunds).
The corrected tables keep these columns and add the simulator's
cumulative collection series. The duel delivery, command and timing
results above are unchanged.

* The Game 6 start reached Copper at minute 42.77 on all three.
  Construction began at 47.87 on the control, 52.00 before resolving
  the budget conflict and 43.68 after. Payment came at 63.97, 53.33
  and 44.63 respectively. The corrected policy reached Bronze 3.6
  minutes later than the control. At 150 minutes, actual food collection
  rose from 62,169 to 64,576 and iron from 30,167 to 30,918. The
  corrected policy had 203 land citizens, five boats and 63 staffed
  plots. The human had 247 land citizens, nine boats and 77 staffed
  plots. The older human log only shows stock credits of 66,212 food
  and 35,808 iron. On the same basis the AI received 66,811 and
  32,433. The human's exact collection is unknown.
* Across 52401–52408, the [same starting configurations](results/classic_pace_irrigation_restricted.csv)
  gave a median payment time of 70 seconds from Copper instead of
  945. The first granary started earlier on all eight. Bronze came
  0.62 minutes later on average. Compare at minute 150 except on
  52406, where 135 was the last shared 15-minute sample.
  Food collection fell 2.0%, iron 7.6%, gold 9.1% and army size 23.8%.
  Collection less positive stock growth fell 2.6%.
  Civilian deaths rose from 629 to 1,228. Six of eight seats got worse.
* In [ten-minute windows](results/classic_pace_irrigation_pressure.csv),
  deaths to players at least one epoch ahead rose from 275 to 859.
  Those to players two or more ahead rose from 110 to 373. Use the
  killer's epoch at the time of death. An old unit can belong to an
  advanced player. The short game is cut at minute 130 for this table.
  All its observed deaths by 135 are included. This association alone
  cannot tell whether a slower advance exposed workers or a lost crew
  slowed the advance.

Test a Copper force that the town can replace at its current income,
before the usual Bronze standing orders. Track when the town can no
longer afford an advance, and whether the army bought with that money
survives. The earlier [mine, cutter and replacement tests](CLASSIC_PAID_RECOVERY.md)
explain why checking queues more often is insufficient.
