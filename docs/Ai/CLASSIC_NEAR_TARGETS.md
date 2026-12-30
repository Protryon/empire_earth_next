# When the nearer attack is already underway

## Hypothesis recorded before 55601–55624

In the 55301–55324 comparison, a group that stayed on course sometimes
kept going toward a distant building when a much nearer enemy was now
known. The ten minute exchange improved in eight of ten paired first
decisions where staying on course meant the shorter trip. It worsened
in fifteen of twenty where the trip was at least as long. We found this
split **after** looking at the results.

Test `eff3196c5f` against `925fb8e73b` on 24 new maps. After a skirmish
keep an attack on a known objective only when switching would reverse
the last move between the same two regions **and** the resumed destination
is strictly closer to the group's center. Use straight line distance.
Keep the normal choices if the army is stalled, the objective is paused,
home is threatened or a different task now takes priority.

Record a mirror and both changes of seat from Prehistoric through minute
300. Check for differences before the intervention. Confirm that the
first changed objective really is nearer, that the unmodified army had
the same departing roster and that it would have switched at that instant.

The key local comparison follows those same soldiers for ten minutes
from the decision. Count casualties, raw exchange, lost guns, buildings
and towers destroyed and enemy citizens killed. Also look after two and
five minutes. Check whether the whole force is still contributing by
comparing **all** departures over identical horizons. Record rapid
changes of direction and returns in the issued orders separately.

Compare finishes at 150, 210 and 300. For surviving army, workers,
citizen deaths, raw and production adjusted exchange, resource deposits
and spending, use the last common sample in each pair. Include unaltered
seats. Average the changes from both seats before computing means and
medians across maps. Report sensitivity to the highest and lowest map.

## Decision

Make the narrower choice the default for regular land attacks in the
Standard Prehistoric opening. It cuts rapid reversals in half and
improves the first fight over ten minutes. Treat it as a fix to the
way the group moves. The full game results leave considerable
uncertainty about how often it helps the town win.

[After a skirmish](../../data/ai/classic_lua/army.lua) a moving group
can decline a switch back to its preceding destination. The current
objective must be closer, still have a remembered enemy building within
four tiles and remain outside arrival distance. On the next such
decision the group has to have gained ground. A pause on the objective,
an alarm at home or a new assignment takes precedence. The
[tests](../../tools/classic_ai/march_tests.lua) include a tie, a
shorter alternative, a cleared site and lack of progress.

### At the first decision

The [checks](results/classic_pace_near_checks.csv) matched the same
departure time and original soldiers in all 35 changed seats on 23 maps.
In every case the old policy switched to a more distant goal at the
same instant. No order changed earlier. The first different unit order
followed in the same tick 24 times. In two cases the first different
unit order took over ten minutes. Retain those observations. One pair,
55613 seat two, lacked ten minutes before the common cutoff.

[Follow the departing soldiers](results/classic_pace_near_first.csv)
even if they receive new tasks. The counts below sum the paired
observations before and after. Gun casualties are included in the
soldier count. Exchange is the cost of enemy troops killed less the
cost of our own losses.

| Minutes | Pairs | Friendly deaths | Killed by towers | Guns lost | Exchange | Enemy citizens killed | Buildings taken | Towers taken |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 | 35 | 100 → 111 | 23 → 18 | 5 → 6 | 4,075 → 4,660 | 84 → 96 | 58 → 52 | 8 → 8 |
| 5 | 35 | 385 → 362 | 99 → 67 | 25 → 30 | 10,540 → 8,785 | 260 → 267 | 162 → 166 | 23 → 22 |
| 10 | 34 | 760 → 676 | 182 → 98 | 63 → 52 | 5,505 → 14,735 | 460 → 517 | 286 → 288 | 49 → 55 |

Ten minute exchange improved in 18 pairs, tied in four and fell in 12.
The median gain per pair was 180. The total gain of 9,230 is still
4,710 without its best map. Almost all the gain in enemy citizens killed
came from one map. Losses to towers fell on 12 of the 22 contributing
maps and rose on five. They still fell by 64 without the best map.

### All columns

Count [mission 2 territory and location orders](results/classic_pace_near_turns.csv)
over the same duration in each seat. A rapid switch moves the objective
at least 12 tiles within 15 seconds. A rapid reversal also goes back
to the exact goal before the last one.

| Measure | Old | Nearer |
| --- | ---: | ---: |
| Groups receiving an order | 161 | 159 |
| Destination orders | 1,042 | 747 |
| Rapid switches | 248 | 131 |
| Soldiers receiving those switches, counting repeats | 6,293 | 3,531 |
| Rapid reversals | 213 | 107 |

Reversals fell on 16 maps, tied on five and rose on three. The drop
is still 89 after omitting the largest improvement. On 55623 seat one
there were still 34 reversals, down from 44. Examine the remaining
turns on that map before extending the rule.

The [departure counts](results/classic_pace_near_departures.csv) give
a harder comparison. Regular armies marched 155 → 156 times. Among
146 → 148 departures with ten minutes to observe, there were
4,385 → 4,464 soldier appearances. Deaths rose from 2,240 to 2,366,
including 142 → 156 guns. Losses to towers fell from 561 to 493.
The groups killed 1,820 → 1,903 enemy workers and took 157 → 189 towers.
Exchange fell from 28,585 to 26,600. These include different groups
assembled later, including missions with no change of direction.

### Whole games

All [72 games](results/classic_pace_near_games.csv) ran from
Prehistoric. Against the old version the new seats had ten wins and
ten losses at 150, 14 each at 210 and 21 wins, 19 losses and eight
open at 300. [By map](results/classic_pace_near_outcomes.csv) four
improved, 18 tied and two fell. The interval on the finish margin
includes zero.

[Seat pairs](results/classic_pace_near_effects.csv) use equal time
for the economic and military measures. [Changes by map](results/classic_pace_near_summary.csv)
average both seats before taking the means and medians. Each of the
last two columns omits one map for the indicated measure.

| Change | Mean | Median | Omit lowest | Omit highest |
| --- | ---: | ---: | ---: | ---: |
| Workers | +1.3 | −0.5 | +4.8 | −1.3 |
| Army | +0.9 | +2.2 | +3.7 | −2.1 |
| Citizen deaths | −9.0 | 0 | −3.5 | −14.0 |
| Military exchange | −33 | 0 | +1,286 | −737 |
| Exchange adjusted for income less stock growth | +159 | −41 | +1,150 | −663 |
| Metal delivered | +446 | −42 | +827 | −141 |
| Food delivered | +681 | +5 | +1,850 | −457 |
| Resources used | −901 | −29 | −286 | −2,012 |

[Citizen deaths by job](results/classic_pace_near_jobs.csv) totaled
9,366 → 8,932. [Deaths within 16 tiles of home](results/classic_pace_near_home.csv)
fell from 4,050 to 3,666. The subset following either version's
departures within ten minutes fell from 354 to 196 near home.
These descriptive totals include differences in later spending and
battle choices. The trial predates the second tower at worked mines.
