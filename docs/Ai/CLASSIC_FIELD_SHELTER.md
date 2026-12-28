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

## First comparison results

**Do not ship the single-worker rule.** [All 48 seat comparisons](results/classic_shelter_games.csv)
include 24 with a move on 21 maps. Three maps had no moves.
Every first move matched the accepted workers and destination,
with identical orders and simulation checks before it. All
provided at least ten minutes of follow-up. The other 24 seats
kept exactly the same commands and checks. The 72 games and
their 72 profiling repeats had the same settings, civilizations,
outcomes, orders and checks within each repeat pair. There were
no callback failures. The largest profiled step used 1,532,256
instructions.

**Five-minute deaths among the first crews fell from 23 to 6
out of 54 workers.** Average the active seats on each map first.
The mean difference was −0.76, median zero. Seven maps improved,
one worsened and 13 tied. The two-sided sign test gave 0.070.
Leaving out one map gave means from −0.85 to −0.55. On 49511
alone all five would have died and all five survived. With
both seats on all 24 maps, assigning zero to quiet seats, the
mean was −0.35 and median zero. On 49503 one additional citizen
entered a building before the game logged a removal off the map.
Counting even that removal as a loss gives 23 versus seven.

Totals below count a seat once at the first move. The mean and
median use the 21 active maps, with move minus prior. Exchange
is enemy losses less own losses. Higher is better.

| In the first minutes after the move | Prior | Move | Mean | Median |
| --- | ---: | ---: | ---: | ---: |
| Crew deaths at one minute | 15 | 3 | −0.52 | 0 |
| Crew deliveries at five | 1,380 | 734 | −23 | −15 |
| All citizen combat deaths at five | 150 | 139 | −0.43 | 0 |
| Other citizen combat deaths at five | 127 | 133 | +0.33 | +0.5 |
| Deposits excluding wood at five | 87,944 | 87,364 | −22 | −30 |
| All deposits at five | 125,972 | 126,639 | +34 | −15 |
| Army at five | 716 | 747 | +1.29 | +1 |
| Military exchange at five | −3,000 | 3,090 | +274 | +175 |
| Income-adjusted exchange at five | −12,002 | −4,901 | +293 | +292 |
| All citizen combat deaths at ten | 258 | 247 | −0.38 | 0 |
| Other citizen combat deaths at ten | 231 | 241 | +0.55 | 0 |
| Deposits excluding wood at ten | 181,668 | 179,413 | −90 | −81 |
| All deposits at ten | 257,991 | 258,224 | +6 | −30 |
| Army at ten | 826 | 809 | −0.43 | 0 |
| Military exchange at ten | −12,785 | 15 | +557 | +105 |
| Income-adjusted exchange at ten | −26,736 | −13,446 | +537 | +85 |

Food delivered by those workers in five minutes fell from 1,290
to 135, while wood rose from 90 to 531. Of 54 workers, 50 next
received a gather order on a map resource, one a repair order
and three no new work order in five minutes. The median wait
for a new job among the 51 was 15 seconds. A quick return to
work can still leave the farms short. At five minutes total
food deliveries were down 1,028. Accepted build orders went
from 75 to 72 at five and 151 to 145 at ten. In the five
minutes before and after the move there were 11 versus 12
other withdrawal notes, two versus one naming a member of
the first crew. On 49519 the order saved two farmers but eight
more other citizens died in five minutes. Keep checking for
displaced losses.

Through the shorter common game clock, including quiet seats,
total combat deaths of citizens went from 4,219 to 4,174 and
nonwood deposits from 4,166,497 to 4,198,705. Wins, losses and
unresolved games went from 5/5/38 to 5/3/40. Both changes were
losses still open at the time limit. This gives little evidence
about eventual wins.

In the tables, `prior` means the same seat in the original
mirror and `move` means the candidate. Suffixes give minutes
after the first accepted move, or `game` for the common clock.
Empty windows are unobserved. `first` is in milliseconds,
`left` in seconds. The [release scorer](../../tools/classic_ai/release_panel.py)
independently recovered all 24 crews, combat losses at one,
five and ten minutes, off-map removals and deposits at five.
The scorer keeps each complete window even when a longer
observation would be cut short.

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

### Replay of the twelve development attacks

The group rule moved 22 farmers in eight attacks. One-minute
crew deaths fell from 17 to six, five-minute deaths from 20
to six and deliveries rose from 30 to 225. Citizen combat deaths
in the same five minutes rose from 122 to 133. Measured from the
original alarm on all twelve maps, deaths rose from 213 to 239
at five minutes and fell from 341 to 323 at ten. Ten-minute
nonwood deposits changed from 62,886 to 62,835. These attacks
were chosen for especially bad losses without intervention.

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

### Group results

**Keep the two-to-six-worker move.** The
[64-map comparison](results/classic_shelter_groups.csv) found a
local rescue and a cost in lost work. The advantage was still
visible across town ten minutes later. It disappeared by the end
of the comparison. Check the army and the return to work again
on the next release.

Of 128 tested seats, 70 on 56 maps moved a crew. The first changed
order was the recorded move for those exact workers. All 70 had
ten minutes of follow-up. The other 58 had the same orders and
checks throughout. In the five minutes after the first move, 39
of those 227 workers died without it and 17 with it. All 56
deaths named the enemy. One off-map removal on each side was
excluded. The active-map mean was −0.31 deaths, median zero.
Fifteen maps improved, 36 tied and five worsened. The two-sided
sign probability was 0.041. Dropping any one map gave −0.35 to
−0.26. Including inactive seats with zero change gave a mean of
−0.17 and median zero on all 64 maps, with 44 ties. The sign
test is descriptive given the earlier work on this rule.

| Measure in 70 first encounters | One minute | Five minutes | Ten minutes |
| --- | ---: | ---: | ---: |
| Crew deaths | 35 → 10 | 39 → 17 | 56 → 32 |
| Other civilian combat deaths | 166 → 153 | 341 → 313 | 672 → 600 |
| All civilian combat deaths | 201 → 163 | 380 → 330 | 728 → 632 |
| Crew deliveries | 1,491 → 0 | 7,202 → 3,833 | 14,414 → 11,303 |
| Town food | 26,174 → 24,731 | 133,918 → 130,085 | 276,857 → 271,517 |
| All town deliveries | 63,900 → 62,656 | 322,747 → 321,122 | 661,809 → 661,867 |
| Raw military exchange | +18,205 → +18,725 | +15,840 → +4,265 | +6,250 → +1,465 |

Within five tiles of the hit, crew deaths fell from 34 to six.
Six more died elsewhere, including three more at the tower.
On 50163 seat one, six more **other** civilians died in five
minutes. In the same window the military loss bill rose from
94,410 to 99,315. Enemy losses fell from 110,250 to 103,580.
Of the 11,575 drop in exchange, 6,590 came outside twelve
tiles of both the hit and the tower. These fights can change
after the first differing order.

#### Where the crew went

Within five minutes 217 of the 227 received a new work order,
median 18 seconds after the move. Of those, 209 targeted a
map resource, six a repair and two a gatherable unit. The loss
of production lasted longer. After five minutes 179 had made
a delivery against 186 in the original. By ten minutes it was
206 versus 195.

At five minutes, 53 moved workers had delivered wood with at
least 1,250 in stock at the last sample, up from 17. Of those
53, 49 came from towns that already held over 750 food and
over 1,250 wood before the alarm. Their deliveries need not
have been useful. Across all first moves, food receipts from
those 227 workers fell from 6,696 to 1,995. Their receipts of
gold and iron rose from 79 to 376. Six towns on either side
held under 100 food at five minutes, four at ten. In the seven
encounters starting with at most 750 food, crew deaths changed
from zero to one and overall civilian deaths from 13 to 20.
This small subgroup deserves a separate test.

Across the full games the rule made 233 moves involving 711
worker assignments, 35 repeats. Median distance from hit to tower
was 6.7 tiles. No two orders for a town were within five minutes.
The later moves do not have a matched starting position.

#### What the rescue did not resolve

Through the earlier finish or minute 150 for all 128 seats,
civilian combat deaths went from 10,754 to 10,789. Deposits
excluding wood fell from 10,525,679 to 10,455,061. Army at the
last common census fell from 9,798 to 9,312. The median change
per map was zero and the mean −3.8 units per seat. It was still
−2.6 without the worst map, 50146.

Raw exchange fell from −3,765 to −49,645. The loss persists
when adjusting for production. At the last common **sample**,
discounting positive stock growth up to each resource's deliveries
on both sides, adjusted exchange changed from +3,105 to −51,213.
Thirty maps improved, eight tied and 26 worsened. The mean
fell by 424 per seat and the median stayed at zero. The seat
results changed from 16 wins, 16 losses and 96 unresolved to
17, 16 and 95. Five outcomes changed, all to or from unresolved.
There is no evidence here of an improvement in eventual wins.

The four separate settings had three changed seats. Five-minute
crew deaths changed from four to zero and deliveries from 169 to
199. All eight seats remained open. Across all settings the 204
games matched the 204 metered repeats on 2,051,356 simulation
checks and 3,213,570 commands. There were no failed callbacks.
The maximum step used 1,513,286 instructions and the maximum
micro callback 181,035. The release scorer independently
recovered all 73 first crews and their observed outcomes. In the
CSV, `sample` ends at the last shared census and `game` includes
subsequent events to the earlier end. Stock thresholds use the
preceding sample. A blank window means there was no observation.
