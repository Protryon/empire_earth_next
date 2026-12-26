# Modernization passes, December 2026

Surveyed on 2026-12-21 at `5ddfb5eebf`. The counts are text matches and approximate. They show where a pattern
lives, not how many defects there are.

`ee_sim`, `ee_game`, `ee_render`, `ee_net`, `ee_audio` and `ee_data` have no unsafe blocks. At the first survey, 62 were in
`ee_base` (38), `ee_game_platform` (19) and `ee_lua` (5, accepted). The larger problem was identity, with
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
`VoiceLengths` (0xb1). Use the same build on all seats. Batch 36 wrote 0.304 for games with shared timing
and 0.303 for ordinary games and the editor. See [the current format](shared-messages.md#restoring-a-game).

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

With the Classic diagnostics at `0cc0aa3ece`, both profiles linked. The integration build passed 10,669
tests with 10 ignored. The six games matched for 18,516 ticks and 30,508 AI trace lines. Both
late games, all 28 scenarios, the editor replay and all eight live exercises passed.

With the Classic tower changes at `f9dfc8d1f2`, the integrated batch 49 build passed 10,669 tests,
the same replay checks, all eight live exercises and all 27 core render views.

## Batches 50 through 69

- [Replacement and creation](typed-handles.md#replacing-and-creating-units-batches-50-and-51)
  distinguish a recorded player number from a live slot. The [route planner](typed-handles.md#players-in-a-route-planner-batch-62)
  can retain an invalid number in a save without using it to index the diplomacy table.
- The [first obstruction](typed-handles.md#the-first-blocking-unit-on-a-path-batch-52) records both the
  unit and its player. [Route history](rust-paths1.md#search-history-and-pending-walkers-batches-64-and-65)
  preserves saved identities even when the corresponding live handles have changed.
- A [footprint](typed-interfaces.md#tiles-footprints-and-line-tests-batches-5659) distinguishes a square from
  an equally wide and tall rectangle in a capture. The [map generator](typed-interfaces.md#random-map-grids-batches-66-and-67)
  still visits cells in the same order, including at clipped edges. Its twelve recorded generator digests passed.
- [Settings and campaigns](rust-game1.md#settings-and-campaigns-batches-60-61-and-63) keep their state in the
  UI mailbox. Three thread locals left the game crate. The [workspace survey](../idiomatic.md#comparing-modernization-passes)
  records the counts and commands to reproduce them.

The two comparisons below used the preceding build with matching scripts. Both Linux game profiles
linked. The Linux Rust gates had no failures and 10 ignored tests each. Clippy passed in the Linux
workspace and for the Windows and macOS targets.

| Batch | Rust tests passed | Ticks | AI trace lines | Late ticks | Restores | Live runs | Render views |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 59 | 10,679 | 18,516 | 31,675 | 2,744 | 32 | 8 | 27 |
| 69 | 10,693 | 18,516 | 31,675 | 2,744 | 32 | 8 | 27 |

Each run passed the 9,358-line editor replay, all 28 scenario cases, crossings and the game without
weather. Both builds matched their Rust references for 636 ordinary and 644 late simulation digests.
They also matched the earlier unit and transport runs on 636 and 662 digests respectively. The older
C++ comparison still showed differences. Five graph and path seed files matched all 1,249 bytes
between batches 49 and 69.

Batch 69 and batch 49 passed all 102 direct UI comparisons. Both differed from the frozen UI
references in the same 51 places on Linux. The first capture timed out on the single-unit HUD.
A fresh run completed with the original references and thresholds. The editor tab body measured
6.38% against the frozen 5% limit on both builds.

With the Classic tower changes, the integrated build passed 10,696 Rust tests with 10 ignored.
It matched batch 49 on 18,516 ticks, 30,508 AI trace lines and both late games. The editor replay,
28 scenarios, eight live exercises and 27 core render views passed. Both versions loaded each
other's saves at 1,000 and 1,900 seconds in six settings. All 24 runs matched uninterrupted
play through the end of the game.

The university timing change in `5fcd0c5805` changed the AI folder hash. With those scripts
on both builds, the same 18,516 ticks, 30,508 trace lines and 2,744 late ticks matched.
The two builds linked and 10,696 tests passed again with 10 ignored. The 28 scenarios, editor
replay, eight live exercises and 27 render views also passed.

The Stone defender analysis at `99c7cc8ad2` changed only documentation and the Classic
research tools. The 46 tests in its six changed suites passed, as did workspace Clippy after
the merge. The engine and the scripts loaded by the game were unchanged.

## Batches 70 through 77

- The [unit folders](sim-split.md#folders-inside-units) group 547 files across 13 subjects.
  All 546 modules kept their Rust paths and test configuration. Mapping file names back gave
  the same 635 simulation owner calls, 33 global declarations and 617 handle constructors
  (17 in production, 600 in tests). The move alone left all 13 survey rows unchanged.
- The [combat and placement searches](typed-interfaces.md#combat-lines-and-search-bounds-batches-7173)
  share inclusive bounds and retain their three ways of rounding. The [path search](rust-paths1.md#storing-a-tile-and-restoring-the-goal-batches-74-and-75)
  keeps both coordinates of each node and the destination together.
- [Diplomacy and influence](typed-handles.md#diplomacy-and-influence-batches-76-and-77)
  check the player's slot against the table being read or written. A malformed player number
  cannot select another player's stance or change the total influence.

At `6cb13b2a94`, functions with at least three plain integer parameters fell from 357 at the
handoff to 221. The [workspace survey](../idiomatic.md#comparing-modernization-passes) also
found 166 numeric dispatch matches, down from 175. Global locks stayed at 65 and explicit
unsafe blocks stayed at 40.

The Linux gate passed 10,705 Rust tests with 10 ignored. Both game profiles linked and Clippy
passed on Linux and for the Windows and macOS targets. The integrated build matched batch 69
on 18,516 ticks, 30,508 AI trace lines and both late games (2,744 ticks). The editor matched
all 9,358 lines. All 28 scenario cases, 32 save continuations, the sea and space crossings, the
run without weather, eight live exercises and 27 core render views passed.

The four simulation recordings matched their Rust comparisons on 2,578 digests.
The older C++ comparisons still differed. Repeating the build, Rust gate, two replay comparisons,
scenario and editor runs, live exercises and core render checks with the university timing change
at `5fcd0c5805` gave the same totals.

With the later Classic defender change at `1b44254261` on both sides, the six games
matched on 18,516 ticks and 30,508 AI lines. The two late games, editor replay, scenario
suite, eight live exercises, 27 core render views and Linux gate passed again. The reserve
checks ran with Lua 5.5.1 and all 17 Python tests for the new analysis tools passed.

## Batches 78 through 89

The [log changes](rust-base1.md#redirecting-the-game-logs-batches-78-and-79) keep Unicode
paths and close a Windows file handle if installing it as standard error fails. The
[lobby services](rust-game1.md#starting-the-lobby-services-batch-80) share an owner with the
launch state. The [AI changes](typed-interfaces.md#strategy-scans-and-lua-routes-batches-81-through-89)
preserve distance rounding and route order. A Lua query for a drop site at extreme
coordinates now terminates.

At `f7e0a18408`, the survey counted 205 functions with at least three plain integer
parameters, down from 221 at batch 77. It counted 23 thread locals, down from 25.
The Linux gate passed 10,722 Rust tests with 10 ignored. Both profiles linked and
Clippy passed for Linux, Windows and macOS.

- The six comparison games matched batch 77 on 18,516 ticks and 30,508 AI decisions.
  Both late games matched on 2,744 ticks. All 28 scenario cases, 9,358 lines of the
  editor replay, 32 save continuations, sea and space crossings and the weatherless
  save passed. Four recordings matched their Rust comparisons on 2,578 digests.
  The older C++ recordings still differ.
- The 19 Lua binding traces matched byte for byte, including 24,266,552 event lines
  and 19 script headers. Eight additional pairs matched on 16,121 ticks, 34,803 AI
  lines and 244 player samples. One pair also reproduced a prior fault on both builds.
  With calamities and seed 4, Age of AI raised a division by zero in `core_spot`
  at 320,062 game milliseconds. These batches leave the AI scripts unchanged.
- Eight live exercises, 27 core render views, both LAN games and all 25 lobby
  captures passed. Both Internet clients received the same 254,701-byte save
  and resumed play. The Internet exercise passed all 18 stages.

With the later Classic defender scripts on both sides the six comparisons matched
on 18,516 ticks and 30,508 AI lines. The Linux gate, late games, editor replay,
scenarios, eight live checks and 27 core render views passed again.

## Batches 90 through 102

Each game now owns its [test orders and mouse input](rust-game1.md#test-orders-and-mouse-input-batches-90-through-95).
A slow reply cannot acknowledge a later click. The [shortcut and placement changes](rust-game1.md#shortcuts-placement-and-the-window-batches-96-through-99)
keep key modifiers and signed coordinates with their commands. The [strategy changes](typed-interfaces.md#threat-maps-and-command-traces-batches-100-through-102)
remove a copy of enemy memories on every threat scan. The [survey](../idiomatic.md)
counted 192 functions with three or more plain integer arguments and 151 places
that dispatch on a number, down from 205 and 166 at batch 89.

At `74734d2156`, both game profiles built. Clippy passed for Linux, Windows and macOS.
The Linux gate passed 10,742 tests with 10 ignored.

- Six games matched batch 89 for 18,516 ticks and 30,508 AI decisions. Two late
  games matched for 2,744 ticks. All 19 AI binding traces matched for 24,266,552
  events, excluding the per-machine folder lines.
- Across six settings, each executable resumed the other's saves from 1,000 and
  1,900 seconds. All 24 continuations matched to the end, a total of 34,284 ticks.
  Both builds recorded the same input bytes in each of 18,516 advancing batches
  and the same 12 save markers. The counts of empty, zero-tick batches differed.
- All 28 scenarios, 9,358 editor replay lines and eight live cases passed.
  The two password LAN games matched all 25 lobby images on a repeat. The first
  run caught a blinking caret in 15 pixels on the joiner's server list. The
  Internet game passed all 18 stages, including loading the same 258,710-byte
  save at both clients.
- Of the 27 core views, 26 matched exactly. The later volcano view differed by
  at most two channel levels and passed the crater comparison. The other ten
  extended views matched, as did the five images in the repaired drag scene
  reached via Cancel on the comparison build. The reference images stayed fixed.

After the Classic AI hiring change in `87db31cee9`, the comparison used the
same new scripts with both batch 77 and the combined executable (`a72b8dc56b`).
The six games matched for 18,516 ticks and 30,508 decisions. Both late games matched
for 2,744 ticks. The 36 script checks, both builds, the Rust gate, all scenarios,
the editor, eight live cases and the 27 core views passed again.

The barracks recovery change at `7b5abf2f4d` changed the scripts again. With the
same updated data, both builds agreed on all 18,516 ticks, 30,508 decisions
and 2,744 late ticks. All 28 scenarios and the editor replay passed again, as did
the trainer, queue and hiring checks and 47 Python tests.

## Batches 103 through 125

[One header version](rust-saves1.md#one-version-per-archive-batches-103-through-125)
now selects the layout at each level of the save. At batch 125 the writer used 0.304.
The [survey](../idiomatic.md) found 186 functions with three or more plain
integer arguments, down from 192. Numeric dispatch stayed at 151.

At `42dd729b3c`, both profiles built, Clippy passed on Linux and for the Windows and
macOS targets, and the Linux gate passed 10,760 tests with 10 ignored.

- Six games matched batch 102 for 18,516 ticks and 30,508 AI decisions.
  Two late games matched for 2,744 ticks. All 19 AI binding logs agreed on
  24,317,732 events. The editor replay matched all 9,358 lines and all
  28 scenarios passed.
- Both builds resumed the other's saves from 1,000 and 1,900 seconds in six
  settings. All 24 continuations matched through the last tick, 34,284 ticks
  in total. The input tapes agreed on all 18,516 advancing batches and all
  12 save markers after excluding empty, zero-tick polls.
- Eight live cases passed. The password LAN games agreed for 1,008 and 1,000
  ticks respectively and all 25 lobby images matched. The Internet test passed all 18 stages.
  Both clients received the same 254,928-byte save.
- Of 27 steady views, 26 matched exactly. The later volcano scene passed its
  crater comparison with a maximum difference of two channel levels.

## Batches 126 through 140

[Standalone reloads](ee-sim-native-replay.md#restoring-a-running-turn-batches-126-through-129-133-through-135)
now retain active searches, farm geometry and alert lifetimes. Scenario
[selection](typed-operations.md#scenario-player-references-and-media-batches-130-through-132)
and [pathfinding](typed-interfaces.md#search-coordinates-and-recorded-answers-batches-136-through-140)
use typed requests. The [survey](../idiomatic.md) found 175 functions with
three or more plain integer parameters, down from 186. The A* count fell
from 11 to zero. Numeric dispatch fell from 151 to 140.

At `f9ea022b1d`, both build profiles linked and Clippy passed on Linux and for
the Windows and macOS targets. The Linux Rust gate passed 10,778 tests
with 10 ignored. Comparisons with batch 125 used `147a6bf9e0` scripts on
both sides.

- Six games matched on 18,516 ticks and 30,508 AI decisions. Two late
  games matched on 2,744 ticks. All 19 AI binding games agreed on
  24,317,732 events. Ten ordered simulation captures were identical.
  All 28 scenario checks passed and the editor replay matched 9,358 lines.
- Each build could resume the other's saves at both times in all six
  settings. The 24 continuations agreed on 34,284 ticks. The input tapes
  matched on 18,516 advancing batches and 12 save markers after excluding
  empty polls. Direct replay and a portable reload after 16 advancing
  batches each matched all 12 saves through the last tick. Reloading
  after 64 batches exposed three rejected checkpoints.
- Eight live cases passed. Each of six password LAN games stayed in sync for
  998 to 1,009 ticks. A blinking caret affected one or two lobby images per
  pair. Comparing the first and third runs across builds with the same
  caret phase matched all 25 lobby images exactly in both directions.
  All 18 Internet stages passed, including transfer of a 253,057-byte save.
  Of 27 steady views, 26 matched exactly. The later volcano view passed its crater check with a maximum channel difference of 1.

At `c841f470c0` the paired terrain reader and citizen checks are included.
Both profiles linked again. The three Clippy checks, Linux gate
(10,780 passed, 10 ignored), six games, two late games, scenario
checks, editor replay, 27 steady views and eight live cases passed again.
The first editor load retains its no-route case. The second now gives the
six units a town to patrol and checks that all six move and take the route.
Both the batch 125 and 140 executables passed the extended editor test.

After restoring the victim's last attacker at `3f57127655`, both profiles,
the three Clippy checks and all eight live cases passed. The Linux gate
passed 10,781 tests with 10 ignored, including a round trip that
releases the final reference and rejects an orphan. All 12 portable
reloads after 64 batches now match through the last tick. The six game
checks, two late games, scenarios, editor replay and 27 views also passed.

## Batches 141 through 160

[Placement and map geometry](typed-interfaces.md#placement-and-map-geometry-batches-141-through-147-and-156-through-160)
now share their search rules between the preview and simulation.
[HUD attributes and command targets](typed-operations.md#hud-attributes-and-command-targets-batches-148-through-155)
keep the simulation's types. At `52aa61cb8e` the [survey](../idiomatic.md)
found 155 functions with at least three plain integer parameters, down
from 175. Numeric dispatch fell from 140 to 131.

Both game profiles linked on the merged build. Clippy passed on Linux and for the Windows
and macOS targets. The Linux Rust gate passed 10,798 tests with 10 ignored.
The comparisons below used `c6fe02302c` and the same scripts from
`147a6bf9e0` on both sides, before the next Classic siege changes.

- Six games matched batch 140 on 18,516 ticks and 30,508 decisions.
  Two late games agreed on 2,744 more ticks. All 19 AI binding games
  matched on 24,317,732 events. The ten simulation captures matched
  on 1,083 ordered digests. All 28 scenarios passed and the editor
  replay matched on 9,358 lines.
- All 24 saves loaded across builds in both directions. The continuations
  matched for 34,284 ticks. The tapes agreed on 18,516 advancing batches
  and 12 save markers. All 12 saves matched the last tick in direct
  replay and with a portable reload after either 16 or 64 batches.
- Eight live cases passed. Four password LAN games agreed for 1,003 to
  1,010 ticks. One lobby image differed by a blinking caret in the first
  pair. All 25 matched in the second pair. The Internet test passed all
  18 stages, including sending and reloading a 259,226-byte save.
- Of 27 steady views, 24 matched exactly. A later volcano view passed its
  crater check with a maximum channel difference of three. Two industrial
  views differed by one level at six pixels each. With one rendering thread
  both industrial views matched exactly. Comparing the two runs of batch
  160 alone reproduced the same six differences.

The first run at 128 batches failed on three saves. At `52aa61cb8e`
the same twelve tapes ran to the end after reloading there. That is
one working interval. In a [wider sampling run](ee-sim-native-replay.md#retained-units-at-batch-160)
129 of 540 points could create a portable checkpoint, up from 81.

## Batches 161 through 180

The [editor](typed-interfaces.md#editor-geography-and-desktop-bounds-batches-161-through-168-and-175-through-177)
keeps regions and controls together. The [renderer](typed-interfaces.md#texture-filters-and-terrain-geometry-batches-169-through-174)
halves images without two scratch buffers and emits terrain triangles
directly. The game and simulation share [cast decisions](typed-operations.md#calamity-decisions-batches-178-through-180).
The [survey](../idiomatic.md) at `50d05ff978` counted 126 functions with
three or more plain integer parameters, down from 155. Numeric dispatch
held at 131.

Both profiles linked after merging batch 160's save fixes and the Classic
changes. The Linux gate passed 10,812 tests with ten ignored. Clippy
passed on Linux and for the Windows and macOS targets. With a portable
reload after 128 advancing batches the merged reader matched all twelve
input tapes to the end, covering 17,142 ticks.

The comparisons below used `15c3d6ad83` and `c6fe02302c` with the scripts from
`147a6bf9e0` on each side.

- Six games matched for 18,516 ticks and 30,508 decisions. Two late
  games agreed for another 2,744 ticks. All 19 AI binding games matched
  on 24,317,732 events. Ten captures matched on 1,083 digests.
- All 24 saves loaded in both directions and agreed for 34,284 ticks.
  Their input tapes matched on 18,516 advancing batches and 12 saves.
- All 28 scenarios and eight live cases passed. The editor replay agreed
  on 9,358 lines. Two password LAN games agreed on 1,011 and 1,010 ticks.
  All 25 lobby images matched. The Internet game passed all 18 stages
  including transfer and reload of a 251,288-byte save.
- Of 27 steady views, 26 matched exactly. The later volcano view had a
  maximum channel difference of seven and passed its crater check.

## Batches 181 through 214

The [terrain renderer](typed-interfaces.md#terrain-buffers-and-placement-edges-batches-181-through-184)
reuses its material list. [Airport controllers](typed-operations.md#effects-airport-controllers-and-rally-slots-through-batch-214)
and rally orders keep their types through saving. The [survey](../idiomatic.md)
at `b79eb58aea` found 120 functions with three or more plain integer
parameters, down from 126 at batch 180. Numeric dispatch fell from 131 to
119. The count of explicit unsafe blocks remained at 40.

The [portable restart test](ee-sim-native-replay.md#repeated-portable-restarts-at-batch-214)
now loads the final checkpoint into a fresh session as well. At an interval
of 32 advancing batches all 528 restarts and 12 final round trips passed
on the twelve older saves. Repeating the test on the twelve batch 180 saves
gave the same result. Checking every batch of the six older 1,000 s
saves found 121 rejections in 11,658 attempts between them.

Both game profiles linked on Linux after merging the concurrent Classic
changes. All eight live cases passed again. The Linux gate passed
10,833 tests with ten ignored. Clippy passed on
Linux and for the Windows and macOS targets. With the original scripts and
a portable restart after 128 advancing batches, the merged reader matched
all twelve batch 180 recordings to the end, covering 17,142 ticks.

The following comparisons used `a303d75ab2` and `15c3d6ad83` with the scripts
from `147a6bf9e0` on both sides.

- Six games matched for 18,516 ticks and 30,508 decisions. Two late
  games agreed for another 2,744 ticks. All 19 AI binding games matched
  on 24,317,732 events. Ten captures matched on 1,083 digests.
- All twelve saves loaded in each direction, matching 34,284 ticks.
  The input tapes agreed on 18,516 advancing batches and 12 save markers.
- All 28 scenarios and eight live cases passed. The editor replay agreed
  on 9,358 lines. The Internet game passed all 18 stages including transfer
  and reload of a 262,018-byte save.
- Both machines agreed at every tick of six password LAN games. The first
  two pairs each matched 23 of 25 lobby images. With launch order reversed
  24 matched. Each difference was a single blinking caret, one pixel wide
  by fifteen high. Both builds showed both states of the host caret.
- Of 27 steady views, 26 matched exactly. The later volcano view had a
  maximum channel difference of seven and passed its crater check.

### With the 64-bit game keys and browser crate

At `9bd2a6d59c` the workspace includes `ee_web_probe`. Its one function
with three or more plain integer parameters brings the total to 121.
The count of signatures containing `u64` rose from 565 to 630 with the wider keys.
The other two interface counts stayed at 119 and 103.

We compared this merge with `b79eb58aea` on the same game data. All six
games still agreed on 18,516 ticks and 30,508 decisions. The two late
games matched for 2,744 ticks. The editor replay matched on 9,358 lines.
All 28 scenario checks and eight live cases passed. Loading each build's
twelve saves in the other matched all 34,284 ticks. We also checked
the twelve older batch 180 saves with their original scripts. The
portable restart after 128 batches still matched all 17,142 ticks.

Both game profiles linked. The Linux gate passed 10,848 tests with
ten ignored. Clippy passed on Linux and for the Windows and macOS
targets. Under Node, the WebAssembly identity checks passed 104
tests and the wider check passed 5,733 with 1 ignored.
These suites overlap. The wider check leaves 13 tests that require
OS threads and two exact Lua heap comparisons to the desktop suite.

### With the skirmish worker

At `6433c40ceb` the two additional web crates bring the workspace to
24 crates. The three interface counts are unchanged. The script for
Classic siege orders also changed. With the same updated scripts,
the games before and after the worker merge matched on 18,516 ticks
and 30,508 decisions. The late runs matched on 2,744 ticks.
The editor replay matched on 9,358 lines. All 28 scenario checks
and eight live cases passed.

Both Linux profiles linked. The Linux gate passed 10,849 tests
with ten ignored. Clippy passed on Linux and for the Windows and
macOS targets. The [worker test](../../tools/wasm/client/worker-test.cjs)
in Chromium compared the first two responses to the native simulation
and checked 17 responses in all. The player scouted, gathered wood,
built a house and trained a citizen. The worker rejected an order for a
neutral unit and stopped advancing the game after defeat.

### With queued orders, formations and fishing

The [game five changes](../Ai/CLASSIC_GAME_5.md) at `5e0f030bbd`
are present in `dc11c755d9`. The comparison used these two builds
to keep the new movement and gathering rules the same on both sides.
Six games matched for 18,516 ticks and 30,508 decisions. The two
air games matched for 2,744 ticks. The editor matched on 9,358 lines.
All 28 scenario checks and eight live cases passed, with both LAN
players at physics tick 2,712.

Both profiles linked. Linux passed 10,852 tests with ten ignored.
Clippy passed on Linux and for the Windows and macOS targets.
The Chromium worker passed all 17 responses with the new simulation.

### With the browser client and shared HUD

The herd and targeting changes in `842d9e7150` are in `b0fa8e46c8`.
Comparing those builds kept the new herd placement rule and the
Classic scripts the same. Six games agreed for 18,516 ticks and
30,844 decisions. The two late games agreed for another 2,744
ticks. The editor replay matched on 9,358 lines. All 28 scenarios
passed.

The shared commands and hotkeys in `e7a55694a1` are in `9cae8e35fd`.
The simulation and game data are unchanged from `b0fa8e46c8`. The
workspace now includes `ee_hud`. With the new UI the three
interface counts are 121, 120 and 103.

Both merges passed the Linux gate, with 10,861 and 10,864 tests
respectively and ten ignored in each. Both game profiles linked.
Clippy passed on Linux and for the Windows and macOS targets. All
eight live tests passed on each merge, including LAN play.

On both builds the 48 browser openings agreed with the desktop
checksums. Chromium exercised the controls, saved and reloaded
from IndexedDB and played to the end on WebGPU and WebGL 2.
A fresh worker resumed a 1,126,447-byte save and agreed through
tick 742.

### With post-load logging and the browser save library

With the [new berry placement rule](../Ai/CLASSIC_BERRY_SETTLEMENTS.md)
on both sides, the six games at `00a9e2dce4` and `9cae8e35fd`
matched for 18,516 ticks and 31,154 decisions. The new
[game log](../Ai/CLASSIC_SAVE_REPLAY.md) records losses and deposits
from the first tick on a load. Its replay tools passed 75 tests.
The forage observer now checks the actual tick bytes on each
comparison, even when a rewrite leaves the file length and timestamp
unchanged.

The HUD shares order and economy code between the desktop and
the browser. Both profiles linked at `76e2d1236a`. The Linux gate
passed 10,866 tests with ten ignored, and Clippy passed for Linux,
Windows and macOS. All eight live cases passed. Chromium exercised
research, named and quick saves, fresh-profile imports, camera and
control groups, version and write failures. The 48 openings agreed
with desktop. Replaying the browser's orders in native Rust matched
all 219 samples across a victory and a defeat.

The age test at `8cb1bd140b` reads the food balance on the same
tick as the research order. In the original 224-tick interval
the workers deposited 15 food. With research the stock fell from
1,130 to 23. Without it the stock rose to 1,145. Both runs confirm
the displayed cost of 1,122. The immediate balance was eight food.

### Shared cargo orders and browser commands

At `421dd87627` both platforms use the same orders for taking a
passenger off a transport and launching a parked aircraft. The
simulation, data and 48 starting saves stayed the same. All
48 browser openings matched desktop. The browser and the native
worker agreed on 157 samples across upgrades, gates, flights,
transport and spells, plus 219 samples over a victory and a
defeat. The airport test restored a parked fighter, launched it
and selected it in flight. The browser also handled missing and
corrupt files, retries and a changed build.

Linux passed 10,866 tests with ten ignored. Both game profiles
linked and all eight live cases passed. Clippy passed in the Linux
workspace and on the affected crates for Windows and macOS.

## Batches 215 through 250

A worker can be on a passenger list while still checking a boarding
order. The [portable reader](ee-sim-native-replay.md#worker-transitions-at-batch-250)
now restores that step only when the saved order names the right
passenger and carrier. The writer also keeps a pending path's
ordered detours, a depleted building's death timer and the final
deactivation of citizens and fishing boats.

[Technology visits](../../crates/ee_sim/src/tech/nodes/visit.rs)
keep their operation through nested walks. Scenario commands preserve
class and unit identities across callbacks. Placement and visibility
use the original map and distinguish a missing area from a negative
test. The renderers, pathfinder and user interface use the same
engine rounding rules at their integer boundaries.

From `a303d75ab2` to `8637693e9c`, functions with at least three plain
integer arguments fell from 120 to 98. Numeric dispatch fell from
119 to 111. The 103 C type mentions and 40 explicit unsafe blocks
were unchanged. Both builds used the same game data from `147a6bf9e0`.

- The Linux gate passed 10,859 tests with ten ignored. Both profiles
  linked. Clippy passed on Linux and for Windows and macOS.
- Six games matched for 18,516 ticks and 30,508 decisions. Two late
  games matched another 2,744 ticks. All 28 scenarios passed and
  9,358 lines of editor replay matched.
- Each build loaded twelve native saves from the other at 1,000 and
  1,900 seconds. All 34,284 ticks agreed. The advancing input batches
  and save markers agreed even when the counts of idle packets differed.
- All 19 AI logs matched across 24,317,732 events. Ten captures
  across five profiles matched byte for byte and on 1,083 digests.
- All eight live cases passed. The Internet test passed all 18 stages,
  including transfer of a 255,257-byte game. Four LAN games agreed for
  4,134 ticks. Each lobby comparison differed only at the
  blinking caret. Matching the blink phase across the two runs gave
  25 identical images in each direction.
- Of 27 views, 24 matched exactly. Across the remaining three,
  497 pixels differed out of 21,233,664 pixels in the whole set.
  The two industrial views differed by at most one channel level
  and the volcano by two. The crater check passed.

## Batches 251 through 268

A fresh session can now [resume after every batch](ee-sim-native-replay.md#every-batch-with-a-fresh-session)
in the twelve recordings from batch 140. They include the 121 game
positions that the interval of 32 had missed.

A unit may change while a scenario effect, attack or production
callback runs. The caller checks the live record again before
using it. Herd rosters keep their slots and resolve a saved
identifier in the receiving world. A newborn can stay attached
to its parent when the two end up in different terrain regions.

The scenario editor checks the trigger and row as a pair. A
pending effect stays with its delay. Placement and visibility
share the footprint square. A sweep can stop on the first usable
tile without allocating a list of every ring.

At `9178d0f052`, including the browser menus through `a9f7064841`,
the source survey found 90 functions with at least three plain
integer arguments, 109 numeric dispatch matches, 103 C type
mentions and 40 explicit unsafe blocks.

- The Linux Rust gate passed 10,905 tests with ten ignored. The
  game and headless program linked in both profiles. Strict
  Clippy passed on Linux, for Windows and macOS and for the
  WebAssembly menu build. The script checks passed 61 tests.
- With the scripts at `00a9e2dce4` (folder hash `59455190`),
  the six games matched that build for 18,516 ticks and 31,154
  decisions. Two late games matched 2,744 more ticks. The editor
  replay matched 9,358 lines and all 28 scenario checks passed.
  An initial comparison with older scripts (`20a022da`) first
  differed at tick 1,235 on seed 4.
- All eight live checks passed. The LAN host and joiner reached
  physics ticks 2,671 and 2,674 at communications tick 195.
- On the 48-opening browser client, all starts agreed with desktop.
  The five command sequences and two complete games matched 376
  samples. A 1,126,447-byte save resumed in a fresh worker through
  tick 742. Both WebGPU and WebGL 2 played through a save and load.
- In a direct comparison with `421dd87627`, all 102 Linux UI
  views passed the state, content and image checks. 62 had
  identical RGB values. One blank-text capture timed out waiting
  for the training queue and passed on a repeat. Both builds
  failed the stored Windows comparison on the same 51 views
  and both measured 6.38% against the 5% editor region limit.
  Reference images and thresholds are unchanged.

## Batches 269 through 275

- **269 and 270.** Victory and the HUD use the same wonder countdowns. A tie goes to the
  lower player number. Skipped teams keep their slots. A single required wonder uses the
  earliest completion directly. Larger thresholds reuse one list across teams. Tests cover
  ties in reversed player order, an empty team, three wonders and the wrapping clock.
- **271.** Data writes stay inside the declared field, including arrays, level pairs, epoch
  flags and derived IDs. Tests check signed values and float bits between untouched neighbors.
- **272 and 273.** Keyboard and mouse share the double-press calculation. It keeps the
  strict deadline across a 32-bit millisecond wrap. Resuming with a key held updates the
  physical state without recording another press.
- **274 and 275.** Unit replacement reads the old and new class limits before changing
  the unit. Current and previous health use the same single-precision fraction and
  round to nearest with ties to even. Tests cover scaling 3 of 10 to a limit of 95,
  overflow and the separate treatment of a nonpositive maximum for power.

The integer signature count fell from 90 at batch 268 to 86 at `c0f7d1672f`. A picture
helper on the staging branch brought the total to 87 at `27eb5628fc`. Numeric dispatch stayed
at 109, C type mentions at 103 and explicit unsafe blocks at 40. See [the survey](../idiomatic.md#comparing-modernization-passes)
and [the handoff](../handoff/2026-12-26/HANDOFF.md) for the cutoff.

Checks at `27eb5628fc` ran with the scripts from `79cffd741a` (folder hash `5e78757e`).

- Both build profiles linked. The Linux Rust gate passed 10,911 tests with ten ignored.
  Strict Clippy passed on Linux and for the Windows and macOS targets.
  Cargo reported a future Rust compatibility warning in `block` 0.1.6 for macOS.
  The game and Python compilers produced identical bytes for all 39 tables. The unsafe
  and global state checks, 56 Classic script tests, Lua tests,
  79 harness tests and 10 owner report tests passed.
- With the same scripts on `9178d0f052` and `27eb5628fc`, seeds 2 through 7 matched
  on 18,516 checksums, 18,516 input batches and 31,154 AI decisions. Two late games
  with aircraft matched 2,744 additional checksums. The editor replay matched all
  9,358 lines. All 28 scenario checks passed.
- All eight live checks passed. Both Classic opponents were alive at the time cap. The
  LAN host and joiner both reached physics tick 2,670 at communications tick 196.
- All 102 Linux views passed a direct comparison with batch 268. 62 matched pixel for
  pixel. The LAN capture was interrupted and repeated. Against the stored Windows
  references both Linux builds missed the same 51 views. The editor region measured
  6.38% on both, above the 5% limit. No references or limits changed.
- The ordinary, late, units and transport captures matched between Rust builds for
  all 24 pairs (2,581 tag digests and 25,008,185,722 bytes per build). Both builds
  differed from the historical C++ captures on 2,119 of 2,372 recorded tag digests.
