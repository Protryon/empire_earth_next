# Reproduce the worker and repair trials

See the [findings](CLASSIC_WORKERS.md), [positions](classic_worker_trials.csv),
[order counts](classic_mine_orders.csv) and
[experimental patches](../tools/classic_ai/pilots/territory/).

## Reading a playtest

The first command groups kills by distance, counts moving victims, and
locates the worst 30 and 60 seconds. The second identifies individual
repair orders just after the building took damage. Set the player number
to the AI seat in the log.

```bash
python3 -I tools/game_log.py ~/game-2.log --citizen-losses --every 5
python3 -I tools/classic_ai/worker_orders.py ~/game-2.log --player 2
```

The rolling windows include kills at the end and exclude those exactly
one window earlier. Equal counts retain the first maximum. The largest
incident uses the simulator's positive `inc` identifiers for that player.
A long battle can span more than one incident. `doing` describes the first
hit in the trace's record for the victim, `now` its action at death.

The order audit counts a single-worker repair receipt if the building
took a hit from another player less than 30 seconds earlier. The last
individual action is the most recent recorded repair, build, stop, move,
attack or gather strictly before first contact. A death is linked by time,
tile, victim's owner and attacking player. Ambiguous matches are skipped.
When the orders patch is present, the killer and victim IDs must also
agree with a notification in the following 250 ms. The extra group
members have to match the time, first ID, count and command type of the
accepted group order. Construction, repair, stop and individual move
probes log attempts. The individual repair tally uses accepted receipts.

## Rebuilding a trial

Use the [army test setup](CLASSIC_REPLACEMENT_TESTS.md#software-and-starting-positions)
to prepare `exe`, `trial`, `scripts` and `opponent`. The original simulator
in those notes had a load race. Use the release of `9f5b64d4df` with
revision metadata for new comparisons. Keep `EE_AI_EXP=deposits,spending`
set. Copy the later trial runner into the scratch tool tree for shorter
windows. Run the Bash examples from the repository root.

| Seed | Changed seat | End, seconds | Requested save, ms |
| --- | ---: | ---: | ---: |
| 305 | 1 | 6240 | 3400000 |
| 320 | 1 | 6000 | 3167420 |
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
python3 -I tools/classic_ai/worker_orders.py "$trial/audit-$seed/game.log" --player "$seat"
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
The per-order log matches deposits only for the worker and mineral
assigned. Working jobs carried over from a save and future deliveries
after the cutoff are outside these observations. Keep player income
from the game samples separate from these partial assignment totals.
