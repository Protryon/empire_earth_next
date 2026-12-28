# Budget for a line of foot archers

[The counter table](CLASSIC_SPEAR_SUPPORT.md) points to archers
against several common melee attackers. A mixed spear and bow line
can handle more than one kind of opponent. [Waiting for the enemy](CLASSIC_BOW_SCREEN.md)
often leaves too little time to train a screen.

From Bronze through Middle Ages, [Classic purchasing](../../data/ai/classic_lua/purchasing.lua)
now adds a fourth standing role once the army has eight soldiers and
a producer for the latest available foot bow. Each of four batches
can devote two infantry places to bows. All roles draw from one
six-minute income budget. With ample income and a large population
limit the Bronze goal becomes 16 foot soldiers, eight melee riders,
four guns and eight archers. The other demands on the army still
matter. These are replacement targets, never a cap on attack forces.

The replacement order tracks living and paid archers of family 29
separately while the role is available. The first twelve close guards
take priority in that order. During an alarm the standing order tries
a bow first. It can fall through to another role if the range is
busy or the bow too expensive. At Renaissance existing foot archers
count toward the line again. The regular orders switch to
[gun infantry](CLASSIC_GUN_ORDERS.md). Attack planning still has
its [explicit counter choices](CLASSIC_COUNTER_SLOTS.md).

## Three ways to pay

Use the two panels in [the first bow study](CLASSIC_BOW_PRIORITY.md).
Each trial faced the same opponent and used the same seat as its
control on each of 32 starts. Each changed 19 games. In the original
games Classic won 11, lost 12 and ran out of time in nine.

| Rule | Wins / losses / limits | Workers | Civilian combat deaths | Raw exchange | Income-adjusted exchange less stored wood | Lead excluding wood |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| [Use the rider role](results/classic_bow_priority.csv) | 10 / 14 / 8 | +1.9 | −1.8 | −167 | −946 | −631 |
| [Try the bow first](results/classic_bow_option.csv) | 10 / 12 / 10 | +1.2 | −7.0 | +1,133 | +919 | +2,116 |
| [Separate role](results/classic_bow_quota.csv) | 12 / 11 / 9 | +12.7 | −8.5 | +1,860 | +1,557 | +2,858 |

These are means of paired differences at the last common sample.
All five medians are zero in each row. The separate role raised the
margin excluding wood in 13 games and lowered it in six. The mean
was +1,347 after dropping its biggest gain. In the 19 changed games,
the median margin gain was 13,148, median exchange gain 2,370 and
median worker gain 19. A loss on 3921 seat two became a timeout.
A timeout on 3923 seat two became a win. One constraint on the
interpretation is that the fresh panel alone averaged −1,150 on the
margin excluding wood despite six gains and three setbacks.

The [fall-through option](results/classic_bow_option_orders.csv)
first changed a payment to a bow on all 19 starts. It improved
aggregate military exchange by 7,340 in the [first ten minutes](results/classic_bow_option_windows.csv).
With a [separate role](results/classic_bow_quota_orders.csv) only
two first differences bought a bow. Seventeen involved the timing
of cavalry or Phalanx production. In the [first ten minutes](results/classic_bow_quota_windows.csv)
exchange fell 7,425 in total while civilian deaths fell by 22.
By twenty minutes exchange had improved 9,760 and civilian deaths
were down by 40.

## What did buying a bow itself change?

Keep exactly the same four goals, but skip payment when the
fourth slot comes up. The [11 comparisons](results/classic_bow_held.csv)
use six games from the pilot and five additional seat choices
including all three large economic setbacks on the fresh panel.
The only difference in the rule is permission to buy the bow.
Each [first changed payment](results/classic_bow_held_orders.csv)
did buy an archer.

Nine towns had more workers left and two had fewer. The mean
increase was 23.5 and the median was 34. The margin excluding
wood rose by 8,024 on average, median 13,704. Military exchange
fell 514 on average, median −930. After adjusting for income and
discounting stored wood, exchange rose 1,420, median 1,515.
The distinction between keeping the economy alive and winning an
individual fight matters here.

In the [first ten minutes](results/classic_bow_held_windows.csv)
civilian deaths rose from 117 to 133. At twenty minutes they fell
from 390 to 337, military exchange improved 10,930, and archers
recorded 86 military kills versus 27. These are selected positions
and the later commands diverge. Do not add them to the original
32 as independent observations.

## Reproduce

Use the [two Prehistoric schedules](CLASSIC_RELIEF_POSTS.md) and
control `7fff29b408`. Apply [bowfirst](../../tools/classic_ai/pilots/campaign/bowfirst.patch)
and [bowquota](../../tools/classic_ai/pilots/campaign/bowquota.patch)
separately. The second panel uses the label `quotaswap` for the
same fourth role. Apply [quotahold](../../tools/classic_ai/pilots/campaign/quotahold.patch)
on top of `bowquota` for the control in the last comparison. Read
each map and seat from the corresponding score file. Give the runs
directory, output file and paired scores to
[bow_windows](../../tools/classic_ai/pilots/recovery/bow_windows.py)
and [defense_reach](../../tools/classic_ai/pilots/recovery/defense_reach.py).
The integrated version logs the fourth count and goal and also uses
[the new age check](CLASSIC_LAST_ORDER.md) for the first three roles.

## Combined release check

Use the same control and opponents for all [32 starts](results/classic_bow_line_combined.csv).
The tested rules combine the standing bow line, [the age check](CLASSIC_LAST_ORDER.md)
and [the lethal ship check](CLASSIC_SHORE_WATCH.md). Results moved
from **11 wins, 12 losses, 9 timeouts** to **12 wins, 11 losses,
9 timeouts**. Both changes came in the second seat. On 3921 the
town survived to the time limit. On 3923 it finished a win before
the time limit.

| Matched sample, change per game | Mean across 32 | Median across 20 changed | Higher / same / lower across 32 |
| --- | ---: | ---: | ---: |
| Workers | +14.0 | +6 | 15 / 12 / 5 |
| Army | +4.8 | 0 | 8 / 15 / 9 |
| Civilian combat deaths on land | −5.8 | −1 | 9 / 12 / 11 |
| Military exchange | +2,176 | +3,270 | 14 / 12 / 6 |
| Exchange adjusted for income less stored wood | +2,003 | +4,000 | 14 / 12 / 6 |
| Deposits less losses, lead excluding wood | +3,357 | +9,657 | 13 / 12 / 7 |

All six medians across 32 were zero. Own non-wood deposits rose
by only 51 on average and the opponent's fell by 869. The rest of
the margin comes from the cost of lost units. Removing the largest
gain for each metric still leaves +1,862 in net lead excluding wood
and +1,861 in military exchange on average.

From the [first different order or tick](results/classic_bow_line_windows.csv),
ten minutes of play cost 180 civilian deaths against 218.
Military exchange fell by 6,970 in total. At twenty minutes deaths
were down from 502 to 452 and exchange had improved by 5,705.
Enemy civilian deaths also fell from 165 to 102. Check offensive
pressure separately. Across the [remaining matched time](results/classic_bow_line_guns.csv)
51 of 79 departures had a gun, versus 53 of 76. Orders for guns
fell from 209 to 161. Confirmed artillery hits on fortifications
rose from 453 to 494. All attackers together destroyed 68 completed
towers versus 40. These are totals on diverging paths.

Use the same schedules above with production Lua through
`1933a43cd4`. The frozen harness uses an equivalent expression for
town pressure. Replaying 3875, 3886, 3877, 3923 seat one, 3927
seat one and 3925 seat two with the production expression matched
every tick. For the gun report pass the runs directory, output CSV
and paired panel to [artillery_supply](../../tools/classic_ai/pilots/recovery/artillery_supply.py).
It uses the same intervention clock as the pressure report and
excludes incomplete windows.
