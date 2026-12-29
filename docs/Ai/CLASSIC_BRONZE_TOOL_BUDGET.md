# Saving for mining tools during the Bronze advance

**Trial only.** Leave the current spending order in place. The
[fresh comparison](#fresh-comparison-and-decision) found faster
early payments and smaller armies at minute 120. Tests and gameplay
for the trial are available in `18d12ca742`. The release returns
to the existing policy in `295da65329`.

## Question and decision rule

Classic already [pays for Irrigation immediately](CLASSIC_FIRST_GRANARY.md)
and [prioritizes productive crews](CLASSIC_WORKING_TOOLS.md). On the
restricted Game 6 start the first metal upgrade still waited almost
22 minutes after Bronze. The town paid for the advance with one food
left. During the transition it continued spending income on other work.

Test reserving the live food and wood price of **one** mining upgrade
while that town is advancing. Compare `18d12ca742` to `fccc64186b`,
whose player is unchanged since `82de7bc218`. The earlier free unit
and tower conversions are absent on both sides. Keep the simulator,
permissions and opponent fixed. Neither the price nor the speed of
research changes. The normal queue still pays for each technology.

* Measure the number of switched seats with **both** Hardened Chisel
  and Metal Working accepted in the first two game minutes of Bronze.
  Include all seats, and report the subset with a full two minutes.
  Repeat at five minutes. Report the times of each payment, the first
  difference in orders, the number of plans, arrivals and missed orders.
  Check that the Copper Irrigation orders and charges remain intact.
* Check whether earlier payments produce more iron and gold by minutes
  90 and 120. A reserve can cost the town soldiers, fields or new workers
  at a vulnerable time. Check deaths, staffing, food, strength, the
  next advance and both measures of military exchange. Separate deposits,
  changes in stock and spending. Extra unspent timber earns no credit.
* Use the [release protocol](CLASSIC_ROLL_PROTOCOL.md). Freeze before
  opening 53701–53724. Play on Small Continental from Prehistoric under
  Standard rules, with random civilizations, 600 population per player,
  twelve Low and twelve High starts. Play a mirror of the previous
  release and switch each seat separately against the same opponent.
  Check the starting state, commands and available tick checksums
  before divergence. Keep stopped games in the comparison.
* Compare outcomes at 150, 210 and 300 minutes. Report open games
  separately. Average both seats within each map and show the mean,
  median, direction counts, weak quarter, interval and sensitivity to
  removing one map. A payment improvement can justify a narrow change
  when it survives the fresh tests without a material economic or
  defense cost. A claim about winning requires separate outcome evidence.

## What the trial changes

The [trial purchasing code](https://github.com/Protryon/empire_earth_next/blob/18d12ca7421aa2e47ad7b2d222a9b192597b1663/data/ai/classic_lua/purchasing.lua) acts only after
an accepted age order in the Standard land opening. Use the larger
eligible mining crew, with iron first on a tie. The crew must have six
or more workers, a completed producer and an outstanding technology in
the next age. The reserve lasts at most 90 game seconds. A home alert
suspends it. A lost producer or a crew below six releases it. Emergency
recruitment, worker recovery below twelve, Irrigation, line and tower
upgrades still have their existing priority. On arrival the usual
new-age research rules take over. The plan does not itself spend money.

[Regression cases](https://github.com/Protryon/empire_earth_next/blob/18d12ca7421aa2e47ad7b2d222a9b192597b1663/tools/classic_ai/crew_research_tests.lua)
cover rejected advances, missing producers, price selection, an exact
price boundary, crew losses, alerts, timeout and the handoff at Bronze.
Development maps 53101–53116, restricted three-player starts 52401–52408
and the [Game 6 replay](CLASSIC_GAME_6_REMATCH.md) stay separate.

## Development comparison

Use the [short duels](results/classic_pace_tool_budget_duels.csv)
to compare the two ways of saving against the same working crew policy.
The opponent stays on the first granary release. Switch seat two on odd
maps and seat one on even maps. Stop at the last common observation
through minute 120. Include 53107, a loss in all three versions.
The other fifteen games were still open. All sixteen reached Bronze
and paid for Irrigation within five minutes of Copper. Irrigation timing
and Bronze arrival were identical across each pair. Compare the accepted
orders in the first two and five minutes of Bronze. `last` is the time
in seconds to the second payment among the fifteen towns buying both.

* `both` allowed each eligible crew to reserve a tool. With both crews
  active the reserve was 300 food and 200 wood.
* `one` allowed only one price, 150 food and 100 wood. The final version
  (`protected` in the replay) also checks for crew or producer loss
  throughout the advance.

| Short duels | Orders changed | Both by 2 min | Both by 5 min | Median seconds to second order | Army change | Citizens killed | Deposits less stock growth |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Previous | — | 7 | 8 | 168.7 | — | — | — |
| Both | 10 | 10 | 11 | 92.0 | −2.6% | +6.6% | −0.9% |
| One | 10 | 9 | 10 | 102.7 | +13.5% | −4.8% | +1.5% |

With one price the average army gained 6.9 units and the median change
was +3. Eight seats gained troops, two lost troops and six tied.
Citizen deaths rose on six maps and fell on four. The change in raw
military exchange averaged +626 with median zero. The change adjusted
for production less stock growth averaged +887 with median zero.
Iron rose 0.3%, gold 1.4% and food 2.8%. Wood fell 4.5%, mostly as
a smaller stockpile. With both prices the corresponding raw and
adjusted changes averaged +244 and +1. Both medians were zero.

### Three-player games

Use the [timing records](results/classic_pace_tool_budget_timing.csv)
and [town measurements](results/classic_pace_tool_budget_pressure.csv).
Blue starts in Prehistoric against two fixed paid opponents with
automatic garrison filling and full visibility disabled for Blue.
The eight Medium Continental starts use 400 population per player.
The four even seeds use the recorded civilization and the odd seeds
use random civilizations. Game 6 uses 600 population per player.
The opponent scripts stay on the paid primary upgrade release.
Compare each pair through its common stop. Both versions change six
of eight games. The two-price pairs reach minute 150. With one price
52406 stops at minute 135 and the other seven reach 150. The previous
totals can therefore differ. Use collected resources after excluding
refunds. `used` subtracts positive stock growth for each resource.

| Trial | Both by 2 min | Citizens killed | Median change in deaths | Army | Land workers | Food | Iron | Gold | Used |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Both | 1 → 3 | 808 → 983 | +13.5 | −6.2% | −10.5% | −4.6% | +1.4% | −0.6% | +1.3% |
| One | 1 → 3 | 808 → 807 | +2.5 | +2.9% | −1.2% | +0.7% | +2.6% | +3.1% | +4.2% |

The extra cost of the larger reserve showed up under pressure.
Five of eight games lost more citizens and one lost fewer. With
one price the metal gains came from three improved games, three
weaker ones and two ties for each metal. Both medians were zero.

On the **Game 6 start** Bronze was paid at 3,678,886 ms and arrived at
3,746,192 ms. Both prices and one price got the second purchase down
from 1,320.7 to 81.8 seconds. At 150 minutes the army was 184 with the
previous policy and 96 with the larger hold. One price gave 203.
The extra checks for crew and producer loss reproduced the one-price
measurements at each sample. Hardened Chisel was paid at +20.5 seconds
and Metal Working at +81.8. The first granary still paid for Irrigation
at 44.63 minutes, 567 ms after the first affordable balance.

| Game 6 at 150 minutes | Iron | Gold | Food | Wood in stock | Land workers | Staffed plots | Army | Citizens killed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Previous | 30,162 | 23,839 | 71,607 | 10,881 | 179 | 76 | 184 | 73 |
| One with release checks | 32,536 | 27,252 | 74,425 | 18,295 | 203 | 71 | 203 | 35 |

This replay shows a possible response to the same opening. The
player's original opponents and commands cannot be held constant
over an entire match. Count the replay once and keep it separate
from the fresh maps.

## Follow-up checks

### Why full balances can still wait

I replayed three late cases from the fresh comparison with an extra
trace at each review of the research queue. I chose them after seeing the
payments. It cannot estimate the frequency of a blocker. Through
minute 100 all 7,035 sampled checksums per game and 25,660 commands
across both seats of the three games matched the original runs.

The [review log](results/classic_pace_tool_budget_reviews.csv) gives
one row per technology reviewed. The table counts a check for both
tools at the same time once. The counts cover the first two minutes
of Bronze. When both resources are short the purchasing code checks
food first.

| Map and seat | Food short | Wood short | Reserved for unit upgrades | Reserved for a plot | First accepted | Seconds to first / second |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 53702, one | 2 | 18 | 4 | 0 | 0 | 599 / 615 |
| 53703, two | 9 | 10 | 0 | 4 | 1 | 72 / 656 |
| 53714, two | 2 | 12 | 6 | 4 | 0 | 693 / 739 |

On 53702 the town upgraded 29 Spearmen to Phalanxes. On 53714
a fishing boat upgrade spent 50 food and 50 wood just after the
first affordable balance. Once the two-minute buying window ended,
a home alert blocked seven more reviews with enough stock. The
[earlier field exception](CLASSIC_COPPER_PRESSURE.md#wood-for-a-mine-or-a-new-plot)
addresses only one of these causes. Its pressure cost remains relevant.

### Would protecting citizen hiring help?

This follow-up used 53101–53108 after the main comparison was
frozen. Let citizens spend below the protected price during the
advance. The change leaves the ordinary Bronze policy alone.
The [paired short results](results/classic_pace_tool_budget_hiring.csv)
use the released policy as the previous player for both trials.
Compare `protected` and `hiring` on the current rows. Both have the
same common stopping times and four of eight towns paying both tools
in two minutes, against three for the release.

The [early census](results/classic_pace_tool_budget_hiring_period.csv)
compares `protected` directly with `hiring`. At Bronze the exception
gave an extra 1.4 land citizens per player, with two increases and
six ties. Five minutes later the difference was 0.1. At fifteen
minutes those towns averaged 3.8 fewer land workers, 3.1 fewer
staffed fields and 4.3% less food. One town had more food, four had
less and three tied. Keep the experiment separate. The additional
hiring did not reliably turn into more work on farms.

## Fresh comparison and decision

Keep the paid working crew priorities. Leave the advance reserve out.
An earlier research payment did deliver more iron in the first few
minutes. Setting aside the price before Bronze also delayed hiring
and fields, and more towns were short of troops at minute 120.
The positive military exchange is worth keeping in the record.

The 72 games on 24 fresh maps used the frozen `67d9fba0df` tree.
All finished without a callback error or configuration change.
Thirty-four of the 48 switched seats changed orders. No order changed
before the advance. The times of the age order, arrival at Bronze and
[the Irrigation purchase](results/classic_pace_tool_budget_first.csv)
matched in all pairs. Three seats on each side never reached Bronze
by the shared stop. The other 45 had full five-minute windows.
The player planned one tool for iron on 27 starts and gold on 18.

| Metric | Prior | With reserve |
| --- | ---: | ---: |
| Price of one tool in hand on arrival | 9 / 45 | 23 / 45 |
| First order within two minutes | 28 / 45 | 30 / 45 |
| Both orders within two minutes | 19 / 45 | 24 / 45 |
| Both orders within five minutes | 21 / 45 | 25 / 45 |
| Both orders within ten minutes | 31 / 45 | 31 / 45 |
| Both by the last common observation | 41 / 45 | 41 / 45 |
| Median time to first payment among buyers | 66.8 s | 20.5 s |
| Median time to second payment among buyers | 245.3 s | 66.5 s |

Over all 48 seats the two-minute rate went from 39.6% to 50.0%.
Six maps gained a purchase pair, one lost one and seventeen tied.
The mean change was +10.4 percentage points, the median zero and
the central 95% interval from resampling maps 0.0 to +20.8 points.
The two-sided sign test gave 0.125. Omitting any one map left a mean
between +8.7 and +13.0 points. The weakest quarter averaged −8.3.
All six gains and the loss came from the 35 towns outside a home
alert when the age order went through. Both policies met the target
on two of ten alerted starts.

The [balances](results/classic_pace_tool_budget_entry.csv)
show all 48 trial players paying 75 food and 75 wood for Irrigation
within 965 ms of first observed affordability at the ready granary.
There were no refusals in either arm. The median wait from readiness
was 16.344 seconds and from the affordable balance 0.284 seconds.
The [receipts](results/classic_pace_tool_budget_receipts.csv)
confirm 23 same-tick debits, 22 isolated charges and three pooled
charges per arm. For mining, the [research orders](results/classic_pace_tool_budget_orders.csv)
show 84 trial payments at 150 food and 100 wood. Eighty-three have
individual balance evidence and one is part of a combined bill.
Among [matched full loads](results/classic_pace_tool_budget_returns.csv)
the same worker returning to the same store was faster on 235 of
235 gold comparisons and 237 of 239 iron comparisons. Median time
fell by 22.1 and 22.3 seconds. Both policies get that improvement
after research completes.

### Early benefit and costs

At the first census after arrival, 26 of 45 towns had fewer land
workers, nineteen were unchanged and none had more. The gap narrowed
by the second minute. Five minutes in, 19 towns had fewer staffed
fields and six had more. By minute fifteen food had fallen in 25
towns and risen in nine. The median food difference was −50.
In the first two minutes iron rose in eighteen towns and fell in one.

| Minutes after Bronze | Land workers, mean change | Staffed plots, mean change | Iron | Gold | Food | Net use |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 | −0.56 | −0.51 | +2.68% | +1.41% | −0.03% | +0.43% |
| 5 | −0.53 | −0.93 | +2.29% | +1.86% | −1.06% | +0.71% |
| 10 | −2.38 | −0.62 | +1.95% | +1.42% | −2.09% | −0.41% |
| 15 | −2.04 | −0.62 | +1.90% | −0.22% | −2.24% | −0.48% |

The [fixed-clock summary](results/classic_pace_tool_budget_rollup.csv)
covers all 48 seats at minute 90 and 38 at minute 120. Read
`*_collected` in the [town census](results/classic_pace_tool_budget_towns.csv)
for production. Credits include refunds.

| Clock | Food | Iron | Gold | Land workers | Army | Civilian deaths |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 90 | −1.0% | +0.4% | −0.6% | −1.4% | −6.6% | −0.4% |
| 120 | −1.3% | −0.4% | −0.6% | −4.9% | −11.4% | +12.7% |

Of eighteen maps with both pairs still observable at 120, thirteen
had fewer troops, four more and one tied. The mean change was −7.0,
the median −4.25. Removing any one map leaves −8.8 to −4.6 troops,
−10.1 to −5.1 land workers and +3.3 to +11.4 civilian deaths.
Those are sensitivity checks. The resampling intervals for the
mean include zero for all three measures.

### Shared stops and outcomes

At the last common observation for each of the 48 pairs, recorded
[payments](results/classic_pace_tool_budget_payments.csv) were 2.4%
lower, including 3.0% less on citizens and 6.1% less on soldiers.
Deposits less positive stock growth fell 2.0%. The map median was
−65 resources and the mean −2,471. Removing the worst map leaves
a 1.4% drop. Fewer workers survived on sixteen maps, more on seven.
The median change was −2.5 workers and the mean −9.9. Map 53723
accounts for most of the 24.1% drop in military strength. Excluding
it still leaves 4.1% less strength and 6.6% fewer workers. Iron
fell 2.9% overall and 1.9% without its worst map, 53704.

Raw military exchange improved on fourteen maps and declined on
nine. The mean change was +2,071, median +661 and weakest quarter
−2,550. Adjusting losses for production less stock growth gave
+1,249 on average, median +60 and weakest quarter −4,015. The
95% intervals for both mean changes include zero. Less was lost
in military value while armies were smaller. That alone cannot
show stronger battlefield tactics.

| Minute | Wins | Losses | Open | Mean map margin | Better / tied / worse maps |
| --- | ---: | ---: | ---: | ---: | ---: |
| 150 | 8 | 8 | 32 | 0.000 | 2 / 20 / 2 |
| 210 | 16 | 20 | 12 | −0.083 | 1 / 18 / 5 |
| 300 | 21 | 22 | 5 | −0.021 | 0 / 23 / 1 |

The [outcomes](results/classic_pace_tool_budget_outcomes.csv) at
300 minutes give a median map margin of zero. The entire deficit
comes from one map. Omitting any one map gives a mean margin from
−0.022 to zero. The decision rests on the repeated hiring, farming
and army costs despite the useful early tool payments.
### What the balance and timing records mean

Use [the games](results/classic_pace_tool_budget_games.csv) to identify
the switched player. The previous player in each pair comes from the
mirror. The same opponent, civilization, resource settings and map
apply to both runs. Pair the [shared measurements](results/classic_pace_tool_budget_effects.csv)
by seed and seat. The [research timeline](results/classic_pace_tool_budget_learn.csv)
clips payments at the same observation. A blank time includes the
case where an age or payment never happened. `both_120` is one only
when both payments are observed within two minutes of Bronze. Use
`eligible120` or `both_120_full` to restrict the comparison to players
with at least two minutes of observations after arrival.

The [funding record](results/classic_pace_tool_budget_funding.csv) starts
with the balance after the accepted advance. It then uses the first
logged balance at or after the Bronze event. `one_affordable_ms` marks
the first observation with 150 food and 100 wood before the first
purchase. `second_affordable_ms` repeats that measurement after paying
for the first tool. Observe these balances for at most five minutes
after Bronze. Keep both payment clocks through the shared stop. A blank
balance clock means no qualifying balance was observed in that window.
Other purchases can still take the money. A full balance cannot prove
that a producer is idle. Alert times follow the dispatch start and
clear events. The wood columns for unit upgrades use their listed prices.

The [age-relative observations](results/classic_pace_tool_budget_period.csv)
and [summary](results/classic_pace_tool_budget_periodstats.csv) are
exploratory. They help separate the immediate trade from the rest of
the game. Start with the last identical census before ordering Bronze.
Compare the first 30-second census at or after arrival and two, five,
ten and fifteen minutes later. Each comparison uses the same stopping
time for both players in a pair. Count new deliveries from changes in
the cumulative player statistics. `net_use` is deliveries minus the net
change in all five balances. It includes drawing down prior stock and
paying for the age. The longer match comparison uses a different
measure, deposits less positive growth of each stock. All percentage
changes compare totals at the same clock. The age-relative summary
uses seats for description. Use the [paired map effects](results/classic_pace_tool_budget_maps.csv)
and [full-game summary](results/classic_pace_tool_budget_summary.csv)
for uncertainty across maps.
