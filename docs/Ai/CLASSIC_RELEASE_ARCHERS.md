# Food searches, tower sites and paid bowmen

## Release comparison set on 1 January 2027

Freeze `22944dd305` as a unit. Compare it with the
[previous release](CLASSIC_RELEASE_GUARD.md) at `82d0246caf`
and with the fixed paid Classic policy at `a42fb5d22b`.
Use 64001–64032, Prehistoric starts, pairs of Low and High in
rotation, random civilizations, and the same PGO simulation and
unit data as the previous release. Play the previous policy in
both seats. Then change each seat in turn against that policy,
and play both ways against the fixed policy. That gives 160
games. Keep the complete set, including unchanged games. Verify
the civilization and initial upgrade list for each seat. Check
errors, time limits and trace consistency before scoring.

Score a win as +1, a loss as −1 and an unfinished game or draw
as zero. The primary result is the mean across 32 maps of the
two seat scores at the 300-minute limit against the previous
release. Report both opponents separately through minutes 150,
210 and 300. Include map signs, average and median, the result
by starting stock and the sensitivity to removing one map.

For each seat against the previous release, compare with its
own mirror through the last shared observation. Average the
seat changes on each map. Report age, workers, worker losses,
army, military losses, deposits, metal and net use after stock
growth. Include raw military exchange and the adjustment for
relative production with and without stock growth.

## What to check

* On the same new maps, does [finding food](CLASSIC_FOOD_SEARCH.md)
  sooner bring more towns to Copper and Bronze? Include towns
  that never reach the age and check boat losses by minute 90.
* Compare [tower searches](CLASSIC_TOWER_SEARCH.md) with money
  available, actual towers completed and loss of the builders.
* Count accepted [bow upgrades](CLASSIC_ARCHER_DEFENSE.md) during
  alarms separately from standing bow orders. Check the fielded
  roster and the share of deaths with no outgoing hit, including
  the civilization with Flaming Arrows.
* Count [responses to clustered guns](CLASSIC_GUN_PAIRS.md)
  separately from ordinary cavalry orders.

Individual comparisons can address the effects of a single rule.
These games measure the combined policy, including interactions.
Do not pool their wins with the trials that selected each rule.
