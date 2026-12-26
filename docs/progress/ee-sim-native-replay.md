# Checking native saves without the game

The [standalone terrain test](../../crates/ee_sim/tests/standalone_native_terrain.rs)
can load native EE-SIM archives. A normal workspace test without save paths
returns early from the asset case. Count real-save coverage only when the
log lists the saves and the test received a matching Data directory.

## Reproduce the eight-save check

From the repository root, use a built EE-SIM and the same staged data as
the release check. Create a fresh collection or reuse an existing one.
Keep the saves until the standalone check finishes.

```sh
python3 -I tools/sim_oracle.py saveload native-probe --data build/data-root \
  --settings oracle,late,space,next --seeds 2 --at 1000,1900 --jobs 2 --input-tape --expect tools/saveload_expect.txt
```

Run the standalone test against all eight files. The command checks that
the test actually visited every requested archive. Pass the same
`--data DIR` or `--data open` to both commands. Both stage the media with
this checkout's scripts, tables and languages. The media tree can hold
older scripts even when its compiled tables match.

For older recordings use `--root PATH` to find the saves and
`--data-root PATH` to use the exact staged Data directory unchanged.
The Rust code always builds from this checkout. Without either data
option, the native command reads `build/data-root/Data` under the
selected root unchanged.

```sh
python3 -I tools/sim_oracle.py native native-probe --data build/data-root --require-tape --batches 11
```

Keep each save with its own `ct-2.txt` and `inputs-2.eeib` from the same
continued match. A successful save writes a marker at the current physics
tick. The standalone reader starts immediately after that marker, admits
zero-tick batches in order, then consumes the scheduled physics ticks.
It compares the processed input count, RNG, simulation time, unit count,
unit checksum, AI checksum and lockstep checksum at each boundary.
The save resets the input counter, so compare changes since the marker.

Use `--batches` to extend the comparison. Keep a continued trace long
enough for the requested interval. Missing rows, malformed batches and
missing required markers fail the check. Older fixtures lacking a tape
can run without `--require-tape` only over intervals without new inputs.
If a historical trace diverges, first compare a connected reload of
that exact save against the original continuation. Separately check a
fresh save and trace from the same release. Retain both results.

## Run one save with no reference trace

The `native_match` example consumes a data directory, a native save and
an EEIT tape. It requires neither the game nor a rendering device. Run
it from the workspace root after capturing the eight saves above. It
reads a prepared directory directly. Here we keep a matching stage
from a short run. You can also use a stage saved during recording.

```sh
python3 -I tools/sim.py --data build/data-root --slot native-example --keep-stage \
  --exe "$PWD/build/game/ee-sim" -- --seed 2 --game-seconds 1
dir=build/rust_oracle/native-probe-late
cargo run --locked -p ee_sim --example native_match -- \
  build/sim/stage/native-example/Data "$dir/save-2-1900.ees" "$dir/inputs-2.eeib" \
  > build/native-late.txt
python3 -I tools/sim_oracle.py native-trace build/native-late.txt \
  "$dir/ct-2.txt" "$dir/ct-2-load-1900.txt"
```

For a separate portable save check, append `--check-portable` after the tape
path. This stops at the first advancing batch, writes the match in memory,
checks that the simulation sample stayed unchanged and decodes the envelope.
It prints the physics tick and byte count on success. A rejection names
the first unsupported state. Do not use this abbreviated output with
`native-trace`. Use `--check-install` instead to create a second world from
the same catalogs, restore the checkpoint there and compare both samples
and processed input counts. This only checks the boundary.

Use `--resume-portable` to continue through the remaining tape in that
second world. The example also requires a byte-identical immediate resave.
It preserves the full trace format for `native-trace`. In a campaign the
simulation clock can already be running at the beginning of the recording.
Seek by completed physics ticks (`pt`), keeping the clock (`tick`) as a
separate field in the comparison.

The standalone `LOADED` line follows first-tick repairs. Compare it to the
original run's saved physics tick with the input count reset, as the
report-based test does. EE-SIM prints its reload header before those
repairs. Compare the two reload traces from CT 1 onward.

Output starts with the loaded state, followed by one line per communications
tick that advances physics. The session also consumes paused batches. The
runner stops when the tape ends. A tape cut at a valid batch boundary can
still represent a shorter replay, so use the report-based check below to
verify the original endpoint. The standalone data loader targets the
same source tables and weather defaults as the capture tool.

## Check the rest of a match

Keep `report-2.json` alongside the trace and input recording. To isolate
one save first and then check the full matrix, run

```sh
python3 -I tools/sim_oracle.py native native-probe --data build/data-root --setting late --at 1900 --through-end
python3 -I tools/sim_oracle.py native native-probe --data build/data-root --through-end
```

Add `--check-portable` to the native command to capture and decode a
portable checkpoint after the first advancing batch in each selected
save. The original session then continues against the recorded input.
This also checks that capturing the archive did not change the subsequent
replay. For a short run use `--batches 2 --check-portable`. The check
requires tapes and verifies a separate capture marker for each save.

To check continuation from a fresh world, run

```sh
python3 -I tools/sim_oracle.py native native-probe --data build/data-root --resume-portable --batches 2
```

By default the test saves after the first advancing batch. Move that
boundary with `--checkpoint-at 16 --batches 19` to resume for three more
batches. The position counts advancing batches from the native load.
The test drops the old session,
recreates the catalogs and installs the saved match. The transport counters
and input tape position stay with the runner. It compares the installed
state and every subsequent batch against the original trace. Require a
separate resume marker for every save. Use `--through-end` for full coverage.
All eight seed-2 saves reached PT 43,204 after a first-batch restore
at `1bd31cc0da`. This covers one checkpoint position in each tape.
A later save can introduce different active orders and retained units.

For a wider sample, use `--checkpoint-every` with a positive interval.
The runner checks every multiple of the interval and checks the final
batch once, even on a short last interval. For example, over 65 batches
with an interval of 32 it checks batches 32, 64 and 65.

```sh
python3 -I tools/sim_oracle.py native native-probe --data build/data-root \
  --setting oracle --at 1900 --release --through-end --checkpoint-every 32
```

This counts captures and decodes. If one fails, the runner reports the
save path, batch and communications tick, continues checking the tape and
fails the run after reporting all selected saves. Any replay mismatch
still stops the test immediately. Add `--resume-portable` to rebuild the
session from every checkpoint and compare the bytes of its next save.
The report separates restarts with more input to play from the final
round trip, which verifies the installed state and bytes once more.
A failed reload stops the test because later batches would use the
wrong session. Use `--checkpoint-at` with `--resume-portable` to isolate
one position with at least one more batch to play.

The optional `--release` flag uses optimized code. Build it separately from
other large Rust jobs on a memory-constrained machine. The debug runner
checks the same fields.

`--through-end` requires the input tape. The runner verifies the seed, exit
status, final physics tick and game time against the source report. Any
unconsumed command fails the comparison, even in a zero-tick batch. Save
markers at the final tick are harmless.

When investigating a first difference, reload the last good save in EE-SIM
and save again just before the difference. The new trace starts at
`LOADED` and numbers subsequent communications ticks from one. Compare
physics ticks to line up the runs. Test the original save again after a
fix since a second load can change the state under investigation.

If a recorded command precedes the difference, check sender and target
independently. A replant order for another player's granary runs only
when the message carries the host's slot, 254. For an AI decision with
identical prior commands, compare tile visibility. Rebuild sight only
after civilization upgrades and unit links have been installed.

## Calamities and three computer players

These two profiles extend the eight-save check to twelve. Select them
individually for standalone replay. To repeat the comparison from each
original save without another checkpoint, omit `--resume-portable` and
`--checkpoint-at 16`.

```sh
python3 -I tools/sim_oracle.py saveload native-extra --data build/data-root \
  --settings calamity,plains-medium-3ai --seeds 2 --at 1000,1900 --jobs 2 --input-tape
for setting in calamity plains-medium-3ai; do
  python3 -I tools/sim_oracle.py native native-extra --data build/data-root \
    --setting "$setting" --through-end --resume-portable --checkpoint-at 16 || exit 1
done
```

The calamity profile issues extra orders after taking the checksum at
five-minute intervals. The input tape alone cannot supply these orders.
The runner advances the schedule from the simulation clock and keeps
it across a portable checkpoint. For a single calamity save use
`native_match` with `--calamities` after the tape path. You can combine
it with `--resume-portable`.

## Campaign reload and portable continuation

The first Learning scenario exercises a chat log after the terrain, an
inactive computer that has never taken a turn, and a clock offset. Record
the first 80 game seconds, saving at the first boundary after 20 seconds.
Run from the repository root with a staged Linux build and campaign data.

```sh
set -eu
d="$PWD/build/rust_oracle/learning-first"
mkdir -p "$d"
python3 -I tools/sim.py --data "$PWD/build/data-root" --slot learning-source --keep-stage \
  --exe "$PWD/build/game/ee-sim" -- --seed 2 --game-seconds 80 \
  --campaign learning --scenario-index 0 --save-at "20000=$d/learning.ees" \
  --input-tape "$d/source.eeib" --checksum-trace "$d/source.ct"
python3 -I tools/sim.py --data "$PWD/build/data-root" --slot learning-reload \
  --exe "$PWD/build/game/ee-sim" -- --seed 2 --game-seconds 80 \
  --load-save "$d/learning.ees" --checksum-trace "$d/reload.ct"
cargo run --locked -p ee_sim --example native_match -- \
  build/sim/stage/learning-source/Data "$d/learning.ees" "$d/source.eeib" \
  --resume-portable > "$d/native.ct"
python3 -I tools/sim_oracle.py native-trace "$d/native.ct" "$d/source.ct" "$d/reload.ct"
```

A saved campaign retains the scenario load type in its options. Inspect
the AI trace if the first gather order disappears on reload. The saved
strategy should resume its memory. Fresh scenario starts still initialize
their own scripts.

## What the evidence covers

The fixture supplies compiled tables, unit scripts and the AI manifest to
the simulation. Construction starts from fresh Worlds. The test checks the
terrain and route, restores the saved weather, physics clock and random
streams, and compares continuation across a standalone checkpoint. It also
checks the decoded roster against the supplied content. Keep this separate
from the portable two-seat match replay in `standalone_physics`.

A decoded player or a successful class lookup cannot establish a playable
match. Unit holders, orders, computer controller references and running
scripts must resolve within the receiving World. Keep incomplete state
private. Compare the first admitted tick against the continued source
before extending the comparison to a full match.

For release evidence, retain the source revision, archive profile, seed,
save time, data revision and the first mismatching tick. Never refresh a
golden to accommodate a reconstruction error.

## Restoring a running turn (batches 126 through 129, 133 through 135)

For a moving unit, a valid saved order alone cannot reproduce the next
turn. Restore the graph search frontier, its costs and the unit it retains.
A path repair can move a sub-sector centre to a smaller patch of the same
region. Check the saved membership across the path before rejecting it.
An old image that has lost its tile must stay out of the influence scan.

Two portable records now preserve information needed after the first tick.

- [PRJ3](../../crates/ee_sim/src/world/effect_store/projectile_checkpoint.rs)
  carries the generated farm fields. Recreate ground and crop geometry with
  the original heights, construction state and sway after resolving the unit
  links. A field affects collisions even with the renderer absent.
- [EERS 8](../../crates/ee_sim/src/units/driver/offline_roster.rs) carries
  pending player alerts, their remaining times, the selected row and the ping.
  Restore these without announcing the alerts again. The terrain already
  accounts for the sight they grant. Each alert still has to release its
  share on expiry.

Direct replay and a portable reload after 16 advancing batches at
`f9ea022b1d` used batch 125 saves. Both matched seed 2 at 1,000 and 1,900 seconds
in all six settings through PT 43,204. Each check covered 17,142
communications ticks with the scripts from `147a6bf9e0`.

Repeating the portable reload after 64 batches with batch 140 saves
exposed three rejected checkpoints. Two were on the three-computer
plains map and one was in the `next` setting.

- At 1,000 seconds the last holder of a depleted tree was an image in
  the fog. [Decode the grid with its unit rows](../../crates/ee_sim/src/units/driver/offline_terrain.rs)
  so that a specific recorded image can justify a detached unit. An
  unrelated image or the unit list alone still fails validation.
- At 1,900 seconds a citizen was deciding whether to pursue its attack
  target. Another was dying. The [worker checks](../../crates/ee_sim/src/units/saving/offline_units/worker.rs)
  now admit these states with the correct class, citizen flag and order.
  Pursuit still requires an attack on a unit.
- In `next` at 1,900 seconds a victim still remembered its last attacker.
  The attacker was dead, detached from the AI and no longer indexed.
  Retain its identity only when that specific link exists. An empty tile,
  a resource link or an unrelated image cannot replace the victim.

At `ceab87d6f8` all 12 portable reloads after 64 batches matched the same
17,142 ticks with the same scripts. These fixes kept the checkpoint encoding.
These checkpoints sample two positions in the tape. An earlier portable
reader can lack state needed for this test, even if it reads a native save.

## Retained units at batch 160

The tile image of a depleted fish can outlast its naval body. The fish
keeps the dead command and bobbing phase. A victim can also retain a
fighter after the live index drops its ID. Reinstalling the dying state
looks up both by the keys assigned during allocation. A detached record
must still have a matching reference. The tests reject a fish with food
left in it and a dead attacker without a victim.

At `c6fe02302c` the oracle, space and next saves at 1,900 seconds failed
to take a portable checkpoint after 128 advancing batches. All three also
failed on the earlier reader. At `52aa61cb8e` the twelve saved games
from batch 140 matched to the end with a portable reload at 128.

A local diagnostic also tried to capture and check the archive after
every 32 advancing batches and on the last batch. All twelve original
tapes matched in both builds. Across 540 attempts, 81 passed before
the repair and 129 afterwards. The other 411 rejected the checkpoint.
This sampling test kept the original session running after each check.
Only the separate resume tests replace the running session.

## Repeated portable restarts at batch 214

With the scripts from `147a6bf9e0`, the reader at `a303d75ab2` replaced the
session every 32 advancing batches. All 528 restarts across twelve batch
140 saves matched the remaining input up to the next checkpoint or the
end of the tape. The twelve final checkpoints were also installed in
fresh sessions. All 540 checkpoints saved back to identical bytes.
The tapes matched over 17,142 communications ticks and ended at physics
tick 43,204. The same check passed on twelve saves from batch 180.

| Save time | Tapes | Advancing batches per tape | Restarts per tape | Final round trips per tape |
| --- | ---: | ---: | ---: | ---: |
| 1,000 s | 6 | 1,943 | 60 | 1 |
| 1,900 s | 6 | 914 | 28 | 1 |

To exercise the same interval on other builds, record seed 2 with
matching data and use one name for the six profiles.

```sh
python3 -I tools/sim_oracle.py saveload restart-sample --data build/data-root \
  --settings oracle,calamity,late,space,next,plains-medium-3ai --seeds 2 \
  --at 1000,1900 --jobs 2 --input-tape
for setting in oracle late space next calamity plains-medium-3ai; do
  python3 -I tools/sim_oracle.py native restart-sample --data build/data-root \
    --setting "$setting" --release --through-end --checkpoint-every 32 \
    --resume-portable || exit 1
done
```

The earlier 81 and 129 counts above covered capture and decode only.
The two save times come from the same six games in each build.
A follow-up checked capture and decode after **every** advancing batch
in each of the six saves from 1,000 s in batch 140. Of 11,658 attempts,
11,537 succeeded. All 121 rejections fell between sampled
positions. The calamity recording alone had eight failures in the
movement check, including batches 230 through 232. Four more positions
had detached units without a recognized owner.

- [Unit lifetimes](../../crates/ee_sim/src/units/saving/offline_units/lifetime.rs)
  follow references to removed workers, ships, trees and storage buildings.
  A worker may be finishing a job or switching to the next one. A blocker
  can survive outside the collision list. Group orders, terrain images and
  spells can each retain a unit after its live index entry disappears.
- [Wall sites](../../crates/ee_sim/src/units/saving/offline_units/sites.rs)
  keep their search order in an optional `EUSI` section. A paid site can
  stay under construction when the player can no longer place a new one.
- The [projectile section](../../crates/ee_sim/src/world/effect_store/projectile_checkpoint.rs)
  uses `PRJ4` for a heal emitter with a healer and a patient. The reader
  still accepts `PRJ1` through `PRJ3`. A bomb can be its own launcher
  when a calamity creates it that way. A unit in transit via Time Warp
  or teleport keeps its place in the traversal order if it still has one.
- The top bit of the disable reason carries the special attack flag.
  Older portable readers may reject these new records. The native save
  comparisons exercise a separate format.

#### Every batch of the twelve older saves

At `a303d75ab2` capture and decode succeeded at 16,955 of 17,142
positions. The six saves from 1,900 s repeat part of the same games.
Together the twelve recordings had 187 rejections, including 66 repeats
of the same failure in the same game at the same communications time.
All 121 distinct failures came between the successful 32-batch samples.
The every-batch count here covers capture and decode. The 32-batch
test also installed the records in a fresh session and resumed play.

## Worker transitions at batch 250

[Worker records](../../crates/ee_sim/src/units/saving/offline_units/worker.rs)
check a movement against its current goal and verify the unit that
owns it. A citizen may still check boarding after joining the
carrier's passenger list. The receiving world's copy of the order
can have a different live key. Both directions of the saved
relationship must still agree.

[Herd counts](../../crates/ee_sim/src/units/saving/offline_units/herds.rs)
can lag membership by one growth update. A dying fishing vessel
can still own its movement and gathering state. A removed citizen
can still have a final garrison order. These records keep their
remaining work and release their holders at the usual time.

The [codec](../../crates/ee_sim/src/units/saving/offline_units/codec.rs)
derives each row layout from the placement records. The two-way
native save comparison uses a separate format. It covers six game
settings and two starting times in each direction.

## Every batch with a fresh session

At `4a84ae97db` the same twelve recordings and data as at batch
214 passed two checks. For continuous play the check captured and
decoded each position without replacing the session. For the restart
check it installed each checkpoint in a new session and used that
session for the next batch. Both checks passed all 17,142 positions.
The overlap between saves at 1,000 and 1,900 seconds is intentional.

| Starting time | Recordings | Positions checked per recording | Restarts before the next batch | Final round trips |
| --- | ---: | ---: | ---: | ---: |
| 1,000 s | 6 | 1,943 | 11,652 | 6 |
| 1,900 s | 6 | 914 | 5,478 | 6 |
| Total | 12 | | 17,130 | 12 |

All twelve reached physics tick 43,204. The last save of each tape
loaded and saved back to the same bytes. To reproduce these checks,
use the [batch 214 commands](#repeated-portable-restarts-at-batch-214)
with `--checkpoint-every 1`. Omit `--resume-portable` for the
continuous capture and decode run. Keep it for the restart run.

Repeated restarts failed on eleven of the twelve tapes even
after the record fixes. The first query for computer influence could
run while a new unit was only partly placed. Building the table at
that point counted the incoming unit once in the scan and once more
when placement finished. [Session startup](../../crates/ee_sim/src/units/saving/world_save/native_store.rs)
now builds the grid from the loaded roster before callbacks can
place a unit. The reader still rejects an inconsistent grid.
