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
python3 -I tools/sim_oracle.py saveload native-probe --settings oracle,late,space,next --seeds 2 --at 1000,1900 --jobs 2 --expect tools/saveload_expect.txt
```

Run the standalone test against all eight files. The command checks that
the test actually visited every requested archive. Use `--root PATH` for
saves from another checkout and `--data-root PATH` to select its matching
Data directory explicitly. The Rust code always builds from this checkout.

```sh
python3 -I tools/sim_oracle.py native native-probe
```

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
