# Protecting a miner or woodcutter from the next reassignment

The [late wood trial](CLASSIC_CUTTER_REPAIRS.md) follows the same
citizen in both games when no alternate tree was available.

The [fresh repeat](CLASSIC_MINER_REPEAT.md) found no
consistent delivery gain. Both apparent saves ended in
defeat after the original cutoff.

**Repeat the miner test on new maps and leave the wood rule
alone.** After a withdrawal, keeping an active miner on the
job changed only ten of 32 pairs. The town gained metal
in the first five minutes and gained economic lead in nine
of those ten games. The protected workers themselves
delivered less. There are too few cases to explain that
difference yet.

Giving a woodcutter two minutes after an order back to
the same tree cut repeated orders 63%. The workers brought
in more wood in the first five minutes, but total income
fell over the games. Seven of eight maps had more citizen
deaths. The loss in economic lead persists after dropping
any single map.

## The same worker and the rest of the town

After the [broader test](CLASSIC_RETURN_JOB.md), we
[separated two problems](CLASSIC_ROLL_DEVELOPMENT.md#a-returning-miner-and-a-repeated-tree-order).
Each rule can block further transfers from that resource
list in the current assignment pass. Waiting workers can
still be moved and danger orders still apply.

* [Miners](../../tools/classic_ai/pilots/recovery/roll-resumemine.patch)
  get two minutes after a militia withdrawal if actively
  gathering at a mine of the right type and the town
  still wants some workers on that metal.
* [Woodcutters](../../tools/classic_ai/pilots/recovery/roll-repeatwood.patch)
  get two minutes after being stopped while actively
  cutting and immediately assigned to that exact tree again.
  This can occur without any previous withdrawal.

For each trial, match the first skipped stop to the
same worker in ordinary play. Compare the following
five minutes up to the common cutoff. All values in
each column are totals for the corresponding cases.
The two comparisons have their own controls.

| Measure | [Ordinary → wood rule](results/classic_roll_repeatwood_first.csv) | [Ordinary → miner rule](results/classic_roll_resumemine_first.csv) |
| --- | ---: | ---: |
| First changes | 28 | 10 |
| Delivered by this worker in two minutes | 90 → 285 | 0 → 15 |
| Delivered by this worker in five minutes | 600 → 735 | 105 → 60 |
| Stops of this worker, including the first | 61 → 16 | 21 → 7 |
| Further withdrawals of this worker | 8 → 12 | 14 → 35 |
| Deaths of these workers | 1 → 0 | 0 → 2 |
| All citizens lost in these minutes | 54 → 44 | 43 → 49 |
| Town's metal receipts | 25,050 → 24,519 | 5,383 → 5,632 |
| Wood | 25,740 → 28,145 | 5,800 → 5,224 |
| Food | 31,156 → 30,482 | 10,488 → 10,778 |
| Stone | 5,469 → 4,969 | 1,305 → 1,275 |
| Total deliveries | 87,415 → 88,115 | 22,976 → 22,909 |

The first wood comparison used 1649–1652 at zero and five
extra draws. Six changed. The first workers delivered
135 versus 120. The town received 360 more wood and 150
less overall. The first ten mining comparisons included
two selected cases on 1650 and 1656. Only four changed.
The first workers delivered 30 with either rule. Complete
all four draws on all eight maps to get the table above.

## Which orders repeat?

In the [ordinary games of the earlier test](results/classic_roll_return_job_repeats.csv)
there were 19,542 stops after a gather order from Copper
onward. Of those, 17,505 were followed immediately in the
same tick by another accepted gather order. Fully 9,046
returned to the same target, 8,569 without a delivery
since the preceding order. Of those 9,046, 7,572 were
within twelve seconds of the preceding assignment.

At the [wood comparison cutoff](results/classic_roll_repeatwood_repeats.csv)
the same-target count fell from 9,108 to 3,409. Workers
with at least ten such repeats fell from 228 to 18 when
counted once per game. This includes all resources.
Even with fewer interruptions, the fraction of withdrawal
windows followed by a delivery within five minutes fell
from [2,774 of 4,719 to 2,948 of 5,205](results/classic_roll_repeatwood_returns.csv).
In the miner test it rose from [2,779 of 4,734 to 2,889 of 4,749](results/classic_roll_resumemine_returns.csv).
These windows can overlap and the workers can change.

## Did a few games decide the result?

On each of 1649–1656 use the same rotating seat for both
tests. Start Classic versus Classic in Prehistoric on
Low Continental with random civilizations, using the
[guided build](CLASSIC_GUIDED_BUILDS.md) of `7284b8dc55`.
Take 0, 1, 5 and 10 extra draws at Copper. Compare each
trial with ordinary play at the last report shared across
those eight runs per map up to 150 minutes. The cutoff
can differ between trials.

| Measure | [Wood rule](results/classic_roll_repeatwood_influence.csv) | [Miner rule](results/classic_roll_resumemine_influence.csv) |
| --- | ---: | ---: |
| Mean change in delivery lead after losses | −5,266 | +4,647 |
| Median map change | −177 | +2,844 |
| Median pair change | 0 | 0 |
| Median among changed pairs | −1,507 | +11,770 |
| Ordinary draws only, mean | −11,122 | +6,650 |
| Change in mean of weakest draws | −7,645 | +3,363 |
| Maps better / worse / tied | 3 / 4 / 1 | 5 / 0 / 3 |
| Pairs better / worse / tied | 13 / 15 / 4 | 9 / 1 / 22 |
| Mean after dropping one map | −7,120 to −1,976 | +3,198 to +5,311 |
| Mean with free surplus food on both sides | −3,646 | +2,957 |

With free surplus food, [wood](results/classic_roll_repeatwood_results.csv)
still lost at least 2,301 after dropping any map and
[miners](results/classic_roll_resumemine_results.csv)
still gained at least 2,411. The opposite signs are
consistent with the longer run of deliveries and military
losses in the table below. The numbers are totals over
32 games per side.

| Measure | [Ordinary → wood rule](results/classic_roll_repeatwood_games.csv) | [Ordinary → miner rule](results/classic_roll_resumemine_games.csv) |
| --- | ---: | ---: |
| Metal delivered | 746,618 → 725,561 | 747,042 → 765,347 |
| All resources delivered | 3,003,622 → 2,883,117 | 3,004,875 → 3,091,897 |
| Opponent's deliveries | 3,111,367 → 3,136,804 | 3,116,798 → 3,045,087 |
| Military exchange | +28,515 → +23,505 | +28,980 → +12,335 |
| Completed buildings lost except barriers | 735 → 823 | 743 → 770 |
| Citizen deaths | 1,591 → 1,916 | 1,602 → 1,663 |
| Workers left | 3,738 → 3,512 | 3,738 → 3,958 |
| Army left | 1,288 → 1,228 | 1,288 → 1,335 |

* [Wood](results/classic_roll_repeatwood_food_summary.csv)
  lost 136 more citizens with abundant food and 189 more
  outside that state. The worst economic result was
  1655 P2 at zero draws, a loss of 83,435. Our receipts
  fell by 37,646 while the other town gained 44,109.
  Military exchange improved 2,470 in that game.
* [Miners](results/classic_roll_resumemine_food_summary.csv)
  lost 163 more during abundance and 102 fewer outside it.
  On 1654 alone, deaths rose 106, including 86 at ten
  extra draws. Omitting 1654 gives 45 fewer overall.
  Under the stricter condition of both games having
  abundant food in the same period, 84 more died while
  both did, 38 fewer in mixed periods and 15 more when
  neither did. Both first miners killed were on 1654.

The only unilateral timeout was ordinary Classic on 1654
P2 at one extra draw versus the wood rule. It [also lost](results/classic_roll_repeatwood_extensions.csv)
on extension, with all 10,544 prior tick checks and 64,378
events matching. This leaves four losses, no wins and
28 unresolved under every policy. Check [new maps](CLASSIC_ROLL_DEVELOPMENT.md#repeat-the-miner-test-away-from-the-first-maps)
before combining the miner change with other rules.

## Reproduction

Use the [mining setup](CLASSIC_MINING_REPLAY.md#reproduction)
through the end of `game` with a fresh directory, a Lua 5.4
interpreter and the pinned guided executable. The earlier
test supplies the cutoff table for counting its ordinary
repeats. Use the same `repeat` games as that test or rerun
the ordinary players below.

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
make_arm repeatwood roll-repeatwood
make_arm resumemine roll-resumejob roll-resumemine
for tag in repeatwood resumemine; do
    lua5.4 "$p/return_jobs_detail_tests.lua" "$work/arms/rng${tag}00/econ.lua" "$tag"
done
for n in {1649..1656}; do
    for off in 00 01 05 10; do
        for tag in home repeatwood resumemine; do
            game "$work/repeat" "rng$tag$off" "$n" "$((1 + n % 4 / 2))" 9000
        done
    done
done
game "$work/repeat_long" rnghome01 1654 2 18000

bank="$work/repeat"
mkdir "$work/jobsAll"
cp docs/Ai/results/classic_roll_return_job_games.csv "$work/jobsAll/games.csv"
python3 -I "$p/copper_gather_repeats.py" "$bank" "$work/jobsAll"

out="$work/treeReturnScores"
python3 -I "$p/copper_panel.py" score "$bank" "$out" {1649..1656} --offsets 0 1 5 10 \
    --arm home --arm repeatwood:econ --versus home
python3 -I "$p/copper_outcomes.py" "${bank}_long" --pair "$bank" "$out/games.csv" home repeatwood > "$out/extensions.csv"
python3 -I "$p/copper_influence.py" "$out" --games "$out/games.csv" --trial repeatwood
python3 -I "$p/copper_return_job.py" "$bank" "$out" --trial repeatwood
python3 -I "$p/copper_structures.py" "$bank" "$out/games.csv" "$out/structures.csv" --completed --both
python3 -I "$p/copper_supplies.py" "$bank" "$out" --payments --crews
python3 -I "$p/copper_surplus.py" "$out" --study post "$bank" "$out/games.csv" home -
python3 -I "$p/copper_food_losses.py" "$out/food" --study post "$bank" "$out/games.csv" home -
python3 -I "$p/copper_returners.py" "$bank" "$out"
python3 -I "$p/copper_gather_repeats.py" "$bank" "$out"

out="$work/metalsReturnScores"
python3 -I "$p/copper_panel.py" score "$bank" "$out" {1649..1656} --offsets 0 1 5 10 \
    --arm home --arm resumemine:econ,militia --versus home
python3 -I "$p/copper_influence.py" "$out" --games "$out/games.csv" --trial resumemine
python3 -I "$p/copper_return_job.py" "$bank" "$out" --trial resumemine
python3 -I "$p/copper_structures.py" "$bank" "$out/games.csv" "$out/structures.csv" --completed --both
python3 -I "$p/copper_supplies.py" "$bank" "$out" --payments --crews
python3 -I "$p/copper_surplus.py" "$out" --study post "$bank" "$out/games.csv" home -
python3 -I "$p/copper_food_losses.py" "$out/food" --study post "$bank" "$out/games.csv" home -
python3 -I "$p/copper_returners.py" "$bank" "$out"
python3 -I "$p/copper_gather_repeats.py" "$bank" "$out"

cmp "$work/jobsAll/repeats.csv" docs/Ai/results/classic_roll_return_job_repeats.csv
cmp "$work/treeReturnScores/games.csv" docs/Ai/results/classic_roll_repeatwood_games.csv
cmp "$work/treeReturnScores/influence.csv" docs/Ai/results/classic_roll_repeatwood_influence.csv
cmp "$work/treeReturnScores/extensions.csv" docs/Ai/results/classic_roll_repeatwood_extensions.csv
cmp "$work/treeReturnScores/first.csv" docs/Ai/results/classic_roll_repeatwood_first.csv
cmp "$work/treeReturnScores/structures.csv" docs/Ai/results/classic_roll_repeatwood_structures.csv
cmp "$work/treeReturnScores/supplies.csv" docs/Ai/results/classic_roll_repeatwood_supplies.csv
cmp "$work/treeReturnScores/results.csv" docs/Ai/results/classic_roll_repeatwood_results.csv
cmp "$work/treeReturnScores/pairs.csv" docs/Ai/results/classic_roll_repeatwood_pairs.csv
cmp "$work/treeReturnScores/returns.csv" docs/Ai/results/classic_roll_repeatwood_returns.csv
cmp "$work/treeReturnScores/selections.csv" docs/Ai/results/classic_roll_repeatwood_selections.csv
cmp "$work/treeReturnScores/food/summary.csv" docs/Ai/results/classic_roll_repeatwood_food_summary.csv
cmp "$work/treeReturnScores/food/food.csv" docs/Ai/results/classic_roll_repeatwood_food_food.csv
cmp "$work/treeReturnScores/repeats.csv" docs/Ai/results/classic_roll_repeatwood_repeats.csv
cmp "$work/metalsReturnScores/games.csv" docs/Ai/results/classic_roll_resumemine_games.csv
cmp "$work/metalsReturnScores/influence.csv" docs/Ai/results/classic_roll_resumemine_influence.csv
cmp "$work/metalsReturnScores/first.csv" docs/Ai/results/classic_roll_resumemine_first.csv
cmp "$work/metalsReturnScores/structures.csv" docs/Ai/results/classic_roll_resumemine_structures.csv
cmp "$work/metalsReturnScores/supplies.csv" docs/Ai/results/classic_roll_resumemine_supplies.csv
cmp "$work/metalsReturnScores/results.csv" docs/Ai/results/classic_roll_resumemine_results.csv
cmp "$work/metalsReturnScores/pairs.csv" docs/Ai/results/classic_roll_resumemine_pairs.csv
cmp "$work/metalsReturnScores/returns.csv" docs/Ai/results/classic_roll_resumemine_returns.csv
cmp "$work/metalsReturnScores/selections.csv" docs/Ai/results/classic_roll_resumemine_selections.csv
cmp "$work/metalsReturnScores/food/summary.csv" docs/Ai/results/classic_roll_resumemine_food_summary.csv
cmp "$work/metalsReturnScores/food/food.csv" docs/Ai/results/classic_roll_resumemine_food_food.csv
cmp "$work/metalsReturnScores/repeats.csv" docs/Ai/results/classic_roll_resumemine_repeats.csv
```
