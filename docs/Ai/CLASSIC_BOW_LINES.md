# Choosing between upgrades and more soldiers

In [game eight](CLASSIC_GAME_8.md), Yellow paid for its tower and
wall conversion less than a second after reaching Middle Ages. The
Cavalry Archer, Longbow and Pikeman orders followed at about six,
eleven and sixteen seconds. The logs counted ten eligible bows and
nine eligible infantry on the last two orders. This is close to a
good case for upgrading. Payment and completion are different events.

## Controlled battles

Each side starts with a finished formation. Vary the number of
soldiers already deployed, what the defender bought, who attacks,
terrain, formation width, direction and initial separation. Repeat
in both seats. Take five seeds (2261, 2263, 2273, 2279 and 2293)
with a defensive order and again with both formations advancing.
Each result below gives the number of wins for the side choosing
what to buy. A win means the attacking force was lost. A fight still
open at 115 seconds is neither a win nor a loss.

Start with two, four or eight Phalanxes and the same number of Simple
Bowmen. The opponents are equal numbers of Phalanxes and Composite
Bowmen, a Cataphract per Phalanx, or an advanced force of Pikemen and
Longbows. Composite Bow research costs 65 wood and 65 gold. The two
extra recruits cost 80 wood and 60 gold.

| Existing troops | Keep | Convert bows | Two extra bowmen |
| --- | ---: | ---: | ---: |
| 2 + 2 | 13/60 | 29/60 | 35/60 |
| 4 + 4 | 11/60 | 29/60 | 20/60 |
| 8 + 8 | 9/60 | 31/60 | 11/60 |

Against the advanced force, all three choices lost every fight.
Against the comparable Phalanx and Composite Bow line, converting
eight bows won 13 of 20 and recruiting two won none. Both are more
informative than a single pooled win rate.

In Middle Ages start with Phalanxes and Composite Bowmen. Order
Pikemen for 80 food and 80 iron and Longbows for 55 wood and 55 gold,
or buy four Composite Bowmen for 160 wood and 120 gold. These are
roughly equal listed totals with different resource demands.

| Against Pikemen and Longbows | Keep | Just Longbows | Just Pikemen | Both | Four extra bows |
| --- | ---: | ---: | ---: | ---: | ---: |
| 2 + 2 | 0/20 | 1/20 | 4/20 | 11/20 | 20/20 |
| 4 + 4 | 0/20 | 0/20 | 1/20 | 12/20 | 20/20 |
| 8 + 8 | 0/20 | 0/20 | 0/20 | 12/20 | 1/20 |

Against Knights, any of the four purchases won all 60 matchups.
Keeping the old roster won 45. Including both threats and all sizes,
four extra bows won 101 of 120 versus 95 of 120 for both upgrades,
with two of the upgraded battles still open. Upgrades improved mean
military exchange over keeping the old force by 368 versus 229 for
the recruits, median 360 versus 260. Exchange uses the listed prices
of losses, not the investment. An upgraded archer still costs 70 to
replace and a Pikeman or Phalanx costs 60. These battles leave out
training queues, payment delays, later reinforcements and population
space.

There were 1,500 runs. All 240 repeated starting and replay checks
for keeping or upgrading both lines matched across the two Middle
panels. This leaves 1,260 distinct deployments. Read the
[Dark panel](results/classic_pace_bows_dark.csv) and
[summary](results/classic_pace_bows_dark_summary.csv),
[Middle panel](results/classic_pace_bows_middle.csv) and
[summary](results/classic_pace_bows_middle_summary.csv),
[four recruits](results/classic_pace_bows_reinforce.csv) and
[summary](results/classic_pace_bows_reinforce_summary.csv), and
[repeated controls](results/classic_pace_bows_controls.csv).

## How often Classic pays

Of the 64 newer seats in the [game seven comparison](CLASSIC_RELEASE_CLAIMS.md),
54 reached Middle Ages. Of those, 28 had paid for Phalanx and Composite
Bow before reaching it. Of those 28, 22 paid for both successors before
Renaissance. The second order took a median of 102.885 seconds after
advancing among the 22. Six managed both inside a minute and none
inside twenty seconds. [All orders by seat](results/classic_pace_bows_advance.csv)
include the original age requests and payments.

Eight selected seats tested buying bows before the age reserve was
full. Use eight candidates from the earlier mirror logs on
seeds 60001–60207 with a plausible group of four existing foot bows,
an alarm and enough stock during a request for the next age. Purchases
less losses can overstate the number already deployed. The code checks
the live count before allowing the purchase. Keep the prior start,
players and policy `d590fc1589`, replacing one seat with `92e87d334f`
through minute 160. The first change was an accepted upgrade in seven
games. 60204 P2 was unchanged. These are selected cases, not an estimate
of how often a change will occur.

| Time from the first payment | Extra land worker deaths | Extra soldiers standing | Military exchange gain | Relative production after military losses |
| --- | ---: | ---: | ---: | ---: |
| 2 min | +1 / 0 | +15 / +1 | +770 / 0 | +860 / +45 |
| 10 min | +9 / 0 | +25 / +3 | +7,370 / +450 | +6,338 / +658 |
| 20 min | −59 / −2 | +103 / +16 | +13,685 / +1,495 | +8,377 / +1,083 |
| Last common time | −106 / −8 | +176 / +28 | +33,570 / +2,115 | +21,577 / −4,769 |

Each cell is the total paired difference and the median difference
over the seven changed seats. At twenty minutes all seven had better
military exchange. Excluding the biggest increase still gives +8,975.
The final economy comparison is less reassuring. One game accounts
for +42,935. Income includes all deliveries, even surplus wood. Use
the separate metal figures and remaining armies as checks.
[Orders](results/classic_pace_bows_gold_orders.csv) ·
[Timed comparisons](results/classic_pace_bows_gold_times.csv).

## Delays in the barracks

Five of the 64 seats ordered 128 more Phalanxes while saving for
Renaissance before paying for Pikemen. Tracing those same orders
reproduced every simulator checksum and command through the end or
minute 168. Four players were repeatedly blocked by reserved iron
and one by a busy producer. The [1,117 checks](results/classic_pace_bows_quotes.csv)
are repeated observations on five maps. The stock column is available
gold. A missing producer slot is recorded before a budget check.

On the first four games, allow the paid food and iron for at least
eight eligible Phalanxes. Their first changed orders paid for conversions of lines
of 51, 37, 29 and 29 soldiers. All paid in Middle Ages and extra
Phalanx orders during the saving period fell from 105 to two. Changes
to Renaissance arrival were +7, −79, +44 and +21 seconds. At twenty
minutes the four lost ten fewer workers but military exchange was
2,270 worse in total, median −275. At the last common time exchange
was 9,595 worse while the balance of production after military losses
improved by 4,674. The campaigns diverge after payment. This is a
reason to check tactics and army composition before broadening the
rule. [Orders](results/classic_pace_bows_iron_orders.csv) ·
[Timed comparisons](results/classic_pace_bows_iron_times.csv).

## A full queue

On 59632 P1 every one of 243 checks in Middle Ages found busy
barracks. Even the shortest queue had at least seven items. The
original rule checks for idle buildings when more than one producer
exists, yet can order research behind recruits when only one remains.

The experimental order used the shortest queue after checking all
idle sites. The price was paid at 98:15.854. By 102:29.276 the
21 live Phalanxes and 40 training orders had all become Pikemen.
The control
paid at 121:05.564 after losing a second barracks. Research was still
waiting in the surviving barracks as minute 130 approached.

Twenty minutes after the first change the two armies numbered 134
and 101. The faster conversion had 70 military losses against 48,
including 35 kills by Bronze guard towers versus 16. Paid land orders
increased from 106 to 112. At the last common time the faster player
had 19 more soldiers but a 4,700 worse military exchange. Investigate
what happens to the soldiers after a raid before drawing conclusions
from this map. Both instrumented games matched all 9,141 checksums
of their respective uninstrumented games to minute 130.

[Orders](results/classic_pace_bows_queue_orders.csv) ·
[Timed comparisons](results/classic_pace_bows_queue_times.csv) ·
[Barracks at each change](results/classic_pace_bows_barracks.csv) ·
[Replay agreement](results/classic_pace_bows_agreement.csv).

The two Pikeman trials used the first four starts to minute 176
and 59632 to minute 163 or the natural end. Use the same previous
opponent and new seat as the combined comparison. In all the timed
tables policy 0 is the previous seat and 1 is the substitution.
A window of 0 is the last common time. Commands and losses use
event times. Armies, production and balances use the last sample
at or before the endpoint. Military exchange is opposing losses
less own losses at listed cost. Relative production is own income
less opposing income plus that exchange. Only the `citizens` columns
count enemy kills of land workers. Keep these targeted replays
separate from any claims about overall strength.

## Reproducing the fights

Use the same PGO binary and data as the combined comparison. For
each combination, run with a fresh output name. Add `--meeting` to
each set of arguments to give both formations the Classic attack
order.

```sh
b=tools/classic_ai/battles
run_bow_comparison() {
    out=$1
    shift
    python3 -IB "$b/bow_conversion.py" "$out.json" --seeds 2261 2263 2273 2279 2293 "$@"
    python3 -IB "$b/run.py" "$out" --exe "$exe" --data "$data" --seconds 115 --jobs 1 --replay "$out.json"
    python3 -IB "$b/bow_conversion.py" "$out.csv" --seeds 2261 2263 2273 2279 2293 "$@" --report "$out"
}
run_bow_comparison "$dir/dark"
run_bow_comparison "$dir/middle" --middle
run_bow_comparison "$dir/reinforce" --reinforce
```
