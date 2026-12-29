# Iron, settlement crews and replacements under paid rules

These are diagnostic tests. They reuse maps and do not change defaults.
The [release comparison](CLASSIC_PRIMARY_UPGRADES.md) describes the two
military policies and the end times on 53201–53224 and 53301–53308.

## Room at the mines

In [the current seats of those 32 maps](results/classic_pace_paid_iron_sites.csv),
a typical report had fewer than one open iron job. The table weights
each report equally, so a long age contributes more observations. The
file contains sums by seat and age. Divide by the number of reports
to recover a mean.

| Age | Reports | Seats | Known sites | Orders | Full sites | Open jobs | Unguarded sites | Enemy sites |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Copper | 2,886 | 64 | 5.03 | 16.39 | 2.50 | 0.60 | 0.08 | 1.72 |
| Bronze | 2,909 | 62 | 5.40 | 16.82 | 2.67 | 0.21 | 0.09 | 2.33 |

No sites were omitted from these reports. An order can include a worker
still walking. A full site can still have a poor return trip. Very few
known sites were open to a new crew simply by adding a guard. The test
of sending a nearby builder to cover iron between 40 and 56 tiles out
(`729f05da83`) never activated on eight development starts or the Game 6
start. Test travel time, discovery, and taking defended iron separately.

## Paying for a Town Center

In [four three-player games](results/classic_pace_paid_promotions.csv)
Blue used a random preset civilization on 52401, 52403, 52405 and 52407.
The population limit was 400. All three policies ran on the same earlier
paid simulator with automatic garrison filling disabled for Blue.

| Policy | Iron by 90 | Iron by 150 | Citizens killed by 150 | Garrison arrivals by 90 | By 150 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Previous | 28,121 | 72,106 | 380 | 46 | 205 |
| Promote sooner | 28,217 | 67,067 | 539 | 174 | 257 |
| Hire replacements first | 29,913 | 67,956 | 441 | 90 | 205 |

All entries are totals. Count an arrival when an accepted garrison
order at or after minute 60 for that citizen preceded their removal
from the map. This includes other garrisons. It cannot establish how
many settlements became Town Centers. At 150 minutes, 61, 59 and 60 of
those citizens respectively had deposited something within two minutes
before their first such order. Hiring five workers first (`797238f155`)
helped early iron on all four maps. The gain disappeared by 150 minutes.
On 52401 the same pair received 31 orders to the same destination.
Check arrival, repeated dispatch and replacement staffing at each mine
before committing more workers to promotion.

## Replacing soldiers and sending cutters back

[Checking for replacements every second](results/classic_pace_refill_paid.csv)
instead of every five seconds during home alarms (`51ccc19b01`) increased
soldier spending 7.6% across 16 changed seats on 53301–53308. Compare
against the paid primary upgrade at the same time in each game.
The army was 14.0% smaller. Civilian losses fell 31.5% in total, with
zero median change and more deaths in seven seats, fewer in six. Raw
military exchange fell by 4,670 on average and 948 at the median.
Adjusted for production after stock growth, it fell by 3,685 and 3,066.
The score moved from 7 wins, 5 losses and 4 open to 6, 4 and 6.
Keep the five-second check. Look at available buildings, threats and
unit survival when a force disappears.

[The woodcutter audit](results/classic_pace_paid_wood.csv) starts from
enemy kills through each matched cutoff in the two release panels.
Of 3,804 cutters lost on the new policy, 882 had never delivered wood.
For 333 the latest distinct tree assignment came after another cutter
died within eight tiles of their own death site in the preceding two
minutes. Of those, 323 made no further delivery. The earlier policy had
3,786 losses, 818 without a delivery, 322 assigned after a nearby loss
and 314 without a subsequent delivery. This sample has no survivors
and cannot estimate the probability of dying after reassignment.

On 53307, first seat, 111 cutters died between minutes 180 and 210.
Only four fit that reassignment pattern. At minute 180 the armies were
4 against 159. A rule about where to send the next cutter could help
individual workers. The collapse of the defending army needs a separate
test.
