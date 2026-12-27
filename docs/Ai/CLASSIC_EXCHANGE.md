# What a fight costs Classic

[Adjusting for unused wood](CLASSIC_STOCKPILES.md) tests whether either
player can actually use the extra production implied by their deposits.

[Before and after shared strategy](CLASSIC_ARCHITECTURE_RESULTS.md)
compares the defaults with both earlier policies across 32 maps,
including 16 fresh maps and an audit of home recalls.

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

For a live decision, strategy estimates the resource cost of replacing
the outgoing force from its own recent deposits and production sites.
See [which battles to take](CLASSIC_CAMPAIGN_BUDGET.md#which-battles-to-take)
for that rule and its measurements.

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

## Progress since centralizing purchases and operations

The [first comparison](results/classic_since_centralization.csv) starts
with 770d1320b5 (`field`), the centralized strategy with the return
deadline. The [second comparison](results/classic_since_dispatch.csv)
starts with 9fcd65dd19 (`dispatch`), which already coordinated worker
and army safety but still distributed spending decisions. Both end
at 738329a440 (`census`). The intervening changes include pricing
departing soldiers against income, limiting repeated defense scans,
financing an affordable emergency defender and checking actual
membership before a town attack. See [the experiments](CLASSIC_CAMPAIGN_BUDGET.md).

Replay 2932–2947 with [the same settings](CLASSIC_PURCHASING.md#reproduction).
Only one seat changes. Use the earlier of each pair's last complete
sample for the two players' scores. Count a win at the game's actual
end. Different end times change the comparison window. Adding deltas
from separate experiments would give a different answer.

| Change per game | Since centralized strategy, mean / median | Since shared dispatch, mean / median |
|---|---:|---:|
| Net resource lead after losses | +4,907 / 0 | +10,569 / +4,868 |
| Own deposits | +182 / 0 | +3,755 / −1,182 |
| Opponent deposits | −2,494 / −489 | −2,881 / −626 |
| Military exchange | +1,477 / +383 | +2,910 / +993 |
| Relative military exchange | +1,788 / +217 | +5,680 / +973 |
| Relative exchange in the last ten minutes | −200 / 0 | +1,206 / +491 |
| Own civilian combat deaths | −6.44 / 0 | −4.25 / −2 |
| Enemy civilian combat deaths | +15.44 / 0 | +24.31 / +27 |
| Workers | +6.69 / 0 | +3.94 / +3 |
| Own soldiers | +18.69 / +2.5 | +9.94 / −1 |
| Enemy soldiers | −7.69 / −1 | −17.94 / −9 |
| Own buildings lost | −1.88 / 0 | −3.5 / −4.5 |
| Enemy buildings lost | +16.62 / 0 | +10.38 / +12.5 |
| Raids | +0.56 / 0 | +2.94 / +1.5 |
| Epoch | +0.06 / 0 | +0.69 / +1 |

The two exchange measures each improved on eight maps, tied on six
and declined on two since `field`. Net resource lead improved on
seven, tied on six and declined on three. Excluding each measure's
best map separately leaves mean gains of 1,023 raw, 1,149 relative
and 3,465 net resources. The earlier `dispatch` comparison is more
sensitive to an outlier. Its net advantage increased on eight maps
and fell on eight. Excluding its best map leaves a gain of 1,901.

Each version won the same four games, lost two and timed out on ten.
Three wins came 15.2, 11.9 and 5.1 minutes earlier than `field`.
The fourth was unchanged. Relative to `dispatch` the wins were
slower, including 24 minutes on 2937 and 59 minutes on 2944. At the
respective final ticks, 15 reached Bronze in `dispatch`, 14 in
`field` and 15 in `census`. At the earlier shared cutoff with
`dispatch`, `census` had reached it in only 13, matching the
timing caveat above.

### With the second army

[Reinforcing active raids](CLASSIC_CAMPAIGN_BUDGET.md#reinforcing-a-raid)
at 938dd2cb70 changes the endpoint. Repeating both comparisons from
the original recordings gives these per-game changes.

| Measure | [Since field](results/classic_reinforce_since_centralization.csv) mean / median | [Since dispatch](results/classic_reinforce_since_dispatch.csv) mean / median |
|---|---:|---:|
| Net resource lead after losses | +5,915 / 0 | +11,357 / +4,868 |
| Own deposits | +187 / 0 | +3,737 / −1,938 |
| Opponent deposits | −3,055 / −907 | −3,590 / −177 |
| Military exchange | +1,364 / 0 | +2,646 / +993 |
| Relative military exchange | +1,796 / 0 | +5,514 / +973 |
| Relative exchange in the last ten minutes | −112 / 0 | +1,102 / +1,222 |
| Own civilian combat deaths | −6.69 / 0 | −4.44 / −5.5 |
| Enemy civilian combat deaths | +23.81 / 0 | +29.06 / +27 |
| Workers | +8.44 / +2 | +6.38 / +10.5 |
| Own soldiers | +17.19 / +2.5 | +11.38 / −1 |
| Enemy soldiers | −7.38 / −0.5 | −17.38 / −10 |
| Enemy buildings lost | +20.38 / 0 | +12.88 / +12.5 |

Compared with `field`, the enemy deposited less in ten games and
the same in six. Our deposits rose in five, fell in five and tied
in six. Net lead improved in seven, fell in three and tied in six.
Dropping the largest net gain still gives +4,540 on average.
The equivalent figure against `dispatch` is +2,742.

The fifth win came on 2942. Three previous wins finished 22.1,
12.7 and 5.1 minutes sooner than `field`, the fourth at the same
time. Against `dispatch`, three of those four still took longer.
The same 16 maps are used repeatedly to diagnose decisions.
Treat these as measurements on those maps, with limited evidence
for the rate of wins on new maps.

## Rechecking historical experiments

The [frozen comparison table](results/classic_exchange_retrospective.csv)
has 164 paired comparisons in 162 files through 58c850c062. The initial
scan found 172 files with 16 or more maps somewhere in each file. Split
them by panel and trial, use the first policy in file order as reference
and name both policies in the output. Eight candidate comparisons had
too few maps per arm, four covered different games and six used
different clocks. Reject a whole comparison if a key repeats, a
required field is absent, the raw loss arithmetic disagrees or a
deposit denominator is zero. The timeout-only sample can differ after
the common cutoff.

Subtract the reference from the candidate in each seed, seat and
Copper offset. Average offsets within each seat, then seats within
each map. Give each map one vote for the mean and median. The two
omission columns remove the best and worst map for that measure.
Results are fractions of wins and losses. A timeout remains a timeout.
Some tables share games and some include an older policy in the
candidate seat. These counts describe the historical comparisons,
not independent estimates of the odds of improving Classic.

| Raw to relative change | Mean | Median |
|---|---:|---:|
| Negative to positive | 17 | 12 |
| Positive to negative | 18 | 4 |
| Same sign, including two zeros | 129 | 135 |
| One tied measure | 0 | 13 |

In seven comparisons both raw statistics were negative and both
relative statistics positive. Only four stayed positive on average
after dropping the best map.

| Comparison | Raw mean | Relative mean | Relative median | Relative mean without best |
|---|---:|---:|---:|---:|
| [Recheck queued building plots](CLASSIC_FOUNDATIONS.md) | −858 | +1,079 | +35 | +484 |
| [Game 3 opponent, returnopp](CLASSIC_PLAYTEST_RECHECK.md) | −1,678 | +1,626 | +1,648 | +920 |
| [Game 3 opponent, sunopp](CLASSIC_PLAYTEST_RECHECK.md) | −1,453 | +1,819 | +953 | +607 |
| [One home hospital](CLASSIC_ROLL_COMPARISONS.md) | −8 | +408 | +27 | +95 |
| [Forecast training budgets](CLASSIC_INCOME.md) | −1,496 | +244 | +247 | −250 |
| [Earlier mining, ore](CLASSIC_MINING_LIVE.md) | −849 | +16 | +47 | −217 |
| [Earlier mining, paymine](CLASSIC_MINING_LIVE.md) | −701 | +68 | +4 | −97 |

The plot check, single hospital limit outside Deathmatch and earlier
mining are already in Classic. The two old opponent comparisons
increased citizen losses by 47 and 31 per map and each lost two more
games. The forecast rule is worth narrowing. On its High rematch the
projected bottleneck changed 58 times and the town went up an age
over half an hour later. A short, bounded allowance for defenders can
test the idea without extending every unit order.

A useful control for the interpretation is
[short-range escort rescue](CLASSIC_FIRST_HIT.md). The mean moves from
−22 raw to +1,868 relative and the median stays zero. Its first five
minutes in the field cost more escorts and it destroyed fewer towers.
Keep judging a rescue on those direct results.

### Reproduce the scan

Use a fresh directory on disk. The archive fixes the inputs and
excludes later experiments. The scanner reads only CSV tables.

```sh
work=$(mktemp -d ./exchange.XXXXXXXX)
git archive 58c850c062 docs/Ai/results | tar -x -C "$work"
python3 -IB tools/classic_ai/exchange_panels.py "$work/docs/Ai/results" "$work/report.csv"
cmp "$work/report.csv" docs/Ai/results/classic_exchange_retrospective.csv
```
