# Keep the recalled army together during a home alarm

When dispatch calls a departing army back to defend the town,
arrival used to cancel every soldier's orders even if the town
was still under attack. The next order could split the army up
immediately. The new rule leaves it on guard until the alarm
clears. It saved soldiers in all ten selected cases at ten
minutes. The later fighting was more mixed.

## Decision

In `844b774adb`, tag a land army when dispatch recalls it for
a home attack with at least 12 units on a town mission. After
the walk home, keep its defend task while the alarm is active,
the group still has troops and the original five-minute
deadline from recall has not passed. Log `dispatch.stand` once.
The existing release and replacement guard apply on
`army.returned`. The ten-minute limit on borrowing from the
reserve starts at that release. It holds a count of troops,
so the individuals can change.

Ordinary retreats, raids, patrols and delayed columns keep their
previous orders. This changes how a formation responds to a
strategic recall. It leaves the reason to recall, the post
and all spending with strategy. [The tests](../../tools/classic_ai/army_recall_tests.lua)
exercise both sides of the size boundary, successive steps,
release on clear and the original deadline.

## Why Red turned back

Use the [three-player map from game eight](CLASSIC_GAME_8.md)
with Classic in all seats. Red completed a [waiting attack](CLASSIC_RESERVE_COLUMNS.md)
and sent 30 troops out at 97:03. The last report at muster
showed four Blue units, the nearest over 43 tiles away, and no
Yellow units. Yellow appeared in the reports eight seconds
later. A hit at 97:20 recalled the attack. The new rule kept
the soldiers together for 83 more seconds. [The extra logging](results/classic_pace_recall_map_sight.csv)
reproduced all 9,492 checks and 25,797 orders and samples of
`marchnow`. The change in `redguard` first affected the game
when the formation reached its post. See the
[replay comparison](results/classic_pace_recall_map_check.csv)
and [orders](results/classic_pace_recall_map_orders.csv).

Two minutes after setting out, two soldiers had died instead
of 11. At five minutes the entire group had fallen against 29
of 30 previously. Ten-minute damage rose from 3,660 to 5,012
and its exchange improved from −1,735 to −1,485. At minute
107 Red had 204 land workers and 37 troops against 184 and 16.
At 112½ the difference had narrowed to 154 and 25 against
155 and 21. At 135 it had 152 and 88 against 98 and two.
The [group](results/classic_pace_recall_map_units.csv) still died.
The [town](results/classic_pace_recall_map_forces.csv) had
more time to respond. Neither outcome predicts a human rematch.

## Ten matched returns

Use all four [eligible games](results/classic_pace_recall_cases.csv)
in the seven reserve pilots (`b3a2d43961` to `051c58c5dd` through
minute 136). Add the earliest six distinct seats that do not
overlap them in the 64 release games (`2b8e411853` to
`9160a9bd91` through minute 131). The opponent stays at
`5303cb261f`. In the latter reference, 33 of 40 recalls in
23 seats reached the post during the alarm. Compare each pilot
from the first stand to the earlier finish.
[The first change](results/classic_pace_recall_checks.csv)
matched the stand in all ten games. Only 59606 finished inside
that common window, with a win 14 minutes and 24 seconds sooner
than in the longer reference run. The reference winner fields
include later results that cannot be compared to short runs.

Track the original 291 marchers, 283 still with their formations
on return. Follow IDs through later orders and upgrades.
Of the [original soldiers](results/classic_pace_recall_groups.csv),
59 died in five minutes against 12 with the new order. At ten
minutes it was 99 against 15. The number who landed a hit
also fell from 151 to 84, and damage fell from 42,698 to 38,871.
The counts in the replay comparison include all departures
through the common end, even before the recall. They rose
from 35 to 39. The [orders](results/classic_pace_recall_commands.csv)
cover the first march through the next twenty minutes. Three seats took over ten minutes longer to
launch their next attack or did not send another before cutoff.

| Ten minutes from arrival | Previous | Stay together | Mean change | Median change |
| --- | ---: | ---: | ---: | ---: |
| Troops alive | 642 | 860 | +21.8 | +22.5 |
| Workers alive | 1,726 | 1,724 | −0.2 | 0 |
| Own worker deaths | 38 | 49 | +1.1 | 0 |
| Enemy worker deaths | 70 | 81 | +1.1 | 0 |
| Military replacement cost | 31,345 | 21,575 | −977 | −997.5 |
| Military exchange | +11,100 | +12,785 | +168.5 | +70 |
| Production-adjusted exchange | +14,540 | +15,393 | +85 | −172 |

These [outcomes](results/classic_pace_recall_outcomes.csv)
include all units on both sides. Military losses fell in eight
seats and rose in one. The enemy lost less too. The median
adjusted exchange was worse despite the larger army in every
game. In the nine full twenty-minute pairs, raw exchange
fell by 8,745 total and 395 at the median. Enemy worker
losses rose by 94. At the last common observations across
all ten games, 135 extra troops remained, raw exchange fell
by 1,945 and adjusted exchange rose by 6,941. Enemy worker
deaths rose by 197 with 126 on a single map. The median
increase was two. [The distributions](results/classic_pace_recall_stats.csv)
use 300 for each game's common end. These selected cases
support keeping a formation together and leave the longer
term effect on wins open.

## Did workers die waiting for help?

Compare the [13 periods on guard](results/classic_pace_recall_windows.csv)
in the first ten minutes against the same clock times in the
reference. The median duration was 36 seconds. Ten workers
died in those periods in each version. The closest death in
the changed games was 19.8 tiles from the post. Actual defender positions
can differ from the assigned post.
On 59631 the town lost 26 workers instead of seven. Sixteen
were cutters. Their [deaths](results/classic_pace_recall_workers.csv)
fell outside the hold periods. A change in later movements
could still have exposed them.

## Independent comparison

Before playing the first map, freeze `844b774adb` against
`d2f12196ca` on 60901–60924 with the paid PGO engine and
ordinary Classic permissions. Both have the siege purchase
and age queue changes. Start in Prehistoric with random
civilizations on 12 Low and 12 High maps. Retain the mirror
and both substitutions to minute 300. Count both seats by
map including unchanged games, keep unfinished outcomes
visible and separate invalid maps. Check actual arrivals,
losses, departures, defense and exchange alongside wins.

## Should a recalled army count as a relief patrol?

Keep this experiment off. On the three maps with a worker death
during the extra guard period, repeat the stand policy with
`80bf42a1e4` for the first set and `4c436bb5b8` for the second.
Allow the group to take a relief order after it reaches its post
using the existing requirements for an idle reserve. Compare the
first difference in actual commands. An order that disappears
is as important as a new order.

* 59632 reproduced every command and check.
* 59631 skipped an assignment of 17 troops to (69, 64).
  The extra eligible formation already had the attacker within
  its assigned defense radius. In the control the 17 received a
  new rally order six seconds later. After ten minutes both
  versions had lost 25 workers. By minute 136 it was 26 in
  the control and 50 with the experiment.
* 59615 sent the recalled 30 instead of a patrol of 11, about a
  second earlier. The alarm ended five seconds after dispatch.
  Neither side of this comparison lost workers within ten
  minutes. By minute 131, deaths were down from 32 to zero but
  the army was smaller by 46 and exchange was worse by 6,400.

The opposite late results have little support in the immediate
worker outcomes. Keep the response separate. See the
[checks](results/classic_pace_recall_redirect_checks.csv),
[orders](results/classic_pace_recall_redirect_decisions.csv) and
[comparisons](results/classic_pace_recall_redirect_outcomes.csv).
