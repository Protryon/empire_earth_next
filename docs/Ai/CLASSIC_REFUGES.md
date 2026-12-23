# Where workers died after a retreat

**Most of the linked deaths happened near the original attack.**
On ten [saved positions](results/classic_refuge_positions.csv) the last
order before contact for 422 citizens killed in combat was a
militia retreat. Of those, 401 died within ten tiles of the
original hit and 47 died within eight tiles of the destination.
The circles can overlap. The 331 who came under fire within five
seconds leave little time for the destination itself to help.

The [observation script](../../tools/classic_ai/pilots/recovery/watchrefuge.patch)
adds a probe after the order. All 9,682 communication ticks
matched the same reload without the probe. We joined all 384
[accepted moves](results/classic_refuge_orders.csv) to the identities in
the simulation log. Selections include repeated orders to the
same worker. A death counts at most once in each column.

| Destination | Moves | Selections | Last order before contact | Last order before death | Hit within 5 s | Died near original hit | Died near destination |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Tower | 107 | 1,483 | 86 | 107 | 67 | 83 | 11 |
| Town | 115 | 2,625 | 120 | 155 | 91 | 113 | 12 |
| Drop site | 162 | 4,887 | 216 | 233 | 173 | 205 | 24 |

The [reader](../../tools/classic_ai/pilots/recovery/refuges.py) uses
the last accepted order strictly before the worker's first hit
in the final series of hits. A gap of more than 30 seconds
starts a new series. A later order can still precede the death.
The last three columns refer to the order before contact. The log
records the tile where the worker died, not the tile where it
first took damage. The original hit is the incident that caused
the group to move. The worker who triggered it can be somebody
else.

## What the militia could see

From Copper on, [the militia](../../data/ai/classic_lua/militia.lua)
checks a tower against the raiders near the original victim.
A second force near the tower can be outside this search.
When no tower qualifies, a worker hit more than twelve tiles
from town can run to town. Close to home the fallback is usually
the farthest completed resource drop site. Only a [large group
after filtering](CLASSIC_RETREAT_DESTINATIONS.md) can already
switch to a nearer clear site on the workers' side of the raid.

| Visible armed enemy within eight tiles of destination | Moves | Selections | Last order before contact |
| --- | ---: | ---: | ---: |
| Tower | 7 | 117 | 6 |
| Town | 18 | 436 | 17 |
| Drop site | 102 | 2,220 | 167 |

The probe uses the AI's own view. An armed enemy can be a
citizen or a ship. The query returned a citizen on 45 of these
127 orders, linked to 91 deaths. Proximity alone does not tell
us whether that unit could hit the workers or killed any of them.

On 491 the early destination at `(76,79)` was 41 tiles from town.
Each of the 33 moves had a visible enemy citizen near the site.
Of the 59 linked deaths, 57 followed orders to fewer than 20.
None occurred near the destination. The two windows on 491
start independently from the original game.

| Seed, start in seconds | Destination | Moves | Selections | Linked deaths | Hit within 5 s | Died near original hit | Died near destination |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 491, 6,000 | 76,79 | 33 | 393 | 59 | 46 | 58 | 0 |
| 491, 7,170 | 53,35 | 18 | 447 | 43 | 42 | 43 | 5 |
| 486, 7,830 | 40,39 | 12 | 179 | 32 | 31 | 32 | 0 |

## A short way out

The [shortexit trial](../../tools/classic_ai/pilots/recovery/shortexit.patch)
changes only the fallback for one to nineteen workers, starting
in Copper outside Deathmatch. Compute the direction from the
mean position of the raiders to that of the departing workers.
Keep the original order if it goes in that direction. Otherwise
check eight tiles around the incident, twelve tiles along each
axis or nine along both diagonals. Choose the one farthest along
the desired direction within 24 tiles of town. It must be known
land, reachable from the incident, clear of recent warnings and
visible armed enemies within eight tiles, and pass the tower
check from the group's center. Keep the old destination if no
such tile exists. The intended direction cannot predict the
actual route or the formation.

The [six replays](results/classic_short_exits.csv) cover 5,717 ticks.
Thirty orders changed. On 478 the rule never fired and the
entire game from the save matched. On the rest the first tick
difference followed the first changed order. Negative losses
mean fewer deaths or removals. Working counts gatherers at the
last common sample, including fishing boats. Military exchange
uses replacement costs. Net advantage also includes other unit
losses and both players' production.

| Seed, start | Land lost | Boats lost | Soldiers lost | Buildings lost | Working | Food | Gathered | Military exchange | Net advantage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 478, 8,280 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| 479, 7,350 | +5 | 0 | −7 | 0 | +4 | +677 | +1,013 | +2,910 | +3,069 |
| 486, 7,830 | −6 | 0 | 0 | +11 | −104 | −460 | −1,806 | +310 | −1,218 |
| 490, 6,150 | −11 | −3 | 0 | +3 | +17 | −95 | +205 | −680 | +275 |
| 491, 6,000 | −48 | −6 | −1 | −5 | −13 | +1,033 | +1,948 | +1,980 | +6,384 |
| 491, 7,170 | −4 | +2 | 0 | −17 | +1 | +45 | +45 | −365 | −146 |
| Total | −64 | −7 | −8 | −8 | −95 | +1,200 | +1,405 | +4,155 | +8,364 |

On 486 the three changes sent workers east, the last at
136:55.412. By 137:30 the side had 29 more workers and seven
more gathering. At 139:30.908 a naval hit at `(82,53)` created
the second of two active warnings. At 139:31.079 the ordinary
danger check recalled 92 to town at `(70,33)`. The number
gathering fell from 192 at 139:30 to 103 at 140:00. Further
attacks followed. The control finished with 213 gathering and
the trial with 109. The later withdrawals explain why the
early difference in workers did not last. They do not establish
whether the three changes directly caused the naval hit.

## Did the workers who took the new route survive?

Compare the [exact workers on the first changed order](results/classic_exit_cohorts.csv)
in each replay. The [reader](../../tools/classic_ai/pilots/recovery/retreats.py)
checks previous withdrawals and both accepted destinations. The
two orders must name the same workers. Later groups can differ.
Deaths are on-map combat losses. Carriers count workers who made
at least one deposit in the next five minutes on any job.

| Seed, start | Workers | Deaths by 30 s | Deaths by cutoff | Carriers | Resources delivered |
| --- | ---: | ---: | ---: | ---: | ---: |
| 479, 7,350 | 11 | 3 → 0 | 4 → 1 | 1 → 4 | 15 → 72 |
| 486, 7,830 | 19 | 19 → 10 | 19 → 13 | 0 → 2 | 0 → 27 |
| 490, 6,150 | 8 | 4 → 1 | 6 → 2 | 2 → 2 | 30 → 45 |
| 491, 6,000 | 5 | 4 → 3 | 5 → 4 | 0 → 1 | 0 → 15 |
| 491, 7,170 | 15 | 15 → 9 | 15 → 15 | 0 → 1 | 0 → 15 |
| Total | 58 | 45 → 23 | 49 → 35 | 3 → 10 | 45 → 174 |

The first groups lost fewer workers in 30 seconds in all five
cases. The later 491 group eventually lost all fifteen either way.
Only one of the 48 fewer losses on the earlier 491 timeline
came from the first group. On 479 that group lost three fewer
workers but the town as a whole lost five more. Keep the town
results separate from this direct comparison.

## How often did this change a fresh game?

On [seeds 492–495](results/classic_exit_openings.csv) the rule never
changed an order in either seat. All 54,206 candidate ticks
matched the four unchanged games, which ran for 27,103 ticks.
Three maps reached the 110-minute limit. On 495 the first seat
won in 55 minutes. This set tells us little about the effects
of a new destination once an enemy reaches town.
[Repeat the tests](CLASSIC_SUPPLY_TESTS.md#following-the-retreat-to-its-destination).

On the [next four starts](results/classic_exit_holdout.csv) the 12
games covered 92,844 ticks. Seven of eight trials matched their
control. Only the second seat on 496 changed. Its eight exits
redirected 80 workers counting repeats. On the [first changed
order](results/classic_exit_groups.csv), none of the eleven died within
30 seconds either way. Seven of them delivered resources in the
next five minutes, up from three. They delivered 135 instead of
45. By the cutoff seven had died in combat instead of eleven.

| Second seat on 496, 110 minutes | Control | Short exit |
| --- | ---: | ---: |
| Bronze | 84:12 | 85:15 |
| Land workers lost | 181 | 114 |
| Fishing boats lost | 1 | 4 |
| Soldiers lost | 62 | 77 |
| Buildings lost | 91 | 81 |
| Land workers left | 66 | 160 |
| Soldiers left | 6 | 1 |
| Army strength | 87,540 | 0 |
| Resources gathered | 48,717 | 53,653 |
| Military exchange | +7,640 | +790 |
| Net advantage | −49,802 | −50,222 |

The side with 94 more workers had three fewer gatherers active
and no measured army strength. The opponent collected 2,156
more in this game too. Extending the game matters because a
larger population alone does not show that the economy recovered.

## Following the attack beyond 110 minutes

**Keep the existing destination rule.** On 496 the short exit lost
at 124:46.781. The control lost at 132:20.786, 7:34.005 later.
Both [longer runs](results/classic_late_games.csv) reproduced all 7,737
earlier ticks and all 44,204 and 46,282 recorded decisions and
game events respectively, in control then trial order.

Between 110 and 116 minutes the control lost 12 land workers in
combat. The trial lost **152**, including 102 to Pikemen and 45 to
Barbarians. The last orders before contact for 58 of the dead
sent them to (50,77), and another 38 to (27,70). Those counts
describe orders, not arrival at a safe tile. The two towns
gathered 2,446 and 706 respectively. At minute 116 only two
gatherers remained active in the trial, compared with 49.

At the last common sample, 124:30, the early saving of 67 land
workers had reversed to 24 extra losses. The opponent had 141
soldiers and the trial had none. The death count on a worker's
first move can show a local gain without settling whether the
evacuation helps the town survive.
[Repeat the extension](CLASSIC_SUPPLY_TESTS.md#following-the-two-longer-games).
