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
in Stone. The [counts per seat](results/classic_farm_switches.csv) cover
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

Use the [reader](../../tools/classic_ai/field_orders.py) on a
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

## Counting surviving farms

The default reader keeps the historical identification rules so
the table above can be reproduced. For a stock Classic seat, the
[script](../../data/ai/classic_lua/resource.lua) gets trees, herds,
fish and mineral deposits from [Gaia](../../crates/ee_sim/src/ai/units_bind.rs).
The only gather target created by the seat itself is a field.
A [saved unit ID](../../crates/ee_sim/src/ids.rs) carries its creating
player in the upper byte. Use this extra information explicitly on
ordinary Classic games. Other scripts or custom maps could have
other food sources owned by the player.

```bash
python3 -I tools/classic_ai/field_orders.py ~/game-3.log --orders --player 2 \
    --classic-targets --through-ms 4802329
```

With these options, the reader uses accepted orders through the
specified timestamp and ignores later evidence, including defeat
cleanup. `inferred_fields` counts the extra targets, included
in `known_fields`. Neither number is a census. A surviving farm
with no recorded job can be missing from both. In the complete
third playtest the extra check added zero fields to the 33 known
ones. On the 16 controls from 440–455 at the common cutoffs in
[classic_supply_holdout.csv](results/classic_supply_holdout.csv) it added
1,390 of 2,181 identified fields. Across both seats we found
6,166 gather orders, 1,297 stops and 577 switches. Of the switches,
322 were after 19.5–21.5 seconds.

The [batch reader](../../tools/classic_ai/pilots/recovery/assignments.py)
uses the `results.csv` from a [complete field of games](CLASSIC_SUPPLY_TESTS.md#full-games).
It applies the same inference and end time to both sides of each pair.

```bash
python3 -I tools/classic_ai/pilots/recovery/assignments.py "$replay/full/severe" \
    > "$replay/full/severe/assignments.csv"
```

## Why the next job looked like wood

[Classic](../../data/ai/classic_lua/econ.lua) tracks a list per
resource. The host reports the [resource a worker can still be
carrying](../../crates/ee_sim/src/ai/units_host.rs) after a change
of job. For neutral resources the target's `kind` takes precedence.
A player-owned farm instead reports a building type. At the first
update a farmer carrying wood could move back to the wood list.
At the following update Classic could stop that farmer to fill
a food shortage. Commit `fe54c7cf3f` recognizes both regular
and robotic farms as food. The [two-pass test](../../tools/classic_ai/home_tests.lua)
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
[building queue](../../data/ai/classic_lua/build.lua) could still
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

## Short comparisons

The [45 runs](results/classic_field_trials.csv) use 11 verified saves
on ten maps. The [schedule](../../tools/classic_ai/pilots/recovery/fields.txt)
includes the diagnostics. Use `suite=fields` with the
[replay instructions](CLASSIC_SUPPLY_TESTS.md#saved-positions-and-replays).
The audit checked 57,579 simulation ticks after loading.

| Change relative to reference | Saves | Land deaths | Boats lost | Military deaths | Buildings lost | Food | Metal | Military exchange | Net advantage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `plaincargo` vs control | 3 | +7 | +4 | +19 | −46 | +555 | +1,105 | +2,480 | +2,034 |
| `farmcargo` vs `severe` | 7 | −67 | +14 | +23 | −13 | +206 | +728 | +1,850 | +9,204 |
| `safecargo` vs `farmcargo` | 5 | +22 | +2 | −9 | −3 | +1,155 | +255 | −375 | −1,039 |
| `homecargo` vs control | 4 | −34 | −3 | −4 | −19 | +897 | +1,107 | −235 | +5,100 |

The first two comparisons isolate the job correction on different
backgrounds. The first uses only that change. The second has the
[four-to-one test](CLASSIC_SUPPLY.md#full-games-with-the-four-to-one-rule)
on both sides. On those seven saves the number of identifiable
farm gather orders fell from 170 to 112. Stops fell from 61 to
three and switches directly to a different field from 19 to zero.
Known fields totaled 134 on each side, but the set of identified
plots changed. The worker outcome is sensitive to 455 alone,
which accounted for 50 of the 67 fewer land deaths. The same
orders can have very different consequences once an attack
arrives. These are pressure tests, and the rows share some saves.

Checking queued construction in `safecargo` changed only 440 and
455. On 440 it saved four land workers and gained 820 food but
lost 11 additional buildings. On 455 it protected 14 buildings
and gained 335 food but lost 26 more land workers and finished
with 18 fewer military units. The extra queue rule stayed out.

`homecargo` keeps the normal field exclusions. It combines the
job fix with the [local mine exception](CLASSIC_SUPPLY.md#return-to-a-home-mine),
supply reports, zone tracing and a report on miners sent to
fallback wood. The local mine exception never fired in these
four windows. `homejobs` adds logging of miners sent directly
to fill wood demand. It matched all 2,459 simulation ticks of
`homecargo` across the two windows on 433.

## Three full games under pressure

We replayed 440 seat two, 452 seat one and 455 seat two from
Prehistoric, with the [same three-way cutoff](CLASSIC_SUPPLY_TESTS.md#three-pressure-rechecks)
in each comparison. These were selected for difficult farm recovery.
They are separate from the fresh 16-map validation. The
[results by seat](results/classic_job_rechecks.csv) count land citizens
under workers and include fishing boats under working.

| Tested seats combined | Control | `homejobs` | `markedguard` |
| --- | ---: | ---: | ---: |
| Bronze reached | 2 | 2 | 1 |
| Land workers lost | 664 | 725 | 619 |
| Boats lost | 19 | 21 | 37 |
| Land workers remaining | 189 | 420 | 432 |
| Assigned to gather | 164 | 288 | 149 |
| Food gathered | 72,094 | 96,329 | 87,891 |
| Gold and iron gathered | 29,994 | 37,100 | 33,696 |
| Military lost | 375 | 497 | 479 |
| Army strength remaining | 212,968 | 153,370 | 8,860 |
| Buildings lost | 350 | 316 | 290 |
| Military exchange | +14,160 | +9,295 | +8,185 |
| Net advantage | −217,611 | −156,606 | −180,489 |
| Samples with the four-to-one imbalance | 27 | 12 | 11 |

`homejobs` gained 24,235 food, but lost 61 more land workers
and 122 more military units. On 452 it reached Bronze about
12 minutes earlier and had 114 gathering at the cutoff rather
than 87. On 440 it ended a full epoch behind the control.
On 455 it lost about 220 seconds earlier. All policies lost
455 and ran to the time limit on the other two maps.

`markedguard` combined the job fix with the four-to-one field
exception and the corresponding construction check. It finished
with more workers and about half as many gathering as `homejobs`.
On 452 it reached the time limit in Copper with one military
unit and zero army strength. Comparing these two variants cannot
separate construction from field access. The result is another
reason to keep the ordinary field exclusions.

## How the rebalancer emptied a mine

Across the controls on seeds 424–455 the [transfer reader](CLASSIC_SUPPLY.md#which-miners-switched-to-wood)
identified 330 switches from metal to wood after reaching Copper
on 26 maps. The count runs from the first Copper or later sample
through each game's end, including the last partial sample.
Of these, 41 came with at least 300 wood and less than 200 of
the metal. Requiring the last reported target to be zero left
12 switches, all in the first seat on 433. Eight of the 12
occurred below 150 food. We checked two of these shortages,
starting at 3,660 and 4,800 seconds. The new traces tell us which
pass placed a miner even without a deposit record.

* The sample at 3,690.009 showed 57 wood gatherers. A naval
  hit marked (84,45). At 3,703.402 the AI recalled 57 workers
  to (89,52). At 3,711.574 the rebalancer had seven workers on
  its wood list, with a target of 15. It had five on iron with
  a target of zero. The last wood worker was building. Classic
  stopped three active miners on 294 and assigned all three
  to tree 350 to fill direct demand. The trace of each stop in
  `auditjobs` matched the original replay through 141 ticks.
* At 4,832.918 the target was zero for both metals. From
  4,839.131 through 4,844.888 two groups of 11 and 17 were
  told to retreat. At 4,848.308 the AI had 12 wood workers
  against a target of 15. It stopped three miners on 294.
  Other workers covered the demand. All three miners got
  fallback orders to tree 349. Another retreat pulled 20
  workers. At 4,858.568 the count was 11 against 15, and
  two more miners went to tree 349 to meet demand. At
  4,860.620 there was one miner on 294 and the site was
  open. At 4,863.698 the requested iron crew was six again.
* Across both `homejobs` windows 28 miners moved to wood
  to fill demand and 17 went through the fallback pass. All
  45 had a matching accepted stop and tree order. The
  45 observations include repeated assignments. A transfer
  based on the worker's current target uses different evidence
  from one based on two consecutive deposits.

On 414, the supply list had seven workers on wood and a target
of 15. At 3,804.020 it assigned 18 workers to tree 629. The last
three were gold miners, two from 218 and one from 142. By the
time their turn came, they were assigned in the fallback pass.

## Should the miners stay?

`available` preserved active miners with under 200 of that metal
and at least 300 wood if the list of idle citizens could already
meet all reported shortages. It excluded garrisoned workers
and ferry passengers. On 414 and 421 combined it gained 2,780
in military exchange but lost 437 food, 1,022 metal and 2,094
in total collection. Six more land workers died.

`zerocrew` left active miners alone when their resource target
dropped to zero, again with under 200 of that metal and at least
300 wood. It excluded waiting workers and mines inside a danger
zone. `returning` added a requirement for at least a full batch
of recently withdrawn workers on the idle list, using a 20-second
lookback. Neither changed retreat orders. They produced identical
tick streams to each other on both saves from 433.

At the first transfer on 433 all three retained miners made
another iron delivery, 45 in total. But by the end of that window
the town collected 270 less iron and lost seven more land workers.
In the second window it collected 165 more iron and lost 14 fewer
land workers. It lost food in both windows, by 108 and 486. We
kept the existing reassignment policy. For the next human game,
use `worker_orders.py --transfers` to distinguish these mechanisms
from [active warnings on the mines](CLASSIC_GAME_3.md#where-the-miners-went).

## When a builder is last on the wood list

The [placement trials](results/classic_placement_trials.csv) used the
[placement schedule](../../tools/classic_ai/pilots/recovery/placement.txt)
and [verified replays](CLASSIC_SUPPLY_TESTS.md#saved-positions-and-replays).
All start with `homejobs` in the tested seat and the regular
opponent. Changes below are relative to those controls, from
the same four Copper or later saves on 452, 456, 462 and 465.

* `woodsearch` steps past builders at the end of an overfull
  wood list before considering a switch from a mine. It can
  still interrupt three woodcutters for a single opening.
* `woodquota` limits that pass to the total unmet job count.
  On 462 at 2,955.664 seconds there were 28 workers on food
  against a target of 29. `woodsearch` stopped three workers,
  sending two straight back to a tree. `woodquota` stopped one.
* `woodstay` rechecked `steward` on 452 and 462. It keeps active
  miners under 200 metal with at least 20 on wood and ten over
  the target. Only 452 changed, losing 573 food and 75 metal.
  The 22 wood workers on 462 were only seven over target.
* The 461 window ended in Stone. It matched the original game
  through all 1,163 loaded ticks with `woodsearch` and `woodstay`.
  `plotjobs` adds the field trace to `homejobs`. It matched
  all 3,416 ticks over 461, 462 and 452.

| Policy | Land workers lost | Military lost | Land workers remaining | Food | Metal | Total gathered | Military exchange | Net advantage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `woodsearch` | −6 | −3 | −28 | +854 | −213 | +320 | −1,675 | −12 |
| `woodquota` | −8 | +1 | −35 | +388 | +285 | +1,789 | −1,360 | 0 |

On 456 both changes left 67 land workers against 106 in the
control. That gap included only one additional death. The
[epoch reserve](../../data/ai/classic_lua/units.lua) took effect.
At 4,440 seconds the changed AI had 2,669 food, 641 gold,
1,111 iron and `adv=true`. The control had 59 food and
`adv=false`. Through 4,500 seconds, 43 citizen training orders
were accepted in the control and six with `woodsearch`. The
number of orders need not equal the number of citizens trained.

## Looking for farmland the workers will use

The current [placement search](../../crates/ee_sim/src/ai/units_bind.rs)
checks the threat layer **at the Granary center** and counts
physical plots. The [economy](../../data/ai/classic_lua/resource.lua)
checks danger zones and the armed enemy search at each field.
The two decisions can disagree before anyone starts construction.

The `plotrisk` diagnostic checked the eight positions in a
[Granary ring](../../crates/ee_sim/src/units/classes/uc_create/mod.rs) at the
time of the decision. On seven selected saves it matched every
control tick. Of 26 checks with a matching accepted order and
planting, ten had enemies or recent warnings at **all eight
positions**. Ten had none. Six had two to five such positions.
A count over all eight positions includes physically blocked
slots when fewer than eight fields will fit. The seven saves
were selected for likely problems. These counts do not estimate
the fraction of bad Granaries in ordinary play.

All changes below leave the original site in place when no
better option is found. Each alternative requires a clear
center and at least four usable plots even if every dangerous
position would otherwise have been buildable. The programs
try replacements only if the center itself is near an enemy.

* On 462, `innerplot` tried a closer, tighter layout and then
  searched the inner area in reverse. Both options still had
  eight positions under threat. `farplot` tried beyond the
  inner area, first with the normal margin, then from the
  outside in without the extra margin. It gained 969 food and
  lost 171 metal. Both changes required eight blocked positions.
  See the [actual food deliveries](CLASSIC_SUPPLY.md#did-anyone-deliver-food-to-it).
* `flexplot` tried the same outer search with five or more
  positions blocked. It changed two of the other six windows.
  `settledplot` tried up to three existing built drop sites
  outside the immediate town center, on the same land, within
  the claim and clear of current danger. It changed four of
  the seven windows.

| Policy | Saves | Land workers lost | Military lost | Food | Metal | Total gathered | Military exchange | Net advantage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `flexplot` | 6 | −1 | −1 | +345 | −501 | −719 | +180 | −279 |
| `settledplot` | 7 | −10 | −10 | +1,517 | −279 | −2,575 | +780 | −1,406 |

The changes in food with `settledplot` were +216 on 452, +60 on
456, +290 on 457 and +951 on 462. On 457 overall collection
fell by 1,915 and army strength fell by 10,023 despite 11 fewer
military losses. More food alone is an incomplete test.

## Following the same four sites through later attacks

We extended the four saves where `settledplot` changed the
game. **Every replacement received more food**, even as two of
the overall results got worse. The first two food columns count
deliveries to the first Granary that moved. They include food
from any source delivered to it. The remaining changes compare
the entire tested economy against its own control at the last
common sample. The [full rows](results/classic_placement_followup.csv)
come from [the longer schedule](CLASSIC_SUPPLY_TESTS.md).
These are selected examples with overlapping time windows.

| Map | End in minutes | Plots before → after | Food to original | Food to replacement | Change in total food | Change in land deaths | Change in metal | Change in military exchange |
| --- | ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 452 | 110 | 8 → 7 | 2,175 | 2,355 | −1,647 | +14 | +747 | +5,500 |
| 456 | 110 | 7 → 6 | 0 | 1,860 | +3,895 | +40 | −84 | −990 |
| 457 | 95 | 8 → 6 | 165 | 1,890 | +455 | −3 | −236 | +2,230 |
| 462 | 90 | 8 → 6 | 1,785 | 4,038 | +2,805 | −4 | −140 | −105 |

On 462 the original site finally received food 939 seconds after
the order, past the end of the short test. The replacement took
211 seconds. On 456 the AI proposed the original (66,45) again
243 seconds later. Neither game delivered food to it. Read both
records with `supply.py --stores` on each `game.log`, specifying
`--player 2` on 456 and 457 and `--player 1` on the others.

Across these runs, land deaths rose by 47, military losses fell
by 20 and 130 more workers including boats were gathering at the
cutoff. Food rose by 5,508, metal by 287 and stone by 69. Wood
fell by 15,074, mostly on 452 where the AI already held 11,280
wood at the first site decision. Exchange improved by 6,635 but
net advantage fell by 12,225. On 452 Bronze came 672 seconds
earlier. On 456 the control reached Bronze at 6,131 seconds and
the alternative was still in Copper at 6,600. Keep the location
change experimental.

The other searches also had costs. On 452 `flexplot` lost 46
more land workers. On 462 `farplot` changed from a gain of 969
food to a loss of 1,190. On 456 `woodquota` saved nine land
workers but left 60 fewer workers gathering. It lost another
30 military units and still had not reached Bronze.

### A pursuit after a single hit

On 456 the new site at (47,25) received 124 deliveries. No land
worker died in combat within six tiles of it after the change.
Of the 40 additional combat deaths, 20 were at most 12 tiles
from town and 20 were at least 25 tiles away. Near town 22 of
23 victims were moving after a militia withdrawal when first
hit. The distant losses included a complete group of workers
sent to fight.

At 4,602.638 seconds a single raider hit a citizen at (44,46).
The AI sent a soldier and **19 citizens** to attack 16778350.
The target was hit at (42,47) at 4,604.918 and was still alive
at 4,734.422. Every one of those 19 citizens died to Copper
tower fire between 4,658.669 and 4,707.746, at distances of 28
to 38 tiles from town. Fourteen had the attack as their last
accepted order before contact and five had a later retreat.
No such citizen attack occurred in the third human playtest.

[Limiting pursuit](CLASSIC_MILITIA.md) kept the original site,
hit and attack roster fixed. All 19 citizens survived this attack
and made deliveries within 309 seconds of standing down.

To check the roster after the longer replay, run the following
with `replay` pointing at the `followup` directory.

```bash
log="$replay/run/settledplot/456.2.3480/game.log"
rg '^EE-AI 4602638 p2 .* (militia fight|next.members attack|next.cmd attack)' "$log"
python3 -I tools/classic_ai/worker_orders.py "$log" --player 2 --per-death > "$replay/chase.json"
python3 -I - "$log" "$replay/chase.json" <<'PY'
import json, sys
with open(sys.argv[1]) as logs:
    order, = (l for l in logs if l.startswith("EE-AI 4602638 p2 next next.members attack "))
group = set(map(int, order.split("units=")[1].split()[0].split(",")))
with open(sys.argv[2]) as data:
    deaths = [d for d in json.load(data)["casualties"] if d["worker"] in group]
assert len(group) == 20 and len({d["worker"] for d in deaths}) == 19
assert all(d["killer"] == "1:b_guard_tower_copper:t" for d in deaths)
orders = [d["before_contact"] for d in deaths]
assert sum(o["action"] == "attack" and o["ms"] == 4602638 for o in orders) == 14
assert sum(o.get("withdrawal") == "militia" for o in orders) == 5
PY
```

## Testing placement on four new maps

The [fresh test](results/classic_placement_screen.csv) used the release
engine at `e94c1bfb57` and the published economy at `41f896ce67`.
The `sheltered` variant applies the five-position trigger from
`settledplot` and logs the old site, the number of blocked
positions and the drop site. It skips the search when more
than 70% of the step's instruction budget is already spent.
The [setup](CLASSIC_SUPPLY_TESTS.md#four-fresh-maps) includes
both starting seats on seeds 472–475 through 110 minutes.

The extra search changed four of eight games. There were seven
alternative site proposals. In the second seat on 475 both
choices were refused at 4,882.679 seconds with seven wood and
`reason=cannot_afford`. The complete tick records in that pair
matched. In the table, compare the first changed planting with
the control planting at the same time. The last three columns
measure the whole tested economy.

| Map and seat | Original plots → replacement | Food delivered to that Granary | Change in all food | Change in metal | Extra land deaths |
| --- | --- | --- | ---: | ---: | ---: |
| 472 p2 | 8 → 6 | 615 → 765 | +738 | −144 | +1 |
| 473 p1 | 8 → 5 | 0 → 480 | +1,160 | −165 | −26 |
| 474 p1 | 8 → 7 | 840 → 1,485 | −392 | −1,242 | +60 |
| 475 p1 | 8 → 6 | 1,125 → 1,110 | −43 | −359 | +11 |

The twelve simulations matched through Copper in every pair.
Six of eight seats reached Bronze in both versions at identical
times. All hit the time limit. Overall food rose by 1,463 but
metal fell by 2,049. Military exchange worsened on all four
changed maps, down 3,400 in total. The AI had 49 more workers
gathering at the end and 49,155 more army strength, but lost 46
more land workers and 57 more buildings. On 474 alone, 155 of
the recorded land deaths showed movement at first contact,
against 107 in the control. Three of the four original sites
eventually received food despite the initial danger. **Keep the
existing placement rule.**

## Rebuilding under fire

**Keep the current placement rule.** In the [game three rematch](CLASSIC_GAME_3.md#what-happened-to-the-replacement-granaries),
a smaller Granary near home actually received food. In the same
game the town lost more workers and delivered less food overall.
Across the other four positions, even the best food gain came with
13 more land workers and 64 more soldiers lost.

We picked five saves near attacks on Granaries. The
[25 trials](results/classic_granary_retry.csv) cover 34,045 ticks. Each
changes only the second seat. The four Low positions use the
published economy and militia at `113380b130`. The High game
uses the playtest scripts in seat one and the updated AI at
`6d348ef447` in seat two. All start with a [verified save](CLASSIC_DANGER_SAVES.md).
We measured each change against the same seat over the same
interval. These are short tests under pressure.

* `witnessfield` recorded proposed sites within ten tiles of
  the last Granary hit in the preceding 120 seconds. We used
  only hits on an identifiable Granary from Copper on, outside
  Deathmatch. All five logging runs matched their controls for
  every tick.
* `delayfield` rejected those sites, then retried after 30 seconds
  if it had no site. `tightfield` reduced the radius to five tiles.
* `homefield` kept the original site as a fallback. If it was
  within ten tiles of a recent hit, try the town and up to two
  nearby drop sites for a safer alternative within 20 tiles of
  town. Require at least four plots after subtracting positions
  with nearby enemies or danger. `compactfield` allowed three.
  The extra searches stop at 70% of the step's instruction budget.

The table shows changes from the control. Positive loss columns
mean more losses. Buildings include unfinished structures. Army
strength is measured at the common cutoff. The Low rows sum
seeds 477, 486, 488 and 491. The High game is shown separately.

| Starts | Change | Land lost | Boats lost | Soldiers lost | Buildings lost | Food | Total gathered | Army strength | Military exchange | Net advantage |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Low | Ten-tile delay | +6 | 0 | +35 | −27 | −320 | −3,119 | −36,625 | −685 | +477 |
| Low | Five-tile delay | +10 | 0 | −8 | +13 | −300 | −1,098 | +33,355 | −490 | −1,587 |
| Low | Four plots | +7 | 0 | +57 | 0 | +1,684 | +1,195 | −392,831 | −2,925 | −390 |
| Low | Three plots | +13 | 0 | +64 | −19 | +2,461 | +3,953 | −361,865 | −4,565 | +168 |
| High | Ten-tile delay | +2 | +15 | +10 | −33 | −1,222 | −5,183 | −27,555 | +720 | −5,396 |
| High | Five-tile delay | +18 | 0 | +6 | +1 | −376 | −687 | −36,904 | +1,135 | −499 |
| High | Four plots | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| High | Three plots | +3 | +6 | 0 | −20 | −437 | −5,040 | +5,716 | +1,580 | −4,015 |

On 477, replacing six plots with three led to 2,059 more resources
and land losses of 50 instead of 40. On 488 both searches took
five plots in place of eight. Food rose by 720 and five more
land workers died. On 491 the same two policies replaced seven
plots with five. Food rose by 679, while soldier losses rose
from four to 61 and strength fell from 579,488 to 287,882.
Those totals include later decisions by both players. They do
not show that the choice of plots directly killed those soldiers.

On 486 none of the five policies changed a tick. A Granary
foundation with one hit point fell at 4,050.372 seconds before
the script could inspect it. Its loss notification arrived at
4,051.223, inside the resumed interval. Using the [removal time](CLASSIC_WORKER_TESTS.md#tower-placement-and-construction-losses)
instead of the notification, the second seat lost nine farms
and one Granary among 30 building losses during that interval.

The [reproduction steps](CLASSIC_SUPPLY_TESTS.md#rebuild-near-a-recently-attacked-granary)
include the scripts, tick comparison and delivery check.
