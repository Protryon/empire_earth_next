# Where did the second barracks go?

On map 56807, player two sent the **same builder** to lay the same
numbered barracks at (44,49) in one replay and (44,51) in the other.
The old comparison first saw a different simulation tick, then a
different order. Both players had already made a different decision.

## Reading the log

An accepted barracks, archery range, stable or siege factory now
writes `trainer.site` with foundation ID, class, tile, town and worker.
The native build order gives the building class, foundation ID and
builder, but omits the tile. Match the receipt to a successful order
by time, seat and foundation ID. Compare tiles only with a receipt in
**both** logs. A missing note on an older build proves nothing. Use
the same rule for the tower that claims a mine, alongside the other
two tower receipts. Repeated receipts for one foundation on one tick
fail the comparison.

For siege replays, a `fort.cover` message about excluding a remote
escort target has no volley group. The battle scorer recognizes that
separate format and still rejects incomplete bombardment records.

## Eight short replays

From the same Prehistoric openings, compare the placement on
`e04fb1f5dd` against a search for free space five to twelve tiles
from town if a second producer would land outside the core. That
search found no substitute here. The added log and the search left
all eight [tick, order and sample streams](results/classic_pace_training_same.csv)
unchanged through the shared check time. Use those recorded sites
as the control. Start by searching nearer an active drop site instead
of further away when a completed building of the same type already
exists from Copper on. Both searches require a clear margin and
check danger. The first difference on every map was a different
[foundation tile](results/classic_pace_training_sites.csv). Seven also
changed the worker.

| First different foundation | Usual search | Near ring first |
| --- | ---: | ---: |
| Median distance from town, tiles | 19.9 | 17.5 |
| Orders to train units in the first ten minutes | 10 | 19 |
| Orders in twenty minutes | 45 | 50 |
| Sites training by twenty minutes | 8 | 7 |

Times start at placement. These are paid training orders, so a unit
need not survive or even finish. The panel selected troubled towns,
one seat per map, and stopped at the earlier finish or minute 140.
Outcomes stayed at one win, one loss and six unresolved. At the
[shared finish](results/classic_pace_training_effects.csv) the mean
army rose by 8.25 while the median change was −3. Citizen combat
deaths fell by 7.6 on average, median −1. Raw military exchange fell
1,044 on average and rose 198 at the median.

Keep the trace and comparison fixes. Leave the search unchanged for
now. A close ring around a working drop site can still be over twenty
tiles from home. Check whether a shorter walk or a military escort
helps builders actually finish under pressure.
