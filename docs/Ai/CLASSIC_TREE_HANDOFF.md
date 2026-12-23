# When a woodcutter enters a building

Classic remembered a trip to a tree even after sending the
worker to upgrade a building. If the worker had recently been
hit, the building could take them off the map and the script
could still receive a loss with an enemy's name. Two reported
losses on one tree within 90 seconds make Classic avoid it
for two minutes. A building upgrade could supply either one.

In [the original 32 Low games](CLASSIC_ATTACKER_TILE.md),
nine of 852 woodcutter loss reports came from off the map.
Four orders depended on the extra warning time, all on 968.
The loader and the policy have separate jobs. With the
loader fixed, an old script makes the same mistake on both
sides of a save.

## Default

In [civ.lua](../../data/ai/classic_lua/civ.lua), clear the
previous tree for each member of a crew when the game
accepts the **entire** garrison order. A partial count
cannot identify which workers changed jobs. Keep their
records in that case. Refused orders, unrelated workers,
and warnings from earlier losses stay untouched. A later
accepted order to gather wood starts a new trip as usual.
The change uses the existing crew loop and needs no new
scan or saved state.

## What changed

We replayed all seven affected seats from Prehistoric,
Classic against Classic, through 150 minutes or game end.
These maps were selected for the bug. They do not give an
independent estimate of win rate.

| Events in both seats | [Before](results/classic_pressure_tripselfplan.csv) | [After](results/classic_pressure_tripcrewtrip.csv) |
|---|---:|---:|
| Off-map removals with an enemy named | 38 | 36 |
| Reported losses on the way to wood | 196 | 181 |
| Of those, removals off the map | 9 | 0 |
| Warnings lasting longer due to those removals | 4 | 0 |
| Redirects during the extra time | 4 | 0 |

On 951, 952, 956, 961, 966 and 969 all 61,154 recorded
simulation checks stayed identical. On 951 and 952, the
next real loss on the tree no longer started a warning.
The decision audit reconstructs the expected warning
times from the remaining losses and requires the same
orders, stocks and opponent messages on identical ticks.

On 968 the first changed order at 6,982,388 ms sent worker
16780588 to tree 332 instead of 365. The first different
simulation check followed at 6,983,186 ms. In the
[minute 108–119 branch](results/classic_pressure_trip968.csv),
the changed seat lost one more citizen, lost two fewer
soldiers and deposited 30 less wood. Earlier false reports
in the full game had yet to change any orders.

| 968, P1 at 150 minutes | Before | After |
|---|---:|---:|
| Citizens killed in combat | 175 | 145 |
| Workers left | 61 | 69 |
| Soldiers killed | 219 | 223 |
| Soldiers left | 13 | 4 |
| Deposits | 74,939 | 79,350 |
| Wood | 24,368 | 27,002 |
| Military exchange in resources | +1,005 | +925 |

Both runs reached the time limit. The [seven games](results/classic_pressure_tripall.csv)
and [matched spending](results/classic_pressure_tripall_spend.csv)
show no change in outcomes or final epochs. The smaller
army on 968 matters. The reason for the change is the
incorrect attribution of a worker's removal to the tree.

## Reproduction

Use the frozen runner, scripts, `play_pressure`,
`alert_branch` and `alert_rows` from the
[early response setup](CLASSIC_EARLY_RESPONSE.md#reproduction).
Set `bin` to the release directory and `work` to a fresh
directory. Use the [dispatch test](../../tools/classic_ai/pilots/recovery/capitol_dispatch_tests.lua)
with the current `civ.lua` and arguments `direct trip`.

```bash
set -eo pipefail
export EE_AI_EXP=deposits,spending
p=tools/classic_ai/pilots/recovery
group_base 17d6711a3e
exe=$bin/ee-sim-013c27381a
game=$work/onward
args=(--audit-handoff --label crewtrip --module civ.lua)
for n in 951 952 956 961 966 968 969; do
    seat=2
    if [[ $n == 961 || $n == 968 ]]; then seat=1; fi
    for tag in selfplan crewtrip; do
        play_pressure "$game" "$tag" "$n" "$seat" 9000
    done
    args+=(--pair "$game/selfplan/$n" "$game/crewtrip/$n")
done
python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$work/tripall.csv"
python3 -I "$p/matched_spending.py" "${args[@]}" >"$work/tripall_spend.csv"
for tag in selfplan crewtrip; do
    python3 -I "$p/cutter_losses.py" --warnings "$game/$tag/"{951,952,956,961,966,968,969} >"$work/trip$tag.csv"
done
play_pressure "$work/mendhome" selfplan 968 1 7140 6480000
branch=$work/eyeTrip/crewtrip/968
alert_branch "$work/mendhome/selfplan/968" "$branch" crewtrip 1 6480000 7140
positions=(--trial crewtrip "$branch")
alert_rows trip968
for name in tripall tripall_spend tripselfplan tripcrewtrip trip968; do
    cmp "$work/$name.csv" "docs/Ai/results/classic_pressure_$name.csv"
done
```

On a fresh full run with the new crew rule, both reloads
matched the uninterrupted game through 9,000,131 ms.
The first, at 6,900,251 ms, provided 2,456 checks. The
second, at 6,960,101 ms, provided 2,386. The uninterrupted
trace matched the trial without saves at all 10,544 checks.

```bash
mkdir -p "$work/tripReload/crewtrip"
repeat=$work/tripReload/crewtrip/968
python3 -I "$runner/tools/classic_ai/local_duel.py" "$repeat" --exe "$exe" \
    --seed 968 --seconds 9000 --incumbent "$base" --random-civ \
    --verify-save-at-ms 6900000 6960000 --candidate-seat 1 \
    --candidate "$work/scripts/crewtrip/classic_lua"
cmp "$game/crewtrip/968/ticks" "$repeat/ticks"
for ms in 6900000 6960000; do test -s "$repeat/resume-$ms/verified.json"; done
```
