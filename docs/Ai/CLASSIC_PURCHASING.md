# How Classic decides what to buy

Start with [P.step](../../data/ai/classic_lua/purchasing.lua). It is the
ordered list of spending decisions for one player. Every Classic order
for a unit, structure, repair, gate, wall, technology, promotion, epoch
or improvement, and every cancellation or retirement, lives in this file.
The same policy runs by default on both seats.

[Main](../../data/ai/classic_lua/main.lua) exposes the game hooks.
[Strategy](../../data/ai/classic_lua/strategy.lua) owns the player step,
timers and first-town bootstrap. It updates the shared threat picture,
asks purchasing for a forecast, runs assignments and movement, then calls
`P.step` once. The exceptional opening without a town calls `P.first_town`
and ends the step. Movement reports facts through `D.needs(view)` or the
unfilled slots of an active formation. Only strategy imports purchasing.

## Reading the rules

| Question | Entry point in purchasing.lua |
|---|---|
| Which optional jobs can run now? | `priorities` and `P.eligible` use contact, damage, timers and resources. |
| How many workers? | `P.worker_target` and `P.wanted_citizens_now` |
| How many infantry, riders and guns? | `lines`, `P.army_limit` and `P.force_targets` |
| Who needs reinforcements? | `P.requests`, `P.reconcile` and `P.emergency` |
| In what order are they trained? | `P.train_units` calls `fund`, `standing` and `start_battery`. |
| Can we afford the order while saving? | `P.can_afford` and `P.reserve_share` |
| What should gatherers work towards? | `P.forecast`, `P.spend_income` and `P.demand` |
| What about construction and upgrades? | `P.food_and_mines`, `P.construct`, `P.walls`, `P.research` and `P.upkeep` |
| Who issues commands? | `issue` and the checked crew path `P.send_crew` |

### Baselines

* On ordinary land starts with demand-based staffing, use jobs on patches,
  farms, hunt and wood plus twelve spare workers. Add boats to both sides
  of the workforce count and respect the personality ceiling. Special
  scenarios retain their staffing rules.
* From Bronze through Industrial, cap the replacement force at a quarter
  of population capacity or 36 plus four per age after Bronze, whichever
  is smaller. Allocate up to six minutes of current production across four
  batches. A fully funded Bronze force of 36 has 24 infantry, eight riders
  and four guns. Each resource has its own budget. A missing producer
  leaves that allocation available to other classes.
* The replacement rule checks every five game seconds and can start one
  unit when there is spare room. If it buys a unit that was already
  requested, it consumes one matching unpaid order. The older, slower
  personality rule `P.keep_standing_army` can still ask for a favourite
  unit every 30 seconds. It limits the pipeline relative to workers.
  That second rule is a separate balance question.

### Additional requests

Dispatch assigns free troops first. A slot records one missing unit.
A home alert pauses unpaid offensive slots. Damage from enemy artillery
can trigger an immediate reinforcement at a nearby idle producer.
Count accepted training, including that response, before opening new
orders. Match ordinary pending supply once, then cover defense, missing
siege equipment and the remaining raid slots in that order. A disbanded
column gives up its unpaid requests. Paid trainees remain available.

For example, a floor of 24 with 20 in the field leaves four places.
Two columns missing three and five of that class need eight in total
after free assignments. Two paid trainees leave **six** to buy. A single
payment can cover both a baseline deficiency and a formation slot.

`P.train_units` funds workers, defense, immediate standing replacements,
the first battery, siege, other orders and raid reinforcements. A blocked
purchase yields to later ones. An iron shortage can leave a gun affordable.
Tower range is checked before ordinary training. Buildings, research and
maintenance use the remaining resources. Scouting, shipping, missile
defense and improvements have explicit positions in `P.step`. Requests
added after a funding pass wait for the next one.

This is an ordered policy. The order matters across categories. Placement,
formation composition, target selection, routes and local combat still
have their own helpers. They supply candidates and execute movement.
Add new spending decisions to purchasing, including their priority,
eligibility, quantity and expiry.

## State and diagnostics

`issue` reads the live balance after accepted commands. An estimate
cannot debit it. `rm.needs` is a signed demand signal. It increases
when requests arrive and decreases with income or withdrawn orders.
A negative value is possible. The simulator owns paid queues.

The player retains requests and cooldowns over a save. Old unlabelled
army orders are reconciled once, before a slot can disappear. The
per-step needs, budget observations and reasons for deferral are transient.
Epoch changes can put waiting citizens behind the advance. Check how
many actually left the queue before restoring them, including when
the queue also contained a scout or technology.

Search the game log for `classic_lua purchases`. At roughly 30-second
intervals it records the following fields.

* `pending` counts unpaid **units** in ordinary, defense, siege and raid order.
* `paused` counts slots withheld during a home alert.
* Named counters record accepted **commands** since the last sample.
  A crew or a batch can have multiple members. `refused` counts rejections.
* `deferred` explains the current unpaid units. A resource name means
  funds are short. `policy` covers savings and other eligibility rules.
  `hiring` protects replacements. `promotion` holds the town queue.
  `producer` includes a failed attempt. `cap` means no population room.
  `epoch` is a future order. `next` was submitted after the funding pass.

For a playtest, choose a single AI seat and a time range. The report
checks that the counts by reason account for every pending unit. The
queue averages include repeated observations of the same wait. Command
totals include the complete interval ending at each selected sample.

```sh
python3 -IB tools/classic_ai/purchasing_report.py game.log --seat 2 --from-ms 3600000
```

## Verification

Run from the repository root with Lua 5.5 and Python 3.

```sh
lua tools/classic_ai/purchasing_tests.lua
lua tools/classic_ai/epoch_request_tests.lua
python3 -IB tools/classic_ai/purchasing_tests.py
```

The Lua scenarios use the real request book and training pass. The
source checks flag new command paths outside purchasing. The
[dispatch panel](CLASSIC_DISPATCH.md#reproduce) measures actual games
against a shared opponent. Preserve the per-seat cutoffs and show both
the mean and median of paired differences.

### First four-map screen

The [initial records](results/classic_purchasing_screen.csv) compare
the dispatch release (`prior`) with a2402a92f5 (`authority`) against the
same a45d2e32fc opponent. Seats alternate by seed parity. Seeds 2932
and 2935 use high resources, 2943 and 2939 low. Every match reached
the three-hour limit. No new attacks launched during an alert.

| Candidate minus control | Mean | Median |
|---|---:|---:|
| Own land citizen combat deaths | −6 | −7 |
| Enemy land citizen combat deaths | +107.25 | +94.5 |
| Military exchange in resource cost | +9,938.75 | +9,360 |
| Own deposits | −12,769.25 | −8,435 |
| Deposit advantage | +5,557.75 | +3,547 |
| Workers | −7.5 | −2 |
| Army | +22.25 | +9.5 |
| Raids sent | +8 | +9.5 |
| Buildings lost | −15.75 | −6 |

These four maps also appear in the full panel. They indicate where to
investigate spending and economic losses. They cannot establish a win rate.
