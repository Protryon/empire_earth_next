# Rust modernization through batch 275

The numbered passes ended on 26 December 2026. The source measurements use
`27eb5628fc`, with the Classic scripts from `79cffd741a`. This keeps the comparison
reproducible as other work lands on `main`. The
[25 December handoff](../2026-12-25/HANDOFF.md) records the earlier pause and owner decisions.

## Where to stop

| Source survey | Batch 33 | Batch 180 | Batch 250 | Batch 275 |
|---|---:|---:|---:|---:|
| Functions with at least three plain integer arguments | 357 | 126 | 98 | 87 |
| Numeric dispatch matches | 175 | 131 | 111 | 109 |
| C type mentions | 366 | 103 | 103 | 103 |
| Explicit unsafe blocks | 40 | 40 | 40 | 40 |

At batch 275 the first two [survey](../../idiomatic.md#comparing-modernization-passes)
rows overlap in 35 places, leaving 161 distinct signatures. Of those, **92 are in test and
recording code**. That includes 26 in test sections, 9 test helpers in other modules,
48 in fixtures or replay drivers and 9 in unit capture modules.

Of the remaining 69, 31 are in `ee_sim`, 10 in `ee_game` and 9 in `ee_base`. Each source
location counts once. For instance, both the network trait and its implementation
declare `start_send_to_all_and_wait`. The two matches describe a single interface.

Retain the regression checks. Revisit a specific interface when a caller mixes two kinds of
ID, a recording drifts, a playtest exposes a fault or a profile shows a cost. Converting
width, height and scale to new types just to reduce the count offers little evidence
of a benefit.

## What changed since the pause

- [Shared messages](../../progress/shared-messages.md) keep the same wait on every seat.
  The host supplies voice durations and controls skipping, including after migration.
  Use the same build on every seat.
- [Batch 36](../../progress/modernization-passes.md#batch-36) repaired the seed 3 calamity
  save at 2,401 seconds, UTF-8 file names in Windows errors and the simulation owner report.
  The live runs also covered [rain and snow](../../progress/rust-dx1.md#rain-and-snow).
- [Portable replay](../../progress/ee-sim-native-replay.md#every-batch-with-a-fresh-session)
  passed all 17,142 positions in the twelve recordings. The restart check used a fresh
  session for 17,130 continuations and round-tripped twelve final saves.
- [Batches 269 through 275](../../progress/modernization-passes.md#batches-269-through-275)
  covered wonder standings, data field bounds, double presses and unit replacement.
  The same section lists the comparison builds and results.

## The combined desktop build

Two `resize` methods added on `rust` take width, height and scale. Including these
brings the integer count to 89 at `b5d9f2e053`. The first two survey rows now cover
163 distinct signatures, including all 161 from batch 275.

- [#45](https://github.com/Protryon/empire_earth_next/pull/45) caches the local adapter
  list and refreshes it in the background. The first read still gets the current addresses.
  The cache refreshes after five seconds and adds one mutex, bringing the count to 66.
  Direct and cached queries agreed on 38,000 lookups, including eight concurrent readers.
- [#46](https://github.com/Protryon/empire_earth_next/pull/46) can change a match result.
  Outside scenarios, the `defeat_without_recovery` rule now counts a paid citizen training
  or queued at a live, finished town centre or capitol. The player can recover even when
  there is too little food left for another purchase. The new rule changed 4 of 2,048
  defeat cases in a comparison with the previous implementation.
- [#44](https://github.com/Protryon/empire_earth_next/pull/44) adds the AI name and difficulty
  to default computer names. Custom and scenario names stay as written.
  **New saves use version 0.305.** Earlier builds reject them.
  The new reader keeps the names in old saves. See [save compatibility](../../progress/shared-messages.md#restoring-a-game).

All 102 views passed the direct Linux comparison for #44. The Windows references on
Linux had one additional miss on the timeline. The 753 pixels that changed were all
in the label where `Computer #1` became `Classic (Medium) #1`. The graph was unchanged.
At 800 × 600, a long AI name with a team suffix can still be shortened with an ellipsis.

Four two-player games with orders to gather and move exercised both Classic on Medium
and Age of AI on Hard. The displayed names matched the selected engines on both machines.
Host and joiner agreed on all 9,002 checksums. Two further games resumed a waiting voice
message from [saves in both formats](../../progress/shared-messages.md#restoring-a-game).
The 16 older 0.303 restores agreed with their controls across 22,856 ticks.

For a second comparison, both desktop builds used the scripts at `e0a55c6d0c`
(folder hash `36f26b76`). With seeds 2 through 7, batch 268 (`9178d0f052`) and the
build with all three changes (`be6c584b17`) matched on all 18,516 checksums and
31,154 AI decisions. The six complete recordings of player inputs matched byte for byte.

All 30 new saves had a 0.305 header. Twelve covered six game settings at 1,000 and
1,900 seconds. Eighteen covered the six standard seeds at 600, 1,350 and 2,100 seconds.
Across 44,916 ticks, every reload matched the uninterrupted game from the first tick
after loading to the end. The comparison accounts for the input counter resetting
on load.

## Specific work worth reopening

1. A [host lost partway through a turn](../../progress/rust-game1.md#losing-part-of-the-last-turn-25-december-2026)
   can leave survivors with different inputs. The new host can then turn a player into an observer.
   Test both recipients of the last broadcast. A retry alone cannot restore missed orders.
   Keep protocol changes separate from cleanup.
2. Play on Windows and macOS, including focus loss and return, audio and host migration.
   The [UI results](../../progress/modernization-passes.md#batches-269-through-275) separate the
   direct Linux comparison from the stored Windows pictures. Keep the frame corners and
   review any new reference pictures on Windows.
3. [Age of AI, seed 4 with calamities](../../progress/modernization-passes.md#batches-78-through-89)
   divided by zero in `core_spot` at 320,062 game milliseconds on both comparison builds.
   Treat this as a separate AI behavior decision. Reproduce it against the target scripts
   before changing the expected trace.

Fetch `origin/main` first and follow [the porting checks](../../PORTING.md#the-checks).
Check the AI folder hash in each game log before interpreting a difference. Keep the original
C++ captures and UI references. A match between two Rust builds only covers the tested change.
Push the validated commit to `main` following the [branch workflow](../../PORTING.md#branches-and-the-flow-of-work).
