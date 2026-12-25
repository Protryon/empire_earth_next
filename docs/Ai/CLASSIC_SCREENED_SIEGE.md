# When the siege weapon has an escort

One new attack order can mean that a defender is charging alone.
It can also add a defender to a teammate already fighting. In a
five-game sample, only 20 of 68 one-unit commands selected just one
fighter. The other 48 had a teammate already on the same target.

## Find the actual responders

We played Classic against Classic on the [game five](CLASSIC_GAME_5.md)
map, seed 336257649, Continental, High resources. The local AI had
the player's Expansionism and spear bonuses and local player limits.
The other AI was Kingdom of Israel. The game started in Prehistoric.
The siege in this report occurred in the simulation. It is a different
engagement from the one the player fought.

A [logging patch](../../tools/classic_ai/pilots/recovery/escort_trials/reliefWatch.patch)
recorded the target, eligible fighters in selection order, the IDs sent
and visible enemies. We checked all ticks, all commands and the
remaining log against the uninstrumented game. The
[observer reader](../../tools/classic_ai/pilots/recovery/siege_members.py)
checks the selected IDs against the order and follows repeated calls
to each defender. A later hit can come from another order.

| Target in order | Nearby armed enemies besides target | Nearby defenders | Eligible | Calls | New assignments | Distinct responders | Responders who hit target | Target down |
|---:|---:|---:|---:|---:|---:|---:|---:|---|
| 1 | 1 | 10 | 4 | 5 | 7 | 2 | 1 | Yes |
| 2 | 0 | 5 | 1 | 5 | 6 | 2 | 1 | Yes |
| 3 | 0 | 7 | 7 | 1 | 2 | 2 | 2 | Yes |
| 4 | 0 | 2 | 2 | 1 | 2 | 2 | 2 | Yes |
| 5 | 22 | 13 | 5 | 7 | 8 | 6 | 2 | No |

The three force counts refer to the first response. The
[19 orders](results/classic_screen_orders.csv) count accepted new
assignments, including repeat calls. The [14 fighter and target
pairs](results/classic_screen_fighters.csv) show how often a hit
landed. For target five, 13 Cataphracts, two Pikemen and seven
Elephant Archers stood within eight tiles of a Trebuchet. Two
responders dealt 137 damage in all. It kept firing.

## Branch before that call

We requested a save at 8,850 seconds. The simulator saved at
8,850,506 ms and the first affected call came at 8,865,611 ms.
The remaining 175 ticks matched the uninterrupted game after reload.
Each row below also matched a separate uninterrupted playthrough of
that rule, including orders, combat hits and payments. We compared
the response through 9,000,131 ms, about 135 seconds after the call.

The [replay table](results/classic_screen_replay.csv) covers the original
sequence and one, five and ten extra draws at the same response.
The extra draws matched across rules. Every measured outcome repeated
for each rule. Count this as **one attack**, with a check that the
observed result survived those perturbations.

| Response | Time to kill | Damage from Trebuchet | Citizens lost | Completed buildings lost | Capitol lost | Military exchange |
|---|---:|---:|---:|---:|---|---:|
| Original, up to two | Survived | 2,382 | 7 | 3 | No | −880 |
| Send up to six | 31.2 s | 255 | 9 | 5 | Yes | −380 |
| Gather at tower first | 32.3 s | 248 | 10 | 6 | Yes | −440 |
| Only rush if within three tiles | Survived | 1,136 | 5 | 1 | No | −700 |
| Riders only | 114.3 s | 899 | 8 | 5 | Yes | −520 |
| Nearby force without minimum | Survived | 905 | 0 | 5 | Yes | −900 |
| At least two riders | Survived | 1,240 | 8 | 2 | No | −380 |
| Nearby shots or paired riders | Survived | 1,136 | 5 | 1 | No | −700 |
| Wait for three nearby | Survived | 1,240 | 8 | 2 | No | −380 |

Military exchange is the enemy's military losses less the defender's
at list prices. All deaths and building losses are for the whole
side. In the original fight four citizens died to Royal Cuirassiers
and three to Pikemen. Faster damage to the Trebuchet alone says
little about whether the town can hold.

## Test three choices in matched fights

The three alternatives below intervene from Bronze when a visible escort of at
least four mobile land soldiers within eight tiles of the siege
weapon outnumbers our nearby soldier count. They leave the previous
flanking maneuver and the fallback for a blocked target in place.
They change which eligible defenders get a direct order, with a
maximum of six in any selection. A fighter left on the line can
still engage through its normal behavior.

* `rushPairs` needs two eligible riders.
* `groupRush` needs three nearby fighters or one already attacking the
  target. Riders can be ten tiles away, others six.
* `shotWing` allows defenders within a tile of range, with a minimum
  reach of two tiles. Other riders can join from within ten tiles
  when there are at least two of them.

The [battle tables](results/classic_screen_battles.csv) include 48
paired tests of one gun with light or heavy escorts, 64 against a
column like the last attack with different guard compositions,
and 36 with mixed attackers and reinforcements. Each lasted up to
195 seconds. The first two panels use both seats for each scenario.
In the mixed panel seat and arrival timing vary together, so compare
only matched orders. Each rule faced the same 148 controls. We
verified identical control summaries across the three runs.

| Rule | One new fighter | One selected | Joined | Enemy guns lost | Guards lost | Towers lost | Barracks lost | Exchange gain | Better / worse |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Original | 267 | 111 | 156 | 79 | 2,449 | 199 | 77 | 0 | — |
| Rider pair | 115 | 23 | 92 | 90 | 2,441 | 198 | 78 | +4,130 | 27 / 22 |
| Three nearby | 107 | 22 | 85 | 88 | 2,436 | 198 | 79 | +5,065 | 31 / 22 |
| Shots or pair | 127 | 49 | 78 | 91 | 2,438 | 199 | 79 | +5,280 | 29 / 21 |

Here exchange includes military and buildings. Gain is the sum for
the defending side. Mean gains per setting were 28, 34 and 36
resources. All three medians were zero. Two more barracks fell
with the last two rules. In the 64 tests against the heavy column,
every guard died under every rule. Good direct orders can still
leave the town with too few defenders. The attackers cost 3,380
resources. The largest Bronze guard cost 3,100 before counting two
towers and the barracks.

The [counter reader](../../tools/classic_ai/counter_orders.py)
keeps `single` for one newly accepted fighter, `selected_one` for
one in the entire selection, and `joining` for one new fighter with
a continuing teammate. Older logs can lack the continuing count and
an order can be partly accepted. In those cases a single new order
can remain unclassified. No selection count proves the fighter
was physically alone or that it arrived. The game continues to
record the accepted command and the full selection separately.

## Five starts with a direct response

We then used five 9,000-second Low starts with random civilizations
from the [land recruitment comparison](CLASSIC_LAND_RECRUITS.md).
We selected them for an affected order. Four first targets were
Catapults. On 1977 in seat one it was a short-range Sampson.
The [field table](results/classic_screen_field.csv) starts each
observation at the earliest change across the four policies on a
given map. Each pair uses the earlier end time. Repeated control
rows count once. For 1977 the unrestricted nearby rush first
diverged later, so comparing the same target requires the common
start. The reader checks the first differing command, the original
attack receipt and the target identity.

| Rule | One selected in 5 min | First target dead in 5 min | Citizens lost in 5 min | Buildings lost in 5 min | Citizens lost in 15 min | Buildings lost in 15 min |
|---|---:|---:|---:|---:|---:|---:|
| Original | 20 | 4 | 47 | 13 | 103 | 47 |
| Three nearby | 1 | 5 | 31 | 13 | 108 | 42 |
| Shots or pair | 6 | 5 | 33 | 15 | 89 | 48 |
| Only rush within three | 1 | 4 | 36 | 14 | 125 | 54 |
| Nearby without minimum | 9 | 4 | 41 | 14 | 128 | 46 |

With only four Catapult encounters the original five-minute
citizen toll was 40. Three nearby cut that to 22. Over 15 minutes
the shots or pair variant lost 74 citizens against 88 for the
original. The small sample and changing order over time warrant
repeating the two leading policies before a default change.

## Replay

Use a checkout of `5fcd0c5805` as the working directory, with
`report` pointing to a checkout of the analysis tools. Set `out`
to an empty absolute directory and `sim` to the [profile-guided
simulator](CLASSIC_BARRACKS_RECOVERY.md) with SHA-256 beginning
`c43b19697b56`. The private player had the barracks recovery
module from `3f6cc978d7` and a zero-draw Copper marker. The other
seat used the base scripts. Play the same map from the start to
check the control, logging patch and alternatives.

```bash
set -euo pipefail
export EE_AI_EXP=deposits,spending
p="$report/tools/classic_ai/pilots/recovery"
arms="$out/arms"
full="$out/full"
short="$out/replays"
mkdir -p "$arms/rngfreeFoot00" "$full" "$short"
seed=336257649
policies=(freeFoot sixGuards musterPost passGuard ridersFirst shortRush rushPairs shotWing groupRush)
python3 -IB "$p/copper_roll.py" data/ai/classic_lua/main.lua "$arms/rngfreeFoot00/main.lua" 0
git show 3f6cc978d7:data/ai/classic_lua/units.lua >"$arms/rngfreeFoot00/units.lua"
for policy in "${policies[@]:1}" reliefWatch; do
    dir="$arms/rng${policy}00"
    mkdir "$dir"
    cp "$arms"/rngfreeFoot00/*.lua "$dir/"
    patch -s -F0 -o "$dir/militia.lua" data/ai/classic_lua/militia.lua <"$p/escort_trials/$policy.patch"
done
run_map() {
    local policy=$1 dir=$2
    shift 2
    python3 -IB tools/classic_ai/local_duel.py "$dir" --exe "$sim" --seed "$seed" --resources high \
        --opponent-civ "Kingdom of Israel" --local-player-limits --candidate-seat 2 \
        --candidate "$arms/rng${policy}00" --seconds 9000 "$@"
}
for name in "${policies[@]}" reliefWatch; do
    run_map "$name" "$full/rng${name}00/$seed"
done
python3 -IB "$p/siege_members.py" "$full/rngfreeFoot00/$seed" "$full/rngreliefWatch00/$seed" 2 "$out/orders.csv"
src="$out/checkpoint"
run_map freeFoot "$src" --verify-save-at-ms 7335000 8850000
args=("$src" "$arms" "$short" --at 8850000 --start 8865611 --seat 2 --policies "${policies[@]}")
python3 -IB "$p/siege_replay.py" "${args[@]}" --prepare
for n in 0 1 5 10; do
    for name in "${policies[@]}"; do
        if [[ $n == 0 && $name == freeFoot ]]; then continue; fi
        tag="rng${name}00"
        if [[ $n != 0 ]]; then tag="rng${name}At8865611R${n}00"; fi
        python3 -IB tools/classic_ai/local_trial.py "$short/$tag/$seed" --exe "$sim" \
            --source "$src" --at-ms 8850000 --until-seconds 9000 --candidate-seat 2 \
            --control "$arms/rngfreeFoot00" --candidate "$arms/$tag"
    done
done
python3 -IB "$p/siege_replay.py" "${args[@]}" --full "$full" --score "$out/replay.csv"
```

The nine rules come from the [militia patches](../../tools/classic_ai/pilots/recovery/escort_trials/).
The observer adds only records. The
[checkpoint check](../../tools/classic_ai/pilots/recovery/siege_replay.py)
requires a verified save, the expected script hashes in both seats,
matching draws and matching events up to the intervention. Supplying
`--full` requires the uninterrupted counterpart for every rule.

Use the same patched militia files in the
[battle harness](../../tools/classic_ai/battles/reinforcements.py).
For each panel the table retains totals, then separate breakdowns
by scenario, guard count and attacking strength. Use only the
`all` rows for the totals above.

```bash
b="$report/tools/classic_ai/battles"
for panel in screened column mixed; do
    python3 -IB "$b/reinforcements.py" prepare "$panel" "$out/$panel.json"
    for name in groupRush rushPairs shotWing; do
        run="$out/$panel-$name"
        python3 -IB "$b/run.py" "$run" --exe "$sim" --replay "$out/$panel.json" \
            --trial-militia "$arms/rng${name}00/militia.lua" --seconds 195 --jobs 2
        python3 -IB "$b/reinforcements.py" report "$run" "$run.csv" \
            --name "$name" --panel "$panel" --by label guards men
    done
done
```

For the five starts, delegate both players to Classic with the
same limits as the land recruitment comparison. Use `--align` only
for the original draw count. Additional draws belong at the specific
decision that changed in each pair.

```bash
mkdir "$arms/rngfieldLine00"
cp "$arms"/rngfreeFoot00/*.lua "$arms/rngfieldLine00/"
patch -s -F0 -o "$arms/rngfieldLine00/army.lua" data/ai/classic_lua/army.lua <"$p/escort_trials/fieldLine.patch"
for mapping in groupRush=lineForce shotWing=lineShot passGuard=linePass shortRush=lineRush; do
    dst="$arms/rng${mapping#*=}00"
    cp -R "$arms/rngfieldLine00" "$dst"
    cp "$arms/rng${mapping%=*}00/militia.lua" "$dst/"
done
printf 'seed,seat,offset\n1961,1,0\n1984,2,0\n1956,1,0\n1977,1,0\n1981,1,0\n' >"$out/starts.csv"
banks=("$out/seat1" "$out/seat2")
tables=()
for policy in fieldLine lineForce lineShot linePass lineRush; do
    tag="rng${policy}00"
    while IFS=, read -r seed seat offset; do
        python3 -IB tools/classic_ai/local_duel.py "$out/seat$seat/$tag/$seed" --exe "$sim" \
            --seed "$seed" --seconds 9000 --random-civ --candidate-seat "$seat" --candidate "$arms/$tag"
    done < <(tail -n +2 "$out/starts.csv")
    if [[ $policy == fieldLine ]]; then continue; fi
    python3 -IB "$p/copper_counterfire.py" "${banks[@]}" "$out/starts.csv" "$out/$policy.csv" \
        --baseline fieldLine --trial "$policy" --modules militia.lua
    tables+=("$out/$policy.csv")
done
python3 -IB "$p/siege_decisions.py" "${banks[@]}" "${tables[@]}" --align >"$out/field.csv"
```
