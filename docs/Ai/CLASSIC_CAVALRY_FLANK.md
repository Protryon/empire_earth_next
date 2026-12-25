# Cavalry against an approaching escort

From Bronze, Classic watches for three visible land enemies on the
same side through two checks. With ten local guards and at least
three available melee riders, it tries to stage up to six on a
reachable flank. It leaves four guards and excludes troops already
committed to raids, pushes and distant missions. It turns on nearby
ranged guns only after sighting them. A ram or distant gun can
trigger the ordinary response immediately. The wait lasts up to 20
seconds, the whole deployment up to 62. Look for `siege.form`.

## Checks

On [144 Bronze columns with guns](results/classic_flank_columns.csv)
the defenders destroyed 521 engines against 493 and lost 492 riders
against 575. Attackers cleared 54 objectives against 59. The median
fight was unchanged. In another 144 without guns, riders staged 16
times and neither defense yielded an objective.

[Equal-budget defenses](results/classic_flank_relief.csv) lost five
objectives against 13 in 32 tests. The lighter guard lost all 32
both ways. [Dark Age patrols](results/classic_flank_patrol.csv)
exposed a risk against five guns. Defenders destroyed 218 against
208 but lost 11 objectives against eight.

Only three of 16 full games triggered the precursor. In those
[three positions](results/classic_flank_live.csv) the final flank
lost eight riders against nine over five minutes. Citizen deaths
were 63 against 71. Neither side's riders killed the one lost gun.
These comparisons measure the response in isolation. They do not
predict how often the new standing army will have riders available.

The [militia test](../../tools/classic_ai/flank_tests.lua) exercises
visibility, staging, commitments, false alarms and return orders.
