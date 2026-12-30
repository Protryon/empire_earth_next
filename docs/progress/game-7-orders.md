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

