# Classic supply after a raid

Use [the third playtest](CLASSIC_GAME_3.md#why-there-were-79-woodcutters)
as a diagnostic example. At 80 minutes the plan left 70 of 97
gatherers outside its targets. The fallback keeps putting people
on wood when it cannot find mines. There were four staffed fields,
five more complete and five unfinished. No fields passed the
vacancy check. Four empty plots [lay in a confirmed danger
zone](CLASSIC_GAME_3.md#which-farms-were-unsafe). The fifth
was near a catapult. The older log lacks the per-plot decision.

## Default after the comparisons

Keep the [farm job correction](CLASSIC_FARM_JOBS.md#why-the-next-job-looked-like-wood)
and [local mining exception](#return-to-a-home-mine). Keep both
ordinary field safety checks. The alternative wood lists, changes
to the construction queue and alternative Granary locations remain
experiments. The [full comparison](#fresh-validation-on-456471)
reduced citizen losses and interruptions. It also showed weaker
armies at the cutoff on some maps.

The [worker recall checks](CLASSIC_RECALLS.md) separate the
worker's starting position from the safety of the job itself.
Use the [order reader](CLASSIC_WORKER_TESTS.md#reading-a-playtest)
to see individual withdrawals within three seconds of an
accepted gather order.
If the last miner leaves during Copper, the
[reserve reader](CLASSIC_RESERVES.md#reading-a-human-playtest)
can show which purchases followed and how much of the Bronze
savings they used.

## Reading a playtest

```bash
python3 -I tools/classic_ai/supply.py ~/game-3.log --player 2 \
    --from-ms 4200000 --through-ms 5100000 > /tmp/classic-food.csv
python3 -I tools/classic_ai/supply.py ~/game.log --player 2 --mines > /tmp/classic-mines.csv
python3 -I tools/classic_ai/supply.py ~/game.log --player 2 --plots > /tmp/classic-plots.csv
```

Use the last two commands on a new playtest. The reader accepts a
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
* `supply.plots` gives the **actual vacancy decision** when
  calculating demand. The third command lists the ID, location and
  first applicable result for up to eight unstaffed, finished
  fields. `recent` means a militia danger zone, `enemy` an armed
  enemy nearby and `free` an available plot. Classic stops looking
  once it has found eight free fields. `partial=1` indicates it
  stopped early. `omitted` counts additional empty plots **examined**
  but left out to fit the log. The search runs whether or not
  these details are recorded. Expect this line on a logged demand
  pass only if the AI checked at least one empty, completed field.
  A free field may still be inaccessible to a particular worker.

* `supply.fields` counts the end-of-step field checks, using the
  civilization's farm type. Among complete fields, first count
  gather orders (`staffed`), then the recent hit area (`recent`),
  then enemy influence (`enemy`). `free` is the rest. Among
  incomplete fields, `open`, `hit` and `unsafe` correspond to
  the three outcomes after the staffing check. An order can still
  require a walk past a tower. `spare` recalculates the difference
  between the current lists and the most recent targets.
* `supply.mines` reports each resource separately. `assigned`
  counts the jobs on the manager's list. `orders` totals gather
  orders on all known patches of this resource, including omitted
  patches. `workers` counts orders on just the named patch. These
  can include travel and waiting. An interrupted miner can stay
  on the list while idle. For older logs the reader sums complete
  site lists and leaves truncated totals blank. `origin` is the town, so a route is a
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

### Why did a town with food leave jobs open?

Use the first command above on a recent Classic game. Look for
`labor.train` once a minute from Copper in Standard land games
using the job target. The [supply reader](../../tools/classic_ai/supply.py)
joins it to the census in the same 30-second interval. A blank cell
means the game supplied no value in that interval. Older logs can
still provide jobs, demand and collection.

* Compare `jobs_land_target` with `citizens - boats` at the census
  plus `train_training`. That last number includes active and queued
  paid land citizens at the decision, just before the new payments.
  The target normally includes twelve places for work such as repairs.
  A smaller gap can be entirely within this allowance.
* `train_sites` counts completed buildings in the citizen's producer
  list. `train_free` is the number with neither active production nor
  a queue. An empty queue says nothing about danger outside the exit.
  `train_room` is remaining population room after paid production.
* `train_food` is the balance at the worker payment step. Earlier
  orders on the same update can change it. Compare it with
  `train_price`, the quoted food price for a citizen.
  `train_enabled` records whether ordinary hiring is enabled and
  `train_alert` the local defense alert. Existing requests and
  recovery orders can still be paid with ordinary hiring disabled.
* `train_pending` counts unpaid ordinary citizen requests before
  trimming. `train_due` counts citizen places offered for payment
  after updating demand. `train_paid` counts new purchases in that
  pass. `train_why` is the first recorded reason for deferring a
  place, including a partial batch. With no offer there may be no
  reason to report. A sampled zero cannot rule out purchases
  elsewhere in the minute. Use `cp spend` for spending totals.

The [worker handoff study](CLASSIC_JOB_HANDOFF.md) gives examples
of these checks and compares the same starts with logging off and on.

### Did a new Granary open usable fields?

```bash
python3 -I tools/classic_ai/supply.py ~/game.log --player 2 --granaries
```

This view isolates plantings that can be tied to a single
field census. It requires consecutive checks no more than
31 seconds apart, no old unfinished plots, one positive planting,
and exactly that many plots still unfinished at the next check.
It excludes cases where a field may have been completed or lost
first. The result therefore favors slower construction. Treat it
as evidence about specific sites. Use `--plots` to check the
later decision on **finished** fields.

On 462 in seat one, the census at 3,000.610 seconds had no
unfinished fields. At 3,007.534 a Granary at (69,54) planted
eight. At 3,030.234 all eight were unfinished and near an
armed enemy. In the `farplot` replay the Granary at (59,43)
planted eight. Five passed at the first check. In `settledplot`
all six positions near an existing drop site were clear at the site
decision but blocked at the first check. The two observations
answer different questions.

### Did anyone deliver food to it?

```bash
python3 -I tools/classic_ai/supply.py ~/game.log --player 2 --stores
```

The [build receipt](../../crates/ee_sim/src/ai/units_bind.rs)
identifies the new Granary. The reader requires a planting at
the selected location within one second of an accepted order.
In a benchmark with `EE_AI_EXP=deposits,spending`, the
[delivery log](../../crates/ee_sim/src/units/searches/uu_ffi/mod.rs) identifies
the receiving building and credited amount. The carrier can come
from a different patch. A Granary with zero deliveries can still
have fields that workers deliver to a nearby Town Center.
In a regular human game the reader leaves delivery columns blank
when there are no deposit events. It leaves `food_5m` blank for
sites with less than five minutes of observation.

On 462 the three placements were ordered at 3,006.739 seconds.
The order returned ID 16777691 in each game. Through 3,810 seconds
the original site received no food. The outer site received 495
in 33 loads from five workers. The site by a drop-off received
1,170 in 78 loads from 15 workers. Only 90 and 135 respectively
arrived in the first five minutes. Read these counts alongside
the whole economy to account for displaced work.

### Did a raid close this site?

Use a sample time in milliseconds and repeat `--site X Y` for
the tiles of interest. Omit the sites to inspect farms whose
positions can be reconstructed from later loss reports.

```bash
python3 -I tools/classic_ai/field_orders.py ~/game.log --player 2 \
    --at-ms 5032410 --site 61 28 --site 67 28 --site 66 23
```

New logs include `militia.zone` at creation, including a ship
hit without a militia call and targeted decisions that leave
everyone at work. The center excludes new jobs within ten tiles.
`flee` gives the separate follow-up recall radius, four or
eight tiles. `source` distinguishes a militia decision, the
separate small-raid response and a naval hit. The reader keeps
the widest recall if zones coincide at the same instant.

The report looks back 30 seconds. A warning can last until the
next cleanup. Hits alone do not prove a warning, and the absence
of a warning does not rule out other reasons to refuse a job.
[Older logs](CLASSIC_GAME_3.md#where-the-miners-went) can lack
the center, especially for small withdrawals.

## Counting shortages

```bash
python3 -I tools/classic_ai/supply.py ~/game-3.log --player 2 \
    --from-ms 4464180 --through-ms 5211010 --summary
```

The summary considers Copper through epoch 13 with at least
one land citizen. `food_under_50` and `no_food_jobs` are separate
counts. `gold_gap` and `iron_gap` require both stock below 200 and
zero workers gathering that resource. `wood_heavy` requires food
below 150, wood at least 300, at least 20 wood gatherers and at
least twice as many on wood as on food. `four_to_one` counts
the subset with at least four times as many wood gatherers.
The samples report actual gathering. The AI uses its assignment
lists when making the decision. These can differ while workers
are moving. A new epoch or an expensive order can also empty the
store.

Of those intervals, `wood_heavy_fields` have a field report.
`empty_fields` counts intervals with any completed field unstaffed
and `waiting_fields` those with four or more unfinished. Of the
`wood_heavy_plans` with a demand report, `spare_ten` have ten
or more workers outside the plan. The conditional counts stay
blank when their denominator is zero. Compare the same duration
and sample boundaries for both policies.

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

On 462 in the first seat, at 2,884.159 seconds, only plot
16777651 at (79,50) came up for consideration. It was near
an armed enemy. At 2,914.804 the same plot was still excluded,
but 16777652 at (81,50) was free. Demand reported one vacancy.
The log can now distinguish two fields of the same Granary.
Adding `supply.plots` to `homejobs` left all 1,092 ticks identical
from the save at 2,880 seconds through 3,810. The 1,163 ticks of
a Stone control on 461 from 2,460 through 3,450 matched too.

## Return to a home mine

A warning normally stops *every* new assignment to a mine for ten
minutes, including one from the far side of town. From Copper in
standard play, an iron or gold trip can now pass **that warning**
when all three distances from worker to town, town to patch and
worker to patch are at most 12 tiles. Both the worker and the town
must have a land connection to the patch. The tower that issued
the warning must be more than 18 tiles plus its danger radius from
town. This leaves a six-tile buffer outside the home area.

The usual range and crossing tests still apply to every tower.
Keep the warning for subsequent long trips, probes without a
specific worker, and stone. Keep the normal room, recent hit and
enemy checks. `tower.local` identifies an accepted worker, patch,
metal and warning tower. `tower.skip` identifies a rejected trip.
A connection and distance check cannot guarantee the actual path
a worker will take.

The [route tests](../../tools/classic_ai/tower_tests.lua) include all
three [game three departures](CLASSIC_GAME_3.md#a-distant-tower-stopped-local-mining)
from around `(52,24)` to `(61,28)`. They pass with the warning from
`(58,53)` and fail with an additional crossing, recent hit, enemy
influence, missing connection or full patch. The [long detour on
seed 30](../../tools/classic_ai/raids/fix_tests.lua) still blocks.

In a ten-minute pressure test from 3,810 seconds on 353, second
seat, collection rose by 1,335, including 213 gold and 192 iron.
Land deaths fell from 31 to 13 and military exchange worsened
by 460. Of 18 assignments to the two warned gold patches, 12 had
a gold delivery before the next identified command or test limit.
They delivered 255 gold in those intervals with no recorded hits.
Deposits belong to a worker and resource type. A worker may already
have been carrying some metal.

The final logging variant matched all 704 pilot ticks. In the other
four pressure windows on 346, 360, 388 and 401 the local exception
did not change results. The single gain is evidence that this can
help, with too few examples for a reliable average.

## Trace one return to work

```bash
python3 -I tools/classic_ai/worker_orders.py ~/game.log --player 2 --returns
```

The `returns` array includes `tower.local` orders and the
`food.return` orders in the farm experiments. A record requires a matching accepted gather order from
the same worker to the same target at that time. It ends at the
next identified accepted order, recorded death or last AI event.
A retreat can be labeled by the message immediately before or after
its receipt. The count of hits covers just that interval.

A benchmark with `EE_AI_EXP=deposits,spending` can credit
deposits by worker and resource. The program reports `null`
for these amounts if no deposit events were logged for that
player. The game samples still give the total deliveries by
resource. The first delivery can include cargo from an earlier
job and some orders will remain open at the end of the log.

The `--supply` option of [territory_rows.py](../../tools/classic_ai/territory_rows.py)
adds the [shortage counts](#counting-shortages) and two sets of
return counts to each paired row. `field_returns` counts accepted
farm orders marked `food.return`. `mine_returns` counts local
exceptions marked `tower.local`. A zero in an older log without
these markers says nothing about ordinary job changes. The
`_delivered` suffix counts assignments with at least one load,
`_credited` totals delivered units, `_hit` counts assignments
with at least one hit and `_recalled` counts withdrawals. All
use the common cutoff. If there are returns without any deposit
trace, the delivery columns are blank. Costs, army strength and
enemy income remain separate measures.

### Which miners switched to wood?

```bash
python3 -I tools/classic_ai/worker_orders.py "$game/game.log" --player 2 --transfers
```

On benchmarks with deposits enabled, `mine_to_wood` lists
accepted gather orders on a metal patch, followed by a stop
and a new gather order on a tree in the same update. The two
gather orders can be far apart. `wanted` is the latest reported
target for that metal. `f`, `w`, `g` and `i` give the stock of
food, wood, gold and iron at the second order.

In new playtests `mine_wood_demand` and `mine_fallbacks` also
work without deposit events. They trace a worker gathering on a
known gold or iron target whom Classic stops and assigns to wood
in the same update. `crew.demand` fills a wood job the economy
asked for. `crew.fallback` uses the later pass that tries to place
workers left without jobs. The reader
checks the accepted tree order and records whether a matching
stop was accepted. `crew` and `wood` are the sizes of the two
resource lists just before the stop. `want` and `wantwood` are
their current targets. `tail` gives the last wood worker's
action, or `none` when the record is missing. A builder at the
end of the wood list can keep the rebalancer from considering
any woodcutters. This is one possible explanation for the
[iron transfers in game three](CLASSIC_GAME_3.md#where-the-miners-went).
That log lacks this detail. The trace excludes ordinary idle
workers and failed tree orders.

The [unit facts](../../crates/ee_sim/src/ai/units_host.rs) can still
show the previous cargo on the way to a new resource. Skip the
first deposit after each accepted order. Classify an object ID
only if the remaining deposits attributed to that target agree.
Another worker can supply the evidence. The log can miss automatic
changes of target, or contain too few loads to identify one. Use
these counts to find cases to inspect. A switch does not establish
a loss of production. For the human playtest without deposit events,
use [the map lookup and order IDs](CLASSIC_GAME_3.md#checks-and-next-tests).

`territory_rows.py --supply` counts such changes from the first
Copper or later sample through the shared cutoff, using only
evidence available by that cutoff. `scarce_to_wood` counts the
subset with at least 300 wood and less than 200 of that metal.
Both counts stay blank when there is no deposit trace.

## Which fields reopen?

The two main checks answer different questions. A militia
withdrawal marks an area for 30 seconds. Other attacks can
also mark an area. Classic checks whole regions separately
for enemy influence. The standard Classic configuration in game
three checks live influence through fog. Its limited-vision
counterpart can use remembered mobile contacts for up to three
minutes. An archer or ship can affect several plots even if
the plots are outside its weapon range.

The default keeps both exclusions even during a severe food
shortage. The following two experiments relaxed the influence
check during ordinary food demand from Copper through epoch 13.
They excluded Deathmatch and the island economy that relies on
at least ten known fish. The stricter `severe` variant required
under 150 food, at least 300 wood, at least 20 workers on wood
and at least four times as many workers on wood as on food.
It used the same field test for the next ten seconds of assignments.
The original `recover` experiment below used twice as many. That
also triggered in a town with 40 food workers and 84 on wood.
In game three, 18 of 19 wood-heavy samples met the stricter test.

1. Retain the occupied-field and recent-hit exclusions. Keep
   ordinary safe plots eligible.
2. Recheck an otherwise excluded plot within 18 tiles of town.
   Reject it if disconnected, if an armed building is known within
   15 tiles, or if a visible armed unit is within eight tiles or
   within three tiles of its weapon range. Reject uncertain results
   on reaching the 32-contact limit, a missing unit or a tight
   instruction budget.
3. Apply the test to completed and unfinished plots. Keep the
   ordinary checks on the worker's trip. A `food.return` line
   identifies a successful gather order to a previously excluded
   field. It never clears the hit area or cancels an evacuation.

The main food target includes up to eight free completed plots.
More places can change work on other food sources because a
nearby bush with a drop site comes first. On 353, for example,
the new test found four vacancies instead of three at 4,233.221
seconds. The food target went from 38 to 39, and the second
worker joined the first at resource 229. The first logged return
to an affected field came 133 seconds later.

## Short replays

The [schedule and commands](CLASSIC_SUPPLY_TESTS.md) reproduce
the [paired results](results/classic_supply_trials.csv). All tests below
use the same start and end sample for both sides of each comparison.
Counts are changes from the appropriate control. Positive losses
are worse for the player under test. These are targeted examples,
with overlapping starts and opposing seats. Do not project their
average onto a new map.

| Farm recheck (`tend`) | Land workers lost | Military lost | Buildings lost | Food | Total gathered | Enemy gathered | Military exchange | Net advantage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 345 first | −14 | +2 | 0 | +931 | +1,294 | +25 | +40 | +2,334 |
| 394 first | −83 | +20 | −35 | +1,177 | +6,442 | +428 | −2,320 | +8,094 |
| 396 second | 0 | −7 | +11 | +1,262 | +2,686 | +130 | +1,870 | +4,326 |
| 397 second | −7 | +11 | +6 | +946 | +312 | +178 | +745 | +1,329 |
| 406 first | +2 | −6 | 0 | −105 | −345 | +30 | +1,830 | +1,255 |
| 382 second, 401 first, 406 second | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| **Eight windows** | **−102** | **+20** | **−18** | **+4,211** | **+10,389** | **+791** | **+2,165** | **+17,338** |

Of 99 orders to reopened fields, 36 had a food deposit before
the next identified command, death or end of the test. These
deliveries totaled 2,355 food. No hit on those workers was logged
during the jobs. The general danger check recalled 31 and militia
orders interrupted 24. On 394 the two workers sent back were
interrupted by a repair and a militia order without delivering.
The swing in survival there came later in the game. Excluding
394 leaves 19 fewer land losses and 3,034 more food.

The combined `recover` script reproduced all ticks on the five
changed farm windows. We also tried it on the gold-mine save 353,
where it gained 181 food, 213 gold and 201 iron and saved 14 land
workers relative to that save's original control. Across these
six overlapping tests it gained 4,392 food, 1,856 metal, 11,762
total gathered and 1,165 military exchange. Land losses fell by
116, boat losses by nine and building losses by 20. Military
losses rose by 13. The combined result reuses the five examples
in the table.

### What else we tried

* `harvest` counted the old exclusions, `supplytest` prototyped
  the trace and `pantry` checked the version described above.
  `finishfields` counted up to four safe unfinished plots toward
  food capacity. It did nothing on 345. `reseed` allowed another
  Granary after three minutes if fewer than 16 plots were waiting
  and none was safe to finish. It gained 1,505 food on 391 but
  lost 184 food and 885 overall on 345. `replant` allowed the
  same request while some plots could be finished. It gave the
  same result on 345.
* `tendall` dropped the wood-to-food worker ratio and `garden`
  also widened the home area and used a six-tile minimum buffer.
  They gained 1,402 and 791 food on 345. `tendbuild` counted
  incomplete plots with the broader condition. It gained 894 on
  345 and 835 on 406 but lost 1,327 food and four additional
  workers on 396.
* `shortwalk` chose a nearby idle worker. `farmwalk` also checked
  for a recent hit at the starting point and halfway along the
  trip. `freshwalk` excluded workers recalled within 30 seconds.
  They changed food on 345 by +284, +300 and −60. `farmwalk` cut
  the danger recalls from 28 to five but delivered 615 food
  during tracked assignments against 1,125 with `tend`.
* `circuit` tested the local mining exception, and `nearore`
  logged its accepted assignments. `cohort` tested a minimum
  group of 19 in the separate [mine raid study](CLASSIC_METAL_RAIDS.md).
  Its two windows matched the control for worker losses and income.

The [follow-up trials](CLASSIC_SUPPLY_PILOTS.md) cover fishing
boats, walking to bushes, holding existing mine crews, outpost
retreats and a stricter trigger for reopening fields.
The [farm study](CLASSIC_FARM_JOBS.md) follows farmers carrying
an old load and the workers sent to finish construction.

## Do smaller groups need partial retreats?

The first filter still starts at 20 nearby workers from Copper
onward. See the [individual tests and retreat route](CLASSIC_RETREAT_DESTINATIONS.md).
We retested smaller groups on 11 pressure windows, keeping the
destination check and all current behavior for groups of 20 or
more. Compare with `core` in the replay table. Five windows
start from the same High map, two of those overlapping.

| Change | Land losses | Boat losses | Military losses | Buildings lost | Food | Collection | Enemy collection | Net advantage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `rally`, six to 19 if workers at least match attackers | 0 | +6 | −13 | −12 | −482 | +1,644 | +4,325 | −2,266 |
| `ashore`, same with no visible armed ship within 18 tiles | −15 | +6 | −14 | −4 | −885 | +1,001 | +4,526 | −2,430 |

Both saved 48 workers on the last High window but cost another
14 on 344. In the High window starting at 6,900 seconds the
first cost 44 lives and the second 20. These trades do not
support lowering the cutoff generally. The standard rules for
larger groups stay in place.

The initial three-window screen also tested `pocket` for any
group, `small` starting at six, `twice` allowing up to twice
as many attackers as workers, and `anycore` checking destinations
for all sizes. On 362, `small` lost before the control reached
its cap. None consistently prevented losses while preserving the
food supply and enough troops to respond.

## Keeping the last guard home

The [last attack in the playtest](CLASSIC_GAME_3.md#the-ten-minute-timer-sent-the-last-guard-out)
suggested delaying an underfilled formation while saving for the
next epoch. `sentry` held a group of fewer than 12 near town for
up to two additional minutes after the gathering deadline if it
would leave fewer than six other soldiers and fewer than the
departing strength. It saved 28 workers on 350, but cost 11 on
the earlier High window and did nothing on the late one. Final
army strength fell by 25,245 and 32,685 on the affected maps.
A timer extension alone stays out.

## Full games with the two-to-one rule

The [complete results](results/classic_supply_validation.csv) use 16
new maps on seeds 424–439. See the [commands](CLASSIC_SUPPLY_TESTS.md#full-games)
for the 48 games. Of the 32 comparisons, 23 had identical tick
streams through the end. The first difference in each of the
other nine came after Copper. The audit checked 443,875 ticks
including 137,022 matching opening ticks. No local mine return
was logged. These maps do not measure the effect of that fix.

The game outcomes went from **seven wins, seven defeats and 18
timeouts** to **seven wins, six defeats and 19 timeouts**. The
following counts are sums over the same cutoff for each map.
Each side is scored in its own seat. There are 16 independent
starting maps, not 32.

| Measure | Control | `recover` |
| --- | ---: | ---: |
| Reached Bronze / Dark / Middle | 25 / 23 / 14 | 26 / 21 / 12 |
| Land citizens lost | 2,845 | 2,842 |
| Fishing boats lost | 358 | 369 |
| Military units lost | 4,812 | 4,862 |
| Buildings lost | 1,444 | 1,398 |
| Food gathered | 1,087,823 | 1,074,992 |
| Food from fishing | 211,726 | 205,939 |
| Metal gathered | 620,983 | 616,909 |
| Total gathered | 3,205,914 | 3,193,243 |
| Opponent gathered | 3,205,914 | 3,284,745 |
| Military exchange | 0 | −19,585 |
| Net advantage | 0 | −123,787 |

Of 25 paired Bronze advances, one was faster, two were slower
and 22 were unchanged. Food below 50 fell from 689 to 638
half-minute samples. The broader lumber imbalance grew from
142 to 153 samples. The stricter imbalance stayed at 18.
The [human game](CLASSIC_GAME_3.md#why-there-were-79-woodcutters)
alone had 18 such samples in its ten-minute crisis.

Of 128 returns to reopened fields, 61 saw a food deposit before
the next order or cutoff. They accounted for 13,515 food.
Five orders had at least one hit on the worker and 66 ended in
a recall. On 432 in seat one, 12 of 13 assignments accounted for
5,805 food and none had a hit. Despite that, total collection
fell by 4,975 and net advantage by 29,833. A successful farm
trip alone is weak evidence about the rest of the economy.

On 428 in seat two, a defeat became a timeout and land deaths
fell by 142. The rest of the maps lost 139 additional land
workers. On 434 in seat one alone, deaths rose from 70 to 140,
food fell by 6,773 and the army at cutoff went from 66 to 28.
The rule lost net advantage on seven of nine changed maps.
We dropped the two-to-one version.

### Testing the higher threshold

The [short tests](CLASSIC_SUPPLY_PILOTS.md#reserving-the-field-check-for-larger-shortages)
and two rechecks on 428 and 434 informed the four-to-one test.
On 434 the whole tick stream matched the original control.
On 428 Classic reached the time limit with ten fewer land
deaths, 2,666 more food, 1,967 more metal and 46 additional
buildings lost at the common cutoff. Net advantage improved
by 20,978. The first worker sent to a reopened field withdrew
after 13 seconds without a food delivery. Eight of 11 orders
had a food deposit and two ended in death. The two selected
games cannot establish that the rule improves survival on
average.

## Full games with the four-to-one rule

The [fresh comparison](results/classic_supply_holdout.csv) uses seeds
440–455. The 48 games passed the log, script and tick audit
with 486,899 ticks, including 132,230 matching opening ticks
in the 32 challenges. Of these, 27 had the same tick stream
as the control through the end. All five differences came
after Copper. The three wins, three defeats and 26 timeouts
were unchanged. No local mine exception fired.

| Measure | Control | `severe` |
| --- | ---: | ---: |
| Reached Bronze / Dark / Middle | 28 / 24 / 17 | 27 / 25 / 17 |
| Land citizens lost | 2,839 | 3,080 |
| Land citizens killed in combat | 2,228 | 2,467 |
| Fishing boats lost | 334 | 340 |
| Military units lost | 5,224 | 5,320 |
| Buildings lost | 1,702 | 1,735 |
| Workers / working | 6,043 / 5,489 | 6,069 / 5,480 |
| Army at cutoff | 1,638 | 1,597 |
| Food gathered | 1,280,993 | 1,300,637 |
| Metal gathered | 671,435 | 674,334 |
| Total gathered | 3,734,561 | 3,770,159 |
| Opponent gathered | 3,734,561 | 3,736,738 |
| Military exchange | 0 | +5,375 |
| Net advantage | 0 | +19,321 |
| Half-minute samples with food below 50 | 828 | 806 |
| Wood-heavy / four-to-one samples | 225 / 41 | 232 / 27 |

Of 70 gather orders on fields that reopened, 43 had a food
delivery before interruption or cutoff, totaling 6,165 food.
Two orders had a hit and 43 ended in a recall. These trips
do not directly account for the extra casualties.

The table below uses the first different tick of each pair
as time zero. Count land combat deaths at that time plus the
indicated delay, capped at the common cutoff. The results
are differences from control. Use `game_log.citizen_loss_summary`
on each seat's log at those times.

| Seed and seat | First different tick (ms) | +5 min | +10 min | +20 min | +40 min | Cutoff |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 440, 2 | 4,377,146 | −1 | +1 | +5 | −26 | +52 |
| 447, 2 | 5,044,046 | 0 | 0 | +8 | +6 | +17 |
| 452, 1 | 3,661,294 | +1 | +2 | +19 | +16 | +142 |
| 453, 2 | 6,090,566 | 0 | 0 | +13 | −11 | −9 |
| 455, 2 | 5,044,046 | +10 | −86 | −25 | +37 | +37 |
| Total | | +10 | −83 | +20 | +22 | +239 |

The ten-minute improvement came entirely from 455, which still
ended in defeat. On 440 Bronze came 517.9 seconds earlier, but
land losses increased by 70. On 452 the control reached Bronze
and the challenger stayed in Copper. It lost 127 more land
citizens and ended with 42 fewer workers. Four of the five
changed maps lost more citizens. The gain in net advantage
was concentrated on 440. We dropped the four-to-one rule.
The [farm job correction](CLASSIC_FARM_JOBS.md) is separate
and was absent from both sides in this comparison.

## Fresh validation on 456–471

The [final 16 maps](results/classic_supply_final.csv) each have one control
and two separate challenges from Prehistoric with Classic in both
seats. Each challenge changes one side. Compare the tested seat with
the corresponding side in the control. Economy, casualties and armies
use the last common 30-second sample of all three games on that map.
Outcomes use each actual finish, including the 150-minute time limit.
[Replay commands](CLASSIC_SUPPLY_TESTS.md#full-games) reproduce the
data. Both seat comparisons on each map share a control, giving
16 independent maps.

The audit checked all 479,970 simulation ticks, the staged scripts
and the resource and error logs. The 119,939 opening ticks matched
through the start of Copper or through the end for seats that never
reached it. Both seats on 463 stayed in Stone and matched completely.
The 30 other comparisons all changed after the opening.

The challenger `homecargo` includes the correction for workers still
carrying an old load, the short local trip to a home mine despite a
distant tower warning, and supply, fallback and militia traces. Both
subsequent changes add diagnostics. The direct wood trace matched
2,459 ticks across two saves on 433, and the plot trace matched
3,416 ticks on 452, 461 and 462. The 48 games use the single frozen
challenger throughout. They do not separate the effects of its two
behavior changes.

| Tested seats | Control | `homecargo` | Change |
| --- | ---: | ---: | ---: |
| Wins / losses / time limits | 3 / 3 / 26 | 1 / 1 / 30 | |
| Reached Bronze | 28 | 28 | 0 |
| Reached Dark | 23 | 26 | +3 |
| Reached Middle | 17 | 16 | −1 |
| Land citizens lost | 3,645 | 2,726 | −919 |
| Land combat deaths within 12 tiles of town | 828 | 436 | −392 |
| Boats lost | 371 | 283 | −88 |
| Buildings lost | 1,965 | 1,565 | −400 |
| Military lost | 6,021 | 6,261 | +240 |
| Land citizens remaining | 6,145 | 6,822 | +677 |
| Assigned to gather, including boats | 5,656 | 5,964 | +308 |
| Military units remaining | 1,414 | 1,634 | +220 |
| Army strength remaining | 15,698,817 | 12,355,527 | −3,343,290 |
| Food gathered | 1,338,832 | 1,326,896 | −11,936 |
| Wood gathered | 1,540,341 | 1,588,281 | +47,940 |
| Gold and iron gathered | 682,747 | 716,119 | +33,372 |
| Total gathered | 3,745,142 | 3,819,438 | +74,296 |
| Military losses at resource cost | 467,120 | 484,175 | +17,055 |
| Worker losses at resource cost | 200,800 | 150,450 | −50,350 |
| Military exchange | 0 | −5,625 | −5,625 |
| Net advantage | 0 | +70,820 | +70,820 |

On the 26 seats reaching Bronze in both versions, 15 advanced
earlier, ten later and one at the same time. The median change
was 12.1 seconds earlier. The time limit replaced a control win
and a control loss on both 466 and 468. The only remaining
decided games were on 463. There is no evidence here for an
improved win rate.

Land losses fell on nine maps and rose on six, combining both
seats. Removing the largest improvement, 462, still leaves 655
fewer deaths. Across the 30 changed comparisons combat deaths
had fallen by 78 after 40 minutes from the first different tick
and by 932 at the common cutoffs. The late difference cannot
be credited directly to individual worker orders. Fewer than
30 land workers remained in four control seats and one test
seat. Four seats in each version finished with fewer than five
military units.

The army-strength decline concentrates on 467. In seat two the
control ended in epoch 6 with 66 military units and 2,289,740
strength. The challenger ended in epoch 5 with eight units and
37,950 strength. It was holding an epoch reserve of 2,178 iron
with 1,705 in stock. It had 100 idle workers, and 14 of 36
workers near a fight had just withdrawn at 8,950.142 seconds.
Removing both seats on 467 reduces the overall strength decline
from 21.3% to 7.3%. Removing the largest gain in net advantage,
461, changes the total from +70,820 to −4,533. Keep the job
correction for its direct effect on farm orders and watch army
recovery independently.

### Shortages and actual orders

* [Farm assignments](results/classic_supply_assignments.csv) use
  [the same rule for surviving fields](CLASSIC_FARM_JOBS.md#counting-surviving-farms)
  in every seat. Orders to gather fell from 6,622 to 5,162,
  explicit stops from 1,286 to 72, and switches to another
  field in the same update from 500 to zero. The controls had
  312 switches after 19.5–21.5 seconds. Militia interruptions
  fell from 1,378 to 1,199. Later danger recalls fell from
  905 to 808.
* [Low-food samples](#counting-shortages) below 50 fell from
  910 to 714, improving on 12 maps, worsening on three. The
  two-to-one wood imbalance fell from 230 to 156 and the
  four-to-one imbalance from 59 to 33. Removing 462 leaves
  only four fewer four-to-one observations. Samples include
  consecutive observations of the same shortage.
* The [decision counts](results/classic_supply_decisions.csv) cover
  the challenger only. Of 359 positive plantings, 109 could be
  [isolated](#did-a-new-granary-open-usable-fields). At the next
  check 26 of these had no open plots, including 23 attributed
  entirely to enemy proximity. This excludes fields completed
  or destroyed before the next check.
* Both logged local mine exceptions led to delivery, with 90
  credited before the next order and no recorded hits on those
  trips. The deposit-based count of switches from metal to wood
  from the first Copper sample increased from 179 to 189. With
  at least 300 wood and less than 200 of the relevant metal it
  rose from 37 to 44. This remains an open problem.
* The challenger logged 231 [fallback tree orders](#which-miners-switched-to-wood)
  with an accepted stop on a metal miner. In 41 cases wood was
  more than one over target. A builder was last on the wood
  list in all 41. Only three of those also had 300 or more
  wood, under 150 food and under 200 of the metal. Two occurred
  in Stone on 461 and one in Copper on 462. The marker works
  without waiting for a deposit and includes the early game.

The current release build on `e94c1bfb57` with the scripts at
`9fce4d05ec` repeated both 900-second Medium openings on seeds
2 and 3 with identical traces. With the player settings on
1323416794 it reproduced 1,158 and 632 ticks after saves near
4,470 and 4,920 seconds through 5,460 seconds. Classic played
both sides. The human's orders were absent. Seat two had no
four-to-one imbalance in its 88 eligible samples.

### How much fighting strength was on land?

The [game sample](../../crates/ee_game/src/game_log.rs) includes
warships and support in its military count. The
[Classic view](../../crates/ee_sim/src/ai/next_game.rs) counts armed
land and hero classes. Both estimate strength from current health
and attack, with different rounding. Subtracting the two scores
does not give an exact naval score.

The [matched land readings](results/classic_supply_land.csv) use the
last identical Classic view time in each pair at or before the
score cutoff. We paired each view with the game sample in the
same 30-second interval. The largest difference between the two
clocks was 969 ms. Fourteen pairs use the final game sample.
Eighteen use the preceding one, at most 30.039 seconds earlier.
This is why the broader totals below differ slightly from the
final numbers above.

| Paired observations | Control | Farm and mine changes |
| --- | ---: | ---: |
| All military units | 1,415 | 1,626 |
| All military strength | 15,688,492 | 12,258,019 |
| Armed land units | 1,146 | 1,338 |
| Armed land strength | 9,793,320 | 9,405,639 |
| Seats with fewer than five armed land units | 9 | 7 |

Land strength declined 4.0% while the broader score declined
21.9% at those readings. On 467 in the second seat at exactly
9,000.017 seconds, Classic reported 58 armed land units and
895,184 strength in the control against six and 37,950 in the
challenger. Removing both seats on that map changes the land
comparison to 8,689,536 against 9,359,569. That does not erase
the loss on 467. It shows how much one map and the composition
of an army can affect the totals.

### What happened after minute 150 on 467?

We [extended both seats](results/classic_supply_467.csv) of the trial
separately. All three games matched their earlier 10,544 ticks.
The control stops at 177 minutes because an attempt to run it
longer hit a [script error on the first side](CLASSIC_MILITIA.md#crowded-raids-and-the-instruction-budget).
The two challengers ran to 180 minutes. The table and linked CSV
compare **the second seat** through the common 177-minute sample.

| Minute | Control epoch | Trial epoch | Control army | Trial army | Control iron workers | Trial iron workers | Trial idle | Trial iron in stock |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 135 | 5 | 5 | 39 | 35 | 18 | 18 | 0 | 664 |
| 140 | 5 | 5 | 18 | 16 | 24 | 30 | 37 | 1,177 |
| 150 | 6 | 5 | 66 | 8 | 24 | 13 | 100 | 1,705 |
| 155 | 6 | 5 | 73 | 6 | 24 | 12 | 4 | 2,106 |
| 157 | 6 | 6 | 73 | 9 | 24 | 10 | 77 | 108 |
| 161 | 6 | 6 | 71 | 28 | 24 | 12 | 42 | 38 |
| 165 | 7 | 6 | 90 | 10 | 24 | 12 | 9 | 104 |
| 177 | 7 | 6 | 150 | 2 | 24 | 12 | 37 | 803 |

The trial paid for epoch 6 at 9,320.129 seconds and reached it
at 9,395.198, 706.914 seconds behind the control. By 161 minutes
it had rebuilt to 28 units. Most of that army was gone four
minutes later. At minute 177 the trial had 5,183 food, 45,531
wood, 2,202 gold and 803 iron while saving 2,244 of each metal
for epoch 7. Both remaining iron patches at (91,53) and (71,56)
had six workers. All four other known sites were marked `enemy`.
Iron collected from minute 135 through 177 was 2,977 against
8,759 in the control. There was already a large strength gap at
135 minutes. The later raids and epoch timing cannot explain it all.

The trial's spike to 30 iron workers at minute 140 included
crews ordered to the **same** distant patch. The following
[tests](CLASSIC_SUPPLY_TESTS.md#following-the-second-seat-on-467)
use a verified save made at 8,100.671 seconds, before the raid.

### Why Classic sent 24 workers to a six-worker mine

Iron patch 283 on 467 was at (69,86), about 42 tiles from town.
The last two nearby warnings came at 8,302.907 and 8,307.410
seconds. The thirty-second ban expired. Classic sent six workers
at 8,347.481 seconds. At the next check, all six still had a move
order and no visible target. The economy remembered which mine
they were sent to, but the live count used for admission was zero.

| Decision in seconds | Gather goals | Still moving to this mine | New orders |
| ---: | ---: | ---: | ---: |
| 8,357.741 | 0 | 6 | 6 |
| 8,368.001 | 0 | 12 | 0 |
| 8,378.261 | 0 | 12 | 6 |
| 8,388.521 | 0 | 18 | 6 |
| 8,398.781 | 5 | 19 | 0 |
| 8,409.041 | 12 | 12 | 0 |

A new warning at 8,451.905 preceded 20 recalls. Three others
garrisoned and one got a different gather order. None of the 24
delivered iron before their next known order or within five
minutes of dispatch. This was a symptom of trying to reclaim a
mine under pressure. It does not explain the initial military gap.

Across [the original field](results/classic_supply_outposts.csv), 30 seats
reached Copper. A distant site is more than 24 tiles from the town
used in its trace. Of 35,085 observed gold and iron site counts,
392 exceeded the six-worker limit. Only 15 of those observations
were more than 30 and at most 120 seconds after the latest warning
within ten tiles. These checks are thirty seconds apart and can
miss a whole wave of miners still walking. The log records up to
eight sites per metal in a check.

Looking at the actual orders in that same warning window, 13 seats
sent more than six different workers to one distant mine on 26
occasions. Count the first accepted gather receipt for each worker
per mine and warning, in receipt order. Count deliveries by that
worker even after a new job. The worker could bring in old cargo or
reach a different mine. The same worker can appear in later windows.

| Returned within | First six, 156 assignments | Later workers, 194 assignments |
| --- | ---: | ---: |
| Any resource by five minutes | 76 | 84 |
| Requested metal by five minutes | 59 | 30 |
| Amount of that metal by five minutes | 1,006 | 532 |
| On-map combat deaths by five minutes | 6 | 0 |
| Requested metal by ten minutes | 79 | 60 |
| On-map combat deaths by ten minutes | 12 | 3 |

Every assignment had the full ten minutes of follow-up. The later
group delivered the requested metal less frequently. The death
counts give little reason to expect a big survival benefit from
stopping these trips. Workers were selected for different jobs
at different times, so this comparison cannot tell us what would
have happened had the later groups stayed home.

### Counting the miners already on their way

In [three saved positions](results/classic_outpost_crews.csv) we counted
the movers toward the limit only on gold and iron outposts in that
short period after a raid. This is narrower than the previous
[global limit](CLASSIC_WORKERS.md#when-a-seventh-miner-is-sent).
The trial requires a remembered mine order and a live citizen
moving with no target. This still gives only an estimate. A new
move can end the trip, and the pilot stops reserving places after
the warning window.

| Seed and seat | Distinct workers sent to the site in the window | Land citizens lost | Military lost | Buildings lost | Gathered | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 452 p1, iron 287 | 35 → 21 | 26 → 20 | 46 → 46 | 11 → 11 | 27,271 → 28,391 | +1,550 → +1,310 |
| 469 p1, gold 194 | 8 → 6 | 20 → 28 | 55 → 55 | 5 → 2 | 17,895 → 17,220 | −2,205 → −1,735 |
| 467 p2, iron 283 | 24 → 6 | 32 → 30 | 36 → 31 | 17 → 15 | 15,161 → 13,455 | −325 → +790 |

Use `roadjobs` for the first two and `countroad` for the third.
The warning times in milliseconds were 4691900, 6828374 and
8307410. The last five columns measure the whole seat from each
save through its own shared cutoff. The intervention saved five
buildings and five military units overall, with 78 land citizen
losses each way. Collection fell by 1,261 including 241 less gold
and iron. Net advantage fell by 102. Keep this out of the default.

On 467 the first 36 wood candidates within 60 tiles at 8,378.261
seconds all failed the nearby-enemy check, which includes remembered
enemies. In a separate test we skipped a risky fallback tree beyond
12 tiles for an idle citizen near town when a danger zone was active,
at least 24 workers were idle and the town already had at least
300 wood and twice the requested wood crew. Other resources remained
eligible. With this change alone (`quietwood`) land losses rose from
32 to 62 despite 522 more resources gathered. Combining it with the
mine change (`quietroad`) cost 13 more citizens and 19 resources.
Waiting for a better wood job did not reliably protect workers.

### Can Classic train defenders while waiting for iron?

The second seat on 467 still had working mines and no armed
land force late in the game. We tried paying for one requested
soldier at an idle producer during a threat. In the
[replay from minute 135](results/classic_reserve_income.csv), `guardpay`
can do this from Bronze with fewer than six armed land units
when the local threat is at least as strong as the remaining army.
`bareguard` waits until there are none. Both are experiments.

Both use the last 60 AI steps of income, separately for each
resource. For an advance with the full cost reserved, estimate
how long the greatest shortage would take to fill. Ignore a
resource with no recent income when estimating that wait. For
each resource used by the soldier, require it to reach the epoch
reserve at least one income interval sooner after the purchase.
Reject any resulting shortfall with no recent income. Check
current affordability and allow at most one exception per
30 seconds. The test assumes the recent deliveries will continue.

At 149:23.081 the first version bought a ballista for 160 wood
and 160 gold. It would have taken about 3.1 income intervals
to restore the gold, against 11.75 to collect enough iron. In
the next sample after the control paid for the advance, the trial
had 2,249 gold and 2,013 iron against a cost of 2,178 each.
It paid at 157:42.743 and reached epoch 6 at 158:57.812, **142.614
seconds later** than the control. The estimated gold recovery
was adequate. Iron deliveries changed as the fight played out.

| Through minute 180 | Control | Fewer than six | None left |
| --- | ---: | ---: | ---: |
| Extra accepted training orders | 0 | 8 | 4 |
| Late readings without armed land units | 22 | 6 | 2 |
| Land citizen losses | 157 | 156 | 171 |
| On-map citizen combat deaths | 143 | 144 | 157 |
| Military losses | 81 | 83 | 85 |
| Building losses | 40 | 63 | 38 |
| Resources gathered | 38,899 | 35,386 | 37,766 |
| Military exchange | +2,705 | +5,465 | +3,605 |
| Net advantage | −56,727 | −58,940 | −57,475 |

Losses and production are from the save onward. The late
readings use the 28 `next.view` reports per version from minute
166. The second version first diverged when it bought a knight
at 166:08.561. It kept the control's epoch time and reduced
the number of samples with no troops but lost another 14
citizens. Neither version justified spending the reserve.
The empty readings show a problem with military recovery.
They are a poor measure of whether the town is defended.
