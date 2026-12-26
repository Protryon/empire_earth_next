# When citizens join a fight

[Game three](CLASSIC_GAME_3.md) had seven militia attacks. Classic
sent **zero citizens** in those seven orders. The Granary and mine
problems in that game need their own [economic explanation](CLASSIC_SUPPLY.md).
We found a different failure when replaying the
[Granary placement trials](CLASSIC_FARM_JOBS.md#a-pursuit-after-a-single-hit).

## A raider drew 19 citizens into a tower

On 456 in the second seat, one soldier and 19 citizens attacked
unit 16778350 at 76:42.638. The fight started at (44,46). All 19
citizens died to tower fire from 77:38.669 to 78:27.746. Five had
already received later withdrawal orders by the time of contact.
Counting only deaths on an attack order misses those five.

We kept the experimental Granary, hit and initial selection fixed
and let the soldier continue. We stopped a citizen only if the
original attack was still active and either the citizen or the
visible raider had moved beyond the limit from the hit. With a
hidden raider we checked the citizen's position alone.

| Limit | Time to stop | All 19 ordered to gather within | Deliveries in five minutes | Last first delivery | Of the 19 dead by 110 min |
| --- | ---: | ---: | ---: | ---: | ---: |
| 10 tiles | 22.515 s | 28.728 s | 19 workers, 435 resources | 288.135 s | 5 |
| 15 tiles | 35.853 s | 5.130 s | 18 workers, 315 resources | 308.712 s | 1 |

Times after the stop are measured from its receipt. All 19 survived
the original tower attack with either limit. At 15 tiles they
delivered 180 wood, 90 gold and 45 food in five minutes. The first
later death in that group was at 81:43.541. A stop releases the
worker for ordinary assignment. It does not send a crowd back to town.

Here is the whole position from the save at 58 minutes to the
110-minute cutoff. Losses and collection include every worker
and military unit on that side. Exchange counts the opponent's
military losses at list price less our own. Net advantage also
accounts for income and other losses.

| Policy on 456 | Land workers lost | Military lost | Buildings lost | Food | Metal | Gathered | Military exchange | Net advantage | Bronze at |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `settledplot`, unrestricted | 68 | 100 | 38 | 17,890 | 5,520 | 36,116 | +230 | −25,773 | Unreached |
| `shortchase`, 10 tiles | 26 | 118 | 13 | 18,035 | 7,683 | 46,568 | −1,080 | −14,056 | 100:09 |
| `widechase`, 15 tiles | 11 | 114 | 11 | 17,444 | 7,698 | 49,229 | −1,715 | −13,315 | 99:59 |
| `localfight`, no citizen attacks | 25 | 106 | 15 | 17,925 | 6,375 | 40,903 | +530 | −18,310 | 102:40 |
| Ordinary site and militia | 28 | 85 | 16 | 13,995 | 5,604 | 37,700 | +1,220 | −14,983 | 102:11 |

Only the first four rows share the alternate placement. The
military exchange worsened with a shorter pursuit even as total
production and survival improved. The 57 fewer worker losses
with the wider limit include everything downstream of the changed
fight. The direct evidence is the fate of the 19 identified citizens.

## Why 15 tiles

The [saved positions](results/classic_pursuit_trials.csv) include another
case where stopping early hurt the town. On 458 in the first seat
the 10-tile version stopped groups of nine, three and two. Through
the same sample that side lost two fewer land workers, seven more
military units and one more building. Collection fell from 24,438
to 22,483, military exchange from −750 to −1,130 and strength from
75,852 to 57,915. The final working count fell from 198 to 109.
The 15-tile prototype left all 1,521 ticks unchanged. It allows
another five tiles of movement beyond the ten used to assemble
the militia.

* `citizenback` and `citizenwide` use 10 and 15 tiles without
  moving the Granary. On 452, 456, 465 and 469, even the 10-tile
  version left the comparison unchanged. On 452 the control
  continued past the 87-minute cutoff. Its later Bronze time
  is outside this comparison.
* `localdefense` adds order checks and retries. `defendplots`
  combines it with the experimental site and matches all 3,652
  ticks of `shortchase`. With the cheaper evacuation check,
  `pursuitcheck` matches `citizenback` on 458. The final 15-tile
  implementation with that site, `guardplots`, matches all
  3,652 ticks of `widechase` on 456.
* In [eight fresh comparisons](results/classic_pursuit_screen.csv)
  on 472–475 the 10-tile check alone (`localdefense`) changed
  none of 61,896 tick comparisons through 110 minutes. Those
  seats made 206 targeted evacuation decisions. Evacuating
  workers and releasing citizens from an attack are separate
  decisions.

The original test tracked citizens in accepted militia attacks from
Copper onward in ordinary play. [The game five follow-up](CLASSIC_WORKER_PURSUIT.md)
extended this check to Prehistoric and Stone. The
[implementation](../../data/ai/classic_lua/militia.lua) waits
for the issuing step to finish and checks
ownership, category, shelter, withdrawal, action and target before
stopping anyone. It retries a refused stop if the same attack
continues. Soldiers keep their original orders. The
[tests](../../tools/classic_ai/defense_tests.lua) cover losing sight
of the enemy, two targets in one fight and new jobs or withdrawals.

## Results on 16 new maps

We kept the 15-tile limit because it ends a dangerous chase while
allowing nearby defense. The 19-worker tower fight above shows the
risk. On the new maps the clearest benefit was how quickly the
citizens went back to work.

For each Low map from 476 to 491 we played Classic against itself
from Prehistoric, then changed only seat one and only seat two.
The [48 games](CLASSIC_SUPPLY_TESTS.md#full-validation-of-the-militia)
ran to a decision or 150 minutes with no Lua errors in 474,090
communication ticks. The 32 comparisons matched for all 136,089
ticks before the tested seat reached Copper or the game ended.
Three seats never reached Copper. **30 comparisons matched
throughout**. In both others the first difference came on the
first communication tick containing a pursuit stop.

| Seat | Citizens released | First gather orders after release | Same workers in control | Resources delivered in the next five minutes, control → limit |
| --- | ---: | ---: | ---: | ---: |
| 479, second | 7 | Immediately | 30.780–133.380 s | 161 → 195 |
| 490, first | 2 | 4.086–5.107 s | 96.021–97.042 s | 0 → 45 |

We followed the same worker IDs, measuring from each stop time
in both runs. The seven on 479 got garrison orders before
returning to work in the control. On 490 the two workers had
joined two soldiers near (33,53). In the control the citizens
continued toward (53,66), took two hits and got a move order.
With the limit they took no hits and delivered 30 wood and 15
iron. All nine survived to the end in both versions.

### What changed later

These are changes from the [paired control](results/classic_militia_final.csv)
at the common cutoff. Positive losses mean more deaths or
destroyed buildings. Net advantage compares income after worker,
military and support unit losses with the same account for the
opponent. The building count is separate.

| Seat | Land citizens lost | Boats lost | Military lost | Buildings lost | Gathered | Enemy gathered | Military exchange | Net advantage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 479, second | −6 | 0 | +4 | −1 | −774 | +3,363 | −2,850 | −9,337 |
| 490, first | +1 | −13 | +39 | −30 | +6,374 | +27,744 | +1,350 | −17,695 |

490 accounts for the overall income gain. It collected 17,146
more wood and 9,487 less food, reached Bronze 34.391 seconds
later and finished one epoch earlier in the tech tree. The
[armed land forces](results/classic_militia_land.csv) gained 689,193
strength on 490 and lost 116,927 on 479. These are the last
paired army samples, up to 30 seconds before the cutoff on
these two maps. Ten of 32 seats had fewer than five armed land
units in either version.

Both versions had four wins, four losses, 24 games at the time
limit and 26 seats reaching Bronze. Neither changed game reached
a decision. The later changes are mixed and come from only two
maps. The results support the limit as protection against a
specific pursuit failure. They show no improvement in win rate.

## Checking a playtest

Run from the repository root with the Classic seat number.

```bash
python3 -I tools/classic_ai/worker_orders.py ~/game.log --player 2 --pursuits --evacuations
```

`pursuits` joins each `militia.pursuit` message to its adjacent
stop receipt. The first target in a message is an example.
Check `previous` for the last accepted command for **each**
identified citizen. A single stop can cover different targets.
Unknown group membership is `null`. Refused stops have no released
workers. The reader follows each worker until death, another
release or the end of the log. Check `until_ms` before comparing
five-minute totals. Without a delivery trace `credited_5m` is
`null`. Use `EE_AI_EXP=deposits,spending` for economic tests.

To check the 19 workers run the [replay suite](CLASSIC_SUPPLY_TESTS.md)
with `suite=pursuit` and use its `replay` directory.

```bash
python3 -I tools/classic_ai/worker_orders.py "$replay/run/guardplots/456.2.3480/game.log" \
    --player 2 --pursuits > "$replay/guard.json"
python3 -I - "$replay/guard.json" <<'PY'
import json, sys
with open(sys.argv[1]) as stream:
    row, = json.load(stream)["pursuits"]
crew = row["workers"]
assert row["ms"] == 4638491 and len(crew) == 19
assert all((w["previous"]["ms"], w["previous"]["action"], w["previous"]["a"])
           == (4602638, "attack", 16778350) for w in crew)
assert max(w["gather_ms"] - row["ms"] for w in crew) == 5130
assert max(w["deposit_ms"] - row["ms"] for w in crew) == 308712
assert sum(w["credited_5m"] for w in crew) == 315
assert sum(w["combat_death_ms"] is not None for w in crew) == 1
PY
```

The [retreat audit](CLASSIC_RETREAT_ORDERS.md) distinguishes
a second move to the same place from an order to change direction.
See the individual worker IDs and linked casualties in `evacuations`.

## Crowded raids and the instruction budget

While extending map 467 to three hours, we found a failure in
partial evacuation. At 10,664.873 seconds, 42 raiders were in
range of 153 workers on the first side. Classic sent one soldier
to cover the retreat. It exceeded the 300,000-instruction limit
in the micro step before it could choose the workers to pull.
The same happened at 10,669.376 and 10,674.620. A simulation
can keep running after a script error. We excluded the failed
extension. The earlier comparison ended at 9,000 seconds.

The old loop recalculated weapon reach and distance for each
pair. Grouped workers often stood on the same tile. The new
loop computes squared reach once per raider and checks each
occupied tile once, including tiles found to be safe. Only the
struck worker gets the automatic exception. Weapon range,
movement allowance, ordering, group fallback above 12,000
pairs and the engine budget are unchanged.

* The [crowded fixture](../../tools/classic_ai/defense_tests.lua)
  has 200 workers, 60 enemies and five selected workers, including
  the victim. The old loop took about 403,000 Lua instructions for
  the fixture. The new one took about 142,000. These are standalone
  Lua hook estimates, not engine charges. A 201st worker tests the
  group fallback.
* In the real raid a diagnostic `ai.used()` immediately before
  selection read 130,350 for both versions. The old script failed
  before returning. The new one returned at 151,350. The 21,000
  increase includes the diagnostic. It then issued an accepted
  move for 23 workers to (31,66), leaving 130 off that order.
* The unmodified scripts and the optimized version matched
  through the first 12,491 simulation ticks. The first difference
  came at 10,665.671 seconds, after the failed decision. Starting
  from the same save, the versions at `95d8d3d15d` and
  `41f896ce67` both reproduced all three failures. The final
  militia matched all 246 checks on the optimized reference
  through 10,800 seconds.
* On four other full starts, 472–475 in seat one, the cheaper
  selection alone reproduced all 30,948 control ticks through 110
  minutes. A separate check sampled 2,000 synthetic raids and
  found the same pull orders in both versions.

Run the [two save checks](CLASSIC_SUPPLY_TESTS.md#saving-during-a-fight)
to reproduce the live attack and the crowded raid.

### A second failure on 486

At 96:38.384 on 486 the second seat had 122 citizens near 64
raiders. Both the old control and the challenge that changed only
seat one hit the 300,000-instruction limit in `exposed`. The
cheaper version agreed on the first 6,799 ticks through 96:38.156.
It sent three soldiers to (61,48) and got an accepted withdrawal
for 32 citizens toward (67,49), leaving 90 off that order. The
first changed tick came at 96:39.011. The corrected game reached
the 150-minute limit with all 10,544 ticks and no Lua error.

We discarded both failed games. To keep the other seat on the
same code throughout the comparison we reran **all** controls and
both challenges with the budget correction. The corrected control
at `113380b130` and the older control at `41f896ce67` differ only
in the handling of the crowded scan. The [full test instructions](CLASSIC_SUPPLY_TESTS.md#full-validation-of-the-militia)
use the corrected control throughout. To reproduce the old error
use the unchanged `41f896ce67` scripts on 486 in a new directory.
The runner rejects the result even though the engine reaches
the time limit.

On the other 15 maps, all 147,486 ticks of the new controls
matched their original counterparts. Across the 32 tested seats
the engine logged 850 large-group decisions. The counts sum to
47,193 nearby citizens and 19,392 selections, with repeat
selections possible. Eight decisions sent nobody.
