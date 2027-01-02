# Siege focus, fleet patrols and known towers on fresh maps

Keeping the first tower in range produced the clearest tactical
gain. In the two minutes after the orders diverged, 16 attacking
groups lost 45 fewer units and destroyed four more towers. Fleet
reviews got the ships moving again. The worker routing test
prevented four early woodcutter deaths to towers but failed to
show better economic performance.

## Design

Each row is a separate change against its own parent. Run a
mirror of the earlier behavior and both challenge seats on each
map, from Prehistoric to defeat or 300 minutes. Use [paid Classic
on PGO](CLASSIC_RELEASE_COLUMNS.md), random civilizations and
Low, Low, High, High in seed order. The saved results include
all 216 games. There were no exclusions. W, L and O count wins,
losses and games still open. Each resource level has 24 challenges.

| Behavior | Previous → current | Seeds | Low W/L/O | High W/L/O | Changes of orders | Maps better / level / worse |
| --- | --- | --- | --- | --- | ---: | --- |
| [Tower focus](CLASSIC_TOWER_FOCUS.md) | `ebd7415ea5` → `9808cbdb9a` | 62501–24 | 9/8/7 | 11/8/5 | 17/48 | 5 / 18 / 1 |
| [Patrol review](CLASSIC_FLEET_PATROL.md) | `dc1f3e6353` → `8148bb39f4` | 62701–24 | 12/9/3 | 12/12/0 | 24/48 | 3 / 21 / 0 |
| [Known towers](CLASSIC_KNOWN_TOWERS.md) | `e7075ab72b` → `3934edbbed` | 62801–24 | 12/12/0 | 11/12/1 | 15/48 | 0 / 23 / 1 |

Score a win as +1, an open game as zero and a loss as −1. Average
both challenges on the map. The two-sided sign tests give 0.219,
0.250 and 1.000. Each outcome change involved a time limit. All
three samples leave the long-run win rate uncertain.

Compare a seat to its earlier mirror at the last common sample.
Average the two differences per map. All the map medians below
were zero. Values shown are means across all 24 maps. Exchange
is enemy military cost lost minus friendly cost lost. The
adjusted version weights losses by both economies using delivered
resources less growth in stores. This also keeps a growing pile
of wood from looking like extra spending.

| Behavior | Workers | Army | Worker deaths to enemy | Metal | Deposits less store growth | Exchange | Adjusted exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Tower focus | +0.73 | −1.69 | −6.27 | +857 | +1,118 | +1,255 | +2,049 |
| Patrol review | +3.50 | +8.52 | −10.98 | +1,699 | +3,690 | +219 | +1,200 |
| Known towers | +0.17 | −0.69 | +8.52 | −426 | −121 | +133 | +167 |

[Games](results/classic_pace_three_games.csv),
[first orders](results/classic_pace_three_orders.csv),
[matched seats](results/classic_pace_three_cases.csv),
[map scores](results/classic_pace_three_score.csv) and
[means, medians, signs and sensitivity](results/classic_pace_three_measures.csv)
include the unchanged games. The remaining sections use the
affected seats. Times start from the first difference or fleet
review and require follow-up in both games. In minute columns
300 denotes the common end.

## Tower focus

For 16 of the 17 differences the previous target was a guard
tower. On 62506 P2 it was an 88 mm anti-air gun. Keep that game
in the whole-seat results. For the 16, follow the original gun
and roster, including replacements for upgraded IDs. A reversal
switches between guard towers on the same task within 25 seconds
while the first is in range, then returns to the first within
another 25 seconds. A target can fall to a different force.

| Seconds | Reversals | Original targets down | Towers taken by group | Group deaths | Of those, to towers | Group exchange |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 60 | 58 → 0 | 2 → 6 | 2 → 7 | 98 → 61 | 53 → 35 | −3,755 → −745 |
| 120 | 90 → 0 | 5 → 7 | 7 → 11 | 187 → 142 | 103 → 68 | −9,380 → −2,885 |
| 300 | 105 → 0 | 6 → 10 | 10 → 17 | 274 → 242 | 131 → 109 | −11,720 → −4,605 |
| 600 | 107 → 0 | 8 → 10 | 14 → 18 | 296 → 305 | 143 → 142 | −8,835 → −3,170 |

Keep focus. From minutes two to ten the groups lost 163 units
against 109 before. Tower kills rose from 40 to 74. Of those, 46
came from towers other than the original two, up from 19. On
62522 P2 and 62511 P2 alone, towers killed 45 attackers in that
interval against 11 before. More survivors at minute two means
more troops left at risk. Look at the approach to the next defense.
At ten minutes the original gun was gone in 13 groups against
12 before. At the whole-game endpoint, 62520 P1 lost 427 fewer
workers in combat. On 62512 P2 a time limit became a loss and
exchange fell by 10,605.

[First targets](results/classic_pace_three_volleys.csv),
[group results](results/classic_pace_three_guns.csv),
[damage by gun](results/classic_pace_three_damage.csv),
[causes of death](results/classic_pace_three_casualties.csv) and
[whole-seat counts](results/classic_pace_three_tower_windows.csv)

## Fleet patrols

The first review found 20 groups arrived and four still moving.
All 24 received another task within two minutes, 21 at sea and
three aimed at a unit. None of their mirrored groups did. In two
games the first recorded order difference came after the review.
Track time waiting at a random patrol point by multiplying each
observed interval by the number of ships. These figures cover all
counter groups, including the one that prompted review.

| From review | Pairs | Ship-minutes waiting | New tasks across fleets | Workers killed by warships | Fishing boats killed by warships | Armed ships lost |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 min | 24 | 90 → 8 | 3 → 41 | 2 → 0 | 2 → 3 | 7 → 15 |
| 10 min | 23 | 425 → 30 | 18 → 112 | 17 → 26 | 6 → 7 | 50 → 66 |
| Common end | 24 | 3,125 → 54 | 307 → 685 | 334 → 291 | 228 → 143 | 268 → 321 |

Armed ship orders rose from 278 to 336. Fishing boat orders
fell from 140 to 58. Boats delivered 18,440 food against
18,260 in the first ten minutes and 115,138 against 110,243
through the shared endpoints. Over whole games exchange improved on
six maps, fell on eleven and held on seven. The largest changes
were +17,065 on 62706 P1 and −19,040 on 62724 P2. Keep the
review and investigate the cost of the first engagement.

[Matched starts](results/classic_pace_three_checks.csv),
[review records](results/classic_pace_three_calls.csv),
[sea activity](results/classic_pace_three_boats.csv) and
[whole-seat counts](results/classic_pace_three_patrol_windows.csv)

## Known towers

There were 46 confirmations in 24 challenge seats. Fifteen seats
had different orders. Compare the workers with different commands
on the first changed step. Follow only those IDs in both arms.
For the separate count of woodcutters killed by towers, use all
workers in the seat and the job at death.

| Time | Seats | Tracked workers | Delivered at least once | Amount delivered | Deaths among tracked workers | Tower kills of woodcutters |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 min | 14 | 16 | 2 → 2 | 30 → 30 | 4 → 3 | 4 → 0 |
| 10 min | 13 | 15 | 11 → 9 | 646 → 353 | 6 → 6 | 4 → 2 |
| 20 min | 12 | 14 | 11 → 9 | 1,219 → 902 | 7 → 6 | 4 → 0 |
| Common end | 15 | 17 | 12 → 10 | 3,551 → 4,163 | 14 → 12 | 7 → 5 |

The immediate benefit extended to one tracked worker, killed
by a tower before and spared for two minutes after. The ten-minute
follow-up shows a cost. Tracked metal deliveries fell from 382
to 161 and whole-seat combat deaths of workers rose by 128.
The 20-minute row drops another match, so the change in deaths
across rows does not measure recovery in a fixed cohort.

On 62803 P2 the AI lost 229 extra workers and spent 15,456
less despite an exchange gain of 24,420. On 62823 P1 a win
became an open game and exchange fell 12,855. Retain the warning
when a tower is confirmed. Investigate where the redirected
workers go and whether the alternative is protected.

[Confirmations](results/classic_pace_three_towers.csv),
[worker IDs](results/classic_pace_three_people.csv),
[jobs at death and deliveries](results/classic_pace_three_jobs.csv)
and [whole-seat counts](results/classic_pace_three_sight_windows.csv)
