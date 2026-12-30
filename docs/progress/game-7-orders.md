# Game seven player controls

## Returning from the pause menu

Escape and the Return to Game button now release the pause requested by
the menu even if the host has yet to apply it. A quick second Escape used
to uncover the HUD while the host still reported a running game. When the
pause arrived, there was no matching resume.

The single-player host now queues the resume behind the pending pause.
The HUD continues to handle an acknowledged pause. A manual F3 pause and
multiplayer pauses are left alone.

To check these paths with the native menu tests, run
`cargo test -p ee_game --lib -- pause_menu main_game_options fast_menu_return`.

## Queuing Granary work

Shift-clicking a Granary now leaves a worker's current job and pending
construction or repair orders in place. The worker heads to the assigned
farm after those jobs, including when a farm still needs construction.
The fallback move or drop-off also respects Shift. An ordinary click
continues to replace the worker's orders.

Run `cargo test -p ee_sim --lib -- smart_farmers farm_assignment_uses shifted_build_repair`
for command tests and
`cargo test -p ee_sim --features test-rng --test standalone_ai -- shifted_granary installed_smart_farmers mixed_shift_repairs`
to exercise the simulation.

## Finishing a line formation

Soldiers could reach their assigned positions and then get pushed out of
line by later arrivals. A soldier drops its active group and goal when it
finishes moving. Checking only the current group missed these early arrivals.

Small land units of the same type under one human player's line order can
now cross near their final positions when both slots have room. A finished
soldier is protected only when its saved slot number puts it at that spot
in the incoming line. The check uses the line's spacing, orientation and
skipped rows. Enemies, units executing a different order and troops still
on the march keep their normal collisions. The maneuver can briefly put
two friendly soldiers in the same place as one files past the other.

The regression sends 23 collidable walkers along a flat route and checks
each assigned slot after everyone settles. The playtest log records the
command but lacks the individual starting positions, so this is a controlled
reproduction. To run the movement and contact checks, use
`cargo test -p ee_sim --features test-rng --test standalone_ai -- human_long_line`
and `cargo test -p ee_sim --lib -- final_line_crossings formations:: pm_tests::`.

In a separate run with the Land Patrolling script, seven flat-ground
setups varied facing, distance, initial spacing and group size. Each
setup ran with both settings of the group movement flag. Counting units
within 0.15 tile of their target at 32 simulation seconds gave these
Long Line results.

| Order | Before | After |
| --- | ---: | ---: |
| Ordinary move | 120 / 177 | 177 / 177 |
| Group move | 105 / 177 | 177 / 177 |
| Computer control, ordinary move | 120 / 177 | 120 / 177 |

Extending the check to 48 seconds allowed the rear rank of the deepest
Loose Line to finish walking. Across all four line presets, 1,416 of 1,416
human-controlled soldiers then finished within 0.05 tile, rounded to
three decimal places. The check covers unobstructed movement only.

## Synchronized play

The order messages and saved data retain their formats. Queued Granary work
and final line positions can change the simulation on a given tick. Keep
all peers on the same build. Replaying inputs on an older build can give
different results.

## Reading the order trace

The human order trace now records Granary assignments and marks queued
build, repair and farm orders with `queued=1`. Multi-building training
retains `target`, `class` and `times` and adds the selected `units`, `classes`
and `ids`. These fields describe the order's recipients. A building can
still decline training if it cannot produce the requested unit.

Run `cargo test -p ee_sim --lib -- multi_building_training` for the trace test.
