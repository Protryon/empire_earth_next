# Classic with home defense and recovery from lost building sites

## Comparison frozen on 1 January 2027

Test the entire candidate at `82d0246caf` against the
[previous release](CLASSIC_RELEASE_FIELDS.md) at `6c4e5e7d48` and
the fixed paid Classic reference at `a42fb5d22b`. Use new maps
63201–63232 with Prehistoric starts, random civilizations, pairs
of Low and High in rotation, and the same PGO executable, unit
prices and seat permissions. Use the Lua modules for the policy
in each seat.

Play five games on every map, starting with the previous mirror.
Change each seat in turn against the previous policy. Play both
seat orders against the fixed reference. Run until defeat or 300
game minutes. Include open games, draws and unchanged seats. Keep
interrupted maps separate and flag every error.

## Main comparison

At minute 300 score wins as +1, losses as −1 and open games or
draws as zero. Average both seat scores on a map. Use the mean
of these 32 map scores against the previous release as the primary
outcome. Show each comparison separately at minutes 150, 210 and
300, with the resource split, map signs, mean and median. Include
a two-sided sign test on nonzero maps, a descriptive bootstrap
interval sampling whole maps, and the range after dropping any
one map.

For the changes against the previous release, match each seat to
its own mirror through the final common sample. Average the two
deltas per map. Report workers and worker deaths, army, metal,
total deliveries and growth in stores. Include age, military losses,
military exchange and exchange adjusted for relative production,
both before and after the change in stores.

## Questions for this release

* How often does a town [recover a lost building order](CLASSIC_AGE_REQUIREMENTS.md)?
  Count sites replaced, reasons, requests for the next age and
  completed advances. A faster request can reduce replacements
  while the army is already under pressure.
* Does [training through an attack](CLASSIC_DEFENDERS.md) keep the
  economy intact? Report losses in ten and twenty minutes at a
  common starting time on both sides. Separate earlier changes
  from cases where the first change was a relief purchase.
* Are [miners left working](CLASSIC_MINE_REBALANCE.md) when other
  citizens can fill open jobs? Count quick stops before payment
  through minute 150. Track food, wood and metal separately.
* Check the [battery target](CLASSIC_APPROACHING_GUNS.md),
  [escort recall](CLASSIC_TOWER_RECALL.md),
  [known tower](CLASSIC_KNOWN_TOWERS.md) and
  [fleet](CLASSIC_FLEET_PATROL.md) changes against their local
  comparisons. Report land attacks, forts lost, military exchange
  and attacks that never launch. Keep results from the combined
  policies separate from estimates for any single decision.

The [turn budget repair](CLASSIC_TURN_BUDGET.md) also ships with
this set. Confirm all simulations are free of script errors.
