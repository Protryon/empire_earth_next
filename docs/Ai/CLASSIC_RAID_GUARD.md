# How much of the army can leave?

On 831 the newer opponent in the [third playtest rematch](CLASSIC_PLAYTEST_RECHECK.md)
sent 14 of 16 available soldiers raiding while its group was
already fighting. The visible enemy inside the claim was 85%
as strong as the whole land army. This gave us a test for
holding more of the group in reserve.

## The two departures

The [launch record](results/classic_pressure_raidlaunch.csv) joins
each decision to the party roster. P2 first left at 54:23,
5.108 seconds after a hit on a citizen. The first contact was
only 1.759 seconds later. A raid order can still contribute to
a nearby fight. That party lost three soldiers and returned 11.
The visible force that prompted its retreat had strength
102,297 to 16,725.

The next raid left 5.108 seconds after the previous party ended.
The ordinary minute of cooldown starts when the group begins
to escape. It had nearly elapsed by the time the survivors
rejoined the pool. Seven unit IDs appeared on both rosters.
The second party lost 15 out of 17 for two enemy citizens and
one soldier. These kills use the [party attribution rules](CLASSIC_RAID_TARGETS.md#counting-the-raid-itself).

## Protecting home

All experiments change one seat from the same verified save at
minute 45. They leave existing parties, Stone raids and Deathmatch
alone. The [passive observer](../../tools/classic_ai/pilots/recovery/raidcoverwatch.patch)
recorded the launch conditions and matched the control checksums.

| [831 P2, by minute 80](results/classic_pressure_failtimer.csv) | Own citizen combat deaths | Workers | Army | Enemy land losses | Deposits |
| --- | ---: | ---: | ---: | ---: | ---: |
| Current | 65 | 56 | 9 | 14 | 14,668 |
| Restart cooldown at disband | 40 | 74 | 1 | 12 | 16,647 |
| Hold if a worker was hit | 31 | 64 | 8 | 7 | 17,353 |
| Reserve in proportion to threat | 24 | 90 | 12 | 11 | 18,442 |
| Send half after a hit | 19 | 116 | 19 | 14 | 21,853 |
| Wait for the group to arrive | 13 | 105 | 16 | 17 | 19,029 |

The [longer trials](results/classic_pressure_failfate.csv) looked good
at the last shared sample, minute 117. The control had no workers
left, compared with 96, 91 and 131 for the last three variants.
The actual results were much closer. Proportional defense lost
at 148:07 instead of 117:10. Sending half and waiting for arrival
reached minute 150 with only four and six land workers left
respectively. Delaying defeat did not restore the economy.

## Other towns

We selected 11 more positions with raids around a sighting or
worker losses. The programs use what Classic knows at departure.
The selection can include a threat that only appeared later.
There were **90 Copper or later departures**, including 29 while
the pool was fighting. Of the 90, 17 had a nonzero threat in
the claim. Another 15 departures in the position reports include
earlier raids without the Copper roster. For 70 of the 90 the
previous party had fled and the next departed within a minute of
disbanding.

* `raidfit` leaves at least two and at least the fraction of the
  pool equal to threat strength divided by own army strength,
  rounding up. Require seven left to send. This would change
  six launches.
* `raidhalf` sends half the usual number, rounding down, if a
  citizen was hit within 24 tiles of town during the past
  minute. The hit record disappears on death. This would
  change seven launches. `raidcover` cancels such a departure.
* `raidsafe` waits for the pool to be in the arrived state.
  That affects 48 departures, including 19 outside combat.

These are opportunities on the unchanged path. After the first
different order the later decisions may be completely different.
The scripts labelled `new` apply the same changes on top of
[the updated town attack](CLASSIC_LAST_ATTACK.md).

| Total over [four](results/classic_pressure_guardtest.csv), [three](results/classic_pressure_moreguards.csv) and [four](results/classic_pressure_berryguards.csv) windows | Current | Proportional | Half | Wait |
| --- | ---: | ---: | ---: | ---: |
| Citizen combat deaths | 110 | 108 | 101 | 105 |
| Workers | 1,746 | 1,728 | 1,746 | 1,736 |
| Own army left | 561 | 495 | 571 | 528 |
| Own army lost | 975 | 1,025 | 935 | 976 |
| Enemy land losses | 446 | 431 | 436 | 397 |
| Raids sent | 105 | 105 | 109 | 94 |
| Deposits | 511,979 | 507,076 | 511,723 | 505,265 |
| Military exchange | +2,400 | −3,265 | +865 | +2,210 |

All totals use each window's common end. The results and age
times in the CSVs can extend past the window in the controls.
Do not count those later wins against the shorter trials.

### Four longer repeats

We ran the half-size rule to minute 150 on the four other
maps where it could change a departure. It [reduced land
combat deaths](results/classic_pressure_halfagain.csv) from 148 to 108.
Workers rose from 518 to 611 and the standing army from 248 to
258. Total deposits declined by 1,409 and military exchange by
1,785. Both versions lost exactly 744 soldiers. None of the
eight games ended before the limit.

On 860 alone, deaths fell by 45 and the town had 93 more
workers. It reached Middle instead of Dark. On 864 it killed
36 more enemy land workers. On 893 it had 55 fewer military
units left and the enemy lost 23 fewer citizens. The gain on
860 was large enough to justify a fresh comparison before
changing the default.

## A fresh comparison from Prehistoric

We repeated [the half-size rule](../../tools/classic_ai/pilots/recovery/nearhalf.patch)
on Low seeds 897–912 from Prehistoric against unchanged Classic.
Each map has one unchanged game, a candidate on the [first
seat tested](results/classic_pressure_guardhome.csv) and a separate
candidate on the [opposite seat](results/classic_pressure_guardback.csv).
The controls below count each player once. The 32 comparisons
share 16 maps. Each side still had four wins, four losses and
24 time limits. All nine changed seats reached the limit.

| At matched samples through minute 150 | Ordinary | Half after a hit |
| --- | ---: | ---: |
| Citizen combat deaths | 1,983 | 1,917 |
| Workers left | 3,983 | 4,040 |
| Military units left | 1,602 | 1,668 |
| Military losses | 5,711 | 5,748 |
| Enemy land losses | 2,693 | 2,689 |
| Enemy military losses | 5,711 | 5,785 |
| Deposits | 3,201,774 | 3,223,607 |
| Military exchange | 0 | +5,250 |
| Net advantage using deposits | 0 | +31,171 |

Fourteen launches sent 135 of a possible 275 soldiers. Across
all recorded Copper and later parties on [both](results/classic_pressure_guardhome_raid_parties.csv)
[seats](results/classic_pressure_guardback_raid_parties.csv), deployments fell
from 6,489 to 5,988. Party losses fell from 760 to 679. Their
citizen kills rose from 656 to 661 and soldier kills stayed at 691.
See also the [first](results/classic_pressure_guardhome_spend.csv) and
[second](results/classic_pressure_guardback_spend.csv) purchase records.

On the [High start](results/classic_pressure_guardhigh.csv) the guard
changed one [departure](results/classic_pressure_guardhigh_raid_parties.csv)
at 91:50. Both sides of the comparison reached Dark and lost
120 citizens in combat. Classic [spent](results/classic_pressure_guardhigh_spend.csv)
from a stronger income, depositing 3,825 more, but finished with
11 fewer workers. The military exchange fell by 915.

### Two towns after minute 150

We extended the [games](results/classic_pressure_guardlong.csv) with a
missed epoch (912 P1) or the largest loss of net advantage (908
P2) to 210 minutes. Both versions reproduced **all 10,544 checks**
of each original game through minute 150. On 912 the age gap
closed. The guard side lost two more citizens and 37 fewer
military units than the control. Both games reached the limit.

On 908 watch the [party](results/classic_pressure_guardlong_raid_parties.csv)
at 104:45. Classic had 22 soldiers in the pool and sent 20 to
the enemy town. All returned. The party killed three citizens
and three soldiers and destroyed four completed farms. The
smaller party sent ten, killed one citizen and five soldiers,
destroyed no completed farms and brought back seven. At minute
150 the guard side had one fewer combat death and 22 more
soldiers. The enemy already had 39 extra workers and 35 extra
military units.

At minute 210 the guard side had 60 workers against 177. Its
citizen combat losses were 338 against 127 in the control. Its
[spending](results/classic_pressure_guardlong_spend.csv) and deposit
records show that a local escape can come with a large loss
later. The first decision explains where play diverged. The
farm losses alone cannot explain the next 105 minutes.

We repeated 908, 912 and the High pair on a newer simulator
with the faster Classic unit reads. All six uninterrupted traces
matched byte for byte. The [positions](results/classic_pressure_guardrepeat.csv),
[parties](results/classic_pressure_guardrepeat_raid_parties.csv) and
[purchases](results/classic_pressure_guardrepeat_spend.csv) repeat the
same observations. Count each map only once.

### A smaller reserve

We replayed the first affected departure in each of the nine
changed seats with [passive logging](results/classic_pressure_guardprobes.csv).
Four had zero threat strength inside the claim, even with a
recent hit. On the other five the enemy strength inside the
claim was at most 14% of our army strength. The visible threat
on 908 P2 was 15,192 against 109,035. A check for any nonzero
threat would still have cut that party in half.

The next [rule](../../tools/classic_ai/pilots/recovery/holdquarter.patch)
kept back a quarter of the eligible soldiers, rounding the
reserve down. On [seven seats](results/classic_pressure_quarter1.csv)
and the [other two](results/classic_pressure_quarter2.csv) from minute
45 to minute 150 the changes relative to unchanged Classic were

| Measure | Keep half | Keep a quarter |
|---|---:|---:|
| Citizen combat deaths | −66 | −44 |
| Workers left | +57 | +123 |
| Own military left | +66 | +68 |
| Military losses | +37 | +23 |
| Enemy land losses | −4 | −52 |
| Enemy military losses | +74 | +67 |
| Deposits | +21,833 | +38,722 |
| Military exchange | +5,250 | +1,070 |
| Net advantage using deposits | +31,171 | +26,680 |

The half-size comparisons include the unchanged openings.
The quarter trials begin at the verified save. All nine first
changes came after the save. The [smaller reserve](results/classic_pressure_quarter1_raid_parties.csv)
and its [other seats](results/classic_pressure_quarter2_raid_parties.csv)
saved 90 soldiers on recorded raids, but killed 27 fewer
citizens. The enemy ended with 76 more workers. Both 908 P2
and 912 P1 were an epoch behind their own controls.

The [long quarter trials](results/classic_pressure_quarterlong.csv)
ran from Prehistoric. Each matched 7,376 checks in the earlier
window. By 210 minutes, 908 P2 had lost **466** citizens in
combat against 127. It was still in Dark and its opponent had
160 military units against 29. On 912 P1 the counts were 54
deaths against 11. See the [long parties](results/classic_pressure_quarterlong_raid_parties.csv)
and [orders](results/classic_pressure_quarterlong_spend.csv). On
[High](results/classic_pressure_quarterhigh.csv), citizen losses rose
from 120 to 159, despite 2,313 more deposits. The [parties](results/classic_pressure_quarterhigh_raid_parties.csv)
and [spending](results/classic_pressure_quarterhigh_spend.csv) are
reported separately.

Keep the ordinary launch sizes. A recent hit on its own is
a poor measure of the force needed at home. The two reserves
helped some towns for more than an hour. Both allowed the same
opponent to build a much larger workforce by minute 150.

## Reproduction

Use [play_pressure and window_pressure](CLASSIC_BUILDING_PRESSURE.md#reproduction),
[set_base and play_window](CLASSIC_REPAIRS_AND_STORAGE.md#reproduction)
and the [frozen runner, group_base and copy_side](CLASSIC_PLAYTEST_RECHECK.md#reproduction).
Prepare the current scripts, keep `EE_AI_EXP=deposits,spending`
and use an empty work directory. Start with `exe` set to the
release simulator from `aa31a60a73`. Run the commands in Bash.
Output filenames omit `classic_pressure_`.

```bash
set -eo pipefail
group_base 7abc1c2273
copy_side benchsweep
group_base 6f249e5364
play_pressure "$work/saves" benchsweep 831 2 9000 2700000

launch_score() {
    python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing \
        "${games[@]}" >"$work/$1.csv"
    games=()
}
games=()
for group in failtimer failfate; do
    tags=(raidfit raidsafe raidhalf)
    seconds=9000
    if [[ $group == failtimer ]]; then
        tags+=(raidclock raidcover raidcoverwatch)
        seconds=4800
    fi
    for tag in "${tags[@]}"; do
        out=$work/$group/$tag/831
        mkdir -p "$(dirname "$out")"
        python3 -I "$runner/tools/classic_ai/local_trial.py" "$out" --exe "$exe" \
            --incumbent "$base" --source "$work/saves/benchsweep/831" --candidate-seat 2 \
            --control "$work/scripts/benchsweep/classic_lua" --at-ms 2700000 \
            --candidate "$work/scripts/$tag/classic_lua" --until-seconds "$seconds"
        games+=(--trial "$tag" "$out")
    done
    launch_score "$group"
done

observed=("$work/failtimer/raidcoverwatch/831")
later=()
guard_test() {
    local group=$1 seed=$2 seat=$3 end=$4 prefix=${5:-}
    play_pressure "$work/saves" selfplan "$seed" "$seat" 9000 2700000
    play_window "$group" "$seed" "$seat" 45 "$end" "${prefix}raidfit" "${prefix}raidsafe" \
        "${prefix}raidhalf" "${prefix}raidcoverwatch"
    observed+=("$work/$group/${prefix}raidcoverwatch/$seed")
}
finish_half() {
    local seed=$1 seat=$2
    play_window halfagain "$seed" "$seat" 45 150 newraidhalf
    later+=("${games[@]}")
    games=()
}
group_base 7abc1c2273
guard_test guardtest 843 1 100
guard_test guardtest 845 1 100
guard_test guardtest 846 2 90
guard_test guardtest 850 2 85
launch_score guardtest

group_base eaf883cd64
guard_test moreguards 860 2 100 new
guard_test moreguards 862 1 92 new
guard_test moreguards 864 2 92 new
launch_score moreguards
finish_half 860 2
finish_half 864 2
```

For the remaining games set `exe` to the release build of
`7b5928825a`. Keep the previous folders and Bash arrays.

```bash
group_base ebc298f42b
guard_test berryguards 882 2 95 new
guard_test berryguards 884 1 110 new
guard_test berryguards 887 1 108 new
guard_test berryguards 893 1 95 new
launch_score berryguards
finish_half 884 1
finish_half 893 1
games=("${later[@]}")
launch_score halfagain
python3 -I "$p/raid_launches.py" "${observed[@]}" >"$work/raidlaunch.csv"
python3 -I "$p/raid_launches_tests.py"
lua tools/classic_ai/raid_targets_tests.lua "$work/scripts/nearhalf/classic_lua/army.lua" guard
for f in docs/Ai/results/classic_pressure_{raidlaunch,failtimer,failfate,guardtest,moreguards,berryguards,halfagain}.csv; do
    cmp "$f" "$work/${f#docs/Ai/results/classic_pressure_}"
done
```

### Both seats and long games

Start a fresh work directory using the same Bash helpers and
`score_pressure` from the [placement trials](CLASSIC_BUILDING_PRESSURE.md#reproduction).
Use `7b5928825a` for `exe`. All controls on 897–912 have
verified minute 45 saves.

```bash
set -eo pipefail
group_base ebc298f42b
guard_totals() {
    local label=$1
    shift
    local dir=$work/$label
    score_pressure "$dir" nearhalf army.lua "$work/$label" "$@"
    python3 -I "$p/raid_parties.py" --scores "$work/$label.csv" \
        "$dir/selfplan" "$dir/nearhalf" >"$work/${label}_raid_parties.csv"
}
guard_pair() {
    local label=$1 n=$2 seat=$3 cap=$4
    play_pressure "$work/$label" selfplan "$n" "$seat" "$cap"
    play_pressure "$work/$label" nearhalf "$n" "$seat" "$cap"
}
mkdir -p "$work/guardback"
ln -s ../guardhome/selfplan "$work/guardback/selfplan"
for n in {897..912}; do
    seat=$((1+n%2))
    at=
    case $n in 898|902|906|910) at=2700000 ;; esac
    play_pressure "$work/guardhome" selfplan "$n" "$seat" 9000 2700000
    play_pressure "$work/guardhome" nearhalf "$n" "$seat" 9000 "$at"
    play_pressure "$work/guardback" nearhalf "$n" "$((3-seat))" 9000
done
guard_totals guardhome {897..912}
guard_totals guardback {897..912}
guard_pair guardhigh 1323416794 2 9000
guard_totals guardhigh 1323416794
guard_pair guardlong 912 1 12600
guard_pair guardlong 908 2 12600
guard_totals guardlong 912 908
guard_original() {
    local dir=guardhome
    if [[ $2 == 908 && $1 == nearhalf ]]; then dir=guardback; fi
    if [[ $2 == 1323416794 ]]; then dir=guardhigh; fi
    echo "$work/$dir/$1/$2/ticks"
}
for tag in selfplan nearhalf; do
    for n in 912 908; do
        orig=$(guard_original "$tag" "$n")
        cmp -n "$(wc -c <"$orig")" "$orig" "$work/guardlong/$tag/$n/ticks"
    done
done
```

Switch `exe` to the release build of `340e483175` and keep
the previous folders.

```bash
group_base cede6555d2
guard_pair guardrepeat 912 1 9000
guard_pair guardrepeat 908 2 9000
guard_pair guardrepeat 1323416794 2 9000
guard_totals guardrepeat 912 908 1323416794
for tag in selfplan nearhalf; do
    for n in 912 908 1323416794; do
        cmp "$(guard_original "$tag" "$n")" "$work/guardrepeat/$tag/$n/ticks"
    done
done
for f in docs/Ai/results/classic_pressure_guard{home,back,long,high,repeat}{,_raid_parties,_spend}.csv; do
    cmp "$f" "$work/${f#docs/Ai/results/classic_pressure_}"
done
```

### Smaller reserve

Keep `guardhome` and the rest of the previous runs. Restore
`exe` to `7b5928825a` and point the window helpers at those
saves. Start with an unused `$work/saves` path.

```bash
group_base ebc298f42b
mkdir -p "$work/saves"
ln -s ../guardhome/selfplan "$work/saves/selfplan"
seen=()
for item in 903-2-105 903-1-118 906-1-116 907-1-132 908-1-86 908-2-108 909-1-132 911-2-105 912-1-66; do
    IFS=- read -r n seat end <<<"$item"
    play_window "lineguard$seat" "$n" "$seat" 45 "$end" newraidcoverwatch
    seen+=("$work/lineguard$seat/newraidcoverwatch/$n")
done
python3 -I "$p/raid_launches.py" "${seen[@]}" >"$work/guardprobes.csv"
quarter_score() {
    python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing \
        "${games[@]}" >"$work/$1.csv"
    python3 -I "$p/raid_parties.py" "${games[@]}" >"$work/${1}_raid_parties.csv"
    games=()
}
games=()
play_window quarter1 908 2 45 150 holdquarter
play_window quarter1 903 2 45 150 holdquarter
play_window quarter1 906 1 45 150 holdquarter
play_window quarter1 907 1 45 150 holdquarter
play_window quarter1 909 1 45 150 holdquarter
play_window quarter1 911 2 45 150 holdquarter
play_window quarter1 912 1 45 150 holdquarter
quarter_score quarter1
play_window quarter2 903 1 45 150 holdquarter
play_window quarter2 908 1 45 150 holdquarter
quarter_score quarter2
play_pressure "$work/guardlong" holdquarter 908 2 12600
play_pressure "$work/guardlong" holdquarter 912 1 12600
play_pressure "$work/guardhigh" holdquarter 1323416794 2 9000
for label in long high; do
    dir=$work/guard$label
    file=$work/quarter$label
    seeds=(908 912)
    if [[ $label == high ]]; then seeds=(1323416794); fi
    score_pressure "$dir" holdquarter army.lua "$file" "${seeds[@]}"
    python3 -I "$p/raid_parties.py" --scores "$file.csv" \
        "$dir/selfplan" "$dir/holdquarter" >"${file}_raid_parties.csv"
done
lua tools/classic_ai/raid_targets_tests.lua "$work/scripts/holdquarter/classic_lua/army.lua" quarter
for f in docs/Ai/results/classic_pressure_{guardprobes,quarter{1,2}{,_raid_parties},quarter{high,long}{,_spend,_raid_parties}}.csv; do
    cmp "$f" "$work/${f#docs/Ai/results/classic_pressure_}"
done
```
