# Paying for upgrades while the crews are working

The [first-granary rule](CLASSIC_FIRST_GRANARY.md) has superseded the
staffing threshold for Irrigation. The description below records the
earlier comparison.

## Decision before confirmation

Compare the [outpost release](CLASSIC_OUTPOST_CREWS.md) at
`5b14cc6081` with the new payment rule. Test Standard land openings
from Prehistoric. Use the [farm test plan](CLASSIC_FARM_TRANSITION.md#test-plan)
with 52801–52824, twelve Low and twelve High, a previous mirror and
both changed seats on every map. Keep the simulator, difficulty,
civilization settings and 600 population per player fixed. Run up
to 300 game minutes. Keep all results including worker collapses
and time limits. Score wins, losses and open games per map as usual.
Report the mean, median, direction counts, weakest quarter, sign
test, bootstrap interval and leave-one-out range, including the
earlier 150 and 210 minute outcomes.

First verify that the simulator accepted each payment. Measure
Irrigation, Hardened Chisel and Metal Working by minute 120 and
report pairs that end sooner separately. Check first payment
relative to the arrival of Copper or Bronze. Compare food and
metal deliveries, staffing, army and strength at 90 and 120, with
age progress, deaths, exchange and stock growth at the last
common sample. An earlier upgrade should increase production while
the crew can benefit from it. Keep the rule if it does so without
a clear loss of military performance. A win advantage requires
separate evidence in the final outcomes.

A separate development sample uses 52701–52716, one changed
seat versus its previous mirror, Low and High, through minute 120.
Another uses the first eight [three-player maps at 400](CLASSIC_OUTPOST_CREWS.md#three-player-games)
with restricted Blue and unchanged opponents. Neither set can
confirm the result.

## What changes

The [central purchasing pass](../../data/ai/classic_lua/purchasing.lua)
checks once every 15 game seconds after emergency orders and tower
range and before regular training. From Copper, when home is quiet,
pick the largest eligible group with at least twelve assigned
miners of the relevant metal or twelve worked plots. Try one
payment. The ordinary research queue keeps its turn, and a failed
order leaves the upgrade available. No extra money or sight is granted.

* Irrigation can spend wood earmarked for the next plot. It leaves
  the first granary and University budgets intact.
* The first iron and gold upgrades become candidates in Bronze.
  Later upgrades keep the ordinary rules.
* If food or wood is being saved for an advance, allow an exception
  only when the limiting resource is at least two minutes away.
  A resource that would fall short must be coming in at least
  twice as fast per minute as the price, and must recover at least
  a minute before the limiting resource.

[Focused tests](../../tools/classic_ai/crew_research_tests.lua) cover
size, eligibility, payment, the live receipt and reserve boundaries.

## Confirmation on the earlier simulator

Keep the production decision. It changed the timing of real paid
economic research and increased deliveries, including resources spent
by the army. This comparison predates removal of the computer's free
unit conversions. Both sides still received those conversions. Use
the new paid rules for future match comparisons.

| Common clock | Matched seats | Paid Irrigation | Paid both mine techs | Both within ten minutes of Bronze |
| --- | ---: | ---: | ---: | ---: |
| 90 | 48 | 6 → 40 | 16 → 35 | 7 → 22 |
| 120 | 41 | 6 → 39 | 33 → 38 | 7 → 20 |

A purchase counts only after an accepted order. The ten-minute column
also requires payment by the sample. The 120-minute set loses seven
pairs to earlier endings. No selection on reaching Bronze. All 225
[orders](results/classic_pace_upgrade_orders.csv) for the three
technologies agreed with [the receipt audit](../../tools/classic_ai/upgrade_orders.py).
Of these, 120 went through the new priority rule.

| Per seat | Minute 90 change | Minute 120 change | Median difference at 120 | Higher / lower at 120 |
| --- | ---: | ---: | ---: | ---: |
| Food delivered | +4.4% | +7.3% | +2,510 | 32 / 7 |
| Iron delivered | +2.5% | +3.9% | +357 | 35 / 4 |
| Gold delivered | +2.2% | +3.0% | +228 | 27 / 10 |
| Deliveries less stock growth | +2.3% | +2.3% | +1,561 | 26 / 13 |
| Land workers | +0.2% | +5.2% | +5 | 25 / 13 |
| Army | +6.5% | +18.5% | +3 | 24 / 15 |
| Strength | +3.8% | +12.4% | +66,872 | 26 / 13 |

The [common samples](results/classic_pace_upgrade_ore.csv) count
deposits and subtract positive stock growth separately per resource
for the spending estimate. Delays run to the end of the window when
an upgrade is unpaid. At 120, [towns](results/classic_pace_upgrade_towns.csv)
had 1.7 fewer worked plots on average even as food output rose.
Mean worker losses fell from 92.5 to 84.2. The large increase in
army size accompanied a much smaller increase in spending.

At the [last shared sample](results/classic_pace_upgrade_effects.csv),
nonwood deposits rose 7.4% (median +5,838). Stock growth across all
resources rose by 6,179 per seat, including 547 wood. Removing stock
growth, spending rose from 5,646,861 to 5,848,579 across all 48
pairs (+3.6%). Army size rose by 0.4 on average (median +3),
land combat deaths fell 1.8%, raw military exchange improved by 229
(median zero) and income-adjusted exchange after stock growth by 985
(median +61). Economy, army size and force quality still need separate
checks.

The [games](results/classic_pace_upgrade_games.csv) finished 18 wins,
17 losses, 13 at the limit. Score change averaged +2.1 percentage
points (median zero, three better maps, two worse, 19 tied, two-sided
sign test 1.0). Omitting the best map leaves zero. There is no clear
win advantage. Further checks cover [timing](results/classic_pace_upgrade_rollup.csv),
[combat](results/classic_pace_upgrade_phases.csv),
[iron staffing](results/classic_pace_upgrade_iron.csv) and
[delivery bonuses](results/classic_pace_upgrade_bonus.csv).

## Development checks

On the [earlier 16 maps](results/classic_pace_upgrade_development.csv),
14 pairs reached 120. Food rose 7.9% (13 of 14), iron 2.6%, gold
2.9%, spending 3.4% and army 7.4%. Strength fell 5.0% there.

[Three-player games](results/classic_pace_upgrade_three.csv) at minute
150 showed a cost. Early crew payments (`invest224`) raised iron
3.3% and army 31.7% but reduced land workers 9.2% and spending
2.3%. Mean strength rose 76.9% and its median difference was negative.
A separate test (`scatter247`) moved threatened fishing boats into open
water without nearby tower cover. It raised fish 5.9% on eight maps,
with fewer land workers and more worker deaths. Keep it separate
pending another comparison under the paid rules.
