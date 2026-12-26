# Paying for soldiers while saving for Bronze

The [existing relief rule](CLASSIC_MINE_RESERVES.md) can order a
defender during a shortage. What if we let Classic spend some of the
other resources earlier, even before an attack reaches home?

**Keep testing this idea.** Four extra hires saved citizens early with
no median delay to Bronze on the Low maps. The army also inflicted
fewer losses. The two effects are large enough to investigate separately.
The High opening from game five gave a very different result.

## The purchase

The [trial](../../tools/classic_ai/pilots/recovery/bronze_budget.patch)
runs after ordinary relief had its chance. In Copper, while fully
reserving the Bronze price, find the input with the longest estimated
wait at recent income rates. Cap the wait at twelve income periods.
If it exceeds three periods, look for a requested land soldier who
would spend part of the reserve. For every input the soldier costs,
require enough cash now and enough expected income to restore the
reserve one period ahead of the bottleneck. Leave food for two citizens.
This estimate assumes that production continues.

Use the job-based economy with at least twelve workers including boats.
Stop at a quarter of the population cap or 32 troops, whichever is
lower. Count troops in production toward that limit. Skip the extra
order if four military units are already in production. Try one at a
time at least five seconds apart. The two trials limit these successful
orders to four (`bronzeSpare`) and eight (`bronzeSquad`). An accepted
order counts toward the limit even if the producer goes down.

## After the first extra order

The [initial games](results/classic_bronze_budget_screen.csv) cover 16
Low maps and one High opening. Both policies changed the first order
on the same eight Low maps and the High opening. Repeat each affected
opening with zero, one, five and ten extra random draws at that decision.
The first new order has to be the same purchase. There are eight
independent Low maps here. The four repetitions per map measure
sensitivity to the next rolls.

The [early results](results/classic_bronze_budget_windows.csv) compare
only pairs that both reached the window end. The first number is the
ordinary game with the same draws. Deliveries and military exchange
show mean and median **changes per pair**, in resources. A positive
exchange means the opponent lost more military resources than we did.

| Limit | Minutes | Low pairs | Citizens killed | Deliveries, mean / median | Exchange, mean / median |
|---|---:|---:|---:|---:|---:|
| 4 | 15 | 32 | 485 → 326 | +127 / +218.5 | +59 / −45 |
| 4 | 30 | 29 | 851 → 650 | +274 / +419 | −210 / −370 |
| 8 | 15 | 32 | 485 → 343 | +58 / +121 | +13 / −25 |
| 8 | 30 | 30 | 870 → 602 | +466 / +297.5 | −587 / −522.5 |

In the 30-minute comparisons with four hires, we lost 230 less in
troops while the enemy lost 6,330 less. With eight hires we lost 4,435
more and the enemy lost 13,185 less. **Three quarters of that second
decline came from doing less damage.** Losses to archers rose by 6,315
and losses to guard towers rose by 3,370. Losses to infantry fell by
7,020. These are the killers of all our military casualties during the
window. A training receipt alone cannot tell us who killed a recruit.

## How much survived to the end?

The [game totals](results/classic_bronze_budget_games.csv) use the
last common sample of each pair. With different finish times, the
same control can contribute different amounts to the two comparisons.
Use each row's own paired baseline. Each result column uses the actual
end of the game, up to 150 minutes. A time limit counts separately.

| Low, 32 pairs | Four hires | Eight hires |
|---|---:|---:|
| Outcomes, wins / losses / limits | 8 / 4 / 20 → 8 / 4 / 20 | 8 / 4 / 20 → 6 / 3 / 23 |
| Reached Bronze | 29 → 31 | 29 → 31 |
| Median time change when both reached Bronze | 0 s in 29 pairs | +11 s in 28 pairs |
| Citizens killed | 3,623 → 3,272 | 3,515 → 2,934 |
| Delivery change, mean / median | −634 / −1,040.5 | +294 / −146 |
| Military exchange change, mean / median | −1,150 / −655 | −1,331 / −1,730 |
| Net change, mean / median | +1,245 / −246 | +1,170 / −2,201.5 |

Net combines the delivery lead with the military and citizen exchanges.
A few large gains pull up both means. With either limit the military
exchange fell on seven of eight maps after summing the four draws on
each map. Only 2770 improved. The citizen benefits were concentrated
too. On 2768 and 2775 the eight-hire rule saved 610 citizens combined.
On 2773 it cost another 117.

On the four High comparisons the ordinary side lost 48 workers in
the first 15 minutes. The four-hire side lost 93 and the eight-hire
side lost 58. Both policies ended with smaller armies and lower
median deliveries. The four-hire policy delayed Bronze by a median
188 seconds and the eight-hire policy by 251 seconds. One High map
can't tell us how common this reversal is.

## Reproduce the comparison

Use the [farm trial setup](CLASSIC_FARM_CAPACITY.md) at `c0169caea9`
with the same PGO executable beginning `ad6d5443232b`. Both sides play
Classic from Prehistoric. Only the tested seat gets the safe field
count and the draw marker. Change only `units.lua` for the purchase
experiment. In the following Bash example `report` points to the
checkout containing these tools, `out` to a fresh absolute directory
and `sim` to the executable. Run the High opening separately with
seed 336257649, seat two and the High flags in the farm study.

```bash
set -euo pipefail
export EE_AI_EXP=deposits,spending
p="$report/tools/classic_ai/pilots/recovery"
a="$out/arms"
banks=("$out/seat1" "$out/seat2")
flags=(--random-civ)
seeds=({2760..2775})
mkdir -p "${banks[@]}" "$a"/rng{safePlots,bronzeSpare,bronzeSquad}00
python3 -IB "$p/copper_roll.py" data/ai/classic_lua/main.lua "$a/rngsafePlots00/main.lua" 0
patch -s -F0 -o "$a/rngsafePlots00/econ.lua" data/ai/classic_lua/econ.lua <"$p/escort_trials/safePlots.patch"
for arm in bronzeSpare bronzeSquad; do
    cp "$a/rngsafePlots00/"*.lua "$a/rng${arm}00/"
done
patch -s -F0 -o "$a/rngbronzeSpare00/units.lua" data/ai/classic_lua/units.lua <"$p/bronze_budget.patch"
sed 's/(um.reserve_hires or 0) >= 4/(um.reserve_hires or 0) >= 8/' \
    "$a/rngbronzeSpare00/units.lua" >"$a/rngbronzeSquad00/units.lua"
play_budget() {
    local seed=$1 seat=$2 tag=$3
    local dest=${banks[seat-1]}/$tag/$seed
    if [[ -s "$dest/report.json" ]]; then return; fi
    python3 -IB tools/classic_ai/local_duel.py "$dest" --seed "$seed" --seconds 9000 \
        --exe "$sim" "${flags[@]}" --candidate-seat "$seat" --candidate "$a/$tag"
}
echo seed,seat,offset >"$out/starts.csv"
for seed in "${seeds[@]}"; do
    seat=$((1 + seed % 2))
    echo "$seed,$seat,0" >>"$out/starts.csv"
    for arm in safePlots bronzeSpare bronzeSquad; do
        play_budget "$seed" "$seat" "rng${arm}00"
    done
done
for trial in bronzeSpare bronzeSquad; do
    python3 -IB "$p/copper_counterfire.py" "${banks[@]}" "$out/starts.csv" "$out/$trial.csv" \
        --baseline safePlots --trial "$trial" --modules units.lua --from-start
    args=("$out/$trial.csv" "${banks[@]}" --counts 0 1 5 10)
    python3 -IB "$p/bronze_pairs.py" "${args[@]}" --prepare "$a" >"$out/decisions"
    while read -r seed seat ms; do
        for n in 1 5 10; do
            for arm in safePlots "$trial"; do
                play_budget "$seed" "$seat" "rng${arm}At${ms}R${n}00"
            done
        done
    done <"$out/decisions"
    python3 -IB "$p/bronze_pairs.py" "${args[@]}" --score "$out/$trial"
done
```

The [saved games](results/classic_bronze_budget_saves.csv) also test
restarting near the decision on five maps. Their windows start at
`start_ms`, sometimes several minutes before the purchase at `draw_ms`.
They serve as replay checks. Do not add them to the sample above.
[Bronze reserve](../../tools/classic_ai/pilots/recovery/bronze_reserve.py)
checks the ordinary replay and the successful order immediately before
each receipt. Its tick count repeats on each window of that replay.
The [other 55 histories](results/classic_bronze_budget_histories.csv)
matched the uninterrupted simulations for 112,684 ticks in total.
The shorter final observation on 2775 lasts 19 minutes.
