# Scenario messages in multiplayer

A trigger can wait for dialogue before ending a cinematic. The old simulation asked the local screen whether
the message had closed. A player reading faster or missing a message intended for somebody else could move on
a tick earlier. In the two-seat host-only test the old games first differed at physics tick 244.

## The clock and the audience

In multiplayer every seat queues the same lines. The scenario clock advances the selected line once each tick.
The audience is a mask of player numbers, including player 16. It controls only what the screen shows. A player
can dismiss a line locally and the timer keeps running. Only the host can end a cinematic for the group. When
an OK notice covers the HUD, the host's Escape or F1 sends the same order as the uncovered HUD. Text fields,
questions, paused games and single-player input keep their previous key handling.

The host measures each distinct voice file from its decoded frame count and sample rate, without playing it.
A spoken line lasts for the host's measurement, the screen's 300 ms pause and the duration in the scenario.
A missing or unreadable recording on the host leaves only the written duration. That also applies to text
without a recording. Single-player dialogue still follows its screen.

The loader leaves the measurements in the server session. When everybody has loaded, the host sends them
before the order to show the main screen. Each `VoiceLengths` order (0xb1) carries at most 62 pairs of
little-endian 32-bit words, the effect number and its milliseconds. Only the host slot can supply the table.
Both lobbies already check the build identity.

## Restoring a game

Save version 0.304 appends a presence flag after the mod data. The simulation stores the voice table in effect
order, the audience and length of each queued line, the playing index and the exact remaining milliseconds.
The scenario chunk still owns the text, speaker and file name. The loader checks the paired counts after
reading both chunks, in either order. A new screen gets a fresh receipt while the original timer continues.
A resumed host keeps the table from the save. Earlier saves carry only the old queue. An old queued line has
the written duration and no audience information, so all players see it. The 0.304 writer used
0.303 for games without a shared clock and 0.304 for shared timing, even with an empty queue.

Version 0.305 applies to all new desktop saves. Each computer record now says whether the game
chose its name. Earlier saves keep their stored names. Older builds reject 0.305 files, so keep an
earlier copy if you plan to return to one of those builds. Every chunk uses the version in the header.

Two LAN runs on 26 December resumed the same scenario from a 232,954-byte 0.304 file
and a 237,699-byte 0.305 file. The host and joiner received identical bytes and both got past
the saved dialogue. After loading, they agreed on 2,212 checksums in the first run and 2,298
in the second.

A standalone round with shared dialogue uses EERN version 5 and keeps its receipt across a checkpoint.

## How to check

`ee_sim/tests/standalone_round.rs` runs the same conversation for two seats with different audiences, dismisses
a line locally and restores a checkpoint. The loading tests cover saves from before and after 0.304, malformed
lengths and indices, truncated pairs, duplicate effects and disagreement between the two chunks.

Use the test build and the [LAN driver](../../tools/harness/README.md) with an installed Pacific campaign.
The driver makes its scenarios in the temporary installation and compares the players' checksums.

| Additional options | What the two windows exercise |
|---|---|
| `--dialogue host`, `--dialogue joiner`, `--dialogue everyone` | The same cinematic waiting for a private or public line |
| `--dialogue voice` | A seven-second test recording on the host alone. The active effect is the last of 130, in the third order |
| `--dialogue notice` and again with `--skip-cinematic f1` | The guest cannot end the cinematic. The host ends it for both over a real OK notice |
| `--dialogue resume` | The host saves with a private line in progress and a broadcast queued. Both players return to the lobby, share and reload the file, then reach the next cinematic |

The Linux runs on 25 December matched tick by tick for all three audiences, the split voice table, Escape,
F1 and both parts of the saved game. The voice check also enforces a minimum wait. An earlier attempt at
measuring an idle sound returned zero on both machines and passed a checksum-only check.

## Change of host

`--dialogue migration` starts with three players. The host closes its window during a conversation.
That ends the first cinematic. A separate trigger starts the second at 45 seconds of game time.
The remaining client tries to skip it before the new host does. Both machines must then run the
client's move order.

On Linux the host exited in 0.59 s with F1 as the skip key and 0.39 s with Escape. The two survivors
had identical checksums for all 2,574 and 2,458 ticks respectively. All four marines moved in each
run. The survivors still paused for up to 10.5 s while changing host. An earlier run under load took
2.53 s for the host to exit and failed the two-second check. The check keeps that limit.
