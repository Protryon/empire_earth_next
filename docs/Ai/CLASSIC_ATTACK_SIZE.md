# How many soldiers to send at a town

Keep the limit of 48. On the four maps tested, sending
more troops destroyed more buildings during the first
battles. It took **14 and 17 extra minutes** to win the two
games Classic won either way. The other two ran to the same
150-minute limit with more enemy workers and soldiers alive.

These were deliberately favorable cases for a larger attack.
We looked for a known enemy town, Bronze or later, and enough
healthy soldiers to reach the cap after leaving a reserve.
The first opportunities on 949, 951, 957 and 970 would send
64, 52, 54 and 61 soldiers. We tried two changes.

* `pushwide` raises the cap to 64 while keeping the usual
  calculation for the number of soldiers needed at home.
* `pushrank` takes the 48 soldiers with the highest product
  of hit points and attack. Ties keep their original order.
  This may send away the units most useful at home.

Both pilots used the usual launch test and omitted deathmatch.
The [earlier full-post rule](CLASSIC_GUARD_RANGE.md) was
active on both sides. These runs preceded the
[change to stalled withdrawals](CLASSIC_HOME_ORDERS.md).

## The first battles

We checked the [saved fights](results/classic_pressure_gatepilot4.csv)
against an extra [roster trace](../../tools/classic_ai/pilots/recovery/pushtrace.patch).
The trace kept every communication check identical.
The [individual attacks](results/classic_pressure_gatepilot4_returns.csv)
show why the damage from the attack alone can mislead us.
Changing the group changed the number of separate attacks.
Kills elsewhere also count toward winning.

| Across four saved fights | Original | Up to 64 | Ranked 48 |
|---|---:|---:|---:|
| Town attacks launched | 7 | 4 | 5 |
| Soldiers sent, counting repeat trips | 336 | 231 | 239 |
| Workers killed by those groups | 73 | 110 | 120 |
| Buildings destroyed by those groups | 22 | 60 | 34 |
| Soldiers lost by those groups | 38 | 47 | 66 |
| All enemy land citizen losses | 189 | 186 | 213 |
| All friendly citizen combat deaths | 11 | 4 | 9 |
| Military exchange across the map | −2,915 | −6,010 | −5,270 |

## From the start

The same two maps ended in a win with each plan. On 951 the
larger group delayed victory by 826 seconds, on 970 by 1,006.
Sorting by fighting strength cost 532 and 510 seconds.
The table adds final counts across the four starts.
Spending and deposits include the extra time in those games.
In military exchange a positive number favors Classic.

| Across four full games | Original | Up to 64 | Ranked 48 |
|---|---:|---:|---:|
| Citizen combat deaths | 32 | 28 | 31 |
| Military deaths | 576 | 585 | 627 |
| Buildings lost | 14 | 24 | 24 |
| Workers left | 731 | 688 | 713 |
| Soldiers left | 498 | 414 | 407 |
| Opposing workers left | 47 | 198 | 107 |
| Opposing soldiers left | 6 | 28 | 15 |
| Deposited | 472,813 | 471,812 | 479,056 |
| Military exchange | −8,000 | −8,930 | −11,035 |

| Pilot and maps | Results | Cost | Group records |
|---|---|---|---|
| Larger, 949 to 957 | [Three games](results/classic_pressure_widelead.csv) | [Spending](results/classic_pressure_widelead_spend.csv) | [Attacks](results/classic_pressure_widelead_returns.csv) and [raids](results/classic_pressure_widelead_raid_parties.csv) |
| Larger, 970 | [One game](results/classic_pressure_widefinish.csv) | [Spending](results/classic_pressure_widefinish_spend.csv) | [Attacks](results/classic_pressure_widefinish_returns.csv) and [raids](results/classic_pressure_widefinish_raid_parties.csv) |
| Ranked, 949 to 957 | [Three games](results/classic_pressure_ranklead.csv) | [Spending](results/classic_pressure_ranklead_spend.csv) | [Attacks](results/classic_pressure_ranklead_returns.csv) and [raids](results/classic_pressure_ranklead_raid_parties.csv) |
| Ranked, 970 | [One game](results/classic_pressure_rankfinish.csv) | [Spending](results/classic_pressure_rankfinish_spend.csv) | [Attacks](results/classic_pressure_rankfinish_returns.csv) and [raids](results/classic_pressure_rankfinish_raid_parties.csv) |

## Reproduction

Use the [two sets of full-game controls](CLASSIC_HOME_ORDERS.md#reproduction)
and its `play_pressure` setup. Prepare the scripts from this
revision. For the four saved fights the times in each row
are the seed, seat, first minute and last minute.

```bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
group_base 855379d01a
export EE_AI_EXP=deposits,spending
branches=()
for spec in '949 1 117 135' '951 1 66 85' '957 1 98 117' '970 2 97 115'; do
    read -r n seat begin end <<<"$spec"
    exe=$bin/ee-sim-855379d01a
    if (( n > 960 )); then exe=$bin/ee-sim-ba093cef04; fi
    at=$((begin*60000))
    stop=$((end*60))
    play_pressure "$work/heavy" selfplan "$n" 1 "$stop" "$at"
    src=$work/heavy/selfplan/$n
    for tag in pushtrace pushwide pushrank; do
        mkdir -p "$work/gates/$tag"
        out=$work/gates/$tag/$n
        python3 -I "$runner/tools/classic_ai/local_trial.py" "$out" --exe "$exe" \
            --incumbent "$base" --source "$src" --candidate-seat "$seat" --at-ms "$at" \
            --until-seconds "$stop" --candidate "$work/scripts/$tag/classic_lua"
        branches+=(--trial "$tag" "$out")
    done
    cmp "$src/resume-$at/ticks" "$work/gates/pushtrace/$n/ticks"
done
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing \
    "${branches[@]}" >"$work/gatepilot4.csv"
python3 -I "$p/raid_parties.py" --pushes --returns "${branches[@]}" >"$work/gatepilot4_returns.csv"
```

For the full runs use [the comparison function](CLASSIC_STALLED_RETURNS.md#reproduction)
`compare_return` with only the army module changing.

```bash
for variant in wide rank; do
    exe=$bin/ee-sim-855379d01a
    compare_return "$work/live" selfplan "push$variant" "${variant}lead" army 949 951 957
    exe=$bin/ee-sim-ba093cef04
    compare_return "$work/pines" selfplan "push$variant" "${variant}finish" army 970
done
```
