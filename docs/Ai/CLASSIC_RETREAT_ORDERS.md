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
These [32 rows](results/classic_repeat_orders.csv) run from the first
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
receipt and its `workers` list. The [reader](../../tools/classic_ai/worker_orders.py)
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

The [militia](../../data/ai/classic_lua/militia.lua) can switch between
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
cmp docs/Ai/results/classic_repeat_orders.csv "$check/repeats.csv"
```

## Letting a worker finish a move

The [short tests](CLASSIC_SUPPLY_TESTS.md#repeating-and-reversing-a-retreat)
start from ten saved positions on seven maps. They concentrate on
heavy withdrawals, so the results describe what can happen in
a raid. They do not estimate how often a change would help across
random games. Two positions on the High map include the same raid.
Both are AI rematches. The player's orders are unavailable for
replay.

Each policy acts only in Copper or later, outside Deathmatch. A
worker must still be moving with an individual goal and have a
retreat recorded less than 12 seconds ago. Keeping the worker
out of the new order leaves the original timer running. It also
changes the size of the new formation, which can affect *other*
workers' individual goals.

| Pilot | When to skip the new move |
| --- | --- |
| `watchmove` | Never. Count moving workers and compare their goals. |
| `samemove` | The individual goal is the requested tile. |
| `nearmove` | The individual goal is within two tiles of the requested tile. |
| `issuedmove` | The last confirmed group order requested this tile, regardless of individual goal. |
| `holdcourse` | Moving away from the raiders, with the new direction pointing toward them. |
| `holdturn` | Moving away from the raiders, with the new direction pointing opposite the current heading. |

The last two require at least four tiles left to travel, more than
12 tiles between the goals, and an old goal outside the economy's
danger zones. They compare directions with the average position
of the attackers the militia counted. Neither checks the path the
game will compute to a new destination.

### Following the first workers

[The reader](../../tools/classic_ai/pilots/recovery/retreats.py) compares
withdrawal records before the first change. At that decision it
checks that the control group has the expected size and the
changed roster is a strict subset. It follows the omitted IDs in
both runs. It cannot assume the same ordering or group membership
at subsequent decisions.

In the [worker results](results/classic_retreat_cohorts.csv), `first_kept`
is the size of that group. `kept` includes repeated decisions later
in the same trial. `dead_30s` and `dead` count on-map combat deaths
after the change, through 30 seconds and the common last sample
respectively. `carriers`, `delivered` and `later_selections` cover up
to five minutes, including other jobs. `later_selections` counts each
of these workers in each subsequent accepted militia withdrawal.
Rows without a changed group are omitted. The [town results](results/classic_retreat_moves.csv)
include every test, including those which left play unchanged.

### What changed in 54 short tests

The ten source runs produced 86,565 communication ticks.
All 10,665 ticks after loading matched uninterrupted play.
With logging alone, `watchmove` matched those 10,665 again.
Of 54 replay trials, 15 were unchanged throughout. The other 39
first diverged on the communication tick containing the first
omission or the next tick. We checked 55,708 trial ticks in all.

The two High starts first change the same group at 6,081.161
seconds. All 105 overlapping ticks matched for each of the four
policies tested in both windows, accounting for the input counter
on load. Keep only the longer follow-up starting at 6,030 seconds
for the next two tables. The early and late Low windows on 486
and 491 are separate interventions. Both start from the control
history, even if a change in the early window could have prevented
the later situation.

| Policy | Changed windows | Workers followed | Dead at 30 s | Dead by cutoff | Delivered at least once | Resources delivered | Later selections |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `samemove` | 6 | 6 | 1 → 0 | 5 → 1 | 2 → 3 | 45 → 45 | 48 → 37 |
| `nearmove` | 9 | 73 | 13 → 15 | 43 → 36 | 19 → 25 | 405 → 510 | 641 → 337 |
| `issuedmove` | 9 | 122 | 25 → 20 | 74 → 65 | 38 → 39 | 765 → 720 | 986 → 511 |
| `holdcourse` | 6 | 38 | 3 → 3 | 7 → 4 | 4 → 15 | 60 → 270 | 496 → 90 |
| `holdturn` | 6 | 62 | 15 → 11 | 21 → 19 | 15 → 9 | 240 → 150 | 457 → 274 |

Here are changes to the entire tested seat relative to its own
control. The last two pilots ran in seven windows, excluding the
two older Low saves. Army strength is the sum of HP times attack
remaining. Military exchange counts the cost lost by the opponent
minus the cost lost by Classic.

| Pilot | Land lost | Boats lost | Military lost | Buildings lost | Food | Gathered | Military exchange | Army strength |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `samemove` | −59 | +11 | −4 | −21 | +72 | +1,308 | +2,415 | +76,031 |
| `nearmove` | −102 | +4 | +2 | −55 | +2,102 | +7,123 | +3,750 | −82,412 |
| `issuedmove` | −50 | +23 | +4 | −52 | +588 | +2,990 | +5,910 | −5,785 |
| `holdcourse` | −62 | −1 | +7 | −15 | +2,154 | +1,997 | +475 | −30,093 |
| `holdturn` | −39 | −10 | −5 | +23 | +125 | −2,087 | +1,235 | −71,780 |

On 485, `holdcourse` kept 23 of 52 workers moving away from a
raid. Their next five minutes included 66 further selections
instead of 419 and 11 workers delivered 195 resources instead of
one worker delivering 15. Deaths by the end fell from three to zero.
This one group accounts for most of the increase in carriers.
On the same map `nearmove` cut total land losses by 12 but deaths
among its first 16 workers rose from five to nine.

On 491, `nearmove` cut land losses by 48 in the first window.
We [continued that intervention](CLASSIC_SUPPLY_TESTS.md#repeating-and-reversing-a-retreat)
from 6,000 through 7,980 seconds. Each trial and the control
reproduced its first 1,087 ticks. Classic ended with 21 land
workers instead of zero and had gathered 13,500 resources instead
of 10,529. `issuedmove` left 14 and gathered 16,096. None had an
army left or reached Bronze. Starting `nearmove` only at 7,170
seconds saved just one worker.

### Fresh starts on four Low maps

**Keep the current orders.** We tested `nearmove` and `holdcourse`
on seeds 492–495 from Prehistoric through 110 minutes, first
changing only seat one and then only seat two. The [town results](results/classic_retreat_openings.csv)
share the same cutoff across all five games on a map. These
[20 games](CLASSIC_SUPPLY_TESTS.md#starting-the-retreat-tests-from-prehistoric)
produced 135,515 ticks. Ten of 16 comparisons were identical, five
per policy. All six differences began when the policy first kept
a worker moving. Each policy and the control have one win, one
loss and six time limits from the tested seats' perspectives.
The win and loss are the two sides of 495, which ended before
either rule took effect. Six seats reached Bronze under each
policy.

| Change across the eight tested seats | `nearmove` | `holdcourse` |
| --- | ---: | ---: |
| Land citizen losses | +119 | +17 |
| Boat losses | −12 | −13 |
| Military losses | −57 | +51 |
| Building losses | +21 | +8 |
| Food | −6,746 | −304 |
| Gold and iron | −991 | −1,494 |
| Total collection | −28,727 | −7,535 |
| Enemy collection | +5,281 | −13,460 |
| Military exchange | +2,280 | −2,085 |
| Net production advantage | −37,578 | +3,940 |
| Army strength remaining | +217,851 | +164,434 |

On 494 in the second seat `nearmove` reached Bronze almost
20 minutes earlier. On 493 in the second seat it cost 122 extra
land citizens and 21,209 resources. The [first two affected
workers](results/classic_retreat_groups.csv) on 493 delivered 30 instead
of zero in the next five minutes, and one survived instead of
neither. The difference in town losses came later. After minute
70, on-map combat deaths rose from 23 to 139. Of the 139, 105
were moving when they died. Simple Bowmen, Composite Bows and
Chariot Archers accounted for 113 kills. The first change at
56:11.415 preceded many other changes to both armies.

`holdcourse` kept 16 people moving across its first affected
groups. Deaths in those groups rose from two to three. Four
delivered 60 resources, down from ten delivering 150. On the
first side of 493 it cut land losses by 14 and the opponent's
collection by 14,923. In the other seat on that map it cost 28
more land citizens, 26 military units and 5,926 resources. Neither
policy showed enough consistency to justify a larger test.
