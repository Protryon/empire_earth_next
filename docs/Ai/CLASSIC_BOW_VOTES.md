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

## Reproduce

Use [the bow quota schedules](CLASSIC_BOW_LINE.md), labels
`bowquota` and `quotaswap`, as controls. Read seats from the
score files. Apply [bowvotes](../../tools/classic_ai/pilots/campaign/bowvotes.patch)
or [bowcall](../../tools/classic_ai/pilots/campaign/bowcall.patch)
separately. Give the runs directory, output CSV and paired scores
to [bow_windows](../../tools/classic_ai/pilots/recovery/bow_windows.py)
and [defense_reach](../../tools/classic_ai/pilots/recovery/defense_reach.py).
