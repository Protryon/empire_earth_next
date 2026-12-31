# A replacement guard when the last producer cannot fill the requests

## Blue’s opening in game eight

[In the rematch](CLASSIC_GAME_8.md), Blue lost a Barracks and its
last soldiers. It lacked a producer that could meet the Slinger
and Horseman orders in time. Its remaining Barracks
could train Spearmen. Making the existing requests more urgent
without allowing a substitution left all 6,333 recorded ticks,
9,372 commands and 540 samples unchanged through minute 90.

Allow the remaining producer to supply a different land soldier
within the budget below. Blue ordered its first substitute Spearman
at 60:55.392. The [earlier simulation records](results/classic_pace_small_guard_verified.csv)
match. Blue had no military in 25 of 25 half-minute observations
from 58 through 70 on the old orders. Under the new rule that
became seven. It reached Bronze 46 seconds later.

Between 60:30 and 72:30 losses went from eight workers to ten, zero
other units to five and three buildings to one. At minute 100 Blue
had 154 land workers and ten military. Previously it had 172 and
44. At 112:30 the alternative was a full age behind the reference.
The extra production worked. The soldiers did not secure the
town in this game. Check [ages](results/classic_pace_small_guard_ages.csv),
[forces](results/classic_pace_small_guard_samples.csv) and
[losses](results/classic_pace_small_guard_losses.csv).

## Eight other seats

Compare `0e4c9fcdef` to `e01b328c62` from Prehistoric to minute 115.
We selected seats with a depleted Copper army. This overrepresents
places the proposal can help. Seven changed. Two games were lost
and six still open on both sides. Across [all eight](results/classic_pace_small_guard_pilot.csv)
the changes in army, military exchange and exchange adjusted for
income were +20.75, +2,823 and +2,715 on average. Medians were
+6, +2,618 and +1,069. Six improved on both exchange measures.
Average metal fell by 190 and spending rose by 1,023.

[After the first different command](results/classic_pace_small_guard_pilot_windows.csv)
the seven changing seats lost 39 workers in two minutes against
11 before. One contributed 24 of the extra 28 casualties. On
58405 seat two the enemy had about 100 military two minutes
after the change. Both versions lost. An improvement in mean
exchange can hide a much worse local collapse. At the last common
samples across all eight, cumulative civilian combat deaths went
from 869 to 826. The median change was one extra death.

## Decision for 58801–58824

Compare `2aa9f6d1b7` to `675c534a40` with the guard assignment
fix in both. Keep the new Copper towers, scout and sustained push
experiments off. Use a reference mirror and play each trial seat
against the reference on 24 new maps from Prehistoric. Use the
[frontier settings](CLASSIC_FRONTIER_TOWERS.md) with both resource
levels. No cheats. Score at 150, 210 and 300 game minutes. Pair
within seat, then average both seats on each map. Count changes,
report mean and median, intervals and results with individual maps
removed. Include the unchanged seats.

* After ordinary purchases, check Copper towns with at least
  12 workers and fewer than six land military including paid orders.
  Require a full reserve and an estimated bottleneck at least
  180 seconds from the age price at current income. This estimate
  updates with the economy. It does not schedule a time to advance.
* Try an existing request first if the reserve can be refilled
  in time. Otherwise try a trainable land soldier at an idle
  producer. Leave food for two citizens. Where the normal refill
  rule blocks a substitution, each resource it draws from the
  reserve must cost at most half a minute of that resource's income.
  Spend through the ordinary purchase and ledger. Never grant a unit.
* Compare the first paid orders, surviving force, workers and
  completed structures lost, time to Bronze, metal, spending and
  both measures of military exchange. At two, five, ten, twenty
  and forty minutes after the first change retain only pairs
  reaching each window. Also use the last common sample for every
  changed pair. Check for concentrating losses at a single base
  and sending new soldiers alone into an overwhelming defense.
