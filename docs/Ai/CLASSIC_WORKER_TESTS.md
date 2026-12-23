# Reproduce the worker and repair trials

See the [findings](CLASSIC_WORKERS.md), [positions](results/classic_worker_trials.csv),
[order counts](results/classic_mine_orders.csv) and
[experimental patches](../../tools/classic_ai/pilots/territory).
The [targeted withdrawal trials](CLASSIC_TARGETED_RETREATS.md)
use the same order history to measure interrupted gathering and
compare the response of the whole group to a raid.

## Reading a playtest

The first command groups kills by distance, counts moving victims, and
locates the worst 30 and 60 seconds. The second identifies individual
repair orders just after the building took damage. The third measures
recruitment and workforce recovery after the worst minute. Set the
player number to the AI seat in the log.

```bash
python3 -I tools/game_log.py ~/game-2.log --citizen-losses --every 5
python3 -I tools/classic_ai/worker_orders.py ~/game-2.log --player 2 --per-death --interruptions
python3 -I tools/classic_ai/recovery.py ~/game-2.log --player 2 --low-gathering 10
python3 -I tools/classic_ai/territory.py ~/game-2.log --player 2
```

The rolling windows include kills at the end and exclude those exactly
one window earlier. Equal counts retain the first maximum. The largest
incident uses the simulator's positive `inc` identifiers for that player.
A long battle can span more than one incident. `doing` describes the first
hit in the trace's record for the victim, `now` its action at death.
For each worker the simulator starts a new record when the gap between
hits exceeds 30 seconds. This is the contact time in the order report.

The optional [low gathering report](CLASSIC_OUTPOST_REPAIRS.md#when-the-surviving-workers-stop-gathering)
finds Copper and later samples at or below the given percentage
of workers on gathering orders. It includes fishing boats in both
counts. A worker moving under a retreat order can leave a job
without showing up as idle.

Headcount recovery excludes boats. It compares the last sample
strictly before the first kill with the first sample at or after the
last kill of the worst minute. `restored_ms` is the first subsequent
sample back at the previous head count. A missing value means the
threshold was never observed by the cutoff. A five-minute reading
requires five full minutes after the last kill, and uses the sample
nearest that boundary. Orders include all increases to the citizen
queue from the first kill through that reading, or the last available
sample for a shorter log. `n` records the actual increase, while `b`
records the requested batch. Units can be cancelled or killed. The
default technology ID is 1074. Supply `--citizen-tech` for another
database. Only AI seats with command logging provide order evidence.

The territory report reads the decisions present in that version
of the AI. Set `--through-ms` for a common cutoff. Missing sections
mean no matching events were recorded.

- `repair_waits` counts decisions, distinct buildings and the
  reasons for postponing. An exposed trip has no threat at the
  destination. The other two categories require a local threat and
  distinguish absent guards from insufficient guards. With building
  loss events, `later_losses` counts subsequent losses of those
  exact buildings, regardless of cause.
- `tower_sites` counts choices for a particular crew, distinct
  resource targets and choices followed by a guard tower start in
  the same update. A start does not establish completion.
- `guard_towers` follows each [confirmed foundation](#what-happened-to-the-tower-foundations)
  into combat. The first hit taken and the first damage inflicted
  are separate observations.
- `response` comes from the two militia range probes. It separates
  attacks 12 to 24 tiles from town from more distant attacks. Here
  a covered site has a tower in range of the victim. A covered road
  also has a tower in range at each sample back to town.

On the second human playtest the AI lost 40 land citizens to combat
from 92:02.617 to 93:00.692. The land count fell from 42 to four.
Ten citizen orders were accepted at 93:16.642, all at building
33554563. That building had already been hit and was still taking
damage afterward. The last sample was only 29.325 seconds after
the last kill in the window. There is no five-minute observation.

The order audit counts a repair assignment per worker if the building
took a hit from another player less than 30 seconds earlier. Starting
with `584845b47a` the simulation writes a victim ID on citizen deaths.
For accepted group orders involving a land citizen it records the
actual selection on one or more `next.members` lines. The reader checks
the player, time, command, count, first member and checksum of the
ordered IDs against `next.cmd`. A partial or mismatched group is an
error. It never assigns everyone on an incomplete list to the job.

`accepted_commands` summarizes the last move, attack, stop, gathering,
build, repair, wall or garrison order strictly before first contact
and before death. `moving_at_death` restricts the latter to victims
whose action at death was movement. `group_move` says only that the
move involved multiple units. An evacuation is one possible reason.
An unknown first hit time excludes a death from `before_contact`.
`--per-death` adds individual casualties with the two receipts, each
including command time, size and arguments. For moves, `a` and `b`
are the destination tile. For repair, gather and attack, `a` is the
target ID. A later command can supersede an earlier order.

For a repair or construction order before contact, `site.id`
identifies the building. A build receipt carries the foundation
in `b`. The site record counts earlier accepted orders to that
ID and gives the age of the last observed hit strictly before
dispatch. A later loss with the same ID supplies the class,
coordinates and completion state at loss. When that ID never
appears in a loss record, the building's fate is unknown.
`own` counts friendly soldiers within ten tiles at death and
`tower` is the distance to the nearest completed armed tower.
Both can change while a worker travels. The [outpost investigation](CLASSIC_OUTPOST_REPAIRS.md#how-we-identified-the-buildings)
shows how to cross-check the IDs against a saved position when
the loss log leaves the building type unknown.

`withdrawals` counts a subset of those same orders. The reader checks
the seat, time and accepted size and requires adjacent log events for
that player. In `militia.lua` the decision `militia run` comes just
before the move. The danger zone check (`flee`) and the enemy tower
check (`tower.recall`) print immediately afterward. The corresponding
values of `withdrawal` on an individual receipt are `militia`,
`danger_zone` and `enemy_tower`. A failed order or a different count
does not label a withdrawal. An unmarked move has unknown purpose.

`--interruptions` includes workers who survived. Each section counts
distinct workers and individual selections in confirmed withdrawals.
A worker in three moves counts once in `workers` and three times in
`identified`. A move with no group roster adds its size to
`unidentified`. Only identified selections enter the other counts.
The same worker can appear in more than one section.

* `repeat` counts selections within 12 seconds of the last identified
  withdrawal of that worker for any reason, even with intervening jobs.
* `quick_recall` counts those whose most recent identified command was
  to gather, at most three seconds earlier. Both orders were accepted.
  This does not establish how far a worker actually walked.
* Of those quick recalls, `recent_hit` counts those with a logged
  hit on that worker in the preceding three seconds, including the
  recall time. `no_delivery` counts those with no deposit by the worker
  from the gather order through the recall, including both endpoints.
  It is null if the player has no deposit records. Enable
  `EE_AI_EXP=deposits,spending` to collect them. A delivery could
  include resources the worker was already carrying.

`quick_recalls` lists the individual selections in time order
when `--interruptions` is on. `gather_ms` and `target` identify
the earlier gather order. `ms`, `reason` and the requested tile
`x`, `y` refer to the withdrawal. Use the worker ID to match
the two receipts. `recent_hit` and `no_delivery` use the intervals
above. The [job and recall probes](CLASSIC_RECALLS.md) add the
worker's position at each step to a replay.

History begins at the first record in the log. Earlier orders, including
orders before a load, are unknown. For older logs, check `unidentified`
before interpreting the counts.

Add `--withdrawals` to `territory_rows.py` for the same measures
through the last common sample of each comparison. The three
`_selections` columns for militia, danger zones and towers include the
unidentified selections. The CSV leaves `repeat`, `quick_recall` and
`recent_hit` blank if any withdrawal group lacked its roster.
`activity_samples` counts samples from Copper onward with a positive
worker count, including boats. `low_10`, `low_25` and `low_50` count
the samples at or below each percentage gathering. They overlap.

Older logs can link a death by time, tile, victim's owner and attacking
player. Ambiguous matches are skipped. With the orders patch the killer
and victim IDs must also agree with a notification in the following
250 ms. The patch records the intended militia groups. Individual
construction, repair, stop and move probes log attempts. The repair
tally uses accepted receipts. Only logs with explicit victim IDs
provide the `accepted_commands` and `casualties` sections.

## Rebuilding a trial

Use the [army test setup](CLASSIC_REPLACEMENT_TESTS.md#software-and-starting-positions)
to prepare `exe`, `trial`, `scripts` and `opponent`. The short trials
here use the release of `9f5b64d4df` with revision metadata. Use
`105baf42b0` or later when making new saves so they retain the blocker
on a moving unit. Keep `EE_AI_EXP=deposits,spending`
set. Copy the later trial runner into the scratch tool tree for shorter
windows. Run the Bash examples from the repository root.

| Seed | Changed seat | End, seconds | Requested save, ms |
| --- | ---: | ---: | ---: |
| 304 | 1 | 6000 | 3540000 |
| 305 | 1 | 6240 | 3400000 |
| 309 | 1 | 5700 | 3050000 |
| 311 | 1 | 5520 | 3050000 |
| 320 | 1 | 6000 | 3167420 |
| 324 | 1 | 6000 | 3046542 |
| 325 | 1 | 6000 | 3406621 |
| 1627443 | 2 | 6000 | 3150000 |

```bash
git archive f05af106cd tools/classic_ai/{copper,local_trial}.py |
    tar -x -C "$trial/tools-root"
base="$trial/shore/classic_lua"
patches="$PWD/tools/classic_ai/pilots/territory"
seed=325
seat=1
end=6000
at=3406621
options=(--random-civ)
if [[ "$seed" == 1627443 ]]
then
    seat=2
    options=(--opponent-civ "Byzantine Rome" --resources high --local-player-limits)
fi
src="$trial/live-$seed"
python3 -I "$scripts/local_duel.py" "$src" --exe "$exe" --seed "$seed" \
    --incumbent "$opponent" --candidate "$base" --candidate-seat "$seat" \
    --seconds "$end" "${options[@]}" --verify-save-at-ms "$at"
```

Use the matching parameters from the table for each seed. Every game
starts in Prehistoric. Only branch from a save that verified both
players and the rest of the uninterrupted checksum trace.

```bash
run_worker_trial() {
    local name=$1 stop=$2 dir file
    shift 2
    dir="$trial/scripts-$name-$seed"
    mkdir "$dir"
    cp -R "$base" "$dir/classic_lua"
    for file in "$@"
    do
        (cd "$dir" && git apply --whitespace=error "$patches/$file.patch")
    done
    python3 -I "$scripts/local_trial.py" "$trial/$name-$seed" --exe "$exe" \
        --source "$src" --at-ms "$at" --incumbent "$opponent" --control "$base" \
        --candidate-seat "$seat" --candidate "$dir/classic_lua" --until-seconds "$stop"
}
run_worker_trial audit "$end" orders roads
cmp "$trial/audit-$seed/ticks" "$src/resume-$at/ticks"
python3 -I tools/classic_ai/worker_orders.py "$trial/audit-$seed/game.log" --player "$seat" --per-mine
run_worker_trial exposed "$end" measure_repairs exposed
run_worker_trial hire 5400 hire
```

The `orders` probe also reports `wood` and `wood_near_withdrawal`.
The second group includes accepted orders to trees within ten tiles of
a militia evacuation's origin in the preceding 30 seconds. The script
adds a danger zone there even if the move fails. The log cannot recover
zones created before the save or by other triggers. These are orders,
so a worker can appear more than once. Count matching wood deposits
until the next recorded job, death or cutoff. The first load may have
been in hand already. If the seat has no deposit trace, the delivery
counts are unknown.

The capacity pilots predated the corrected build. The original pilots
used the previously verified `6dc263659a` checkpoints, with the shoreline
fix present in the changed seat. The comparison here uses `80fcb09bd5`
for the control as well. The two controls matched up to the first
capacity change. We checked the order probes against the corresponding
unmodified traces. A difference in control on 305 late in the game
changed the reference loss count. Do not reuse a checkpoint across
different binaries in the trial runner.

### Patches in application order

| Position label | Patches | Effect |
| --- | --- | --- |
| `capacity` | `capacity` | Add accepted mineral orders for unembarked citizens moving with no target to the cached assignment count. |
| `one_pass` | `capacity` with the time limit below | Restrict the diagnostic to the first changed assignment cycle. |
| `home_mine` | `home_mine` | Use an idle worker within 24 tiles at a previously staffed home mine after a confirmed miner loss. Require demand, a built drop site and the ordinary danger checks. |
| `hire` | `hire` | After a minute of an unfunded workforce deficit with an idle producer, let a replacement use the epoch reserve. |
| `batch` | `hire batch` | Start that minute only at a deficit of at least six. |
| `evacuees` | `evacuees` | Keep recently withdrawn idle workers inside an active flee zone out of new gathering jobs. |
| `zone` | `evacuees zone` | Include all idle workers inside the zone. |
| `exposed` | `measure_repairs exposed` | Hold a repair outside continuous tower coverage when local enemies outnumber support and the worker is over eight tiles away or there is no support. |
| `long_walk` | `measure_repairs long_walk` | Require a trip over 12 tiles and a local numerical disadvantage outside continuous tower coverage. |
| `outpost` | `measure_repairs outpost` | Require a building beyond 24 tiles, a walk over eight tiles, a gap in tower coverage and either a local disadvantage or an exposed trip with no support at the site. |
| `after_loss` | `after_loss` | Hold a walk over eight tiles if the previous repairer disappeared within three minutes and an armed enemy is visible within ten tiles of the building. |
| `wall_radius` | `wall_radius` | For walls and gates beyond 24 tiles, restrict help to idle workers within eight tiles. |
| `wall_fire` | `wall_fire` | Hold trips over eight tiles to a wall or gate near a visible armed enemy. |
| `wall_location` | `wall_location` | Decline wall construction when its midpoint exceeds 24 tiles and no tower is within ten tiles. |

For `one_pass` add `view.time <= 3610000 and` on 305 or
`view.time <= 3743000 and` on 1627443 before the epoch check in
`capacity.patch`. These times isolate decisions in diagnostic games.
They are never used in a strategy. For order counters with the cap,
apply `orders` and then `counted_orders`, run `worker_orders.py` with
`--capacity-patch` and compare its ticks with `capacity` alone. For the
ordinary counter run use `orders roads`, as in the example above.

The repair measurement counts visible armed enemies other than citizens
and fishing boats within eight tiles of the building. Support counts
reachable armed land soldiers within eight tiles and up to two towers
whose range includes the site. It does not assess unit matchups.
`measure_repairs` in isolation made no changes to any of the four
replays.

### Reading the tables

`classic_worker_trials.csv` orients each row toward the changed seat.
For seat two, swap the friendly and enemy values in `positions.csv`
and reverse both exchange signs. The control is stored once per map
and sample horizon. Match by both `seed` and `last_sample_ms`.
`hire` and `batch` use minute 90 on 320 and 325. So does `home_mine`
on those two maps. All other rows use the full pilot window.
`peak30` and `peak60` count combat deaths in the worst rolling windows.
`moving` counts movement at death among confirmed kills by the opponent.

In `classic_mine_orders.csv`, `checks` excludes the load record.
`route_` columns are a subset of the mineral assignment counts. They
cover estimated paths that come within eight tiles of a visible armed
enemy, including at either endpoint. A trip with no returned path is
counted separately. A blank value means the instrument was absent.
The per-order log matches deposits only for the worker and resource
assigned. Working jobs carried over from a save and future deliveries
after the cutoff are outside these observations. Keep player income
from the game samples separate from these partial assignment totals.

The [site rows](results/classic_mine_sites.csv) use the `mine_sites` array
from `--per-mine` on the four control logs with `orders roads`.
Keep seed and seat with every row. A target ID has meaning within
one game. Distance bands compare squared tile distances to 12 and
24 tiles. The `route` label means every sampled point from town had
one tower in range or at least two reachable armed land soldiers
within eight tiles. This includes temporary protection. The `site`
label means the destination met that condition but the route had a
gap. `exposed` means the destination lacked that support. The
`route_threat` column checks visible armed enemies within eight
tiles of the trip from the citizen's own position, including both
ends. Missing routes remain unknown.

`returning` requires an earlier recorded flight or death during
an assignment to that patch, within 90 seconds. The count of
different workers is local to each row. Workers can occur in
several rows. `later_credited` removes the first load of each
assignment. `open_orders` counts jobs still open at the end of
the log. `died` counts deaths that ended the job. Independently,
`death_within_minute` associates each recorded death with the last
mineral dispatch within 60 seconds, even if another order intervened.
The time is the notification time, which can trail the hit by one
AI update. Never add the two death columns together.

## Reproducing the territory tests

Use the setup and `run_worker_trial` above. The [pilot CSV](results/classic_territory_trials.csv)
includes one control per distinct seed and last sample. Pair on both
columns as an early defeat shortens the interval. The common cutoff
applies to scores, casualties and surviving units. The outcome and end
time are for the entire game. The four main maps are 305, 320, 325
and 1627443. The two repair finalists and the tower request also
ran on the other four short maps.

| Label | Patches in order | Maps |
| --- | --- | --- |
| `long_walk` | `measure_repairs long_walk` | All eight |
| `outpost` | `measure_repairs outpost` | All eight |
| `wall_step` | `wall_step` | 304, 305 and 325 |
| `protection` | `protection` | Four main |
| `counted_protection` | `protection counted_protection` | Four main |
| `road_risk` | `protection road_risk` | 325 and 1627443 |
| `crossing` | `protection road_risk crossing` | 325 and 1627443 |
| `change_worker` | `protection road_risk change_worker` | 325 and 1627443 |
| `first_return` | `protection two_returns first_return` | 320, 325 and 1627443 |
| `two_returns` | `protection two_returns` | 320, 325 and 1627443 |
| `wood` | `orders wood` | Four main |
| `keep_going` | `keep_going` | Four main |
| `detour` | `detour` | Four main |
| `guard_request` | `guard_request` | All eight |
| `compact_farms` | `tower_orders crew_guard compact_farms` | 305 and 325 |
| `sectors` | `tower_orders crew_guard sectors` | 305 and 325 |
| `threatened_fields` | `tower_orders crew_guard threatened_fields` | 305 and 325 |
| `assembly` | `assembly` | 309 and 1627443 |
| `land_patrol` | `land_patrol` | 305 and 325 |
| `extend_response` | `outpost_trial extend_response` | Four main |
| `local_response` | `outpost_trial extend_response local_response` | Four main |
| `combined` | `outpost_trial guard_request land_patrol` | Four main |

For example, compare the `wood` patch with the instrumented control.

```bash
run_worker_trial wood "$end" orders wood
python3 -I tools/classic_ai/worker_orders.py "$trial/wood-$seed/game.log" --player "$seat"
```

For the Copper wall check use `run_worker_trial wall_step "$end" wall_step`.
Run `lua "$patches/wall_step_tests.lua" "$trial/scripts-wall_step-$seed/classic_lua/walls.lua"`
on one of the three patched copies. Compare the first `player=1`
combat death from `game_log.read` with `d` in 0 through 12 on
each side. `wall.exposed` counts rejected stretches. The planner
can reconsider a stretch.

The [wood ledger](results/classic_wood_orders.csv) uses `orders roads`
for the control and `orders wood` for the candidate. The `recent_`
columns come from `wood_near_withdrawal`. The two repair probes log
`J.maintain` for each available worker and building pair considered.
The three `guard` fields give towers, nearby reachable troops and
visible threats. `home` and `travel` give the counts of unprotected
samples, samples near a threat, total samples and samples outside
tower coverage. `home` starts at town, `travel` at the worker.
`hold=1` leaves the worker available.

Use the standalone patches `long_walk_trial` and `outpost_trial` to
run the same decisions without the diagnostic work. They skip route
lookups that cannot affect the decision. On 325 the optimized and
instrumented versions matched all 3,038 communication ticks for each
rule. Exercise the actual repair function from each copy of `civ.lua`
in Lua 5.4 using the following commands after setting the seed to 325
and preparing its control.

```bash
for name in long_walk outpost
do
    run_worker_trial "$name" "$end" measure_repairs "$name"
    run_worker_trial "${name}_trial" "$end" "${name}_trial"
    cmp "$trial/$name-$seed/ticks" "$trial/${name}_trial-$seed/ticks"
    for policy in "$name" "${name}_trial"
    do
        lua "$patches/repair_tests.lua" "$name" "$trial/scripts-$policy-$seed/classic_lua/civ.lua"
    done
done
```

To read `military_exchange`, subtract own military losses from
enemy military losses at the units' resource costs. For
`net_advantage` subtract the other player's net from the changed
player's net. Net is recorded gathering minus military, worker and
support losses. Check the actual building count separately. Sum
each map's worst 30-second or 60-second combat losses only after
finding the maximum in that game. `moving` counts combat deaths
with a move order at death.

Use `territory_rows.py` on the resulting trial folders while their
source duels are available. The program finds the verified control
matching the checkpoint in each trial configuration. Supply one
`--trial` per folder, including when collecting several maps.
The example uses two policies from seed 325.

```bash
python3 -I tools/classic_ai/territory_rows.py \
    --trial long_walk "$trial/long_walk-$seed" \
    --trial outpost "$trial/outpost-$seed" > "$trial/repairs.csv"
```

The CSV gives the changed player's result, both economies and
armies, losses, fields and the recovery report through the shared
sample. `first_ms` and `last_ms` bound the worst minute's kills.
`tail_gathered` sums the complete sample intervals in the last
roughly five minutes, with actual duration in `tail_ms`. The first
sample at the boundary supplies the starting time. Income in that
sample belongs to the previous interval. A blank building breakdown
means its notifications did not reconcile with the sampled total.
The same game can have different control windows across policies.

## Tower placement and construction losses

Run the four tower comparisons on 304, 305, 311 and 325 with the
same `src` and `at` as the short repair pilots. Check that the
observer alone preserves the control. The queue tests include a
crew leaving while it waits, duplicate requests, the fallback site
and the pre-Copper and Deathmatch exceptions.

```bash
run_worker_trial tower_orders "$end" tower_orders
cmp "$trial/tower_orders-$seed/ticks" "$src/resume-$at/ticks"
run_worker_trial crew_guard "$end" tower_orders crew_guard
run_worker_trial crew_site "$end" tower_orders crew_guard crew_site
cmp "$trial/crew_guard-$seed/ticks" "$trial/crew_site-$seed/ticks"
run_worker_trial guard_request "$end" guard_request
cmp "$trial/crew_guard-$seed/ticks" "$trial/guard_request-$seed/ticks"
run_worker_trial route_site "$end" tower_orders close_gap route_site
for name in tower_orders crew_guard crew_site route_site
do
    python3 -I tools/classic_ai/territory.py "$trial/$name-$seed/game.log" --player "$seat"
done
for name in crew_guard crew_site guard_request
do
    dir="$trial/scripts-$name-$seed/classic_lua"
    lua "$patches/tower_tests.lua" crew_guard "$dir/build.lua" "$dir/econ.lua"
done
lua "$patches/tower_tests.lua" close_gap "$trial/scripts-route_site-$seed/classic_lua/build.lua"
```

The earlier `close_gap` pilot on 304, 311 and 325 omits the last
patch from `route_site`. Its single-tile clearance tests shared the
16-call budget with wide searches. `crew_site` and `route_site` check
their fixed shortlist of individual tiles directly with `max = 0`.
The standalone `guard_request` keeps the direct tests and drops the
extra instrumentation. On 325 use the additional checks below.

```bash
run_worker_trial compact_farms "$end" tower_orders crew_guard compact_farms
lua "$patches/compact_farms_tests.lua" "$trial/scripts-compact_farms-$seed/classic_lua/build.lua"
run_worker_trial land_patrol "$end" land_patrol
lua "$patches/patrol_tests.lua" "$trial/scripts-land_patrol-$seed/classic_lua/army.lua"
```

For the assembly test use 309 or 1627443.

```bash
run_worker_trial assembly "$end" assembly
lua "$patches/assembly_tests.lua" "$trial/scripts-assembly-$seed/classic_lua/army.lua"
```

`G.request` logs the worker count and resource. `G.start` requires
an accepted tower order. `labor` gives gatherers, gatherers in range
and those outside existing tower coverage in range of the proposed
tower. `G.crew` checks the first staffed resource of each kind found
in an active centre inside the claim, once per ID per start. `guarded`
means a built tower covers the patch. The two `gap` values are
uncovered samples from town before and after the placement, with
−1 for an unknown path. The observer uses the actual radius of each
existing armed tower and the candidate class radius for the new one.

For new position reports, [local_bank.py](../../tools/classic_ai/local_bank.py)
counts `cp building.lost` at the actual removal time, including
unfinished structures, both farm types and both Granary types.
When an order and the final sample share a timestamp, the order
in the log matters. In the High rematch, seat one had lost seven
buildings at 5,430.050 seconds. Classic then deleted an unfinished
Town Center before the clock advanced. The eighth removal belongs
to the next interval.

Older logs have only `next.event kind=unit_lost`. These arrive
in batches at the next AI update. A notification may arrive after
a save for a loss before the save, or after a cutoff for a loss
inside the window. Use one source per seat. Leave the breakdown
blank if it disagrees with the game's total. An explicit zero
total means there were no losses to classify.

For the [farm damage table](results/classic_farm_damage.csv), rerun both
policies using a build that includes `33962617ba` and pass
`--through-ms` with the common `last_sample_ms` to `territory.py`.
Group `b_farm` and `b_robotic_farm`, the two Granary types, and
all other buildings. Check totals against `lost_buildings` in
`positions.csv`. The historical audit also replayed all eight old
saves with the added logging and checked that their entire tick
files matched. The [location table](results/classic_farm_locations.csv) uses
`game_log.field_summary` for first plantings and staffing. Compare
each plot's `d` at loss with the distance from the recorded `base`
to each new Granary, rounded down. The town tile stayed fixed in
the tower observations of each game.

## Sixteen independent positions before Copper

The [replay list](results/classic_territory_replays.csv) gives the actual
save times and first Copper times for seats one and two. An empty
Copper field means that player never reached the epoch. Every game
counts. The initial uninterrupted run of each seed supplied the
earlier Copper time. Request a save 1,000 game ms ahead of it.
The save takes effect on the next communication boundary. In all
16 cases this was one communication tick before Copper.

Use the `105baf42b0` release for this comparison. Recreate the
result with a new set of folders for each simulator build, starting
with the setup above. Keep the scripts from `80fcb09bd5` in seat
one as the control and `2a8b35ede9` in seat two throughout.
For one row in the CSV, set `seed` and `at` to the first two fields.
The historical control on 336 also saved the earlier fight.

```bash
seat=1
end=9000
src="$trial/copper-$seed"
times=("$at")
if [[ "$seed" == 336 ]]
then
    times=(2580000 "$at")
fi
python3 -I "$scripts/local_duel.py" "$src" --exe "$exe" --seed "$seed" \
    --incumbent "$opponent" --candidate "$base" --candidate-seat 1 \
    --random-civ --seconds "$end" --verify-save-at-ms "${times[@]}"
for name in long_walk outpost
do
    run_worker_trial "copper-$name" "$end" "${name}_trial"
done
run_worker_trial copper-guard_request "$end" guard_request
run_worker_trial copper-combined "$end" outpost_trial guard_request land_patrol
if [[ "$seed" == 335 || "$seed" == 339 || "$seed" == 340 ]]
then
    run_worker_trial copper-land_patrol "$end" land_patrol
fi
if [[ "$seed" == 329 || "$seed" == 340 || "$seed" == 341 ]]
then
    run_worker_trial copper-outpost_patrol "$end" outpost_trial land_patrol
fi
if [[ "$seed" == 339 ]]
then
    run_worker_trial copper-tower_patrol "$end" guard_request land_patrol
fi
```

The verified branch is at `resume-$at`. Do not use the shorter
fight diagnostic on 336 for scoring. The same-endpoint rule for
the short trials applies here. The archive digest identifies each
original checkpoint. The verification checks the game itself against
the uninterrupted run made with the same software.

## Starting both sides from Prehistoric

For [the patrol openings](results/classic_patrol_openings.csv) use 329 and
332 with the setup above. Keep `105baf42b0` and change the overlay
before starting. Use `land_patrol` on its own, then with
`outpost_trial`, and play to 9,000 seconds. On 329 also try
`guard_request land_patrol`. The `equal_ticks`
column counts consecutive matching communication ticks against the
original uninterrupted control. The control column gives the number
of ticks available. When comparing to an uninterrupted game with a
save request, remove the input counter from the checksum as in
`copper.compare`.

To score a full bank, let `variant` point to a directory of Classic
modules built in the same way as in `run_worker_trial`. In a fresh
shell after the setup, the following example applies both patches.
Keep each comparison in its own directory. The runner validates the
opponent, both civilizations, starting towns and map settings.

```bash
mkdir "$trial/patrol"
cp -R "$base" "$trial/patrol/classic_lua"
(cd "$trial/patrol" && git apply "$patches/outpost_trial.patch" "$patches/land_patrol.patch")
variant="$trial/patrol/classic_lua"
bank="$trial/opening-patrol"
python3 -I "$scripts/local_bank.py" "$bank" --exe "$exe" --seeds 329 332 \
    --seconds 9000 --random-civ --incumbent "$opponent" --control "$base" \
    --candidate "$variant"
python3 -I tools/classic_ai/territory_rows.py --bank outpost_patrol "$bank" \
    --seeds 329 332 > "$trial/opening-patrol.csv"
```

This last command uses the current reporting code. It checks the
actual sample times and recalculates the two players' scores at the
common cutoff. `cap_` and `enemy_cap_` give the last regular sample
of any game reaching its own time limit. They stay empty on a win
or loss. The final result and epoch timestamps cover the complete
game, so use `epoch` at the shared sample to count towns reaching
Bronze by the cutoff.

### Longer games and independent openings

Prepare fresh overlays from the same `base`. Use the extracted
`scripts` for all the runs and the reporting tools from the current
checkout to read the results. Reduce `--jobs` to fit local resources.

```bash
prepare_classic_variant() {
    local dir="$trial/$1" patch
    shift
    mkdir "$dir"
    cp -R "$base" "$dir/classic_lua"
    for patch in "$@"
    do
        (cd "$dir" && git apply --whitespace=error "$patches/$patch.patch")
    done
}
prepare_classic_variant outpost outpost_trial
prepare_classic_variant guard_request guard_request
prepare_classic_variant tower_patrol guard_request land_patrol
prepare_classic_variant combined outpost_trial guard_request land_patrol
```

For the [six extended games](results/classic_territory_extended.csv) keep
the `105baf42b0` build and the original opponent in seat two. The
campaign ran the control once per seed and reused it across pairs.
The following equivalent commands repeat it for each pair.

```bash
for name in outpost guard_request combined
do
    python3 -I "$scripts/local_bank.py" "$trial/extended-$name" \
        --exe "$exe" --incumbent "$opponent" --control "$base" \
        --candidate "$trial/$name/classic_lua" --random-civ \
        --seconds 10800 --seeds 331 333 334 340 342 343 --jobs 6
done
```

Compare the original 150-minute control's ticks with the extended
control. For each changed policy compare from the original checkpoint
through the last tick of its 150-minute trial. Use `copper.compare`
to skip the input counter. The extension table uses the last regular
sample in each player's `game.log`, including any game that ended
early. Subtract `boats` from `citizens` for workers. The final five
minutes sum the `got` entries after the sample nearest that boundary.

For the following two checks set `exe` to the `33962617ba` release.
Our Linux binary had SHA-256
`a19d871c1594c8e66af60fa8949e5688fe8323eddf21e0c4bcf2442e539e8ed4`.
First, save between the tower request and construction on 333.

```bash
python3 -I "$scripts/local_duel.py" "$trial/queued-tower" \
    --exe "$exe" --incumbent "$opponent" --candidate "$trial/combined/classic_lua" \
    --seed 333 --random-civ --seconds 3600 --verify-save-at-ms 3000000
grep 'p1 .*tower.guard target=302 ' "$trial/queued-tower"/{,resume-3000000/}game.log
```

Then give **both** control players the `80fcb09bd5` scripts and
change seat one only. Every game starts in Prehistoric. The three
policies share a cutoff on each seed. The report rejects mismatched
controls and checks the settings, opponents and civilizations.

```bash
for name in tower_patrol combined
do
    python3 -I "$scripts/local_bank.py" "$trial/holdout-$name" \
        --exe "$exe" --incumbent "$base" --candidate "$trial/$name/classic_lua" \
        --seeds {344..359} --seconds 9000 --jobs 16 --random-civ
done
python3 -I tools/classic_ai/territory_rows.py \
    --bank tower_patrol "$trial/holdout-tower_patrol" \
    --bank combined "$trial/holdout-combined" --seeds {344..359} \
    > "$trial/holdout.csv"
```

The [full openings](results/classic_territory_holdout.csv) keep results
and epoch times through the end of the individual games. Count
`epoch >= 3` at the shared sample for Bronze, `epoch >= 4` for
Dark. For each seed look for the first different tick, then compare
the first changed orders and tower or repair events for player one.
Ignore profile timings, initialization and script loading.

### Following a time limit to 180 minutes

Keep the original openings and scripts. Start again from
Prehistoric with the same build, changing only the time limit.
These are the five seeds on which all three runs reached the
limit and either of these conditions held in the control or
tower and patrol game.

- Either player had fewer than 60 land workers.
- The answer to “Does player one have more military strength
  than player two?” changed between the two games.

```bash
seeds=(345 346 349 352 356)
banks=()
for name in tower_patrol combined
do
    python3 -I "$scripts/local_bank.py" "$trial/long-$name" \
        --exe "$exe" --incumbent "$base" --candidate "$trial/$name/classic_lua" \
        --seeds "${seeds[@]}" --seconds 10800 --jobs 8 --random-civ
    banks+=(--bank "$name" "$trial/holdout-$name" "$trial/long-$name")
done
python3 -I tools/classic_ai/extension_rows.py "${banks[@]}" \
    --seeds "${seeds[@]}" > "$trial/followup.csv"
```

The report checks game inputs, staged scripts and communication
ticks. All `EE-GAME` and `EE-AI` events through the original run
must match in order after excluding profile timings. Time, workers,
army and the last five minutes of income in the
[follow-up file](results/classic_territory_followup.csv) describe
each game at its own last sample. Use the earlier shared cutoff
for economy and loss comparisons.

### Changing the other seat

Start the same maps again with the new tower and patrol code in
seat two. Leave the map, starting towns, civilizations, player
slots and permissions as they were. The original control with
identical Classic scripts on both sides can be reused.

```bash
for seed in {344..359}
do
    python3 -I "$scripts/local_duel.py" "$trial/seat-two/$seed" \
        --exe "$exe" --incumbent "$base" --candidate "$trial/tower_patrol/classic_lua" \
        --candidate-seat 2 --random-civ --seed "$seed" --seconds 9000
done
python3 -I tools/classic_ai/territory_rows.py \
    --bank tower_patrol "$trial/holdout-tower_patrol" \
    --swap tower_patrol "$trial/seat-two" --seeds {344..359} \
    > "$trial/both-seats.csv"
```

`--swap` checks the control and candidate module hashes across
seats and the unchanged opponent in each game. It needs one
matching folder per policy. Each seed gives four rows for the
three games. The two control rows describe the **same match**
from each player's perspective. The earliest last sample now
depends on the control and the two tower games, so it can differ
from `holdout.csv`. Win, loss, net advantage and military exchange
always refer to the seat in that row. Average the two differences
within a seed before comparing maps.

To check the [two-seat results](results/classic_territory_both_seats.csv)
without running the games, run this from the repository root.
The first two numbers on each line are totals over 32 positions.
The next three count maps with a decrease, a tie or an increase.
The last number is the median change per starting position after
averaging within each map.

```bash
python3 -I - docs/Ai/results/classic_territory_both_seats.csv <<'PY'
from collections import defaultdict
import csv
from statistics import median
import sys

maps = defaultdict(dict)
with open(sys.argv[1], newline="") as stream:
    for row in csv.DictReader(stream):
        pair = maps[int(row["seed"])]
        key = row["policy"], int(row["seat"])
        assert key not in pair
        pair[key] = row
assert sorted(maps) == list(range(344, 360))
for pair in maps.values():
    assert len(pair) == 4 and len({r["last_sample_ms"] for r in pair.values()}) == 1
for metric in ("lost_land", "land_combat_deaths", "peak60", "lost_boats", "lost_buildings",
               "lost_army", "military_exchange", "workers", "working", "army", "raids_sent",
               "gathered", "tail_gathered", "net_advantage"):
    old, new = ([sum(int(pair[name, seat][metric]) for seat in (1, 2)) for pair in maps.values()]
                for name in ("control", "tower_patrol"))
    delta = [(b - a) / 2 for a, b in zip(old, new, strict=True)]
    print(metric, sum(old), sum(new), sum(d < 0 for d in delta), delta.count(0),
          sum(d > 0 for d in delta), median(delta))
PY
```

For earlier cutoffs, use the same three games per seed with
`local_bank.paired_folders`. Set `at_seconds` to the smaller of
the desired duration and the shared cutoff in seconds, rounded
down to a 30-second boundary. Set `candidate_seat` to the seat
that changed. Call `territory_rows.orient` with that seat on
each returned row before adding the totals.

### Checking the withdrawal orders

Use the `584845b47a` release and the same `EE_AI_EXP` switches to
recreate each short control from Prehistoric with its verified
save. Use the **unmodified** control on 305, 320, 325 and 1627443.
For 333 run the combined Copper trial with this release as well.
Read only the post-save part of the trace. The control for 1627443
uses player two. All the others use player one.

```bash
log="$src/resume-$at/game.log"
if [[ "$seed" == 333 ]]
then
    log="$trial/copper-combined-333/game.log"
fi
python3 -I tools/classic_ai/worker_orders.py "$log" --player "$seat" \
    --per-death > "$trial/receipts-$seed.json"
python3 -I tools/game_log.py "$log" --citizen-losses \
    --json "$trial/kills-$seed.json"
```

The [five checks](results/classic_withdrawals.csv) also tested the logging
change directly. For this diagnostic we loaded the original verified
saves and scripts in the instrumented build, then compared its output
with the original build. Each complete tick file matched byte for
byte. Across the five comparisons the counts exclude the initial
`LOADED` line. We also matched the order and contents of the old
`EE-AI` events after removing profile timings, new building and
group events and the new victim field. That gave 20,311 matching
ticks and 186,833 matching events across both seats.

`deaths` counts the selected seat's land combat losses in the
replay. The three `before_contact` counts cover those deaths.
The columns from `militia` through `unknown` partition the victims
whose action at death was `move`, using the last accepted order
strictly before death. For a confirmed withdrawal compare its
`ms` to `contact_ms`. Equality counts as `retreat_since_contact`.
`retreat_20_plus` counts those whose final withdrawal order had
`n >= 20`. Several workers can share one order.

A citizen used to populate a building can have an earlier enemy
attacker recorded even when the removal was voluntary. The reports
now exclude both coordinates equal to −10000 from combat counts,
regardless of that attacker. `territory_rows.py` also recognizes
the old score when the excess in both the combat and unlocated
columns exactly matches such entries in the selected log window.
The [pilot](results/classic_territory_trials.csv) and
[Copper](results/classic_territory_validation.csv) rows include
`land_off_map`. Older published experiments elsewhere in this
campaign can still include these removals among unlocated kills.
Worker losses and resource costs use the full number of removals.

### Checking militia destinations

With the same five setups and `log` from above, apply the
`withdrawal` probe last. It prints the ordered group, its goal
and the positions and ranges of raiders seen by the militia.

```bash
if [[ "$seed" == 333 ]]
then
    run_worker_trial exposed_moves "$end" outpost_trial guard_request land_patrol withdrawal
else
    run_worker_trial exposed_moves "$end" withdrawal
fi
probe="$trial/exposed_moves-$seed"
cmp "$probe/ticks" "$(dirname "$log")/ticks"
python3 -I tools/classic_ai/withdrawal_routes.py "$probe/game.log" \
    --player "$seat" > "$trial/routes-$seed.json"
```

For the [archived counts](results/classic_withdrawal_routes.csv) we ran
the probe on the original builds alongside the replay with victim
IDs. To do that, add `--receipts "$log"` to read those IDs and the
accepted commands from the second log. The tool requires identical
tick files. We also compared the original `EE-AI` events in order
with the probe, omitting profile timings and the probe's
`militia.path` and `militia.foes` lines. All 20,311 ticks and
186,833 events matched.

Each `assignments` entry counts one worker in one group order.
For each death, `before_contact` uses the last accepted order
strictly before the first hit in that fight. `moving_at_death`
uses the last order before death for workers still moving.
`before_hit_still_moving` restricts that set to orders that
predate contact. Only militia withdrawals count in these groups.
The [exposure categories](CLASSIC_WORKERS.md#were-workers-sent-through-the-raiders)
partition each group. Missing categories count as zero.

Sum all `repeats` values for the group to count orders within
eight seconds of the worker's previous militia retreat. Take the
`reversal` and `same_goal` entries directly. Use the individual
`crossings_before_contact` records to check each worker's later
orders and how much time passed between the order and first hit.

### Checking the response to a large withdrawal

On a probe with the victim coordinates, the following command works
even if the executable predates group IDs. It verifies the ordered
worker IDs against the move checksum and checks the raider fragments.

```bash
python3 -I tools/classic_ai/withdrawal_routes.py "$probe/game.log" \
    --player "$seat" --group-response 20
```

`orders` counts decisions with at least 20 workers. `selections`
counts one worker per order. `repeat` uses the 12-second militia
recall window and includes a preceding smaller withdrawal.
`within_four` measures distance from the hit. `exposed` includes
the victim and anyone within a raider's weapon range plus two tiles,
with a three-tile minimum. `outside_both` counts selections that
neither rule would make. `gathering_outside_both` limits that count
to workers whose current action was gathering.

`observed` requires a further 12 seconds of AI log. Count an order
once if the defending player hit any of those raiders in the next
four or 12 seconds. The windows exclude the order time and include
the end. `screen` counts a successful dispatch of covering troops at
the decision time. `screen_and_hit` requires both a dispatch and a
hit within 12 seconds. A tower or a unit already fighting could have
scored that hit. Windows for successive orders can overlap.

### Testing replacement fishing boats

Use the `105baf42b0` release with the verified Copper setup for
328 and 338. Set `seed`, `src`, `at` and `seat` for that row. Run
the observer and each of its two variations separately.

```bash
stop=6000
if [[ "$seed" == 328 ]]
then
    stop=6960
fi
run_worker_trial coast_orders "$stop" coast_orders
for name in clear_dock fish_slots
do
    run_worker_trial "$name" "$stop" coast_orders "$name"
done
for name in coast_orders clear_dock fish_slots
do
    lua "$patches/fishing_tests.lua" "$name" "$trial/scripts-$name-$seed/classic_lua"
done
```

In the [results](results/classic_fishing_orders.csv) compare the first
`full_ticks` communication ticks of the original replay with each
short run, omitting the initial `LOADED` record. `equal_ticks` is
the length of the matching prefix. Use the matched positions at
the earlier sample time. The original games continued after the
short trials ended, so outcomes are omitted here.

Count player one's `classic_lua fish.request` events through the end
of each test. `already_enough` counts `have >= safe`,
`all_docks_exposed` counts `clear=0` and `waits` counts `wait=1`.
For the fishing deliveries use the current `local_trial.score`
on each pair of logs. This reads the upgraded classes from the
game database. For example, from the repository root in Bash,

```bash
python3 -I - "$src/resume-$at" "$trial/fish_slots-$seed" "$seed" <<'PY'
from pathlib import Path
import sys
sys.path.insert(0, "tools/classic_ai")
import local_trial
control, trial, seed = sys.argv[1:]
for row in local_trial.score(Path(control), Path(trial), int(seed), local_trial.bank.exchange.prices()):
    print(row["policy"], row["last_sample_ms"], row["fishing_food"], row["lost_boats"])
PY
```

## The second playtest setup with the selected scripts

Use the same `base` and `tower_patrol` directories prepared above,
and the `584845b47a` release with worker IDs. Its Linux executable
here had SHA-256
`7681c216060c5ba4020e8fd99f6b4658a35c646e1cab21c79b5133e7ba0542c1`.
The local computer plays the human civilization with Expansionism
and all six Spearman bonuses. It starts on High resources with
normal fog and garrison rules. Seat two plays Byzantine Rome with
ordinary Classic permissions. Change only seat two. The player's
original log is optional and stays local.

```bash
town="$trial/town-check"
args=(--exe "$exe" --incumbent "$base" --seed 1627443 --seconds 9000
      --opponent-civ "Byzantine Rome" --resources high --local-player-limits)
python3 -I "$scripts/local_duel.py" "$town/control" "${args[@]}"
python3 -I "$scripts/local_duel.py" "$town/tower" "${args[@]}" \
    --candidate-seat 2 --candidate "$trial/tower_patrol/classic_lua"
```

Read the results through the last complete playtest interval
(93:30) and again through the last sample common to both full
games. This gives two views of each run. On either view use
`result` and `end_ms` only for the outcome of the full game.

```bash
python3 -I - "$town" > "$trial/town.csv" <<'PY'
import csv
from pathlib import Path
import sys
sys.path.insert(0, "tools/classic_ai")
import local_bank as bank
import territory_rows

control, tower = (Path(sys.argv[1]) / name for name in ("control", "tower"))
rows = []
for window, stop in (("playtest", 5610), ("paired", None)):
    pair = bank.paired_folders(control, tower, 1627443, bank.exchange.prices(), stop, candidate_seat=2)
    for folder, row, label in zip((control, tower), pair, ("control", "tower_patrol"), strict=True):
        for seat in (2, 1):
            position = territory_rows.describe(row, folder / "game.log", seat, label)
            rows.append(dict(window=window, **position))
out = csv.DictWriter(sys.stdout, list(rows[0]), lineterminator="\n")
out.writeheader()
out.writerows(rows)
PY
```

To check the original setup with `local_duel.compare`, copy
`opening` and `game.log` from each run into a separate temporary
directory. Run `compare` on each copy with the playtest log as
the second argument. Check `same_enemy_civ`, `checked_capital`,
`checked_sites`, `checked_upgrades` and `checked_enemy_upgrades`.
The comparator also checks both starting stocks and the opening
tick. It writes measurements through the end of the shorter log,
so keep the full games' `economy.json` files separate.

## What happened to the tower foundations?

Use the finished games above. The [tower records](results/classic_territory_towers.csv)
cover the whole of each tower and patrol game. The last seed is
the separate playtest setup. Keep that case out of the totals
for seeds 344 through 359.

```bash
python3 -I - "$trial/holdout-tower_patrol" "$trial/seat-two" "$town/tower" \
    > "$trial/tower-results.csv" <<'PY'
import csv
from pathlib import Path
import sys
sys.path.insert(0, "tools/classic_ai")
import territory

first, second, town = map(Path, sys.argv[1:])
columns = ("seed seat start_ms target x y workers id first_hit_ms first_damage_ms "
           "damage lost_ms built_at_loss").split()
out = csv.DictWriter(sys.stdout, columns, lineterminator="\n")
out.writeheader()
def towers(seed, seat, folder):
    report = territory.territory_summary(territory.game_log.path_lines(folder / "game.log"), seat)
    records = report.get("guard_towers", [])
    assert len(records) == report.get("tower_sites", {}).get("starts", 0)
    for record in records:
        out.writerow(dict(seed=seed, seat=seat, **record))

for seed in range(344, 360):
    towers(seed, 1, first / str(seed) / "candidate")
    towers(seed, 2, second / str(seed))
towers(1627443, 2, town)
PY
```

`tower.guard` identifies the target resource and the site selected.
The next accepted `build` command in that update supplies the
foundation ID in `b`. A corresponding `build.start` must name
a guard tower. An unsuccessful command can put a coordinate in
`b`, so the parser discards it.

`first_hit_ms` records the first damage taken by this ID.
`first_damage_ms` and `damage` give the time of its first hit on
an enemy and the sum of enemy HP removed. Projectiles can credit
the launcher. `lost_ms` and `built_at_loss` come from the owner's
loss report. Empty cells mean the event was absent. A lack of
recorded damage leaves open whether the tower was finished,
whether an enemy ever came within range and whether an upgrade
changed its ID. Do not join on location alone. On 345 in seat one,
the log shows two foundations at (67,54) and a Bronze tower lost
there under a third ID.

## Checking live Bronze costs

Use the playtest configuration above, the same executable and
`prepare_classic_variant` from the fresh openings section. The
[observer](../../tools/classic_ai/pilots/territory/bronze_queue.patch)
logs the price returned by `ai.epoch(3)`, the stock in the AI view
and the availability of the advance. Once during each ten-second
interval it logs the queue if an update falls in the first second.
It also logs any funded attempt and the producers considered.

```bash
prepare_classic_variant price_control bronze_queue
prepare_classic_variant price_tower guard_request land_patrol bronze_queue
price_run() {
    local name="$1" seconds="$2" at="$3"
    python3 -I "$scripts/local_duel.py" "$trial/trace-$name" \
        --exe "$exe" --incumbent "$base" --seed 1627443 --seconds "$seconds" \
        --opponent-civ "Byzantine Rome" --resources high --local-player-limits \
        --candidate-seat 2 --candidate "$trial/price_$name/classic_lua" \
        --verify-save-at-ms "$at"
}
price_run tower 4620 4080000
price_run control 5880 5430000
```

We compared the full tick files to the start of each 150-minute
game. All 12,317 ticks matched. We checked all 55,674 original
game and AI events through the probe windows in order. Exclude
profile times, the additional `next.save` messages and the new
`bronze.*` prints. Reload also matched the last 633 ticks with
the tower changes and 526 in the control. The observed prices
apply to this setup. Use the live cost for other rules and
civilizations.
