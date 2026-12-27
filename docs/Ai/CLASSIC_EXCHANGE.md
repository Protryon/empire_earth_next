# What a fight costs Classic

## Tactics

For target choice, formations, siege cover and other local decisions,
use the original `military_exchange`. It is the enemy's military losses
minus ours at list prices. Track the objective and surviving forces as
well. A favorable ratio can still leave a breach undefended. Synthetic
battles and the tactical score retain this definition.

## Strategy

For sustained pressure or a war of attrition, use
`relative_military_exchange` as the primary measure of the trade.
In the same interval let D and E be our deposits and the enemy's,
L and K our lost military list cost and the enemy's. For a positive
income on both sides,

```
military_exchange          = K - L
military_loss_pct          = 100 L / D
enemy_military_loss_pct    = 100 K / E
military_loss_gap_pp       = 100 (K / E - L / D)
relative_military_exchange = 2 (D K - E L) / (D + E)
```

The last line expresses the difference in burdens in resource units by
scaling it by the harmonic mean of the two incomes. Positive favors us.
At equal production it equals raw exchange. At double the enemy's
production we can lose twice as much for the same burden. For example,
losing 1,500 against 1,000 on deposits of 20,000 against 10,000 gives
a raw trade of −500, burdens of 7.5% and 10%, and relative exchange of
+333. Swapping seats reverses both signs.

Use the [paired panel](../../tools/classic_ai/dispatch_panel.py) with
`EE_AI_EXP=deposits,spending`. Stop at each player's marker in the same
last complete sample. `recent_` columns repeat the comparison over the
last ten game minutes, excluding the left boundary. Shorter games lack a
complete recent interval. With zero deposits, leave the affected rate
and relative trade blank. Keep absolute losses and the income lead.
Compare only pairs with both readings and print the denominator.

Also report `after_military_lead` (deposit lead plus raw trade) and
`deposit_net_advantage` (also deducting each side's lost workers and
support). Check both economies, military strength and headcount,
civilian losses, buildings, age, activity and the game result. An army
that has already collapsed may show few losses. Prices estimate the
replacement bill. They omit lost buildings, missing production time,
discounts and the availability of particular inputs. Food cannot
replace a shortage of iron or a destroyed barracks. Treat the enemy's
true deposits as postgame information only.

## Sixteen matched games

[Per-game records](results/classic_strategy_exchange.csv) compare
9fcd65dd19 (`dispatch`, before centralized purchasing) with 770d1320b5
(`field`, including [return scheduling](CLASSIC_OPERATIONS.md#returning-an-army)).
Use the [same seeds, seats, settings and opponent](CLASSIC_PURCHASING.md#reproduction).
These are paired changes per map at the common cutoff.

| Measure | Mean change | Median change |
|---|---:|---:|
| Relative military exchange | +4,582 | +1,260 |
| Last ten minutes, relative | +1,615 | +1,795 |
| Enemy loss burden minus ours, percentage points | +2.88 | +1.34 |
| Raw military exchange | +1,988 | −473 |
| Own deposits | +4,310 | +1,443 |
| Enemy deposits | −674 | +4,735 |
| Deposit lead after unit losses | +7,693 | +142 |
| Own citizen combat deaths | −2.75 | −0.5 |
| Enemy citizen combat deaths | +12.19 | +5 |
| Workers | +2.69 | −1 |
| Own army | −7.12 | −5 |
| Enemy army | −13.19 | −8 |
| Own strength | +175,808 | −160,363 |
| Epoch | +0.75 | +1 |
| Raids sent | +2.44 | +1 |

Relative exchange improved on ten maps and on twelve in the recent
window. Raw exchange improved on eight. No outcomes changed (four wins,
two losses and ten time limits each). No fresh attacks left during a
home alert. Only 13 games reached Bronze at the common sample, down
from 15. On the 13 that reached it in both arms the average and median
were 1.59 minutes earlier. The weaker median army and the two missed
advances deserve separate investigation.

On 2941 the [return deadline](results/classic_return_deadline.csv)
reduced the raw advantage from 12,040 to 6,450. The full relative
advantage also fell, from 23,479 to 22,149. In the final ten minutes,
raw exchange slipped from +650 to +195 while relative exchange rose
from +1,002 to +3,422. Classic lost 2,235 against deposits of 16,324.
Its opponent lost 2,430 against 2,974. The same engagement cost about
14% of one side's production and 82% of the other's. The full deposit
lead after unit losses rose from 68,144 to 86,599. This is a single
changed map among the 16 return-deadline pairs.
