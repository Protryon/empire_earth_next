# When the town is empty and the enemy is still visible

A Copper Frigate in plain sight kept seed 823 going for
**67 minutes 56 seconds** longer than necessary. The
[army](../../data/ai/classic_lua/army.lua) now gives an intact
attack party one chance to finish a lone visible armed target
when there is nothing left to attack at the town.

## What changed on 823

On arrival the army searches nearby buildings. The [earlier
rule](CLASSIC_TOWN_SEARCH.md) can send pairs across explored
land when the enemy is completely out of sight. Neither
choice helped here. The player could see a warship at (24,44)
far from the old town at (78,57). On nine occasions the
opponent had one known unit, that unit was visible and
armed, and land units could reach the area. The army
disbanded each time. A tank eventually killed the ship at
(29,40). The game ended at 240:24.

The new rule uses the same conditions as the paired search.
An attack must have reached its destination with all its
members, at least 20, in Bronze or later. Home must be
quiet, the script must have budget left and this must be
the only enemy still playing.

* If that enemy has exactly one known and one visible
  unit, require the same ID, current ownership, a weapon
  and a position accessible from town. Exclude buildings
  and units inside another unit. Land reachability includes
  a small tolerance at the coast. It cannot guarantee a hit.
* Give the whole party one attack order. A refusal releases
  it normally. Recheck every four seconds. Release on loss
  of sight, ownership change, shelter, a new building,
  three armed enemies, a casualty, trouble at home or the
  usual 150-second search deadline.
* A remembered contact in fog alone never authorizes pursuit.
  With no known or visible contacts the pair search still applies.

The [verified replay](results/classic_pressure_focus.csv) starts at
168:01. The passive count of opportunities matched all
5,080 checksums. A preliminary diagnostic that printed
whole fleets every 30 seconds diverged after 1,656 checks.
We discarded it and used the narrow observation at arrival.
P2 made no deliveries in this window. Only this report omits
the deposit columns. Use the control with the same
`last_sample_ms` for each [order comparison](results/classic_pressure_focus_push.csv).

[From Prehistoric](results/classic_pressure_markpre.csv), the
[seventh attack](results/classic_pressure_markpre_push.csv) got its
new order at 10,261,484 ms. The next checksum at 10,262,111 ms
was the first difference. The first hit landed at 10,334,159 ms.
A Partisan killed the ship at 10,348,295 ms and the game
ended at **172:28**. All 77 checks after a save made during
the chase also matched through victory. Four fishing boats
survived. This resolves a specific delay in finishing a won
game. It does not measure win rate or naval combat generally.

## Other checks

| Situation | Comparison | Unchanged checksums |
| --- | --- | ---: |
| [763](results/classic_pressure_markold.csv), [full game](results/classic_pressure_markold_push.csv) | 24 pairs looked for the hidden Prophet, victory at 191:09 | 13,432 |
| [846](results/classic_pressure_focusquiet.csv), [minute 45 on](results/classic_pressure_focusquiet_push.csv) | 24 pairs searched eight sites, then regrouped, victory at 132:39 | 6,158 |
| [840](results/classic_pressure_focusdark.csv), [minute 186 on](results/classic_pressure_focusdark_push.csv) | A town remained, victory at 223:01 with the earlier attack experiment on both sides of the comparison | 2,597 |

## When to attack in the first place

The [earlier experiment on 803](CLASSIC_TOWN_DEFENSE.md#playing-803-to-victory)
sent an extra attack from Dark with a two-epoch lead, no
threat at home, no active raid and 48 troops available
after keeping a reserve. The departing party needed twice
the strength of the known enemy army plus twice the strongest
defense, with the multiplier applied to that whole sum.
This limits the number of defenses priced for an attack on
the edge of town. The regular rule prices all remembered
defenses near the destination.

We tried it first on [814 and 823](results/classic_pressure_darknext.csv)
with the earlier [orders](results/classic_pressure_darknext_push.csv)
and [raids](results/classic_pressure_darknext_raid_parties.csv).
The trial matched all 5,973 checks through minute 130 on 814.
The control won 36 seconds later, beyond the trial limit.
Then we tried [826 and 840](results/classic_pressure_darkfast.csv) with
[orders](results/classic_pressure_darkfast_push.csv) and
[raids](results/classic_pressure_darkfast_raid_parties.csv) on the faster
simulator with paired searches. Three starts changed.

We played all three again [from Prehistoric](results/classic_pressure_darktrio.csv)
through minute 210. We extended the two unfinished games
to victory, verifying the first 14,755 checks of each.
Both use the earlier paired search. Times below include
those extensions. The last two columns count only kills
by [members of town attacks](results/classic_pressure_darktrio_parties.csv)
through the shared sample in the original comparison.
The [orders](results/classic_pressure_darktrio_push.csv) and
[smaller raiding parties](results/classic_pressure_darktrio_raid_parties.csv)
are separate.

| Seed and seat | First extra attack | Ordinary victory | Earlier attacks | Enemy citizens killed | Completed buildings destroyed |
| --- | ---: | ---: | ---: | ---: | ---: |
| 823 P1 | 84:24 | 240:24 | 150:30 | 60 → 86 | 45 → 67 |
| 826 P2 | 95:40 | 178:13 | 155:22 | 15 → 97 | 7 → 47 |
| 840 P1 | 111:15 | 189:30 | 223:01 | 38 → 36 | 31 → 20 |

All six sides under test eventually won. Once the new
finishing order is included the ordinary 823 result is
172:28, cutting the apparent advantage of starting earlier
to **21:58**. On 840 the four parties sent 192 soldiers,
lost 52 and took out 20 completed buildings. The two
ordinary parties sent 47, lost 21 and took out 31.
Keep testing the number and timing of attacks separately.

### Limiting the extra attacks

We also tried the earlier launch with the new finishing order
once per opponent (`probeonce`) or once per opponent per age
(`probeperage`). Both proposals still allow ordinary attacks.
The first opportunity on [823](results/classic_pressure_edgepress_push.csv)
was at 84:24. The [opponent](results/classic_pressure_edgepress.csv)
had 11 workers left at 150 minutes under the old rule, three
with one extra opening and 13 with one per age. On
[840](results/classic_pressure_edgemore_push.csv) both opened at 111:15.
[Enemy workers](results/classic_pressure_edgemore.csv) rose from 33 to
81 and 65. Limiting the extra attacks did not make the result
consistent. These two trials reuse the earlier scripts and saves
for each map. They test the combined attack changes.

## Reproduction

Use the [town setup](CLASSIC_TOWN_DEFENSE.md#reproduction)
with a clean work directory, the `run299` runner, the
current pilot recipes and [window helpers](CLASSIC_REPAIRS_AND_STORAGE.md#reproduction).
Include `results` from the [raid study](CLASSIC_RAID_TARGETS.md#reproduction).
The commands drop the `classic_pressure_` prefix. Start with
the release simulator at `caa65b9f5c`.

```bash
group_base() {
    set_base "$1"
    mkdir -p "$base/lib"
    git show "$1:data/ai/lib/groups.lua" >"$base/lib/groups.lua"
}
attacks() {
    local label=$1
    shift
    results "$label"
    python3 -I "$p/push_orders.py" "${games[@]}" >"$work/${label}_push.csv"
    if [[ $# != 0 ]]; then
        python3 -I "$p/raid_parties.py" "${games[@]}" >"$work/${label}_raid_parties.csv"
    fi
    games=()
}
group_base 9c7ba6631f
games=()
for n in 814 823; do
    play_pressure "$work/saves" selfplan "$n" "$((1+n%2))" 9000 2700000
done
play_window darknext 814 2 45 130 darksent
play_window darknext 823 1 45 150 darksent
attacks darknext raids
play_window edgepress 823 1 45 150 probeonce probeperage
attacks edgepress
```

For everything below set `exe` to the release build at
`aa31a60a73`. Keep the 823 window above in its own directory.

```bash
group_base 7abc1c2273
for n in 826 840 846; do
    play_pressure "$work/saves" selfplan "$n" "$((1+n%2))" 9000 2700000
done
play_window darkfast 826 2 45 150 darksearch
play_window darkfast 840 1 45 150 darksearch
attacks darkfast raids
play_window edgemore 840 1 45 150 probeonce probeperage
attacks edgemore
play_window onecheck 846 2 45 150 focusone
attacks focusquiet
cmp "$work/onecheck/focusone/846/ticks" "$work/saves/selfplan/846/resume-2700000/ticks"

full_scores() {
    local dir=$1 rule=$2 label=$3
    score_pair "$dir" selfplan "$rule" "$label" --module army.lua
    python3 -I "$p/push_orders.py" --scores "$work/$label.csv" "$dir/selfplan" "$dir/$rule" >"$work/${label}_push.csv"
}
seeds=(823 826 840)
for seed in "${seeds[@]}"; do
    seat=1
    if [[ $seed == 826 ]]; then seat=2; fi
    for tag in selfplan darksearch; do
        play_pressure "$work/dark3" "$tag" "$seed" "$seat" 12600
    done
done
full_scores "$work/dark3" darksearch darktrio
parties=(--scores "$work/darktrio.csv" "$work/dark3/selfplan" "$work/dark3/darksearch")
python3 -I "$p/raid_parties.py" "${parties[@]}" >"$work/darktrio_raid_parties.csv"
python3 -I "$p/raid_parties.py" --pushes "${parties[@]}" >"$work/darktrio_parties.csv"

late=$work/lateboats
play_pressure "$late" selfplan 823 1 16200 10080000
play_pressure "$late" focusone 823 1 16200 10282000
play_pressure "$late" darksearch 840 1 16200 11160000
for game in selfplan/823 darksearch/840; do
    ticks=$work/dark3/$game/ticks
    cmp -n "$(wc -c <"$ticks")" "$ticks" "$late/$game/ticks"
done
seeds=(823)
full_scores "$late" focusone markpre
seeds=(763)
for tag in selfplan focusone; do play_pressure "$late" "$tag" 763 2 12600; done
cmp "$late/selfplan/763/ticks" "$late/focusone/763/ticks"
full_scores "$late" focusone markold

finish_window() {
    local seed=$1 old=$2 tag=$3 at=$4 cap=$5 out=$work/finish/$3/$1
    local extra=()
    if [[ $old != selfplan ]]; then extra=(--control "$work/scripts/$old/classic_lua"); fi
    mkdir -p "$work/finish/$tag"
    python3 -I "$runner/tools/classic_ai/local_trial.py" "$out" --exe "$exe" \
        --incumbent "$base" --source "$late/$old/$seed" --candidate-seat 1 --at-ms "$at" \
        --candidate "$work/scripts/$tag/classic_lua" --until-seconds "$cap" "${extra[@]}"
    games+=(--trial "$tag" "$out")
}
finish_window 840 darksearch darkfocus 11160000 14400
attacks focusdark
cmp "$work/finish/darkfocus/840/ticks" "$late/darksearch/840/resume-11160000/ticks"
finish_window 823 selfplan focuswatch 10080000 14460
finish_window 823 selfplan focusone 10080000 14460
cmp "$work/finish/focuswatch/823/ticks" "$late/selfplan/823/resume-10080000/ticks"
python3 -I tools/classic_ai/territory_rows.py --withdrawals --fishing "${games[@]}" >"$work/focus.csv"
python3 -I "$p/push_orders.py" "${games[@]}" >"$work/focus_push.csv"
lua "$p/town_search_tests.lua" "$work/scripts/focusone/classic_lua/army.lua" focus
```
