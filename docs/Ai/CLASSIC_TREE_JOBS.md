# Which deaths should warn the next woodcutter?

**Enabled in Classic.** When a citizen takes a new job at a building,
Classic stops treating their next combat death as a warning about the
last tree they visited. An attack already in progress still counts.
This fixes which trip gets the blame. Workers still need protection
on the way to a repair.

In [game five](CLASSIC_GAME_5.md) five of 82 warnings came from
workers ordered to repair before first contact. Three were trying to
finish the same university. None reached it. The last tree they had
been sent to stayed on the danger list.

## How to tell two fights apart

[Classic](../../data/ai/classic_lua/resource.lua) tracks an accepted
wood order through the walk. Two combat deaths for the same tree in
90 seconds make Classic look for alternatives for two minutes. A
gather order for another resource replaces the old trip. A new order
for the same tree during the walk keeps any hit already recorded.

The building, wall, repair and garrison callers now use the same order
receipt. On rejection the old trip stays. If the game accepts part
of the crew, it gives only a count, so Classic cannot identify the
workers who switched. On full acceptance Classic retires each trip,
except for a worker who has already taken damage. A gap over 30
seconds between hits ends that exception. The [event handler](../../data/ai/classic_lua/militia.lua)
uses the same gap as the [citizen death trace](../../crates/ee_sim/src/ai/next_game.rs).
The original 90 second limit still applies. Garrison always clears
the trip on full acceptance because town promotion can remove the
citizens.

That exception matters. In one replay a frigate hit a citizen en
route to a tree. The citizen then got a building job and died 2.7
seconds later. Simply clearing the record on every accepted job hid
a real warning.

## Check against recorded games

The [order audit](../../tools/classic_ai/pilots/recovery/wood_assignments.py)
joins the warning to the worker, tree and gather time, and reports the
first accepted single-worker building order after that gather. It
reads the lead-in even when the report starts late. A missing hit
time or a same-tick order cannot establish that the new job came
first. A multi-worker command is outside this log count.

On 16 Low maps (2760–2775) and the High map from game five, the
selected players reported 306 losses. In 22 cases the worker had
a later accepted job, 12 in construction and 10 in repair. In 14
of those 22 the job preceded the recorded attack. This sample counts
reports, including first losses that had no immediate effect.

## What changed when we replayed the orders?

Five of the [eight paired games](results/classic_tree_jobs.csv)
had identical simulation ticks and identical logs outside the
selected player's cutter reports. This includes 2768 where eight
reports disappeared. A longbow hit a worker, the gather order for
the same tree was refreshed, and a building order followed. Keeping
the hit across that refresh preserved the warning. The shooter can
be out of sight when damage arrives. Conversely, a hit on a trip to
a different tree does not transfer to a new assignment.

In the other three games, the first changed order was a gather by
the same worker to a different tree. All eight finished with **zero**
reports of a new single-worker building job before first contact.
The later balance of the game varied.

| Start and player | Old → new tree | Change in own worker combat deaths | Change in deposits | Change in military exchange |
| --- | ---: | ---: | ---: | ---: |
| Low 2767 P2 | 371 → 431 | +15 | −7,812 | +2,060 |
| High 336257649 P2 | 245 → 457 | +29 | +607 | +3,550 |
| Low 2767 P2, experimental archer order in both arms | 349 → 415 | −2 | +154 | −1,030 |

The games were selected to exercise the correction. Seven pairs
use the [escort study's](CLASSIC_RAID_REINFORCEMENTS.md) simulator,
scripts at `df1f25e161` and 150-minute limit. The extra 200-minute
case uses the scripts at `51c995230d` with the same experimental
purchase rule on both sides of the comparison. Each pair changes
only one player's crew tracking. The High map uses two Classic
players. Its outcome does not replay the human's orders.

The table records the first omitted report and first changed order.
`after_orders` counts old reports with a later accepted job and
`before_hit` counts the subset where the job came before the hit.
`active` counts those later jobs whose old report had a live
avoidance deadline. `retained` and `stale` repeat the first two
counts in the corrected game. The two games can produce entirely
different losses after the first changed order. For example the
High player ultimately issued 54 warnings, up from 35.

Three additional games used the entire updated Classic script on
both seats (2768, 2774 and High). The selected players recorded 97,
one and seven warnings. The only later building job was the worker
hit by the longbow before the switch.

## Inspect another game

Use a complete game log with order receipts. Seat numbers start at 1.
Rows include tree reports and deaths where the citizen was cutting
wood at first contact. Moving to a tree can be dangerous too.

```bash
p=tools/classic_ai/pilots/recovery
python3 -IB "$p/wood_assignments.py" "$game" --seat 2 > trips.csv
python3 -IB - trips.csv <<'PY'
import csv, sys
from collections import Counter
with open(sys.argv[1]) as f:
    warnings = [r for r in csv.DictReader(f) if r["warning_ms"]]
print(len(warnings), Counter(r["doing"] for r in warnings))
print(Counter(r["job"] for r in warnings if r["before_hit"] == "1"))
PY
```

The [Lua tests](../../tools/classic_ai/crew_order_tests.lua) also
exercise the Nomad opening, partial acceptance, the two time limits,
another gather and a town promotion. The paired games start in
Prehistoric and do not exercise the Nomad path.
