# Repeated orders during a retreat

A worker who is already running can receive another order for
the same location. In [game three](CLASSIC_GAME_3.md#who-actually-withdrew)
349 of 788 selections after the first Copper sample did this.
For 73 of the 146 citizens killed in combat in that interval, such
a repeat was the last order before the recorded contact. This
establishes the order of events. A citizen can be in the path of
the attackers before either order.

We checked both seats in the 16 controls from the
[militia comparison](CLASSIC_MILITIA.md#results-on-16-new-maps).
These [32 rows](classic_repeat_orders.csv) run from the first
Copper sample for each seat to the end of the game. They cover
1,596 accepted militia move commands, each with a known roster.
One command can include workers who were already fleeing, some
who were sent elsewhere, and some receiving their first order.

| From the first Copper sample | Game three, Classic | Low controls, both sides |
| --- | ---: | ---: |
| Worker selections in militia retreats | 788 | 25,369 |
| Immediately preceding order was a retreat within 12 s | 527 | 13,896 |
| Of those, same destination | 349 | 8,280 |
| Of those, changed destination | 178 | 5,616 |
| On-map combat deaths | 146 | 1,951 |
| Last command before contact was a militia retreat | 118 | 1,038 |
| Of those, a repeat to the same location | 73 | 463 |
| Last command before death was a militia retreat | 136 | 1,352 |
| Of those, a repeat to the same location | 77 | 681 |

On 485 in the second seat the busiest five minutes included
1,483 repeats to the same destination. That is a count of worker
selections, including the same people again. On 491 in the first
seat, 1,026 selections redirected workers, more than the 833
that repeated the destination.

## Reading a playtest

Use `python3 -I tools/classic_ai/worker_orders.py ~/game-3.log --player 2 --evacuations --per-death`.
The command reads the entire log. In `evacuations` check the order
receipt and its `workers` list. The [reader](../tools/classic_ai/worker_orders.py)
checks the admitted group count, first worker and selection checksum.
An order without a known roster or an accepted receipt has no list.
An intervening militia move with a missing roster breaks the chain.

* `same_destination` and `redirected` look at the preceding accepted
  command for each selected worker. It must be a withdrawal, including
  a danger or tower recall, no more than 12 seconds earlier.
  A gather order in between breaks the chain even if the worker
  never delivered anything. The broader `--interruptions` repeat
  count permits intervening work.
* `same_before_contact` and `same_before_death` restrict the
  respective casualty links to those repeated orders. They require
  the victim ID. They can refer to the same death.
* The target is the tile requested in the move receipt. A group
  move can give each worker a different individual goal. The
  receipt alone cannot tell us who was still following that goal.

## Orders back to the original destination

In `turnbacks` the same worker has three consecutive accepted
withdrawals to A, B, then A, with no more than 12 seconds between
each pair. A and B must differ. The third is a militia order. Use
`first_ms`, `via_ms`, `via_x` and `via_y` with the final order's
timestamp and coordinates. The intermediate move might come from
a danger or tower recall.

There were 34 such sequences from Copper in game three.
All alternated between the distant drop at (47,52) and home at
(52,24). The first and third orders were at most 14 seconds apart.
Two workers did this twice. Count each citizen at the first
occurrence.

| Third order | First occurrence for | Raiders | Soldiers available to militia | Contact after order | Last death within |
| --- | ---: | ---: | ---: | ---: | ---: |
| 83:14.635 | 5 | 22 | 0 | 3 | 23.450 s |
| 83:30.135 | 10 | 20 | 0 | 9 | 24.025 s |
| 84:32.385 | 7 | 36 | 1 | 6 | 21.500 s |
| 84:57.385 | 10 | 35 | 0 | 9 | 25.075 s |

All 32 died while moving. All 32 kills went to the player's
Phalanxes. Twenty of them appear in the [79 casualties](CLASSIC_GAME_3.md#who-actually-withdrew)
linked to the outpost as the last order before contact. Another
order could follow the third one. The first recorded contact for
four workers was earlier and one was simultaneous. The AI had
at most one available soldier in each of these four decisions.

The [militia](../data/ai/classic_lua/militia.lua) can switch between
these destinations as successive hits fall on different sides of
the twelve-tile home boundary. In the absence of a suitable tower,
it tries town after a hit outside that boundary and the farthest
completed drop after a hit inside. The playtest log lacks some hit
coordinates, so the exact reason for each switch is uncertain.

Run this against the player's log only. It keeps the deaths and
orders in memory and prints the total for each group.

```bash
python3 -I - ~/game-3.log <<'PY'
import sys
from collections import Counter
sys.path.insert(0, "tools/classic_ai")
import worker_orders as w

report = w.order_summary(w.game_log.path_lines(sys.argv[1]), 2, include_evacuations=True, per_death=True)
dead = {r["worker"]: r for r in report["casualties"]}
first, counts = set(), Counter()
for row in report["evacuations"]:
    t = row["ms"]
    if t < 2880009:
        continue
    for change in row.get("turnbacks", []):
        counts["sequences"] += 1
        worker = change["worker"]
        assert (row["x"], row["y"], change["via_x"], change["via_y"]) == (47, 52, 52, 24)
        if worker in first:
            continue
        first.add(worker)
        loss = dead[worker]
        assert loss["killer"] == "1:inf04_phalanx:s" and loss["now"] == "move"
        assert 0 <= loss["ms"] - t <= 25075 and t - change["first_ms"] <= 14000
        counts[t] += 1
        counts["later_contact"] += loss["contact_ms"] > t
print(len(first), counts)
PY
```

## Counting from Copper onward

Use the [16 controls](CLASSIC_SUPPLY_TESTS.md#full-validation-of-the-militia)
in `$check/bank`. The second argument is optional and only needed
to print the human game's summary. The reader discards commands
before each seat's first sample in Copper or later.

```bash
python3 -I - "$check/bank" ~/game-3.log > "$check/repeats.csv" <<'PY'
import csv, re, sys
from pathlib import Path
sys.path.insert(0, "tools/classic_ai")
from worker_orders import order_summary
import game_log


def measure(seed, seat, path):
    samples = re.compile(rf"EE-GAME (\d+) p{seat} sample epoch=(\d+) ")
    lines = iter(game_log.path_lines(path))
    first = next((int(m[1]) for line in lines if (m := samples.match(line)) and int(m[2]) >= 2), None)
    report = order_summary(lines, seat, include_evacuations=True)
    rows = [r for r in report["evacuations"] if r["result"] == "ok"]
    assert all(r["identified"] for r in rows)
    peak = max((sum(r["same_destination"] for r in rows if start <= r["ms"] < start + 300_000)
                for start in (q["ms"] for q in rows)), default=0)
    keys = "pulled same_destination redirected before_contact same_before_contact before_death same_before_death".split()
    return dict(seed=seed, seat=seat, copper_sample_ms=first, orders=len(rows), peak_same_5m=peak,
                combat_deaths=report["combat_deaths"], **{k: sum(r[k] for r in rows) for k in keys})

def controls(root):
    for n in range(476, 492):
        for seat in (1, 2):
            yield measure(n, seat, root / str(n) / "control" / "game.log")

if __name__ == "__main__":
    rows = list(controls(Path(sys.argv[1])))
    writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
    if len(sys.argv) == 3:
        print(measure(1323416794, 2, Path(sys.argv[2])), file=sys.stderr)
PY
cmp docs/classic_repeat_orders.csv "$check/repeats.csv"
```
