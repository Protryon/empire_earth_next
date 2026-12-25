# When cavalry reaches the Trebuchet after a breach

**Pulling the whole formation away saved it from one fight. Its next assignment could still lose every soldier.**
This is one replayed position from a normal Classic mirror on 1843. It tests
what orders can change once the wall is open. It has no independent
replicates and does not establish a win rate. None of these escape orders
is enabled by default.

## What Classic saw

Both players used the [individual withdrawal](CLASSIC_ESCORT_DECISIONS.md)
with protection for a gun's attack order while an escort moves back.
Seat two's group 33 passed the wall at 56,54. At 7,904,249 ms
Trebuchet 33565897 and 13 escorts started on a Middle Age guard tower
at 64,51. The gun could shoot eight tiles and the tower's listed range
was six. Three hits took 675 HP off the tower. When riders came out,
the gun switched to the cavalry. Two Pilums ordered back after being
hit died within five seconds of their orders. A Ballista killed the
Trebuchet at 7,974,701 ms.

A [read-only branch](results/classic_sortie_peril.csv) checked which
[defenders were visible](results/classic_sortie_strength.csv) within
12 tiles of the gun. It reproduced 176 tick checks and all 1,821 original
log lines through its cutoff. The 25 added lines record living HP times
attack for each side, the same rough measure Classic uses for a raid.

| Game ms | Visible soldiers | Defender strength as % of group | Closest unit |
| ---: | ---: | ---: | --- |
| 7,935,029 | 1 | 6 | Persian Cavalry |
| 7,936,055 | 2 | 10 | Persian Cavalry |
| 7,947,341 | 6 | 177 | Persian Cavalry |
| 7,949,393 | 9 | 345 | Persian Cavalry |

Waiting for the raid threshold of 150% gave away eleven seconds. Leaving
as soon as two troops appeared would also abandon attacks against weak
defenders. The logs give no advance warning of which case the AI faces.

## The same fourteen units

The [five-minute comparison](results/classic_sortie_responses.csv) begins
at the tower order. Follow the IDs on the complete roster from 7,860,131 ms
even after another assignment. The tower column counts damage received
from identifiable guard towers. A hidden attacker can escape attribution.
All nine alternatives dealt the same 675 damage to the tower.

| Order | Tower damage received | Party lost | Damage dealt by party |
| --- | ---: | ---: | ---: |
| Original | 435 | 14 | 2,187 |
| Move gun after a hit, `fadeGun` | 0 | 14 | 2,146 |
| Bring nearby troops, `fadeSet` | 0 | 14 | 1,626 |
| Move gun with a soldier within six tiles, `earlyGun` | 450 | 14 | 1,790 |
| Bring nearby troops, `earlySet` | 0 | 14 | 1,956 |
| Retreat above 150%, `backForm` | 0 | 14 | 3,910 |
| Retreat on two defenders with one within nine tiles, `backProbe` | 0 | 14 | 5,652 |
| Also delay the patrol check, `homePause` | 0 | 14 | 5,652 |
| Take a defense mission, `homeDuty` | 0 | 0 | 675 |
| Fall back twelve tiles for seventeen seconds, `shortField` | 0 | 0 | 19,097 |

`backProbe` got all fourteen clear. A new territory order at 7,968,887 ms
sent the group to 43,46. It still had fourteen at 8,040,707 ms and
only the gun at 8,070,461 ms. Delaying the patrol check did nothing.
The end of fighting can itself trigger reassignment. `shortField` also
got sent to 43,46 but fought near the breach. Much of its damage came
from firing at walls.

## After five minutes

The [longer replays](results/classic_sortie_destination.csv) repeated
the short branches before continuing to 9,000 seconds. Count 1,095
seconds from the original order, ending just before the game cap.
The two military cost columns cover the entire map. Costs use the
[original prices](CLASSIC_SIEGE_RETURNS.md) and exclude workers.

| Order | Party lost | Gun lost at game ms | Walls or gates destroyed | Own military lost | Enemy military lost |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original | 14 | 7,974,701 | 0 | 5,020 | 5,115 |
| Retreat early | 14 | 8,093,831 | 0 | 5,565 | 6,095 |
| Take a defense mission | 14 | 8,829,302 | 0 | 5,110 | 5,485 |
| Fall back locally | 8 | 8,466,896 | 2 | 7,085 | 4,695 |

None destroyed a completed tower in that window. Six survivors and two
more holes in the wall leave the main obstacle intact. This is why the
next trials ask whether the escort can stay close while the gun keeps
shooting at the tower.

## Reproduce the position

Use the profile-guided `ee-sim` from `b2d37c973d` and set `exe` to
its absolute path. The overlay, data, scripts, executable and save
must agree within a replay. The original executable's digest starts
`c43b19697b56`. The first game runs without a save. Only the two
save messages differ when the second records the checkpoint. All
10,544 tick checks agree. The load at 7,890,341 ms reproduces
1,298 checks to the time limit. In a mirror, specify which seat to
change. A game with a designated candidate still requires its own
seat. Keep the other player's scripts and the shared library intact.

Run in Bash from the repository root with the usual game data and
simulation stage in place.

```bash
set -eo pipefail
repo=$(pwd)
p=tools/classic_ai/pilots/recovery
et=$(mktemp -d)
rig="$et"/mirror
mkdir -p "$rig"/build/sim "$et"/follow1843 "$et"/scores
git archive 3813d438a8 data/ai tools tests/ai_units | tar -C "$rig" -xf -
ln -s "$repo/data/db" "$rig/data/db"
ln -s "$repo/data/lang" "$rig/data/lang"
ln -s "$repo/build/data-root" "$rig/build/data-root"
ln -s "$repo/build/sim/stage" "$rig/build/sim/stage"
patch -s -F0 "$rig/data/ai/classic_lua/siege.lua" <"$p"/roll-step-back.patch
patch -s -F0 "$rig/data/ai/lib/groups.lua" <"$p"/roll-anchor.patch
export EE_AI_EXP=deposits,spending
for run in fullPilot focus1843
do
    args=()
    if [[ $run == focus1843 ]]; then args+=(--verify-save-at-ms 7890000); fi
    python3 -IB "$rig/tools/classic_ai/local_duel.py" "$et/$run" --exe "$exe" \
        --seed 1843 --seconds 9000 --random-civ "${args[@]}"
done
cmp "$et/fullPilot/ticks" "$et/focus1843/ticks"
grep -vF 'next.save bytes=' "$et/focus1843/game.log" | cmp - "$et/fullPilot/game.log"
branch() {
    local name=$1 cap=$2
    local flags=()
    shift 2
    if ((cap)); then flags+=(--stop-seconds "$cap"); fi
    for patch in "$@"
    do
        flags+=(--siege-patch "$p/escort_trials/$patch.patch")
    done
    python3 -IB "$p/breach_resume.py" "$et/focus1843" 7890000 "$et/follow1843/$name" \
        --seat 2 --exe "$exe" --harness "$rig/tools/classic_ai" "${flags[@]}"
}
branch scanLine 8040 scanLine
branch fadeGun 8250 fadeGun
branch fadeSet 8250 fadeGun fadeSet
branch earlyGun 8250 fadeGun earlyGun
branch earlySet 8250 fadeGun earlyGun earlySet
branch backProbe 8250 scanLine backProbe
for a in backForm homePause homeDuty shortField
do
    branch "$a" 8250 scanLine backProbe "$a"
done
branch homeDutyFull 0 scanLine backProbe homeDuty
branch backProbeFull 0 scanLine backProbe
branch shortFieldFull 0 scanLine backProbe shortField
out="$et"/scores
base="$et"/focus1843
original="$et"/fullPilot
d="$et"/follow1843
compare() {
    local label=$1 seconds=$2
    shift 2
    python3 -IB "$p"/breach_escort.py "$base" 7890000 "$out/$label.csv" \
        --seat 2 --group 33 --gun 33565897 --at-ms 7904249 \
        --seconds "$seconds" --regular --original "$original" "$@"
}
compare testLook 110 --branch scanLine "$d"/scanLine
short=()
for a in fadeGun fadeSet earlyGun earlySet backForm backProbe homePause homeDuty shortField
do
    short+=(--branch "$a" "$d/$a")
done
compare sortieShort 300 "${short[@]}"
long=()
for a in homeDuty backProbe shortField
do
    long+=(--branch "${a}Full" "$d/${a}Full" --earlier "${a}Full" "$d/$a")
done
compare sortieTail 1095 "${long[@]}"
```

To inspect the observer, compare the prefix after removing only the
additional force reports. The columns in `classic_sortie_strength.csv`
are the game time, the tick and prefix counts and the fields from
those reports.

```bash
observed="$et/follow1843/scanLine/game.log"
grep -vF 'fort.force ' "$observed" | cmp - <(head -n 1821 "$et/focus1843/resume-7890000/game.log")
grep -F 'fort.force ' "$observed"
```
