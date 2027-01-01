# Classic coverage check

The [method review](CLASSIC_METHOD_REVIEW.md) asked what happens
outside two-player Small Continental. This is a short safety and
activity check. It cannot rank releases by strength.

## December 28 plan

Use the [same simulator and two most recent releases](CLASSIC_RELEASE_2026_12_28.md).
For each start play twice, once with all seats on `350e18bf74` and
once with all seats on `3287277b25`. Keep map, civilizations, teams,
difficulty and starting resources fixed. Use the default [Classic privileges](CLASSIC_RELEASE_2026_12_28.md#frozen-games)
with no additional cheats. Stop at the first result or the time below.
Save every failure and the first affected callback and time if known.
Do not tune the scripts, retry a gameplay failure on another seed or
combine these scores with release wins.

| Seed | Size and map | Players | Difficulty | Start | Resources | Minutes |
| --- | --- | --- | --- | --- | --- | ---: |
| 48101 | Medium Continental | 3 free for all | Medium | Prehistoric | High | 90 |
| 48102 | Large Continental | 2 vs 2 | Hard | Bronze | High | 75 |
| 48103 | Medium Small Islands | 2 | Hard | Prehistoric | Low | 90 |
| 48104 | Small Large Islands | 2 | Medium | Industrial | High | 60 |
| 48105 | Medium Continental | 2 | Hard | Renaissance | High | 60 |
| 48106 | Small Small Islands | 2 | Hard | World War II | Deathmatch | 30 |
| 48107 | Medium Continental | 3 free for all | Hard | Digital | Deathmatch | 30 |
| 48108 | Small Planets Earth | 2 | Hard | Space | Deathmatch | 30 |

The primary result is crashes, missing or invalid games and script
errors including instruction overruns. Report actual outcomes and
inspect a live town going ten minutes without an accepted order or
a delivery. Treat these as warnings. A town at the population limit
can reasonably have nothing to buy, for example. Show peak naval
and air units where relevant. Check whether anyone builds a combat
spacecraft on Planets. No single map can establish coverage of an
entire mode.

For a separate estimate of instruction use, repeat with `ai.used()`
immediately after each callback in a temporary script. Keep the
original games as the safety test. Check simulation samples and orders
against those games. Flag divergent profiles separately. The meter
has 1,000-instruction granularity for Lua, includes charged host calls
and can itself perturb the outcome.

## Space Age follow-up registered before the new games

In the Earth game on 48108, four completed docks per player produced
no observed fleet by minute 30. A diagnostic run exposed ten waiting
corvettes per player by minute one. The first samples with a finished
dock showed just 85 and zero gold, below the price of 200 gold and
200 iron. All 775 checks and 957 commands through minute 11 matched
the original. In a pilot holding enough metal for one ship, combat
ships appeared at minutes six and nine. The existing [production
test](../../tools/classic_ai/space.py) on seeds 2 and 5 across five
planets improved from 19 to 20 players with a combat ship. Keep these
as development cases.

Freeze the release at `3287277b25` against the same release with only
`purchasing.lua` replaced (SHA-256
`b89ff2d730111cb18971ccda730c385efefedacca506f8a45540118c3dc01008`).
Hold one requested hull's price in Space Age Deathmatch on space maps
when a space dock exists or is queued. Stop protecting it when a hull
is being trained or alive.

Play both versions on 48201 and 48202 with the production test's
unchanged settings and all five planets. Then play both versions on
48203–48206 using the two active seats from 48108 and a 20-minute
limit. Score each setting separately. The primary question is whether
each player fields at least one corvette, fighter or capital ship by
minute 20. Report carrier-only fleets separately. Compare the same
players at five and twenty minutes for accepted ground training
(non-flying soldiers that move on land), citizen training and errors.
Inspect every new failure. These are production checks. A ship
leaving a dock cannot establish that the AI knows how to win with it.

## Results on the two releases

All **16 games** reached the scheduled limit. No engine or Lua
failure occurred. No side went ten minutes without an accepted
order or a deposit while it had buildings and land workers. The
longest observed gaps were 274 seconds for orders and 450 for
deposits. Both versions built up to four space docks per player
without fielding a combat ship on 48108. That is a production
failure even though the players kept issuing orders and depositing
goods. The activity check also cannot detect a shortage of one
specific resource.

| Seed | Peak step | Peak micro | Naval, previous / current | Air, previous / current |
| --- | ---: | ---: | ---: | ---: |
| 48101 | 846,560 | 86,610 | 5 / 11 | 0 / 0 |
| 48102 | 758,773 | 63,130 | 1 / 9 | 0 / 0 |
| 48103 | 1,115,929 | 99,595 | 12 / 12 | 0 / 0 |
| 48104 | 997,750 | 3,300 | 6 / 6 | 0 / 0 |
| 48105 | 647,325 | 46,710 | 3 / 4 | 0 / 0 |
| 48106 | 1,484,913 | 71,490 | 32 / 32 | 0 / 0 |
| 48107 | 705,821 | 49,305 | 26 / 26 | 1 / 1 |
| 48108 | 1,029,804 | 122,095 | 0 / 0 | 3 / 3 |

Unit counts are the largest single player's count at a regular
simulator sample. The naval category can include economic vessels.
The WW2 start produced no sampled air force and the Digital start
produced very little. We have limited evidence about air combat.

All 16 instrumented repeats matched the original commands and
65,470 simulation checks. The readings cover 40 initializations,
137,278 strategy calls and 575,982 micro calls. Peaks across the two
versions reached 74.2% of the two-million step limit and 40.7% of
the 300,000 micro limit. The historical controller in the release
comparison is a different version with its own budget failures.

## Space production results

| Games | Combat ship by minute 20 | Ground orders by minute 5 | Ground orders by minute 20 | Citizen orders by minute 20 |
| --- | ---: | ---: | ---: | ---: |
| Development, 2 and 5 across five planets | 19 → 20 of 20 | 1,213 → 1,213 | 2,149 → 2,130 | 690 → 680 |
| Fresh, 48201 and 48202 across five planets | 20 → 20 of 20 | 1,384 → 1,384 | 2,355 → 2,355 | 590 → 590 |
| Fresh Earth duels, 48203–48206 | 7 → 8 of 8 | 600 → 599 | 1,108 → 1,094 | 420 → 410 |

Compare the unmodified release with the registered change. Both
players on each map use the indicated policy. Counts are players
or accepted units, with two players per game. No carrier-only
fleet, engine or script error occurred. In the production test the
latest first observation on the fresh maps was at minute seven.
The counts do not show a general increase in fleet sizes.

On 48205 seat two the first 292 simulation checks matched. At
249,080 ms Classic normally paid 180 iron for a Furies mech,
leaving 90. With the change it kept 270 iron, paid for a corvette
at 257,261 ms and had it in play at 300,211 ms. The other three
fresh Earth duels matched the original simulation throughout.
The new fleet on 48205 cost 14 ground training orders and ten
citizen orders across both players by minute 20. Those are later
effects of changing the game. Only the first deferred purchase
can be priced directly.

The same change reproduced all 46,134 simulation checks and 77,047
commands outside its intended setting on 48001, 48006 and 48023
(current seat one against previous), and 48102 and 48106 (all
current seats). Keep this as a narrow correction to opening
production on planet maps. Fleet composition, navigation and
winning with the ships remain separate questions.

## Reproduce

Use the release comparison's `prior` and `current` script directories
and the same binary. Set `data`, `exe` and `runs` to disk paths.
The [coverage runner](../../tools/classic_ai/coverage_check.py)
builds an isolated pair of script namespaces and records the profiles
only in the repeats. To read a previous run add `--read`.

```sh
python3 -IB tools/classic_ai/coverage_check.py "$runs" "$runs/coverage" \
    --exe "$exe" --data "$data" --jobs 2 --profile
```

For the fresh duels put the December 28 release in
`$ships/prior` and that same release with the tested
`purchasing.lua` in `$ships/current`. Run the coverage command
with `"$ships" "$ships/duels"` as the two positional arguments,
omit `--profile` and supply `--seeds 48203 48204 48205 48206`.
For the original production regression use the inactive human seat
and simulator's default tick rate built into `space.py`.

```sh
for version in prior current; do
    python3 -IB tools/classic_ai/pair.py "$ships/$version-scripts" \
        --common "$ships/$version"
    EE_AI_SCRIPTS="$ships/$version-scripts" EE_AI_EXP= \
        python3 -IB tools/classic_ai/space.py "$ships/$version-production" \
        --exe "$exe" --data "$data" --jobs 2 --seeds 48201 48202
done
```

Sum `n` on successful `next.cmd train` events strictly before each
cutoff. Look up `a` in `dbtechtree.csv` by `mID`, then `mUnitClass`
in `dbobjects.csv` by `id`. Count category 5 with `mCanMoveOnLand=1`
and `mCanFly=0` for ground units and the citizen family for workers.
Use the normal fleet report to verify combat ships in play.

## Repeated beaches on 49409

The [patrol check](CLASSIC_FINAL_TARGETS.md#patrol-results) failed
on this Small Islands map from the Bronze start (epoch index 3).
The last call before each interruption suggested builder work or
resource assignment. Replaying the previous mirror from the
opening with additional saves matched every check and command.
From minute 137, group 43 needed a transport for one soldier.
That group alone used more than 1.13 million instructions. From
minute 178 the two later spikes each spent over 1.08 million in
the navy. Both paths rate beaches via
[the shared navy library](../../data/ai/lib/navy.lua).

On all three calls nine of the 13 origins led to tile (42,17).
Each rating looked up 154 or 174 remembered objects there, then
asked for class data again for every object. The first search
actually visited just three distinct shores, the later ones four.
Score each distinct tile once and read each attack value once
per search. Discard both tables after returning, including on a
miss. No changes to sight, hit points, probe order, tie breaking,
allowed instructions or the 45% threshold for starting another
search. Finishing sooner can lead to further decisions that were
previously deferred.

### Development checks

| Player two step in ms | 8,234,621 | 10,697,021 | 10,707,281 |
| --- | ---: | ---: | ---: |
| Previous | interrupted | interrupted | interrupted |
| Each shore once | 1,416,918 | 1,402,472 | 1,519,326 |
| Each class once | 1,430,918 | 1,383,482 | 1,500,591 |
| Both | 1,247,718 | 1,206,572 | 1,323,426 |

These are complete step costs from saved positions, with the
experimental code loaded in the tested seat. At the first
interruption the two changes together recovered an accepted move
for 40 units. The late raid continued to reject the defended
shore. The [search tests](../../tools/classic_ai/beach_search_tests.lua)
cover repeated tiles, unavailable classes, changed improvements,
equal distance and strength, the same column with a different
row, and absent shores. The original fails the repeated-tile
check. A development comparison on 12,000 generated combinations
of remembered defenders and shore returns gave identical tiles
and scores, with 1,823,143 class queries falling to 93,928.

### Landing registration

Check `771054e8ae` against `1f6df8b642` as mirror games on
49701–49708 from `LANDINGS` in
[coverage_check.py](../../tools/classic_ai/coverage_check.py).
Run the two libraries in private namespaces in both seats to
isolate the library change. Also play 49409 again with the original
`76afaa1172` policies on both seats, with and without the library
change, to minute 180. Use the same PGO executable as for the
patrol check and repeat every game with callback profiling.

The primary check is removing the three interruptions from 49409.
Verify the old mirror against the original and inspect the first
changed order. On the fresh maps check interruptions, step costs,
orders, ticks and results. Report any newly changed decisions,
including those made possible by staying under the search limit.
A faster search on identical positions establishes more room in
a step. These runs cannot establish a stronger landing policy.

### Landing results

**Keep the library change.** All three interruptions on 49409
reproduced in both original games. With the change all steps
completed, including the three [saved decisions](#development-checks).
In the complete games the largest completed step fell from
1,957,912 to 1,494,324 instructions. A failed call does not
produce a completion count. Both versions reached the 180-minute
limit. The number of `sea.raid landed` messages went from one to
three.

The first 6,930 checks and 11,283 order receipts matched. At
5,910,731 ms both versions started boarding 12 units for group
25. The cheaper search left time for group 30 to move five
units to (47,95) in the same step. Previously that move waited
1,026 ms. Total step cost fell from 1,677,504 to 1,066,154.
[Army](../../data/ai/classic_lua/army.lua) checks whether 55%
of the budget has been used before processing another group.
The new run diverged long before the original interruption, so
the checkpoint results are the direct evidence for the fix.

All 36 games produced the same checks, orders and results as
their respective ordinary or profiled repeat, including the
interrupted control. On the eight fresh maps neither version
had an error. All remained open at the cutoff.

| Map | Prior peak | New peak | First change in order timing |
| --- | ---: | ---: | --- |
| 49701 | 1,174,433 | 1,149,068 | Identical |
| 49702 | 1,834,903 | 1,834,903 | One unit moved 1,026 ms earlier |
| 49703 | 1,779,334 | 1,545,351 | 30 moved 1,026 ms earlier |
| 49704 | 1,547,832 | 1,299,285 | Nine moved 1,026 ms later |
| 49705 | 1,485,249 | 1,242,347 | 30 moved 5,130 ms earlier |
| 49706 | 1,624,317 | 1,478,892 | Identical |
| 49707 | 1,739,027 | 1,546,942 | Identical |
| 49708 | 1,491,328 | 1,491,328 | Identical |

Through the last step strictly before each game's first different
order, 830 of 126,047 paired step costs changed. Of those, 818
were cheaper and 12 more expensive. Total cost fell by 83,886,834
instructions, 13.2% of the changed steps and 0.26% overall.
Fresh `army.cross` landings rose from 113 to 115. Sea raids
started rose from 34 to 37 while completed landings fell from
22 to 18. Count these as separate event series. Different
scheduling can still hurt a raid. This check establishes no
gain in win rate or overall simulation speed.

To reproduce, use [the coverage command](#reproduce) with
`--seeds 49701 49702 49703 49704 49705 49706 49707 49708`
and `--profile`. Populate each source directory with the
contents of `data/ai/classic_lua` from its registered revision,
plus `lib/groups.lua`, `lib/tactics.lua` and `lib/navy.lua`
from that revision's `data/ai/lib`. For `--seeds 49409` use
`76afaa1172` in both directories, substituting only the new
`lib/navy.lua` in `current`. Keep the interrupted control in
the report.

## When the driver finishes on a sample boundary

A victory can fall just after a 30-second boundary in the
driver's report. The game log may have its last sample in the
preceding interval with no end marker. The check in
[coverage_check.py](../../tools/classic_ai/coverage_check.py)
previously rejected 49246 at 4,230,086 ms. The last samples
for both players were at 4,200,047 ms, a gap of 30,039 ms.
The driver reported first-player victory and second-player
defeat. Its last player frame, final simulation check and game
time all agreed. The profile replay produced the same 4,965
checks and 4,543 commands.

For a gap over 30 seconds accept a natural finish only when
the terminal driver frame has the exact end time, the time is
in the first second of the interval, there is no game-log end
marker and all previous intervals have synchronized samples for
every seat. A time cap still has the original limit. Check the
last simulation tick separately. Do not fill in any missing
income or worker observations. Use only the last common sample
for those comparisons.

Across 343 archived logs from the fixed-site, Space budget
and farmer comparisons the new check accepted exactly one
previously rejected log, the original mirror on 49246. This
audit predates its profiling replay in the archive. The
[tests](../../tools/classic_ai/coverage_check_tests.py) cover
a missing interior observation, a missing player, an incorrect
frame, clock disagreement, a cap and a regular finish.
Keep an analysis without 49246 in the Space budget results.

## A first combat ship in Standard games

The [Deathmatch budget](#space-production-results) does not cover
ordinary starts. On the development Planets Earth comparisons from
49233 to 49256, all 24 seats with the automatic granary budget
ordered docks. Only five reported a combat ship by minute 90,
compared with four for the mirror. Between the first dock order
and the first combat order or finish, only 59 of 4,215 samples had
200 iron. Just 16 had the 200 iron **and** 200 gold for a corvette.

In four selected trials on the granary branch, protecting the
first purchase moved the first corvette on 49233 seat two from
minute 151 to 31. On 49235 seat two and 49239 seat one, the first
orders arrived by minute 40 instead of never. On 49241 seat two
the same orders went out. These are examples of timing. Actual
ships in play are the test.

### Standard ship plan

Freeze `7aadf61d1e` against `87313df88f` without the granary
experiment in either arm. Run `STANDARD_SHIPS` through
[the coverage runner](../../tools/classic_ai/coverage_check.py).
Use 50601–50612, Small Planets Earth, Hard, Space Age, six
Standard Low and six Standard High. Play to minute 90. Check
50613–50616 in Deathmatch and on regular Continental maps.
Expect identical orders there. Use the [fixed opponent procedure](CLASSIC_ROLL_PROTOCOL.md#hold-the-opponent-civilization-constant)
and repeat all three games on each map with callback metering.
Compare first decisions, starting advantages, script hashes,
orders, simulation checks and results. Report any exclusions.

Protect one requested purchase only when there is room, the
home alarm is clear and a finished, idle producer can train the
unit. Require the price within three minutes at current income.
Keep the existing carrier and fighter rule, including release
when training has started. Leave Deathmatch unchanged. The
[purchase tests](../../tools/classic_ai/space_purchase_tests.lua)
cover a busy dock, stalled income, an obsolete class and an alarm
that arrives during the wait.

Primary measure is the share of seats with a combat ship observed
by minute 90 or the earlier finish. Count corvettes, capitals and
fighters. Fleet sightings can include parked fighters. Report
surface hulls and actual combat separately. A carrier alone
cannot pass. Compare both seats within map before combining maps.
Report mean, median, signs and a two-sided sign test. Require more
maps better than worse, remaining positive after dropping the best
map. Check for lost hires, resource starvation, increased citizen
losses and displacement of the army. Compare the raw and
income-adjusted exchange. This can confirm a production fix.
A victory claim needs long games and a separate comparison with
any food changes.

### Standard ship results

**Keep the purchase rule for Standard Space games.** It put
a corvette, capital ship or fighter into play for **20 of 24**
seats, up from four. The difference appeared on both Low and
High resources. Combat effectiveness still needs work. Most
extra aircraft died to missile towers.

The [paired results](results/classic_standard_ships.csv)
follow the plan above. All 48 games repeated with identical
openings, orders, simulation checks and results under the meter
(258,917 checks and 331,410 commands in the originals).
Peak charges were 1,096,370 per strategy step and 106,830
per micro step. No exclusions. All eight control seats matched
their mirrors. On 50605 the earlier finish capped both
comparisons at 78m48s. Every other test reached 90 minutes.
A count below is **seats**, except where marked.

| Through the common finish | Mirror | Protected purchase |
| --- | ---: | ---: |
| Combat ship by 60 minutes | 4 | 16 |
| Combat ship by finish, Low | 2/12 | 11/12 |
| Combat ship by finish, High | 2/12 | 9/12 |
| Surface combat ship | 1 | 4 |
| Fighter, including parked | 4 | 17 |
| Carrier | 9 | 21 |
| Fighter seen outside after parking | 4 | 14 |
| Surface combat ship or observed fighter departure | 4 | 17 |
| Space combat ship credited with a kill or lost to the enemy | 3 | 13 |
| Space combat ship credited with a kill | 3 | 6 |

On the primary measure 11 maps improved, one tied and none
fell. Mean gain per map was 66.7 percentage points, median
50, two-sided sign test 0.001. Removing the best map left
63.6 points. A carrier by itself earned no credit.

A further 21 instrumented replays covered every tested seat
with a fighter in a fleet census. Each reproduced its original.
The [flight meter](CLASSIC_AIRCRAFT.md#check-before-rollout)
saw 11 of 11 parked fighters leave in the mirror and 30 of 37
with the rule. All observed departures moved. Seven and 26
respectively appeared in an enemy hit report. An unmetered
seat has no observed departure. Leave its flight figures blank
rather than inferring what happened between fleet censuses.

### What the first ship cost

| Combined over the 24 seats | Mirror | Protected purchase |
| --- | ---: | ---: |
| Orders for carriers / fighters / corvettes | 13 / 11 / 2 | 28 / 38 / 4 |
| Catalog price of those orders | 9,850 | 26,100 |
| Replacement value of units killed by the fleet | 850 | 2,595 |
| Replacement value of fleet losses | 2,100 | 9,100 |
| Fighters lost to missile towers / all fighter losses | 5 / 6 | 22 / 26 |
| Enemy workers killed by the fleet | 1 | 1 |
| Citizen hires by minute 30 | 1,572 | 1,571 |
| Land workers alive at minute 30 | 1,593 | 1,593 |
| Land workers alive at last census | 1,378 | 1,389 |
| Citizen deaths to the enemy | 910 | 952 |
| Army at last census | 899 | 808 |
| Gold and iron deposited by workers | 493,953 | 492,700 |
| Worker deposits excluding wood | 586,644 | 588,267 |
| All food credits including automatic harvests | 418,583 | 427,827 |
| All credits excluding wood | 1,006,477 | 1,016,719 |
| Wood added to stockpiles | 522,215 | 512,391 |

One of the 26 losses had no credited enemy. The 25 others
include two to anti-aircraft tanks and one to a fighter as
well as the 22 to towers. No capital ships were ordered.
Count active deaths, including engine callbacks outside the
normal strategy step. On 50608 a worker entered a building
while still carrying a fighter as the last attacker. Excluding
that off-map event leaves ten actual fleet kills against eight.

Army size fell on seven maps and rose on five. On Low it fell
from 516 to 394, on High it rose from 383 to 414. Citizen losses
fell from 432 to 380 on Low and rose from 478 to 572 on High.
The raw military exchange across **all** forces rose by 14,410,
with seven maps up and five down. Weighting it by actual deposits
gave +14,491. Removing wood accumulation gave +12,298 and
removing all stockpile growth gave +16,567. Neither the aggregate
exchange nor the production check establishes a win advantage.

In the table file, `a_` is the mirror and `b_` the changed
seat. Times are game milliseconds. `through` caps orders and
deaths. `census_ms` is the last common sample for stock and
deposit comparisons. Use `credit_metal`, `credit_nonwood`
and `by_deposits` for delivery-based results. The shorter
`metal`, `nonwood` and `relative` fields use the old census
income measure. `fleet_hurt_value` includes citizens.
`ship_value` counts military victims only. `flight_meter`
records whether a repeat supplied the five-second observations.

### Counting production on automatic farms

The tested simulator predates `d9257d8250`. Its `got` field
includes every positive credit, including harvests and refunds.
The worker delivery trace has **zero food** for both groups in
this Space sample. Substituting worker deposits for production
drops 418,583 and 427,827 food credits respectively, including
the direct [robotic harvest](../../crates/ee_sim/src/units/classes/update_steps.rs).
The delivery comparison above measures just part of each economy.

As a second calculation, include all positive credits on both sides.
Those totals were 2,047,327 and 2,047,690 for the tested seats.
The income-adjusted exchange changed by +20,244. Subtract each
side's positive stock growth, capped per resource at income.
Removing wood alone gives +20,442, removing wood and food
gives +16,481 and removing all five gives +19,275. In the data,
`census_credit` covers all five, `census_fo_saved` and
`census_wo_saved` are additions to food and wood stocks, and
`census_rel_less_timber`, `census_rel_less_two` and
`census_rel_less_total` are the three adjusted exchanges.
Refunds and harvests cannot be separated from these old credits.

For fresh runs [coverage_check.py](../../tools/classic_ai/coverage_check.py)
now reports `credits_*` as the sum of the interval readings
and `collected_*` from the last cumulative statistic at the
census. The latter includes automatic harvests and delivery bonuses
and excludes refunds. It stays blank on older logs. Compare
collection at the same game time. Use the delivery log when
following one worker, a specific resource drop or a bonus.

## Next tactical tests after Industrial

### Which transports can sail?

In `21054fbfe4`, Classic's three users of a dock crossing ask for
transports in the sea domain. The shared query covers several kinds
of transport. The previous ferry planner selected the first helicopter
in the [mixed fleet test](../../tools/classic_ai/naval_transport_tests.lua).
It now selects the unoccupied ship, leaves the vessel in another
crossing alone and reports a shortfall to purchasing if no ship is
available. The test also checks the landing party and army crossing.
The shared query still returns every domain for existing callers
such as Age of AI.

### Getting the whole force ashore

In `1ac2c9967a`, Classic uses the passenger's actual boarding flags
and transport size for army crossings, sea raids, pickup and worker
ferries. Build the new simulator for these class fields. On older
hosts the scripts can still run with the old one-place estimate.
Ships with cargo are left alone. Load the largest passengers first
and retain their places when a boarding order needs to be repeated.
A ship listed as capacity 14 can carry fourteen Marines or seven
M1A1s. A successful `ai.load` for fourteen tanks previously hid the
seven left behind.

The shared landing routine now unloads on the chosen island. It
prefers a point just inland because the adjoining shallows can belong
to a disconnected land mass. A full ship can remain in the unload
action indefinitely. Check each ship's progress and retry on that
same island if necessary. Clear empty ships out of the way and check
which troops can reach the beach before issuing orders on land.
The group releases the soldiers left at home.

In a first manual test on 12 maps, all 168 tanks boarded but nine
reached the wrong land mass. Keeping retries on the selected island
left six tanks in disconnected shallows. Two tiles inland resolved
the shallows but one ship repeated an order 117 times with seven
tanks still on board. Checking progress and moving the empty ship
away fixed the last blockage.

The [crossing trials](results/classic_pace_crossing_trials.csv)
compare both allocations with the **same corrected unload routine**
on the new simulator. Each seed contributes two unopposed crossings,
one with twelve Bronze catapults and one with fourteen modern tanks.
Each has two transports available and a scout on the destination
island. Count actual surviving passengers on the destination land
mass independently of the landing report. Times are game seconds
from the start, including loading and any wait for stragglers.

| Panel | Allocation | Delivered | Median seconds | Mean seconds |
| --- | --- | ---: | ---: | ---: |
| 12 development maps | Head count | 156 / 312 | 246.5 | 248.4 |
| 12 development maps | Reserved places | 312 / 312 | 94.7 | 94.6 |
| 8 fresh maps | Head count | 104 / 208 | 242.9 | 245.2 |
| 8 fresh maps | Reserved places | 208 / 208 | 89.5 | 91.5 |

On fresh maps the median interval between first and last arrivals
was 4.6 seconds with two ships. Seeds 3531, 3536, 3539 and 3540
lacked two suitable beaches on the same sea and appear as `no_pair`.
The map and simulator are unchanged between arms. The fixture uses
test access to place units and count outcomes. The planner uses the
ordinary player view. These trials cannot measure losses under fire
or tell us when an invasion is worth funding.

To reproduce with the [landing runner](../../tools/classic_ai/battles/landings.py)
and the matching EE-SIM binary, run each panel in a new output directory.

```sh
python3 -IB tools/classic_ai/battles/landings.py --heads --exe "$SIM" --out build/landing-dev \
  --seeds 3501 3502 3504 3505 3506 3507 3509 3510 3511 3513 3514 3516
python3 -IB tools/classic_ai/battles/landings.py --heads --exe "$SIM" --out build/landing-check \
  --seeds 3530 3531 3532 3533 3534 3535 3536 3537 3538 3539 3540 3541
```

`peak` counts the most passengers observed on board together.
`first` and `last` give the first arrival and the time of the
highest delivered count in milliseconds. `reported` is the planner's
claim. `delivered`, `left`, `other`, `aboard` and `lost` partition
the starting force at the last observation. The [unit tests](../../tools/classic_ai/transport_capacity_tests.lua)
cover mixed troops, loading retries, a blocked ship and a partial
arrival after a passenger changes sides.

### Route and timing

**First, a supported landing by sea, helicopter or both.** Can Classic
choose a route, take a defended coastal target and hold it? Include
a trial with roughly ten helicopters. The [unit data](../../data/db/dbobjects.csv) lists capacity
10 on a Chinook or Pegasus, size one on a Sentinel and size two on an
M1A1. Check eligibility, the actual manifest and available population
in each age. Vary the lift around that example.

1. Pick a reachable objective valuable enough to justify the force.
   Strategy decides whether to spend, checks the home guard and can
   cancel the operation. Give tactics the units already paid for.
2. Scout the crossing and the landing area. Get naval guns into range
   with cover where available. Test a clear coast, hostile fighters,
   a concealed missile tower and a submarine threat to the fleet.
   Suppress ground fire that can reach the transports. Air superiority
   alone leaves that fire intact.
3. With contested skies, consider a protected sea crossing. Check
   enemy aircraft, submarines, shore fire and beach access before
   committing. With local air superiority over the route and drop,
   compare the time and exposure of the sea route, a direct helicopter
   lift and a mixed landing. The airlift can secure a beach if the
   heavier support will arrive in time. Leave the transports staged
   when both routes are dangerous. Continue bombardment, change the
   objective or withdraw according to what the fleet can sustain.
4. Assemble safely and land the troops together. Test losing sight,
   losing cover on approach, a blocked unloading site and a recall
   for home defense. Check for a safe diversion or return with cargo.
5. Compare naval, helicopter and mixed approaches with different levels
   of naval gunfire and air support. Keep the landing force and map
   fixed where possible. Match total cost separately, including the
   ships, the wing and lost cargo in the whole-game comparison. Report
   the fraction landed alive, time between first and last unloading,
   troops still fighting together, losses in transit, objective held
   and enemy production denied. Include aborted raids and the troops
   brought home. Start with a handful of paired engagements.

The [sea carrier test](CLASSIC_AIRCRAFT.md#carrier-results) verified more
launches in a small number of games. [Standard space production](#standard-ship-results)
put armed ships into play in 20 of 24 seats. The next tests should
measure the actions after launch. Separate fighter interception from
attacks on missile towers, try submarines against a screened fleet,
and use the actual counter table to test mech escorts against a
mixed force. The [army code](../../data/ai/classic_lua/army.lua)
contains group selection and exclusions for some of these units.
The [first defended crossings](CLASSIC_LANDINGS.md) measured delivery
and losses on all three routes. Choosing and funding the force in a
regular game remains a separate test.

## Buying ships after a dock upgrade

In `2187d36a6b` a Digital player kept ordering the Atomic transport
after buying the Gargantua upgrade. In the other direction, crossing
an epoch boundary could request a new hull before its upgrade finished.
The [live class selection](../../data/ai/classic_lua/units.lua) now
checks the same player technology tree used for towers and fishing boats.
The [dock](../../data/ai/classic_lua/ferry.lua) reports that class to
the ordinary purchasing queue for army crossings, raids and worker
ferries. Research, wood, a production slot and construction time still
apply. The [regression](../../tools/classic_ai/transport_upgrade_tests.lua)
checks all five transitions, including Digital, before and after payment
and completion.

### Evidence from two full lobbies

Used the Jan 1 PGO simulator with transport sizes. Replayed Small
Large Islands with two Hard balanced Classic seats, Modern start (#11),
Deathmatch, no cheats, normal fog and 44 PT/s. Compare the first
42 game minutes on both seats, `2187d36a6b` against `4dfeba5537`.
Count accepted transport training and the separate army crossing
messages for boarding and for troops actually ashore. A boarding plan
can lose its ship or finish outside the window.

| Seed | Policy | Paid transports | No ship in five minutes | Groups ordered aboard | Troops assigned | Troops reported ashore |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 48516 | Prior | 0 | 32 | 0 | 0 | 0 |
| 48516 | Live class | 6 | 27 | 6 | 36 | 2 |
| 48517 | Prior | 2 | 13 | 3 | 8 | 0 |
| 48517 | Live class | 4 | 12 | 4 | 12 | 0 |

On 48516 seat two ordered the naval upgrade at 1,062,082 ms. A
diagnostic replay of the prior policy matched all 2,534 checksums
through 36 minutes. At 1,160,362 ms it still selected tech 10028
with a pending order and four docks. That unit was obsolete, while
13095 was available and producible. In the matched comparison the
first 2,190 commands and 1,773 checksums matched. The next change
was an accepted order for 13095 at 1,511,508 ms. Previously the
first transport came at 3,253,431 ms after the next age. On 48517
the first change was also an accepted 13095 at 1,988,064 ms, after
5,317 identical commands and 2,331 identical checksums.

The correction restores the paid option. It has little value alone.
Eight of the ten new-policy boarding plans involved at most five
soldiers. Six transports were lost to enemy fire across the two maps,
including three to submarines. One additional loss had no recorded
attacker. Test which force gets the first hulls and whether the
crossing is safe before sending more.
