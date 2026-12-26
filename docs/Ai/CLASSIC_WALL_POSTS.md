# Should Classic hold archers behind a wall?

Keep the normal defense orders. The best specific case for waiting
was a Middle Ages wall under attack by Pikemen alone. That gain
shrank on fresh layouts. Orders to hold the second rank performed
poorly when the fight was around towers on the enemy side of the wall.

[Age of AI's wall posts](https://github.com/Grille/Empire-Earth-Age-of-AI/blob/f34b1e23a29a8cf638c44d6c19156e9c00bce35b/dll/ai/wallposts.c#L1-L24)
test the obstruction, look for a firing position away from gates and
let troops respond to a breach. This experiment isolates the decision
to stay in position. It uses a finished line of eleven wall segments
with open ends and no gate. It does not test closing a gate, covering
a bottleneck or moving individual shooters along the wall.

## What the first fights showed

The [first set](results/classic_wall_posts.csv) has 48 positions.
There are two layouts, both attacking seats, three kinds of shooter,
zero or four siege engines and zero or two towers. The defenders have
a Barracks, nine spears between the towers and the wall and nine
ranged units one tile behind it. The attacking force is 26 spears
plus the specified siege. The negative control uses Dark Age
Crossbows, whose unit record disallows fire over walls. The Simple
Bowman and Longbow records allow it. See the
[unit data](../../data/db/dbobjects.csv) field `mCanFireOverWalls`.

Every comparison uses the same simulator and starting units in both
arms. Classic gives its usual group and anti-siege orders. The
[experimental militia](../../tools/classic_ai/battles/wall_posts.lua.in)
puts the shooters on stand ground and keeps them out of those orders
until released. A missing wall piece releases the remaining shooters
in every variant. Each trial has its own control replay. The
[scorer](../../tools/classic_ai/battles/wall_posts.py) requires all
control replays of a position to agree and counts them once.

| Release rule | Better / tied / worse | Mean gain | Median gain | Towers lost | Enemy guns destroyed |
|---|---:|---:|---:|---:|---:|
| Classic | – | – | – | 16 | 21 |
| Wait for a missing piece (`hold`) | 11 / 6 / 31 | −434 | −200 | 24 | 2 |
| Enemy inside or 8 seconds without a shot in range (`delay`) | 10 / 3 / 35 | −495 | −315 | 24 | 5 |
| Release shooters without a target as soon as enemies are near (`range`) | 0 / 48 / 0 | 0 | 0 | 16 | 21 |
| Pick in-range targets once enemies reach the front, release the rest (`front`) | 15 / 2 / 31 | −342 | −213 | 24 | 5 |

Gain is the change in enemy military replacement cost destroyed less
our troops and buildings lost at list prices. A positive change can
still be a defeat. All 48 `range` trials released all nine shooters
at once and reproduced the control exchange. `delay` checks for
armed soldiers within 13 tiles of the tower line. `range` checks
within eight. `front` waits for an enemy within two tiles forward of
that line or closer to the defenders.

The unit distinction matters. Against Catapults attacking two towers,
holding Simple Bowmen until the first breach cut their damage from
6,236 to 1,919 HP across four starts. Both arms lost all eight towers.
The Crossbow control accounted for all eight **additional** tower
losses and all 19 missing gun kills in the `hold` comparison. At
an untowered wall, `front` instead improved the Longbow exchange
in seven of eight starts, by 238 resources on average.

## Fresh longbow fights

The [second set](results/classic_wall_releases.csv) uses three fresh
layouts and both seats. Compare the `front` orders above to releasing
everyone into ordinary group orders when a seen soldier reaches the
front. `release` lets the group act in the same update. `next` restores
the aggressive stance at once and waits one more update for generic
group movement. That single scheduling detail changed the exchange
in 28 of 30 positions. All rows are paired to normal Classic on the same
layout. Each column gives mean gain, median gain and the number of
improved positions. There are six positions per attack.

| Attack | Choose targets | Release this update | Release next update |
|---|---:|---:|---:|
| 26 Pikemen | +125 / +53 / 3 | −68 / −113 / 1 | +80 / +60 / 4 |
| 26 Pikemen and four Trebuchets | −123 / −30 / 3 | −100 / −180 / 2 | +51 / +105 / 3 |
| 13 Knights | −338 / −105 / 1 | −654 / −578 / 0 | −224 / −180 / 2 |
| 16 Pikemen and six Longbows | −123 / −158 / 2 | −135 / −158 / 2 | −105 / −60 / 1 |
| Pikemen and Trebuchets with towers outside | −507 / −600 / 1 | −568 / −540 / 0 | −378 / −450 / 1 |
| All 30 positions | −193 / −98 / 10 | −305 / −240 / 5 | −115 / −60 / 11 |

The first two untowered matchups gave six improvements, five
declines and a tie with `front`. There is little support for a general
order to hold. A useful next test would give each longbow a reachable
firing lane to a threat at a tower before asking it to stay put.

In both files `outside` is damage by these shooters to targets in
front of the eleven wall tiles before the first piece fell, restricted
to the engagement. `before_release` also stops at the first release.
Hit events give the victim's tile. The damage columns alone cannot
establish the launch position or whether the projectile crossed a wall.

## Reproduce

The 564 battles used the accelerated Linux simulator with SHA-256
`ad6d5443232bf7094d9beb5df9b59a2cd4d9e5524c3e2672aac2af7ba6f6a2ea`
and the Classic data in `fad8955df3`. The setup records include the
arena and harness digests. Set `exe` to that build and run from the
repository root.

```bash
set -euo pipefail
b=tools/classic_ai/battles
r=docs/Ai/results
out=$(mktemp -d)
python3 -IB "$b/wall_posts.py" prepare "$out/first"
python3 -IB "$b/wall_posts.py" prepare --follow "$out/next"
for script in "$out"/{first,next}/*.lua
do
    dir=$(dirname "$script")
    python3 -IB "$b/run.py" "${script%.lua}" --exe "$exe" --jobs 2 --seconds 195 \
        --trial-militia "$script" --replay "$dir/cases.json"
done
python3 -IB "$b/wall_posts.py" report "$out"/first/{hold,delay,range,front} "$out/posts.csv"
python3 -IB "$b/wall_posts.py" report --follow "$out"/next/{front,release,next} "$out/releases.csv"
cmp "$out/posts.csv" "$r/classic_wall_posts.csv"
cmp "$out/releases.csv" "$r/classic_wall_releases.csv"
```
