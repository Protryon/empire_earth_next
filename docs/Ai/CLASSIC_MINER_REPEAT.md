# What did the returning miners save?

**Keep Classic's current reassignment rule.** On eight fresh maps
the [two-minute protection](CLASSIC_RETURN_MINERS.md) changed 12
of 32 games. It gained 703 resources of economic lead on average.
The median map broke even. Without one map the mean fell to −124.
The two apparent escapes on that map were defeats when played out.

## Repeat the first job

We ran [the planned repeat](CLASSIC_ROLL_DEVELOPMENT.md#a-returning-miner-and-a-repeated-tree-order)
with unchanged research. Six pairs changed on draws 0 and 5.
We filled in 1 and 10 for all eight maps. The [first job](results/classic_roll_miner_repeat_first.csv)
matches the worker, mine and recent work in the two games before
Classic would have stopped the worker. All 12 had five full
minutes to follow the same worker.

| First five minutes, totals | Ordinary | Protect active miners |
| --- | ---: | ---: |
| Delivered by this worker after two minutes | 15 | 15 |
| Delivered by this worker after five minutes | 94 | 105 |
| Stops, including the first | 39 | 26 |
| Further withdrawals of this worker | 17 | 28 |
| These workers killed | 4 | 1 |
| Town deaths | 105 | 100 |
| Town gold and iron | 4,585 | 4,505 |
| Town food | 9,359 | 9,154 |
| Town wood | 6,008 | 6,153 |
| Town stone | 977 | 714 |
| Total deliveries | 20,929 | 20,526 |

In the [first screen](results/classic_roll_resumemine_first.csv)
the selected miners delivered 45 less while the town gained 249
metal. This time the miners delivered 11 more while the town
lost 80 metal. Across the 22 first jobs, the selected workers
delivered 199 → 165 and the towns delivered 43,905 → 43,435
of all resources. Neither screen establishes that preserving
these orders improves the workers' productivity.

## A few big fights

Across [32 pairs](results/classic_roll_miner_repeat_games.csv)
at matched cutoffs, nine improved on economic lead, three
declined and 20 were identical. Two map averages rose, two
fell and four were flat. The [ordinary draw](results/classic_roll_miner_repeat_influence.csv)
gained 1,318 and the average change in each map's weakest
performance was +1,135. Dropping one draw at a time keeps
the mean positive. Dropping one whole map at a time gives
−124 to +972. Combining these eight maps with the earlier
eight gives +2,675 on average with a flat median map.
The first eight helped choose the rule.

| Map | Lead over four draws, total change | Workers left | Army left | Citizen deaths | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1697 | +25,974 | +114 | +15 | −168 | −3,365 |
| 1698 | +2,552 | −1 | +17 | +1 | +475 |
| 1699 | −1,311 | −33 | +8 | +86 | +9,270 |
| 1700–1703 | 0 | 0 | 0 | 0 | 0 |
| 1704 | −4,714 | −1 | −2 | +10 | +1,895 |
| All eight | +22,501 | +79 | +38 | −71 | +8,275 |

* On 1697 at +10 the first miner delivered **nothing** for
  five minutes either way. Neither town lost a citizen in those
  five minutes. After the first ten minutes the [later losses](results/classic_roll_miner_repeat_losses.csv)
  were 151 → 55. The worst two-minute interval fell from 60
  killed to 21. On 1699 at +10 the later losses went the other
  way, 68 → 136. The later difference includes every decision
  and random draw since the job changed.
* Across all changed games, combat deaths in the first ten
  minutes were 262 → 244. Later deaths were 915 → 862.
  Those dying later while moving were 821 → 719. Of these,
  357 → 242 had a militia move repeating the previous withdrawal
  destination within 12 seconds. The counts identify where to
  investigate [retreat routes](CLASSIC_WITHDRAWAL_SIDES.md).
  They cannot tell us how many would have died with a different
  order.
* Total deposits rose 3,854 and enemy deposits fell 7,372.
  Of the 71 fewer citizens killed, [losses under surplus](results/classic_roll_miner_repeat_food_summary.csv)
  rose by six while the rest fell by 77. [Giving surplus food
  zero value](results/classic_roll_miner_repeat_results.csv)
  still leaves +489 on average and a flat median map.
* Bronze, Dark, Middle and Renaissance arrivals stayed at
  21, 19, 15 and 11. Wins stayed at four. The trial appeared
  to cut defeats from nine to seven at 150 minutes. In the
  [two extended games](results/classic_roll_miner_repeat_extensions.csv)
  on 1697, Classic was still in Copper and fell at 162.8
  and 161.7 minutes. Both policies finished with four wins,
  nine losses and 19 unresolved. The extensions replayed
  the original 150 minutes exactly.

## Reproduction

Use the [guided replay setup](CLASSIC_MINING_REPLAY.md)
through the definition of `game`, including the ordinary
draw scripts. Use the same executable built at `7284b8dc55`.
The first two draws are included in the full run. Compare
Classic against Classic from Prehistoric, Low Continental,
random civilizations, alternating the measured seat by map.

```bash
make_arm() {
    local name=$1
    shift
    local off path patch file
    for off in 00 01 05 10; do
        path="$work/arms/rng$name$off"
        mkdir -p "$path/classic_lua"
        cp "$work/arms/rnghome$off/main.lua" "$path/classic_lua/"
        for patch in "$@"; do
            while read -r file; do
                if [[ ! -f $path/$file ]]; then
                    mkdir -p "$path/$(dirname "$file")"
                    cp "$work/classic/${file#classic_lua/}" "$path/$file"
                fi
            done < <(awk '/^--- a\/classic_lua\// {print substr($2,3)}' "$p/$patch.patch")
            (cd "$path" && git apply --no-index --whitespace=error "$p/$patch.patch")
        done
        for file in "$path/classic_lua/"*; do mv "$file" "$path/"; done
        rmdir "$path/classic_lua"
    done
}
make_arm resumemine roll-resumejob roll-resumemine
lua5.4 "$p/return_jobs_detail_tests.lua" "$work/arms/rngresumemine00/econ.lua" resumemine
for n in {1697..1704}; do
    for off in 00 01 05 10; do
        for tag in home resumemine; do
            game "$work/returnmine" "rng$tag$off" "$n" "$((1 + n % 4 / 2))" 9000
        done
    done
done
for off in 01 10; do
    game "$work/returnmine_long" "rngresumemine$off" 1697 1 18000
done

bank="$work/returnmine"
out="$work/freshJobSeries"
python3 -I "$p/copper_panel.py" score "$bank" "$out" {1697..1704} --offsets 0 1 5 10 \
    --arm home --arm resumemine:econ,militia --versus home
python3 -I "$p/copper_influence.py" "$out" --games "$out/games.csv" --trial resumemine
python3 -I "$p/copper_return_job.py" "$bank" "$out" --trial resumemine
python3 -I "$p/copper_structures.py" "$bank" "$out/games.csv" "$out/structures.csv" --completed --both
python3 -I "$p/copper_supplies.py" "$bank" "$out" --payments --crews
python3 -I "$p/copper_surplus.py" "$out" --study post "$bank" "$out/games.csv" home -
python3 -I "$p/copper_food_losses.py" "$out/food" --study post "$bank" "$out/games.csv" home -
python3 -I "$p/copper_returners.py" "$bank" "$out"
python3 -I "$p/copper_gather_repeats.py" "$bank" "$out"

python3 -I "$p/copper_outcomes.py" "${bank}_long" --pair "$bank" "$out/games.csv" home resumemine > "$out/extensions.csv"
python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" --orders --base home --roots "$bank"

cmp "$work/freshJobSeries/games.csv" docs/Ai/results/classic_roll_miner_repeat_games.csv
cmp "$work/freshJobSeries/influence.csv" docs/Ai/results/classic_roll_miner_repeat_influence.csv
cmp "$work/freshJobSeries/first.csv" docs/Ai/results/classic_roll_miner_repeat_first.csv
cmp "$work/freshJobSeries/structures.csv" docs/Ai/results/classic_roll_miner_repeat_structures.csv
cmp "$work/freshJobSeries/supplies.csv" docs/Ai/results/classic_roll_miner_repeat_supplies.csv
cmp "$work/freshJobSeries/results.csv" docs/Ai/results/classic_roll_miner_repeat_results.csv
cmp "$work/freshJobSeries/pairs.csv" docs/Ai/results/classic_roll_miner_repeat_pairs.csv
cmp "$work/freshJobSeries/returns.csv" docs/Ai/results/classic_roll_miner_repeat_returns.csv
cmp "$work/freshJobSeries/selections.csv" docs/Ai/results/classic_roll_miner_repeat_selections.csv
cmp "$work/freshJobSeries/food/summary.csv" docs/Ai/results/classic_roll_miner_repeat_food_summary.csv
cmp "$work/freshJobSeries/food/food.csv" docs/Ai/results/classic_roll_miner_repeat_food_food.csv
cmp "$work/freshJobSeries/repeats.csv" docs/Ai/results/classic_roll_miner_repeat_repeats.csv
cmp "$work/freshJobSeries/extensions.csv" docs/Ai/results/classic_roll_miner_repeat_extensions.csv
cmp "$work/freshJobSeries/losses.csv" docs/Ai/results/classic_roll_miner_repeat_losses.csv
```
