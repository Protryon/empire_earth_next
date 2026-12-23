# The miner sent to cut wood under fire

On 518, worker 16777349 was mining at (34,65). At
124:55.388 the town had 9,577 wood. The economy stopped
him and sent him to tree 325 at (43,79). An enemy weapon
already reached that tree. The wood list had gone from
ten workers at the time of release to the target of 15
by the time of the order. The iron target was zero. A
Cataphract killed the worker at (42,77) at 126:03.218.

The [mine report](../../data/ai/classic_lua/resource.lua)
marked iron 246 at (33,65) as under enemy influence. The
number assigned fell from six at 123:30 to three at
124:30 to one at 125:00. The [demand calculation](../../data/ai/classic_lua/econ.lua)
excludes sites with nearby enemy influence from capacity.
That restriction keeps new arrivals from some dangerous
sites. It can also cause the planner to pull someone off
an active mine to fill a less valuable job elsewhere.

## Can a spare wood order wait?

Starting from the verified minute 110 saves, [observe](../../tools/classic_ai/pilots/recovery/firewatch.patch)
the idle assignment after the ordinary demand pass. In
the job-based economy from Copper on, with at least 1,000
wood and the wood target met, look for a tree in the
nominal range of a visible armed enemy. Query at most
16 within 16 tiles. Require an idle worker with no local
warning and no visible enemy in range plus two tiles.
This approximates exposure at the destination. It cannot
tell which path the citizen will take.

The [change](../../tools/classic_ai/pilots/recovery/crossfire.patch)
lets that worker try any later mine in the same pass.
Otherwise leave them idle for another decision. The
observer matched all control ticks. On 506, 511 and 517
the rule never fired. On 518 it fired once. At 125:05.648,
10.260 seconds later, the same miner got the same tree.
He died at 126:20.546. In the [remaining game](results/classic_workforce_crossfire.csv)
land losses went from 281 to 311, losses before delivery
from 94 to 142 and total deliveries from 23,057 to 20,241.
See [earlier loads](results/classic_workforce_crossfire_deaths.csv),
[workforce](results/classic_workforce_crossfire_labor.csv) and
[defense](results/classic_workforce_crossfire_defense.csv).
All comparisons in this report use Classic in both seats.

## Keeping a working crew at the mine

Three starts with a history of transfers from a zero-target
metal to wood under high wood stocks tested two conditions.
Use the job-based Classic seat against the earlier Classic
opponent from Prehistoric. From Copper on, when the target
for gold or iron becomes zero, leave a miner actively
gathering at that resource if the mine has at most the
ordinary crew limit, the worker has no local danger warning
and wood is at least 1,000. Waiting workers remain
eligible to move. An existing crew can keep working under
enemy influence. The militia can still order a withdrawal.
Neither rule sends any new workers there.

* [Keep the crew](../../tools/classic_ai/pilots/recovery/staymetal.patch)
  (`staymetal`) stops taking workers from the metal list
  when the worker at the end meets these conditions.
* [Wood shortage only](../../tools/classic_ai/pilots/recovery/stayonly.patch)
  (`stayonly`) also requires every nonwood target to be met.

The table gives changes over the full shared clock.
The [broad rule](results/classic_workforce_staymetal.csv) and
[narrow rule](results/classic_workforce_stayonly.csv) matched every
control tick on 511. Compare their respective hiring
reports for [all shortages](results/classic_workforce_staymetal_labor.csv)
and [wood alone](results/classic_workforce_stayonly_labor.csv).
On 514 the last common sample was at 132:30.
On 518 all three games reached 150 minutes.

| Seed and limit | Land losses | Boats lost | Soldiers lost | Buildings lost | Food with fish | Deliveries excluding wood | Military exchange | Net advantage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 514 all | −90 | 0 | +69 | −40 | +6,787 | +15,465 | −11,765 | +38,202 |
| 514 wood only | −58 | +13 | +34 | −18 | +388 | +1,080 | −5,970 | +4,570 |
| 518 all | +13 | 0 | +15 | −7 | −1,185 | −1,646 | −1,050 | −8,013 |
| 518 wood only | +13 | 0 | +4 | −3 | −735 | −1,148 | −800 | −6,292 |

On 514 the broad change first kept miners at work at
71:44.528. The town survived the full game and reached
Dark. It reached Bronze about 14 minutes later than the
control. The narrow change delayed defeat from 132:54
to 144:28. Both policies cost more military resources on
both affected maps. One rescue gives little evidence for
the same change on other maps.

## Following the original workers

For each policy take its first decision to keep one or more
metal crews. Find the citizens in the control who received
a wood job from those mines within the next minute. Require
an accepted order to the original mine in both histories
before that decision. The [individual results](results/classic_workforce_mine_transfers.csv)
follow the same IDs for five minutes from that decision.
The sample includes only transfers in the control, so it
answers a narrower question than the full-game comparison.

| Seed and rule | Miners | Deaths, control / change | Deliveries, control / change |
| --- | ---: | --- | --- |
| 514 all | 5 | 1 / 1 | 15 food / 30 gold |
| 514 wood only | 2 | 0 / 0 | 0 / 45 iron |
| 518 all | 5 | 5 / 4 | 0 / 76 iron |
| 518 wood only | 1 | 1 / 1 | 0 / 0 |

On 518 the broader rule kept six assigned to the mine
at 124:24.608. Worker 16777349 delivered 19 iron at
126:10.400, seven seconds after his original death.
At 128:02.918 he was one of ten citizens ordered to
(58,93). At 128:17.396 the order switched to (38,64).
At 128:22.868 it switched back to (58,93). He appeared
in 23 group move rosters between the first of those orders
and his death at 130:48.674. All five eventually died.

The [reproduction steps](CLASSIC_RESERVE_TESTS.md#active-miners-and-unsafe-wood-orders)
include the control checks and the capture just before
these moves. The brief increase in iron was real. The
later losses need a separate check on the withdrawal
orders.

## Was the retreat direction part of the problem?

By default Classic checks direct weapon exposure before
moving a group of at least 20 workers. If 20 or more
still have to leave, the [second check](CLASSIC_RETREAT_DESTINATIONS.md#how-the-destination-failed)
can redirect a fallback that sends workers into the raid
or across water. The original fallback in town is the
farthest completed drop site.

The miner's first three retreats after keeping his job
involved groups of ten, eleven and nineteen. Each time
at most one soldier was available, and the visible
attackers outnumbered the workers. Previous tests of
[smaller withdrawals](CLASSIC_SUPPLY.md#do-smaller-groups-need-partial-retreats)
included different fights. For these two tests require
that specific imbalance, a fallback at home, 5–19 workers,
the existing pairwise work limit, and the same Copper or
later economy outside Deathmatch.

* [Exposure check](../../tools/classic_ai/pilots/recovery/innerpull.patch)
  (`innerpull`) selects only workers in estimated reach
  and the victim. Use the shorter local recall radius
  around the danger marker. Keep the old destination.
* [Destination check](../../tools/classic_ai/pilots/recovery/inneraway.patch)
  (`inneraway`) leaves the group and radius alone. If the
  fallback points into the attackers or is unreachable,
  look for the nearest suitable built drop on the workers'
  side of the fight. Keep the old fallback if none qualifies.

[From minute 110](results/classic_workforce_breach.csv), each row
is the change from the same save at the earlier cutoff.
Compare [losses before delivery](results/classic_workforce_breach_deaths.csv),
[training](results/classic_workforce_breach_labor.csv) and
[withdrawals](results/classic_workforce_breach_defense.csv).
The two controls on 514 end at different samples because
the original game fell between the two trial defeats.

| Seed and rule | Land losses | Before delivery | Buildings lost | Soldiers lost | Nonwood deliveries | Army left, change |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 506 exposure | −1 | 0 | 0 | 0 | 0 | 0 |
| 506 destination | 0 | 0 | 0 | 0 | 0 | 0 |
| 511 exposure | +15 | 0 | −40 | 0 | +785 | +3 |
| 511 destination | 0 | 0 | 0 | 0 | 0 | 0 |
| 514 exposure | −18 | −8 | +6 | −4 | −1,148 | 0 |
| 514 destination | −5 | −7 | +2 | −2 | −214 | 0 |
| 518 exposure | +35 | +29 | −4 | −6 | −1,466 | −2 |
| 518 destination | −56 | −44 | −19 | +2 | +226 | −3 |

On 514 exposure delayed defeat by 52 seconds and the
destination check brought it forward by 37 seconds.
On 518 the latter first redirected 19 workers at
125:54.668, to (33,63) in place of (58,93). Worker
16777349 died about 67 seconds later than in the control.
The other two destination tests matched all control ticks.

### Loading the position with the mine crew still working

Start at minute 126 on 518 after `staymetal` has taken
effect. Keep that change in all three seats being compared.
The first new decisions occur at 126:01.907. Of eleven
workers, exposure selected ten. The destination rule sent
all eleven to (31,68) in place of (58,93).

| Through minute 150 | Same mine policy | Exposure | Destination |
| --- | ---: | ---: | ---: |
| Land deaths | 185 | 132 | 54 |
| Deaths within 12 tiles | 153 | 112 | 31 |
| Died before delivering | 138 | 56 | 25 |
| Worker selections across withdrawals | 1,620 | 1,605 | 685 |
| Reversals before contact among those lost at home, distinct workers | 29 | 40 | 2 |
| Workers left | 37 | 42 | 99 |
| Food delivered | 2,835 | 3,746 | 3,967 |
| Iron delivered | 285 | 481 | 1,522 |
| Total delivered | 5,285 | 6,599 | 10,309 |
| Buildings lost | 29 | 32 | 26 |
| Soldiers lost | 47 | 48 | 35 |
| Army left against enemy | 6 / 100 | 13 / 129 | 14 / 112 |
| Military exchange | +1,825 | +1,375 | +3,265 |

The [paired scores](results/classic_workforce_pit.csv) cover the
24 minutes after the save. The [history](results/classic_workforce_pit_deaths.csv)
keeps credit for workers who had already delivered.
The [orders](results/classic_workforce_pit_defense.csv) are worth
checking alongside [recruitment](results/classic_workforce_pit_labor.csv).
Worker 16777349 appeared in six group moves with the
destination rule. He survived to the cutoff, delivering
132 stone and 38 iron after the save. Exposure alone
selected him in 16 group moves. He died at 141:06.668.

The [commands](CLASSIC_RESERVE_TESTS.md#smaller-withdrawals-inside-town)
keep both changes separate. The difference between these
three replays on the same map is large. The original town
was still badly outnumbered in every replay. The next
test starts earlier so an order in the first fight can
change later conditions.

## From the opening to the first changed order

The [full-run checks](CLASSIC_RESERVE_TESTS.md#following-the-first-redirected-crew)
compare the original command and the replacement with
exactly the same list of workers. Follow their IDs for
five minutes. The rest of the town can change as soon as
the order takes effect.

The first three games use job-based Classic in both
seats. The next three use the earlier opponent, including
one run on 518 with both versions keeping miners at work.
Finally, we took three seats on new maps that issued at
least 50 evacuation reports of the selected size and
imbalance. See [the first six pairs](results/classic_workforce_redirects.csv)
and [three further tests under pressure](results/classic_workforce_pressure_crews.csv).
An evacuation report on its own is insufficient to infer
the use of a fallback or the availability of a second site.
Nothing changed on 527.

| Seed | Time of first change | Group | Lost in a minute | Lost in five minutes | Returned a load | Delivered |
| --- | --- | ---: | --- | --- | --- | --- |
| 534 | 74:59 | 17 | 6 → 4 | 11 → 8 | 4 → 3 | 60 → 45 |
| 535 | 128:17 | 5 | 1 → 3 | 4 → 5 | 2 → 2 | 30 → 9 |
| 514 | 118:10 | 17 | 9 → 8 | 10 → 9 | 1 → 3 | 15 → 45 |
| 518 | 125:54 | 19 | 17 → 6 | 19 → 19 | 0 → 0 | 0 → 0 |
| 518 with miners | 124:49 | 18 | 16 → 13 | 18 → 16 | 0 → 2 | 0 → 60 |
| 545 | 138:49 | 18 | 0 → 0 | 0 → 2 | 17 → 14 | 255 → 237 |
| 546 | 72:36 | 5 | 2 → 1 | 3 → 3 | 3 → 2 | 45 → 30 |
| 549 | 108:40 | 18 | 8 → 11 | 11 → 13 | 2 → 0 | 21 → 0 |

The run with miners made its first change 70 seconds
before minute 126. The new choice saved two of those 18
workers through the five-minute check. In the unmodified
economy the new destination delayed deaths in the first
minute. All 19 died within five minutes. Any longer-term
benefit on that map extends beyond the first group.

### Whole towns

The following changes are through the last common sample.
Land losses include off-map removals. The second column of
losses only counts on-map deaths before a first positive
deposit. Deliveries exclude wood.

| Seed | Land losses | Before delivery | Army losses | Buildings lost | Deliveries | Military exchange | Net advantage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 534 | +101 | +20 | −8 | +9 | −6,968 | +2,870 | −23,321 |
| 535 | 0 | +2 | 0 | +11 | −60 | +1,350 | +649 |
| 514 | −5 | −7 | −2 | +2 | −214 | −1,090 | +1,013 |
| 518 | −56 | −44 | +2 | −19 | +226 | +1,200 | +3,424 |
| 518 with miners | −18 | −53 | +6 | −16 | +1,526 | +3,130 | +5,655 |
| 545 | −5 | 0 | −1 | −3 | +166 | −1,415 | −1,020 |
| 546 | +43 | +76 | +26 | +11 | −4,042 | −1,575 | −3,886 |
| 549 | −32 | −48 | +34 | +9 | +3,057 | −720 | +6,311 |

On [534](results/classic_workforce_inneraway.csv) the first group
lost fewer workers. The full town ended in Bronze instead
of Middle. On [514 and 518](results/classic_workforce_innerlive.csv)
the results repeated the earlier saved trials. The
[mine crew variation](results/classic_workforce_innerkeep.csv)
saved 18 workers over the full game, down from 131 when
introduced at minute 126. Compare the respective orders
[against current Classic](results/classic_workforce_inneraway_labor.csv),
[against the earlier version](results/classic_workforce_innerlive_labor.csv)
and [with the mine change](results/classic_workforce_innerkeep_labor.csv).

On [545 and 546](results/classic_workforce_reverseaway.csv) the
second town lost at 120:14 in Copper. Its control reached
Bronze at 90:48 and lasted to the limit. On [549](results/classic_workforce_lateaway.csv)
the first group lost more workers and the whole town lost
fewer. Classic ended with two land workers and no
military units, down from 34 and 14. See the
[hiring on 545 and 546](results/classic_workforce_reverseaway_labor.csv)
and [on 549](results/classic_workforce_lateaway_labor.csv). Keep
the current destination rule. The average direction of a
small group does not establish that the escape is safe
for individual workers.
