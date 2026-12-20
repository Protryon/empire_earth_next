# Classic evacuations and Temple orders

Two towns in the [home defense tests](CLASSIC_IRON_STORAGE.md#what-survived-on-the-difficult-maps)
lost almost their entire workforces. On map 267 the enemy killed
253 citizens and on 274 it killed 440. Most died while moving.
Both games reached the 150-minute limit.

The original [human playtest](CLASSIC_HOME_DEFENSE.md#who-killed-the-workers)
had no single accepted move by the AI involving 50 or more units.
These tests explain a failure in the simulations. The human player's
late attack killed 78 workers while they were moving, but that log
cannot establish where each of those workers was going.

## When Classic sent the same workers back

A hit on a citizen can trigger a militia decision every four seconds.
When the workers run, Classic first looks for a suitable tower. It can
also send them to town. When the town itself is under attack, the
fallback is the farthest completed drop site from the victim. A hit on
the opposite side of the group can switch that destination.

The diagnostic runs logged each worker's tile and current action as
Classic chose the destination. For each worker we compared militia
orders at most **eight seconds apart**. A reversal means the worker
was moving and the old and new goals were more than 90 degrees apart
as seen from the current tile. This measures instructions. It cannot
tell us the route the worker took or whether an order caused a death.

| Orders to player one's workers | 267 | 274 |
| --- | ---: | ---: |
| Group moves | 161 | 449 |
| Individual orders | 5,218 | 33,119 |
| Repeated within eight seconds | 2,481 | 27,190 |
| Of those, already moving | 2,467 | 26,170 |
| Moving to the same goal again | 1,949 | 8,979 |
| Moving with a changed goal | 518 | 17,191 |
| Reversals | 267 | 12,419 |
| Distinct workers given a reversal | 136 | 364 |
| Most reversals in one order | 103 | 186 |

On 274, all 118 workers in the order at 93:58.157 got a reversal.
The order at 106:21.665 reversed 186 of 200. A later sequence shows
how quickly the destination could switch.

| Time | Refuge | Workers sent | Reversals |
| --- | --- | ---: | ---: |
| 128:44.870 | (78,57) | 125 | 0 |
| 128:48.917 | (55,29) | 125 | 116 |
| 128:53.135 | (78,57) | 111 | 111 |

## What the training queues looked like

On 267 at 81:26.270 the town had 1,263 gold and 754 iron. In a single
update the two Temples accepted one Prophet and seven Priests. Those
eight orders cost **1,075 gold and 550 food**. At 81:34.478 Classic
started a third Temple. Both existing Temples were producing with
waiting orders. Classic had zero army strength against 138,175 in the
claim. The town lost a Temple 18 seconds later and started another at
82:08.336.

On 274 at 79:00.578 Classic queued a second Temple. Construction
started at 108:15.038, **29 minutes and 14 seconds later**. The first
Temple no longer had a backlog, and the town had no military strength.
The last remaining Temple fell at 131:48.866. The next seven orders
replaced losses. Four of the replacements lasted under a minute.
In this game nine starts meant at most two Temples at a time.

## Two changes that failed under pressure

The [paired games](classic_retreats.positions.csv) used `215106b205`
in seat one and `09e9c10871` in seat two. Each trial changed only
seat one and used the same control. The columns end at the last
half-minute sample reached in both games of that pair. Defeat came
at different times on 274, so the control totals differ.

- **Keep heading** (`keep_heading`) let moving workers keep a recent
  retreat destination when another order would reverse them. The
  rule applied to large attacks near town from Copper onward.
  It excluded the new victim, nearby destinations and known danger
  zones. This rule looked at the worker's current target. The
  diagnostic above uses the last recorded militia order.
- **Idle Temples** (`idle_clergy`) let only idle producers start
  Priests, Prophets and Emissaries while the town was outmatched from
  Copper onward. The remaining requests stayed on the list.

| Player one across 267 and 274 | Base | Keep heading | Base | Idle Temples |
| --- | ---: | ---: | ---: | ---: |
| Cutoff on 274 | 142:30 | 142:30 | 141:00 | 141:00 |
| Resources gathered | 158,267 | 161,888 | 158,207 | 168,069 |
| Temple starts | 8 | 9 | 8 | 4 |
| Citizen combat deaths | 667 | 747 | 660 | 713 |
| Within 12 tiles of town | 391 | 478 | 388 | 494 |
| Buildings lost | 237 | 293 | 230 | 242 |
| Military units lost | 259 | 270 | 259 | 296 |
| Military exchange | +9,100 | +11,325 | +8,980 | +6,380 |
| Net production advantage | −171,581 | −169,712 | −168,653 | −146,365 |

Both trials increased income, lost more citizens on **both** maps
and turned 274 into a defeat. Neither reached Bronze. At minute 90
the idle Temple rule had more than doubled combined military strength,
from 82,425 to 213,907. At the comparison cutoff both towns had zero
strength. Both experiments remain outside the default strategy.

## Reproduce the evacuation counts

Use the [local duel setup](CLASSIC_LOCAL_DUEL.md) with a simulator
that includes `b3dcf8d45e`. Both diagnostic games use Continental,
Prehistoric, Low resources and the same random civilizations per seed.
The two probe patches add trace lines to `3b09dedfd1`. The
[spending change](CLASSIC_IRON_STORAGE.md#limit-orders-only-when-iron-is-missing)
at `215106b205` left all checksums unchanged on these two maps.

```sh
export EE_AI_EXP=deposits,spending
out=$(mktemp -d)
patches="$PWD/tools/classic_ai/pilots/second_playtest"
for version in 09e9c10871 3b09dedfd1 215106b205; do
    mkdir "$out/$version"
    git archive "$version" data/ai/classic_lua | tar -x -C "$out/$version"
done
old="$out/09e9c10871/data/ai/classic_lua"
control="$out/3b09dedfd1/data/ai/classic_lua"
base="$out/215106b205/data/ai/classic_lua"
mkdir "$out/probe"
cp -R "$control" "$out/probe/classic_lua"
(cd "$out/probe" && git apply "$patches/turn_probe.patch" "$patches/temple_probe.patch")

python3 -I tools/classic_ai/local_bank.py "$out/paths" --random-civ \
    --incumbent "$old" --control "$control" --candidate "$out/probe/classic_lua" \
    --seconds 9000 --jobs 2 --seeds 267 274
for seed in 267 274; do
    python3 -I tools/classic_ai/retreat_audit.py "$out/paths/$seed"
done
```

The [audit](../tools/classic_ai/retreat_audit.py) checks every recorded
checksum, the economy report and all log lines other than the extra
probe messages. For each evacuation it checks the time, target, worker
count, first unit and ordered roster hash against the accepted move.
Add `--details` for the totals per order in JSON. Use `--player 2`
when the instrumented player is in the second seat. The normal game
does not log these individual rosters.

For the two training and movement tests above, continue in the same shell.

```sh
for trial in keep_heading idle_clergy; do
    mkdir "$out/$trial"
    cp -R "$base" "$out/$trial/classic_lua"
    (cd "$out/$trial" && git apply "$patches/$trial.patch")
    python3 -I tools/classic_ai/local_bank.py "$out/results-$trial" --random-civ \
        --incumbent "$old" --control "$base" --candidate "$out/$trial/classic_lua" \
        --seconds 9000 --jobs 2 --seeds 267 274
done
```
