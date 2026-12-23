# Giving crews and retiring armies one destination

Two small changes affect orders in Classic. The first keeps
a normal withdrawal on its existing route. When a town attack
is still trying to get home after three minutes, the army
passes the rally point directly to the engine. If the rounded
center of the group is outside the arrival radius, the army
also checks its exact center. This applies from Copper outside
deathmatch. The deadline is stored with the group. It does
not affect raids or the outward journey.

The second keeps a worker's first accepted building
destination for the current update. If a proposed crew
overlaps a crew going somewhere else, the second order
waits. Orders to the same destination are allowed. A refused
order leaves the gathering list alone. The script skips
an extra garrison grant at a partly occupied Town Center
so the next arrival can finish the promotion. This applies
from Bronze in the land economy that hires for available
jobs. The [crew study](CLASSIC_CAPITOL_CREWS.md) describes
the grant and the existing permission to use it.

## Why keep the original route for three minutes?

The [previous pilot](CLASSIC_STALLED_RETURNS.md) pointed
every short move toward home. On [four more starts](results/classic_pressure_pineattack.csv)
it changed two games. On 962 it turned a win into a time
limit. The [first withdrawal](results/classic_pressure_pineattack_returns.csv)
had taken only 74 seconds in the control. On 966 Classic
ended an epoch behind.

The [combination with crew dispatch](results/classic_pressure_pinecombine.csv)
gave the same results on all four. [Testing dispatch by itself](results/classic_pressure_pineteam.csv)
on 961 to 964 also changed no checks. The [commands](results/classic_pressure_pineteam_capitol.csv)
show the difference between skipping a failed grant and
changing the simulation. On [four earlier maps](results/classic_pressure_maycombined.csv)
the combined pilot gained 339 enemy land citizen losses but
finished with 41 fewer soldiers and deposited 6,411 less.

We tested [waiting three minutes](results/classic_pressure_stalltime.csv)
on the two slow returns, then from the start on
[948, 952 and 954](results/classic_pressure_maystall.csv) and
[962, 966 and 973](results/classic_pressure_pinestall.csv). These
are targeted checks.

* On 948 all 27 survivors reached home in 7m 44s
  against 55m 04s. The [two later attacks](results/classic_pressure_maystall_returns.csv)
  helped Classic win in 118m 53s. The control reached the time limit.
* On 952 the group took 1m 55s from the saved withdrawal.
  The save came from the earlier experiment. When playing from
  Prehistoric, the control never reached that situation.
  All checks matched on both 952 and 954.
* On 962 the first withdrawal stayed unchanged. The
  [second](results/classic_pressure_pinestall_returns.csv) took
  3m 33s against 3m 50s and brought back the same 37 soldiers.
  Classic won 29.925 seconds sooner. The other two games
  were identical.

## Combined check from Prehistoric

Both AIs started with the full post search at `855379d01a`.
One seat added the two changes. Odd seeds used player two,
even seeds player one. Random civilizations, Low resources,
150-minute limit. We reused the [first 16 controls](results/classic_pressure_maycrew.csv),
then scored [16 more](results/classic_pressure_pinecrew.csv). These
are matched comparisons including games used to pick the
rules. Each comparison stops at the earlier common sample.
Only six games changed a simulation check. We do not have
enough independent results to estimate a general win rate.

| Measure | Control | Combined | Change |
|---|---:|---:|---:|
| Wins / losses / caps | 4 / 2 / 26 | 5 / 2 / 25 | +1 win |
| Citizen combat deaths | 1,758 | 1,739 | −19 |
| Workers at end | 3,877 | 3,898 | +21 |
| Boat losses | 340 | 325 | −15 |
| Military deaths | 5,928 | 5,969 | +41 |
| Army at end | 1,344 | 1,475 | +131 |
| Enemy land citizens lost | 2,889 | 2,953 | +64 |
| Enemy soldiers lost | 5,567 | 5,570 | +3 |
| Enemy workers at end | 3,799 | 3,668 | −131 |
| Enemy army at end | 1,545 | 1,532 | −13 |
| Deposits | 3,125,985 | 3,128,071 | +2,086 |
| Enemy deposits | 2,970,553 | 2,958,346 | −12,207 |
| Military exchange | −32,930 | −34,725 | −1,795 |
| Net advantage after losses | 149,277 | 166,700 | +17,423 |

On 946, 949 and 953 the combined result matched the
crew rule alone. On 948 the combined result matched the
delayed return alone. With the earlier win on 948 the
[garrison count](results/classic_pressure_maycrew_capitol.csv)
includes only four redirects in the control. The longer
crew-only study counted five. No redirects remained.
Across both sets the number of accepted grants fell by
one. Repeated orders to the same building rose from 436
to 445. Town Centers added rose from 309 to 310.
The number of deliveries getting a 50% bonus stayed at 676.

On the second 16, deposits fell by 2,038 and the net
advantage fell by 5,091. On 967 the [Town Center orders](results/classic_pressure_pinecrew_capitol.csv)
first affected play at 7,210,673 ms. The script sent six
people to 33556142 and skipped a grant for three. Classic
lost one more citizen and 13 more soldiers, ending with
seven fewer workers and six fewer soldiers. We kept the
change for the conflicting destinations and the available
space at occupied centers. We saw no consistent increase
in resource income.

[Spending on the first set](results/classic_pressure_maycrew_spend.csv)
and [second set](results/classic_pressure_pinecrew_spend.csv)
rose by 12,485 for soldiers and 8,712 for epochs in total.
Classic finished one epoch advance ahead overall.
The [first](results/classic_pressure_maycrew_returns.csv) and
[second](results/classic_pressure_pinecrew_returns.csv) sets of
town attacks killed 208 citizens against 160 and destroyed
134 buildings against 129. Both versions lost 27 soldiers
on the return trip. See also the [first](results/classic_pressure_maycrew_raid_parties.csv)
and [second](results/classic_pressure_pinecrew_raid_parties.csv)
sets of raids. The whole-game count of enemy land citizens
includes removals from the map as well as combat deaths.

On [the third playtest map](results/classic_pressure_crewseat.csv),
with current Classic in both seats, the second seat's
[upgrade orders](results/classic_pressure_crewseat_capitol.csv)
included no redirects. Every simulation check matched.
Byzantine Rome had 228 citizen combat deaths and ended
with 48 workers and three soldiers. This High game used
the playtest setup, with the AI taking the human seat.

## Save continuity

We replayed the combined version on 948 and 949 with
checkpoints bracketing the retreat deadline and the
Town Center order. The uninterrupted games matched the
ordinary full runs. Each saved continuation matched all
remaining communication checks, including AI state.

| Seed | Actual save time in ms | Matching checks |
|---|---:|---:|
| 948 | 4,740,521 | 2,798 |
| 948 | 4,800,371 | 2,728 |
| 949 | 7,200,356 | 2,105 |
| 949 | 7,260,206 | 2,035 |

## Reproduction

Use the [return trials](CLASSIC_STALLED_RETURNS.md#reproduction)
through `resume_return` and the [other 16 controls](CLASSIC_RAID_RETURNS.md#reproduction)
in `$work/pines`. Prepare the overlays from this revision
including `turnstall`, `homedirect` and `stallcrew`.
Keep the earlier versions of the scripts in `$base` for the
opponent. The High game uses the same lobby and seats as the
[building tests](CLASSIC_BUILDING_PRESSURE.md#reproduction).

```bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
group_base 855379d01a
exe=$bin/ee-sim-855379d01a
export EE_AI_EXP=deposits,spending
live=$work/live
m=$work/marshroad
y=$work/yard
resume_return "$m" turnstall 948 selfplan 4560000 5400
resume_return "$y" turnstall 952 turncopper 7980000 8460
python3 -I "$p/return_progress.py" --trial "$m/turnstall/948" --trial "$y/turnstall/952" >"$work/stalltime.csv"
home_orders() {
    local dir=$1 trial=$2 name=$3 n out
    local -a args=(--label "$trial")
    shift 3
    out=$work/$name
    case "$trial" in
        capdirect) args+=(--audit-garrisons --module civ.lua) ;;
        turn*) args+=(--module army.lua --module trial_groups.lua) ;;
        *) args+=(--audit-garrisons --module army.lua --module trial_groups.lua --module civ.lua) ;;
    esac
    for n in "$@"; do
        local seat=$((1+n%2))
        if [[ $name == crewseat ]]; then seat=2; fi
        play_pressure "$dir" "$trial" "$n" "$seat" 9000
        args+=(--pair "$dir/selfplan/$n" "$dir/$trial/$n")
    done
    local -a games=(--scores "$out.csv" "$dir/selfplan" "$dir/$trial")
    python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$out.csv"
    case "$trial" in
        capdirect|stallcrew)
            python3 -I "$p/capitol_orders.py" "${games[@]}" >"${out}_capitol.csv" ;;
    esac
    if [[ $name == crewseat || $trial == homedirect || $trial == capdirect ]]; then return 0; fi
    python3 -I "$p/raid_parties.py" --pushes --returns "${games[@]}" >"${out}_returns.csv"
    if [[ $trial == stallcrew ]]; then
        python3 -I "$p/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
        python3 -I "$p/raid_parties.py" "${games[@]}" >"${out}_raid_parties.csv"
    fi
}
home_orders "$live" turnstall maystall 948 952 954
home_orders "$live" homedirect maycombined 946 948 949 953
home_orders "$live" stallcrew maycrew {945..960}

v=$work/scripts/stallcrew/classic_lua
lua "$p/push_return_tests.lua" "$v/army.lua" "$v/lib/groups.lua" stall
lua "$p/capitol_dispatch_tests.lua" "$v/civ.lua" direct
mkdir -p "$work/rewind/stallcrew"
for n in 948 949; do
    at=(4740000 4800000)
    if [[ $n == 949 ]]; then at=(7200000 7260000); fi
    python3 -I "$runner/tools/classic_ai/local_duel.py" "$work/rewind/stallcrew/$n" \
        --exe "$exe" --seed "$n" --seconds 9000 --incumbent "$base" --random-civ \
        --candidate "$v" --candidate-seat "$((1+n%2))" --verify-save-at-ms "${at[@]}"
    cmp "$work/rewind/stallcrew/$n/ticks" "$live/stallcrew/$n/ticks"
done

exe=$bin/ee-sim-ba093cef04
pine=$work/pines
home_orders "$pine" turnstall pinestall 962 966 973
home_orders "$pine" capdirect pineteam {961..964}
home_orders "$pine" turnprecise pineattack 961 962 965 966
home_orders "$pine" homedirect pinecombine 961 962 965 966
home_orders "$pine" stallcrew pinecrew {961..976}
exe=$bin/ee-sim-2e1a94c3c9
play_pressure "$work/seatcheck" selfplan 1323416794 2 9000
home_orders "$work/seatcheck" stallcrew crewseat 1323416794
```
