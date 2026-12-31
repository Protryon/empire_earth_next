# Saving the last gold for Dark

Classic can know it wants the Dark Age and still spend every delivery
of gold. While a standing cavalry or bow order keeps the army supplied,
it can prevent the advance even when both food and iron pile up.

## What to try

Keep the usual conditions for [standing orders](CLASSIC_ARMY_BALANCE.md).
Require a pending Dark Age, the full reserve, positive gold income,
at least twelve troops alive and twenty with the military queue.
The existing rule holds these orders once the other two resources
are covered. Start earlier when gold will take longest to collect.

1. Calculate the extra gold needed after **one** purchase.
2. Compare that wait with the current food and iron shortfalls,
   using the measured income of each resource. Compare the products
   directly so two waits over ten minutes remain distinguishable.
3. Train as usual on ties, with an unmet food or iron need that has
   no income, or when gold will already cover the advance after the
   purchase. Leave the frontline, guns and emergency orders alone.

This rule only covers gold on the Bronze standing order. In particular
it does not try to reserve food, or predict when mining will stop.

## How to decide

Freeze `877619b802` against `d590fc1589` on 60201–60224. Use ordinary
Classic permissions, Prehistoric starts, the paid PGO engine and a
mirror plus both seat changes through minute 300. Keep unchanged
games, both resource levels and all early ends. Verify the first
omitted order. Compare each seat's Dark completion against its own
mirror, counting failure to finish by the common endpoint at that
endpoint. Report reach, both-completed timing and the censored
comparison separately. Track later ages, deposits less stock growth,
armies, land losses, raw and adjusted exchange and outcomes at
150, 210 and 300 minutes. Count maps equally.

Before that check, look at the 48 original trial seats from the
[blocked hire study](CLASSIC_BLOCKED_HIRES.md) through minute 165.
Forty-five had at least one sample while waiting, and 43 of those
paid. Take all eight seats where the standing queue took gold for
a rider or foot bow while at least twelve troops were alive and
twenty were in the field or in training. Replay `d73827af76` on
`d07deaa3c7` through minute 145. Compare loss, replenishment and
exchange two and ten minutes after the first change, and both
economies and ages at the last common sample. This is a selected
test of the mechanism. An order with the right army size need
not satisfy the other conditions.

## What happened on the game-eight map

Use the [paid mine comparison](CLASSIC_GAME_8.md#can-yellow-afford-the-army-without-extra-help).
Blue plays the same script in each game. Both opponents get the
rule under test. All three pay for their mine promotions and play
without the extra reports. The map supplies the example. None of
these runs recreates human commands.
