# Should a guard chase someone threatening a worker?

**Keep testing the exception on fresh maps.** A strict
[limit on pursuit](CLASSIC_GUARD_AND_RETREAT.md) improved
the value of the military exchange but cost 394 citizen
deaths in 32 comparisons. Allowing a chase when a worker
is in danger recovered 358 of those deaths. It kept
the gain in the military exchange in aggregate. Military
value by itself still fell on four of the eight maps
relative to ordinary play.

## What the guard sees

[The original limit](../../tools/classic_ai/pilots/recovery/roll-boundary.patch)
applies to a land guard at a home post. From Copper it
ignores enemies outside the town's claim, even for a
fight already underway. [The exception](../../tools/classic_ai/pilots/recovery/roll-nearhand.patch)
keeps an armed enemy in the usual target order if a
friendly citizen is within that enemy's weapon range,
rounded down to whole tiles, plus three tiles. An
unarmed enemy still drops out. This leaves the outpost
and raid rules alone.

Use [the planned comparison](CLASSIC_ROLL_DEVELOPMENT.md#keep-a-threat-to-a-worker-in-the-guards-target-list)
on 1633–1640 with the same Low Continental settings,
random civilizations and rotating seat as before.
Classic starts in Prehistoric on both sides. The tested
player takes zero, one, five or ten extra random draws
at Copper. The first eight comparisons against the
strict limit changed orders in five. Finish all draws
and include unchanged games.

## How much changed?

Use the last common economic report per map through
minute 150 across all three policies. Each map gets
one vote in the median of map averages. A pair keeps
the map, player and draw count fixed. Positive resource
lead changes favor the exception. A positive change in
own citizen deaths is a cost.

| Exception minus reference | [Ordinary play](results/classic_roll_pursue_influence.csv) | [Strict limit](results/classic_roll_pursue_over_influence.csv) |
| --- | ---: | ---: |
| Pairs with changed orders | 28 / 32 | 22 / 32 |
| Resource lead, mean | +5,671 | +5,991 |
| Median map | +4,843 | +5,761 |
| Median pair, all / changed | +6,724 / +9,320 | +1,365 / +6,636 |
| Positive / negative maps | 6 / 1 | 7 / 0 |
| Positive / negative pairs | 20 / 8 | 17 / 5 |
| Mean after omitting one map | +3,718 to +7,527 | +5,071 to +6,847 |
| Military exchange, mean / median map | +709 / −18 | +29 / +113 |
| Extra own deaths, mean / median map | +1.13 / +0.38 | −11.19 / −11.38 |
| Workers left, mean / median map | +3.16 / −0.38 | +7.31 / +6.63 |
| Troops left, mean / median map | +6.69 / +7.38 | +9.69 / +10.00 |

Against ordinary play the exception gained 3,320 gold
and 5,006 iron across the [32 comparisons](results/classic_roll_pursue_games.csv).
It increased own deliveries by 65,629, reduced the
opponent's by 75,620 and left 101 more workers and
214 more troops. The opponent lost 230 more citizens.
The overall position still favored the opponent on
average. All policies lost on every draw on 1634 before
the first change. The remaining 28 games per policy
ran to the time limit. No unilateral cap needed
an extension.

## Where the deaths changed

Count from the first changed order against each
reference. Use the first ten minutes and the remaining
time separately. Each comparison has its own first
change, so the exposed populations differ.

| Own deaths | [Ordinary → exception](results/classic_roll_pursue_places.csv) | [Strict → exception](results/classic_roll_pursue_over_places.csv) |
| --- | ---: | ---: |
| First ten minutes | 64 → 65 | 128 → 116 |
| Later | 1,036 → 1,071 | 934 → 588 |
| During food surplus | 813 → 839 | 908 → 601 |
| Outside food surplus | 287 → 297 | 154 → 103 |
| At town distance through 12, change | +58 | −112 |
| Distance 13–24, change | −77 | −187 |
| Distance 25 or more, change | +55 | −59 |
| No friendly soldier within ten tiles, change | +16 | −259 |
| Moving, change | +17 | −259 |

Most of the saving against the strict limit came after
ten minutes. The initial change could affect later
battles in many ways. We cannot assign those deaths
to particular chases. Against ordinary play, deaths
near town and far from it rose even though deaths in
the intermediate band fell.

Use the [food test](CLASSIC_FOOD_SURPLUS.md) on deliveries
and losses for both sides. At zero value for surplus
food the exception still gained
[3,616 on average and 3,162 on the median map](results/classic_roll_pursue_results.csv)
against ordinary play. Against the strict limit the
[gains were 2,919 and 3,511](results/classic_roll_pursue_vs_results.csv).
The exception met the criteria for a [fresh check](CLASSIC_ROLL_DEVELOPMENT.md#retest-guards-who-can-still-protect-a-nearby-worker).
The same maps motivated the exception, so this test
alone gives little evidence about new opponents.

## Reproduction

Start with [the pinned setup](CLASSIC_MINING_REPLAY.md#reproduction)
through the definition of `game`. Use the [guided build](CLASSIC_GUIDED_BUILDS.md)
of `7284b8dc55`. The earlier retreat patch supplies
a second group script for [the Lua checks](../../tools/classic_ai/pilots/recovery/boundary_tests.lua).
For `boundary` and `nearhand` run those checks with
the candidate `lib/groups.lua`, the `slip` version of
that file and the candidate name in that order.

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
make_arm boundary roll-boundary
make_arm slip raidlate
make_arm nearhand roll-boundary roll-nearhand
for n in {1633..1640}; do
    for off in 00 01 05 10; do
        for tag in home boundary nearhand; do
            game "$work/boundary" "rng$tag$off" "$n" "$((1 + n % 4 / 2))" 9000
        done
    done
done

bank="$work/boundary"
out="$work/workerGuard"
arms=(--arm home --arm boundary:lib/groups --arm nearhand:lib/groups)
python3 -I "$p/copper_panel.py" score "$bank" "$out" {1633..1640} "${arms[@]}" --versus home
python3 -I "$p/copper_panel.py" score "$bank" "$out/over" {1633..1640} "${arms[@]}" --versus boundary
pairs=()
for a in home boundary;do
    pairs+=(--pair "$bank" "$out/games.csv" "$a" nearhand)
done
python3 -I "$p/copper_outcomes.py" "${bank}_long" "${pairs[@]}" >"$out/extensions.csv"
python3 -I "$p/copper_surplus.py" "$out" --study pursuit "$bank" "$out/games.csv" home -
python3 -I "$p/copper_structures.py" "$bank" "$out/games.csv" "$out/structures.csv" --completed --both
python3 -I "$p/copper_sorties.py" "$bank" "$out"
for a in home boundary; do
    d=$out
    if [[ $a == boundary ]];then d=$out/over;fi
    python3 -I "$p/copper_influence.py" "$d" --games "$d/games.csv" --base "$a" --trial nearhand
    python3 -I "$p/copper_casualties.py" "$d/losses.csv" "$d/games.csv" --orders --base "$a" --roots "$bank"
    python3 -I "$p/copper_loss_places.py" "$bank" "$d"
done
wc -l "$out"/*.csv
python3 -I "$p/copper_surplus.py" "$out/over" --study borders "$bank" "$out/games.csv" boundary -
cmp "$work/workerGuard/games.csv" docs/Ai/results/classic_roll_pursue_games.csv
cmp "$work/workerGuard/influence.csv" docs/Ai/results/classic_roll_pursue_influence.csv
cmp "$work/workerGuard/over/games.csv" docs/Ai/results/classic_roll_pursue_over_games.csv
cmp "$work/workerGuard/over/influence.csv" docs/Ai/results/classic_roll_pursue_over_influence.csv
cmp "$work/workerGuard/structures.csv" docs/Ai/results/classic_roll_pursue_structures.csv
cmp "$work/workerGuard/sorties.csv" docs/Ai/results/classic_roll_pursue_sorties.csv
cmp "$work/workerGuard/results.csv" docs/Ai/results/classic_roll_pursue_results.csv
cmp "$work/workerGuard/pairs.csv" docs/Ai/results/classic_roll_pursue_pairs.csv
cmp "$work/workerGuard/places.csv" docs/Ai/results/classic_roll_pursue_places.csv
cmp "$work/workerGuard/over/places.csv" docs/Ai/results/classic_roll_pursue_over_places.csv
cmp "$work/workerGuard/over/losses.csv" docs/Ai/results/classic_roll_pursue_over_losses.csv
cmp "$work/workerGuard/losses.csv" docs/Ai/results/classic_roll_pursue_losses.csv
cmp "$work/workerGuard/over/results.csv" docs/Ai/results/classic_roll_pursue_vs_results.csv
cmp "$work/workerGuard/over/pairs.csv" docs/Ai/results/classic_roll_pursue_vs_pairs.csv
```
