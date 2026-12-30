# Paying for a cannon before the army marches

The [earlier battery allowance](CLASSIC_SECOND_BATTERY.md) lets an
attacking group use a small share of the age reserve to pay for
ranged siege through Middle. With the [new training forecast](CLASSIC_TRAINING_FORECAST.md)
the army often has enough soldiers to attack from Renaissance onward
while the factory waits for the next age.

## Which stage loses the gun?

Read each actual land attack from 54001–54024 with at least twelve
members at departure in Bronze through Industrial. Include short
observations in the count of departures. Across 195 attacks, 83
left without a ranged gun. Among 41 of these from Renaissance on,
37 showed a gun request in the formation trace and only two had any
paid ranged siege during assembly. A request for a mix can exceed
the number of remaining slots. A purchase could be for a different
army. Only the actual roster establishes membership.

## Proposed rule

From Renaissance through Industrial, offer the next payment to an
attack that meets all of the following conditions.

* At least 32 soldiers in the town's army and twelve distinct
  available members of this attacking army, none a ranged gun.
* An outstanding request for a specific weapon. Keep the [existing
  limit](../../data/ai/classic_lua/purchasing.lua) of fewer than
  four guns owned, no other gun being made, and at most two such
  payments in an age. Require the ordinary economy, an idle producer,
  room for three units and at least twelve workers.
* No home alarm or immediate threat. The only reason to refuse this
  single purchase must be saving for the next age. Keep other needs,
  including technology upgrades, ahead of the exception.

Apply the usual price. Update the request only after a successful
receipt. Give a paid gun up to one minute to join. Keep the existing
launch rule if the purchase fails. [Tests](../../tools/classic_ai/siege_purchase_tests.lua)
cover those cases and counting members after a conversion.

## How to check

For a targeted check, use the previous forecast comparison and
change only the seat with the gun request. Run six selected games at
`1fd30f7416`. The comparison for release uses `a6b0bbfc83` after
[naval patrols](CLASSIC_NAVAL_SURVIVORS.md). This also keeps looking
through waiting groups if the first has fewer than twelve soldiers.

Play 54401–54424 against `489539aa51` on the same PGO executable,
map and stop rules as the forecast comparison. Use a mirror and
one change per seat on each map. For each changed order look up
the attack that justified the first payment and find the same
group in the control. Report time to march, who actually goes,
gun damage, tower losses, citizens killed, buildings destroyed and
exchange over the next ten minutes **from each departure**.
Check the entire town on a common clock from the first payment.
Include stalled or cancelled groups. Separate armies with a lead
of at least two ages at the payment from the rest. The opponent's
age is for scoring only.

Keep results, citizen deaths, military exchange at face value and
relative to income, and production less growth in stock on the
whole panel. Report both means and medians across maps. A move in
one army's figures alone cannot establish how the game ended.
