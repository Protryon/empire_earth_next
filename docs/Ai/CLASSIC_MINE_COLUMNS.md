# Take a working mine with a siege column

[Game seven](CLASSIC_GAME_7.md) raised two questions. Where should
the next offensive go when the mines are full? Can we deny an
enemy crew access and put our own miners to work there?

## Order

When strategy sends a Bronze through Industrial land column with
at least two siege weapons, it can replace the first territory
objective. Find the metal that takes the longest to collect for the
next age among the eligible sites. Prefer a closer position for a tie.
Require a known enemy Settlement or Town Center by the deposit, no
friendly miners on it, a route, and a destination at most as far
from home as the original order. Leave an attack already aimed
within eight tiles of that deposit alone. Do not divert a response
at home, landing, Wonder mission or aircraft.

After a skirmish let the same column keep closing on that building
while it has a breach weapon. Check the building ID, dispatch
clearance and home defense again. Drop the special instruction
when that condition fails, or when the column arrives or stops
making progress. The existing tactical controller handles actual
fire, movement and retreats. Economic dispatch still decides when
the mine is safe for a crew.

## Before the fresh maps

Six hand-picked starts used the policy at `3e3e92b977` and the
[diagnostic Game 7 opponent](CLASSIC_GAME_7_CHECK.md). Four changed
destination. At 56922 P1 the column gave up on the drop after
47 seconds. We also tested staying on course on three of these
starts. There the six guns destroyed the enemy drop 113 seconds
after departure. In twenty minutes friendly deliveries at that gold
deposit went from 0 to 380 and enemy deliveries from 1,083 to 95.
Of the 380, 228 followed an earlier load by the same worker. The
column lost all 28 members by ten minutes. At 56914 P1 both versions
lost 30 members and the other player still collected 1,083 gold.
These examples distinguish taking the site, preserving an army
and winning the game.

## Registered comparison

Run `f998db3eeb` against `3720e23b8a` on 57401–57424.
Use one prior mirror and each replacement seat, Small Continental,
random civilizations, Medium, balanced, Standard Prehistoric,
alternating pairs of High and Low. Finish at victory or 300 minutes.
Keep the same PGO executable, overlays and logs across the panel.

* Trace the first changed objective and the same column in the
  control. At 5, 10, 20, 30 minutes and the earlier finish, count
  hits within eight tiles of the ore, hits on the chosen building,
  its loss, losses from the original column and nearby enemy losses.
  Distinguish a column's hits from damage by any other unit.
* The main local measure is the change in own credited deliveries minus
  opposing deliveries at that mine after 20 minutes. Report the two
  sides separately, including subsequent loads to check carryover,
  and show how often either side was mining beforehand. Preserve
  incomplete windows and seats where an order never changes.
* Compare workers, metal, spending, army, civilian losses, military
  exchange and its income adjustment at equal time. Report wins,
  losses and caps at 150, 210 and 300 minutes, mean and median
  effects by map and sensitivity to individual maps. Investigate
  short-lived or costly gains along with any durable transfers.

## Let the guns keep up

After the first maps we saw the infantry stop for a fight while the
guns were still closing. The center of the formation could stay put
on the next review. That sometimes cost the column its objective.
A second version keeps the order if the nearest available gun or the
formation as a whole is closer than at any previous review. Losing
the target or guns, a new threat to home and the existing retreat
conditions still interrupt the push.

We compared `4b4c09be2c` with `98a68bff80` on six selected attacks
from the first panel. At twenty minutes, the enemy collected 479
less metal on average across the mines known to either side at
departure. The mean decline was 9.2% of prior deliveries. Friendly
deliveries fell by 10. The net improved in all six cases, mean +469,
median +308. At the specific deposit, one improved, one tied and four
got worse. The original column lost an extra gun per game on average.
These were selected attacks. Tracking other deposits was prompted
by the route at 57410. We need a new test of the wider effect.

## New comparison on 57701–57724

Use `8973094285` against `e14da131e0` with the same settings as the
first comparison. This tests both choosing the nearer metal target
and staying with the guns against the current Classic. It does not
separate the two decisions.

* For both arms keep the original roster, same instant and same set
  of reported sites. Primary measure at twenty minutes is the change
  in own minus enemy metal deliveries on sites where the rival
  delivered in the five minutes before departure. Also show each
  side separately. Look for a lasting change beyond the first load.
* Keep the result at the assigned mine, other previously worked
  sites and all sites separate. Count which sites were hit, towers
  and drop-offs destroyed and casualties on each side. Compare with
  all deposits to detect diversion to other mines. Report army cost,
  income, exchange and home losses alongside damage to enemy income.
* Show the number of seats with no changed objective, and which
  games ended too early for each window. Use all maps for the global
  results at matched time and the same three outcome horizons as the
  first test. Keep the mean, median, uncertainty and extremes.

## What the two comparisons showed

**Keep working on the assault.** Both experiments took more sites
by the end of the game. In the second test, attacking the chosen mine
more persistently still left the typical opponent with more metal
from the sites it had been working. The six encouraging cases above
overstated that effect.

The [first orders](results/classic_pace_mine_columns_objectives.csv)
changed in 28 of 48 seats on 20 maps in the first test and 27 of 48
on 19 maps in the second. There was no change in 20 and 21 seats
respectively. Match the original roster, including the gun count,
before following each alternative at the same clock. These local
comparisons give every affected seat with complete follow-up equal
weight. The whole-game comparison below weights each map equally.

### At the assigned deposit

| Time after launch | First test pairs | Change in net deliveries | Second test pairs | Change in net deliveries |
| --- | ---: | ---: | ---: | ---: |
| 5 minutes | 28 | +5.3 | 27 | +9.1 |
| 10 minutes | 28 | +20.0 | 26 | +39.2 |
| 20 minutes | 27 | +30.9 | 25 | +5.4 |
| 30 minutes | 24 | +3.1 | 23 | +20.7 |
| Common finish | 28 | −223.9 | 27 | −198.0 |

57402 P1 had 13.6 minutes, 57721 P2 had 15.9 and 57722 P1 had
8.6. The [windows](results/classic_pace_mine_columns_windows.csv)
use 300 for the common finish, which varies with the game. The
finish includes further attacks and counterattacks. It measures
how much metal the whole town obtained from the site over that time.

In the first test, the planned 20-minute measure improved by 30.9
on average with a median change of zero. Nine were higher, six tied
and twelve lower. Our deliveries rose 24.1 and the opponent's fell
6.8 on average. The opponent had delivered from 24 of the 27 sites
in the previous five minutes, our side from none. Counting only
subsequent loads reduced the net gain to 11.8. Weighting the 20
affected maps equally gives +25.2 on all loads. Leaving out a
single map gives +10.7 to +36.0.

The same measure in the second test had a median change of zero,
with 11 higher, four tied and ten lower. Our deliveries rose 25.2
and the opponent's rose 19.9. The opponent had delivered from 23 of
25 sites, our side from none. Counting subsequent loads gives +5.7.

### At all previously worked deposits

The primary measure for the second test covers metal sites with a
rival delivery in the five minutes before launch, held fixed across
both games. The [mine table](results/classic_pace_mine_columns_sites.csv)
includes quiet sites too. See [subtotals](results/classic_pace_mine_columns_metal.csv)
for each player and sets of deposits. Higher net means the change in
our deliveries exceeds the change in the other player's.

| Second test, 20 minutes | Mean change | Median change | Higher / lower |
| --- | ---: | ---: | ---: |
| Our deliveries at rival's working mines | +26.4 | 0 | 2 / 2 |
| Rival deliveries there | −7.5 | +76 | 14 / 11 |
| Net there | +33.9 | −76 | 11 / 14 |
| Net there after excluding first loads | +37.8 | −114 | 10 / 15 |
| Net across all reported metal sites | +22.7 | −140 | 7 / 18 |

Weight each of the 17 maps with complete follow-up equally and the
mean at previously worked sites falls to +5.8 with a median of −61.
Removing one map gives a mean between −54.5 and +47.7. Across the
same interval in the first test this exploratory measure changed by
−39.2 on average, with median zero. The [delivery reader](../../tools/classic_ai/mine_deliveries.py)
credits orders with a recorded deposit of the right kind. A first
load can include material carried before the order.

### Fighting near the mine

These totals compare reference and replacement across 27 and 25
complete twenty-minute intervals. A hit near the mine means at most
eight tiles away. A building kill requires a lethal hit on the same
tick. The [battle reader](../../tools/classic_ai/mine_columns.py)
assigns tower and storage kills once across the known deposits and
excludes unfinished buildings from those two counts. A nearby enemy
casualty can come from any friendly unit.

| Measure | First test | Second test |
| --- | ---: | ---: |
| Columns scoring a hit near the assigned mine | 20 → 21 | 16 → 21 |
| Columns hitting the assigned building | 10 → 14 | 7 → 6 |
| Columns finishing that building | 4 → 4 | 3 → 5 |
| Completed towers destroyed near any mine by the column | 67 → 75 | 39 → 38 |
| Completed drop sites destroyed there by the column | 21 → 21 | 10 → 17 |
| Nearby enemy military deaths at the assigned mine | 567 → 610 | 341 → 453 |
| Nearby enemy citizen deaths at the assigned mine | 418 → 454 | 223 → 251 |
| Deaths among original formation | 663 → 664 | 599 → 644 |
| Of these, guns lost | 60 → 59 | 41 → 49 |
| Formations losing every original member | 15 → 17 | 11 → 13 |
| Standard price of original members lost | 65,315 → 64,805 | 56,970 → 62,955 |

[Changes of crew](results/classic_pace_mine_columns_staff.csv) require
a new crew of at least three, the old crew down to one or fewer and
at least 90 seconds of confirming reports. In the second test two
assigned sites changed to our workers in the reference games and
three in the replacements within 20 minutes. One was lost again.
Only one and three sites respectively had any friendly delivery.
By common finish six and eight had changed hands in our favor. In
the first test the corresponding counts were five and seven at
20 minutes and eleven and thirteen by common finish.

The two sides on 57710 illustrate the variation. P1 improved the
net on working mines by 1,824, the largest gain. Its 30-member
column lost 28 members including both guns. It destroyed the target,
brought in 646 metal there and held the opponent to 57 instead of
1,026. The loss became an unfinished game. P2 had the largest decline
on working mines, −881. Both armies sent by P2 finished the assigned
building, but our deliveries at that mine fell from 240 to 75.

### All games

| Test and minute | Reference wins / losses / open | New wins / losses / open | Maps better / tied / worse |
| --- | ---: | ---: | ---: |
| First, 150 | 6 / 6 / 36 | 7 / 6 / 35 | 2 / 21 / 1 |
| First, 210 | 20 / 20 / 8 | 19 / 17 / 12 | 2 / 22 / 0 |
| First, 300 | 22 / 22 / 4 | 22 / 19 / 7 | 2 / 22 / 0 |
| Second, 150 | 5 / 5 / 38 | 7 / 5 / 36 | 2 / 22 / 0 |
| Second, 210 | 18 / 18 / 12 | 17 / 17 / 14 | 1 / 22 / 1 |
| Second, 300 | 20 / 20 / 8 | 22 / 20 / 6 | 2 / 22 / 0 |

The two final score changes averaged +0.063 and +0.042, with
median zero in both. Each relied on two positive maps. The paired
bootstrap intervals extend from zero to +0.167 and +0.104. Treat
the outcome gains as uncertain. In the second comparison 57706 P1
went from the limit to a loss and P2 from the limit to a win. The
two changes cancel in the map score.

| Equal-time effect | First mean / median | Second mean / median |
| --- | ---: | ---: |
| Workers | +4.0 / 0 | +4.9 / 0 |
| Army | +2.2 / +0.5 | −1.2 / 0 |
| Citizens killed in combat | −5.8 / 0 | +2.5 / 0 |
| Gold and iron delivered | −138 / +119 | +123 / 0 |
| Deposits less stores | −476 / 0 | +1,323 / +106 |
| Military exchange at cost | +1,363 / 0 | −245 / 0 |
| Exchange adjusted for usable income | +1,188 / +16 | +730 / 0 |

See the [games](results/classic_pace_mine_columns_games.csv),
[paired samples](results/classic_pace_mine_columns_effects.csv),
[jobs of citizens killed](results/classic_pace_mine_columns_losses.csv),
[outcomes](results/classic_pace_mine_columns_outcomes.csv)
and [map statistics](results/classic_pace_mine_columns_summary.csv).
The variant names are `redirect` and `pursue` in test order.
