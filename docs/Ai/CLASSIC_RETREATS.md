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

The [recovery trials](CLASSIC_RECOVERY.md) continue the playtest map
through minute 110 and measure how many workers, buildings and
defenders survive the next attack. The [longer games](CLASSIC_ATTACK_TIMING.md#surviving-the-next-attack)
show how many of those survivors were still there by minute 150.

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

The [paired games](results/classic_retreats.positions.csv) used `215106b205`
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

## The defense at 93 minutes on the playtest map

In the [updated mirror game](CLASSIC_PLAYTEST_TRIALS.md#how-the-ai-used-the-human-seat)
on 1627443, Classic held both seats. The human log had its last sample
at 93:30. In the simulation seat two was still in Copper
while seat one had reached the Dark Age.

Between the samples at 93:30.056 and 95:00.002 the militia issued
**16 group moves** to workers. Across 1,211 individual orders, 836
repeated a recent order to a moving worker. The goal stayed the same
432 times. The other **404** were reversals affecting **133 workers**.
The order at 94:36.176 turned all 93 recipients around. The next one,
4.218 seconds later, reversed 84 of 100. All group orders went to
either (24,52) or (51,64).

Seat one killed 111 workers in the same interval. Phalanxes killed 109,
including 107 moving at death. The action field `now` records the
worker's last action. At first hit, `doing` records 106 moving.
These are aggregate counts. A unit moving at death could have received
other orders between an evacuation and the killing blow.

## Rechecking the Temple queue

At `2a8b35ede9` Classic checks for a backlog twice, at the request
and again when construction reaches the front of the queue. In a
regular game an additional Temple requires every existing Temple to be
finished, producing and holding at least one waiting order. Classic
drops a stale order and removes its cost from the resource plan. The
first Temple, replacement of the last Temple and Deathmatch keep their
existing rules.

The [Temple pairs](results/classic_retreats.positions.csv) compare `215106b205`
with this change. On four maps with an older opponent (`09e9c10871`),
the first changed checksums came at 92:02 on 266, 80:39 on 274 and
129:02 on 277. Map 267 stayed identical. Both sides of every pair
ran for 150 minutes.

| Across 266, 267, 274 and 277 | Before | Recheck |
| --- | ---: | ---: |
| Temple starts | 18 | 8 |
| Towns reaching Bronze | 1 | 1 |
| Resources gathered | 307,741 | 335,891 |
| Citizen combat deaths | 1,146 | 1,061 |
| Within 12 tiles of town | 598 | 355 |
| Enemy citizens killed | 107 | 176 |
| Buildings lost | 516 | 463 |
| Military units lost | 551 | 633 |
| Military exchange | +15,740 | +14,315 |
| Net production advantage | −379,524 | −337,252 |
| Land workers left | 293 | 289 |
| Military strength left | 23,886 | 43,288 |

On 274 Temple starts fell from nine to two. The town lost 100 fewer
citizens but had only four workers left, down from nine. Map 266 lost
the same number of workers, with 101 fewer deaths near town. Map 277
lost 15 more. Its last six Granaries had only one to three plots each.
All 57 previews matched the actual planting across the four games.
Staffing rose from 59.3% to 61.2%, while plots per site fell from 6.31
to 5.86.

Against `12ce4966ac` all 16 pairs on 280–295 had **identical checksums**.
All 156 first plantings matched their previews, averaging 6.98 plots.
None had fewer than four. These pairs include the full games. The
[earlier comparison](CLASSIC_IRON_STORAGE.md#the-four-changes-on-16-maps)
against a different control stopped each pair at its own shared sample
and counted 141 first plantings.

A save on 274 at 79:01.376, just after the second request, reproduced
all 420 checksums through minute 85. With spending and deposit traces
off, all 5,983 checksums to that point matched the instrumented game.

## Where the Bronze savings went

The [three small trials](results/classic_retreats.positions.csv) used the same
two maps, 267 and 274. The control was `215106b205` in seat one, playing
against `09e9c10871`. Each trial changed one training rule in Copper on
land while saving the full price of Bronze. Classic normally releases
that reserve when a required resource is short and nobody is gathering
it. A raid can trigger the exception.

- **Training queues** (`bronze_training`) extended the Stone rule to
  either metal in Copper. Idle producers could still train citizens or
  soldiers from savings. Further orders needed a surplus. On 267 the
  town bought one citizen instead of three at 81:26. It still spent
  1,075 gold on a Prophet and seven Priests in the same update.
- **Temple budget** (`temple_gold`) required a surplus for Priests,
  Prophets and Emissaries only. On 267 four Galleys cost 1,000 gold
  in that update. Protecting the savings from Temple orders alone
  left most of the gold available for other purchases.
- **Temple and fleet** (`land_reserve`) also kept warships from using
  the savings. The town ordered three citizens, a Spearman, a Maceman
  and a Horseman at 81:26. It lost the game at 117:30.

Each column compares both towns at the last shared sample of each
pair. Map 274 reached 150 minutes for every policy. On 267 the shorter
runs reduce the comparison interval for both versions.

| On 267 and 274, control → trial | Training queues | Temple budget | Temple and fleet |
| --- | ---: | ---: | ---: |
| Cutoff on 267 | 126:30 | 150:00 | 117:30 |
| Temple starts | 13 → 7 | 13 → 4 | 13 → 9 |
| Resources gathered | 157,971 → 173,041 | 158,267 → 198,568 | 157,291 → 147,938 |
| Citizen combat deaths | 683 → 660 | 693 → 574 | 659 → 631 |
| Within 12 tiles of town | 400 → 404 | 408 → 374 | 391 → 446 |
| Buildings lost | 257 → 252 | 308 → 213 | 240 → 287 |
| Military units lost | 252 → 264 | 259 → 322 | 242 → 290 |
| Military exchange | +9,480 → +10,010 | +9,420 → +11,710 | +8,010 → +8,420 |
| Net production advantage | −144,811 → −126,220 | −187,051 → −119,436 | −130,015 → −135,182 |

None reached Bronze. The training queue rule lost 267 at 126:35.
The Temple budget alone reduced worker and building losses on **both**
maps. On 267, 156 land workers survived instead of zero. On 274 only
five survived, down from nine. The Temple and fleet rule lost 47 more
buildings and gathered 9,353 fewer resources. Only the Temple budget
advanced to testing on top of the Temple construction fix.

The loss events sometimes arrive after the sample that records the
total. The CSV omits the breakdown for player one on 274 in the Temple
budget trial and on 267 in the Temple and fleet control. The totals
in the table include those losses.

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

The [audit](../../tools/classic_ai/retreat_audit.py) checks every recorded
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

For the Temple recheck, use the two opponents separately.

```sh
mkdir "$out/recheck" "$out/defense"
git archive 2a8b35ede9 data/ai/classic_lua | tar -x -C "$out/recheck"
git archive 12ce4966ac data/ai/classic_lua | tar -x -C "$out/defense"
recheck="$out/recheck/data/ai/classic_lua"
defense="$out/defense/data/ai/classic_lua"
python3 -I tools/classic_ai/local_bank.py "$out/recheck-original" --random-civ \
    --incumbent "$old" --control "$base" --candidate "$recheck" \
    --seconds 9000 --jobs 4 --seeds 266 267 274 277
python3 -I tools/classic_ai/local_bank.py "$out/recheck-later" --random-civ \
    --incumbent "$defense" --control "$base" --candidate "$recheck" \
    --seconds 9000 --jobs 8 --seeds $(seq 280 295)
```

Use `215106b205` as the starting point for each Bronze trial.

```sh
for trial in bronze_training temple_gold land_reserve; do
    mkdir "$out/$trial"
    cp -R "$base" "$out/$trial/classic_lua"
    (cd "$out/$trial" && git apply "$patches/$trial.patch")
    python3 -I tools/classic_ai/local_bank.py "$out/results-$trial" --random-civ \
        --incumbent "$old" --control "$base" --candidate "$out/$trial/classic_lua" \
        --seconds 9000 --jobs 2 --seeds 267 274
done
```

For the 90-second window on the playtest map, instrument seat two. The
control and diagnostic games must save at the same time so their logs
include matching save records. The boundaries below are the exact
timestamps of the two economy samples. Earlier moves still establish
the previous goal and all receipts are checked through the end of play.

```sh
mkdir "$out/seat-probe" "$out/map"
cp -R "$recheck" "$out/seat-probe/classic_lua"
(cd "$out/seat-probe" && git apply "$patches/turn_probe.patch" "$patches/temple_probe.patch")
play_classic_map() {
    python3 -I tools/classic_ai/local_duel.py "$@" --seed 1627443 --resources high \
        --opponent-civ "Byzantine Rome" --local-player-limits --seconds 5700 \
        --incumbent "$recheck" --verify-save-at-ms 3900000
}
play_classic_map "$out/map/control"
play_classic_map "$out/map/candidate" --candidate-seat 2 --candidate "$out/seat-probe/classic_lua"
python3 -I tools/classic_ai/retreat_audit.py "$out/map" --player 2 \
    --after-ms 5610056 --until-ms 5700002 --details
```
