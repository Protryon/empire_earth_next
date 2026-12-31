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
levels. The lobby uses `cheats=none`. Both players retain the
usual [report and garrison permissions](CLASSIC_GAME_8.md).
Score at 150, 210 and 300 game minutes. Pair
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

## The first seven replacements

Seven seats out of 48 changed, all on separate maps. The first
payment in each was for an alternative class. The original player
bought a Horseman in one of those steps and bought no emergency
unit on the other six. The new player chose two Spearmen, three
Macemen and two Simple Bowmen. Five first orders used food below
the savings target, one used gold and one stayed entirely above
the target. Each payment has a matching accepted training receipt.

Sum the changes over those seven seats. Positive deaths and
structures lost mean harm to the player making the change.
For spending use the samples immediately before each boundary.
Deaths and lost structures use exact events.

| Minutes after the first change | Soldiers | Workers | Citizens killed | Structures lost | Metal | Spend | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 | +13 | −7 | +5 | 0 | +76 | +1,324 | −490 |
| 5 | +12 | +6 | +7 | −10 | −38 | −3,863 | +20 |
| 10 | +4 | +11 | +1 | 0 | +398 | +2,027 | −525 |
| 20 | +7 | +13 | +11 | −7 | +520 | −155 | −2,065 |
| 40 | −12 | +112 | −20 | +13 | +146 | +36,631 | +2,725 |

Bronze came a median 15 seconds later in the six pairs where
both players reached it. On 58811 the reference never did. The
trial got there at 95:30, lost 76 fewer citizens through the common
end and still lost the game. On 58818 the trial had lost 22 fewer
citizens ten minutes after the order and 91 more at the common
end. A quick increase in the guard gave no assurance of a
lasting recovery.

## Did the new soldiers die alone

Replay the seven changes on both policies. During the first ten
minutes after the order, compare each soldier first observed
outside a building with the other soldiers and the visible armed
land opponents at each player step. Carry the identity across
a class conversion. The logs matched the originals through
these windows on **42,400 and 42,623 command and sample records**
respectively. New observations can include a unit that has left
a building. This check covers all soldiers entering the field,
including those already in production.

| First ten minutes | Original | Replacement rule |
| --- | ---: | ---: |
| Newly observed | 98 | 117 |
| With an enemy within eight tiles at least once | 45 | 68 |
| With a recorded hit on a target | 26 | 47 |
| Killed | 18 | 31 |
| List cost of those deaths | 1,680 | 2,470 |
| Alone against at least three at the last observation before death | 10 | 14 |
| First observed with at least a full minute left | 77 | 105 |
| Died in that first minute | 7 | 9 |
| Died alone against at least three in the first minute | 5 | 2 |

For the isolation count, require an observation within 2.1 seconds
before death with zero other own soldiers and at least three
visible hostile soldiers, heroes or siege within eight tiles.
This misses friendly towers and support just outside the radius.
First-minute deaths barely changed as a fraction of those observed
early enough. More soldiers fought and more died over ten minutes.
Keep group movement and concentration on the defense worklist.

## Decision

Use the replacement rule in the default opening. It put an extra
13 troops in the field in the first two minutes across seven
depleted armies. Keeping the economy working still matters when
the army falls. On all 24 maps the mean worker difference was
+2.6, metal +228, net spending +761 and citizen deaths −0.2.
The median map change was zero for each. Omitting any one map
left the mean spending gain between +459 and +859.

Raw exchange averaged −378 and exchange adjusted for resources
used averaged −352, both with median zero. On 58824 the changes
were −20,220 and −20,049. The other 23 maps averaged +45 and
+68. Keep that game in the headline. The exchange risk is large
even where enough units are being replaced.

No game changed result at 150, 210 or 300 minutes. The trial had
10 wins, 10 losses and 28 open at 150, then 18, 18 and 12, then
22, 22 and four. The case for the change is the speed and cost
of rebuilding, with no demonstrated gain in wins. Check these
seven starts again after combining the change with the newer
mine and worker rules.

[Games](results/classic_pace_copper_guard_games.csv) ·
[Matched seats](results/classic_pace_copper_guard_effects.csv) ·
[Map statistics](results/classic_pace_copper_guard_summary.csv) ·
[Outcomes](results/classic_pace_copper_guard_outcomes.csv) ·
[Matched windows](results/classic_pace_copper_guard_windows.csv) ·
[Payments](results/classic_pace_copper_guard_orders.csv) ·
[Contact totals](results/classic_pace_copper_guard_contact.csv) ·
[Individual soldiers](results/classic_pace_copper_guard_fighters.csv)

### Recheck with the new mine and town exits

Replay the seven selected seats through minute 95 against
`fb6b881bd4` on both sides, then enable the new purchases for
just the test player (`057ecf0ade`, with the missing-count check
in `63585860e8`). Five still changed. Two minutes after those
decisions there were ten extra soldiers. At twenty minutes there
were **24 fewer soldiers and 94 more workers**, with 76 fewer
civilian deaths.

Through 95 the seven seats lost 449 citizens instead of 543.
Of the 94 saved, 65 were on 58811. The median difference was
four fewer per seat. Net military exchange was worse by 900 on
average and 1,185 at the median. Adjusting for the economy still
leaves a mean decline of 745. All fourteen games were still going.
Keep checking whether the replacements are sent out too soon.

The [seat totals](results/classic_pace_copper_guard_combined.csv)
count receipts used after subtracting positive stockpile growth
in each resource up to the amount deposited. The
[windows](results/classic_pace_copper_guard_combined_windows.csv)
include the use of initial stock and start at the last sample
before the decision. In the window tables, 300 labels the last
common sample even if it comes earlier. Check `stop` for its time.
