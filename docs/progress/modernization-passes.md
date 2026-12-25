# Modernization passes, December 2026

Surveyed on 2026-12-21 at `5ddfb5eebf`. The counts are text matches and approximate. They show where a pattern
lives, not how many defects there are.

`ee_sim`, `ee_game`, `ee_render`, `ee_net`, `ee_audio` and `ee_data` have no unsafe blocks. The 62 that remain are in
`ee_base` (38), `ee_game_platform` (19) and `ee_lua` (5, accepted). The larger remaining problem is identity:
addresses and ids passed around as plain integers.

## Wave 1 (started 2026-12-21, each branch from `5ddfb5eebf`)

| Branch | Pass | Area |
|---|---|---|
| `rust-ptr1` | Leftover raw pointers, dead pointer helpers, the pointer registry | `ee_sim`, `ee_game` outside the editor and civilization |
| `rust-goal1` | Typed handles, pilot on `GoalId` (about 830 `goal: u64`) | `ee_sim` `units/`, `combat/` |
| `rust-ops1` | Numbered operations to methods and enums | `ee_game` `civilization/`, `editor/` |
| `rust-globals1` | Process globals to owners | `ee_game` `gamecpp/` |
| `rust-safety1` | Unsafe audit, error types, panics on malformed input | `ee_base`, `ee_data`, `ee_net`, `ee_net_tcp`, `ee_models` |
| `rust-fuzz1` | Fuzz targets and a mutation runner on stable (H15) | new files, parsers read only |
| `rust-docs1` | Stale build docs, a manual cross-platform simulation check (G10) | `CLAUDE.md`, `docs/`, workflows |

## Wave 2 (after wave 1 merges: these touch the same files)

1. Typed handles for the other families, using the recipe from the pilot: class, player, then unit (about 3,900
   `unit: u64` mentions, tests included).
2. `type P = usize` in `ee_game`: about 860 functions take handle-like integers.
3. Numbered operations in `ui_host`, `commands`, `gamecpp` and the simulation's 175 sites.
4. `UString` and `UWideString` (about 600 lines) to byte strings and `WideText`.
5. Sentinels and numeric errors in `ee_sim` and `ee_game`.

## Wave 3 (last: renames conflict with everything)

1. C-style names: files such as `ui15a_direct.rs`. The fields (`mFoo`) and the functions (`ee_foo`) are done.
2. Splitting `ee_sim::units` (about 260,000 lines in 400 files, tests included) by domain.
3. Stale lint allowances (293 `unnecessary_cast`, 218 `too_many_arguments`) and one workspace lint policy.

### One-line forwards

Of the 52 functions that had an `ee_` name and only call another function, 16 were pure forwards; their callers use the
other function directly now. The others have a reason to stay, so there is no further pass over them:

- They make the object that the other function needs, such as a private host over the World (`class_find_path`,
  `airplane_circle_side`, `player_units_swapped`, `rts_player_save`).
- They fix an argument and give that case its name (`log_chat`, `reset_graphics_values`, `improve_can_upgrade_class`).
- They stand at the crate's border in front of a private type (`media_strings_io`).

Replays (H3 in the [modernization plan](../MODERNIZATION_PLAN.md)) are a feature, not a cleanup, and need the owner's
decisions on format and scope first.

## Checks

Lanes run the Rust gate and the unsafe census ratchet. The coordinator merges the finished lanes on one integration
branch and runs both game builds, the oracle, render comparison and `tools/gates.sh` there before pushing `rust`.
Simulation results, save bytes and network bytes must not change in any of these passes.

## Batch 35

On 25 December, after batch 34's sound loading and private records, the next three passes covered
[screen controls](rust-base1.md), [player numbers](typed-handles.md) and [the scripts' events](typed-operations.md).
The checks used the same Classic scripts for both binaries.

- The final Linux Rust gate passed 10,613 tests and ignored 10. Both profiles linked. The data and
  compiler checks, unsafe census and Clippy on Linux and the Windows and macOS targets passed.
- Seeds 2 through 7 matched batch 34 for 18,516 ticks and all AI decisions. Two late games matched
  for another 2,744 ticks. All twelve saves at 1,000 and 1,900 seconds across six settings continued identically.
- Reloading the script host on each turn gave the same checksums for Classic, Boom and Age of AI on
  seeds 2 through 4. The editor replay matched all 9,358 lines.
- All 28 campaign and damaged-file cases passed. The eight Linux live exercises passed under Xvfb, including
  unit orders, construction, patrol in the editor and a LAN game.
- The core render comparison passed on all 27 views at its normal pixel tolerance of eight. With zero
  tolerance the volcano crater differed on 7.55% of pixels. Repeating batch 34 against itself reproduced
  that result. The largest difference in both checks was seven.
- The two Rust builds passed the direct UI comparison on all 102 views. Both failed the same frozen images
  on this Linux machine (5/8 tour, 13/24 multiplayer and 33/70 iced). Both measured 6.38% in the editor tab
  body, above the frozen region's 5% limit. The images and tolerances are unchanged.
- The older C++ capture comparisons also failed on both builds. Comparing the two Rust builds directly gave
  identical digests for the oracle (636), late games (646), unit (636) and transport profiles (662).

## Batch 36

[Shared scenario messages](shared-messages.md) give every player the same wait, including players
outside the audience. The host supplies the recording lengths. This adds the multiplayer order
`VoiceLengths` (0xb1). Use the same build on all seats. A game with shared timing saves as 0.304.
Ordinary games and the editor still write 0.303.

Two repairs keep a running game intact on load. An empty command slot stays empty, and a surviving
cloak cast keeps exactly one generated area, even after the unit's timer has cleared. Seed 3 saved at
2,401 seconds now matches all 342 remaining command ticks through 2,700.25 seconds, both from the
previous build's file and from the new one. See [the load investigation](../../PORT_LEARNINGS.md#a-saved-cloak-can-outlive-its-unit-timer-25-december-2026).

The Windows error dialog uses the wide-character API for UTF-8 file names. The simulation owner
report follows the split implementations and moved helpers again.

Checks against the game after the LAN and player name fixes, on Linux, with the same AI scripts on
both sides, included the following.

- The Rust gate passed 10,633 tests with 10 ignored. Including the new loopback port test,
  the integration build passed 10,634 with 10 ignored. Clippy passed on Linux and for the Windows and
  macOS targets. The editor matched 9,358 lines and all 28 scenario cases passed.
- Six full games matched for 18,516 command ticks and every AI decision. Two late games matched
  for another 2,744 ticks. The six-setting save matrix,
  18 ordinary restores, crossings and a game without weather passed.
- All eight live exercises and all 27 core render views passed. The LAN dialogue driver checked all
  three audiences, a recording available only to the host, both skip keys over an OK notice and a saved
  queue. The two players matched at 754 ticks before returning to the lobby and 2,201 after the reload.
  An Internet game on a local lobby server passed all 18 stages. The shared file was
  262,313 bytes on both machines. The game resumed and both clients logged out.
- Direct comparisons with the preceding Rust build matched all 2,608 capture digests. The counts were
  636 for ordinary games, 644 for late games, 18 for effects, 682 for calamities and 628 for scenarios.
  Both builds failed the older C++ comparisons. The reference files and thresholds are unchanged.

## Batches 37 through 41

The [worker and statistics pass](rust-base1.md#player-statistics-and-worker-messages-batch-37) gave the
loader and physics separate message types. The simulation and the match report now use the same 31
statistics. [Save errors](rust-base1.md#save-errors-batch-38) propagate through field reads and writes,
including short reads. [Physics](rust-base1.md#physics-timing-and-save-errors-batch-40) distinguishes
a timeout from a signalled event. Both [civilization loaders](rust-base1.md#civilization-file-and-builder-errors-batch-41)
now share one implementation. A failed load leaves the current edit alone.

[Batch 39](shared-messages.md#change-of-host) added a three-player check for a host leaving during a
cinematic. On the batch 41 run the old host exited in 0.52 s. Only the new host could skip the next
cinematic with F1. The survivors matched at 2,465 ticks. After a crash between turns, they waited about
91 seconds and matched at 1,947 ticks. A [crash during a broadcast](rust-game1.md#losing-part-of-the-last-turn-25-december-2026)
can still split a turn. The protocol and retry policy have not changed. The [weather runs](rust-dx1.md#rain-and-snow)
also covered rain and snow separately, with a clear-sky control.

| Linux check | 37 | 38 | 41 |
| --- | ---: | ---: | ---: |
| Rust tests passed, with 10 ignored | 10,640 | 10,644 | 10,649 |
| Matched command ticks plus late-game ticks | 18,516 + 2,744 | 18,516 + 2,744 | 18,516 + 2,744 |
| Matched AI trace lines | 31,675 | 31,675 | 31,675 |
| Save continuations matched | 32 | 32 | 32 |
| Live exercises passed | 8 | 8 | 8 |
| Core render views passed | 27 | 27 | 27 |

Each column compares the preceding and current Rust builds with the same scripts. The 32 restores
include 18 ordinary saves, 12 across six settings and two at 2,401 seconds with calamities. Each build
also passed all 28 scenarios, the 9,358-line editor replay, crossings and the game without weather.
The older C++ comparisons failed on both sides. The direct comparisons matched all 636 ordinary and
644 late capture digests at each step. Batch 41 and batch 35 matched on the 102 direct UI checks.
The frozen images still differ on Linux. The images and limits are unchanged.

With the loopback test fix and the newer Classic scripts, the integration build passed 10,650 tests
with 10 ignored. It matched batch 36 on all six games and 30,508 AI trace lines, both late games
and the editor replay. The 28 scenarios and eight live exercises passed.

After merging Classic's pursuit checks at `0cc0aa3ece`, both game profiles built again and
10,652 tests passed with 10 ignored. The same six games matched on all 18,516 ticks and
30,508 AI trace lines. Both late games, the editor replay, the 28 scenarios and the eight
live exercises passed again.

## Batches 42 through 49

- [Workspace lints](rust-base1.md#workspace-lints-batch-42) now cover all targets of 16 crates.
  The pass removed 1,454 redundant casts. The [screen module index](screens-modules.md) follows
  the moves to `hud_controls`, `screen_actions` and `server_file`.
- Each [menu](rust-game1.md#per-screen-menu-state-batch-43) owns its save and first-press flags
  and its briefing. A single [lobby state](rust-game1.md#lobby-window-batch-48) now distinguishes
  a hidden lobby from a closed one. The game has three fewer thread locals and one fewer atomic.
- [Tile steps](rust-paths1.md#tile-searches-batch-44) keep the optional parent separate from the
  endpoints. The [order log](typed-handles.md#recording-orders-batch-46) uses distinct types for
  a player, a unit class and a saved unit. The [editor](typed-interfaces.md#editor-map-updates-batch-47)
  keeps the two different rectangle conventions for painting and cliffs. A [scenario text import](typed-operations.md#scenario-text-batch-49)
  releases its world borrow while it waits for a translation.

On Linux the staged build passed 10,666 tests with 10 ignored. Clippy passed on Linux and on the
Windows and macOS targets. The replay matched all 9,358 lines and all 28 scenario checks passed.
The six games matched batch 41 for 18,516 ticks and 31,675 AI trace lines. The two late games
matched for another 2,744 ticks. All 32 restores, crossings and the run without weather passed.

The two Rust builds agreed on every one of the 636 ordinary and 644 late capture digests. They both
differed from the older C++ captures. All eight live exercises and all 27 core render views passed.
A direct comparison with batch 41 passed all 102 UI checks. The same 51 checks on both builds
differed from the older reference images on Linux. The images and thresholds stayed in place.

With the latest Classic diagnostics, both profiles linked. The integration build passed 10,669
tests with 10 ignored. The six games matched for 18,516 ticks and 30,508 AI trace lines. Both
late games, all 28 scenarios, the editor replay and all eight live exercises passed.
