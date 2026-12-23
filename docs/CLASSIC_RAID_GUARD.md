# How much of the army can leave?

On 831 the newer opponent in the [third playtest rematch](CLASSIC_PLAYTEST_RECHECK.md)
sent 14 of 16 available soldiers raiding while its group was
already fighting. The visible enemy inside the claim was 85%
as strong as the whole land army. This gave us a test for
holding more of the group in reserve.

## The two departures

The [launch record](classic_pressure_raidlaunch.csv) joins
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
alone. The [passive observer](../tools/classic_ai/pilots/recovery/raidcoverwatch.patch)
recorded the launch conditions and matched the control checksums.

| [831 P2, by minute 80](classic_pressure_failtimer.csv) | Own citizen combat deaths | Workers | Army | Enemy land losses | Deposits |
| --- | ---: | ---: | ---: | ---: | ---: |
| Current | 65 | 56 | 9 | 14 | 14,668 |
| Restart cooldown at disband | 40 | 74 | 1 | 12 | 16,647 |
| Hold if a worker was hit | 31 | 64 | 8 | 7 | 17,353 |
| Reserve in proportion to threat | 24 | 90 | 12 | 11 | 18,442 |
| Send half after a hit | 19 | 116 | 19 | 14 | 21,853 |
| Wait for the group to arrive | 13 | 105 | 16 | 17 | 19,029 |

The [longer trials](classic_pressure_failfate.csv) looked good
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

| Total over [four](classic_pressure_guardtest.csv), [three](classic_pressure_moreguards.csv) and [four](classic_pressure_berryguards.csv) windows | Current | Proportional | Half | Wait |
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
combat deaths](classic_pressure_halfagain.csv) from 148 to 108.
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
for f in docs/classic_pressure_{raidlaunch,failtimer,failfate,guardtest,moreguards,berryguards,halfagain}.csv; do
    cmp "$f" "$work/${f#docs/classic_pressure_}"
done
```
