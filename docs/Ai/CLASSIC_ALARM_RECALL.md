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

## Results on the independent maps

Keep the guard order. Of 24 maps, 23 were usable. The
[coastal search on 60920](CLASSIC_TURN_BUDGET.md#the-long-coast-on-60920)
interrupted one game. Exclude all three games on that map.
The other 69 finished without error or replay drift. There
were **19 wins, 20 losses and seven still open** at minute 300.
On Low starts it was 10–10 with four open. On High starts it
was 9–10 with three open. Splitting the seats by map gave 22
ties and one loss. Thirteen of 46 substitutions changed play
on nine maps.

### What happened at home

The first changed order in every affected game was the
cancellation of a stop on arrival. The 13 original rosters
listed 385 soldiers at departure and the groups reported
360 at home. Track those original rosters from the new
defend order onward, including later assignments. Three
groups were smaller on arrival.

| First ten minutes, 13 pairs | Previous | Stay together |
| --- | ---: | ---: |
| Original soldiers lost | 134 | 132 |
| Damage dealt by them | 60,124 | 84,745 |
| Their replacement cost | 14,410 | 15,320 |
| Cost they destroyed | 11,270 | 16,100 |
| Their exchange | −3,140 | +780 |
| Whole army exchange | −2,800 | −1,185 |
| Land workers lost | 118 | 110 |
| Opposing workers lost | 81 | 96 |
| New land attack groups departing | 13 | 11 |
| Troops departing in those groups | 436 | 342 |

The ten-minute exchange for the whole army rose in nine of
13 seats, by 120 at the median. Deliveries excluding wood
rose in ten, by 136 at the median. At twenty minutes 12 pairs
remained. A total of 682 troops had departed against 670.
Original roster losses fell from 207 to 193 and their exchange
rose from −4,090 to +130. Across all units exchange rose by
6,870 in total and fell by 208 at the median. A departure here
is the first recorded attack for a land army. It may reuse
soldiers from a prior formation.

Within ten minutes there were 16 guard intervals, including
subsequent recalls. The median observed duration was 37 seconds.
One group was destroyed on duty and one interval ran past the
cutoff. In those exact periods, 23 workers died against 19 at
the same times in the control. None was within 12 tiles of an
assigned post in either policy. A post is a destination. Actual
defenders can be away from it.

### Where the late cost appeared

The last matched samples give these changes per map, including
unchanged ones. Exchange uses all charged military deaths. The
short windows above and in the period tables omit deaths with
off-map coordinates. In the first ten minutes the two measures
agree on every change. In the last row for each seat, 300 in
the period table means the earlier end of that pair.

| Measure | Mean | Median | Higher / tied / lower |
| --- | ---: | ---: | ---: |
| Workers | +0.4 | 0 | 5 / 14 / 4 |
| Combat deaths of land workers | −3.0 | 0 | 3 / 14 / 6 |
| Army | −5.0 | 0 | 2 / 15 / 6 |
| Gold and iron | +288 | 0 | 5 / 14 / 4 |
| Production after stores | −788 | 0 | 2 / 14 / 7 |
| Exchange | −1,174 | 0 | 3 / 14 / 6 |
| Exchange adjusted for production after stores | −1,058 | 0 | 4 / 14 / 5 |

Raw exchange gained 1,615 in the first ten minutes and lost
55,635 thereafter across all substitutions. Both seats of 60924
together contributed −48,265 of the overall −54,020. Removing
that map leaves −131 per map. It was also the only map with a
net change of result, a loss and an open game.

On 60924, seat 1 held its first group for 36.9 seconds in
minute 131. Thirty minutes later its cumulative on-map exchange
was still 2,620 better. In the following ten minutes, the
previous player lost 13 military units and the changed player
lost 99. Musketeers killed 63 of the latter. Three groups of
30 departed. Group 85 set out at minute 162 for (25,49) and
returned with three. Group 87 set out for the same place at
minute 167, then group 91 for (35,44) at minute 170.
That interval alone cost 9,370 in relative raw exchange.
Treat repeated assaults after heavy losses as a separate
question. The late divergence cannot identify the original
guard order as the cause.

[All games](results/classic_pace_home_guard_games.csv) ·
[Scores](results/classic_pace_home_guard_result.csv) ·
[Maps](results/classic_pace_home_guard_maps.csv) ·
[Open games](results/classic_pace_home_guard_open.csv) ·
[Effects](results/classic_pace_home_guard_effect.csv) ·
[Seat changes](results/classic_pace_home_guard_seats.csv) ·
[Samples](results/classic_pace_home_guard_samples.csv) ·
[First differences](results/classic_pace_home_guard_change.csv) ·
[Original rosters](results/classic_pace_home_guard_armies.csv) ·
[Order sequence](results/classic_pace_home_guard_orders.csv) ·
[Departures](results/classic_pace_home_guard_march.csv) ·
[Guard intervals](results/classic_pace_home_guard_posts.csv) ·
[Worker deaths](results/classic_pace_home_guard_workers.csv) ·
[Both armies](results/classic_pace_home_guard_periods.csv) ·
[Loss audit](results/classic_pace_home_guard_loss.csv) ·
[Killers and costs](results/classic_pace_home_guard_cost.csv) ·
[Worker jobs](results/classic_pace_home_guard_jobs.csv) ·
[60924 by period](results/classic_pace_home_guard_coast.csv) ·
[60924 decisions](results/classic_pace_home_guard_turns.csv)
