# When should Classic save for the next age?

## What was on a clock

[Opening the mines](CLASSIC_OPENING_MINES.md) replaced the schedule
up to the Bronze order for the Prehistoric land economy. From Bronze
on, an advance still depended on a personality timer. Meeting the
standing army ratio could move the deadline forward to five game
minutes after arrival. A rival ahead could override the wait.

Use the 48 changed seats from the [training comparison](CLASSIC_TRAINING_FORECAST.md)
to separate the decision to save from the time to pay. Keep one row
for every age entered from Bronze. An order is the first
`classic_lua epoch.advance` for the next age. Payment is the accepted
research command for that age. Completion comes from `epoch to`.
Leave unobserved events blank. At each pre-order `next.view`, check
the outstanding prerequisites and compare each stock against its
share of the price. Use the actual epoch spending record. For an
unpaid order use the requested amounts, then the unique price observed
elsewhere for that age under the same rules if available. Confirm the
request matches the price wherever both exist.

The [order and payment history](results/classic_pace_readiness_wait.csv)
has 235 ages entered, with 193 observed payments, 31 prices from
pending requests and nine prices inferred from other games. Two
entries into Space have no later age. Times in the table below are
game minutes. The two medians use all observed intervals in each
column. The logs sample the town every thirty game seconds.

| Age entered | Towns | Next orders | Paid | Median to order | Median from order to payment |
| --- | ---: | ---: | ---: | ---: | ---: |
| Bronze | 44 | 43 | 35 | 9.23 | 11.23 |
| Dark | 35 | 35 | 33 | 5.02 | 12.64 |
| Middle | 33 | 31 | 27 | 5.19 | 11.65 |
| Renaissance | 26 | 26 | 25 | 5.61 | 12.62 |
| Imperial | 25 | 24 | 21 | 9.85 | 12.35 |
| Industrial | 20 | 18 | 14 | 5.03 | 14.90 |

Across those six ages no pre-order sample had both the prerequisites
and the money. In Bronze, 31 of 44 towns had the prerequisites for
at least one sample before ordering. Median time to cover the
slowest resource at the last reported income was 855 seconds at the
Dark order. A rule requiring the whole price to be within a few
minutes of income would rarely start saving. The decision under test
is when a town can afford to divert income from training.

### Development rule

At `ccbabacd46`, test the [purchasing decision](../../data/ai/classic_lua/purchasing.lua)
from a Prehistoric start on land. Keep the opening rules for Stone,
Copper and Bronze. From Bronze, start preparing the next advance when
any of these conditions holds.

* An enemy is ahead, or every resource is already in the bank.
* The home alarm is clear, land employment covers the hiring target
  less the twelve spare workers and the standing guard is full.
* With the same home and employment checks, half the guard is in the
  field and current stock plus recent deliveries would cover every
  resource in seven, ten or twelve minutes on Easy, Medium or Hard.

These are income forecasts. The age of the town in minutes is
irrelevant. The guard target is the existing standing army ceiling,
36 in Bronze and four more per era, up to a quarter of the population
cap. Boats are already counted in the worker budget. Remove them
from both sides of the employment check.

Readiness permits commissioning missing prerequisites. The order
still needs the prerequisites and a built Capitol or Town Center.
Protect the price once ordered and keep the existing replacement
allowances. Other starts and special modes retain their scheduling
rules. A draw at arrival keeps the shared random stream aligned.
There is no scheduled time for a later manager to consult in the land
plan. [Tests](../../tools/classic_ai/copper_timing_tests.lua) cover
early and late deadlines, shortages, alarms, small population caps,
changes in difficulty, the producer and duplicate requests.

### First comparison

Replace one seat on 54001–54008, the first seat on odd maps and
the second on even ones. Compare at minute 120 or the earlier finish.
Use the same PGO executable, civilizations and unchanged opponent as
in the training comparison. Check the first divergent command against
the time of Bronze, how often towns reach Dark and Middle and the
time spent ahead. For each age from Dark onward count the minutes
from arrival until the common cutoff, or zero if it was never reached.
Sum those minutes over ages and subtract the reference sum. This gives
one extra minute for each age of lead sustained for a minute. Check
workforce, field strength, losses, exchange and production after
changes in stored resources on that same cutoff. Short games are
development evidence only.

## What can the guard spare?

The [first eight games](results/classic_pace_readiness_pilot.csv)
use a fresh 120-minute replay of the old rules at `e654584445` in
each seat. The opponent is the previous player at `110c871f15`
from the training comparison. The simulator, map, civilizations
and other scripts stay fixed. Two games ended before Bronze. In
every version the first changed order was at or after Bronze.
No test changed the time of Bronze. Compare each proposal directly
with these controls.

* **Early** (`ccbabacd46`) uses the guard thresholds above.
* **Guard** (`2f878ce893`) doubles both thresholds. Save on adequate
  income with a full guard, or with troops for two forces at any rate.
* **Jobs** (`9208051c28`) also lets an idle training center fill
  one real vacancy from the food reserve after Copper when it can
  replace the food a minute before the slowest resource arrives.
* **Income** (`696134a29e`) keeps the two-force exception. With
  enough income it accepts half the guard, as in Early.

The [orders and payments](results/classic_pace_readiness_pilot_ages.csv)
and [time spent ahead](results/classic_pace_readiness_pilot_lead.csv)
show how much time each version gains. Changes below are per seat
including unchanged games. Each pair is mean / median. Positive age
time means more time in higher ages. Exchange is the list price of
enemy military losses less our own. Production is total deposits
less the increase in stock. See also the [first twenty minutes](results/classic_pace_readiness_pilot_local.csv)
after the first differing command.

| Rule | Changed | Age time | Workers | Army | Military exchange | Production |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Early | 6 | +7.82 / +2.53 | −9.6 / −12.5 | −0.8 / 0 | +1,181 / 0 | −435 / −345 |
| Guard | 5 | +6.14 / +3.25 | −8.0 / −2.5 | +0.4 / 0 | +1,579 / +113 | −37 / 0 |
| Jobs | 5 | +6.05 / +3.25 | −6.8 / −2.5 | −1.1 / 0 | +1,117 / +113 | −16 / 0 |
| Income | 6 | +7.90 / +2.53 | −6.5 / −4.5 | +3.6 / 0 | +1,139 / +113 | −597 / −1,442 |

All four reached Dark in six and Middle in three, versus five and
two in the control. On 54001 Early saved again as soon as the
requirements were ready. It reached Renaissance but had 16 military
units at minute 120 versus 97 in Middle. Guard retained the seven
minutes gained into Dark and built to 80 land troops before ordering
Middle. It ended with 87 military units. Jobs only changed 54001
against Guard. There were ten extra workers and six fewer citizen
combat deaths, but twelve fewer troops.

On 54007 the control had still not paid for Dark at minute 120.
Early reached it at 92.2 and Guard at 101.3. The first differing
order under Early was a frigate. The control usually had its iron
covered while its gold was being spent on archer, rider and
catapult replacements. The opening change alone cannot distinguish
the effect of a particular vessel from the course of subsequent
fights.

### Another eight maps

Use the opposite seat on adjacent maps again, this time on
54009–54016. Only Guard and Income enter the second comparison.
The [same-clock positions](results/classic_pace_readiness_check.csv)
use the same 120-minute setup. Track the [individual ages](results/classic_pace_readiness_check_ages.csv),
[lead](results/classic_pace_readiness_check_lead.csv) and
[early effects](results/classic_pace_readiness_check_local.csv).
These maps are still development data.

| Rule | Changed | Age time | Workers | Army | Military exchange | Production |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Guard | 7 | +5.10 / +4.51 | −7.4 / +3 | −22.3 / −2 | +437 / +560 | +633 / +742 |
| Income | 7 | +13.71 / +6.25 | −8.3 / +5 | −32.1 / −7.5 | +2,157 / +3,363 | +2,883 / +2,037 |

Both reached Middle six times against three. Income reached
Renaissance three times against one. It led on raw and adjusted
exchange in five pairs, lost both comparisons in two and matched
in one. It added 1,404 food, 62 iron, 158 gold and 243 wood per
seat on average. The median gain in military exchange adjusted for
relative production after stock changes was 2,668.

The army trade is substantial. On 54016 the control had 275 units
in Renaissance against 97 in Industrial with Income. Their strength
scores were 1.78 and 1.86 million respectively. On 54015, both
proposals left 80 workers and nine military units against 183 and
40. The Income town ordered Dark **later**, at 92.2 minutes when
a rival went ahead. It was still short of workers after being
attacked in Bronze. Those are two separate risks of the new rule.
Check the outcome at a longer horizon before interpreting either.

## Full comparison plan

Take Income into the full games. It combines the earlier advance
on both groups of maps with better production and exchange in the
second group. Watch for fewer troops, a delayed finish, a stalled
worker recovery and extra citizen deaths. Keep Jobs out. Its one
changed position is insufficient to choose the extra hiring rule.

Use 54501–54524 against `9bd3b9ebf7`, with the [paid gun upgrades](CLASSIC_GUN_UPGRADES.md)
available to both sides. Apply the [release protocol](CLASSIC_ROLL_PROTOCOL.md)
with one control mirror and both single-seat replacements. Keep the
PGO simulator, Standard, Medium, Small Continental, 600 population,
random civilizations, Prehistoric start and the twelve Low and twelve
High starts. Use ordinary random draws. Count results at 150, 210
and 300 minutes. Keep unfinished games in the comparison.

The primary outcome is the mean map margin at minute 300. Check
the first different command, the age at the earlier finish and
accumulated time ahead from Dark. Report all starts including any
that never reach Bronze. Check growth, production net of stock
changes, military strength, both measures of exchange and citizen
deaths. Keep selected longer replays of the pilot maps separate.

### Longer replays of the development maps

Keep the old opponents on five [selected maps](results/classic_pace_readiness_selected.csv).
The time column adds the difference in minutes since reaching each age
from Dark through the shared cutoff. Count zero before arrival. See the
[age decisions](results/classic_pace_readiness_selected_ages.csv)
and [first changed orders](results/classic_pace_readiness_selected_lead.csv).
Production is cumulative deliveries less the change in stock.
The following changes compare inventories and casualties at the last
shared sample, even when the games finished at different times.

| Seed and seat | Original result and minute | Income result and minute | Time ahead | Production | Workers | Army | Citizen deaths | Military exchange |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 54001 / 1 | Loss 246.5 | Win 189.4 | +35.9 | +3,878 | +56 | +43 | −148 | +12,360 |
| 54007 / 1 | Loss 206.7 | Open 300 | +177.2 | +39,700 | +112 | +38 | +39 | +21,520 |
| 54011 / 1 | Win 112.1 | Win 182.6 | +7.5 | +3,241 | +7 | −11 | +2 | +5,760 |
| 54015 / 1 | Win 239.1 | Loss 144.3 | −19.9 | −24,496 | −141 | −54 | +167 | −1,725 |
| 54016 / 2 | Win 123.6 | Win 141.1 | +49.4 | +2,182 | +1 | −183 | 0 | −4,410 |

The slower finishes involved towns that could still fight back.
Follow [each land attack](results/classic_pace_readiness_selected_attacks.csv)
for ten minutes, leaving the outcome blank for attacks cut short by
the comparison. On 54011 at minute 81 the old army of 16 with two
engines destroyed five towers. Income sent 14 with two engines and
took one. On 54016 the control launched 44 with five guns at 85.1,
then 50 with six guns at 101.6. Those two attacks took ten towers
and killed 69 citizens. Income sent 12 with two guns at 86.7 and
14 without guns at 101.1. Those attacks took two towers and killed
17 citizens. This is a reason to check how much of the army a town
can afford to divert when it already has the lead.

On 54015, [the alarm record](results/classic_pace_readiness_selected_alerts.csv)
shows two catch-up orders in danger. At 112.94 Income set aside
the Middle price with 147 land workers but one land soldier.
In the next ten minutes 87 citizens died. During the unpaid order
ten hiring samples showed an alarm, food, a free producer and a
reservation blocking another citizen. These are samples of a
decision, not a count of lost hires. At `75410fb702`,
[delay catch-up](results/classic_pace_readiness_alarm.csv) under
attack with fewer than twelve troops unless the money is already
available. This changed the earlier order for Dark as well. Dark
came 1.6 minutes later, and the town lost at 130.5. Leave that
exception out. The replay does not isolate the second decision.

## Release comparison

Use Income at `11ba718e26` on 54501–54524. The
[72 games](results/classic_pace_readiness_games.csv) include 24 control
mirrors and 48 single-seat changes. An open game scores zero.

| Minute | Wins | Losses | Open | Mean map margin | Median | Maps ahead / even / behind |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 150 | 5 | 8 | 35 | −0.063 | 0 | 1 / 19 / 4 |
| 210 | 12 | 12 | 24 | 0 | 0 | 2 / 20 / 2 |
| 300 | 21 | 16 | 11 | +0.104 | 0 | 5 / 18 / 1 |

Dropping the best map leaves +0.065. Only six maps had a nonzero
margin. The [outcomes](results/classic_pace_readiness_outcomes.csv)
give weak evidence about win rate, especially for shorter games.

The [first different command](results/classic_pace_readiness_lead.csv)
came in 42 seats. All Bronze arrival records matched, including one
seat that never got there. In 54513 seat 1 a move for twelve units
preceded the Bronze log entry by 912 ms. All other commands first
differed at or after the recorded arrival. At the last common sample
42 seats reached Dark in each version. For these seats the new rule
advanced 3.44 minutes earlier on average and 1.77 earlier at the
median. Middle went from 35 to 39 arrivals and Renaissance from 23
to 28. Sum [time spent at or above each age](results/classic_pace_readiness_ages.csv)
from Dark through the shared sample. The mean gain across all 48
seats was 22.70 age-minutes, median 10.28. There were 28 gains, 14
losses and six ties.

The [paired samples](results/classic_pace_readiness_effects.csv)
and [map summaries](results/classic_pace_readiness_summary.csv)
show the trade. Production less stock growth rose 1.4%, workers
rose 4.3% and citizen combat deaths fell 5.2%. Army numbers fell
10.6% even as aggregate strength rose 30.6%. Strength includes
ships. Military exchange improved by 691 on average and 260 at
the map median. Adjusting for relative production less stock growth
gave +1,603 and −88 respectively. Large gains on a few maps
warrant caution. Adopt the state rule for these starts and track
whether leading towns send enough troops to finish.

### A separate fix for missing buildings

In [19 searches](results/classic_pace_readiness_sites.csv) across
eleven seats the new rule tried to commission a prerequisite and
found no site. The old code marked even an empty search complete.
Seventeen towns met the requirement through other orders before the
cutoff. Median time with a missing requirement after the empty search
was 5.3 minutes, including the two censored intervals.

At `2476f33c0c`, retry on a fresh building review until an order
can be made or the town satisfies the requirement. A successful
request still suppresses duplicates. In the 54512 seat 1 replay,
the search exhausted its work allowance at minute 90.43 and
succeeded at 90.79. The comparison above predates this fix and the
[paid cannon change](CLASSIC_FIRST_CANNON.md).

## When the retry succeeds but nothing gets built

On 54513 seat 1 the Renaissance town had to build two qualifying
structures. At minute 159.52 the log said the retry had succeeded.
There was no matching order for a citizen. A trace of the selected
technology showed two attempts to train a Fortress. The producer
list for technology 3072 names the two citizen classes. Fortresses
have their own class category, so the ordinary building flag missed
them. The [construction command](../../crates/ee_sim/src/ai/units_bind/orders.rs)
accepts them through the land building check.

Two changes to [purchasing](../../data/ai/classic_lua/purchasing.lua)
are enabled together.

* At `545c6e2b41`, when the site search runs out of probes without
  finding a building, start the next review after the technology
  that spent the last probe. Wrap around so every option gets a turn.
  Clear that position after success or when the requirement is met.
* At `6b37c99684`, include the citizen producers when choosing
  between the construction and training queues. Keep the ordinary
  building fallback. The [tests](../../tools/classic_ai/copper_timing_tests.lua)
  cover repeat construction, blocked searches and a trained unit.

### Selected replays

Repeat four seats with known empty searches from the start of the
game. The three rows in the [order counts](results/classic_pace_permits_orders.csv)
are separate runs for each seat. All three use the original town
readiness comparison with the same opponent. They isolate the fix
before adding the paid cannon rule. The release includes both.
Compare only through the earlier end of the three runs on each map.

* `retry` restarts at the beginning of the list.
* `rotate` resumes after the blocked candidate.
* `build` also corrects construction routing.

The [event times](results/classic_pace_permits_events.csv) are in
milliseconds. An empty search tried to fill a missing requirement.
A retry records which search produced an order. The queue, start
and lost events cover Fortresses specifically. A start is an
accepted build command. The train events come from a separate trace
at minute 159.52 of the rotating search on 54513. Its preceding
events agree with the uninstrumented run. Blank training counts
indicate no such trace. An order, payment and arrival for the next
age are three different events.

Rotating the search reduced empty reviews from 89 to 36 across the
four seats. All 105 age order, payment and arrival timestamps matched
the original retry rule. Changing the queue then produced five
Fortress requests and four accepted construction commands. On
54512 the game ended before construction began.

On 54513 the builders started at minutes 159.70 and 164.17. The town
requested Imperial at 165.52 instead of 180.33 and arrived at 175.19
instead of 192.29. Both structures were complete when lost at 166.94
and 170.18. The early advantage lasted through the first Atomic age.
By the end the corrected town was an age behind and had lost 43
more citizens. The [four selected comparisons](results/classic_pace_permits_seats.csv)
include a different map, 54511, that changed from open to won.
These cases establish that the requests are now executable. They
do not estimate a change in win rate.
