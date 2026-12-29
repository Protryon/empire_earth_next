# Pay for Irrigation at the first granary

## Decision and test plan

Irrigation is a standing order. Classic used to put it ahead of ordinary
training only at twelve staffed fields, and only in peacetime. A farmer
who starts work on the first plot can already use the bonus. Keep the
standing order. Check the payment and the timing directly. If another
policy pays for the speed with a serious loss elsewhere, revise the
savings or staffing policy and retain the purchase.

Compare `49da63bca0` with `606a379cee`, the [paid release](CLASSIC_PAID_UPGRADES.md).
Both use the same simulator, game data, script library and permissions.
The earlier free conversions are outside this comparison. Additional
mining and university priorities stay out of this change. Freeze before
opening maps 53401–53424. Use Small Continental, Standard starts from
Prehistoric, 600 population per player, random civilizations, twelve Low
and twelve High. Play the previous policy against itself, then replace
each seat separately against the same opponent. Keep both seats and
every map, including early losses and games without a granary. Check
the starting state, shared orders and checksums through the last sample
before the first different order. The map is the sampling unit.

* Compare accepted Irrigation orders by five minutes after Copper.
  Separate towns that never reach Copper or have a shorter observation
  window. Verify receipts, the time from the first ready granary and
  the quoted price. Report missed orders and refusals.
* Check food deliveries and worker survival at minutes 90 and 120.
  In particular the hold could delay hiring or keep new fields idle.
  Check progress through ages, iron, actual spending, unspent wood,
  army size and strength, and both raw and economy-adjusted military
  exchange at matched game times. Report reductions even if more
  food came in.
* Compare outcomes at 150, 210 and 300 minutes. Keep each timeout
  open. Report mean and median effects, direction counts, weakest
  quarter, resampling interval, sign test and the range omitting one
  map at a time. Separate evidence of a better opening from any
  claim about wins.

The short development tests use 53101–53116 with alternating changed
seats and a 120-minute cap. The restricted three-player checks use
52401–52408 and the [Game 6 start](CLASSIC_GAME_6_REMATCH.md).
Those checks do not contribute to the 24-map result.

## Rule

[Purchasing](../../data/ai/classic_lua/purchasing.lua) checks for
Irrigation before routine orders on each pass, even with no farmers,
a home alert or another age planned. It uses the player's actual
technology, producer, price and queue. It retries after a refusal or
loss of the producer. Only completed research ends the check.

During a Standard land opening, after paying for Copper, allow up
to three minutes to save the cost of a granary plus Irrigation.
Release the building cost when construction begins. A foundation can
protect the technology budget for up to 90 seconds. At a ready granary,
protect enough for the purchase, except for worker recovery below twelve
land citizens and the cost of starting farms. The simulator charges
for [the first work on a new plot](../../crates/ee_sim/src/units/goals/build.rs).
If the town has the food and lacks the wood, give research up to 90
seconds before sending builders to start more fields. Keep working
completed fields and plots already underway.

See the [first granary tests](../../tools/classic_ai/irrigation_tests.lua)
and the [log reader](../../tools/classic_ai/upgrade_orders.py).
`irrigation.ready` records the stock and price. The reader matches
`irrigation.paid` to an accepted order for the same seat, technology and
millisecond. A zero `irrigation_wait_ms` means the first opportunity.
An empty column means the order had no such notice.

## Competing budgets

On the Game 6 start two reservations could each keep the other from
spending. With the university fund active at Copper, the construction
queue could reject the first granary even though it had enough wood.
[The regression case](../../tools/classic_ai/irrigation_tests.lua)
holds 140 wood and asks for a 100-wood granary. Let that building use
the fund set aside for it. Keep saving for the university afterwards.

Check the corrected code at `e1133327cd` against the same paid release
on eight additional maps, 53501–53508, under the same protocol. Report
separately. Check time from Copper to the start of the granary as well
as time to pay for Irrigation once it is ready. An earlier granary may
delay the university and Bronze. The original 24 maps remain a test of
the first version.
