# Fund Bronze mining from current income

Classic now protects the price of one of the two Bronze mining
upgrades beyond the initial two minutes when it has full crews
and can replace the cost quickly. Both tools still cost 150 food
and 100 wood in these games. A faster purchase is useful wherever
the mine stays staffed. An army that loses the site also loses
that return.

## Where the delay came from

The [first 28 reserve decisions](results/classic_pace_bronze_tool_first.csv)
all had both tools by the time troops were needed. From the
arrival of Bronze, the median payment took 41 seconds for Metal
Working (gold) and 74 seconds for Hardened Chisel (iron). Nine
towns took more than two minutes on at least one. The slowest,
60714 seat one, took 38 minutes 42 seconds and 38 minutes 57 seconds.

On three maps, [instrumented replays](results/classic_pace_bronze_tool_audit.csv)
matched the original through minute 117. At each review log
which tool could be researched and why the town passed it over.
Of 408 [tool checks](results/classic_pace_bronze_tool_visits.csv)
on 60714, food or wood blocked 294, the age reserve blocked 56
and a home alert took precedence on 48. An eligible store was
idle whenever a tool reached the payment step.

## Policy

In [purchasing](../../data/ai/classic_lua/purchasing.lua) keep
the usual early upgrade window. After it, the following conditions
must all hold.

* The town is in Bronze with at least twelve soldiers, no home
  alarm and no pending age request.
* At least twelve workers are assigned to the resource that
  benefits. The town has a completed producer and the upgrade is
  available, allowed, unqueued and unpaid.
* The food and wood deposited in the last 60 strategy steps,
  about a minute, each cover the full price.

Protect one tool for the larger qualifying crew. Recheck the
conditions between reviews. The original hold cannot carry over
just because the two-minute window ended between steps. Release
the price on payment or when conditions change. The existing age
order, emergency worker exception and payment checks still apply.
The [tests](../../tools/classic_ai/crew_research_tests.lua) cover
both boundaries, a lost producer, a missing worker, an alarm,
a denied upgrade, an age request and an already paid or queued tool.

## Selected replay pairs

Use the six slow starts below to test the mechanism. Keep the
opponent `b3e1a46c8b`, original civilization, seat and resources
from the [column study](CLASSIC_RESERVE_COLUMNS.md#independent-comparison)
through minute 119. First test `18b24b1e51` against `1a739fec0e`.
Then compare the hardened version `c0416bb97a` with `eda2d57657`.
The second comparison includes intervening AI changes on both
sides of the test. These are the same six maps twice, selected
after observing the original delay.

All [paired checks](results/classic_pace_bronze_tool_checks.csv)
agree until the first new reservation. A
[reservation report](results/classic_pace_bronze_tool_spending.csv)
is a candidate for protection. Use the accepted
[research commands](results/classic_pace_bronze_tool_upgrade.csv)
for payments. Here are the changes in seconds for the second
comparison. Negative means earlier.

| Seed and seat | Metal Working | Hardened Chisel | Dark Age |
| --- | ---: | ---: | ---: |
| 60707/2 | 0 | 0 | 0 |
| 60710/2 | −185 | −200 | −114 |
| 60712/2 | −292 | −385 | +40 |
| 60714/1 | −1,876 | −1,814 | +89 |
| 60716/1 | −368 | −215 | −490 |
| 60717/1 | +615 | −215 | +135 |

On 60707 the later control had already paid for both within
52 seconds and the game matched through all 8,369 checks. On
60717 a separate [observer](results/classic_pace_bronze_tool_alarm_check.csv)
matched the initial trial through minute 84. After buying the
iron tool, a [home alert](results/classic_pace_bronze_tool_alarm.csv)
covered 51 of 57 remaining gold checks. Gold staffing fell from
18 to 12. Keep defense ahead of this purchase.

## Production and losses

In the first pilot eleven of twelve payments came earlier.
Metal deposits rose by 735 on average, median 466. In the
second comparison nine came earlier, two were unchanged, one
later. For the five changed pairs, the [town accounts](results/classic_pace_bronze_tool_results.csv)
start at the common sample just before the first reservation.
The 300 rows use the last common sample through minute 119.

| Change for those five pairs | Mean | Median |
| --- | ---: | ---: |
| Metal after twenty minutes | +571 | +437 |
| Metal through the end | +1,748 | +999 |
| Deposits less stock growth through the end | +5,580 | +825 |
| Military exchange | +1,162 | +1,995 |
| Worker deaths | −14.8 | +4 |
| Living workers | +22.6 | +3 |
| Standing army | +21.4 | +16 |
| Seconds to Dark | −68 | +40 |

**One recovery dominates the totals.** On 60716 the town had
96 more workers and deposited 9,266 more metal. Across the other
four changed games the total metal change was −524, military
exchange was −40 and worker deaths rose by 20. The
[crew records](results/classic_pace_bronze_tool_workers.csv)
use the mean sampled number assigned to each resource. They
include walking, transport bonuses and staffing changes. They
cannot isolate a percentage change in gathering speed.

Keep the rule for the direct purchase improvement. Treat the
economic result as provisional. Test `c0416bb97a` against
`eda2d57657` on fresh seeds 61101–61124, 12 Low and 12 High.
Run a mirror and both seat substitutions from Prehistoric
through minute 300 under the normal paid PGO settings. Keep
unchanged seats, unfinished games and both seats of each map
together. Separate technical failures. Compare payment timing,
delay to Dark, deposits less stock growth, metal, workers, army,
raw and economy-adjusted military exchange and match outcomes
at common times. Report medians, means and sensitivity to the
best and worst map.

## Results on the new maps

See [Bronze mining on 24 maps](CLASSIC_UPGRADE_RESULTS.md#bronze-mining) for payment timing,
combat, worker losses and the paired results.
