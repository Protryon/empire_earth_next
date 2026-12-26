# Keeping woodcutters out of naval fire

On map 1973 a town with 33,282 wood sent **363 different citizens**
to the same tree in just over twenty game minutes. A ship was in
range. The tree had a casualty warning, but when the search for a
safer tree came up empty Classic put people back on the original job.
The most important decision was where to send the next worker.

## Default behavior

Classic still tries its [usual nearby trees](CLASSIC_RETURN_MINERS.md)
first. Two recent cutter deaths with a recorded killer mark that tree.
Each death must come within 90 seconds of the order and the deaths
must be within 90 seconds of each other. The ordinary warning lasts
two minutes. Existing crews keep their jobs.

From Copper onward in a regular game, when no nearby alternative works
and wood exceeds the personality's surplus, Classic checks for a visible
armed ship that can reach the tree, allowing one tile for a cutter.
It remembers the ship at that tree for three minutes after the last
confirmed sighting. This covers the case where a worker dies and the
ship slips back into fog. A new casualty cannot shorten the warning.

The second search looks at up to 100 known trees within 60 tiles of
town. A candidate must be over 16 tiles from the first tree, clear of
visible armed enemies within 16 tiles and within 18 tiles of a built
drop site. Both endpoints must pass the recent attack check. Classic
keeps the first six candidates, checks reachability and tower warnings
for the worker choosing the job, and shares the list for that update.
It skips the extra search if the AI has used over 65% of its instruction
allowance.

If the search fails the worker can still take a metal or stone job.
The idle assignment code skips the generic wood search and exploration
for that pass. Otherwise it could immediately undo the decision.
Low wood, a clear nearby stand or an expired warning restores the usual
choices. The [broader refusal](CLASSIC_CUTTER_REPAIRS.md) after attacks
on land remains disabled.

## The worker and the replacements

We saved the original game at 16,680,596 ms. The unchanged replay matched
all 1,569 remaining tick records. At 16,770,428 ms the first changed
order sent citizen 16800359 to tree 515 instead of 453. This worker
died in both runs without making a delivery. Here is what happened
across the town **after that decision**, through 18,000,000 ms.

| Time since order | Distinct citizens sent to 453, old → new | Citizens killed by the opponent | Killed by ships | Resources delivered |
| --- | ---: | ---: | ---: | ---: |
| 1 minute | 17 → 0 | 37 → 38 | 36 → 37 | 686 → 671 |
| 5 minutes | 97 → 0 | 137 → 46 | 126 → 40 | 3,017 → 3,578 |
| 20 min 29.572 s | 363 → 23 | 430 → 75 | 386 → 57 | 9,267 → 16,459 |

The [order and deposit records](results/classic_shoreline_costs.csv)
count accepted orders, unique assignees, the first worker's outcome
and all five resources. Of the 430 original deaths, 376 citizens
were on wood when hit. With the change, 60 of 75 were on wood.
One other citizen disappeared off the map and is recorded separately.
A kill by a ship and a death on a wood job can refer to the same citizen.

## Repeating from Prehistoric

The [paired games](results/classic_shoreline_games.csv) include both
seats on ten standard maps for 150 minutes, both seats on the game
five map with High resources, and four longer runs to 300 minutes.
Only two pairs changed orders. The 1973 replay above starts later
than the first opportunity in a complete game. It is a diagnostic
on this same map.

On **1956, seat one**, the Bronze town had 6,869 wood. At 8,675,288 ms
it sent the worker to tree 571 in place of 337. In the remaining
5 min 24.712 s, deaths fell from 17 to 6 and deliveries rose from
2,179 to 2,346. The final force grew from 9 to 18, land workers from
55 to 60, with eight boats on each side of the comparison. The
military exchange fell by 65. The opponent still held a large lead.

On **1973, seat one**, Classic first switched trees at 16,288,208 ms
with 34,856 wood. Over the first five minutes the town lost *more*
citizens in every repeat. Deaths from ships dropped by only one.
By 15 minutes fewer citizens had died in all four repeats. The
[matched draws](results/classic_shoreline_draws.csv) cover the exact
same opening and order change at zero, one, five and ten extra draws
on the decision update. These are sensitivity checks on two maps.

| Extra draws | Deaths on 1956 | Deliveries gained | Deaths on 1973 | Deliveries gained | Change in military exchange on 1973 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 17 → 6 | 167 | 469 → 209 | 5,602 | +2,555 |
| 1 | 17 → 6 | 167 | 350 → 188 | 5,095 | +7,215 |
| 5 | 21 → 6 | 167 | 283 → 214 | 1,383 | −3,795 |
| 10 | 17 → 6 | 167 | 394 → 310 | 2,763 | +620 |

On 1973 the mean was 143.75 fewer deaths and 3,710.75 more deliveries
in resource units. The medians were 123 fewer and 3,929 more.
The table uses the exact time limits. The position scorer samples
the next AI update. In the ten-draw trial a tank killed another
worker 28 ms past the limit. The position score includes that death.
The five-minute and fifteen-minute totals in the draws file use
sampled production, while the costs file sums actual deposit events.

This saves lives without ordering a town to evacuate. It does not
guarantee a winning army. On the original extended map the town
finished with three fewer soldiers, lost 21 more buildings and had
30 idle workers. Classic still counted 15 wood jobs with no safe
assignment. An extra trial, `coastStaff`, hid those slots for 15 seconds
after a failed search. That stopped six hires in the last 67 seconds
and saved 300 food with the same deliveries. It is separate from the
default `coastTimber`.

## Reproduce the extended pair

Use an isolated checkout of `5fcd0c5805` as the working directory.
Set `report` to the absolute path to this change, `out` to a new
absolute directory and `sim` to the PGO simulator used for the
[barracks study](CLASSIC_BARRACKS_RECOVERY.md), SHA-256 beginning
`c43b19697b56`. Both games start in Prehistoric. The private seat
gets the same barracks change and a zero-draw Copper marker.
The opponent stays fixed.

```bash
set -euo pipefail
export EE_AI_EXP=deposits,spending
p="$report/tools/classic_ai/pilots/recovery"
arms="$out/arms"
banks=("$out/seat1" "$out/seat2")
mkdir -p "$arms"/rng{freeFoot,coastTimber}00 "${banks[@]}"
python3 -IB "$p/copper_roll.py" data/ai/classic_lua/main.lua "$arms/rngfreeFoot00/main.lua" 0
git show 3f6cc978d7:data/ai/classic_lua/units.lua > "$arms/rngfreeFoot00/units.lua"
cp "$arms"/rngfreeFoot00/*.lua "$arms/rngcoastTimber00/"
cp "$report"/data/ai/classic_lua/{resource,econ}.lua "$arms/rngcoastTimber00/"
run_coast() {
    local tag=$1
    python3 -IB tools/classic_ai/local_duel.py "$out/seat1/$tag/1973" \
        --exe "$sim" --seed 1973 --seconds 18000 --random-civ \
        --candidate "$arms/$tag" --candidate-seat 1
}
for tag in rngfreeFoot00 rngcoastTimber00; do run_coast "$tag"; done
printf 'seed,seat,offset\n1973,1,0\n' > "$out/starts.csv"
python3 -IB "$p/copper_counterfire.py" "${banks[@]}" "$out/starts.csv" "$out/long.csv" \
    --baseline freeFoot --trial coastTimber --modules resource.lua econ.lua --seconds 18000
draw_args=("$out/long.csv" "${banks[@]}" --seconds 18000)
python3 -IB "$p/decision_rolls.py" "${draw_args[@]}" --prepare "$arms"
for n in 1 5 10; do
    for arm in freeFoot coastTimber; do run_coast "rng${arm}At16288208R${n}00"; done
done
python3 -IB "$p/decision_rolls.py" "${draw_args[@]}" --score "$out/repeated.csv"
python3 -IB "$p/shoreline.py" "$out/seat1"/rng{freeFoot,coastTimber}00/1973/game.log \
    --seat 1 --end-ms 18000000 > "$out/costs.csv"
```

Use another output directory for 1956, seat one. Substitute 9000
seconds, marker 8675288 and a cutoff of 9000000 ms. For each pair,
check the module hashes and both command streams with the paired
scorer before reading the costs. The `cutters.coast` diagnostic logs
the first choice per tree and update. A destination of zero means
Classic declined that wood trip. The analyzer checks the original
offer and the actual gathering orders on both sides.
