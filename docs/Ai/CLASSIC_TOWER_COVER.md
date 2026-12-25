# When an attack follows a worker into tower range

On [16 development maps](CLASSIC_ROLL_DEVELOPMENT.md#separate-ordinary-attacks-from-raids-under-towers),
dropping covered civilian targets saved 210 friendly
citizens and 147 completed buildings other than barriers.
It also cost 235 more military units. The soldiers killed
by towers were cheaper in total. Other fights more than
used up that saving. Advance the rule to a
[separate test on both seats](CLASSIC_ROLL_DEVELOPMENT.md#ordinary-attack-groups-under-tower-cover-on-both-seats).
Keep the default unchanged.

## What the army can see

[Earlier results](CLASSIC_TOWER_LOSSES.md) included
soldiers whose last confirmed order came from an ordinary
attack group. This experiment changes those groups only,
from Copper in a normal game. It leaves raids, garrisons,
fleets and town assaults on their current rules.

**Correction.** Both overlays also changed ordinary groups
with siege. The [Lua binding](../../crates/ee_sim/src/ai/units_bind.rs)
reports a soldier for these units. The game spells the
unit `inf02_sampson`. The original tests supplied the
nonexistent category `siege` and the spelling `samson`.
The revised tests exercise the real classes against both
overlays and the [separate siege check](CLASSIC_ROLL_DEVELOPMENT.md#is-a-protected-civilian-still-worth-chasing-with-siege).
The numbers below remain the measurements of the original rules.

* [Shade](../../tools/classic_ai/pilots/recovery/roll-shade.patch)
  removes a worker or fishing boat from the local target
  list inside the remembered range of an armed building
  plus one tile. It clears an existing pursuit if the
  soldier still owns that order. Other targets, including
  the tower, stay available.
* [Breaker](../../tools/classic_ai/pilots/recovery/roll-breaker.patch)
  does this only if the group could attack the covering
  tower now and no other remembered defense protects
  that tower. It does not force a tower attack.

Neither changes routing or guarantees that a soldier stays
out of range. The [script tests](../../tools/classic_ai/pilots/recovery/shade_tests.lua)
exercise the target filters separately from match results.

## What changed

Classic versus Classic from Prehistory through minute 150.
Use the [frozen baseline](CLASSIC_ROLL_SCREEN.md), one
rotating seat per map and 0, 1, 5 or 10 extra draws at
Copper. Sum differences from the same seat and offset at
a common cutoff. Each column has 32 pairs. The initial
look at four maps is included once. The first eight maps
share their baseline across the two experiments.

| Trial minus baseline | Shade 1545–52 | Shade 1553–60 | Breaker 1545–52 |
|---|---:|---:|---:|
| Pairs with a new order | 22 | 23 | 17 |
| Citizen deaths in combat | −166 | −44 | −119 |
| Enemy citizen deaths in combat | +46 | −29 | −57 |
| Buildings removed | −116 | −77 | −53 |
| Completed losses excluding barriers | −109 | −38 | −45 |
| Of those, farms | −63 | −41 | −27 |
| Of those, granaries | −11 | −2 | −9 |
| Workers left | +102 | −2 | +75 |
| Military units left | −17 | +31 | −215 |
| Military units lost | +149 | +86 | +144 |
| Military cost lost to towers | −2,265 | −15,845 | +2,425 |
| Own military losses at list price | +5,735 | +8,095 | +1,785 |
| Enemy military losses less own | +230 | +7,705 | −6,355 |
| Deliveries | +52,098 | +7,200 | +50,808 |
| Enemy deliveries | +14,839 | +57,148 | +28,380 |
| Delivery lead after unit losses | +53,439 | −42,693 | +21,198 |

Tower cost counts the killing blow. The exchange uses
listed unit replacement prices. The last line subtracts
lost workers, support units and troops from each side's
actual deposits before taking the difference. Building
losses are tracked separately. A matched change in a
player's own farm losses does not establish how an order
to stop pursuing an enemy worker produced it.

[Across 16 maps](results/classic_roll_cover_overall.csv)
citizen deaths fell from 3,287 to 3,077. Ten map means
improved, four worsened and two were unchanged. The
mean reduction was 3.28 per game, with a whole-map
bootstrap interval of 0.28 to 6.89. The average of
each map's worst death count fell by 8.88. Completed
losses other than barriers fell from 1,425 to 1,278.

At zero extra draws the adjusted lead improved by 1,531
per game. With all draws it improved by 168, with a
whole-map interval from −2,349 to +2,745. On ten maps
the sign changed across offsets. Omitting one map at a
time gives means from −678 to +920. The weakest lead
per map improved by 2,661 on average. Both arms won
12, lost four, reached Bronze 60 times and timed out
48 times. No one-sided timeout required an extension.
Breaker left fewer soldiers and failed to reduce tower
losses even on its first eight maps. Stop there.

## Tables

| Evidence | 1545–1552 | 1553–1560 |
|---|---|---|
| Games | [96](results/classic_roll_cover_games.csv) | [64](results/classic_roll_cover_next_games.csv) |
| Separate pair cutoffs | [Breaker on 1552](results/classic_roll_cover_later.csv) | [None](results/classic_roll_cover_next_later.csv) |
| First changes | [Exposure](results/classic_roll_cover_exposure.csv) and [effects](results/classic_roll_cover_effects.csv) | [Exposure](results/classic_roll_cover_next_exposure.csv) and [effects](results/classic_roll_cover_next_effects.csv) |
| Military losses | [Killer and phase](results/classic_roll_cover_casualties.csv) | [Killer and phase](results/classic_roll_cover_next_casualties.csv) |
| Buildings | [Completion](results/classic_roll_cover_structures.csv) | [Completion](results/classic_roll_cover_next_structures.csv) |
| Stability | [Shade](results/classic_roll_cover_shade.csv) and [Breaker](results/classic_roll_cover_breaker.csv) | [Shade](results/classic_roll_cover_next_shade.csv) |

## Reproduction

Use the [screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlay functions. Apply each patch separately
to the same group script.

```bash
group_arm() {
    local rule=$1 name=$2 tmp dir off
    tmp=$(mktemp -d)
    mkdir -p "$tmp/classic_lua/lib"
    cp "$base/lib/groups.lua" "$tmp/classic_lua/lib/"
    (cd "$tmp" && git apply --no-index --whitespace=error "$p/roll-$name.patch")
    for off in 00 01 05 10; do
        dir="$scripts/rng$rule$off"
        mkdir -p "$dir/lib"
        cp "$scripts/rnghome$off/main.lua" "$dir/"
        cp "$tmp/classic_lua/lib/groups.lua" "$dir/lib/"
    done
    unlink "$tmp/classic_lua/lib/groups.lua"
    rmdir "$tmp/classic_lua/lib" "$tmp/classic_lua" "$tmp"
}
group_arm shade shade
group_arm breaker breaker
bank=$work/early_fresh
long=$work/early_fresh_long
out=$work/shadeFull
for n in {1545..1552}; do
    for off in 00 01 05 10; do
        for arm in home shade breaker; do
            run_game "$bank" "rng$arm$off" "$n" "$((1+n%4/2))" 9000
        done
    done
done
python3 -I "$p/copper_panel.py" score "$bank" "$out" {1545..1552} --offsets 0 1 5 10 \
    --arm home --arm shade:lib/groups --arm breaker:lib/groups --versus home
follow() {
    python3 -I "$p/copper_outcomes.py" "$long" \
        --pair "$bank" "$out/games.csv" home shade --pair "$bank" "$out/games.csv" home breaker "$@"
}
follow --plan > "$out/plan"
while read -r n seat i arm; do
    printf -v off '%02d' "$i"
    run_game "$long" "rng$arm$off" "$n" "$seat" 18000
done < "$out/plan"
follow > "$out/extensions.csv"
python3 -I "$p/copper_defenders.py" "$bank" "$out" home shade breaker --spread
python3 -I "$p/copper_battle_losses.py" "$bank" "$out" home shade breaker
for arm in shade breaker; do
    python3 -I "$p/copper_stability.py" home "$arm" "$out/games.csv" > "$out/$arm.csv"
done
python3 -I "$p/copper_structures.py" "$bank" "$out/games.csv" "$out/structures.csv" --completed

bank=$work/early_fresh
long=$work/early_fresh_long
out=$work/shadeNext
for n in {1553..1560}; do
    for off in 00 01 05 10; do
        for arm in home shade; do
            run_game "$bank" "rng$arm$off" "$n" "$((1+n%4/2))" 9000
        done
    done
done
python3 -I "$p/copper_panel.py" score "$bank" "$out" {1553..1560} --offsets 0 1 5 10 \
    --arm home --arm shade:lib/groups --versus home
follow() {
    python3 -I "$p/copper_outcomes.py" "$long" \
        --pair "$bank" "$out/games.csv" home shade "$@"
}
follow --plan > "$out/plan"
while read -r n seat i arm; do
    printf -v off '%02d' "$i"
    run_game "$long" "rng$arm$off" "$n" "$seat" 18000
done < "$out/plan"
follow > "$out/extensions.csv"
python3 -I "$p/copper_defenders.py" "$bank" "$out" home shade --spread
python3 -I "$p/copper_battle_losses.py" "$bank" "$out" home shade
for arm in shade; do
    python3 -I "$p/copper_stability.py" home "$arm" "$out/games.csv" > "$out/$arm.csv"
done
python3 -I "$p/copper_structures.py" "$bank" "$out/games.csv" "$out/structures.csv" --completed
python3 -I "$p/copper_stability.py" home shade "$work"/{shadeFull,shadeNext}/games.csv > "$work/shadeFull/overall.csv"
cmp "$work/shadeFull/games.csv" docs/Ai/results/classic_roll_cover_games.csv
cmp "$work/shadeFull/later.csv" docs/Ai/results/classic_roll_cover_later.csv
cmp "$work/shadeFull/exposure.csv" docs/Ai/results/classic_roll_cover_exposure.csv
cmp "$work/shadeFull/effects.csv" docs/Ai/results/classic_roll_cover_effects.csv
cmp "$work/shadeFull/casualties.csv" docs/Ai/results/classic_roll_cover_casualties.csv
cmp "$work/shadeFull/shade.csv" docs/Ai/results/classic_roll_cover_shade.csv
cmp "$work/shadeFull/breaker.csv" docs/Ai/results/classic_roll_cover_breaker.csv
cmp "$work/shadeFull/structures.csv" docs/Ai/results/classic_roll_cover_structures.csv
cmp "$work/shadeFull/overall.csv" docs/Ai/results/classic_roll_cover_overall.csv
cmp "$work/shadeNext/games.csv" docs/Ai/results/classic_roll_cover_next_games.csv
cmp "$work/shadeNext/later.csv" docs/Ai/results/classic_roll_cover_next_later.csv
cmp "$work/shadeNext/exposure.csv" docs/Ai/results/classic_roll_cover_next_exposure.csv
cmp "$work/shadeNext/effects.csv" docs/Ai/results/classic_roll_cover_next_effects.csv
cmp "$work/shadeNext/casualties.csv" docs/Ai/results/classic_roll_cover_next_casualties.csv
cmp "$work/shadeNext/shade.csv" docs/Ai/results/classic_roll_cover_next_shade.csv
cmp "$work/shadeNext/structures.csv" docs/Ai/results/classic_roll_cover_next_structures.csv
```

## Test the real siege exception

The [corrected exception](../../tools/classic_ai/pilots/recovery/roll-coverkind.patch)
uses the same unit kinds as Classic's counter-siege rule
(16 and 20). Compare it to `shade` on each pair's common
clock. These [24 comparisons](results/classic_roll_cover_siege.csv)
test whether to exempt an ordinary group backed by siege
when workers run under a tower. They do not test whether
to avoid an impossible attack with a specific weapon.

| Change from `shade` | 1601–02, both seats, four draws | 1713–20, one seat, ordinary draw |
| --- | ---: | ---: |
| Groups saw an exemption, by game | 2/16 | 3/8 |
| Games with different orders | 1/16 | 3/8 |
| Citizen combat deaths | +1 | +10 |
| Enemy citizen combat deaths | −83 | +69 |
| Cost of troops killed by towers | −4,140 | +9,830 |
| Enemy completed towers lost | −3 | −4 |
| Remaining troops | +34 | −111 |
| Military exchange | +4,090 | −10,475 |
| Delivery lead after losses | −7,072 | +10,230 |

On 1601 P2, draw 5, at 7,141,931 ms, `shade` sent 12
soldiers at Bronze guard tower 16778604. With heavy ram
support the exception sent six after citizen 16780199 and
six after 16780377. Both citizens died within 5.2 seconds.
The tower went down after 46.4 seconds against 34.5 seconds.
On 1602 P2, draw 10, a Sampson qualified eight times without
changing a command. The second set gained 16,212 lead on
1714 and lost 4,349 and 1,633 on the other changed maps.
The direction changes across the two sets and hinges on a
single game. Keep the corrected exception experimental.

For the first two maps use the screen setup above at
`21cd0102dd`. Copy the `shade` variant to `coverkind`
and apply `roll-coverkind.patch` to `classic_lua/lib/groups.lua`
in its staging directory before making the four draw
variants. Play both variants with `run_game` on both
seats, storing the seats separately. For the last eight,
use the [mining control setup](CLASSIC_STRATEGY_REVIEW.md#reproduce-the-new-pilots)
with `home`, `shade` and `coverkind`. In each bank run
[the decision check](../../tools/classic_ai/pilots/recovery/copper_decisions.py)
with the matching seat and offsets. The combined table
uses the two earlier seats first and adds `revision` to
each row.
