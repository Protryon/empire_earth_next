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

## Reading the order trace

The human order trace now records Granary assignments and marks queued
build, repair and farm orders with `queued=1`. Multi-building training
retains `target`, `class` and `times` and adds the selected `units`, `classes`
and `ids`. These fields describe the order's recipients. A building can
still decline training if it cannot produce the requested unit.

Run `cargo test -p ee_sim --lib -- multi_building_training` for the trace test.

