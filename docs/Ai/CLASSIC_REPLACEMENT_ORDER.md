# Replacing the missing part of a Classic army

A town can have more than enough infantry while losing every gun
or rider in one battle. The previous replacement rule always tried
the current infantry class first. It could count an older class
toward the size of the army and miss it when filling the same role.

## One roster for the spending decision

[Purchasing](../../data/ai/classic_lua/purchasing.lua) still prices the
whole standing force against six minutes of receipts for each
resource. The upper bound is a quarter of population capacity or
36 soldiers in Bronze plus four per later age, whichever is
smaller. Orders for particular battles can go beyond the standing
plan. [A pair of guns](CLASSIC_ARMY_BALANCE.md) can still be missing
from a full army.

For a quiet town with at least twelve soldiers, tally living soldiers
and paid jobs, including the trainee and the queue behind it. A
waiting request is unpaid. Count a melee rider by family and reach.
Count a ranged siege weapon by its [actual class](../../tools/classic_ai/artillery.py).
Count infantry from the foot families. A ram, a mounted archer or
a field gun cannot stand in for a missing pike. Older troops continue
to count. The town first restores a screen of twelve foot soldiers,
then tries the role with the smallest fraction of its target. It can
use another producer if the first is busy. Ordinary defenses and
worker requests run ahead of this rule. Existing emergency behavior
continues while home is under attack.

## Two consecutive panels

Use the split PGO simulator from Prehistoric for three game hours.
The tested seat is one on even seeds and two on odd seeds. Starting
resources are high for remainders zero and three modulo four,
low for the others. Both seats use the same engine, no handicap.
The [scores](results/classic_replacement_panels.csv) compare
`lineclass` to the previous default `dacee81b3c` named `twoartillery`
on 3704–3719 and `gunbase` on 3740–3755. The first panel also
records `autoline`, which counted some other classes as infantry.
Keep the same opponent in each pair.

Scores use the pair's last common sample. Lead is the difference
in deposits plus the exchange in lost military capital. The first
lead column excludes wood from deposits. The next charges each
town for growth in its unspent wood. Use the raw exchange for
tactics and the [income adjustment](CLASSIC_EXCHANGE.md) for
what each economy could replace. Values are changes per start,
rounded from the paired values. Fewer civilian combat deaths is
better.

| Matched starts | Lead excluding wood, mean / median | Lead after stored wood | Military exchange | Adjusted exchange | Civilian deaths |
| --- | ---: | ---: | ---: | ---: | ---: |
| First 16 | +8,202 / 0 | +8,209 | +458 | +1,534 | −12.6 |
| New 16 | +6,019 / 0 | +6,427 | +2,371 | +3,415 | −21.5 |
| All 32 | +7,110 / 0 | +7,318 | +1,415 | +2,475 | −17.1 |

Fifteen games followed the same path. Lead excluding wood rose on
12 maps and fell on five. Dropping the best pair still leaves a mean
gain of 5,578. Civilian losses improved in 14 games and worsened
in two. The [artillery record](results/classic_battery_orders.csv)
shows 249 → 297 paid guns, 76 → 87 armed departures, 166 → 183 towers
destroyed, and 88 → 104 confirmed artillery last hits on defenses.

## Check both ends of the game

The [order comparison](results/classic_replacement_windows.csv)
aligns at the first **different accepted training call**. A different
producer counts even for the same class. Compare ticks up to that
point. Require the whole run to match if no training differs. Totals
below use the changed pairs with a complete shared interval.
Overrun counts samples where nearby threat exceeded own army strength.

| Minutes after divergence | Pairs | Paid infantry | Paid melee riders | Paid ranged siege | Overrun | Civilian deaths | Raw exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 10 | 17 | 440 → 408 | 89 → 113 | 20 → 32 | 8 → 22 | 132 → 127 | −685 → −3,360 |
| 20 | 17 | 998 → 916 | 175 → 210 | 54 → 67 | 28 → 48 | 276 → 249 | −18,440 → −21,200 |
| 40 | 15 | 2,115 → 1,923 | 332 → 345 | 87 → 94 | 207 → 141 | 716 → 595 | −53,290 → −37,310 |

The initial exchange cost is real. Track whether expensive support
takes resources away from men who can defend immediately.
The 40-minute rows omit two shorter pairs.

At 180 minutes the old policy had 9 wins, 4 losses and 19 timeouts.
The new one had 9 wins, 6 losses and 17 timeouts. Extend every
unfinished side among the 17 changed pairs to four hours. The
[extended records](results/classic_replacement_extensions.csv)
include two checks of the earlier draft. All 24 replays matched
their original 303,600 tick records and 2,161,433 events through
the three-hour mark.

Across those 17 pairs the old rule finished with 4 wins, 9 losses
and 4 timeouts. The new rule had 4 wins, 4 losses and 9 timeouts.
A timeout can be a losing position. On 3706 and 3719 the new policy
had just 14 and 11 workers left against armies of 223 and 301.
On 3742 and 3748 it still had 101 and 108 workers. Both sides
eventually lost 3746, where the earlier loss cost about 27 minutes.
Both won 3747, where the new policy took about 45 minutes longer.
There is evidence for fewer deaths and more production. These
panels give no evidence of more completed wins overall.

## Reproduce the comparison

Use [the campaign patches](../../tools/classic_ai/pilots/campaign/)
against `dacee81b3c`. Apply `autoline` and then `lineclass` to the
tested seat only. The latter is the role selection in `b4a674700b`.
The original `roles` experiment in the order table comes from the
[earlier panel](CLASSIC_ARMY_BALANCE.md). For the final combined
test and `balancedpair` see [the factory study](CLASSIC_BATTERY_ORDERS.md).

Score with [dispatch_panel.py](../../tools/classic_ai/dispatch_panel.py).
Pass the runs directory, a new output file and the paired panels
to [replacement_windows.py](../../tools/classic_ai/pilots/recovery/replacement_windows.py).
Use [extension_rows.py](../../tools/classic_ai/extension_rows.py) to
verify the short and long recordings. Results are always relative
to the tested seat, including the seat-two replays.
