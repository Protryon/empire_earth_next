# Finish the ships a patrol has found

When an enemy disappears, the [offshore search](CLASSIC_FINAL_TARGETS.md#finding-the-last-warship)
can send an idle warship exploring. A ship can fire on its own as it
passes a target. In one late game it sailed away with several enemies
still on the same patch of water.

## Selected game

On [54002 in the second seat](CLASSIC_TRAINING_FORECAST.md), the
winner took 266.65 minutes to finish. The other player spent at least
the last 102 minutes without a land worker or building. At minute
180 it had no fishing boats and three Bronze galleys. They died
at minutes 182.41, 228.72 and 266.64 at (109, 55), (109, 56)
and (111, 56). The winning navy brought a Dreadnought, then a
Bismarck and finally a Leviathan to the same spot.

At `c5b94c1a82`, [the scout controller](../../data/ai/classic_lua/explore.lua)
orders the patrolling ship to attack a visible enemy ship or fishing
boat already within its live gun range. It checks the target type,
weapon compatibility and any pause on attacking there. This uses the
existing [final search](../../data/ai/classic_lua/strategy.lua)
for one remaining opponent whose town was located, with no remembered
buildings or urgent defense. A land scout cannot take this order.
The [tests](../../tools/classic_ai/scout_patrol_tests.lua) include
a ship on the range boundary, a hidden vessel, a busy scout and a
target its weapon cannot hurt.

In the replay from Prehistoric the first changed command at 171.75
was the Dreadnought's accepted attack on galley 16779732. The same
ship sank all seven remaining galleys between minutes 172.18 and
174.10. The game ended at 174.10 with the same winner. The 92.55
minutes saved are specific to this game.

## Fresh scope check

Use 54101–54112 against `59b4a411ac`. Play a control mirror and
change each seat independently, through 300 minutes or a result.
Use the frozen PGO simulator, Small Continental, Medium, Standard,
random civilizations, Prehistoric, 600 population per player,
six Low and six High starts. Check for controller errors, earlier
changes before the final search, a patrol pulled into a losing fight,
a lost win, and new stalls after the opponent's town falls. Compare
orders to the mirror. Record the time of the first changed command
and who attacked whom when an order changes. A game with the same
orders checks scope only. Keep the selected previous games separate.

## Replays of earlier games

The [six comparisons](results/classic_pace_patrol_cases.csv) start
from Prehistoric. The `engage` rows use the patrol order. The
`extra` rows try a wider search on its own. That version
(`7bed7e4a35`) allows up to three exploring ships if enough idle
warships are available. It keeps the normal attack behavior.

| Map and changed seat | Original finish in minutes | Engage in range | Wider search |
| --- | ---: | ---: | ---: |
| 54002 second | 266.65 win | 174.10 win | 233.49 win |
| 53822 first | 300 cap | 228.63 win | 300 cap |
| 53812 second | 169.90 win | Same orders | |
| 53824 second | 181.75 win | Same orders | |

The original 53822 opponent spent at least its final 95.5 minutes
without a land worker or building. There were still three Renaissance
galleons when the patrol found them at 226.31. In the original game
the first died at 226.41, a tower sank the second at 265.02, and one
was still alive at the cap. In the replay the first changed order
sent a Royal Galleon after 33563351. It sank all three between 226.38
and 228.63. The wider search left the orders unchanged here. A ship
was already close enough to shoot.

For 54002 the two original players used `110c871f15` and
`e654584445` in seat order. For the three 538xx games they used
`cd72942ed4` and `80aaccac61`. Only the indicated player's
`explore.lua` changed. On 53822 this means changing the older
opponent in seat one of a saved comparison. Its staged script
hashes differed in that one file. The executable, map, civilizations,
upgrades and other player's scripts matched. Check simulation ticks
up to the command change and reject a game where the other player
moved differently first. The two patrols with a new order both
survived. The kill count uses the victim's recorded last attacker
after the patrol order, including following shots the ship took on
its own. The first command and the end of each game are in simulation
milliseconds. Selection for long finishes makes these games unsuitable
for estimating how often the patrol helps.

## Decision

**Give the patrol the firing order.** Keep the current number of
scouts. In both replays with several ships in reach, the patrol
finished the job with one accepted attack order. These two selected
games give direct evidence for a rare situation.

All 36 fresh games completed without controller errors or differences
in the frozen game inputs. In [all 24 seat comparisons](results/classic_pace_patrol_fresh.csv)
the commands, finish times and results stayed identical. Nine maps
ended in a win for one side. The other three reached the cap with at
least 103 land workers on each side. None had a long naval search.
The longest final run of consecutive half-minute samples with no
land workers or buildings was six minutes on 54105. The
`stranded_ms` fields give the time between the first and last such
samples, a lower bound. The fresh games check scope and give no
estimate of how well the new order works in a fight.

## When there is no spare patrol

Three more games ended at the time limit with no enemy buildings or
land workers. Two towns had lost their entire navy. The third kept
two ships on guard. One more sat idle under engine control.

The change in `7b8aea611d` and `4872c7f13a` applies to the Standard
Prehistoric land opening with the ordinary job planner. Use existing
[search conditions](../../data/ai/classic_lua/strategy.lua). From Bronze,
the AI must know the last opponent's town location, have no buildings
or other enemy units in sight or memory, face no home alarm or current
threat and have more than 50 water tiles. Check at the normal patrol
interval. There is no access to the position of an unseen survivor.

* With no ships, the [purchasing rules](../../data/ai/classic_lua/purchasing.lua)
  may put one warship in the ordinary queue of a built dock. Another
  current warship request or training order takes priority. A successful
  request lets the patrol use a single hull of that class. It still has
  to be paid for, finished, idle and unassigned.
* With an idle ship, [exploration](../../data/ai/classic_lua/explore.lua)
  can leave two distinct armed ships on guard and take the spare.
  An outstanding request for the ship, or an unfilled naval attack
  group, blocks the transfer. Guards retain their orders. The
  [ownership tests](../../tools/classic_ai/scout_patrol_tests.lua) cover
  rival sightings, alarms, a rejected request, busy docks, duplicate
  handles and a ship reserved for naval defense.

| Map, seat | First change | Patrol sent | Last kill | Result before | Result after |
| --- | --- | ---: | ---: | --- | --- |
| 51613, 1 | Send the spare Dreadnought | 162.0 | 188.9 | Open at 300 | Win |
| 55013, 2 | Pay for an Imperial Battleship | 168.0 | 170.1 | Open at 300 | Win |
| 55017, 2 | Pay for a Byzantine Battleship | 104.5 | 289.7 | Open at 300 | Win |

Times are simulation minutes. The last row still needed over three
hours of searching. For these [three targeted checks](results/classic_pace_search_ship.csv),
use the same game inputs and opponent that produced the timeout. Compare
`1088815175` with `9751d596b9` on the [older map](CLASSIC_REVIEW_MATCH.md)
and `8a36485dd9` with `4e5c645e71` on the two
[column trials](CLASSIC_COLUMN_READINESS.md). These are separate
experiments on two simulator builds. Each changed only patrol behavior
in the tested seat. The first different command on each map was either
the training order or the patrol itself. All earlier simulation checks
agree.

The final hit on each galley came from that patrol. On 55013 the
original hull ID is on the hit. On 51613 and 55017 the hull changed
with upgrades. Extra traces followed the forwarded IDs. The reruns
matched every recorded command and simulation check. The table lists
the hulls in order and the galleys they killed. These cases were
chosen for a specific failure. They establish that a patrol can
finish a stranded ship, with no estimate of the general win rate.
