# Paid improvements for the main army

## Question and test plan

Can Classic improve its largest fielded class and a separate battery
before a raid without cutting too far into recruitment or the next
epoch? Test `20c7d72434` against `97c1fe0065` with the same
[paid rules](CLASSIC_PAID_UPGRADES.md) for both sides.

Use 53201–53224 as fresh maps. Alternate Low and High resources in
pairs, random civilizations, Small Continental, 600 population per
player. Run all three games on each map from Prehistoric to victory
or minute 300. The first is a mirror of the previous policy. Change
each seat separately against the same opponent. Require identical
initial state, commands leading up to the change and checksums before
the first differing order. Keep unaffected pairs and time limits.
Use the map as the sampling unit.

First check the bills. Match every `army.primary` to an accepted
`next.cmd improve` for that seat, unit class, attribute and tick.
Check military losses at replacement cost, then their cost relative
to the two economies, along with worker deaths, army size and
strength, actual spending, unspent wood and progress through ages.
Compare the same game time on each pair. Inspect minutes 90 and 120
for early recruiting costs. Check outcomes at 150, 210 and 300,
including the mean, median, weakest quarter, bootstrap interval,
sign test and effect of omitting any one map. Improvements to the
battle exchange and ability to replace losses matter even when
many games remain open. A claim of higher win rate needs independent
outcome evidence.

The initial pilot on 53101–53116, restricted three-player games on
52401–52408 and the [Game 6 rematch](CLASSIC_GAME_6_REMATCH.md)
are development evidence. The pilot queried an empty `siege`
category. Its 29 earlier purchases in the two-player screen benefited
regular troops. Test a real battery separately as well.

## Rule

The [purchasing pass](../../data/ai/classic_lua/purchasing.lua)
checks every 15 game seconds from Copper, after emergency recruiting,
age conversions, tower range and worker research. Use normal
land games with job-based hiring and improvements enabled above Easy.
Count only owned units of the same class. A group qualifies at 12
soldiers or three of the same [anti-tower gun](../../data/ai/lib/tactics.lua).
The [unit API](AI_LUA_UNITS.md) groups both under `soldier`.

Try the battery first. Try range, attack and hit points, through
level two. Spend up to 15% of the group's replacement cost, or
35% on battery range. Keep the price of two citizens in food and
honor the normal building, upgrade and epoch budgets. Stop on the
first accepted order and reread the bank. The existing raid planner
can still order improvements separately.

[Tests](../../tools/classic_ai/primary_upgrade_tests.lua) check the
thresholds, mixed units, cooldown, reserves, refusals and switches.

## Results with paid upgrades

The [command audit](results/classic_pace_primary_proof.csv) and
[matched seats](results/classic_pace_primary_effects.csv) cover
two separately frozen installations. Both use the same paid rules on
both sides. Each changed pair first differed on an improvement order.
The trial changed 40 of 48 seats in the study and 15 of 16 on the
fresh check. The other nine seats count in the results.

| Build | Maps | Games | Orders by the new rule | Range orders on towers |
| --- | ---: | ---: | ---: | ---: |
| Study, 53201–53224 | 24 | 72 | 351 | 96 |
| Fresh check, 53301–53308 | 8 | 24 | 128 | 32 |

The study ran the optimized simulator at `97c1fe0065`. The army
bought 134 attack, 119 range and 98 health improvements. Eight
receipts fell in spending intervals where the old price quote
disagreed with the debit. Twenty-four tower receipts did too.
A shared interval cannot identify which order caused a difference.
The [price fix](CLASSIC_PAID_UPGRADES.md) uses the actual account
rounding. Keep these earlier results separate.

The fresh check ran `0e5445c51f` against `4a460305a7` on the fixed
simulator. All 128 new orders and 32 tower orders matched payment.
For 74 army orders and every tower, the adjacent balance confirmed
the amount. For 54 army orders, the sum of known prices in the
accounting interval matched spending. This verifies payment, not
completion. In the [battle tests](CLASSIC_BATTERY_UPGRADES.md) we
also checked the live attack and range after the upgrade took effect.

Both runs used the installed database `a278a638706f95e4` and
language overlay `78dadc79d9427c8b`, with deposits and spending on.
The executable SHA-256 digests were
`9b5a36a42ccf22ebb9717c8f307bfe07ab8dfbe38560f8f9e1d6308e59cc2969`
and `aa654b35d77bbe72fb9b62eef90171a29b61251f625cd7cd2228f33f1eac9764`.
Use the [release panel](../../tools/classic_ai/release_panel.py)
and a full Prehistoric mirror per seed. Never reuse a save from
before the upgrade rule changed.

### Exchange and outcome

The numbers below are changes per seat at the last common sample
of each pair. Average the two seats on a map before calculating
the median, interval and sign counts. Raw exchange is enemy military
replacement cost lost less our own. The strategic measure weights
cost by the opposing economy's share of both sides' production.
The stricter version deducts unspent stock from both sides' deposits.

| Measure | Study mean | Study median | Check mean | Check median |
| --- | ---: | ---: | ---: | ---: |
| Raw military exchange | +2,918 | +1,954 | +1,177 | +2,251 |
| Exchange adjusted for production | +4,478 | +2,453 | +2,040 | +1,061 |
| Adjusted after deducting stocks | +3,288 | +1,762 | +2,548 | +1,987 |
| Land workers killed by opponents | −13.7 | −4.5 | +29.3 | +21.3 |
| Living workers | +2.8 | +2.3 | +5.4 | −18.8 |
| Army size | +1.3 | +0.3 | +1.9 | −4.3 |

Raw exchange improved on 16 of 24 maps, then five of eight.
In the first ten minutes after the changed order it improved by
165 on average across 40 changed seats and by 284 across 15 on
the fresh build. In the study, military losses fell 7.5% and the
opponent's fell 0.5%. The cost of the weakest quarter matters.
The six worst maps averaged −4,260 in raw exchange. The bootstrap
interval for the mean was +337 to +5,686 and the two-sided sign
test gave 0.152. In the fresh check the two worst maps averaged
−10,839. See the [full statistics](results/classic_pace_primary_summary.csv)
for the 10,000 map resamples, sign tests, medians and leave-one-out
ranges. The percentage field should only be used for positive
quantities. Exchange can cross zero.

| Minute | Study wins / losses / open | Check wins / losses / open |
| --- | ---: | ---: |
| 150 | 5 / 5 / 38 | 1 / 1 / 14 |
| 210 | 17 / 13 / 18 | 5 / 2 / 9 |
| 300 | 21 / 16 / 11 | 7 / 5 / 4 |

The [game records](results/classic_pace_primary_games.csv) include
the mirrors. The [outcome table](results/classic_pace_primary_outcomes.csv)
counts just the switched seats. At 300, five study maps favored
the trial and 19 had even outcomes across seats. In the check,
two favored the trial, one favored the previous policy and five
were even. This supports a better exchange. It leaves the effect
on win rate unresolved.

### Costs and warnings

Use the [actual bills](results/classic_pace_primary_payments.csv)
through the last complete spending interval, matching the two
report times within 15 seconds. Deposits minus remaining stock
in the seat table exclude starting balances and can differ from
the bills. Early snapshots keep pairs that reached the stated minute.

| Spending category | Study at 90 | Study at 120 | Study final | Check final |
| --- | ---: | ---: | ---: | ---: |
| Soldiers | −7.6% | −3.5% | −5.9% | +2.3% |
| Improvements | +60.8% | +76.3% | +74.4% | +87.3% |
| Epochs | +3.1% | −5.2% | −2.7% | −0.6% |
| Total | −1.1% | −2.1% | −2.7% | +2.2% |

The [early snapshots](results/classic_pace_primary_rollup.csv)
show 3.5 fewer troops at 90 and 0.8 fewer at 120 on the study.
The fresh check had 21.4 fewer at 120 across 14 surviving pairs.
By the shared final sample, army headcount rose 2.0% and 2.6%,
while reported strength changed −2.0% and +9.2%. Nonwood deliveries
changed +0.2% and +0.9%. Both studies warrant watching mining and
the ability to rebuild the army after an attack. The check had
17% more citizen deaths, especially at 53302 and 53307 in seat one.
Do not infer better civilian safety from the first sample alone.
