# Can a waiting army protect a mine?

A force still collecting its recruits can spend that time at an
exposed metal site. The first test moved it beside an existing
tower. A closer post brought more soldiers together before the
recall. It had little effect on the first twenty minutes of mining.

## Orders

The original policy at `3e3e92b977` gathers an attacking force at
home. From Bronze to Industrial, `bd4695cb3c` tries one forward
post when the column still has vacancies. Require at least twelve
troops, the requested escort and another escort free at home.
Cancel when home is under attack, the group falls below its
minimum or the tower is lost.

Only consider a worked iron or gold patch with three gatherers
and ore remaining. A finished friendly tower at half health or
better must cover both the mine and the assembly point on the
home side. Require a clear, reachable route and no nearby enemy.
Use mines 16 to 34 tiles from home that bring the force closer
to the rival town.

At `b5447addb0` the post must be within 16 tiles of home and the
mine at least ten tiles away. Prefer mines within twelve tiles of
the first alert of the most recent attack. In both cases the
column can keep recruiting and launch once it is ready.

## Six comparisons

Use the same 130-minute starts against `5303cb261f` at 56905 P2,
56912 P1, 56913 P1, 56914 P1, 56922 P1 and 56924 P2. All reached
the time limit. Two changed under the outer rule and four under
the nearer rule. These are selected examples.

| [Matched differences](results/classic_pace_mine_rally_selected.csv) | Outer mean | Outer median | Nearer mean | Nearer median |
| --- | ---: | ---: | ---: | ---: |
| Workers | +1.2 | 0 | −12.5 | −5.5 |
| Army | +12.7 | 0 | +31.5 | +33 |
| Citizens killed in combat | +0.2 | 0 | +15.3 | +2 |
| Deposits less stores | −1,969 | 0 | −361 | −13 |
| Military exchange | +541 | 0 | −926 | 0 |
| Exchange adjusted for income less stores | +53 | 0 | −1,051 | −454 |

### Did the troops get there?

Replay every affected seat with extra position records at
`4f08854882` and `a05201de9d`. All 54,846 ticks matched byte for
byte. Removing the extra lines reproduced all 348,085 original
game and AI events in order. See the
[replay checks](results/classic_pace_mine_rally_verified.csv).

| [Rallies](results/classic_pace_mine_rally_rallies.csv) | Attempts | Half arrived | Three quarters arrived | Recalled | Launched | Neither observed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Outer | 7 | 4 | 3 | 6 | 1 | 0 |
| Nearer | 12 | 11 | 10 | 9 | 1 | 2 |

Count current group members within eight tiles of the post at the
same observation. The roster can grow throughout the wait. The
two launches were 51 troops on 56905 P2 and 30 on 56922 P1.
Each had a logged attack on rival territory.

### Did the mine keep working?

Take the first post in each affected game. Compare deliveries
from that exact patch for both sides of the experiment, starting
when the trial ordered the move. Count citizen deaths to the
enemy within ten tiles of the mine. The
[site records](results/classic_pace_mine_rally_mines.csv) list
positive hits **dealt** to enemies there, a separate count of
`unit.death` events, the chosen tower's hits anywhere, and
home calls across the map. Keep those counts separate.

| Time from order | Games | Metal before | Metal with post | Local citizen deaths before | With post |
| --- | ---: | ---: | ---: | ---: | ---: |
| Outer, ten minutes | 2 | 1,083 | 1,121 | 0 | 0 |
| Outer, shared finish | 2 | 2,653 | 2,574 | 2 | 0 |
| Nearer, ten minutes | 4 | 2,128 | 2,109 | 6 | 6 |
| Nearer, twenty minutes | 4 | 4,503 | 4,522 | 11 | 7 |
| Nearer, shared finish | 4 | 10,792 | 10,260 | 28 | 93 |

The closer post wins 19 metal in twenty minutes. That is one
load across four games. Both tests leave the question of where
the guards actually go during an alarm. In 56924 P2 a patrol
called home walked away from the workers while a lone crossbowman
was still firing. Test the patrol's destination separately before
attributing late deaths to the position of the waiting army.
