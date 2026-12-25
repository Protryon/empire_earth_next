# Choosing a buildable settlement site

A citizen can receive a valid construction order, walk to it and find
two trees under the foundation. On map 671 this happened at the stone
mine at (53, 61). A neighboring site against the same mine took its
first delivery 137 seconds after the original order.

## What the builders were doing

Across both seats of [48 Prehistoric starts](results/classic_pressure_construction.csv)
on maps 633–680, Classic issued 8,291 accepted single-worker building
orders. It issued a gather order to the same worker in the same
millisecond in 178 cases. Gather was the first different order in
177 of them. All 177 were settlements placed directly at a resource.
79 were lost unfinished at 1 HP, 73 of those with a matching deletion.
96 received at least one delivery. Other construction orders also led
to repairs, garrisoning or a stop. A repair on the very same building
is recorded separately.

The [order audit](../../tools/classic_ai/pilots/recovery/builder_orders.py)
follows the worker through that millisecond and the building ID
through the end of the sample. The receipts establish the order in
which commands were accepted. They cannot tell us which helper did
the work or how much progress the original builder made.

Four [short replays](results/classic_pressure_builders.csv) tested skipping
the accepted builder for the rest of that gather assignment pass
from Copper onward (`keepbuilder`). The [worker records](results/classic_pressure_builders_orders.csv)
show why this looked promising. A citizen could still appear idle
after receiving a build command. Reassignments to gather fell from
13 to zero. But [unfinished losses](results/classic_pressure_builders_storage.csv)
rose from 35 to 39, with 19 to 21 repeat losses on the same tiles.
Soldier losses rose from 146 to 207. Classic still allows other orders
during that gather pass.

## What blocked construction

At 4,161,545 ms on 671, player two ordered citizen 33554435 to build
settlement 33555045 at (53, 62), then gather from 374. Another order
sent help 10.215 seconds later. The settlement disappeared 16.344
seconds after the build receipt. Protecting the builder just exposed
the failure after 113 milliseconds.

A [simulator probe](../../tools/classic_ai/pilots/recovery/inspect_stalls.diff)
recorded the blocking objects when the worker checked the site.
This is an offline diagnostic. The script has access only to the
ordinary placement query. We checked equal ticks and game events with
and without the probe, omitting checkpoint markers. On 671 the two
spruces stood at (53, 63) and (54, 63). Across both players on 671
and 674, [42 blockers on 29 sites](results/classic_pressure_obstacles.csv)
included trees on 24 sites, farms on three and guard towers on two.
All were away from the anchor.

The normal [placement query](../../crates/ee_sim/src/units/searches/uu_ffi/mod.rs)
checks the map boundary for the whole building but runs the ordinary
[site checks](../../crates/ee_sim/src/units/searches/uu_place.rs) on the anchor.
The worker checks [occupancy](../../crates/ee_sim/src/units/goals/world.rs)
on all its tiles.

## Check the footprint

`square` checks the remaining tiles of a proposed storage building,
using the ordinary placement query on each. It retains the preference
for a shared edge with the patch and then the shortest distance home.
If a tile fails, the search excludes every anchor covering that tile
for this search only. It can try up to three ranked alternatives
before the usual margin search. Town centers and settlements use
their actual data sizes. This is conservative at the map boundary
because each query also checks the boundary for a whole building.

`queueclear` also rechecks the footprint before acting on a queued
patch request. If the check fails, the build manager releases its
reserved cost through the existing cancellation path. The economy
can choose another site. Neither rule predicts where animals or
soldiers will walk. On 675 a [hippopotamus](results/classic_pressure_obstacles675.csv)
occupied the anchor at (73, 61) when the worker checked it, 5.13
seconds after the order.

On 671 [the new order](results/classic_pressure_square_orders.csv) went to
(54, 61) at the same time, with the same worker, same building ID
and same immediate reassignment. A helper arrived on the same
schedule. The first deposit came 137.226 seconds after the start.

## Four matched windows

We resumed verified saves with existing stalls on three maps and
a fourth case on 675. Each row sums the same four windows. The
second number under armies is the opposing army. The controls
and the two versions with logging alone matched tick for tick.

| Rule | Starts | Lost at 1 HP | Repeats | Land / boats lost | Soldiers lost | Buildings lost | Workers | Armies | Deposits |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Previous | 46 | 35 | 19 | 23 / 20 | 146 | 56 | 678 | 303 / 148 | 125,330 |
| Protect builder | 55 | 39 | 21 | 21 / 0 | 207 | 55 | 705 | 245 / 122 | 127,442 |
| Check footprint | 17 | 2 | 0 | 23 / 6 | 172 | 11 | 678 | 296 / 147 | 124,979 |
| Also recheck queue | 16 | 1 | 0 | 23 / 6 | 187 | 9 | 672 | 308 / 142 | 124,874 |
| Footprint and protected builder | 17 | 1 | 0 | 22 / 0 | 160 | 9 | 689 | 252 / 142 | 127,587 |

See [footprint outcomes](results/classic_pressure_square.csv),
[stalls](results/classic_pressure_square_storage.csv), [combined runs](results/classic_pressure_yardcare.csv),
[their sites](results/classic_pressure_yardcare_storage.csv) and
[worker orders](results/classic_pressure_yardcare_orders.csv).
A repeat counts every non-enemy settlement loss beyond the first
at that coordinate. A 1 HP loss requires an unfinished settlement
and excludes losses credited to the opponent. The building total
includes unfinished losses, so these columns overlap.

Starting [671, 673 and 674 from Prehistoric](results/classic_pressure_squarepre.csv)
gave [33 to zero unfinished losses at 1 HP](results/classic_pressure_squarepre_storage.csv)
and 480 to 585 workers. Deposits fell from 175,646 to 164,495.
The first two maps reached Bronze about ten minutes sooner and
delivered 9,362 more resources together. On 674 the new town spent
more time short of farmers, lost 10,460 food and 8,302 wood in
deliveries and reached Bronze 2.3 minutes later. At minute 60 it had
13 fields to the control's 35. See [spending](results/classic_pressure_squarepre_spend.csv).
[Adding builder protection](results/classic_pressure_staffpre.csv) left
the full tick traces identical to the footprint rule on all three.

## Sixteen Prehistoric starts

Maps 681–696 ran from Prehistoric for up to 150 game minutes.
Each comparison changes one seat, alternating seats across seeds.
We score the same elapsed time within each pair, even when one
game ends early. The other side runs the same code in both games.
No new checkpoints or selection by stall count were used here.

| Measure | Previous | Check footprint |
| --- | ---: | ---: |
| Settlement starts | 468 | 262 |
| Unfinished losses at 1 HP | 236 | 5 |
| Matched deletions | 200 | 5 |
| Repeated losses | 130 | 0 |
| Lost to opponent | 29 | 29 |
| Gold deposited at new settlements | 96,675 | 109,495 |
| Land citizens / boats lost | 1,049 / 216 | 962 / 134 |
| Soldiers / buildings lost | 2,809 / 725 | 2,780 / 480 |
| Workers | 2,035 | 2,211 |
| Armies | 808 / 924 | 625 / 645 |
| Deposits | 1,484,901 | 1,542,384 |
| Military exchange | −21,735 | +8,680 |
| Net advantage | +104,523 | +161,448 |
| Copper / Bronze / Dark / Middle | 14 / 14 / 14 / 10 | 16 / 15 / 14 / 9 |
| Won / lost / capped | 2 / 2 / 12 | 3 / 0 / 13 |

[Scores](results/classic_pressure_plotgrid.csv), [settlement records](results/classic_pressure_plotgrid_storage.csv)
and [spending](results/classic_pressure_plotgrid_spend.csv) support the
construction fix. Fewer abandoned buildings explain much of the
lower building loss count. The smaller armies on both sides and
the drop in Middle arrivals still matter. Map 681 lost 40 more
land citizens, and on 693 losses rose by 73. Most games reached
the time limit, so the five decided results across both groups
say little about eventual win rates.

## Checking the queue on sixteen new maps

The default uses `queueclear`. The second cohort, maps 697–712,
started with [upgraded group members](CLASSIC_ARMY_IDS.md) on both
sides. One seat used the complete construction rule. We repeated the
150-minute limit, alternating seats and matching elapsed time. This
tests the complete rule on different maps. Only the short replays
above isolate the extra queue check.

| Measure | Previous | Check footprint and queue |
| --- | ---: | ---: |
| Settlement starts | 355 | 245 |
| Unfinished losses at 1 HP | 113 | 1 |
| Matched deletions | 86 | 1 |
| Repeated losses | 61 | 0 |
| Lost to opponent | 42 | 34 |
| Gold deposited at new settlements | 118,281 | 120,888 |
| Land citizens / boats lost | 1,301 / 185 | 1,062 / 162 |
| Soldiers / buildings lost | 2,903 / 815 | 2,952 / 607 |
| Workers | 2,043 | 2,069 |
| Armies | 859 / 486 | 844 / 521 |
| Deposits | 1,644,582 | 1,716,490 |
| Military exchange | −9,655 | −23,385 |
| Net advantage | +226,697 | +386,120 |
| Copper / Bronze / Dark / Middle | 15 / 13 / 13 / 12 | 15 / 14 / 14 / 12 |
| Won / lost / capped | 0 / 3 / 13 | 1 / 2 / 13 |

The [site records](results/classic_pressure_fleetplot_storage.csv) confirm
the same construction improvement. [Spending](results/classic_pressure_fleetplot_spend.csv)
fell by 10,790 on citizens and 13,030 on buildings. Military spending
on soldiers rose by 8,325. We kept the fix because legal sites
reliably removed a large source of lost work on both cohorts. The
[game results](results/classic_pressure_fleetplot.csv) also give reasons to
study defense and army use separately.

On 701, the control lost in Copper. The new town reached Dark by the
same cutoff and was still playing at 150 minutes. That map accounts
for 141 of the 239 land citizen deaths avoided. Excluding it, land
losses were 1,085 and 987. On 709, losses went the other way, from
73 to 147 land citizens. On 710, the new town won where the
control reached the time limit. Both rules lost on 698 and 711.

## Reproduction

Use the [duel setup](CLASSIC_BUILDING_PRESSURE.md#reproduction)
and [window and pair functions](CLASSIC_REPAIRS_AND_STORAGE.md#reproduction).
Run the script from the repository root, with `exe` pointing at each
listed release simulator in turn. The [order counts](results/classic_pressure_construction.csv)
also use the original `selfplan` runs from the
[earlier maps](CLASSIC_SECOND_TOWER.md#reproduction).
Use `builder_orders.py --games` with the full game directories for
633–680 to score both players through the end of each game.

```bash
set_base f6357610ca
games=()
foundation_test() {
    play_window found "$@" builderwatch keepbuilder buildertrace \
        squarewatch square squaretrace squarestaff queueclear
    cmp "$work/found"/{keepbuilder,buildertrace}/"$1/ticks"
    cmp "$work/found"/{square,squaretrace}/"$1/ticks"
}
# ff7724b1a5
foundation_test 671 2 67 93
foundation_test 673 2 62 88
foundation_test 674 1 77 103

seeds=(671 673 674)
for spec in '671 2 67 93' '673 2 62 88' '674 1 77 103'; do
    read -r seed seat minute stop <<<"$spec"
    for tag in square squarestaff; do
        play_pressure "$work/saves" "$tag" "$seed" "$seat" "$((stop*60))" "$((minute*60000))"
    done
done
score_pair "$work/saves" selfplan square squarepre --module econ.lua
score_pair "$work/saves" square squarestaff staffpre --module econ.lua

seeds=({681..696})
for seed in "${seeds[@]}"; do
    for tag in selfplan square; do
        play_pressure "$work/plotgrid" "$tag" "$seed" "$((1+seed%2))" 9000
    done
done
score_pair "$work/plotgrid" selfplan square plotgrid --module econ.lua

# 414ed5236a
foundation_test 675 1 71 104
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${games[@]}"
python3 -I "$p/settlement_orders.py" "${games[@]}"
python3 -I "$p/builder_orders.py" --details "${games[@]}"

# be85afd5a3
runner=$work/be
mkdir "$runner"
git archive be85afd5a3 data/ai data/db data/lang tools | tar -xf - -C "$runner"
set_base 3ffe3aa346
seeds=({697..712})
for seed in "${seeds[@]}"; do
    for tag in selfplan queueclear; do
        play_pressure "$work/fleet" "$tag" "$seed" "$((1+seed%2))" 9000
    done
done
score_pair "$work/fleet" selfplan queueclear fleetplot --module econ.lua --module build.lua
runner=$work/runner
set_base f6357610ca
```

For the optional diagnostic, apply `inspect_stalls.diff` with
`git apply` in a disposable checkout of `ff7724b1a5` and build a
separate release `ee-sim` there. Set `exe` to that binary. Keep
the same assets, scripts and log options. Use empty output
directories each time because the probe appends observations.

```bash
mkdir -p "$work/sites/selfplan" "$work/sites/site-window/square"
for spec in '671 2 5580' '674 1 6180'; do
    read -r seed seat stop <<<"$spec"
    EE_TRACE_SITE="$work/sites/selfplan/$seed.blocked" \
        play_pressure "$work/sites" selfplan "$seed" "$seat" "$stop"
done
python3 -I "$p/site_obstructions.py" --original "$work/saves/selfplan" \
    "$work/sites/selfplan"/{671,674}

play_pressure "$work/sites" selfplan 675 1 6240 4260000
out="$work/sites/site-window/square/675"
EE_TRACE_SITE="$out.blocked" python3 -I "$runner/tools/classic_ai/local_trial.py" "$out" \
    --exe "$exe" --source "$work/sites/selfplan/675" --at-ms 4260000 \
    --incumbent "$base" --candidate-seat 1 --until-seconds 6240 \
    --candidate "$work/scripts/square/classic_lua"
python3 -I "$p/site_obstructions.py" --original "$work/found/square" \
    "$work/sites/site-window/square/675"
```

Run the [Lua regression](../../tools/classic_ai/storage_footprint_tests.lua)
with the installed scripts or pass the prepared directory and
overlay name. It covers a blocked corner, a larger footprint, ranking
the next legal site, local exclusions and a request that becomes
invalid before spending. The comparison with `latesquare` checks
the Prehistoric boundary only. We did not score it as a strategy.
