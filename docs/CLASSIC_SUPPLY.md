# Classic supply after a raid

Use [the third playtest](CLASSIC_GAME_3.md#why-there-were-79-woodcutters)
as a diagnostic example. At 80 minutes the plan left 70 of 97
gatherers outside its targets. The fallback keeps putting people
on wood when it cannot find mines. There were four staffed fields,
five more complete and five unfinished. No fields passed the
vacancy check. That older log cannot tell us which of the empty
fields had just been hit or had an enemy in the surrounding area.

## Reading a playtest

```bash
python3 -I tools/classic_ai/supply.py ~/game-3.log --player 2 \
    --from-ms 4200000 --through-ms 5100000 > /tmp/classic-food.csv
python3 -I tools/classic_ai/supply.py ~/game.log --player 2 --mines > /tmp/classic-mines.csv
```

Use the second command on a new playtest. The reader accepts a
plain game log. The first table groups observations
by 30-second intervals, using the last of each kind and keeping
its own timestamp. It includes only intervals with a game sample.
Missing values stay blank. Orders accepted between samples can
change the counts.

* `gather_*` and `stock_*` are observed work and stock. `got_*`
  records the sample's deliveries. `want_*` are the economy
  manager's targets. `unallocated` is the pool less those targets.
  These citizens can be working. A worker on a fallback job can
  account for some of the difference.
* `vacant` counts at most eight fields at demand calculation.
  `granary` gives the first gate on the extra Granary request.
  `none` means that check was inapplicable. `vacancies`,
  `labor`, `capacity`, `queued`, `building`, `cooldown` and
  `unfinished` distinguish the reasons for waiting. `request`
  means a request reached the queueing code. Check the subsequent
  build orders for an actual site.
* `supply.fields` counts the end-of-step field checks, using the
  civilization's farm type. Among complete fields, first count
  gather orders (`staffed`), then the recent hit area (`recent`),
  then enemy influence (`enemy`). `free` is the rest. Among
  incomplete fields, `open`, `hit` and `unsafe` correspond to
  the three outcomes after the staffing check. An order can still
  require a walk past a tower. `spare` recalculates the difference
  between the current lists and the most recent targets.
* `supply.mines` reports each resource separately. `assigned`
  counts the jobs on the manager's list. `workers` counts gather
  orders on that patch. Travel and returns from an evacuation
  can make them differ. `origin` is the town, so a route is a
  reference for potential replacements. Check `tower.skip` for a
  particular trip. Each resource shows up to eight patches in
  resource center order. `omitted` counts further known sites.

| Patch status | Meaning |
| --- | --- |
| `empty`, `inactive`, `full` | Depleted, center outside active area, or worker limit reached |
| `tower`, `warning`, `crossing` | In tower range, specifically warned patch, or straight trip intersects tower fire |
| `recent`, `enemy` | In the recent hit area or under enemy influence |
| `disconnected` | No land connection from town |
| `open` | This check found no exclusion. Demand, individual routes, order of centers and available labor still matter |

Only the first applicable reason is shown. New snapshots run
from Copper through epoch 13 in standard play, with a known town.
They can stop early when the decision budget is tight. Probing a
route does not consume the normal tower warning for the step.

## Checking the trace

On map 345 at 5,580.872 seconds, 12 of 26 complete fields were
staffed, two more were in the recent hit area and 12 failed the
enemy check. All nine incomplete plots failed the enemy check.
On 353, the tower at `(45,50)` warned about gold 222 at
3,912.299 seconds. At 3,930.686 the town at `(79,69)` wanted
12 gold gatherers, had four assigned and showed zero at that
patch. By 3,960.309 it showed one there, with the same warning.
A warning blocks a new trip and can coexist with existing miners.

Adding the trace to three verified replays matched every tick and
every previous game and AI event after excluding profiling, the new
lines and the added `granary` field. The controls use the same
saved positions and the same opponent for each comparison.

| Seed and seat | Interval in seconds | Ticks | Existing events | Field checks | Mine lines |
| --- | --- | ---: | ---: | ---: | ---: |
| 345 first | 5550–6150 | 702 | 6,237 | 20 | 40 |
| 353 second | 3810–4410 | 704 | 6,541 | 19 | 38 |
| 1627443 second | 7140–7830 | 807 | 13,577 | 24 | 48 |

```bash
lua5.5 tools/classic_ai/supply_tests.lua
python3 -I tools/classic_ai/supply_tests.py
```
