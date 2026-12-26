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
