# Can another unit defend a town while gold is scarce?

Sometimes every requested unit needs the one resource
missing from an advance. The existing production rules can
still afford a different defender. That is distinct from
[spending the reserve itself](CLASSIC_DEFENSE_FUNDING.md).
Buying the cheapest available unit worked in one prolonged
shortage and made a different town fall. Keep this idea
experimental.

## Why a Barracks sat idle

At 7,065,494 ms on 928 the first player had one soldier,
4,126 food, 4,223 wood, 12 stone, 1,200 gold and 1,733 iron.
The pending advance needed 3,168 food, 1,650 gold and
1,650 iron. All 181 units requested by the army needed gold.
A Phalanx or Short Sword could train at an idle Barracks
while keeping the entire reserve. Of the [three runs from minute 90](results/classic_pressure_forces.csv),
928 was the only one with this many opportunities. It had
92 qualifying checks. They came in three stretches of 25, 40
and 27 checks, about 23 game minutes in all.

The [observer](../../tools/classic_ai/pilots/recovery/forcewatch.patch)
samples after the usual orders about once every 15 seconds
from Copper, while the army has at most 24 members. It
skips a step if the script budget is tight. The [reader](../../tools/classic_ai/pilots/recovery/force_supply.py)
compares pending requests with classes that have an idle
producer, a usable tech and enough resources after applying
the usual reserve. The column `weak` also requires fewer
than 12 soldiers, a stronger threat and no military training
under way. Play with the observer matched uninstrumented
play through the cutoff.

## Testing alternative purchases

The [one-unit rule](../../tools/classic_ai/pilots/recovery/spareblade.patch)
asks the ordinary producer to train the cheapest usable
land soldier when the requested classes are blocked.
It requires at least 12 workers, free population room and
food left for one citizen. The other tests request up to
four or reverse the class-name tie break. Requests can
still be refused. The [purchase check](results/classic_pressure_forces_orders.csv)
pairs each decision with a matching successful order in
the next two seconds. A batch counts once.

| On 928 | Exposed observations | Citizen combat deaths | Soldiers lost | Workers | Army | Epoch |
|---|---:|---:|---:|---:|---:|---:|
| Current | 53 | 134 | 59 | 55 | 20 | 3 |
| One at a time | 22 | 105 | 70 | 87 | 21 | 4 |
| Up to four | 18 | 117 | 81 | 56 | 3 | 3 |
| Reverse ties | 28 | 175 | 68 | 28 | 2 | 4 |

The first rule led to 11 Phalanxes and one Barbarian.
The reversed tie favoured the Short Sword and then the
Viking. Exposure means the town reported a threat with
zero soldiers in a periodic view. None of the four rules
in [the first comparison](results/classic_pressure_sparetrials.csv)
ended 922 with a standing army.

In [five later windows](results/classic_pressure_backlogs.csv)
only 918 met the weakness test, for two observations. Two
requests for Barbarians were [followed by purchases](results/classic_pressure_backlogs_orders.csv).
Citizen combat deaths rose from 85 to 131 and the final
army fell from seven to zero. The [opposite tie break](results/classic_pressure_backchoices.csv)
saved 11 citizens there. The two additional positions
916 seat one and 921 seat two never fell to the army size
sampled by the observer.

## Is it enough to wait?

[Eight more replays](results/classic_pressure_frozen.csv) from
minute 45 found three more positions with a possible
substitute. Trying the one-unit rule immediately on 916
saved 30 citizens and added 5,418 deposits. On 913 the
same rule cost 38 citizens. On 932 one extra Horseman
request preceded a loss at minute 133. The control reached
the cap. The mechanism gives a real choice. The class and
the local fight still matter.

[Waiting for four consecutive checks](results/classic_pressure_saveforce.csv)
before placing the first order changed play on 916 and 928.
The other four positions in this test had no new orders.
Across all six the rule saved 30 soldiers and gained two
epoch levels and 3,123 deposits. Citizen deaths rose by
17 and the final army fell by 27. See the [opportunities](results/classic_pressure_saveforce_sample.csv)
and [actual orders](results/classic_pressure_saveforce_orders.csv).
On 928 this delay still reduced exposure from 53 to 38
observations, but the cost in lives was higher than for
acting immediately. A better test would match a substitute
to the attacking force and its distance from the town.

## Reproduction

Use the [guard setup](CLASSIC_GUARD_RANGE.md#reproduction)
in a fresh Bash workspace with `group_base cede6555d2`,
`EE_AI_EXP=deposits,spending` and the frozen runner. Set `bin`
to the release executable directory. All saves are from
Low Prehistoric starts with Classic on both sides.
The commands omit the report prefix `classic_pressure_`.

```bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
exe=$bin/ee-sim-340e483175
export EE_AI_EXP=deposits,spending
group_base cede6555d2
games=()
observe_force() {
    local group=$1 n=$2 seat=$3 start=$4 end=$5
    if [[ ! -d $work/saves/selfplan/$n ]]; then
        play_pressure "$work/saves" selfplan "$n" 1 9000 "$((start*60000))"
    fi
    play_window "$group" "$n" "$seat" "$start" "$end" forcewatch
    games=()
}
supply_rows() {
    python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing \
        "${games[@]}" >"$work/$1.csv"
    games=()
}
choices=(spareblade sparefour sparebow)
for n in 914 922 928; do
    observe_force forces "$n" 1 90 150
done
options=()
for n in 914 922 928; do
    options+=(--group "$work/forces/forcewatch/$n")
    if [[ $n != 914 ]]; then
        play_window sparetrials "$n" 1 90 150 "${choices[@]}"
        for tag in "${choices[@]}"; do options+=("$work/sparetrials/$tag/$n"); done
    fi
done
supply_rows sparetrials
python3 -I "$p/force_supply.py" "${options[@]}" --orders "$work/forces_orders.csv" >"$work/forces.csv"
options=()
for n in 918 920 923 925 927; do
    seat=2
    if [[ $n == 920 ]]; then seat=1; fi
    observe_force backlogs "$n" "$seat" 119 150
done
play_window backchoices 918 2 119 150 "${choices[@]}"
for n in 918 920 923 925 927; do
    options+=(--group "$work/backlogs/forcewatch/$n")
    if [[ $n == 918 ]]; then
        for tag in "${choices[@]}"; do options+=("$work/backchoices/$tag/$n"); done
    fi
done
supply_rows backchoices
python3 -I "$p/force_supply.py" "${options[@]}" --orders "$work/backlogs_orders.csv" >"$work/backlogs.csv"
observe_force frozen 913 2 45 150
observe_force frozen 916 2 45 145
observe_force frozen 917 2 45 125
observe_force frozen 926 2 45 142
exe=$bin/ee-sim-6b139ebb8a
observe_force frozen 932 1 45 150
observe_force frozen 934 1 45 106
observe_force frozen 936 2 45 138
observe_force frozen 939 1 45 105
options=()
for n in 913 916 917 926 932 934 936 939; do
    options+=(--group "$work/frozen/forcewatch/$n")
done
python3 -I "$p/force_supply.py" "${options[@]}" >"$work/frozen.csv"
exe=$bin/ee-sim-340e483175
play_window saveforce 913 2 45 150 sparesteady spareblade
play_window saveforce 916 2 45 145 sparesteady spareblade
play_window saveforce 918 2 119 150 sparesteady
play_window saveforce 922 1 90 150 sparesteady
play_window saveforce 928 1 90 150 sparesteady
exe=$bin/ee-sim-6b139ebb8a
play_window saveforce 932 1 45 150 sparesteady spareblade
supply_rows saveforce
options=()
for n in 913 916 918 922 928 932; do
    case "$n" in
        918) group=backlogs ;;
        922|928) group=forces ;;
        *) group=frozen ;;
    esac
    options+=(--group "$work/$group/forcewatch/$n" "$work/saveforce/sparesteady/$n")
    if [[ $group == frozen ]]; then options+=("$work/saveforce/spareblade/$n"); fi
done
python3 -I "$p/force_supply.py" "${options[@]}" --orders "$work/saveforce_orders.csv" >"$work/saveforce_sample.csv"
python3 -I "$p/force_supply_tests.py"
```
