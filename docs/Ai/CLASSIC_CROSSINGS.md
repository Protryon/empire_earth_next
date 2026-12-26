# Should the infantry follow siege through a fresh opening?

**Keep the current move for ordinary field attacks.** Closing ranks
saved siege engines when reinforcements arrived on a fixed clock.
That benefit largely disappeared at real breaches. The clearest
remaining case to test is a small escort facing a visible counterattack.

The [follow-up study](CLASSIC_BREACH_FOLLOW.md) tracks a five-unit
remnant and a full raid when defenders reach the guns as the wall falls.

## What changed

After the [battery](CLASSIC_SIEGE_MUSTER.md) saw a passage through
the wall, Classic sent its guns to the near edge of the opening.
Three variants also moved available escorts within twelve tiles of
the lead position. All required a regular attack, at least two
weapons and at least three escorts. The tower withdrawal rule
still ran first.

* **Together** added the escort to the gun move. The patch is
  `passForm`, called `shipPass` in full games.
* **Follow** kept the gun move intact. A second order sent the escort
  three tiles short of the gap, space permitting (`passTrail`).
* **Rear only** used the second order for at least three escorts
  still outside four tiles of the gap (`passRear`).

The first two variants were tested on the same formations. Their
controls repeat. Do not count those controls as independent fights.

## When reinforcements arrive on schedule

The [engagements](results/classic_crossing_fights.csv) use both
directions, one to three towers, a wall eleven sections long and
a barracks behind it. The army moves under its normal controller.
The defender either starts in place or has reinforcements due
at a fixed time regardless of whether the battery has crossed.
The comparisons span Bronze through Industrial. They include
32 Phalanxes with four Catapults, larger and smaller attacks and
ranged escorts.

Of 152 paired fights per change, 133 reached a different move.
The other 19 supply no evidence about that move. Here are totals
over the 133 affected pairs.

| Outcome | Guns first | Together | Follow |
| --- | ---: | ---: | ---: |
| Towers destroyed | 147 | 147 | 147 |
| Barracks destroyed | 106 | 114 | 112 |
| Attackers lost, including guns | 640 | 596 | 619 |
| Guns lost | 212 | 167 | 176 |
| Military exchange | 8,420 | 21,670 | 18,610 |

All eight extra barracks destroyed by the combined move came
from the light escort tests. In those 24 fights the count rose
from two to ten. Against the defenders already in place, the
same move saved no guns. All the savings came with delayed help.

## What happened in a full game

The [paired games](results/classic_crossing_games.csv) follow
twelve actual openings on ten maps. Each includes the original
order and repeats with one, five and ten extra random draws
after group orders on that update. A repeat must match its own
original through the draw, preserve both first differing commands
and share the draw values across policies.

The [reader](../../tools/classic_ai/pilots/recovery/crossing_orders.py)
checks the passage, accepted moves and first member, then tracks
the same departing roster through upgrades. It subtracts losses
and damage from before the order. It credits structures and enemy
deaths on the last hit by a group member. Military exchange is
the replacement price of enemy troops killed minus our troops lost.
The clock starts at the move. All 48 pairs per variant have five
minutes of follow-up.

| First five minutes, totals | Guns first | Together | Follow |
| --- | ---: | ---: | ---: |
| Attackers lost | 120 | 139 | 130 |
| Lost to towers | 41 | 51 | 50 |
| Guns lost | 21 | 22 | 19 |
| Damage from guns | 586,815 | 506,202 | 546,859 |
| Buildings destroyed | 154 | 128 | 186 |
| Towers destroyed | 25 | 27 | 27 |
| Enemy citizens killed | 176 | 186 | 141 |
| Military exchange | 25,555 | 23,680 | 19,125 |

The escort did better later. Over at most fifteen minutes, the
combined move saved 22 attackers and two guns. The separate move
saved 68 attackers and three guns. The exchange improved by
11,035 and 8,535 respectively. The first comparison had 43 full
windows, the second 42. All others stop at the earlier common
sample. Both moves still reduced gun damage and the number of
enemy citizens killed. The rear-only variant saved one gun over
six unperturbed openings and lost 1,540 in five-minute exchange.

The two big changes each improved one measure of winning. Together
converted five timeouts to wins and two wins to timeouts. Follow
converted two timeouts to wins and one win to a timeout. The
150-minute deadline makes these unresolved games important. The
[delivery lead after losses](../../tools/classic_ai/territory_rows.py)
fell by a mean of 491 and a median of 101 with the combined move.
For the separate move it fell by 1,053 and 223.5. Removing any
one map, including both seats and all repeats on it, left both
totals negative. These numbers describe only games with an opening.

## Recheck the maneuvers

Use the [profile-guided simulator](CLASSIC_GUIDED_BUILDS.md) whose
SHA-256 starts with `c43b19697b56`. Set `sim` to that executable
and `out` to an empty directory, both absolute. In a temporary copy
of this report's checkout restore `data/ai` from `3559de1051`.
Set `report` to the absolute path of **that copy** and run these
commands there. The battle tools locate their data relative to
the scripts. Keep map assets available as for the
[battle harness](CLASSIC_BATTLES.md). Replaying all 608 fights
with that exact AI tree reproduced all ten result tables byte
for byte.

```bash
set -euo pipefail
b="$report/tools/classic_ai/battles"
p="$report/tools/classic_ai/pilots/recovery"
for policy in passForm passTrail; do
    patch -s -F0 -o "$out/$policy.lua" data/ai/classic_lua/siege.lua \
        < "$p/escort_trials/$policy.patch"
    for panel in standing timing size age light; do
        seconds=300
        case $panel in
            standing) seconds=360 ;;
            age|light) seconds=330 ;;
        esac
        dest="$out/$panel-$policy"
        python3 -IB "$b/crossings.py" "$panel" "$dest.json"
        python3 -IB "$b/run.py" "$dest" --exe "$sim" --replay "$dest.json" \
            --trial-siege "$out/$policy.lua" --seconds "$seconds" --jobs 1
        python3 -IB "$b/crossings.py" "$panel" "$dest.csv" --rescore "$dest" --name "$policy"
    done
done
```

Full games use the frozen [muster comparison](CLASSIC_SIEGE_MUSTER.md)
with a `5fcd0c5805` opponent in both arms. In the candidate seat use
`army.lua` and `units.lua` from `3559de1051` plus the zero-draw
Copper marker. Neither seat has the later shoreline change. For
example, replay one pair from the `5fcd0c5805` working directory
with `report` pointing at this report’s checkout and a fresh `out`.

```bash
set -euo pipefail
export EE_AI_EXP=deposits,spending
p="$report/tools/classic_ai/pilots/recovery"
arms="$out/arms"
banks=("$out/seat1" "$out/seat2")
mkdir -p "$arms"/rng{shipPair,shipPass}00 "${banks[@]}"
python3 -IB "$p/copper_roll.py" data/ai/classic_lua/main.lua "$arms/rngshipPair00/main.lua" 0
for f in army units; do
    git show "3559de1051:data/ai/classic_lua/$f.lua" >"$arms/rngshipPair00/$f.lua"
done
cp "$arms"/rngshipPair00/*.lua "$arms/rngshipPass00/"
patch -s -F0 -o "$arms/rngshipPass00/siege.lua" data/ai/classic_lua/siege.lua \
    < "$p/escort_trials/passForm.patch"
play_column() {
    local tag=$1
    python3 -IB tools/classic_ai/local_duel.py "$out/seat2/$tag/1971" --exe "$sim" \
        --seed 1971 --candidate-seat 2 --random-civ --seconds 9000 --candidate "$arms/$tag"
}
for tag in rngshipPair00 rngshipPass00; do play_column "$tag"; done
printf 'seed,seat,offset\n1971,2,0\n' > "$out/starts.csv"
python3 -IB "$p/copper_counterfire.py" "${banks[@]}" "$out/starts.csv" "$out/pair.csv" \
    --baseline shipPair --trial shipPass --modules siege.lua
draws=("$out/pair.csv" "${banks[@]}")
python3 -IB "$p/decision_rolls.py" "${draws[@]}" --prepare "$arms"
for tag in "$arms"/rng*At*00; do play_column "${tag##*/}"; done
python3 -IB "$p/decision_rolls.py" "${draws[@]}" --score "$out/repeats.csv"
python3 -IB "$p/crossing_orders.py" "$out/repeats.csv" "${banks[@]}" >"$out/battle.csv"
python3 -IB "$p/column_effects.py" "$out/effects.csv" --pair "$out/repeats.csv" "$out/battle.csv"
```

Use the seed and seat in the result table for other cases.
For `passTrail` and `passRear`, use the patch and arm with the
same name. Feed the unperturbed pairs directly to the two readers
for `passRear`. The result table records trial minus control.
`s300` refers to the five-minute window, `s900` can end early and
`observed_ms` gives its actual length.
