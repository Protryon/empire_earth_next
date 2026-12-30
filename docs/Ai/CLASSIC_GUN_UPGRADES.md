# Pay for the muskets before saving for the next age

## The wait under fire

The [gun infantry policy](CLASSIC_GUN_ORDERS.md) picks the newest
available line. In the [training comparison](CLASSIC_TRAINING_FORECAST.md)
on 54009, the second player correctly chose Arquebusiers in
Renaissance but kept them through all of Imperial. It got to
Imperial at 160.68 minutes and to Industrial at 192.20. It paid
for the Musketeer upgrade at 192.73. The enemy reached Imperial
at 135.6 and Industrial at 172.6.

The game data price is 70 food and 70 iron. At the start of
Imperial the player had 25 units ready for conversion and only 29
iron. By minute 171 it had 227 iron, two available barracks and
18 units to convert. The AI was holding iron for Industrial. It
continued paying to train older troops when defense needed them.

## Proposed purchase

At `bc5164b452` the [purchase planner](../../data/ai/classic_lua/purchasing.lua)
can spend food and iron held for the next age on an upgrade to
Musketeers or Grenadiers during Imperial and Industrial. Require a
unit currently on the map of a class that the research converts.
Keep the normal land economy, line priorities, price and producer
checks. The order still needs a successful engine receipt. An
empty treasury, higher priority purchase, missing prerequisite or
busy building can still delay it. The [tests](../../tools/classic_ai/line_upgrade_tests.lua)
include a refused purchase, a one-iron shortfall, a queued upgrade,
a higher priority farm purchase and an empty line.

## Comparison

Use the five selected seats with a wait over five minutes from the
54001–54024 comparison to check the immediate mechanism. Test the
effect of protecting the price during a home alert separately. Keep
the selected games out of the fresh results.

For the fresh test, compare with `489539aa51` on 54301–54324
using the [release protocol](CLASSIC_ROLL_PROTOCOL.md). Use the
same frozen PGO executable and data for a control mirror and both
individual seat substitutions. Start in Prehistoric, Small
Continental, Medium, Standard, random civilizations, 600 population
per player, twelve Low and twelve High starts. Stop at a result
or 300 minutes. Keep unresolved games in the denominator.

Check the common command prefix and the first payment. Count paid
upgrades, training and losses of the older infantry, military strength,
exchange, combat deaths of citizens and progress to the next age.
Separate the time to order the upgrade from the time to train the
new class. Count an age that ends without an order separately. For
the five-minute check require that the player spends at least five
minutes in the age under observation. Report results on all maps
alongside the smaller number where an order actually changed.

## When home is under attack

Run the same two seats again with the short hold enabled during
home alerts. Use identical controls on 54301–54324, reusing verified
mirror games. The comparisons share maps, so count them once. This
is a second option on the original panel, after seeing the first
seven maps for the option that only releases the age reserve.

For a conversion of fielded gun infantry, keep the price against
other purchases for up to 90 seconds from the first qualifying
shortfall. Keep the existing income estimate and require a finished
producer. Let the hold expire even if income dries up. Leave tower
and farm priorities alone. During an alert the first change can be
an order the buyer delays, before it pays for the upgrade. Check the
actual conversion and training records separately from the name of
the preferred class.

## Development games

Of 24 [Imperial and 18 Industrial entries](results/classic_pace_musket_opening.csv)
observed for at least five minutes, four and two respectively still
lacked a payment after five minutes. They span five seats. During
these six waits the player trained 391 units of the older classes
and lost 334, including veterans. Count each wait up to the earlier
of the payment, next age or end. In a [trace of four seats](results/classic_pace_musket_reviews.csv)
the price was repeatedly available with a producer idle, a convertible
line in the field and iron protected for the next age. The trace
itself changed no commands.

Releasing the reserve changed [four of the five selected seats](results/classic_pace_musket_selected.csv).
The table follows the first affected upgrade, including payments
after the next advance. A blank means no payment before the game
ended. Times are game minutes from the start.

| Map and seat | Upgrade | Previous | Release | Also hold in an alarm |
| --- | --- | ---: | ---: | ---: |
| 54005 second | Musketeer | 233.0 | 187.9 | 186.4 |
| 54009 second | Musketeer | 192.7 | 166.0 | 161.1 |
| 54013 second | Musketeer | 239.4 | 215.7 | 215.7 |
| 54014 second | Grenadier | | 264.6 | 251.7 |

In the [four affected waits](results/classic_pace_musket_selected_receipts.csv),
the older lines accounted for 303 trained and 265 lost before,
101 and 15 on release alone, 28 and five with the short hold.
Shortening the interval itself reduces both counts. On 54009 the
first observed conversion of a soldier in an army group moved from
194.19 to 167.00 to 162.38. Industrial moved from 192.20 to 215.60
to 194.87. An unfinished game became a loss on release alone, then
was unfinished with the hold.

The [direct comparison](results/classic_pace_musket_separate.csv)
on those four seats changed three. Keep the actual [research and
training times](results/classic_pace_musket_selected_ages.csv)
separate. The preferred class can update without a new training
order and group swaps only cover soldiers in a recorded group. See
the [short follow-up](results/classic_pace_musket_selected_follow.csv)
for the first effects.

## The 24 comparison maps

**Keep both the release and the short hold.** The
[replays](results/classic_pace_musket_games.csv) used one shared
mirror per map. The [common-clock age histories](results/classic_pace_musket_ages.csv)
give a five-minute payment rate of 31/36 under the old rule, 33/35
with release alone and 36/37 with the hold. The numbers of observed
ages differ because later ages are affected by earlier purchases.

| Rule | Different seats | Wins | Losses | Still playing at 300 | Mean map margin |
| --- | ---: | ---: | ---: | ---: | ---: |
| Before | | 21 | 21 | 6 | 0 |
| Release | 3 | 21 | 20 | 7 | +0.021 |
| Release and hold | 9 | 21 | 19 | 8 | +0.042 |

With the hold, losses on 54301, 54310 and 54322 remained open.
On 54315 the second seat went from open to a loss at 299.14.
There was no change in the 150 or 210 minute results. The
[map intervals and counts](results/classic_pace_musket_outcomes.csv)
include all 24 maps. Three improved, one declined and 20 tied.
The median was zero and the bootstrap interval was −0.042 to
+0.125. These experiments support the purchase decision. They
give little precision about the effect on wins.

### Following the first change

The [receipts](results/classic_pace_musket_receipts.csv) follow
the first upgrade whose purchase or protection changed play. With
release alone the first change was an actual payment in all three
games. With the hold the first change was a different purchase
decision in all nine. Use the subsequent receipt to establish that
the research was paid for. Follow the targeted age to the next age
or game end in each run, counting the wait up to the earlier of
that cutoff or the receipt.

* With release alone the older lines supplied 43 trainees instead
  of 72 and lost 48 soldiers instead of 92 during those waits.
* With the hold all nine payments came earlier, including one
  upgrade previously missed. The median wait went from 3.17 minutes
  to 0.18, the mean from 5.09 to 0.39. Older class training went
  from 147 to four and deaths from 79 to eight. The first recorded
  group conversion came earlier in all five pairs with both events.
  On 54310 the first conversion appeared at minute 179.3 and the
  first new trainee at 179.5. Neither was recorded in the control.

The [first ten minutes](results/classic_pace_musket_follow.csv)
after protecting the price cost 13.9 troops on average, median seven.
At twenty minutes eight pairs remained observable. They had 5.5
fewer troops on average but higher strength in five and better
military exchange in six, mean +2,171 and median +733. The seven
pairs observable at forty minutes had 11.4 more troops on average,
median six. Each window has its own survivors.

Across all [48 seat comparisons](results/classic_pace_musket_effects.csv)
the hold increased workers by 4.9%, army count by 2.9%, strength
by 0.6%, metal by 1.5% and production after stock changes by 0.8%.
On-map citizen combat deaths declined by 1.7%. The [map means](results/classic_pace_musket_summary.csv)
rose by 83 in raw military exchange and 315 after adjustment for
relative production less retained stock. Medians were zero. The
same average hides opposite results on 54308. The first seat lost
8,740 in raw exchange while the second gained 22,290. Do not
project the short purchase window onto every late battle.
