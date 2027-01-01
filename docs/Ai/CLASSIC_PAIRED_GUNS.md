# Getting two guns behind the escort

When a second gun takes a direct melee hit, let it cross behind its
own escort even if another gun is still moving. Keep a single
intercept target for the troops. This addresses a specific problem
in the [one-gun withdrawal](CLASSIC_GUN_SCREEN.md).

## The order that went missing

The old rescue scan returned on the first threat it recognized and
the group could remember only one landing tile. A hit on a second
weapon could go unanswered even with an open escape route. That
gun could also lose its movement order on the next assessment if
some other gun owned the landing record.

Track accepted moves by gun within the group. Give a move priority
over normal aiming only while that weapon is still travelling to
the same destination under the same group objective. Stop on
arrival, on a changed order or on a new objective. An existing
single-gun record remains readable. Do not send more troops after
the second attacker. Every new crossing still needs a fresh hit,
a nearby melee threat, an escort capable of fighting it and a safe
accessible landing on explored ground.

The [Lua checks](../../tools/classic_ai/siege_tests.lua) exercise
two simultaneous hits, a hit one second into a crossing, separate
arrivals, a previous save record and a replacement destination.
The simultaneous case failed on the previous release at the second
gun's order. Existing cases cover rejected moves and unsafe landings.

## First try the alternatives on the battlefield

Use `9dd62fbcf9` with the paid PGO simulator. Swap only
`siege.lua`. Compare each battle against the same attack with the
same starting state on the other policy. The three sets in
[escort_screen.py](../../tools/classic_ai/battles/escort_screen.py)
give 144 pairs per rule, five game minutes each.

* **Phalanx** has 48 positions with 30 or 36 infantry, four or six
  guns, two ages, cavalry and mixed attacks, optional towers and walls.
* **Approaches** adds 60 positions with different ground, formations
  and reinforcement timing.
* **Charge** uses 36 positions with the actual mixed march orders
  from three campaign battles. The defenders hunt the guns.

The baseline rows agree between runs on every audited field.
Verify every `fort.screen` report against an accepted move for
that gun and destination on that tick. Check the damage and losses
of individual guns against the independent battle score.

| Total across 144 positions | Existing | Anticipate approach | Independent moves |
| --- | ---: | ---: | ---: |
| Positions with different orders | — | 103 | 46 |
| Accepted crossings | 280 | 369 | 339 |
| Guns credited with damage after moving | 217 | 262 | 266 |
| Damage by guns | 703,625 | 690,599 | 711,042 |
| Guns lost | 409 | 408 | 399 |
| Total attackers lost, including guns | 3,323 | 3,369 | 3,293 |
| Mobile defenders killed | 3,236 | 3,221 | 3,234 |
| Towers destroyed | 154 | 153 | 155 |
| Raw military exchange | −16,430 | −21,440 | −12,500 |
| Positions cleared | 106 | 105 | 107 |

A later hit may be an earlier shot already in flight. Multiple hit
records from one impact can include splash damage. Count actual
damage and survivors separately. These scenarios share rosters,
ground and formations, so the totals describe this test suite.

### Why wait for the hit

The alternative at `8597455f66` compared two visible positions of an
enemy melee unit within six tiles. Move when the projected line of
travel came within two tiles of a gun. It saved twelve guns on
Phalanx and cleared two more positions. On Approaches it cost five
guns. On Charge it cost another six and **76 more attackers overall**.
Keep this anticipation rule off. The earlier attempt at
`edd1f8d1d6` looked for the enemy's target ID. Enemy orders are
private and none of its 48 Phalanx positions changed an order.

### Where separate moves helped

| Set | Guns lost | Total losses | Gun damage | Exchange change | Cleared |
| --- | ---: | ---: | ---: | ---: | ---: |
| Phalanx | 168 → 162 | 1,279 → 1,247 | 278,016 → 281,866 | +2,910 | 27 → 27 |
| Approaches | 165 → 163 | 1,447 → 1,445 | 311,539 → 314,442 | +810 | 47 → 48 |
| Charge | 76 → 74 | 597 → 601 | 114,070 → 114,734 | +210 | 32 → 32 |

At `8c7f74301c`, ten positions lost fewer guns and one lost more.
Exchange improved in 22 and fell in 12. Total gun damage rose even
though 25 positions did less and 19 did more. All these medians
were zero. The narrow reason to adopt the change is that individual
guns can take a valid move, with fewer losses in each of the three
sets. This does not establish a higher match win rate.

[Battle pairs](results/classic_pace_paired_guns_cases.csv) ·
[Individual guns](results/classic_pace_paired_guns_units.csv) ·
[Unavailable enemy orders](results/classic_pace_paired_guns_visibility.csv)

The two branches are `early` and `each`. Match by branch, set and
adjacent index. The even row uses the existing orders and the odd
row the trial orders. Each pair has the same initial fingerprint.
Times are milliseconds. The gun table records initial gun IDs,
the first crossing, first and last hit times and death where seen.

## Campaign check

Freeze `3350507905` against `9dd62fbcf9` on 61901–61924. Use both
resource settings, ordinary Classic permissions and Prehistoric
starts. Run the mirror and both seat changes through minute 300.
Count maps equally, including unchanged starts. Report the 150, 210
and 300 minute outcomes. Identify the first different order and the
original column, then check losses, damage, completed buildings and
military exchange two, five and ten minutes later. Separate the
short tactical effect from the later economy and war.

## Decision and campaign pilot

Enable the independent moves. The single-gun return in the rescue
scan dropped valid movement opportunities even when a different
weapon needed cover. The tests show fewer gun losses under each
battle setup and better early survival in campaign fighting.
The [24-map results](#results-across-24-new-maps) below follow
both the gun and its escort.

For a direct comparison use the earlier
[release columns](CLASSIC_RELEASE_COLUMNS.md). Look for full
ten-minute observations starting before minute 133 with at least
two guns and at least two guns lost. Of 106 matching columns on
47 seats, 50 had already crossed behind an escort at least once.
Rank by distinct guns moved, then number of moves, then guns lost.
Take the first eight distinct maps and replay from Prehistoric to
minute 136. This selects a problem on purpose. Do not use the
success rate to estimate the average over maps.

Use `19f2858516` against `3098eb7f38` with the opponent fixed at
`2b8e411853`. The normal paid PGO simulator ran all eight cleanly.
Five changed. On all five the first different tick had an extra
accepted one-gun move. Check unit ID, selection hash and destination.
The column had the same roster at departure in both games.
Count from that decision, including members who later changed
assignments. Track replacements on upgrade.

| Minutes | Gun losses | Total losses | Gun damage | Completed buildings destroyed | Raw exchange |
| --- | ---: | ---: | ---: | ---: | ---: |
| 2 | 12 → 8 | 38 → 37 | 6,096 → 10,464 | 1 → 2 | −1,880 → −255 |
| 5 | 12 → 14 | 44 → 61 | 24,405 → 22,187 | 1 → 5 | −2,350 → −2,760 |
| 10 | 16 → 16 | 70 → 71 | 25,186 → 23,084 | 1 → 6 | −4,460 → −2,660 |

At ten minutes the exchange improved for all five columns, by
260 at the median. Gun damage fell in three, with a median change
of −56. None destroyed a tower. They killed 21 enemy land workers,
down from 28. Three of the five individual guns that received the
first extra move were dead at two minutes, down from four. All five
were dead on both policies by ten minutes. Their own two-minute
damage rose from 1,893 to 2,827.

Over the whole battlefront the attacking side lost five land workers
in the ten-minute windows, down from 26. Other troops were fighting
elsewhere, so keep those totals separate from the original column.
Additional survival at two minutes does not guarantee that the gun
gets home. Look at disengagement once it has crossed the escort.

[Order checks](results/classic_pace_paired_guns_checks.csv) ·
[Crossings](results/classic_pace_paired_guns_moves.csv) ·
[First extra move](results/classic_pace_paired_guns_direct.csv) ·
[Original columns](results/classic_pace_paired_guns_departures.csv) ·
[Buildings](results/classic_pace_paired_guns_buildings.csv) ·
[All units](results/classic_pace_paired_guns_windows.csv)

The `300` follow-up uses the earlier game end or pilot limit.
The `alarm` field in this shared window format records the first
difference in milliseconds. The baseline and trial labels are
`previous` and `current`.

## Results across 24 new maps

The independent moves stay enabled. A second gun got cover sooner
and in two fights it survived the next ten minutes. In thirteen
of the sixteen affected fights it still died. Saving a gun from
the next blow leaves the problem of getting it home.

All 72 games in the [planned comparison](#campaign-check) ran
without a simulation error or drift. The first different command
was a move for a gun in 16 of 48 seats across 14 maps. The other
32 seats count toward the results below.

| Minute | Won / lost / open | Maps ahead / tied / behind |
| ---: | ---: | ---: |
| 150 | 7 / 6 / 35 | 1 / 23 / 0 |
| 210 | 18 / 17 / 13 | 1 / 23 / 0 |
| 300 | 24 / 22 / 2 | 2 / 22 / 0 |

At minute 300 Low went 12–12 and High went 12–10 with two open.
Those two maps alone cannot establish a win rate gain. At the last
common sample, map means improved by 1,988 in raw military exchange,
2,757 in exchange adjusted for the two economies after subtracting
stockpiles, 1,194 in metal income and 2,128 in total receipts less
remaining stocks. Even removing the best map separately for each
measure leaves gains of 1,203, 1,584, 774 and 1,380. The town had
2.25 more workers, 0.71 fewer troops and 5.98 fewer land worker
deaths in combat on average. All seven map medians were zero.

### The first extra move

Check the accepted move, one-unit selection and destination against
the first changed command. The same gun did not make that move in
the control. Track that gun and the whole departing column separately,
following replacements through upgrades. The matched departure lists
contain 470 soldiers including 66 guns. A soldier killed before the
changed order contributes no subsequent damage or death.

| Minutes later | Extra gun dead | Its damage | All guns lost | All gun damage | Soldiers lost | Tower kills against the column | Raw exchange |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 13 → 12 | 2,954 → 2,631 | 35 → 32 | 15,644 → 16,867 | 144 → 137 | 18 → 7 | −5,930 → −5,045 |
| 2 | 14 → 12 | 7,017 → 5,847 | 36 → 33 | 35,247 → 35,324 | 155 → 160 | 23 → 15 | −3,365 → −3,390 |
| 5 | 15 → 13 | 12,768 → 13,255 | 41 → 37 | 79,793 → 85,027 | 180 → 183 | 29 → 16 | 385 → 1,295 |
| 10 | 15 → 13 | 19,181 → 25,038 | 41 → 39 | 143,839 → 161,600 | 197 → 198 | 33 → 20 | 6,925 → 6,440 |

At ten minutes the selected gun dealt more damage in ten fights
and less in five. Removing the biggest improvement leaves a gain
of 3,164 damage. The same test reverses the damage gain for the
whole battery. The columns destroyed 99 completed buildings, up
from 55. Farms explain 31 of the 44 additional buildings. Towers
fell from 17 to 15 and enemy workers killed from 162 to 126.
The broader economic and military gains came later. The immediate
effect was better survival for the guns, with mixed results for
the whole force.

[All games](results/classic_pace_cross_games.csv) ·
[Scores](results/classic_pace_cross_result.csv) ·
[Maps](results/classic_pace_cross_maps.csv) ·
[Open games](results/classic_pace_cross_open.csv) ·
[Effects](results/classic_pace_cross_effect.csv) ·
[Seat changes](results/classic_pace_cross_seats.csv) ·
[Samples](results/classic_pace_cross_samples.csv) ·
[First differences](results/classic_pace_cross_change.csv) ·
[Screen orders](results/classic_pace_cross_moves.csv) ·
[Selected guns](results/classic_pace_cross_guns.csv) ·
[Columns](results/classic_pace_cross_columns.csv) ·
[Building losses](results/classic_pace_cross_buildings.csv) ·
[Matched fights](results/classic_pace_cross_changes.csv)

The fight tables cover both sides of all sixteen comparisons.
Times in the game logs use milliseconds. The changes table uses
minutes after the first extra move. Its last two columns give the
change in the total after omitting the largest and smallest
numerical change respectively.
