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
