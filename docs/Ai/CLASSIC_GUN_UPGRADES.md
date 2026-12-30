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
