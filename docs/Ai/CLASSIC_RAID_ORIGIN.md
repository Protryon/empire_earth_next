# When every soldier can walk to a town but the raid cannot

On 61003 seat two, Classic assembled six land raids between
83 and 104 minutes and disbanded them without a recorded
destination. The 15 to 38 soldiers in each group started near home.
All could reach the enemy town. The arithmetic center of the group
fell on disconnected ground. The enemy town and every remembered
work site failed a reachability check from that one point.

## Where to start the route

[Land raids](../../data/ai/lib/groups.lua) still ask for the newest
eligible gathering spot away from known towers, with the town as
fallback. Only when this gives no destination, check the soldier
nearest the group's center. If that soldier is on another land mass,
repeat the choice from the soldier's position. Require **every
member on the map** to have walking access to the selected point.
The first routing query starts at that same soldier. Keep the center
for arrival and fighting. Skip soldiers inside transports, the naval
landing controller and groups allowed to cross water.

This repairs an invalid origin. It does not change the order of
objectives or allow a commander to override a pause. The
[regression test](../../tools/classic_ai/raid_targets_tests.lua)
checks the route's start and goal, plus a separated member, a
paused destination, a known tower and a landing party.

## Why we checked

The [first destinations](results/classic_pace_raid_origin_departures.csv)
come from both substitutions on 61001 through 61014, excluding
[interrupted 61010](CLASSIC_TURN_BUDGET.md). The
[comparison](CLASSIC_RELEASE_COLUMNS.md) used `3098eb7f38` against
`2b8e411853`. Select groups of at least 20 with no ranged siege in
ages 3 through 8. Take the first logged waypoint or group target and
compare it with the reported town at departure. The town report can
move while the group forms.

| First destination | Departures | Soldiers lost | Lost to guard towers | Enemy workers killed | Killed at least one worker |
| --- | ---: | ---: | ---: | ---: | ---: |
| Reported town | 45 | 100 | 57 | 49 | 16 |
| Elsewhere | 40 | 135 | 61 | 148 | 21 |
| No point recorded | 9 | 13 | 0 | 0 | 0 |

Stop after five minutes, at handoff or at game end, whichever comes
first. Follow the departing soldiers through upgrades. Credit a
worker kill to the last matching hit on that victim in the same
millisecond. This is a selected sample. A good opportunity to reach
workers can change both the destination and the outcome.

## What could the commander see?

On six [replays of the decision](results/classic_pace_raid_origin_choices.csv)
we traced each party's first request for a waypoint. There were
43 requests in the same age and size range. Twenty chose the
reported town, 15 a remembered spot and eight had no destination
on that step. Fourteen of the 20 town destinations were within
nine tiles of a known armed building. Only five of the 43 requests
had two or more candidate spots outside this radius that passed
the walking and dispatch checks. The table includes those checks
separately. It records the first lookup, even when a later lookup
succeeds. The game exposes a busy enemy worker but withholds its
gather order and carried resource.

A [second trace](results/classic_pace_raid_origin_mines.csv)
checked known iron and gold at 51 decisions in six selected games.
For each reachable patch ahead, require an enemy settlement,
town center or capitol within six tiles, or a visible enemy
citizen within five. That gave 218 observations of 33 distinct
map and patch combinations. Observations repeat as new groups leave.
Of 26 observations with a visible busy worker, 25 had a known armed
building within nine tiles. The other patch was within eight tiles
of the chosen destination. Six observations offered an uncovered
alternative farther away. None of the six had a visibly busy crew.
This weakens the case for redirecting infantry to remembered mining
settlements on these maps. It leaves open using siege against them.

Both observations used the original rules and visibility. The
[controls](results/classic_pace_raid_origin_controls.csv) matched
through 58,758 state checks and 83,579 commands and samples for
the first trace (142 minutes), and 61,235 checks and 86,911 records
for the mine trace (146 minutes). Stop earlier at a natural end.
The sets share some maps. They are diagnostic replays of the
substitutions, separate from the release score.

## Retrying from the formation

For eight selected seats we added an [observer](results/classic_pace_raid_origin_terrain.csv).
The [observer replay](results/classic_pace_raid_origin_origin_checks.csv)
matched all 73,529 state checks and 107,311 command and sample records.
The 69 failed lookups belonged to 21 groups of at least 12 soldiers.
On 16 the center could not reach the town, every soldier could, and
using a soldier as the origin found an eligible destination. The other
five were already close to the town and the retry gave no destination.
In that table `decision` is absolute simulation time, `ms` is time since
dispatch, `at` is the center and `by` is the first member with access to
the town. The shipped code uses the closest member to the center.

Repeat each seat with the routing change alone. Use the same opponent
and cap as its observer. These are three versions of the AI.

| Seeds and seats | Original | With routing change | Cap in minutes |
| --- | --- | --- | ---: |
| 61003.2, 61005.1 | `3098eb7f38` | `78d7f8af07` | 137 |
| 60803.1, 60811.1 | `e2f38e1c85` | `e0c7810b51` | 119 |
| 60703.2, 60707.1, 60719.2, 60720.1 | `1a739fec0e` | `dc823f7767` | 136 |

Four [replays](results/classic_pace_raid_origin_checks.csv) matched
through the end. In the other four the first change coincided with
[the retry](results/classic_pace_raid_origin_sites.csv). Follow
[the same soldiers](results/classic_pace_raid_origin_party.csv) through
reassignment or death for ten minutes after that first change. Three
cases had ten minutes left. They lost 17 soldiers before and 12 after,
and killed 10 workers before and 17 after.

For the wider effect, take [all active raids](results/classic_pace_raid_origin_raids.csv)
from the first affected departure (`start >= sent`) to the common end.
Use up to five minutes per raid and stop counting at release. Count an
empty departure when the raid disbands with `nowhere` before recording a
target. Include partial observations in the casualties. One original
60811 departure had only nine seconds of follow-up and no recorded point
or release.

| Seat | Raids | Empty departures | Soldiers lost | Lost to towers | Enemy workers killed |
| --- | ---: | ---: | ---: | ---: | ---: |
| 61003.2 | 12 → 13 | 6 → 0 | 2 → 29 | 1 → 22 | 4 → 30 |
| 60803.1 | 1 → 1 | 1 → 0 | 0 → 0 | 0 → 0 | 0 → 0 |
| 60811.1 | 14 → 9 | 2 → 0 | 32 → 47 | 8 → 4 | 30 → 25 |
| 60719.2 | 5 → 4 | 3 → 0 | 3 → 4 | 1 → 1 | 22 → 73 |

Keep the route correction. Treat the value of the attack separately.
Two later groups on 60719 account for 71 worker kills between them.
On 61003 both versions won, with the new version taking 247 seconds
longer. Across the four changed games the [whole side](results/classic_pace_raid_origin_effects.csv)
ended the common observation period with 26 fewer workers, 32 fewer
troops and 15 more worker deaths in total. Check how many guns are
waiting at home when another infantry raid sets out for towers.
