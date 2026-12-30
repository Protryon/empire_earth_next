# When to keep a land army on course

## A repeat order after contact

In the [Copper trials](CLASSIC_COLUMN_READINESS.md#what-to-test-next)
groups often alternated between two regions after a skirmish. The group
controller resumed the previous march. The army controller immediately
selected a different region because its candidate list excluded the
current one. A new destination also cleared existing targets.

In `295f1225a4` keep the resumed march if all of the following hold.

* The replacements being considered are the same two regions, in
  reverse order. The current region is still the group's objective.
* The attack is back in motion, outside arrival distance, with an
  enemy building still known within four tiles of the destination.
* Since the last intervention the group has closed the distance.
  A home alarm, a paused objective or a change of task takes priority.

This is a test for the Standard Prehistoric land opening. Keep sea,
air, landing cover and Wonder responses independent. There is no
change to prices, paid orders or scouting permissions.

## Test specified before 55301–55324

Compare with `d5604c76d2` on all 24 fresh maps. Use one mirror and
both changed seats to minute 300. Inspect the first difference against
the first continued march and report how many games had none. Compare
through the common endpoint in each pair. Count a switch when a new
land territory or location for the same group is at least 12 tiles
from the last one and follows it within 15 seconds. Count a return
when that switch takes it back to the preceding destination. A group
may have many of these. No soldier's actual route is implied.

Check returns per group, the number of affected groups and maps, and
the number of stalled or withdrawn forces. Inspect the first matching
roster through the next two, five and ten minutes when possible.
Check raw military exchange, losses to towers, towers destroyed and
enemy citizens killed. Inspect total military exchange and exchange
adjusted for production beyond stored wood, surviving army and workers,
citizen losses, metal, used resources and finishes. Report means and
medians by map, tails and outcomes at 150, 210 and 300 minutes.
A reduction in repeated orders alone cannot establish a stronger
strategy. In particular check for failure to press and failure to
disengage when an attack becomes too expensive.

## Results on the fresh maps

**Keep the ordinary response after contact.** In the first engagement
the modified armies lost fewer soldiers to towers and killed fewer
enemy citizens. Across all departures they lost more soldiers to
towers and destroyed fewer towers. The distance to the next objective
is worth testing.

Use the same PGO simulator and data as in the Copper trial. The two
opponents both have the first outpost defense, the paid upgrades and
the Copper army. Only the changed seat has the new rule. See the
[72 games](results/classic_pace_turn_games.csv) and
[paired seat records](results/classic_pace_turn_effects.csv).

### Orders and first fight

[Commands changed](results/classic_pace_turn_pairs.csv) in 31 of
48 seats on 23 maps. All 31 started with a move in the reference.
Sixteen had no corresponding trial command, ten another move, two
an attack, two a training order and one a repair. There was no earlier
opponent or simulation divergence. In 23 of the 31 the change was
immediate. The longest delay from a different objective to a different
command was 32.8 minutes. A group can choose a new task and still
issue the same orders while fighting.

| [Destination counts](results/classic_pace_turn_switches.csv) | Ordinary | Keep course |
| --- | ---: | ---: |
| Groups with an observed territory or location order | 138 | 135 |
| Orders to those destinations | 1,414 | 538 |
| Quick switches | 654 | 84 |
| Groups making quick switches | 61 | 26 |
| Returns | 600 | 59 |
| Maps with returns | 22 | 11 |

The trial recorded 486 decisions to continue. Returns fell in 28 seats
and rose by one in a single seat. In the original playtest
[neither army had a rapid return](CLASSIC_COLUMN_READINESS.md#checking-a-playtest).

For each first decision compare the [same departing soldiers](results/classic_pace_turn_contact.csv)
in both games. Check group, departure time, member IDs, classes and
different objectives at the same time. Follow soldiers through upgrades
and reassignment. Start at the decision, even when its effect on actual
commands was delayed. One pair had less than five minutes left.

| Time | Pairs | Soldiers lost | Killed by towers | Guns lost | Enemy citizens killed | Towers destroyed | Raw exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 minutes | 31 | 125 → 165 | 28 → 13 | 5 → 8 | 55 → 63 | 10 → 10 | −1,480 → +1,970 |
| 5 minutes | 30 | 433 → 541 | 73 → 77 | 26 → 34 | 162 → 158 | 23 → 24 | −3,710 → +1,220 |
| 10 minutes | 30 | 651 → 680 | 118 → 87 | 47 → 55 | 388 → 339 | 37 → 40 | +3,320 → +6,735 |

### The shorter trip

The ten minute exchange gain averaged +114 with a median of −90.
Compare straight line distances from the group's center at the decision
to the original objective and the proposed replacement. This split
emerged during analysis of these games.

| Keep course to a destination that is | Pairs | Better / worse exchange | Mean / median change | Soldiers lost | Citizen kills | Towers destroyed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Closer | 10 | 8 / 2 | +1,128 / +500 | 255 → 235 | 74 → 79 | 9 → 8 |
| At least as far | 20 | 3 / 15 | −393 / −245 | 396 → 445 | 314 → 260 | 28 → 32 |

The closer cases gained 11,275 at unit cost. Remove the largest gain
of 6,030 on 55304 in seat 2 and the other nine still gained 5,245
together. Both arms lost at least four fifths of the original 292
soldiers. The other twenty pairs lost 7,860 in exchange despite
**39 fewer deaths to towers**. Test the distance condition on new
games with ordinary targeting as the reference.

### Over the full game

[Regular attack requests](results/classic_pace_turn_departures.csv)
fell from 328 to 313. There were 135 departures against 128 with a
median of 30 soldiers in both. Both sent an army in 35 seats.
[Stalls](results/classic_pace_turn_cover.csv) fell from 126 to 115,
home recalls rose from 58 to 59. The ten minutes after trial departures
contained 539 citizen losses versus 658 during the same intervals in
the reference. Count overlapping minutes once. The trial sets these
times, which limits what they tell us about defense.

| Departing forces | Ordinary | Keep course |
| --- | ---: | ---: |
| Soldiers across all departures | 3,702 | 3,633 |
| Soldiers with a full ten minutes to follow | 3,415 | 3,438 |
| Deaths among those followed | 1,952 | 2,218 |
| Killed by towers | 443 | 498 |
| Guns lost | 133 | 140 |
| Citizen kills | 1,492 | 1,519 |
| Towers destroyed | 159 | 127 |
| Raw military exchange | +63,205 | +10,265 |

These totals count appearances. Departures can reuse survivors.
[Raids](results/classic_pace_turn_other.csv) went from 884 to 897,
killing 3,395 versus 3,347 citizens over their own active intervals.
Pushes fell from 73 to 69 and their citizen kills fell from 956 to 570.
The windows can overlap. Use the all-town measures below for net effects.

| [Minute](results/classic_pace_turn_outcomes.csv) | Wins / losses / open | Maps ahead / tied / behind |
| --- | ---: | ---: |
| 150 | 8 / 9 / 31 | 1 / 21 / 2 |
| 210 | 17 / 18 / 13 | 2 / 19 / 3 |
| 300 | 19 / 20 / 9 | 2 / 19 / 3 |

The mirrors at 300 gave 22 wins, 22 losses and four open seats. The
trial turned four wins and two losses into unfinished games. One
open seat became a win. On 55324 both sides of the original decision
became unfinished. Treat time limits consistently.

| [Change by map](results/classic_pace_turn_summary.csv) | Mean | Median | Higher / lower | Mean without lowest | Mean without highest |
| --- | ---: | ---: | ---: | ---: | ---: |
| Workers | −6.0 | −0.25 | 11 / 12 | −3.0 | −7.1 |
| Army | +2.3 | +2.75 | 15 / 7 | +5.0 | +1.0 |
| Citizen combat deaths | +9.6 | +1 | 12 / 5 | +13.4 | +3.7 |
| Military exchange | −902 | −110 | 10 / 13 | −362 | −1,379 |
| Exchange adjusted for income less stored wood | −1,591 | −374 | 10 / 13 | −842 | −2,399 |
| Metal delivered | −398 | −39.5 | 8 / 15 | −179 | −559 |
| Used resources | +348 | +152 | 13 / 10 | +1,087 | −305 |

[Worker deaths](results/classic_pace_turn_workers.csv) rose from
9,437 to 9,896, including 340 more woodcutters and 51 more metal
miners. A larger surviving army came with less metal and a worse
military exchange even after omitting the worst map.

## Replays of eight known seats

These [selected games](results/classic_pace_turn_pilots.csv) had
frequent reversals in the Copper trial. **All eight were wins** before
the changes. Replay the tested seat against the same older opponent,
with the earlier common sample and the 300 minute limit as before.
These checks share controls. Changing when the game ends can change
the endpoint and therefore the reference totals.

* Battery keeps the march after a skirmish while it has at least two
  siege weapons, ten escorts and a live objective. There is no need
  to see a repeated destination first.
* Reverse uses the repeat condition in the fresh trial.
* Closer adds the shorter trip condition to Reverse. This replay
  followed inspection of the fresh trial and needs its own new maps.

### First contact and the full game

Compare the [first matching departing rosters](results/classic_pace_turn_pilot_contact.csv)
for ten minutes. The point of first intervention can differ, so each
row follows its own soldiers from that instant.

| Rule | Departing soldiers | Dead | Enemy citizens killed | Towers destroyed | Deaths to towers | Exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Battery | 217 | 95 → 135 | 49 → 82 | 12 → 20 | 27 → 31 | −1,300 → −3,245 |
| Reverse | 268 | 138 → 156 | 43 → 50 | 13 → 15 | 32 → 24 | −835 → −2,065 |
| Closer | 274 | 124 → 127 | 43 → 75 | 10 → 17 | 24 → 17 | −1,025 → −2,065 |

The Closer rule gained 28 of its 32 additional citizen kills in one
fight on 55217. The ten minute exchange worsened by 1,040 across all
eight. Over the full games both raw and adjusted exchange improved
in seven of eight. The [direction changes](results/classic_pace_turn_pilot_switches.csv)
and mean / median changes by tested seat follow.

| Rule | Quick returns | Wins kept | Raw exchange | Adjusted exchange | Metal delivered | Used |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Battery | 570 → 64 | 6 | +2,888 / −65 | +182 / +252 | −4,404 / −193 | −8,546 / −4,860 |
| Reverse | 593 → 31 | 6 | +4,053 / +438 | +2,093 / +283 | −2,147 / −753 | −4,746 / −3,914 |
| Closer | 538 → 55 | 7 | +5,259 / +950 | +3,566 / +2,355 | −79 / −229 | −2,789 / −88.5 |

All other seats were still playing at minute 300. With Closer, 55207
finished at 294.8. The remaining open seat on 55222 gained 28,410
in raw exchange and accounted for most of the total gain. The other
seven averaged +1,952. An extended replay of Reverse on 55222 kept
its command and simulation prefix and won at 333.0. Keep the original
timeout in all three rows.
