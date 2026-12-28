# One exposed farm crew

An alarm stopped new raids without moving the farmers in danger.
On 49024 player one had six raiders, one soldier and ten citizens
near a hit. Four workers on the farms died in a minute. Moving a
small crew to an existing tower might save some of them. It can
also lead cavalry or archers into the rest of town, take workers
off food and pull soldiers into a worse fight.

## Candidate

Test `a182abe5e2` against `9a8e5216ea`. The only policy change is
in [militia.lua](../../data/ai/classic_lua/militia.lua). In a
standard game from Copper onward, an outnumbered home alarm can
offer one crew a move during the next player step. An active town
alert is required. Keep the existing military response and
production decisions.

* Consider hits more than six tiles from the capital and less than
  one militia interval old (four seconds). Look for the nearest
  completed, armed guard tower four to 16 tiles from the hit. Ignore anti-air towers.
* Move up to six citizens within four tiles of the hit who are
  actually gathering on regular farms, outside buildings, under
  our control and more than two tiles from the tower. Require
  reachability and the usual dispatch and enemy tower checks on
  each route. Leave other jobs and the rest of town alone.
* Use one forced move, then ordinary job assignment. After a
  complete receipt, wait five minutes before another farm pull.
  The separate cutter alarm keeps its own timer. In the game log,
  `fields.pull` gives the hit, tower and exact worker IDs.
  [Worker histories](../../tools/classic_ai/worker_orders.py)
  require the matching accepted move and destination. See the
  [fixture](../../tools/classic_ai/farm_shelter_tests.lua).

## Development evidence

At 3,838,240 ms on 49024 the same four workers moved after
1,055 identical commands. One died in a minute and two within
five minutes. In the next ten minutes town combat deaths fell
from 55 to 14 and nonwood deposits rose from 3,090 to 4,105.
Raw military exchange worsened by 1,150. Replaying this incident
with zero through ten extra draws immediately after the choice
gave median changes of two fewer crew losses, 39 fewer town
losses, 1,059 more nonwood deposits and 980 better raw exchange.
Going to the capital instead gave two fewer crew losses, 20
fewer town losses, 34 fewer nonwood and 170 better raw exchange.
These draws describe **one incident**.

For a harder test, use the [second release comparison](CLASSIC_RELEASE_COVERAGE.md).
Select the first home alarm on each map followed by at least four
farm deaths within 12 tiles and two minutes in the tested seat.
Require 12 minutes of follow-up, omit 49024 and take the earliest
12 maps by alarm time. In order they were 49012, 49006, 49007,
49003, 49019, 49001, 49017, 49016, 49027, 49025, 49030 and 49018.
Reproduce the original game and resume from two minutes before
the alarm minute. These are handpicked losses.

The initial tower move applied to food gatherers. In ten active
cases five-minute crew deaths fell from 13 to six but town deaths
rose from 137 to 161. On 49017 the first pull took worker 33555719
off a forage bush. The archers reached a wood crew and that one
map contributed 23 of the 24 excess deaths. Restricting the order
to farmers left all 983 checks and 4,361 commands on that map
unchanged.

The restricted version moved 17 workers across nine active
cases. At one minute ten deaths became five. At five minutes 13
became six and the same workers delivered 173 resources against
105. The 12 workers alive after one minute got another gather
order in 11 to 35 seconds. Only eight cases had ten full minutes
from the move. All 12 had ten minutes from the original alarm.

| Ten minutes from alarm, 12 cases | Original | Farm move |
| --- | ---: | ---: |
| Combat deaths of citizens | 341 | 313 |
| Deposits excluding wood | 62,886 | 64,130 |
| All deposits | 88,322 | 89,465 |
| Military exchange at list prices | −1,445 | −4,960 |
| Income-adjusted military exchange | −13,650 | −17,387 |

On the nine active maps, pair zero to four extra draws after
the first move with the same draws at the same time on the
control. Averaging within maps first gave 13.4 versus 6.2 crew
deaths in five minutes across the nine. At ten minutes from the
alarm, town deaths improved on seven maps and raw military
exchange worsened on six. On 49016 the move saved four of five
farmers but town deaths rose by 13 in the ordinary replay. At
two minutes total citizen deaths were still lower by one. The
heavy losses elsewhere started after a further military defeat.

## Fresh comparison registered before play

Use the 24 `SHELTERS` starts 49501–49524 in
[coverage_check.py](../../tools/classic_ai/coverage_check.py).
The first 20 start in Prehistoric on Small Continental with
balanced Low and High starts for 150 minutes. The last four
vary size, difficulty, epoch or terrain. Play the previous mirror
once on each map, then change one seat at a time against the same
opponent. Use the patrol comparison's PGO runtime and normal
draws. Repeat each game with callback profiling and compare
commands and ticks. Check the scripts and opening of each game.

**Primary effect.** For the first accepted farm move on each
side, require identical checks and orders up to the decision.
Check the worker IDs against the command receipt. Count deaths
of those same workers within five minutes in both games. Include
the workers who survived without help. Show quiet maps, missing
follow-up and any earlier differences separately. Report map
means across seats, counts of better, worse and tied maps,
median and totals. Show how much the largest rescue mattered.

Check one-minute survival, five-minute deliveries by the crew,
town combat losses, nonwood and total deposits, army size, raw
and income-adjusted exchange at five and ten minutes from the
move. Count any other nearby withdrawals. Compare the result
and losses through the common game clock, including quiet games.
Report callback failures and any new pressure on construction or
defense. A lasting shift of danger to other civilians would defeat
the purpose. Keep tactical survival distinct from strategic
strength, especially if few fresh games exercise the rule.

## A group at the plots

### Why require at least two workers?

This distinction came from looking at the first 20 fresh maps
above. Treat it as exploratory. Among the 22 first moves with
five minutes of follow-up, ten moved one farmer and 12 moved a
group. Moving a lone farmer cost time without a single observed
rescue. It also used the five-minute interval that could otherwise
cover a group.

| First move | Workers | Deaths without move | With move | Deliveries without move | With move |
| --- | ---: | ---: | ---: | ---: | ---: |
| One | 10 | 0 | 1 | 435 | 135 |
| Two to six | 39 | 20 | 4 | 855 | 539 |

Do not infer the effect of requiring a group just by deleting
the single-worker rows. The next alarm may cause a different
move. On the saved 49007 attack, for example, the first move now
covers two farmers. The [test](../../tools/classic_ai/farm_shelter_tests.lua)
checks that a lone worker stays at work, the military alarm still
fires and the second worker can qualify on a later alarm.

### Group confirmation plan

Freeze `c9dcedeb2b` against `3e586b94b2`. Keep the same
simulator, starting settings, controls and terminal checks as in
the earlier comparison. The only change in the staged policies
is `militia.lua` on the seat being tested. This candidate moves
two to six eligible farmers or leaves them alone. All predictors
and the cooldown are otherwise unchanged. Keep the previous
comparison as development data for this new rule.

Use the 64 fresh Prehistoric starts 50101–50164 in `FARM_GROUPS`
from [coverage_check.py](../../tools/classic_ai/coverage_check.py).
Run 150 minutes on Small Continental at Medium, with Standard
Low for remainders one and two modulo four and Standard High
otherwise. Leave the four different starts 50165–50168 as
separate checks. Play the original mirror and change each seat
in turn with `--match-opponent-civ`. Repeat each game with
callback profiling and compare settings, script hashes, checks,
orders and outcomes.

**Primary measure.** For each seat's first accepted move, verify
the exact worker list and command and the unchanged prefix.
Compare deaths on the map among those workers in the following
five minutes. Average the paired changes within each active map
before combining maps. Report the mean, median, counts by sign,
two-sided sign test and range when omitting one map. Report the
full panel with quiet seats assigned zero effect separately.
Do not silently count a missing observation as survival. Show
short follow-up, unexplained changes, callbacks that exceed the
budget and off-map removals.

A useful rescue should improve survival on more maps than it
harms and survive dropping the best map. Check the workers'
deliveries, where they go next, the other citizens' casualties
and total military losses before attributing value to a move.
Report the same one-, five- and ten-minute checks and common
game windows as above. In particular check for a shift of danger
to undefended farmers, a food collapse or repeated assignment
to surplus wood. These tests can justify movement of one crew.
A change in the broader win rate needs a separate test.
