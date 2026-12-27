# Reinforcements at a mine

Can a handful of infantry save more workers by waiting for help?
The new `--waves` mode in the [battle runner](../../tools/classic_ai/battles/mines.py)
starts with a small force and brings the rest of the guard into
the same fight later. The [arena](../../tools/classic_ai/battles/miners.lua)
runs the simulation, tower attacks, movement, target acquisition,
militia response and [local worker dodges](CLASSIC_MINER_DEFENSE.md).
It supplies the armies and decides when the main guard should advance.
It does not test production, the decision to send relief or travel
across a contested map.

## What plays out

Six citizens work a gold mine next to a settlement. A Bronze guard
tower stands three tiles across and three back, or seven across
and five back in the local coordinates. At 18 seconds, 20 short
swordsmen, horsemen or phalanxes attack. The first one or three
defending phalanxes start seven tiles from the mine. After 12 or
24 seconds the rest arrive 11 to 13 tiles away, bringing the
original complement to 12. Casualties stay dead.

* **Worker pursuit** gives individual attackers direct orders against
  visible citizens. They can switch targets when a worker disappears
  or dies. The engine can also acquire targets during the chase.
* **Formation attack** sends an ordinary Classic army group against
  the mine. It can engage the defenders along the way.

Both use the same initial militia and the same reinforcement
controller on defense. When relief arrives, the group moves to
defend the mine. It respects soldiers already committed to local
combat. The attackers' orders are private. A defender can react to
visible enemies and reported hits.

Seeds 217 and 218 reverse the starting side and the defending seat
together. The cross product gives 96 starts, including 48 of each
attack style. These are specific situations with correlated
variations. Each comparison uses the same start, verified from
the spawn records and the first combat sample. The scorer checks
the arrivals, accepted attacks and the soldiers available for each
rally. Only the lead unit ID and group size are available on a
group order. The table records survivors at 120 seconds, tower
losses and gold removed from the deposit, including carried gold.

Military exchange prices destroyed soldiers using the [unit cost table](../../tools/classic_ai/exchange.py).
A short swordsman or phalanx costs 60 and a horseman costs 120.
A positive change favors the defense. We report workers, towers
and mining separately. Each exchange mean and median uses paired
differences against the direct response over all 48 starts of
that style, including unchanged fights.

## First response

In the [first comparison](results/classic_guard_waves.csv), Classic
normally orders nearby guards to attack when workers need help.
The alternatives only change this response to an overwhelming raid
near home. They require at least 14 visible raiders, one to three
eligible melee defenders, no raider within five tiles of those
defenders and fewer than two soldiers already around the target.
The ordinary rule remains in effect in Stone and earlier, in
deathmatch and at distant outposts.

* **Wait** keeps those defenders available to meet reinforcements,
  with the same 12-second local commitment as the attack order.
* **Rally** moves them to a reachable armed tower seven to 18 tiles
  from the target, clear of raiders within six tiles. Soldiers
  already within three tiles of the tower can stay there.
* **In range** uses a tower already able to reach the target, with
  at least three tiles of separation and no raider within three.

| Attack | Response | Miners left | Guards left | Raiders left | Towers lost | Gold | Exchange change, mean / median |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Pursuit | Direct | 3 | 214 | 132 | 0 | 742 | 0 / 0 |
| Pursuit | Wait | 2 | 222 | 203 | 1 | 763 | −70 / 0 |
| Pursuit | Rally | 3 | 164 | 184 | 0 | 743 | −140 / 0 |
| Pursuit | In range | 4 | 224 | 137 | 0 | 757 | +6 / 0 |
| Formation | Direct | 79 | 203 | 183 | 0 | 1,453 | 0 / 0 |
| Formation | Wait | 68 | 268 | 110 | 0 | 1,296 | +195 / +60 |
| Formation | Rally | 60 | 280 | 83 | 2 | 1,222 | +255 / 0 |
| Formation | In range | 79 | 195 | 183 | 0 | 1,455 | −10 / 0 |

Rally triggered on 24 of the 48 formation attacks. The military
exchange improved in 20 and worsened in three. The median over
all 48 was zero. At reinforcement time, 254 miners were alive
in the direct response and 253 with rally. Most of the difference
in worker survival appeared **after** the main force arrived.

Pursuit had a different outcome. The tower rally left 50 fewer
defenders and 52 more attackers alive. There was little chance
to save the crew with any of these approaches. Even the best
result kept just four miners alive out of 288.

## Give the attackers time to approach

The [second comparison](results/classic_guard_delay.csv) repeats the
direct and rally controls. One variant waits three seconds before
moving. It attacks instead if a raider has closed to five tiles or
the tower is gone. A second variant also attacks when fewer than
two distinct citizens have been hit during the wait. The latter
tries to infer a focused pursuit from the damage reports alone.

| Attack | Response | Miners left | Guards left | Raiders left | Towers lost | Gold | Exchange change, mean / median |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Pursuit | Delay | 3 | 183 | 188 | 0 | 750 | −141 / 0 |
| Pursuit | Check hits | 3 | 190 | 173 | 0 | 745 | −80 / 0 |
| Formation | Delay | 76 | 273 | 91 | 1 | 1,358 | +236 / 0 |
| Formation | Check hits | 78 | 235 | 149 | 1 | 1,461 | +90 / 0 |

Delay kept 16 more miners alive than immediate rally against
formations. It also kept most of the exchange gain. The damage
rule ordered a charge on all 12 affected formation starts in one
orientation and usually sent the soldiers to the tower in the
other. The apparent ability to tell one type of raid from the
other depends on the layout.

## Meet in front of the tower

The [position trials](results/classic_guard_position.csv) move the
meeting point along the line from the tower to the selected raider.
Project three or five tiles, capped by the tower range, then round
each coordinate to the nearest tile. The rounded point can be just
outside the range circle. Check the terrain and whether the guards
can reach it. The four-second alternatives shorten the time the
soldier is reserved for militia duty, so the regular army can
take control earlier.

| Attack | Position and time | Miners left | Guards left | Raiders left | Towers lost | Gold | Exchange change, mean / median |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Pursuit | Tower, 4 s | 3 | 174 | 194 | 0 | 738 | −135 / 0 |
| Pursuit | 3 tiles, 12 s | 3 | 175 | 190 | 0 | 727 | −139 / 0 |
| Pursuit | 5 tiles, 12 s | 3 | 221 | 162 | 0 | 726 | −34 / 0 |
| Pursuit | 3 tiles, 4 s | 3 | 182 | 165 | 0 | 727 | −86 / 0 |
| Formation | Tower, 4 s | 72 | 234 | 128 | 2 | 1,346 | +133 / 0 |
| Formation | 3 tiles, 12 s | 95 | 226 | 108 | 1 | 1,570 | +139 / 0 |
| Formation | 5 tiles, 12 s | 85 | 233 | 131 | 0 | 1,476 | +136 / 0 |
| Formation | 3 tiles, 4 s | 91 | 200 | 158 | 1 | 1,535 | +25 / 0 |

Try both forward positions in full games. The three-tile point kept
the most workers alive against formations. Five tiles gave up less
military value during pursuit and kept every tower. Both improved military
exchange in 14 formation fights and worsened it in nine. They faced the same 96 starts as the first
two experiments. A second test needs new layouts and different
approach directions.

## Reproduce

Use the revision adding this report. Set `base` to a new absolute
directory and `exe` to the [PGO simulator](CLASSIC_MINE_ROUTES.md#reproduce).
The AI in both seats comes from 7bcb9e9a3b. Only the defending
militia policy changes. The tool creates a private copy of the
prepared arena. The alternative rally orders and their
approach distances are experimental.

```bash
set -euo pipefail
: "${base:?Choose a fresh directory}" "${exe:?Set the absolute simulator path}"
p=tools/classic_ai/pilots/recovery
b=tools/classic_ai/battles
mkdir -p "$base/live/build" "$base/arms"
git archive 7bcb9e9a3b data/ai data/db data/lang | tar xf - -C "$base/live"
git archive HEAD tools | tar xf - -C "$base/live"
ln -s "$PWD/build/data-root" "$base/live/build/"
cp "$base/live/data/ai/classic_lua/militia.lua" "$base/arms/home.lua"
variant() {
    cp "$base/arms/$1.lua" "$base/arms/$2.lua"
    patch --quiet -F0 "$base/arms/$2.lua" < "$p/wave_$2.patch"
}
variant home postFoot
variant home joinFoot
variant postFoot postCover
variant postFoot postDelay
variant postDelay postRead
variant postFoot postShort
variant postFoot postEdge
variant postEdge postPoint
variant postEdge postJoin
fight() {
    local name=$1 mode
    shift
    local args=()
    for mode in "$@"; do args+=(--policy "$mode" "$base/arms/$mode.lua"); done
    (cd "$base/live" && python3 -IB "$b/mines.py" "$base/$name" --exe "$exe" --jobs 1 \
        --seconds 120 --seeds 217 218 --waves "${args[@]}")
    python3 -IB "$b/mines.py" "$base/$name" --rescore
    cmp "$base/$name/mines.csv" "docs/Ai/results/classic_guard_$name.csv"
}
fight waves home postFoot postCover joinFoot
fight delay home postFoot postDelay postRead
fight position home postShort postEdge postPoint postJoin
```
