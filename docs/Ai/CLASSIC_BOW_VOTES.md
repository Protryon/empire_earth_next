# When to increase the archer target

Classic already uses the [counter table](CLASSIC_COUNTER_SLOTS.md)
to fill attack slots. For the [standing army](CLASSIC_BOW_LINE.md),
count visible, armed enemy soldiers outside transports and buildings
within 40 tiles of town. If four or more list the available foot
archer's AI kind as their first counter and those votes cover at
least half the group, increase the bow quota for three minutes.
Each of four batches trades one more infantry place for an archer,
subject to income. This rule stops at Renaissance.

## Pilot

[Eight selected starts](results/classic_bow_votes.csv) changed
from one win, four losses and three timeouts to one win, three
losses and four timeouts. Two games were unchanged. Military
exchange improved in five and fell in one. Mean gain was 2,750,
median 3,005. With income adjustment and stored wood discounted
these gains were 4,867 and 1,186. Workers fell by 2.1 on average,
with median change zero.

The lead excluding wood rose 10,774 on average with median zero.
One game, 3920 seat two, gained 74,086. Without that game the mean
gain was 1,730 and mean military exchange was up 1,282. The
[twenty-minute windows](results/classic_bow_vote_windows.csv)
had 260 civilian deaths against 255. Military exchange improved
by 4,460 in total.

### Which troops actually changed?

Only one first changed payment bought an archer. The [first
twenty minutes after different training receipts](results/classic_bow_vote_receipts.csv)
show how the size of a role affects the entire budget. These are
totals for the six changed starts.

| Measure | Normal quota | Larger quota |
| --- | ---: | ---: |
| Archers paid | 100 | 110 |
| Phalanxes and Pikemen paid | 321 | 235 |
| Workers paid | 201 | 217 |
| Archers killed | 116 | 95 |
| Phalanxes and Pikemen killed | 298 | 254 |
| Enemy soldiers killed by archers | 64 | 113 |

On 3920 seat two, archer kills alone went from 11 to 60. Across the other
five changed starts archers killed 53 soldiers under each rule.
The lower spear casualty count also came with markedly fewer orders
for spears. Distinguish reduced exposure from better survival per
soldier. On 3927 seat two, for example, the town had 60 fewer
workers left despite gaining 4,565 in military exchange.

[Buying the existing quota sooner](results/classic_bow_vote_priority.csv)
was a separate test. In the first four starts the rule kept the
same ticks throughout. The normal alarm order can already try a
bow first, and a full role has no outstanding need.

## Does the benefit survive a full schedule?

Repeat the [32 starts](CLASSIC_BOW_LINE.md) on two different
purchasing rules. The first uses [the early gun reserve](CLASSIC_GUN_BUDGET.md)
from Bronze, the second uses no special gun reserve. All starts use
the same bow line. Each comparison changes 15 games. The maps
overlap, so do not add these up as independent games.

| At the last common sample | With early reserve | Without reserve |
| --- | ---: | ---: |
| Wins / losses / timeouts, normal | 10 / 11 / 11 | 12 / 11 / 9 |
| Wins / losses / timeouts, larger quota | 9 / 10 / 13 | 11 / 10 / 11 |
| Mean worker change | +2.3 | +5.5 |
| Mean army change | +0.6 | +2.7 |
| Mean civilian combat deaths change | −4.2 | −3.9 |
| Mean military exchange change | +272 | −132 |
| Mean income-adjusted exchange change less stored wood | +679 | +508 |
| Mean lead change excluding wood | +2,672 | +3,225 |
| Mean lead change excluding wood without the biggest gain | −160 | −73 |

All medians over 32 starts were zero. Among the 15 changes, median
military exchange fell 135 in both comparisons. The median lead
excluding wood fell 1,040 [with the early reserve](results/classic_bow_vote_early.csv)
and rose 473 [without](results/classic_bow_vote_alone.csv).
The earlier increase of 74,086 on 3920 seat two is in the latter
sample. It is no longer the largest. On 3921 seat two, workers
went from zero to 121 and the lead excluding wood rose 105,448.
On 3923 seat two, workers fell from 166 to 111 and the lead fell
63,551. The first different order on both starts was a Phalanx
that the new rule skipped.

### Twenty minutes of play

Use the [first changed order or tick](results/classic_bow_vote_alone_orders.csv)
to count fighting and [changed training receipts](results/classic_bow_vote_alone_paid.csv)
to count the actual units involved. Each pair below gives totals
for the normal quota followed by the larger quota.

| Across 15 affected starts | With early reserve | Without reserve |
| --- | ---: | ---: |
| Own civilian combat deaths | 460 and 338 | 416 and 386 |
| Enemy civilian combat deaths | 67 and 107 | 113 and 112 |
| Raw military exchange | −12,445 and −1,260 | −12,820 and −2,705 |
| Archers paid | 203 and 222 | 207 and 229 |
| Phalanxes and Pikemen paid | 610 and 501 | 653 and 499 |
| Workers paid | 296 and 247 | 248 and 255 |
| Archers lost | 217 and 184 | 231 and 200 |
| Enemy soldiers killed by archers | 142 and 210 | 132 and 187 |

With [the earlier reserve](results/classic_bow_vote_early_orders.csv)
12 of 15 towns lost fewer workers. Without it ten lost fewer.
In both comparisons 11 of 15 improved military exchange with a
median gain of 655. [The first 10 minutes](results/classic_bow_vote_early_paid.csv)
are less conclusive. The job of guarding the line still matters,
and buying fewer spears changes how many can die.

[Gun use with the early reserve](results/classic_bow_vote_early_use.csv)
and [without it](results/classic_bow_vote_alone_use.csv) include
all departures from the first changed order or tick. These two
panels test whether the effect depends on another purchase rule.

### Combining two changes on one map

On 3923 seat one the early reserve alone ended with zero workers
and adding the larger quota ended with 114. Use a different
comparison here. Replay the *combination* against the original
policy with neither rule at the first reserve decision. At one,
five and ten extra draws, [the lead excluding wood](results/classic_bow_vote_joint_rolls.csv)
changed by −8,577, −49,210 and −42,452. The combined rule lost
more citizens on all [three branches](results/classic_bow_vote_joint_use.csv).
These branches measure the risk of using both rules early. They
cannot isolate the effect of bows.

## Reproduce

For the two full panels start at `4140d84d2d`. Apply
[archvote](../../tools/classic_ai/pilots/campaign/archvote.patch)
alone for the second panel. For the first panel use
[metalarch](../../tools/classic_ai/pilots/campaign/metalarch.patch)
in both arms and then [voteline](../../tools/classic_ai/pilots/campaign/voteline.patch)
in the trial. For the combination use the first panel's trial
and the second panel's control. Follow the matching procedure in
[the gun study](CLASSIC_GUN_BUDGET.md), including the artillery
report and the standing purchase hook for the extra draws.

Use [the bow quota schedules](CLASSIC_BOW_LINE.md), labels
`bowquota` and `quotaswap`, as controls. Read seats from the
score files. Apply [bowvotes](../../tools/classic_ai/pilots/campaign/bowvotes.patch)
or [bowcall](../../tools/classic_ai/pilots/campaign/bowcall.patch)
separately. Give the runs directory, output CSV and paired scores
to [bow_windows](../../tools/classic_ai/pilots/recovery/bow_windows.py)
and [defense_reach](../../tools/classic_ai/pilots/recovery/defense_reach.py).
