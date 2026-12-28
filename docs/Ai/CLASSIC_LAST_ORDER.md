# The last standing order before a new age

A defense alarm used to disable the age check on every standing
replacement. A town could pay for a class about to leave the lineup
seconds before it could afford the next age. On 3923 a Knight used
the limiting resource. Keeping the order open brought the Renaissance
payment forward by 86 seconds.

[Purchasing](../../data/ai/classic_lua/purchasing.lua) now makes a
narrow exception during alarms. It requires Bronze or later, a pending
advance with the full reserve, 12 soldiers already out and at least 24
in the field or in paid production. When the estimated wait at current
income is at most 30 seconds, defer a superseded unit only if buying
it would push the projected payment back. Use the live stock after
earlier purchases. Other roles can still train, including a unit kept
in the next age. The quiet-town rule still uses the longer horizon
and extra slack. Direct defense purchases retain priority.

## Follow the money

[32 Prehistoric starts](results/classic_last_order.csv) gave three
different training decisions. The other 29 reproduced the original
ticks through the common sample. All three towns [paid earlier](results/classic_last_order_ages.csv).
The estimates at the decision were optimistic. Even with the new rule,
these purchases took 24 to 57 seconds. Income changes, other spending
and the research schedule still matter.

| Map and seat | Held unit | Estimate | Original payment | New payment | Next age |
| --- | --- | ---: | ---: | ---: | --- |
| 3875 second | Bronze Spear Cavalry | 16 s | 80.028 s | 57.456 s | Dark |
| 3923 first | Knight | 17 s | 115.938 s | 29.754 s | Renaissance |
| 3927 first | Phalanx | 11 s | 130.302 s | 23.598 s | Middle |

The first win became a time limit. The other two games still ran
to the limit. The change in lead excluding wood was −42,583, −25,513
and +27,244 respectively. The [first ten minutes](results/classic_last_order_windows.csv)
gave 2,115 better aggregate military exchange. These different time
scales motivated a check of sensitivity to the random sequence.

## Repeat the same payment decision

Give both seats under comparison the same extra draws in separate
games. Each run changes only the candidate player's stream at the
decision. Check the earlier simulation ticks, the recorded draw
values and their shared prefix. The [nine repeat pairs](results/classic_last_order_draws.csv)
use one, five or ten draws on the same three maps. This tests
sensitivity at those decisions. It adds no independent maps.

The [age payments](results/classic_last_order_draw_ages.csv) came
earlier in all nine repeats. Combining them with the first three gives
a mean gain of 73.7 seconds and median 86.2. Every first economy
sample in the new age also came earlier. The lead excluding wood
on 3875 swung to +56,669, +54,938 and +186,886. The mean increase
across the twelve pairs was 21,571, median 2,989. Removing the single
largest gain leaves a mean of 6,542. Raw military exchange averaged
+1,832, median +890, and averaged −326 after removing its best pair.

The table combines the first three with the [repeat windows](results/classic_last_order_draw_windows.csv)
from the first difference. Civilian casualties early in the defense
are a real cost to watch. The gate stays narrow.

| Time since decision | Our civilian deaths before → after | Military exchange before → after |
| --- | ---: | ---: |
| 3 min | 25 → 49 | −6,805 → −3,740 |
| 10 min | 95 → 95 | −10,625 → −945 |
| 20 min | 216 → 192 | −12,170 → −3,540 |

## Reproduce

Use the [relief schedules](CLASSIC_RELIEF_POSTS.md), control
`7fff29b408` and [nearfinish](../../tools/classic_ai/pilots/campaign/nearfinish.patch).
The first panel uses `nearhull`, the second `hullswap`. Keep their
respective opponents. For the repeats use the `standing` hook in
[decision_rolls](../../tools/classic_ai/pilots/recovery/decision_rolls.py)
with `alter` applied to both copies of the candidate seat's
`purchasing.lua`. The three decision times above in row order are
5,117,633, 9,134,936 and 7,640,054 ms. Cap those repeat games at 210,
180 and 150 minutes respectively. The original games had a 210-minute
limit. The labels end in `b` for control and `t` for trial.

Run [refill_clocks](../../tools/classic_ai/pilots/recovery/refill_clocks.py)
and [defense_reach](../../tools/classic_ai/pilots/recovery/defense_reach.py)
with the runs directory, an output CSV and the paired scores. In
the age report `end_ms` is the common cutoff, `paid_ms` the accepted
research command and `sample_ms` the first economy sample in the
new age. The [production tests](../../tools/classic_ai/replacement_tests.lua)
cover live versus paid defense, delayed upgrades and purchases
that can replenish before the bottleneck clears.
