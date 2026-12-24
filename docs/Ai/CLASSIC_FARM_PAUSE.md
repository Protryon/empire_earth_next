# When the farm is safe to build but the road is dangerous

On [the third playtest map](CLASSIC_FIELD_DISPATCH.md),
the two-minute pause on nearby plots helped in the first
raid. **At five draws the ordinary AI lost 37 citizens
in ten minutes. Waiting on just the same plot reduced that
to 33. Waiting on neighboring plots reduced it to five.**
With mining research the corresponding counts were
42, 32 and five. Both comparisons start at minute 85.58
in the same position.

This is one High-resource map. At five draws the ordinary
AI eventually lost 31 more citizens with the wider pause.
The largest later burst now came at minute 140.27 with
Knights as the leading killer. By then the AI had also
built a larger army. Test this remedy in other towns
and check the defenses around the fields independently.

## What changed

The [single plot](../../tools/classic_ai/pilots/recovery/roll-vacant.patch)
and [nearby plots](../../tools/classic_ai/pilots/recovery/roll-fallow.patch)
trials use accepted repair orders from the food planner
and the periodic building check. The second trial includes
farms within squared tile distance 32 of the target.
From Copper in ordinary games, remember the worker and
plot. Clear the record after an accepted gathering job,
another accepted assignment through these routes, a
conversion or a swap. If the worker dies with a killer
within 120 seconds, look up the farm. Pause new assignments
for 120 seconds only if the site still exists and is
unfinished. The worker can have received other orders
in the meantime. This detects a risk near a recent
assignment and cannot establish that the job caused the
death. Existing builders continue. Neither trial changes
the construction queue or harvesting from completed fields.

The [script tests](../../tools/classic_ai/pilots/recovery/plot_tests.lua)
cover rejected orders, changed jobs, missing and completed
plots, eligibility, distance and expiry.

## All four draws with the wider pause

Start in Prehistory on 1323416794 as P2 against the same
P1 spear bonuses. Use 0, 1, 5 and 10 additional draws at
Copper. Compare each change to its own research policy.
The two research policies have identical control outcomes at
one and ten draws. Do not pool the two sets of four.

| Research | Draws | First change | Deaths in next ten minutes | Total citizen deaths | Final workers | Army | Change in balance |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Ordinary | 0 | None | — | 97 → 97 | 100 → 100 | 28 → 28 | 0 |
| Ordinary | 1 | 101.59 | 26 → 27 | 140 → 160 | 54 → 49 | 7 → 4 | −115 |
| Ordinary | 5 | 85.58 | 37 → 5 | 119 → 150 | 59 → 75 | 9 → 32 | +8,060 |
| Ordinary | 10 | 83.58 | 13 → 10 | 223 → 152 | 46 → 49 | 4 → 8 | +24,325 |
| Mining | 0 | 118.78 | 21 → 17 | 132 → 102 | 55 → 63 | 23 → 41 | +5,579 |
| Mining | 1 | 101.59 | 26 → 27 | 140 → 160 | 54 → 49 | 7 → 4 | −115 |
| Mining | 5 | 85.58 | 42 → 5 | 161 → 117 | 47 → 57 | 17 → 26 | +22,652 |
| Mining | 10 | 83.58 | 13 → 10 | 223 → 137 | 46 → 57 | 4 → 20 | +25,839 |

The ordinary four games had **five fewer citizen deaths
on average but ten more at the median**. The best case
saved 71 citizens. The median gain in balance was 4,030
against a mean of 8,067.5. With mining, deaths fell by
35 on average and 37 at the median. The median balance
gain was 14,115.5 against a mean of 13,488.75. All
eight positions were still behind the opponent in
deliveries after losses at 150 minutes.

| Totals over the four draws | Ordinary | With mining |
| --- | ---: | ---: |
| Citizens killed | 579 → 559 | 656 → 516 |
| Receipts | 223,516 → 237,849 | 200,052 → 227,280 |
| Food | 97,137 → 97,384 | 90,956 → 93,299 |
| Wood | 59,969 → 66,354 | 49,391 → 62,749 |
| Staffed plots across 709 reports | 9,058 → 9,280 | 8,292 → 8,650 |
| Military trade | 17,415 → 18,390 | 19,160 → 22,820 |
| Completed buildings lost, excluding barriers | 93 → 122 | 98 → 123 |
| Completed farms lost | 42 → 47 | 40 → 53 |

In ordinary games 373 of 485 pause checks concerned a
different plot. With mining this happened 440 times out
of 574 checks. The same site can be checked many times.
A check does not count as a saved worker. Neither
research background reached Bronze later on any draw.

Compare [ordinary](results/classic_roll_plot_games.csv)
and [mining](results/classic_roll_plot_ore_games.csv)
for the first trial. The wider trial has
[ordinary games](results/classic_roll_ring_games.csv),
[deaths](results/classic_roll_ring_losses.csv) and
[field reports](results/classic_roll_ring_supplies.csv),
plus [mining games](results/classic_roll_ring_ore_games.csv),
[deaths](results/classic_roll_ring_ore_losses.csv) and
[field reports](results/classic_roll_ring_ore_supplies.csv).

## Reproduction

Start with the [High-resource setup](CLASSIC_MINING_HIGH.md#reproduction)
and its eight games. Keep `work` and the `game` function
for the twelve additional games.

```bash
arm() {
    local name=$1
    shift
    local staging="$work/patch-$name" off dir
    mkdir -p "$staging/classic_lua"
    for patch in "$@"; do
        while read -r file; do
            if [[ ! -f $staging/$file ]]; then cp "$work/classic/${file##*/}" "$staging/$file"; fi
        done < <(awk '/^--- a\/classic_lua\// {print substr($2,3)}' "$p/$patch.patch")
        (cd "$staging" && git apply --no-index --whitespace=error "$p/$patch.patch")
    done
    for off in 00 01 05 10; do
        dir=$work/arms/rng$name$off
        mkdir "$dir"
        cp "$work/arms/rnghome$off/main.lua" "$staging/classic_lua/"*.lua "$dir/"
    done
}
arm vacant roll-vacant
arm vacantm roll-vacant roll-mining
arm fallow roll-fallow
arm fallowm roll-fallow roll-mining
bank=$work/high
for off in 00 05; do
    for tag in vacant vacantm; do
        game "$bank" "rng$tag$off" 1323416794 2 9000
    done
done
for off in 00 01 05 10; do
    for tag in fallow fallowm; do
        game "$bank" "rng$tag$off" 1323416794 2 9000
    done
done
compare() {
    local out=$work/$1 primary=$2 secondary=$3
    shift 3
    local tags=("${primary%%:*}" "${secondary%%:*}") arms=(--arm "$primary" --arm "$secondary")
    if [[ $1 != --offsets ]]; then
        tags+=("${1%%:*}")
        arms+=(--arm "$1")
        shift
    fi
    python3 -I "$p/copper_panel.py" score "$bank" "$out" 1323416794 "$@" "${arms[@]}" --versus "${tags[0]}"
    python3 -I "$p/copper_supplies.py" "$bank" "$out"
    python3 -I "$p/copper_structures.py" "$bank" "$out/games.csv" "$out/structures.csv" --completed --both
    python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" --orders --base "${tags[0]}" --roots "$bank"
    python3 -I "$p/copper_battle_losses.py" "$bank" "$out" "${tags[@]}"
}
a=resource,econ,build,militia
b=$a,research
compare vacantHigh home vacant:$a fallow:$a --offsets 0 5
compare fallowHigh mining:research vacantm:$b fallowm:$b --offsets 0 5
compare ringHigh home fallow:$a --offsets 0 1 5 10
compare ringHighM mining:research fallowm:$b --offsets 0 1 5 10
cmp "$work/vacantHigh/games.csv" docs/Ai/results/classic_roll_plot_games.csv
cmp "$work/vacantHigh/supplies.csv" docs/Ai/results/classic_roll_plot_supplies.csv
cmp "$work/vacantHigh/losses.csv" docs/Ai/results/classic_roll_plot_losses.csv
cmp "$work/fallowHigh/games.csv" docs/Ai/results/classic_roll_plot_ore_games.csv
cmp "$work/fallowHigh/supplies.csv" docs/Ai/results/classic_roll_plot_ore_supplies.csv
cmp "$work/fallowHigh/losses.csv" docs/Ai/results/classic_roll_plot_ore_losses.csv
cmp "$work/ringHigh/games.csv" docs/Ai/results/classic_roll_ring_games.csv
cmp "$work/ringHigh/supplies.csv" docs/Ai/results/classic_roll_ring_supplies.csv
cmp "$work/ringHigh/losses.csv" docs/Ai/results/classic_roll_ring_losses.csv
cmp "$work/ringHigh/structures.csv" docs/Ai/results/classic_roll_ring_structures.csv
cmp "$work/ringHigh/casualties.csv" docs/Ai/results/classic_roll_ring_casualties.csv
cmp "$work/ringHighM/games.csv" docs/Ai/results/classic_roll_ring_ore_games.csv
cmp "$work/ringHighM/supplies.csv" docs/Ai/results/classic_roll_ring_ore_supplies.csv
cmp "$work/ringHighM/losses.csv" docs/Ai/results/classic_roll_ring_ore_losses.csv
cmp "$work/ringHighM/structures.csv" docs/Ai/results/classic_roll_ring_ore_structures.csv
cmp "$work/ringHighM/casualties.csv" docs/Ai/results/classic_roll_ring_ore_casualties.csv
```
