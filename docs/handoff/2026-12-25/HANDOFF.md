# Handover: the Rust modernization, paused on 25 December 2026

For the next agent that coordinates this work. **The owner has paused it.** Start no new slice and no lane until they
say so. `CLAUDE.md` has the project's rules, `docs/PORTING.md` how lanes and branches work.

## State

- Batch 33 (138db18df0) is on `rust` since 25 December, 03:59 UTC. All its lanes are finished and stopped.
- After it came 8cbc7e45cc, a repair of the file search: GitHub's Windows job had failed on 138db18df0 with two tests
  (`fs::golden_spec`), while its Linux job passed. **First thing to do: see whether the `ci` run of 8cbc7e45cc, or of
  a later commit, is green on Windows.** These tests run on Windows only.
- Another session of the owner pushes to `main` too (Classic AI trials, the renderer's speed). Fetch before you push,
  and merge.

### What was checked on 138db18df0

| Check | Result |
|---|---|
| All tests on Linux | 10,570 passed, 0 failed, 10 ignored |
| Clippy, warnings as errors | Linux, Windows and macOS targets clean |
| Games against batch 32 (014d8d6584) | seeds 2 to 4 and two late games: the same checksums |
| `tools/sim_editor.py`, `eedata.py check`, `cppgate` | pass |
| Live runs on Linux | 12 of 12: orders and building from the main menu, two LAN games, settings, both editors, screens |

**Not done:** the full `tools/gates.sh`, the game on a real Windows or macOS machine, an Internet game.

### Numbers

| | 22 December | Batch 33 |
|---|---|---|
| Number constants | 10,713 | 1,701 |
| Global locks | 181 | 65 |
| Global atomics | 82 | 31 |
| Unsafe places | 83 | 59 |

`coordinator/modcount.py COMMIT` counts them (see "Tools"). Its "old renderer lines" says 0 since `gfx/` became
`scene/` and `effects/`: that is the new name, not a gain. 25 files still have more than 1,500 lines, about half of
them tests or tables.

## What the owner has decided

Don't ask these again.

- **Pause** after batch 33. The offer to continue was answered with "Only free up disk space, stay paused".
- Use [the current branch workflow](../../PORTING.md#branches-and-the-flow-of-work). Publish validated work on `main`.
- **Scenario messages in a game with several people:** a message lasts the same game time for everybody, and the host
  sets the length of spoken ones. Decided, but **not built**: see "Parked work".
- **Skipping a cinematic:** only the host, and then for everybody. **Closing the window** in a network game says
  goodbye and takes at most two seconds. Both are in batch 33.
- **Splitting long files:** yes, the units' files too. Done, as pure moves.
- **The interface's reference pictures** (`tests/iced_references`): keep the frame corners, and replace the pictures
  only after a run on Windows.
- **No crash report** that needs more `unsafe`; `.github/workflows/windows-exe.yml` stays as it is.
- **The computer player's 50 extra citizens** of the original stay out.

Offered and not taken up, so still open: the full gates with a playtest on Windows and macOS (recommended as the next
step), and the removal of the "unit hack".

## Parked work

These branches exist only on the owner's Linux machine, not on GitHub. None is on `rust`. Their notes are in
`docs/progress/` on the branch.

| Branch | What | State |
|---|---|---|
| `rust-dialog-queue` d57478b995 | Scenario messages by game time | Draft, never compiled. `shared-messages.md` lists what is missing and the proof it needs |
| `rust-player-number` 3f164b6ad8 | A player's own number as `PlayerId` | Never compiled; `typed-handles.md` |
| `rust-sim-ai-events` 1fb7ec179f | Types for the events and refusals of the AI scripts | Never compiled; `typed-operations.md`, thirty-third round |
| `rust-ai-events-draft` 231a13a37e | Fields for the AI's strategy events | Draft; overlaps with the one above |
| `rust-base1-left` 1efce1f19d | Graphics quality, EE-SIM's lobby options, two screens' controls | Clippy clean on Linux; tests, Windows and a live run missing; `rust-base1.md` |
| `rust-game1-sound-load` b7ea9b5138 | A sound's file decoded without the sound manager's lock | The tests of `ee_audio` have not run |
| `rust-ops2-split-units` 2b8c4c2d7c | Two records private again after the split | Two lines, clippy clean on Linux and Windows |
| `rust-ops2-codes` 2b87779e95 | Removes the "unit hack", a developer's tool that never worked here | Waits for the owner; needs a merge |

Many older `rust-*` branches hold earlier versions of work that landed in another form. Nobody has compared them, so
don't delete them unseen. `swift-ocean` and the `ee-mods*` and `mods-*` branches belong to other sessions.

Next steps the lanes proposed: a `Statistic` type for a player's 31 series, `Result` for `SaveIo`, a typed
`MessageThread<M>`.

## Known faults

1. **Scenario messages in LAN games:** each machine closes a message by its own clock, so games that wait for one can
   drift apart. The draft above is the repair.
2. **Cinematics:** while a message box with an OK button is open, it takes Escape, the host's too. By reading, this
   was so before batch 33. It belongs to 1.
3. **A save with calamities plays on differently:** seed 3, saved at 2401 s, differs two ticks after the load. Batch 32
   does the same. One of 16 such saves; the cause is not known.
4. **A crash or a pulled cable** still makes the other players wait for about a minute. When the host closes the
   window, the others stand still for 7 to 10 seconds: that is the change of host itself.
5. **Change of host:** the others try to connect to the new host only once, and a tick may be missing when the old
   host's machine dies. Both by reading.
6. **Windows:** `MessageBoxA` can show a file name with wrong letters.
7. `tools/port/sim_owner_calls.py` has failed since 94d88b2cbc (22 December). No gate uses it.

Not seen live: patrol orders, rain and snow, skipping with F1, a change of host during a cinematic, Alt+Tab and back
on Windows and macOS.

## Tools

The coordinator's scripts, the running notes (`night_notes.md`) and the lanes' brief (`BATCH4.md`) are in
`.dev/worktree/brave-harbor/build/coordinator/` on the owner's Linux machine. They are untracked and hold notes that
are not for the public repository. Some scripts name the worktrees `landing` and `brave-harbor`.

| Script | What |
|---|---|
| `heavy.sh CMD`, `heavy_front.sh`, `heavy_live.sh` | Run a command in one of five machine-wide slots, so that the lanes don't run out of memory |
| `look.sh` | Free memory, disk, slots and queues |
| `land2.sh CRATES` | All tests, in `landing` |
| `wincheck.sh WORKTREE windows` (or `macos`) | The lint for another system. Trust only its line `CHECK PASS` |
| `cmp.sh BASE NEW`, `late_cmp.sh`, `bis.sh` | Games of two commits, compared by checksum |
| `b29_round.sh HASH BASE` | The whole round: tests, lints, games, the editor script, the live runs |
| `push.sh LOG` | Historical helper for `rust`. Use the current `main` workflow for new pushes. |

The compiler's output of all lane worktrees was deleted on 25 December to free space. The first build in each takes
longer, and the test program of a commit has to be built again.

## Lessons of these batches

- **Judge a check by what it prints,** not by an exit code read after another command. A Windows lint was reported as
  passed that way, and it had failed.
- **Stop when a gate says FAIL,** also when the cause seems known. Batch 32 went out a minute too early.
- **Some tests run only on Windows.** A change of the file layer is proven only when GitHub's Windows job is green.
- **Moving files breaks tools** that name them by path. Run `eedata.py check` after every move.
- **Two slices can merge without a conflict and still not compile.** Run clippy over the whole workspace after every
  merge, before you name a new base.
- **A stricter rule for loading saves** must first load the old files; one refused intact saves.
- **Bisecting:** skip f56127455b, which only moves files and doesn't compile.
- **Ask the owner before a change that moves code across the whole repository,** and explain what it is for.
