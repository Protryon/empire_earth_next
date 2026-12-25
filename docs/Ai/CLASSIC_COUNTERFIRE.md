# What happens to the infantry when a tower fires?

In the [fourth playtest](CLASSIC_GAME_4_WALLS.md), the human kept the
infantry back, let siege remove the towers and advanced behind it.
Classic can already [screen a bombardment](CLASSIC_SIEGE_LIVE.md).
When cavalry closes in, that formation gives way to the ordinary fight.
A soldier under a tower can then chase a defender into another shot.

The best balance here was to **pull the soldier taking the hit behind
the gun** and also correct the approach distance. Ten minutes after
contact, 28 more members of the original parties were alive. The
parties killed 15 more enemy citizens and destroyed one more tower.
Most of the saving came from two raids on a single map. This is a
combat experiment with five selected encounters on three maps.
It cannot estimate the change in win rate or the frequency of such raids.
The [next comparison](CLASSIC_SIEGE_RETURNS.md) follows what happens
when the remaining soldiers get their orders and the raid times out.

## What changed in each branch?

All controls use the same [first gun purchase](CLASSIC_SIEGE_PURCHASE.md)
and the siege orders at `9f9899cd14`. Each branch begins at a save
in the original game. These are alternative orders for that moment.
There is no scripted opponent or test spawn in these five fights.

* **Base** keeps those orders for the rest of the game.
* **Hit** changes the fallback when a bombardment cannot run.
  An armed escort struck by a visible guard tower can withdraw behind
  a gun in the same group. The gun must be able to hurt the tower,
  outrange it and be within 15 tiles. Reserve only the affected
  members for up to eight seconds after the latest qualifying hit.
  The other soldiers can still fight off a sortie.
* **Radius** adds the tower's one-tile collision radius when choosing
  a firing position. The projectile check in
  `crates/ee_sim/src/combat/leaves.rs` adds the shooter's radius.
  A location at √45 tiles from a tower with range six is exposed.
  When no tile qualifies, the pilot lets the normal attack order
  handle the approach. Nearby remembered defences also get one tile.
* **Stay** tries a different combination. Hold the objective for up to
  90 seconds after contact within the usual raid extension limit.
  Regroup on brief loss of sight, use a slightly larger margin for
  long-range guns, and withdraw other exposed escorts with the victim.
  This version cleared more towers and lost all five guns.

## Same soldiers, two observation windows

The [per-raid table](results/classic_escort_decisions.csv) follows the
departure roster through upgrades, retreats and disbanding. Only
members alive at the start of each window count. A delayed projectile
can still earn the dead shooter's party a kill. Enemy worker deaths
require a matching final hit by the same player against the exact
victim that tick. Off-map removals do not count. Lost and destroyed
capital below use listed unit prices. They exclude buildings and
the income a killed worker might have earned.

| Elapsed | Orders | Escorts killed by towers | All party deaths | Guns lost | Enemy units killed | Of which citizens | Finished towers destroyed | Completed buildings except walls and gates |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| 5 min | Base | 39 | 61 | 2 | 124 | 61 | 1 | 26 |
| 5 min | Hit | 32 | 43 | 2 | 130 | 70 | 0 | 26 |
| 5 min | Radius | 26 | 34 | 1 | 145 | 81 | 1 | 24 |
| 5 min | Stay | 18 | 30 | 3 | 117 | 50 | 4 | 15 |
| 10 min | Base | 44 | 68 | 3 | 174 | 105 | 2 | 38 |
| 10 min | Hit | 36 | 49 | 3 | 166 | 100 | 2 | 38 |
| 10 min | Radius | 29 | 40 | 3 | 190 | 120 | 3 | 36 |
| 10 min | Stay | 29 | 51 | 5 | 202 | 120 | 5 | 24 |

| 10 min | Own unit cost lost | Enemy unit cost destroyed | Difference in favor of party | Gun damage to towers | Tower damage to gun |
|---|---:|---:|---:|---:|---:|
| Base | 6,470 | 11,020 | 4,550 | 5,996 | 150 |
| Hit | 4,600 | 10,935 | 6,335 | 6,689 | 173 |
| Radius | 4,020 | 12,295 | 8,275 | 7,697 | 203 |
| Stay | 5,810 | 13,105 | 7,295 | 14,646 | 189 |

Party deaths for Radius versus Base changed by −5 and +4 on 1713,
−8 and −19 on 1716, and zero on 1784. Omitting 1716 leaves one
additional survivor. Four of the five saves changed at least one
check with Radius. `active` covers the replay through its stop tick.
The casualty and hit counts cover the exact time window, excluding
its upper bound. A tower count requires a completed building and
a final hit credited to the party. `gun_on_tower` follows the named
weapon, including an upgrade.

Each uninterrupted rerun repeated 10,544 checks from the original.
The unmodified loads agreed with those runs. All 15 longer experimental
replays reproduced the short event and tick files byte for byte through
the five-minute cut, including 5,436 sampled checks. The two windows
overlap. Do not add the rows together.

## Reproduce the saved raids

Use the simulator and data overlay from the
[first gun comparison](CLASSIC_SIEGE_PURCHASE.md). The recorded engine
has SHA-256 `602ac35593268262a2a22a2198fb2a26cc4ff4760f97f8490d81377de1c7e799`.
Base scripts come from `9f9899cd14`. Use the tools accompanying this
report. The non-candidate uses the previous army and group code,
which does not call the siege controller. The original had an older
unused copy of that module. The commands below use the current copy
from that baseline for both players. Build the private scripts first.

```bash
set -eo pipefail
p="$PWD/tools/classic_ai/pilots/recovery"
job=$(mktemp -d)
echo "$job"
mkdir -p "$job"/{classic_lua,old,gate}
git archive 9f9899cd14 data/ai/classic_lua |tar -C "$job" --strip-components=2 -xf -
mkdir "$job/classic_lua/lib"
git show 9f9899cd14:data/ai/lib/groups.lua >"$job/classic_lua/lib/groups.lua"
cp -a "$job/classic_lua/." "$job/old/"
git show 5836d0a9c6^:data/ai/classic_lua/army.lua >"$job/old/army.lua"
git show 5836d0a9c6^:data/ai/lib/groups.lua >"$job/old/lib/groups.lua"
cp -a "$job/old/." "$job/gate/"
(cd "$job/gate" && patch -p2 -F0 <"$p/roll-screenwall.patch")
for name in firstgun fundgun readyfire; do
    (cd "$job" && git apply --no-index --whitespace=error "$p/roll-$name.patch")
done
# The trial copy has a final blank line.
echo >>"$job/classic_lua/siege.lua"
```

Run a Prehistoric start for each seed. Only 1716 faces the forward
gate placement pilot. Set `exe` to the path of the PGO simulator.
Allow room for the game logs and the staged data tree.

```bash
export EE_AI_EXP=deposits,spending
play_escort_game() {
    local seed=$1 seat=$2 opponent=$3
    shift 3
    python3 -I tools/classic_ai/local_duel.py "$job/$seed" --exe "$exe" \
        --random-civ --seed "$seed" --seconds 9000 --candidate "$job/classic_lua" \
        --candidate-seat "$seat" --incumbent "$job/$opponent" --verify-save-at-ms "$@"
}
play_escort_game 1713 1 old 6428000 7841000
play_escort_game 1716 2 gate 6620000 8150000
play_escort_game 1784 1 old 8185000
```

Each row gives the group, the unit ID of the gun and the beginning
of the time window in simulation milliseconds. The window begins
at the control's selected tower order. The save comes slightly earlier.
The stop time for a branch is an absolute game clock in seconds.

```bash
while read -r seed seat save group gun start; do
    for seconds in 300 600; do
        out="$job/$seed-$group-$seconds"
        cutoff=$(( (start + 999) / 1000 + seconds ))
        branches=()
        for arm in hit radius stay; do
            case "$arm" in
                hit) parts=(escort-hit) ;;
                radius) parts=(gun-radius escort-hit) ;;
                stay) parts=(escort-stay) ;;
            esac
            changes=()
            for part in "${parts[@]}"; do
                changes+=(--siege-patch "$p/roll-$part.patch")
            done
            python3 -I "$p/breach_resume.py" "$job/$seed" "$save" "$out-$arm" \
                --exe "$exe" --stop-seconds "$cutoff" "${changes[@]}"
            branches+=(--branch "$arm" "$out-$arm")
            if [[ $seconds == 600 ]]; then
                branches+=(--earlier "$arm" "$job/$seed-$group-300-$arm")
            fi
        done
        python3 -I "$p/breach_escort.py" "$job/$seed" "$save" "$out.csv" \
            --seat "$seat" --group "$group" --gun "$gun" --at-ms "$start" \
            --seconds "$seconds" "${branches[@]}"
    done
done <<'PARTIES'
1713 1 6428000 36 16779256 6434504
1716 2 6620000 34 33559152 6626879
1716 2 8150000 41 33565766 8163827
1713 1 7841000 48 16781391 7850384
1784 1 8185000 44 16795925 8196146
PARTIES
```

To fill `repeated`, supply the original game without checkpoints
using `--original PATH`. Compare the same participant IDs before
using these timestamps with another build. An unmodified replay
and each trial are separately aligned to the uninterrupted run.
A loaded trace may begin sampling at the checkpoint or at the next
sample. Both are present in the uninterrupted trace.

For controlled geometry, `breach_probe.py --siege` now also accepts
`range_axis`, `range_cover` and `range_cross`. Use the
[paired drill commands](CLASSIC_SIEGE_LIVE.md) with seeds
1811, 1812, 1815 and 1820 for 840 seconds. One catapult starts
eight tiles from the upgraded tower with infantry behind the gun.
The second case adds four riders. The third has two towers.
