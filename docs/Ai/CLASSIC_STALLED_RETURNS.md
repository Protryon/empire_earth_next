# When an army spends the battle walking home

On map 948 Classic sent 39 soldiers to attack the town.
It ordered 27 survivors home at minute 76. By minute 131,
all 27 were still on the return trip. Another attack could
only begin once the commander released this group.

The [follow-up](CLASSIC_HOME_ORDERS.md) keeps the normal
route for three minutes. It also tests the change with
the Town Center crew fix in 32 full games.

## Which destination did the army receive?

The [earlier return rule](CLASSIC_ARMY_RETURNS.md)
kept each short move pointed home. The engine still chose
how to get to each intermediate tile. We replayed the
withdrawal from minute 76 with each rule and recorded the
orders. A [trace reader](../../tools/classic_ai/pilots/recovery/return_progress.py)
checks that the extra logging leaves every simulation
checksum unchanged. The comparison starts when the
commander calls the group back.

| Rule on 948 | Changes of destination observed by minute 90 | Observations pointing at home | Time returning | Survivors |
|---|---:|---:|---:|---:|
| Avoid known defenses | 105 | 0 of 197 | Still moving | |
| Short legs toward home | 100 | 0 of 197 | Still moving | |
| Go directly within 28 tiles | 98 | 1 of 197 | Still moving | |
| Skip an unreachable intermediate tile | 96 | 0 of 197 | Still moving | |
| Go directly from the start | 0 | 31 of 31 | 2m 11s | 24 |
| Go directly after 90s | 12 | 26 of 48 | 3m 21s | 26 |
| Go directly after 180s | 22 | 28 of 72 | 5m 00s | 26 |

These [observations](results/classic_pressure_recalltime.csv)
come from the commander. The army was repeatedly crossing
the area around (60,58) while trying to get to (91,54).
An intermediate tile could be reachable yet leave the
group no closer to home. Giving the engine the rally
point let it plan the rest of the journey. We changed
the AI's choice of destination. The engine, movement
speed, and rules for attacking were held fixed.

## What happened in full games?

On 948, [immediate routing](results/classic_pressure_turnfinaltwo.csv)
won in 126 minutes. The [90-second delay](results/classic_pressure_turnlongtwo.csv)
won in 116½ minutes and the [180-second delay](results/classic_pressure_turnslowtwo.csv)
won in 117. With short legs alone the game lasted nearly
140 minutes. Without a change it reached the 150-minute
limit. See the parties with [no delay](results/classic_pressure_turnfinaltwo_returns.csv),
[a short delay](results/classic_pressure_turnlongtwo_returns.csv) and
[a longer delay](results/classic_pressure_turnslowtwo_returns.csv).

With the long delay a raiding party left 2.052 seconds
after the commander released the 26 survivors. Comparing
the raw unit IDs in the first attack and later rosters,
24 reappeared in this next raid and 26 in the one after.
An upgrade can change an ID, so an absent match alone
would tell us little about that soldier's fate.

The 90-second rule also changed one of six other full
games. On [920](results/classic_pressure_longfall.csv) a withdrawal
that already took just 119 seconds changed course near its
end. The next fights cost ten more citizen deaths and the
opponent finished with 76 more soldiers. The checks were
identical on 916, [930 and 939](results/classic_pressure_longfort.csv)
and [947 and 954](results/classic_pressure_longplain.csv). We chose
the longer delay to leave these normal returns alone.

We [repeated the 16 games](results/classic_pressure_homewhole.csv)
from Prehistoric with the full post search in both seats.
From Copper onward one player used short legs and the
three-minute fallback on town attacks outside deathmatch.
The [fallback alone](results/classic_pressure_changehome.csv)
changed only 948. All totals stop at each pair's last
common sample. Because 948 ended earlier, the totals for
the control differ from those in the earlier study.

| Totals | Current | Short legs and fallback |
|---|---:|---:|
| Wins / losses / time limits | 1 / 1 / 14 | 2 / 1 / 13 |
| Citizen combat deaths | 849 | 855 |
| Workers at end | 2,083 | 2,061 |
| Soldiers lost | 3,197 | 3,242 |
| Soldiers at end | 771 | 917 |
| Enemy land citizens lost | 1,658 | 1,966 |
| Enemy soldiers lost | 2,786 | 2,851 |
| Enemy workers at end | 1,773 | 1,658 |
| Enemy soldiers at end | 645 | 625 |
| Deposits | 1,678,639 | 1,660,074 |
| Enemy deposits | 1,350,940 | 1,359,597 |
| Military exchange | −43,420 | −35,505 |
| Net advantage after losses | 311,254 | 305,697 |

Classic [spent](results/classic_pressure_homewhole_spend.csv)
32,604 more on epochs and finished four epoch advances
ahead of the control in total. The [raids](results/classic_pressure_homewhole_raid_parties.csv)
killed 41 more citizens but lost 80 more soldiers. The
[town attacks](results/classic_pressure_homewhole_returns.csv)
killed one more citizen. Of 14 returning groups, 34
soldiers died on the way back. Before the change, 12 groups
turned back and lost 24. Mobilizing survivors also exposed
them to more fighting.

## A rounding error on 952

The 41 soldiers returning at minute 133 already had the
correct destination for most of their trip. At 8,137,664 ms
the sums of their coordinates were (1911,3036). The mean was
7.9608 tiles from (47,82), inside the eight-tile radius.
Classic rounded the coordinates down to (46,74) before the
distance test and got 8.0623. This happened on 70 of 275
updates. The group took 6m 38s to get home. Using the
exact position got it there in 2m 15s on the replay.
The centering check excludes carried and garrisoned soldiers.

[Changing the test from the start](results/classic_pressure_snapmean.csv)
also ended an [earlier retreat](results/classic_pressure_snapmean_returns.csv)
4.104 seconds sooner. By minute 150, Classic had 103 fewer
soldiers and the enemy had deposited 21,132 more. We kept
the original arrival test and [added a second chance](results/classic_pressure_snapboth.csv)
after three minutes. It compares squared distances using
the coordinate sums and the scaled radius, without any
division. This [released all 41](results/classic_pressure_snapboth_returns.csv)
in 3m 33s and the next raid left 184.680 seconds earlier.
Classic finished with six more soldiers. On 948 this last
change left every check unchanged. These are two
selected problem cases. Fresh games are needed to measure
the overall effect.

## Reproduction

Use the [runner, groups and controls](CLASSIC_ARMY_RETURNS.md#reproduction)
including `engine_for`, `play_pressure` and the full games
through `turnpre`. The two saves on 948 also let us check
a second point along the route. The numbers in the commands
are game milliseconds for saving and seconds for stopping.

```bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
group_base 855379d01a
exe=$bin/ee-sim-855379d01a
export EE_AI_EXP=deposits,spending
mkdir -p "$work/marsh/selfplan"
python3 -I "$runner/tools/classic_ai/local_duel.py" "$work/marsh/selfplan/948" \
    --exe "$exe" --seed 948 --seconds 5400 --incumbent "$base" --random-civ \
    --verify-save-at-ms 4560000 4740000
play_pressure "$work/marsh" turncopper 952 1 8460 7980000
m=$work/marshroad
y=$work/yard
resume_return() {
    local folder=$1 tag=$2 n=$3 src=$4 at=$5 seconds=$6
    local -a opt=()
    if [[ $src != selfplan ]]; then opt+=(--control "$work/scripts/$src/classic_lua"); fi
    mkdir -p "$folder/$tag"
    python3 -I "$runner/tools/classic_ai/local_trial.py" "$folder/$tag/$n" --exe "$exe" \
        --incumbent "$base" --source "$work/marsh/$src/$n" --candidate-seat 1 \
        --candidate "$work/scripts/$tag/classic_lua" "${opt[@]}" --at-ms "$at" --until-seconds "$seconds"
}
for t in legtrack turntrack turnlasttrack turnsolidtrack turnlongtrack turnslowtrack turnfinaltrack \
         turncopper turnlast turnsolid turnlong turnslow turnfinal turnhome turnprecise; do
    resume_return "$m" "$t" 948 selfplan 4560000 5400
done
for t in turntrack turncentroid turnmean turnprecise; do
    resume_return "$y" "$t" 952 turncopper 7980000 8460
done
tests=(--observe "$m/legtrack/948" control)
for t in turncopper turnlast turnsolid turnlong turnslow turnfinal; do
    label=${t}track
    if [[ $t == turncopper ]];then label=turntrack;fi
    tests+=(--observe "$m/$label/948" "$m/$t/948")
done
cmp "$m/turnslow/948/ticks" "$m/turnhome/948/ticks"
python3 -I "$p/return_progress.py" "${tests[@]}" --observe "$y/turntrack/952" control \
    --observe "$y/turncentroid/952" control --trial "$m/turnhome/948" --trial "$m/turnprecise/948" \
    --trial "$y/turnmean/952" --trial "$y/turnprecise/952" >"$work/recalltime.csv"
python3 -I "$p/return_progress_tests.py"
v=$work/scripts/turnprecise/classic_lua
lua "$p/push_return_tests.lua" "$v/army.lua" "$v/lib/groups.lua"
```

The full games share the controls above. The following
function runs a missing trial once. Two rules can call the
same library with different settings, so each comparison
names the exact script differences it expects.

```bash
compare_return() {
    local dir=$1 before=$2 trial=$3 name=$4 modules=$5 n mod
    local out=$work/$name
    local -a args=(--label "$trial")
    shift 5
    for mod in $modules; do args+=(--module "$mod.lua"); done
    for n in "$@"; do
        if [[ ! -d $dir/$trial/$n ]]; then
            play_pressure "$dir" "$trial" "$n" "$((1+n%2))" 9000
        fi
        args+=(--pair "$dir/$before/$n" "$dir/$trial/$n")
    done
    python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$out.csv"
    python3 -I "$p/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
    python3 -I "$p/raid_parties.py" --scores "$out.csv" "$dir/$before" "$dir/$trial" >"${out}_raid_parties.csv"
    python3 -I "$p/raid_parties.py" --pushes --returns --scores "$out.csv" \
        "$dir/$before" "$dir/$trial" >"${out}_returns.csv"
}
live=$work/live
mods='army trial_groups'
for t in turnlong turnslow turnfinal; do
    compare_return "$live" turncopper "$t" "${t}two" "$mods" 948 952
done
compare_return "$live" turncopper turnlong longplain "$mods" 947 954
compare_return "$live" selfplan turnhome homewhole "$mods" {945..960}
compare_return "$live" turncopper turnhome changehome "$mods" {945..960}
for n in 948 952; do cmp "$live/turnhome/$n/ticks" "$live/turnslow/$n/ticks"; done
compare_return "$live" turnhome turnmean snapmean trial_groups 948 952
compare_return "$live" turnhome turnprecise snapboth trial_groups 948 952
group_base cede6555d2
engine_for 914
compare_return "$work/saves" turncopper turnlong longfall "$mods" 916 920
engine_for 930
compare_return "$work/fresh" turncopper turnlong longfort "$mods" 930 939
```

For the two raids that left immediately after the first
attack returned on 948, use the following membership check.
The times select this attack and the next two raid launches
in the three-minute test.

```bash
python3 -I - "$live/turnhome/948/game.log" <<'PY'
import re, sys
launch = {4366088: set(), 4889348: set(), 5222798: set()}
for line in open(sys.argv[1]):
    m = re.match(r"EE-AI (\d+) p1 next next.print classic_lua (?:party|push)\.sent .*?members=([0-9,]+)", line)
    if m and int(m[1]) in launch:
        launch[int(m[1])].update(m[2].split(","))
original, first, second = launch.values()
assert tuple(map(len, launch.values())) == (39, 26, 29)
assert (len(original & first), len(original & second)) == (24, 26)
PY
```
