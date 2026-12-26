# When a miner goes to build

Classic remembers a miner's destination while the worker is walking.
During that walk the engine can report movement with no gather target.
When the worker accepted a construction job, the old mine was still
on file. A tower killing a builder could therefore close a different
resource to distant workers for ten minutes.

[Classic now clears the old assignment](../../data/ai/classic_lua/resource.lua)
as soon as the whole crew accepts a building, repair, wall or garrison
order. Refusals and partial receipts keep it. A partial receipt reports
only how many workers accepted. The [tower response](../../data/ai/classic_lua/militia.lua)
uses [tracked builders](CLASSIC_FIELD_ROUTES.md) directly when choosing
which walkers to recall. Miners still get the same tower protection.
A builder's death still marks the tower itself for two minutes.

## Why clear the order and change the recall together?

On 2851, seat two, worker 33555435 took an order to gather at mine
230 at 5,146,361 ms, then a Granary repair at 5,255,117. A tower
killed that worker at 5,348,654. The old controller marked the tower
at (72,63) and logged `tower.mine id=230`. The attack was on a builder.

The stale record also did something useful. It let two former miners
walking to fields get recalled at 5,349,509. Removing the stale record
alone cost one of them, 33555434, 17 seconds later. With both changes
the same two citizens get the original move home. The log now reports
`tower.recall gather=0 build=2 other=0`.

A third worker, 33555479, had been sent to Farm 33555451 before the
first death. That worker came from a different job. The new recall at
5,422,355 got the worker back to work. In all four control runs this
worker died at 5,466,473. In all four trials the same worker delivered
15 wood at 5,654,915. The broader field pause only affects new orders.
The recall covers a builder who has already set off.

The [unit tests](../../tools/classic_ai/crew_orders_tests.lua) include
a one-shot kill, a live miner, a passing walker and a garrisoned
citizen. The tower remains dangerous. An unrelated mine stays open.
The same two builders do not get a second recall on the next update.

## Full games

All runs start in Prehistoric with random civilizations. Both sides use
Classic from cbab538499. Only the test seat receives the trial scripts.
In [the paired histories](results/classic_mine_handoff.csv), `home` is
the original, `clearCrew` clears the assignment alone and `fieldCover`
adds the explicit recall. The latter is the default. The two
comparisons use the same control runs. Each pair stops scoring at the
last common sample or 200 minutes.

| Map and seat | What changed first | Effect of both changes in the original draw |
| --- | --- | --- |
| 2851 P2 | One more builder came home | Three fewer deaths in the first five minutes compared with clearing alone. Against the original, three more deaths by the cutoff, 2,212 more deliveries by value and 4,175 better military exchange. |
| 2856 P2 | Recalled a builder near a tower | A pikeman killed that worker on the way back. The original worker died to the tower. Both towns fell with the same worker death count. |
| 2857 P1 | Dropped a false warning about mine 280 | Identical tick files and 45,823 identical commands. Only the warning and 17 later checks of routes past the tower differed. |
| 2869 P1 | Worker 16778708 went to 316 instead of 528 | The trial lost at about 160 minutes. It had 224 more worker deaths, 10,751 fewer resources delivered and 520 better military exchange at the common sample. |

The strict game scorer rejected the log change on 2857. The separate
check below matches every line in order except the 18 specified
diagnostics, verifies the exact tower and destinations and compares
the tick files byte for byte.

On 2869 the worker killed by the tower had been sent to repair
Granary 16778413. Its last mining order was for iron 316. Opening
the mine changed the next assignments. The next ten minutes had no deaths linked to an order to
mine 316. We use the worker's last job before recall or first contact. Late in this loss 101 deaths in a 20-minute window followed
orders to tree 326. The last iron delivery was at 7,611,896 ms.
The economic collapse deserves a separate test of dangerous routes.

## Sensitivity to the first changed order

The [paired windows](results/classic_mine_handoff_windows.csv) repeat
the first affected worker order with zero, one, five and ten extra
draws. Both sides of the comparison draw the same numbers on the
same update. The [scorer](../../tools/classic_ai/pilots/recovery/tower_orders.py)
requires an accepted move for the recall and an accepted gather on
a new resource for the same worker on the other map.

| Map | Minutes | Worker deaths before and after | Deliveries before and after | Military exchange before and after |
| --- | ---: | ---: | ---: | ---: |
| 2851 | 5 | 4 → 0 | 21,208 → 21,388 | −4,540 → −1,440 |
| 2851 | 30 | 54 → 32 | 132,642 → 136,030 | −16,050 → −20,895 |
| 2869 | 5 | 28 → 4 | 28,056 → 28,528 | −2,380 → 1,780 |
| 2869 | 30 | 98 → 150 | 151,725 → 148,050 | −34,150 → −33,975 |

These are totals over the four pairs, counting land combat deaths
and enemy military cost lost minus our own. On 2851 worker losses
and income improved in each 30-minute repeat. The average gain was
847 resources (median 822) and 5.5 fewer deaths (median 5.5).
All games reached the limit. At that point the revised player had
lost 61 fewer workers and delivered 5,259 more resources, but the
enemy lost 23 fewer workers and military exchange worsened by 25,440.

On 2869 opening the mine improved the five-minute worker and
military exchange numbers in all four repeats. By 30 minutes all
four had lost more workers and delivered less. The average additional
loss was 13 workers (median 11.5), with 919 fewer resources (median
926 fewer). At the final shared samples the controls had lost 1,121
workers against 1,720, while military exchange improved by 12,110
in total. Two trials fell and all four controls reached the time limit.

Keep the corrected records. A builder's death is evidence about the
tower and the trip it made. Using that death to close an unrelated
mine can affect hiring and the rest of the battle. Test protection
of actual mining routes and the home reserve separately.

## Reproduce

Use the report commit, the [PGO simulator](CLASSIC_WEAPON_FACTORS.md)
as `exe`, and a new absolute directory as `bank`. The zero-draw Copper
marker is present on the test seat in both policies.

```bash
set -euo pipefail
p=tools/classic_ai/pilots/recovery
tables=docs/Ai/results
mkdir -p "$bank/live/build" "$bank/arms"/rng{home,clearCrew,fieldCover}00
git archive cbab538499 data/ai data/db data/lang tools | tar -xf - -C "$bank/live"
ln -s "$PWD/build/data-root" "$bank/live/build/"
python3 -IB "$p/copper_roll.py" "$bank/live/data/ai/classic_lua/main.lua" "$bank/arms/rnghome00/main.lua" 0
for name in clearCrew fieldCover; do
    cp "$bank/arms/rnghome00/main.lua" data/ai/classic_lua/resource.lua "$bank/arms/rng${name}00/"
done
cp data/ai/classic_lua/militia.lua "$bank/arms/rngfieldCover00/"
export EE_AI_EXP=deposits,spending
duel() {
    local seed=$1 seat=$2 policy=$3 out
    out="$bank/games$seat/rng${policy}00/$seed"
    mkdir -p "$(dirname "$out")"
    (cd "$bank/live" && python3 -IB tools/classic_ai/local_duel.py "$out" --exe "$exe" \
        --seed "$seed" --seconds 12000 --random-civ --candidate "$bank/arms/rng${policy}00" --candidate-seat "$seat")
}
for seed in 2851 2856 2857 2869; do
    seat=2
    if [[ $seed == 2869 || $seed == 2857 ]]; then seat=1; fi
    for name in home clearCrew fieldCover; do duel "$seed" "$seat" "$name"; done
done
printf 'seed,seat,offset\n2869,1,0\n2851,2,0\n2856,2,0\n' > "$bank/panel.csv"
for name in clearCrew fieldCover; do
    modules=(resource.lua)
    if [[ $name == fieldCover ]]; then modules+=(militia.lua); fi
    python3 -IB "$p/copper_counterfire.py" "$bank/games"{1,2} "$bank/panel.csv" "$bank/$name.csv" \
        --seconds 12000 --baseline home --trial "$name" --modules "${modules[@]}"
done
awk 'FNR==1 && NR>1 {next} {print}' "$bank"/{clearCrew,fieldCover}.csv > "$bank/all.csv"
cmp "$bank/all.csv" "$tables/classic_mine_handoff.csv"
for seed in 2869 2851; do
    if [[ $seed == 2869 ]]; then
        seat=1 at=5689628 phase=retarget
    else
        seat=2 at=5422355 phase=flee
    fi
    awk -F, -v n="$seed" 'NR==1 || $1==n' "$bank/fieldCover.csv" > "$bank/$seed.csv"
    args=("$bank/games" "$bank/$seed.csv" --policies home fieldCover --decision "$phase" --counts 0 1 5 10)
    python3 -IB "$p/tower_orders.py" "${args[@]}" --prepare "$bank/arms"
    for n in 1 5 10; do
        for name in home fieldCover; do duel "$seed" "$seat" "${name}At${at}R$n"; done
    done
    python3 -IB "$p/tower_orders.py" "${args[@]}" > "$bank/$seed-windows.csv"
done
awk 'FNR==1 && NR>1 {next} {print}' "$bank"/{2869,2851}-windows.csv > "$bank/windows.csv"
cmp "$bank/windows.csv" "$tables/classic_mine_handoff_windows.csv"
```

Verify the 2857 diagnostics and the third builder's next deposit
or death directly from the logs.

```bash
set -euo pipefail
python3 -IB - "$bank/games1" <<'PY'
from collections import Counter
from pathlib import Path
import re,sys
root = Path(sys.argv[1])
base = root / "rnghome00/2857"
lines = (base/"game.log").read_text().splitlines()
for name in ("clearCrew","fieldCover"):
    trial = root / f"rng{name}00/2857"
    assert (trial/"ticks").read_bytes() == (base/"ticks").read_bytes()
    other = iter((trial/"game.log").read_text().splitlines())
    current = next(other)
    removed = Counter()
    for line in lines:
        if current == line:
            current = next(other,None)
        elif line.startswith("EE-AI 11706662 p1 - next.print classic_lua tower.mine id=280 tower=68,51 |"):
            removed["mine"] += 1
        else:
            match = re.match(r"EE-AI (\d+) p1 next next\.print classic_lua tower\.skip kind=(iron|stone) site=0 from=\d+,\d+ to=(\d+,\d+) tower=68,51 \|", line)
            assert match and int(match[1]) > 11706662, line
            removed[match[2],match[3]] += 1
    assert current is None and removed == {"mine":1, ("iron","89,69"):10, ("stone","81,54"):6, ("iron","76,79"):1}
    print(name, sum(" next.cmd " in ln for ln in lines), "matching commands")
PY
python3 -IB - "$bank/games2" <<'PY'
from pathlib import Path
import sys
for arm in ("home", "fieldCover"):
    for suffix in ("", "At5422355R1", "At5422355R5", "At5422355R10"):
        log = Path(sys.argv[1])/f"rng{arm}{suffix}00/2851/game.log"
        worker = [s for s in log.read_text().splitlines()
                  if " p2 " in s and int(s.split()[1]) >= 5422355 and (
                      " deposit unit=33555479 " in s or (" next.death " in s and " id=33555479 " in s))]
        if arm == "home":
            assert worker[0].startswith("EE-AI 5466473 p2 next next.death unit=citizen ")
        else:
            assert worker[0].startswith("EE-AI 5654915 p2 - deposit unit=33555479 ")
            assert " res=3 " in worker[0] and " amount=15 " in worker[0]
        print(arm, suffix or "original", worker[0].split("|")[0][:96])
PY
```
