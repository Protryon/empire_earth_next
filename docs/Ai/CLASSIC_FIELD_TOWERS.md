# A tower for a working granary after a raid

Classic can now use a pending guard tower at a staffed granary if
all the usual site searches have failed. The strongest evidence is
from the High-resource start in game five. In four paired simulations,
29 finished fields were destroyed around the selected granary with
the previous orders and nine with the new ones. The town still faced
a stronger opponent in every run.

## When the builders go

From Copper onward, damage from an enemy within 12 tiles of a
completed granary puts it on watch for 15 game minutes. A new hit
renews the warning. The damage can be to any friendly unit there.
The rule runs on ordinary land maps, excluding Deathmatch, islands
and planets. It does not request extra towers or reserve stone.

An explicit site, an assigned resource guard, an exposed gate and
the usual tower search all keep their priorities. If the tower still
has no site, Classic checks the warned granaries inside its claim.
It prefers the one with the most staffed fields and skips existing
cover, recent danger and nearby enemies. At least four busy plots must
be close to the store. A candidate must be reachable from town, fit
the building and cover at least four plots. Coverage uses the current
range, spacing the unmodified range. Equally good sites favor town.

The regular builder can take one helper for five staffed plots or two
for six or more. They must be idle or farming, within six tiles of the
site and able to reach it. Idle citizens get first choice. The extra
builders leave the list for other jobs on the same update.

In a playtest log, `tower.fields` identifies the proposed granary,
the fields in range and when the warning expires. Check for a
successful build and `build.start` on the same update. A matching
`tower.crew` gives the building ID and helpers for a group order.

## What changed

The [paired observations](results/classic_field_towers.csv) track
the same granary and area for the first 30 game minutes after the
order. Local deaths count distinct citizens killed by the other seat
within six tiles, regardless of task. Food is credited to this store.
Town outcomes use the last shared sample in a game capped at 150
minutes. The enemy plays the previous Classic in both runs.

The nine Low maps are the ones where a single-builder pilot changed
orders in a 16-map screen. The first table uses their original draws
to show what prompted the follow-up. The High rows are
one start with 0, 1, 5 and 10 extra random draws at the first tower
decision. They test sensitivity on one map. Keep the two sets separate.

| Measure | Low previous | Low new | High previous | High new |
|---|---:|---:|---:|---:|
| Local citizen deaths | 6 | 2 | 73 | 42 |
| Finished fields destroyed nearby | 0 | 1 | 29 | 9 |
| Enemy hits nearby | 83 | 70 | 2,338 | 758 |
| Food at this granary | 15,555 | 15,045 | 2,220 | 2,895 |
| Town citizen combat losses | 437 | 512 | 1,223 | 1,004 |
| Enemy citizen combat losses | 1,646 | 1,863 | 44 | 47 |
| Army at the common sample | 875 | 1,022 | 0 | 12 |
| Workers at the common sample | 1,499 | 1,486 | 11 | 167 |
| Wins | 2 | 4 | 0 | 0 |

| Paired change per game | Low mean | Low median | High mean | High median |
|---|---:|---:|---:|---:|
| Citizen combat losses | +8.3 | 0 | −54.8 | −56.5 |
| Deposited resources | −4,203 | −2,513 | +3,379 | +5,216 |
| Deposits relative to the opponent | −3,071 | −722 | +7,561 | +8,228.5 |
| Military exchange | −1,048 | −1,355 | +2,192.5 | +1,855 |

Exchange is the enemy's lost military cost less ours. On High it
improved in all four pairs. The first tower dealt 144 hits across
the four runs. On the unperturbed start the three builders completed
it, then enemy siege destroyed it without taking a hit from that
tower. Traffic, enemy objectives and later engagements changed too.
Counting the local outcome cannot establish how the tower helped.
The ten-draw run lost five additional citizens near the granary.

On Low the first towers dealt only 27 hits between them. Both earlier
wins held. Maps 2766 and 2774 went from time limits to wins. Every
other result in the table was a time limit. The lower receipts in
seven of nine pairs and worse exchange in six warrant follow-up.
In particular, 2767 and 2773 together account for 26,686 fewer
resources delivered. On 2761 both games won but the new orders cost
50 more citizen lives. The immediate case for the change is keeping
a busy granary operating when a previous attack has exposed the area.
The advantage of paying for this coverage around quiet farms is
still uncertain.

## Repeating the Low games

We repeated **the same first build order** on each of those nine
maps with 1, 5 and 10 extra draws on both sides of the comparison.
Counting the original runs gives 36 pairs on nine maps. Those draws
are sensitivity checks within a map, not independent starts.

| Draws added | Deaths nearby | Fields destroyed | Town deaths | Wins | Change in town deposits |
|---:|---:|---:|---:|---:|---:|
| 0 | 6 → 2 | 0 → 1 | 437 → 512 | 2 → 4 | −37,830 |
| 1 | 30 → 7 | 15 → 0 | 456 → 363 | 2 → 3 | +28,532 |
| 5 | 15 → 7 | 6 → 1 | 504 → 519 | 3 → 1 | −6,279 |
| 10 | 15 → 12 | 3 → 2 | 605 → 419 | 1 → 3 | +24,824 |
| All | 66 → 28 | 24 → 4 | 2,002 → 1,813 | 8 → 11 | +9,247 |

The reduction in nearby deaths held in all four sets. Hits nearby
fell from 2,779 to 528. Food delivered at the selected granary rose
only slightly, from 57,917 to 58,425. Whole-town deposits were nearly
flat (+257 mean, +122.5 median per pair). The lead in deposits over
the opponent rose by 3,596 on average and 2,113 at the median.
Military exchange moved by −13 and +295 respectively. The extra
stone and builders look most useful for protecting the farm, with
much more variable results for the town as a whole. In particular
2767 still lost an average of 4,428 deposits and 18.5 more citizens.

## Reproduce the pairs

Use `df1f25e161` as the working directory with its game data,
`report` for this checkout, `out` for a new absolute directory
and `sim` for the [simulator](CLASSIC_FARM_CAPACITY.md) whose
SHA-256 starts with `ad6d5443232b`. Both sides play Classic from
Prehistoric. The High start uses the settings from game five with
an AI in the human seat. The archived match supplied the settings
check, with no human inputs replayed.

```bash
set -euo pipefail
export EE_AI_EXP=deposits,spending
p="$report/tools/classic_ai/pilots/recovery"
arms="$out/arms"
mkdir -p "$arms"/{rnghome00,rngrushFields00}
python3 -IB "$p/copper_roll.py" data/ai/classic_lua/main.lua "$arms/rnghome00/main.lua" 0
cp "$arms/rnghome00/main.lua" "$arms/rngrushFields00/"
for script in army build; do
    git -C "$report" show "9cee563c05:data/ai/classic_lua/$script.lua" >"$arms/rngrushFields00/$script.lua"
done
play_game() {
    local seed=$1 tag=$2 seat=$((1 + $1 % 2))
    python3 -IB tools/classic_ai/local_duel.py "${roots[seat-1]}/$tag/$seed" \
        --exe "$sim" --seed "$seed" --seconds 9000 "${flags[@]}" \
        --candidate-seat "$seat" --candidate "$arms/$tag"
}
for bank in low high;do
    seeds=(2760 2761 2765 2766 2767 2771 2772 2773 2774)
    flags=(--random-civ)
    if [[ $bank == high ]];then
        seeds=(336257649)
        flags=(--resources high --opponent-civ "Kingdom of Israel" --local-player-limits)
    fi
    roots=("$out/${bank}1" "$out/${bank}2")
    mkdir -p "${roots[@]}"
    echo seed,seat,offset >"$out/$bank-in.csv"
    for n in "${seeds[@]}"; do
        echo "$n,$((1+n%2)),0" >>"$out/$bank-in.csv"
        play_game "$n" rnghome00
        play_game "$n" rngrushFields00
    done
    games="$out/$bank-full.csv"
    python3 -IB "$p/copper_counterfire.py" "${roots[@]}" "$out/$bank-in.csv" "$games" \
        --baseline home --trial rushFields --modules build.lua army.lua
    python3 -IB "$p/decision_rolls.py" "$games" "${roots[@]}" --prepare "$arms"
    while read -r n at; do
        for tag in "$arms"/*At"${at}R"*; do play_game "$n" "${tag##*/}"; done
    done < <(python3 -IB - "$games" <<'PY'
import csv
import sys
for row in csv.DictReader(open(sys.argv[1])):
    if row["policy"] == "rushFields":
        print(row["seed"], row["order_ms"])
PY
    )
    python3 -IB "$p/decision_rolls.py" "$games" "${roots[@]}" --score "$out/$bank-draws.csv"
    games="$out/$bank-draws.csv"
    python3 -IB "$p/field_cover.py" "$games" "${roots[@]}" --outcomes >"$out/$bank.csv"
    python3 -IB "$p/field_budget.py" "$games" "${roots[@]}" >"$out/$bank-budget.csv"
done
awk 'FNR > 1 || NR == 1' "$out"/{low,high}.csv >"$out/combined.csv"
cmp "$out/combined.csv" "$report/docs/Ai/results/classic_field_towers.csv"
```
