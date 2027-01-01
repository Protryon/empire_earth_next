# A guard for the next attack

A [raid got home](CLASSIC_RAID_WITHDRAWAL.md) with 34 survivors.
Fewer than 30 seconds later, the town sent 30 of those survivors
back out. This tests the size of that second attack.

## Scope

[Strategy](../../data/ai/classic_lua/strategy.lua) in `2037077d4b`
leaves twelve armed defenders within twenty tiles of the town,
each with at least half health, when **both** of these tests pass.

* The original push has no siege, no raid is active, and it needs
  the fast replacement allowance to attack a position with towers.
  It has less than twice the estimated resistance.
* The smaller force still meets the minimum size. Strategy prices
  its actual roster again. It has to clear the new power margin
  using its own replacement time, production buildings and share
  trainable. All twelve soldiers left behind must qualify.

This leaves the usual order intact when a force has guns, loses
its advantage by splitting or cannot provide a healthy guard.
The twelve remain in the ordinary pool. They can receive orders
immediately. There is no cooldown or additional training request.

## Comparison set on 1 January 2027

Compare `2037077d4b` with `cdfd58fd7c`. Use the same PGO engine,
Prehistoric starts, Low and High in pairs, random civilizations
and Classic permissions. On maps 64401–64424 play a mirror of the
previous version and then change each seat independently.

For the first changed push check orders, selected size and
replacement margin. Count army and citizen deaths, enemy worker
kills, survivors and military exchange at ten and twenty minutes.
Also inspect raids or pushes that reuse the soldiers sooner. Count
no change in incidence. For the whole policy compare wins, losses,
open games, worker and army strength, resources used, raw and
economy-adjusted exchange across all maps. Pair seats per map
before computing the mean, median and sensitivity to dropping a
single map. Keep the historical incident and variations of its
random stream separate.
