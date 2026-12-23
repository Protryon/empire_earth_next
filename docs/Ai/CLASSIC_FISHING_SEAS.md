# Fishing from the correct side of a coast

Classic can see more than one body of water. It used to
rank fishing spots by distance from a dock without asking
which water the boat was on. A gather command can succeed
even if the boat has no way to get there. **Compare the
boat's sea with the fish's sea before choosing the target.**
This applies to the initial assignment and to reassignment
while idle. A missing or zero region is inconclusive.
[The selector](../../data/ai/classic_lua/resource.lua) caches
each known unit's region only for this AI update. It uses
the same explored map data available to the player.

## From an order to a catch

In [16 games from Prehistoric](results/classic_pressure_fishcontrol.csv),
the [order reader](../../tools/classic_ai/pilots/recovery/fishing_trips.py)
identified 1,006 boats on the two sides through a deposit,
a death or a withdrawal. It found 11,441 successful solo
gather commands. Of these, 6,658 repeated the same target
within 15 seconds without a delivery or a different accepted
solo order in between.

* On 15 maps, 117 boats got at least ten consecutive
  commands like this, counting the first command. On four
  maps, 23 boats got at least 30. Nine got at least 100.
* On 987, boat 33556558 got 254 orders for fish 213 in
  43 game minutes, deposited no food and died to a longbow.
* On 988, boat 33554542 delivered 210 food earlier in the
  game. It then got 214 commands to fish at spot 250.
  A replay showed the boat in sea 1 and the fish in sea 2.

A long trip can also cause repeated orders. Some boats
never appear in any of the three identifying events. To
check actual targets we recorded a [second trace](../../tools/classic_ai/pilots/recovery/fishspot.patch)
alongside each gather command and [checked the receipts](../../tools/classic_ai/pilots/recovery/fishing_orders.py).
We restored the minute 45 saves on the four maps with
the longest runs. We checked the trace against both
the original game and the game with the new rule.

| [Selected seat](results/classic_pressure_boatregions.csv) | Through minute | Accepted orders before | Across water regions | Accepted orders after | Across water regions |
|---|---:|---:|---:|---:|---:|
| 988 P2 | 66 | 337 | 330 | 85 | 0 |
| 987 P2 | 102 | 432 | 384 | 81 | 0 |
| 979 P1 | 130 | 484 | 315 | 265 | 0 |
| 982 P1 | 146 | 144 | 94 | 51 | 0 |

Of 1,397 accepted orders with a trace, 1,123 targeted a
different water region. They involved 34 boats. In 912
cases the boat was moving when it received the order.
The new rule gave 482 orders, all on the same sea.
Every region was known. All 18,557 simulation checks in
each direction matched the respective uninstrumented run.

## Testing demand and travel distance

These changes each start at minute 45 on the same four
maps. The figures are differences from the old selector
over the windows above. All candidates check the boat's
sea. Each other change adds just the named condition.

| Rule | Fishing food | Boats lost | Citizens killed in combat | Workers left | Soldiers left | Total deposits |
|---|---:|---:|---:|---:|---:|---:|
| [Boat and fish](results/classic_pressure_fishdemand.csv) | −1,388 | +15 | +9 | −9 | −47 | −3,181 |
| Count fish jobs only on seas served by a dock once one exists | −1,148 | 0 | +194 | −83 | −35 | −29,828 |
| [Stay within 30 tiles of the selected dock](results/classic_pressure_fishrange.csv) | −526 | +25 | +11 | +13 | −13 | +4,367 |
| Minimize squared distance from the boat plus twice that from the closest compatible dock | −1,308 | +12 | +12 | −39 | +45 | −1,454 |

On 988 the basic rule still sent 79 of 85 orders more
than 30 tiles from the selected dock. None of the other
rules improved fishing food above the original in these
saved positions. The demand and distance changes stay
in the pilots.

## Whole games

These start in Prehistoric. Classic plays Classic on
Low resources until a win or minute 150. Only the
tested player changes. For each pair, totals use the
last sample they share. The four chosen positions use
the seats above. The other 16 games use the same seats
as [the large raid study](CLASSIC_LARGE_RAIDS.md).
These are two different sets of maps and AI revisions.

| Metric | [Four controls](results/classic_pressure_fishseawhole.csv) | Four with check | [Sixteen controls](results/classic_pressure_seareef.csv) | Sixteen with check |
|---|---:|---:|---:|---:|
| Wins / losses | 0 / 0 | 0 / 0 | 1 / 2 | 1 / 2 |
| Fishing food | 28,428 | 29,860 | 125,444 | 126,824 |
| Boats lost | 42 | 61 | 95 | 100 |
| Citizen combat deaths | 228 | 206 | 1,014 | 902 |
| Soldier deaths | 769 | 774 | 3,350 | 3,361 |
| Workers left | 477 | 444 | 1,895 | 1,915 |
| Soldiers left | 134 | 121 | 727 | 717 |
| Total deposits | 436,147 | 402,576 | 1,565,565 | 1,573,093 |
| Enemy deposits | 413,199 | 396,163 | 1,448,486 | 1,451,056 |
| Military exchange | −3,775 | −11,135 | −37,070 | −40,915 |
| Deposits after unit losses relative to opponent | +15,148 | −6,272 | +93,359 | +100,647 |

The [four chosen seats](results/classic_pressure_fishloops.csv)
went from 3,031 repeats to 551. Their longest run fell
from 254 orders to 13. This change did not hold for all
[16 other seats](results/classic_pressure_reefloops.csv), where
the repeats rose from 1,790 to 2,348. The tracing test
includes orders for boats that never deposited, died
or withdrew. Those boats are missing in both counts
based on the normal game logs.

Only 1002 and 1004 changed in the second set. Replaying
both with the [extra trace](results/classic_pressure_reefregions.csv)
found another 2,690 orders across different seas before
the change and zero afterwards. The 26,270 matching checks
include each game through its own end. On 1004 the check
replaced many blocked targets with long trips. Of 1,909
accepted orders after minute 45, 1,858 went to fish more
than 30 tiles from the selected dock. Fishing income rose
from 9,720 to 11,900. On 1002 the tested player lost both
games. The new one lasted almost twelve minutes longer.

The two sets support fixing the impossible orders. The
effect on the war is mixed. Check [the four budgets](results/classic_pressure_fishseawhole_spend.csv),
[the sixteen budgets](results/classic_pressure_seareef_spend.csv)
and the [newer sites](results/classic_pressure_reefstores.csv)
when comparing the size of the economies.

## What happened on 988

The new rule brought in 1,982 more fishing food but
45,256 fewer deposits overall on this map. The first
different simulation check was before minute 35. Looking
only at the save from minute 45 misses that change.

The control [opened ten Granaries](results/classic_pressure_fishsites.csv).
All ten received food. The new game opened six, each
with eight plots, and only five received food. Total food
credited at those stores fell from 60,720 to 22,575.
A delivery can come from another field. These figures
measure use of the store. The last Granary at (50, 66)
received nothing for the rest of the game.

We also tried the [early response to large raids](CLASSIC_LARGE_RAIDS.md)
on these four starts. Against [the same defense with the
old fishing orders](results/classic_pressure_fishguarded.csv),
the combination lost 38 fewer citizens and deposited 36,607
less. Against [the new fishing orders alone](results/classic_pressure_fishboth.csv)
it saved 70 citizens and ended with 42 more workers but
collected 5,020 less from fishing. See both [fishing](results/classic_pressure_fishguarded_spend.csv)
and [defense](results/classic_pressure_fishboth_spend.csv)
spending comparisons. The defense pilot stays off.

## Reproduction

Use Bash, the [frozen runner and setup](CLASSIC_EARLY_RESPONSE.md#reproduction)
and the [two sets of controls](CLASSIC_LARGE_RAIDS.md#reproduction).
Prepare all pilots at the current revision. Keep `firs`,
`mirror` and `reef` from that study. Use the matching
base and executable for each group.

```bash
set -eo pipefail
export EE_AI_EXP=deposits,spending
p=tools/classic_ai/pilots/recovery
sea_windows() {
    local home=$1 dir=$2 name=$3 spec n seat end tag
    local -a args=()
    shift 3
    for spec in "$@"; do
        read -r n seat end <<<"$spec"
        for tag in "${sea_tags[@]}"; do
            alert_branch "$home/selfplan/$n" "$dir/$tag/$n" "$tag" "$seat" 2700000 "$((60*end))"
        done
        args+=(--case "$home/selfplan/$n/resume-2700000" "$dir/fishspot/$n"
            "$dir/fishsea/$n" "$dir/fishverify/$n")
    done
    python3 -I "$p/fishing_orders.py" "${args[@]}" >"$work/$name.csv"
}
sea_score() {
    local name=$1 label=$2 before=$3 after=$4 modules=$5 sites=$6 n module
    shift 6
    local -a args=(--label "$label") extra=()
    for module in $modules; do args+=(--module "$module.lua"); done
    for n in "$@"; do args+=(--pair "$before/$n" "$after/$n"); done
    if [[ -n $sites ]]; then extra+=(--sites "$work/$sites.csv"); fi
    python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$work/$name.csv" "${extra[@]}"
    python3 -I "$p/matched_spending.py" "${args[@]}" >"$work/${name}_spend.csv"
}
group_base 17d6711a3e
exe=$bin/ee-sim-013c27381a
runs=$work/fishplay
old=$work/fishorder
sea_tags=(fishspot fishsea fishdocks fishnearby fishport fishverify)
sea_windows "$firs" "$old" boatregions '988 2 66' '987 2 102' '979 1 130' '982 1 146'
python3 -I "$p/fishing_trips.py" "$firs/selfplan/"{977..992} >"$work/fishcontrol.csv"
for name in fishdemand fishrange; do
    tags=(fishsea fishdocks)
    if [[ $name == fishrange ]]; then tags=(fishsea fishnearby fishport); fi
    args=()
    for n in 988 987 979 982; do
        for tag in "${tags[@]}"; do args+=(--trial "$tag" "$old/$tag/$n"); done
    done
    python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing \
        "${args[@]}" >"$work/$name.csv"
done
for n in 988 987 979 982; do
    seat=1
    if (( n >= 987 )); then seat=2; fi
    for tag in fishsea fishguard; do play_pressure "$runs" "$tag" "$n" "$seat" 9000; done
done
sea_score fishseawhole fishsea "$firs/selfplan" "$runs/fishsea" 'econ resource' fishsites 988 987 979 982
sea_score fishboth fishguard "$runs/fishsea" "$runs/fishguard" militia "" 988 987 979 982
python3 -I "$p/fishing_trips.py" --scores "$work/fishseawhole.csv" \
    "$firs/selfplan" "$runs/fishsea" >"$work/fishloops.csv"
args=(--label fishguard --module econ.lua --module resource.lua)
for n in 979 982 987 988; do
    before=$firs
    if [[ $n == 979 || $n == 988 ]]; then before=$mirror; fi
    args+=(--pair "$before/earlysevere/$n" "$runs/fishguard/$n")
done
python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$work/fishguarded.csv"
python3 -I "$p/matched_spending.py" "${args[@]}" >"$work/fishguarded_spend.csv"

group_base 47154a0c78
exe=$bin/ee-sim-47154a0c78
for n in {993..1008}; do play_pressure "$reef" fishsea "$n" "$((1 + (n % 4) / 2))" 9000; done
sea_score seareef fishsea "$reef/selfplan" "$reef/fishsea" 'econ resource' reefstores {993..1008}
python3 -I "$p/fishing_trips.py" --scores "$work/seareef.csv" \
    "$reef/selfplan" "$reef/fishsea" >"$work/reefloops.csv"
sea_tags=(fishspot fishsea fishverify)
sea_windows "$reef" "$work/reefcast" reefregions '1002 2 150' '1004 1 150'
for name in fishcontrol boatregions fishdemand fishrange fishsites reefstores fishloops reefloops reefregions \
    {fishseawhole,fishguarded,fishboth,seareef}{,_spend}; do
    cmp "$work/$name.csv" "docs/Ai/results/classic_pressure_$name.csv"
done
python3 -I "$p/fishing_trips_tests.py"
```
