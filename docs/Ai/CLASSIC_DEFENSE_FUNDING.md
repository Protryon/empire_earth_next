# Training defenders while saving for the next age

On 879, P2 requested Bronze at 73:21 with three gold and
nine iron. Classic actually paid at 141:42. During that wait
the [normal reserve](../../data/ai/classic_lua/units.lua) protected
the full price, even while there were enemies inside the claim.

In nine stressed towns, letting the player spend a little of
that reserve cut the number of observations without land
troops in half. It also left one town with two workers where
the incumbent had 94. Keep the full reserve in the default
and the extra orders in the testing scripts.

## What qualifies

After normal production, look for a single military request
that can be started immediately at an idle producer. The
player must have space, at least 12 workers and a land army
weaker than the local threat. Land units plus military units
in production must be below 12. Use the job-based economy
from Copper on, while the next age is pending and fully
reserved, and only if at least one resource would still be
short after another 60 steps of current income.

The unit must be in the soldier category, available now,
affordable in stock and blocked by ordinary spending rules.
Its price must use some of the reserve and still leave the
food price of a citizen. There are no extra requests. An
accepted order consumes the actual request. A rejected one
leaves both the request and the spending limit intact.

| Script | Limit on these extra orders |
| --- | --- |
| `paywatch` | Log the first opportunity each step. Never train. |
| `payburst` | One per decision while the conditions hold. |
| `paywave` | At most eight per age. |
| `paywage` | Four per age, then one third of new income since the first purchase. |
| `payready` | Every resource that would use the reserve must cover this unit's price from the last 60 steps of income. |
| `paypair` | Same price check, at most two per age. |
| `paypurse` | Charge all the extra orders in the age against the latest 60 steps of income. |
| `payflow` | As for `paypurse`, plus a quarter of new income since the first purchase. |

The income check is per resource. It applies when that
particular balance would fall below the goal. `payready`
reuses the same recent income on consecutive orders. It
can easily spend faster than production. The
[order check](../../tools/classic_ai/pilots/recovery/defense_funding.py)
matches each charge to the command, class, before and after
stock, order number in the age and first changed tick.

## Timing matters

On 879, starting at 72:30 and [stopping at minute 110](results/classic_pressure_hold879.csv),
`payready` made [18 extra orders](results/classic_pressure_hold879_defense_funding.csv).
P2 had zero troops at 27 observations in the control and none
of the observations in this trial. Citizen combat deaths fell
from 28 to seven. Deposits rose from 24,782 to 30,543.

[Continuing to 150](results/classic_pressure_long879.csv), P2 reached
Bronze at 112:58 and then Dark. The control finished in Bronze.
After [44 orders](results/classic_pressure_long879_defense_funding.csv),
citizen combat deaths were down from 69 to 39 and deposits
rose from 44,864 to 57,090. Both armies still ended with just
two units. There were nine fewer workers in the trial.

Joining [at minute 120](results/classic_pressure_holdlate.csv)
or [at minute 145](results/classic_pressure_holddark.csv) missed the
earlier opportunity. P2 requested Dark at 145:18. In the
[last five minutes](results/classic_pressure_holddark_defense_funding.csv)
there were 143 eligible steps in the passive log. Spending
360 gold on six horsemen during that fight raised citizen
combat deaths from 20 to 49 and left 52 workers versus 86.

## Nine longer replays

We selected these maps for trouble defending. They include
the discovery case above, the [first four](results/classic_pressure_longpay.csv)
and [four more](results/classic_pressure_endrate.csv). Each starts from
the same verified Pre game as its control. Compare the common
samples from the restart to minute 150 or the earlier game
end. The observations are repeated measurements within games.

| Metric | Incumbent | `payready` |
| --- | ---: | ---: |
| Observations without land troops from Copper | 264 | 132 |
| Of those, enemy strength inside claim | 212 | 114 |
| Citizen combat deaths on land | 1,204 | 1,036 |
| Surviving workers | 668 | 624 |
| Deposited resources | 563,529 | 602,487 |
| Own military deaths | 1,715 | 1,921 |
| Own army left | 79 | 79 |
| Military exchange at training cost | +5,840 | −5,785 |
| Wins / defeats / time limits | 0 / 2 / 7 | 0 / 2 / 7 |

Across the [first](results/classic_pressure_longpay_defense_funding.csv)
and [second](results/classic_pressure_endrate_defense_funding.csv) sets
and 879, the trial made 303 extra orders. On 890 citizen combat
deaths fell from 177 to 32 and workers grew from 94 to 156.
On 889 the control reached Bronze at 80:32. The trial stayed
in Copper, deaths rose from 64 to 210 and workers fell from
94 to two. The two defeats were on the same maps in both
versions.

The [initial windows](results/classic_pressure_earlypay.csv) and
[second screen](results/classic_pressure_halfrate.csv) are for
diagnosis. A control can have an outcome after the window.
We also tried [smaller total budgets](results/classic_pressure_firstpurse.csv)
on four maps. Citizen deaths went from 188 to 222 for two
orders per age, 345 for the recent income cap and 234 for
the cap plus a quarter of new income. Those limits can expire
before a second attack. A useful follow-up is to inspect the
loss of the mine and where the new soldiers actually fight.

## Reproduction

Use Bash with the [frozen runner and group_base](CLASSIC_PLAYTEST_RECHECK.md#reproduction),
[play_pressure and window_pressure](CLASSIC_BUILDING_PRESSURE.md#reproduction)
and [set_base and play_window](CLASSIC_REPAIRS_AND_STORAGE.md#reproduction).
Use a fresh work directory, the current prepared recipes, the
release simulator from `7b5928825a`, and the normal data path.

```bash
set -eo pipefail
export EE_AI_EXP=deposits,spending
p=tools/classic_ai/pilots/recovery
basic=(paywatch payburst paywave paywage payready)
limits=(paypurse payflow paypair)
report_funding() {
    local out=$work/$1
    python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${games[@]}" >"$out.csv"
    python3 -I "$p/defense_funding.py" "${games[@]}" >"${out}_defense_funding.csv"
    for f in "$out.csv" "${out}_defense_funding.csv"; do
        cmp "$f" "docs/Ai/results/classic_pressure_${f##*/}"
    done
    games=()
}

group_base eaf883cd64
cp "$work/scripts/cutclear/classic_lua/"{militia,resource}.lua "$base/"
saved=$work/hold/safeberries/879
berries=$work/scripts/safeberries/classic_lua
mkdir -p "${saved%/*}"
python3 -I "$runner/tools/classic_ai/local_duel.py" "$saved" --exe "$exe" \
    --incumbent "$base" --seed 879 --seconds 9000 --random-civ --candidate "$berries" \
    --candidate-seat 2 --verify-save-at-ms 4350000 7200000 8700000
games=()
hold_window() {
    local group=$1 at=$2 cap=$3 tag out
    shift 3
    for tag in "$@"; do
        out=$work/$group/$tag/879
        mkdir -p "${out%/*}"
        python3 -I "$runner/tools/classic_ai/local_trial.py" "$out" --exe "$exe" \
            --incumbent "$base" --control "$berries" --source "$saved" --candidate-seat 2 \
            --at-ms "$at" --until-seconds "$cap" --candidate "$work/scripts/$tag/classic_lua"
        if [[ $tag == paywatch ]]; then
            cmp -n "$(wc -c <"$out/ticks")" "$out/ticks" "$saved/resume-$at/ticks"
        fi
        games+=(--trial "$tag" "$out")
    done
}
hold_window hold879 4350000 6600 "${basic[@]}"
report_funding hold879
hold_window holdlate 7200000 9000 "${basic[@]}"
report_funding holdlate
hold_window holddark 8700000 9000 "${basic[@]}"
report_funding holddark
hold_window long879 4350000 9000 payready
report_funding long879
hold_window firstpurse 4350000 6600 "${limits[@]}"

group_base ebc298f42b
for n in 884 885 888 889 890 891 892 895; do
    play_pressure "$work/saves" selfplan "$n" 1 9000 2700000
done
play_window firstpurse 885 2 45 100 "${limits[@]}"
play_window firstpurse 889 1 45 92 "${limits[@]}"
play_window firstpurse 895 2 45 98 "${limits[@]}"
report_funding firstpurse
for spec in '885 2 100' '889 1 92' '890 1 110' '891 2 92'; do
    read -r n seat cap <<<"$spec"
    play_window earlypay "$n" "$seat" 45 "$cap" "${basic[@]}"
done
report_funding earlypay
for spec in '884 2 123' '888 2 125' '892 1 115' '895 2 98'; do
    read -r n seat cap <<<"$spec"
    play_window halfrate "$n" "$seat" 45 "$cap" paywatch payready
done
report_funding halfrate
for n in 885 889 890 891; do
    play_window longpay "$n" "$((n == 885 || n == 891 ? 2 : 1))" 45 150 payready
done
report_funding longpay
for n in 884 888 892 895; do
    play_window endrate "$n" "$((n == 892 ? 1 : 2))" 45 150 payready
done
report_funding endrate
python3 -I "$p/defense_funding_tests.py"
lua "$p/defense_funding_tests.lua" "$work/scripts"
```
