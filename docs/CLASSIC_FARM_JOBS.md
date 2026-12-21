# Farm assignments after a change of job

On [the third playtest](CLASSIC_GAME_3.md#why-did-workers-keep-changing-farms)
11 citizens made 15 switches between farms exactly 20 seconds
after receiving their previous orders. That happened before the
Bronze payment. The later shortage also involved the loss of the
fisheries, raids near the fields, unfinished farms and rejected
trips to food. Fixing the first issue cannot explain the entire
collapse.

## How frequent were the switches?

I used both Classic seats in all 32 unmodified games from the
[full comparisons](CLASSIC_SUPPLY_TESTS.md#full-games) on seeds
424–455. These are control runs only, including games that ended
in Stone. The [counts per seat](classic_farm_switches.csv) cover
the whole game. The log identifies 1,446 fields in 54 seats on
31 maps. Surviving fields can be missing. A zero in the table
means nothing was identified.

* Of 2,795 accepted gather orders on known fields, 685 ended
  in a stop, 878 in a militia withdrawal and 422 in a follow-up
  recall from a danger zone.
* For 145 of the stops, the next order in the same update was
  to gather on a different known field. These involved 122
  workers in 30 seats on 24 maps. The `quick` column counts
  the 85 switches after 19.5–21.5 seconds in 25 seats on 23 maps.
  Assignment passes are ten seconds apart, rounded to the next
  update. Timing alone cannot establish what the worker carried.
* Of 400 accepted construction queue orders on farms, 49 repeated
  an earlier order on the same plot. These repeats occurred in
  14 seats on 14 maps. `worst` is the highest number of orders
  issued for any single plot that game.

Use the [reader](../tools/classic_ai/field_orders.py) on a
control or a trial. The full controls live under
`$replay/full/recover/bank` for seeds 424–439 and
`$replay/full/severe/bank` for 440–455.

```bash
python3 -I tools/classic_ai/field_orders.py "$replay/full/severe/bank/440/control/game.log" \
    --player 2 --orders
```

The keys `gathers` and `after_gather` supply order and
interruption counts. For each list of `switches`, count the
distinct `worker` values within that seat. Use `elapsed_ms` for
the time filter, inclusive. The count of repeats is the sum of
each value in `repeated_orders` less one. An empty log of farm
and repair orders contributes zero.

## Why the next job looked like wood

[Classic](../data/ai/classic_lua/econ.lua) tracks a list per
resource. The host reports the [resource a worker can still be
carrying](../crates/ee_sim/src/ai/units_host.rs) after a change
of job. For neutral resources the target's `kind` takes precedence.
A player-owned farm instead reports a building type. At the first
update a farmer carrying wood could move back to the wood list.
At the following update Classic could stop that farmer to fill
a food shortage. Commit `fe54c7cf3f` recognizes both regular
and robotic farms as food. The [two-pass test](../tools/classic_ai/home_tests.lua)
also checks neutral mine and tree targets.

We tested the explanation on 440, seat two, from a verified save
at 4,470 seconds. `crewstop` logs the rebalancer in `severe`.
`jobproof` adds the identical log to `farmcargo`, which also has
the job fix. The first 246 simulation ticks of each diagnostic
through 4,680 seconds matched the corresponding longer replay
without that log, including the game state and orders.

| Milliseconds | Worker stopped before fix | Listed as | Cargo | Actual target | Assigned wood / wanted |
| ---: | ---: | --- | --- | --- | ---: |
| 4,602,581 | 33554817 | Wood | Wood | Farm 33555057 | 93 / 15 |
| 4,612,841 | 33554708 | Wood | Wood | Farm 33555056 | 92 / 15 |
| 4,612,841 | 33554700 | Wood | Wood | Farm 33555058 | 91 / 15 |

With the correction, the first three releases at 4,602,581
targeted spruce trees 425, 425 and 423. No farmer appeared
in the diagnostic stop log. Through 5,550 seconds the number of
stops after identifiable farm gathers went from 16 to zero.
Of eight orders to reopened fields, none made a food deposit
before being interrupted. With the fix, three of four did, for
135 food. Total food rose 255 and metal rose 304. Five fewer
land workers died, two more buildings fell and the military
exchange declined by 945.

## Construction and farm safety

The economy checks both recent danger and enemy influence
before assigning gatherers or builders to fields. The separate
[building queue](../data/ai/classic_lua/build.lua) could still
select the first untouched foundation. On 440 at 4,530.761 and
4,560.515 seconds, the food check found five occupied fields,
seven complete fields excluded by enemy influence and nine
unfinished ones also excluded. None was clear or covered by
a recent hit zone. The spare counts were 82 and 83. The queue
assigned a worker to 33555225 at 4,568.723 seconds. The count
could have changed in those eight seconds. The queue code had
no such test at the point of selection.

Several rules were compared against `severe` on short replays.
The changes below are totals at the same cutoff in each window.
`plotguard` and `plotpause` include 397, 401 and 440. The
other two rows are just 440.

| Policy | Land deaths | Military deaths | Buildings lost | Food | Metal | Military exchange | Net advantage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `plotguard` | −9 | −35 | +21 | −374 | +563 | +855 | +1,543 |
| `plotpause` | +1 | +2 | −8 | +284 | +631 | −565 | +730 |
| `plotretry` | −13 | 0 | +9 | +480 | +822 | −235 | +2,294 |
| `shortguard` | −13 | +1 | +15 | +863 | +387 | −625 | +4,500 |

* `plotguard` checks the same field status as the economy in
  regular land economies from Copper through the food epochs.
  It cost 1,833 food on 397 alone.
* `plotpause` gives an untouched one-hit-point plot up to
  90 seconds after its queue order. It skips that plot and its
  neighbors within squared distance 32. On 401 ten more land
  workers died.
* `plotretry` waits for a second order within a minute to the
  same untouched plot over 18 tiles from town before skipping
  the cluster for up to two minutes.
* `shortguard` limits the shared status check to the
  four-to-one food recovery interval. `safecargo` combines it
  with the job correction.
