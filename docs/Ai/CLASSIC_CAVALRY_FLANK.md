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

## Reproduce the response comparison

Use the [battle setup](CLASSIC_BATTLES.md) with the old defenders
from `a32414effa`, the current runner and `sim` set to a profile-guided
executable. Each matchup includes the ordinary hunt response and
the new flank on the same starting roster.

```bash
b=tools/classic_ai/battles
out=$(mktemp -d)
git show 27927bb664:data/ai/classic_lua/militia.lua >"$out/wing.lua"
for suite in columns relief patrol; do
    secs=300
    seeds=(1913 1917 1926 1934 1936 1949)
    by=label
    if [[ $suite == relief ]]; then seeds=(1843 1858 1860 1874); by=defense; fi
    if [[ $suite == patrol ]]; then seeds=(1843 1858); secs=180; fi
    python3 -IB "$b"/run.py "$out/$suite" --suite "$suite" --exe "$sim" --both-seats \
        --seeds "${seeds[@]}" --draws 12 --trial-militia "$out/wing.lua" --seconds "$secs" --jobs 2
    python3 -IB "$b"/report.py "$out/$suite" --responses hunt trial --by "$by" \
        --metrics clear guns_lost towers_down formations launched riders_hit hit_first rider_losses military_net total_net
done
```
