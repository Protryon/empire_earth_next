# Starting a Copper attack against a Bronze town

On 64007 P2, 30 soldiers marched out. Dispatch recalled them
under a home alarm. Just 5.1 seconds after their return, all 30
headed out again with 14 more. The opponent had reached Bronze.
Classic was still saving for it. **All 44 soldiers died in five
minutes.** In the replay eight of the same 44 died.

## Decision

[Strategy](../../data/ai/classic_lua/strategy.lua) in `4b25bf819f`
checks the public age of each potential opponent before ordering
a new attack column. When Classic is in Copper and working on
Bronze, pass over a town that has already advanced. The rule
applies during saving and research. It ends when Classic advances
or drops the plan. It adds no timer.

Other opponents are still available. Existing armies keep their
orders, raids can still strike exposed workers, and the town can
still buy troops to defend itself. A game that ends in Copper
cannot wait on Bronze. Missing reports of the enemy's age do
nothing. The earlier check for known fortifications stays in
place. `strategy.operation kind=column state=bronze` records a
deferred order when no other target qualifies.

## How often the decision arises

Look through minute 120 or Bronze, whichever comes first, in 629
Classic seats across 23 earlier comparisons. Count decisions by
seat and strategy step. Forty decisions in 35 seats produced
80 group records because the same order also created a naval
group. Fifteen land columns actually marched in Copper. Orders
for a new column against an opponent already ahead appeared in
**three seats**. All four decisions in those seats came while
saving for Bronze, before payment. This is a rare opportunity.

Replay all three on their original versions and opponents,
changing only this decision. The base versions for 64007, 63511
and 63214 are `22944dd305`, `6c3f7411ae` and `82d0246caf`.
The comparison clock starts at the first changed command or
sample. Include later orders and losses throughout the town.

| At twenty minutes | 64007 P2 | 63511 P2 | 63214 P1 |
| --- | ---: | ---: | ---: |
| Military deaths | 51 → 24 | 114 → 45 | 43 → 24 |
| Worker combat deaths | 4 → 1 | 51 → 11 | 16 → 12 |
| Enemy workers killed | 5 → 4 | 4 → 10 | 0 → 1 |
| Military exchange | −345 → +1,630 | −2,910 → +500 | +1,170 → +1,675 |
| Workers on land | 174 → 165 | 175 → 185 | 190 → 148 |
| Army | 39 → 49 | 26 → 35 | 41 → 39 |
| Bronze reached, decimal minutes | 69.95 → 69.95 | 67.71 → 68.39 | 72.75 → 71.55 |

At five minutes, military deaths fell from 103 to 39, with
five fewer enemy workers killed. By twenty minutes, military
deaths fell from 208 to 93 and worker deaths from 71 to 24.
Raw exchange improved on all three, by 1,963 on average and
1,975 at the median. Exchange adjusted for spending improved by
1,209 on average and 1,614 at the median, falling by 563 on 63214.

**Less spending remains a concern.** Over twenty minutes the
towns used 72,951 → 58,278 resources, down on all three maps.
At minute 80 on 63214 the new town had 4,097 food, 59 wood
and 29 cutters. It counted 29 wood jobs and wanted 141 land
workers. It had 153. All ten hiring sites were free. The
control had 74 cutters and 60 wood jobs. The wood shortage
and hiring decision deserve a separate test.

The earlier experiment on 64007 and the cleaned up rule agree
for the first five minutes. At 70.31 minutes the town sent the
same citizen into a different building. In the other two seats
the plays agreed all the way to the earlier stopping point.
All figures above come from the final rule, replayed separately
from the experiment.

All three games still ended in defeats. The time to defeat
rose by 28.1, 3.3 and 42.4 minutes respectively. Delaying the
loss is useful evidence about recovery. A win rate needs a
separate comparison on fresh maps.

## Why change the plan before assembly?

Another experiment checked again at departure. That included
two formations ordered before their opponent advanced. Across
four changed seats, five-minute military deaths fell from 122
to 76, worker deaths rose from 12 to 17 and enemy worker kills
fell from 27 to eight. At twenty minutes the totals were 316
→ 259, 154 → 112 and 29 → 26. In one of these games an alarm
broke up a waiting formation and a raid immediately reused
the soldiers. Holding a ready army has its own dispatch costs.

## Evidence

In the tables, `plan` is the change above, `muster` tests the
departure check and `recover` also keeps a waiting formation
together through an alarm. The comparisons overlap. In the
town windows, 300 denotes the common endpoint, which can come
much earlier. The roster follows individual unit IDs for five
minutes after the second decision on 64007. A blank death time
means the soldier survived that interval.

[Seats screened](results/classic_pace_bronze_orders_survey.csv) ·
[Group orders](results/classic_pace_bronze_orders_orders.csv) ·
[First differences](results/classic_pace_bronze_orders_checks.csv) ·
[Departures and age changes](results/classic_pace_bronze_orders_events.csv) ·
[The 44 soldiers](results/classic_pace_bronze_orders_roster.csv) ·
[Town windows](results/classic_pace_bronze_orders_town.csv) ·
[Replay checks against the pilot](results/classic_pace_bronze_orders_verify.csv) ·
[Results through game end](results/classic_pace_bronze_orders_results.csv)
