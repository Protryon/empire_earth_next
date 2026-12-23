# Meeting a raid before the first worker is hit

In the [High replay](results/classic_pressure_anchorseat.csv), one
order at 54:39 changed the rest of the game. Classic sent
six soldiers toward raiders at 63,43. The defending side
lost 104 citizens in combat over 150 minutes, down from 228.
It ended with 107 workers and 30 soldiers, up from 48 and
three. The other army grew too. In 16 new Low games this
response gained a win, but Classic sent fewer raids, lost
ten more citizens and deposited 1.8% less. This is an
experiment. [The other seat and smaller response
groups](CLASSIC_RESPONSE_CREWS.md) give a different picture.

## What releases the defenders

The `earlyanchor` pilot uses the existing three-second
siege check from Copper, outside Deathmatch. A visible siege
target still takes priority. Otherwise Classic looks for at
least three visible armed land soldiers within 24 tiles of
town. It considers up to 12, in the order returned by the
AI interface. The first on-map target near at least three
citizens within 12 tiles is eligible.

* If three friendly armed mobile soldiers are already within
  eight tiles of the target, keep the existing defense.
* Find other friendly soldiers within 24 tiles of the target
  who can hurt it. Skip soldiers attacking, siege weapons,
  passengers, immobile units and soldiers already committed
  by the militia. At least two eligible soldiers must be idle.
* Send the nearest three to eight who can reach the target.
  An accepted order reserves them for nine seconds. The
  army respects this assignment. A refusal leaves them free.

Here “two idle” applies to the pool. A nearer soldier on
the move can get the order ahead of a distant idle one.
The [tests](../../tools/classic_ai/pilots/recovery/approach_tests.lua)
check the thresholds, tie breaks, temporary assignments,
refusal handling and siege priority.

## From verified saves

The [Low windows](results/classic_pressure_alertlow.csv) cover the
same 12 attacks for the four main variants. The earlier and
shorter experiments used subsets selected before the next
round. Each row below sums changes against its own controls.
Negative deaths mean the pilot saved units. Deposits are
credited resources. Several positions ended during a fight.

| Rule | Attacks | Control citizen deaths | Citizen deaths | Workers left | Soldier deaths | Deposits |
|---|---:|---:|---:|---:|---:|---:|
| Send even a single soldier, `earlycall` | 6 | 190 | +42 | −86 | +14 | −3,516 |
| Only idle soldiers, even one, `earlyidle` | 6 | 190 | +32 | −98 | +18 | −1,087 |
| Three or more, skip existing coverage, `earlygroup` | 12 | 427 | −19 | +3 | +18 | +2,234 |
| Also require half the visible enemy count, `earlybalance` | 12 | 427 | −11 | −12 | +16 | +1,431 |
| Stand by the closest worker, `earlystand` | 6 | 190 | +21 | −16 | +24 | −1,028 |
| Two idle in the pool, `earlyanchor` | 12 | 427 | −29 | −1 | +11 | +1,027 |
| Allow five moving soldiers instead, `earlybusy` | 12 | 427 | −27 | +6 | +25 | +2,356 |
| Require the workers within eight, `earlyclose` | 6 | 206 | −13 | −10 | +24 | +2,071 |

On 953 the two-idle rule saved 26 citizens. The other 11
together saved three. In [four separate High windows](results/classic_pressure_alerthigh.csv)
the same rule saved 16 of 204 citizen deaths and lost four
fewer soldiers. Each started from an unmodified position
at minutes 41, 62, 101 or 128. Adding those windows does
not predict a game with all earlier decisions in effect.
The observation-only `earlysight` checks matched throughout.
We used [the corrected loader](CLASSIC_ATTACKER_TILE.md)
for 968.

## From Prehistoric

The [four pressured Low starts](results/classic_pressure_firstanchor.csv)
used the original defending seats, P2 on 946 and 949 and
P1 on 953 and 975. Byzantine Rome on High used
the third playtest map, both sides controlled by Classic.
The [16 new Low starts](results/classic_pressure_firwake.csv) used
player one on even seeds and player two on odd seeds. They
are a different sample. In the controls the tested seat
had more deposits on 13 of 16 maps and finished with
2,799 workers against 1,293 in the other seat.

| Total | Four Low | Four with response | High | High with response | New 16 | New with response |
|---|---:|---:|---:|---:|---:|---:|
| Wins / losses | 0 / 1 | 0 / 1 | 0 / 0 | 0 / 0 | 3 / 0 | 4 / 0 |
| Citizen combat deaths | 587 | 532 | 228 | 104 | 246 | 256 |
| Soldier deaths | 613 | 590 | 262 | 170 | 3,283 | 3,087 |
| Workers left | 267 | 288 | 48 | 107 | 2,799 | 2,744 |
| Soldiers left | 44 | 31 | 3 | 30 | 1,204 | 1,125 |
| Enemy soldiers left | 296 | 340 | 78 | 102 | 224 | 244 |
| Deposits | 256,351 | 263,293 | 54,831 | 77,971 | 1,823,028 | 1,789,431 |
| Military exchange | +14,640 | +15,735 | +6,750 | +4,100 | −50,740 | −38,990 |

In the four Low starts, 949 accounted for 55 additional
workers. On 946 the caller lost 38 fewer citizens but ended
with no soldiers. On 975 both versions lost, with the pilot
losing 200 seconds earlier. The [Low spending](results/classic_pressure_firstanchor_spend.csv)
and [High spending](results/classic_pressure_anchorseat_spend.csv)
use the earlier end of each pair.

In the new set 983 became a win at 144:19. Four maps with
no early response matched the entire control trace. On all
other maps the first change followed a call by less than a
second. Classic sent [167 raids instead of 215](results/classic_pressure_firwake_raid_parties.csv)
and [21 town attacks instead of 25](results/classic_pressure_firwake_returns.csv).
Raiding groups killed 485 citizens against 623. On the map
as a whole the enemy gained 32,429 deposits. Classic ended
two epoch advances behind in total. Compare the
[spending records](results/classic_pressure_firwake_spend.csv) as
well as the favorable change in military exchange.

## Throughput

With a maximum of 14 concurrent games on a 16-core machine,
the 32 new full games and 16 control continuations took
810.26 wall seconds. Together they advanced 102.02 game
hours, or 453 times real time including startup. All
109,752 checks after the 45-minute saves matched. Each
job ran in a 2 GiB memory group and used 242.4 MiB at peak
on average, with a maximum of 245.3 MiB. Other tests shared
the machine. Use the [paired timing](CLASSIC_REPLAY_TIMING.md)
for changes between simulator builds.

## Reproduction

Use the [frozen runner and group_base](CLASSIC_PLAYTEST_RECHECK.md#reproduction)
and [play_pressure](CLASSIC_BUILDING_PRESSURE.md#reproduction).
Set `bin` to a directory containing release executables named
`ee-sim-<commit>`. Prepare the pilots from this revision in
`$work/scripts`. Use an empty directory for the games.

```bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
export EE_AI_EXP=deposits,spending
group_base d4b53524c7
alert_branch() {
    local src=$1 out=$2 tag=$3 seat=$4 at=$5 stop=$6
    mkdir -p "$(dirname "$out")"
    python3 -I "$runner/tools/classic_ai/local_trial.py" "$out" --exe "$exe" \
        --source "$src" --candidate-seat "$seat" --incumbent "$base" \
        --candidate "$work/scripts/$tag/classic_lua" --at-ms "$at" --until-seconds "$stop"
}
alert_capture() {
    local n=$1 seat=$2 begin=$3 end=$4 tag src trials
    local at=$((begin*60000)) stop=$((end*60))
    shift 4
    src=$work/alarm
    trials=$work/warn
    exe=$bin/ee-sim-855379d01a
    if (( n > 960 )); then exe=$bin/ee-sim-ba093cef04; fi
    if (( n == 968 )); then
        src=$work/mendpass
        exe=$bin/ee-sim-013c27381a
    elif (( n == 1323416794 )); then
        src=$work/coast$begin
        trials=$work/warn$begin
        exe=$bin/ee-sim-2e1a94c3c9
    fi
    play_pressure "$src" selfplan "$n" "$seat" "$stop" "$at"
    for tag in "$@"; do
        alert_branch "$src/selfplan/$n" "$trials/$tag/$n" "$tag" "$seat" "$at" "$stop"
        positions+=(--trial "$tag" "$trials/$tag/$n")
    done
    cmp "$src/selfplan/$n/resume-$at/ticks" "$trials/earlysight/$n/ticks"
}
alert_rows() {
    python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing \
        "${positions[@]}" >"$work/$1.csv"
}
positions=()
for spec in \
    '947 1 72 83 earlysight earlycall earlyidle earlygroup earlybalance earlystand earlyanchor earlybusy earlyclose' \
    '953 1 114 129 earlysight earlycall earlyidle earlygroup earlybalance earlystand earlyanchor earlybusy earlyclose' \
    '954 2 96 108 earlysight earlycall earlyidle earlygroup earlybalance earlystand earlyanchor earlybusy earlyclose' \
    '960 2 136 146 earlysight earlycall earlyidle earlygroup earlybalance earlystand earlyanchor earlybusy' \
    '946 2 101 110 earlysight earlycall earlyidle earlygroup earlybalance earlystand earlyanchor earlybusy earlyclose' \
    '957 2 99 110 earlysight earlycall earlyidle earlygroup earlybalance earlystand earlyanchor earlybusy' \
    '949 2 88 99 earlysight earlygroup earlybalance earlyanchor earlybusy earlyclose' \
    '952 2 138 149 earlysight earlygroup earlybalance earlyanchor earlybusy' \
    '962 2 126 138 earlysight earlygroup earlybalance earlyanchor earlybusy' \
    '964 1 130 142 earlysight earlygroup earlybalance earlyanchor earlybusy' \
    '968 1 108 119 earlysight earlygroup earlybalance earlyanchor earlybusy' \
    '975 1 63 74 earlysight earlygroup earlybalance earlyanchor earlybusy earlyclose'; do
    read -ra fields <<<"$spec"
    alert_capture "${fields[@]}"
done
alert_rows alertlow
positions=()
for spec in \
    '1323416794 2 41 58 earlysight earlygroup earlybalance earlyanchor earlybusy' \
    '1323416794 2 62 79 earlysight earlygroup earlybalance earlyanchor earlybusy' \
    '1323416794 2 101 118 earlysight earlygroup earlybalance earlyanchor earlybusy earlyclose' \
    '1323416794 2 128 148 earlysight earlygroup earlybalance earlyanchor earlybusy earlyclose'; do
    read -ra fields <<<"$spec"
    alert_capture "${fields[@]}"
done
alert_rows alerthigh
lua "$p/approach_tests.lua" "$work/scripts/earlyanchor/classic_lua/militia.lua"
```

Use the new crew and return rules in both seats for the
full games. Only the selected seat gets the new militia
script. Each set has its own output directory. The function
below lets the same control serve a second comparison with
the other player changed.

```bash
group_base 17d6711a3e
exe=$bin/ee-sim-013c27381a
alert_full() {
    local original=$1 folder=$2 before=$3 tag=$4 name=$5 seats=$6 save=$7
    local n seat out=$work/$name
    local -a args=(--label "$tag" --module militia.lua)
    shift 7
    for n in "$@"; do
        seat=$((1+n%2))
        if [[ $seats == other ]]; then seat=$((3-seat)); fi
        if [[ $seats == held ]]; then
            case $n in
                946|949|1323416794) seat=2 ;;
                953|975) seat=1 ;;
            esac
        fi
        if [[ ! -d $original/$before/$n ]]; then
            play_pressure "$original" "$before" "$n" "$seat" 9000 "$save"
        fi
        if [[ ! -d $folder/$tag/$n ]]; then
            play_pressure "$folder" "$tag" "$n" "$seat" 9000
        fi
        args+=(--pair "$original/$before/$n" "$folder/$tag/$n")
    done
    python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$out.csv"
    python3 -I "$p/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
}
party_records() {
    local out=$work/$1
    python3 -I "$p/raid_parties.py" --scores "$out.csv" "$2" "$3" >"${out}_raid_parties.csv"
    python3 -I "$p/raid_parties.py" --pushes --returns --scores "$out.csv" \
        "$2" "$3" >"${out}_returns.csv"
}
calls=$work/firstcall
firs=$work/firs
alert_full "$calls" "$calls" selfplan earlyanchor firstanchor held "" 946 949 953 975
alert_full "$calls" "$calls" selfplan earlyanchor anchorseat held "" 1323416794
alert_full "$firs" "$firs" selfplan earlyanchor firwake first 2700000 {977..992}
party_records firwake "$firs/selfplan" "$firs/earlyanchor"
```
