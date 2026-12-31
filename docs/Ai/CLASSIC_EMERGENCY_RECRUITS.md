# When the army falls during an age purchase

The [worker response](CLASSIC_WORKER_RELIEF.md) can use people who
are already near the fight. It cannot replace a destroyed formation.
On 57921 seat two, a town under attack had outstanding orders and the
resources to fill them, but was saving for its next age.

## Find the cases before changing the policy

Check the two Classic seats on each of 57901–57924 under `f120ee0017`.
They played against `e14da131e0` from Prehistoric. Select a decision
with an active alert, an age purchase pending, at least three requests
blocked by that reserve, at least 12 land workers and fewer than 24
troops. Require 200 food and 150 **each** of iron and gold at the
last sample, no more than 31 seconds old. From Bronze through
Industrial, [23 of 48 seats](results/classic_pace_breach_candidates.csv)
met those conditions. The screen finds examples to investigate.
Its stock thresholds are absent from the game rule.

Replay six selected seats through minute 180. Keep the original
opponent, civilizations and settings, including the same opening.
Seat two on 57906 and 57917 never changed an order. Seat two on
57910, 57915 and 57921 and seat one on 57914 changed. Check each
control against the original run through the common horizon.

## What the purchase planner can do

After regular spending and citizen production, allow one otherwise
blocked training request per pass. Use the land plan from Bronze
through Industrial. Require all of the following.

* The town is under an active alarm, visible threat strength exceeds
  army strength and the age reserve is fully in force.
* There are at least 12 workers and fewer than 18 troops including
  paid land reinforcements in production.
* A pending ordinary land combatant has an idle producer. A specific
  resource held for the next age is the reason the purchase failed.
* Pay the full price and leave food for two citizens. Check the train
  receipt before consuming the request. A busy or unavailable producer
  can pass the opportunity on to the next eligible line.

Three versions use the existing requests. **Oldest** tries earlier
age buckets first, like ordinary relief. **Newest** reverses the
bucket order only for this emergency. It leaves the order inside each
bucket intact. **Half** uses oldest first but protects half of the
stock at the initial emergency plus half of later receipts for the
current age, up to the target price. None of these chooses a movement
order or creates new unit demand.

## Pilot results

The [orders](results/classic_pace_breach_orders.csv) include both
ordinary overrides and these new emergency orders (`reason=defeat`).
Each matches a successful train receipt for that class, player and
tick. An order pays for a recruit. It does not show that the unit
survived to reach the front.

Compare from each version's first changed order through 20 minutes
later in the four changed seats. The half rule starts later, so it
has its own controls. Numbers are control → experiment, summed across
the four seats. Paid units include regular purchases at barracks,
archery ranges, stables and siege factories.

| Priority | Paid units | Own military deaths | Enemy military deaths | Citizen combat deaths | Finished buildings lost |
| --- | ---: | ---: | ---: | ---: | ---: |
| Oldest | 361 → 441 | 363 → 435 | 165 → 170 | 500 → 319 | 232 → 142 |
| Newest | 361 → 453 | 363 → 448 | 165 → 181 | 500 → 253 | 232 → 124 |
| Half | 361 → 407 | 363 → 411 | 165 → 173 | 499 → 420 | 230 → 182 |

The [window table](results/classic_pace_breach_windows.csv) uses
300 to mark the final shared sample, even in these 180-minute games.
The [receipt checker](../../tools/classic_ai/relief_orders.py) accepts
two extracted game logs in control and trial order with `--seat`,
`--change-ms` and `--through-ms` from the [paired games](results/classic_pace_breach_pilot.csv).
Use `sample_ms` for the last argument. The checker calls that row
`end`. Ignore confirmed deletions and off-map workers with stale
attacker records. Count finished buildings lost to the other player.

| Average change over all six seats at their shared sample | Oldest | Newest | Half |
| --- | ---: | ---: | ---: |
| Citizen combat deaths | +4.3 | −48.0 | +9.5 |
| Median change in these deaths | −6 | −21.5 | −4 |
| Workers | −1.2 | +20.5 | −5.0 |
| Troops | −1.8 | +5.7 | −1.3 |
| Iron and gold delivered | +124 | +1,227 | −680 |
| Deposits less stock growth | +635 | +693 | −1,391 |
| Military exchange | −2,791 | −997 | −672 |
| Exchange adjusted for income less stored wood | −2,344 | −1,004 | −1,192 |

Newest kept 57914 in play. It bought 34 emergency Arquebusiers
there. It also left 33 fewer workers at the common sample on that
map. On 57921 the newest available emergency orders still included
122 Barbarians out of 125 paid recruits. The town retained 32 more
workers but ended the comparison an age behind. Neither example
establishes a win. Both newest and the control lost twice and hit
the time limit four times. Newest delayed the two losses by about
26 minutes on 57910 and 15 on 57915. Oldest and half each added
one loss.

## Independent test

Test newest first on 58301–58324. Start each map in Prehistoric and
play to a result or 300 minutes. Run a mirror and both seat assignments
of `dca654202c` against `056916279f`, which includes the later hunt,
Hafts and woodcutter work. The only changed gameplay file is
`purchasing.lua`. The separate test of worker dispatch uses the same
reference. This isolates the two decisions before combining them.

Measure the number of alarms that change orders and the price and era
of paid reinforcements. First check military losses, citizen deaths,
buildings and surviving production at 5, 10 and 20 minutes. Report
later age progress, iron and gold, deposits less stock growth and
both forms of exchange at the common sample. Keep unchanged seats.
Report results separately at 150, 210 and 300. Pair both seats within
each map before calculating the mean, median, interval and sensitivity
to the largest changes. Check any rescue that trades the next age for
a long sequence of obsolete replacements.

## Independent result on 24 maps

**Emergency recruits bought time in some towns. No result flipped.**
All [72 games](results/classic_pace_breach_check_games.csv)
finished without a simulation error. In 19 of 48 comparisons, each
on a different map, the first changed order was a paid defender.
Every one of those players eventually lost in both versions.
[Eleven losses came later](results/classic_pace_breach_check_losing.csv)
with emergency recruitment. Median survival increased 1.3 minutes.
Changes ranged from losing 50.5 minutes earlier to surviving an
extra 97.5 minutes. The mean gain was 4.2 minutes.

[The purchase ledger](results/classic_pace_breach_check_purchases.csv)
contains 638 emergency training orders with a combined list price
of 61,350. The reservation that blocked ordinary training was iron
489 times, gold 145 times and food four times. The most common
orders were 116 Arquebusiers, 105 Phalanxes and 103 Barbarians.
The first alarm took effect as early as minute 75 and as late as
minute 222. The median was minute 157.

### What changed in the fight

Use each player's first different command as the starting point.
The [independent order checker](../../tools/classic_ai/relief_orders.py)
agreed on all 202 player windows. Count military deaths in units,
then price them for exchange. Positive exchange means the opposing army
lost more in resources. Track destroyed
finished buildings separately. The table totals both policies
across the same [pairs within each row](results/classic_pace_breach_check_windows.csv).

| Time after first order | Pairs | Citizen deaths | Military deaths | Buildings lost | Exchange |
| --- | ---: | ---: | ---: | ---: | ---: |
| 5 minutes | 19 | 431 → 412 | 467 → 490 | 237 → 208 | −19,155 → −20,965 |
| 10 minutes | 19 | 918 → 803 | 739 → 782 | 483 → 483 | −24,335 → −22,940 |
| 20 minutes | 14 | 873 → 964 | 1,025 → 1,242 | 447 → 511 | −25,170 → −47,015 |
| Last shared sample | 19 | 3,772 → 3,478 | 2,603 → 2,776 | 2,029 → 1,830 | −96,755 → −106,315 |

At ten minutes 14 of the 19 players lost fewer citizens. The
median change was −6. The [95% bootstrap interval](results/classic_pace_breach_check_checks.csv)
for the mean change was −10.9 to −1.2 per affected map.
At twenty minutes, five pairs had ended. Even among the 14 that
remained, a saving of 46 citizens at minute ten became an excess
of 91 deaths by minute twenty. Including all 19 and stopping
at the earlier of twenty minutes and the last common sample
gave four fewer citizen deaths, 262 more military deaths, six
more buildings lost and 23,050 worse exchange.

The three cases where only the control reached the next age by
minute twenty deserve a closer look. [Actual military spending](results/classic_pace_breach_check_debits.csv)
rose by 2,333, 10,510 and 8,275 on 58309 P1, 58312 P2 and
58318 P2 respectively. They lost 16, 68 and 46 more citizens
than their controls. Together the controls spent 29,436 advancing
an age. The emergency players spent zero on advancement over
those windows. They lost 18,640 more in military exchange.
This association motivates a separate test of reserving the
resource that determines the time of the advance.

### Whole games

[At 150 minutes](results/classic_pace_breach_check_outcomes.csv)
the trial recorded 3 wins, 4 losses and 41 open games. At 210 it
recorded 13, 14 and 21. At 300 the tally was 22, 22 and four.
Every map split or tied in the final comparison.

Pair both seats on each map and include all 24 maps. Compare
[the same game time](results/classic_pace_breach_check_effects.csv)
within each seat. The interval resamples maps. The last column
is the range of possible means after leaving one map out.

| Measure | Mean change | Median | 95% interval | Omit one |
| --- | ---: | ---: | ---: | ---: |
| Land citizen combat deaths | −6.1 | 0 | −23.6 to +9.6 | −9.1 to −1.6 |
| Workers | +3.5 | 0 | −5.4 to +12.9 | +0.7 to +5.4 |
| Army | +0.9 | 0 | −0.8 to +2.8 | +0.2 to +1.3 |
| Iron and gold | +178 | 0 | −401 to +815 | +8 to +287 |
| Deposits less stock growth | +743 | +84 | −176 to +1,705 | +513 to +975 |
| Military exchange | −199 | 0 | −1,116 to +764 | −450 to −4 |
| Exchange adjusted for income less stored wood | −34 | 0 | −1,422 to +1,444 | −402 to +299 |

[The economic gains](results/classic_pace_breach_check_summary.csv)
survived dropping any one map. Stored wood fell by 354 on average.
Keep the ten-minute benefit as a target. Test a limit on spending
through the next attack before making this version standard.
