# Fishing boats and the worker limit

**On seed 345, the second seat reached Imperial with 226 land
workers and 17 fishing boats in both games.** The old policy
ordered another 188 citizens and deleted 179 workers. The fix ordered
three and deleted none. Both towns ended with the same workforce.
See the [two records](results/classic_fishing_upgrade.csv) and the
[original investigation](CLASSIC_TERRITORY_VALIDATION.md#why-the-land-total-rose).

## What changed

When boats upgraded automatically, the army still included them
in its workforce limit of 243. Hiring counted only the fishing
class that Classic thought the dock could train. At Imperial it
was still looking for Bronze boats. This left the hiring routine
17 short even at the target. The army deleted workers to bring
the count back down. The dock could also request an obsolete class.

In `087a0d716f` [hiring](../../data/ai/classic_lua/units.lua),
[coastal demand](../../data/ai/classic_lua/econ.lua) and the
[opening](../../data/ai/classic_lua/spears.lua) count living fishing
boats across classes. [Dock orders](../../data/ai/classic_lua/tune.lua)
use the class for the current epoch, including the food reserve
exception on islands and planets. The [Lua tests](../../tools/classic_ai/pilots/spear_tests.lua)
check all 15 epochs.

| Starting epoch | Class to order | Training ID |
| --- | --- | ---: |
| Prehistoric through Copper | Stone | 2000 |
| Bronze through Renaissance | Bronze | 4005 |
| Imperial through World War I | Imperial | 8090 |
| World War II and Modern | Modern | 11090 |
| Digital through Space | Digital | 13098 |

## Following the same town through Imperial

The two games changed only seat two from `fa6260092d` to `087a0d716f`.
Both ran from Prehistoric on Low resources. Seat one ran
`80fcb09bd5`. The first 9,771 communication ticks matched.
Both reached Imperial at 138:58.874. The first different checksum
was at 139:00.071.

| Measure | Before | After |
| --- | ---: | ---: |
| Accepted citizen orders from Imperial to minute 150 | 188 | 3 |
| Surplus deletion batches | 20 | 0 |
| Land workers lost on the map over that interval | 179 | 0 |
| Of those, cutting wood | 176 | 0 |
| Off-map removals over that interval | 2 | 3 |
| Food in stock at minute 150 | 8,009 | 17,244 |
| Gathered over the whole game | 146,916 | 148,900 |
| Land losses over the whole game | 220 | 42 |
| Buildings lost over the whole game | 16 | 19 |
| Military exchange over the whole game | −1,495 | −1,780 |
| Enemy land workers at minute 150 | 24 | 62 |

The report uses the accepted increase `n` in each training queue.
An order can still be cancelled. Every surplus batch had matching
successful deletion receipts and the same number of on-map deaths
in that millisecond. Nine victims retained enemy credit from a
previous hit. The overall table keeps that attribution. The extra
off-map removal after the fix accounts for the difference between
179 deletions avoided and 178 fewer land losses. The town ended
with 9,235 more food in stock, while food collected actually fell
by 115. The enemy also retained more workers and the military
exchange worsened. This one game establishes the cause of the
churn. It cannot estimate a win rate.

## Starting in each epoch

The [30 games](results/classic_fishing_epochs.csv) use the same map and
civilizations on seed 345, High resources and a 30-minute limit.
The control ran `fa6260092d` in both seats. Only seat two changed
to `087a0d716f`. These starts check dock behavior with each
technology set already in place. They do not measure how fast a
town can reach those epochs.

In five starts the old policy had no fishing boats. The changed
seat collected 6,480 food from fishing across those starts.
Total food rose by 3,591 as other food gathering fell. Gross
collection across all resources rose by 8,121.

| Start | Boats left | Food from fishing | Gathered before | Gathered after |
| --- | ---: | ---: | ---: | ---: |
| Imperial | 9 | 1,140 | 7,687 | 8,475 |
| Industrial | 7 | 860 | 6,690 | 7,685 |
| World War I | 11 | 1,480 | 8,237 | 9,956 |
| Digital | 10 | 1,600 | 9,828 | 12,642 |
| Nano | 8 | 1,400 | 9,060 | 10,865 |
| Total | 45 | 6,480 | 41,502 | 49,623 |

All 2,112 ticks matched in each of the other ten pairs. Dark and
Space never trained a fishing boat in either run. Dark started
a dock in the last two minutes. In Space, all 31 demand reports
set the food target to zero, consistent with the rule for epoch
14 in `econ.lua`. The Space class is covered by the Lua test.
These games leave live fishing in Space unverified.

## Reproducing the reports

Follow the [software setup](CLASSIC_REPLACEMENT_TESTS.md#software-and-starting-positions)
to obtain `trial`, `scripts` and the frozen runner. Use Bash in the
repository root, with `EE_AI_EXP=deposits,spending`. The runner and
shared data are from `48145a4dbe`. Run the reports from the current
checkout. Compare both sides with the same executable. The epoch
starts used the `584845b47a` release. The 150-minute games used
`33962617ba`. The [worker notes](CLASSIC_WORKER_TESTS.md#longer-games-and-independent-openings)
give their fingerprints.

```bash
mkdir "$trial"/{pre-fix,post-fix}
git archive fa6260092d data/ai/classic_lua | tar -x -C "$trial/pre-fix" --strip-components=2
git archive 087a0d716f data/ai/classic_lua | tar -x -C "$trial/post-fix" --strip-components=2
base="$trial/shore/classic_lua"
tower="$trial/pre-fix/classic_lua"
fleet="$trial/post-fix/classic_lua"
```

With `exe` set to the epoch test binary, start the 15 pairs.
The runner is deliberately serial here to fit a smaller machine.

```bash
python3 -I - "$scripts" "$exe" "$trial/ages" "$tower" "$fleet" <<'PY'
from argparse import Namespace
from pathlib import Path
import sys

scripts, exe, root, tower, fleet = map(Path, sys.argv[1:])
sys.path.insert(0, str(scripts))
import local_duel as duel

args = Namespace(seed=345, seconds=1800, resources="high", civ=None,
                 opponent_civ=None, exe=exe, data="build/data-root")
for age in range(15):
    for label, candidate in (("control", None), ("fleet", fleet)):
        out = root / str(age) / label
        duel.pair.prepare(out / "scripts", candidate, candidate_engine=duel.ENGINES[1], common=tower)
        duel.simulate(args, out, out / "scripts", start_epoch=age)
PY
python3 -I tools/classic_ai/fishing_rows.py --epochs "$trial/ages" > "$trial/epochs.csv"
cmp docs/Ai/results/classic_fishing_epochs.csv "$trial/epochs.csv"
```

For the Imperial transition, set `exe` to the 150-minute test
binary. The second game can also be reused from the full
two-seat comparison.

```bash
args=(--exe "$exe" --incumbent "$base" --candidate-seat 2 --seed 345 --random-civ --seconds 9000)
python3 -I "$scripts/local_duel.py" "$trial/old-345" "${args[@]}" --candidate "$tower"
python3 -I "$scripts/local_duel.py" "$trial/new-345" "${args[@]}" --candidate "$fleet"
python3 -I tools/classic_ai/fishing_rows.py --imperial "$trial/old-345" "$trial/new-345" \
    > "$trial/upgrade.csv"
cmp docs/Ai/results/classic_fishing_upgrade.csv "$trial/upgrade.csv"
```
