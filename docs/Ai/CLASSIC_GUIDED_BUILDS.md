# Faster games for Classic experiments

The profile-guided Linux simulator reproduced all 16 plain games.
We switched the continuing experiments to the faster executable
for each revision. Keep the same executable on both sides of a
comparison, including continuations. A speedup gives us more
replications per hour. It does not count as an improvement in play.

| Source and timings | Plain game seconds | Guided game seconds | More games per hour | Median per pair | Including setup |
|---|---:|---:|---:|---:|---:|
| [7284b8dc55](results/classic_roll_profile_game.csv) | 1,360.85 | 1,096.09 | +24.2% | +23.9% | +22.6% |
| [21cd0102dd](results/classic_roll_profile_retests.csv) | 1,503.16 | 1,181.65 | +27.2% | +27.1% | +25.5% |

Each row covers eight pairs. Compute throughput from the sum of
plain times divided by the sum of guided times. Including setup
uses the corresponding totals of 1,456.69 / 1,188.00 and
1,595.17 / 1,270.79 seconds. These are sums across concurrent jobs.
An early game end on 1567 is included on both sides.

## What we held fixed

Start both builds on the same configuration and scripts. Alternate
the submission order. Use a 150-minute cap. Compare both lower
resource games and the higher resource playtest setup on the
newer source. Include a mix of seats, draw counts and policies in
the older replay. The playtest map occurs four times on the newer
build. These are simulator timings on this machine under AI test
load, with a small selection of maps. Compiler options also differ
from the saved release builds, so we cannot isolate the contribution
of profiling alone or predict client performance.

All 168,109 checksum records agreed byte for byte. All 1,231,535
ordered EE-AI and EE-GAME lines excluding profiler lines agreed.
The game reports matched after dropping wall timings. The comparison
also checks the last checksum against the game end, rejects a gap
or missing partner and requires one pair of executable hashes per
table. Both hashes are in each row.

## Build notes

* Use [the eight training games](../../tools/pgo.py) from
  `7284b8dc55`, seeds 101–108. Call `pgo.train` with three
  private stages and the matching revision's game data. Use
  `ee-sim`, release, explicit `x86_64-unknown-linux-gnu` target,
  locked offline dependencies, no incremental builds and
  `CARGO_PROFILE_RELEASE_DEBUG=0`.
* Run separate training builds for Rust and C. On this host the
  Rust and Clang profile runtimes have different LLVM versions.
  For Rust, pass `-Cprofile-generate=<raw> --cfg pgo_gen`,
  train and merge the eight profiles with `llvm-profdata merge -sparse`
  from the Rust sysroot. For `21cd0102dd` only, the temporary training
  copy used `libc::exit` at the simulator exit so the counters were
  written. Both measured binaries used the original source.
* For C use Clang 21 and `-DLUA_USE_JUMPTABLE=1`. In the C training
  build add `-fprofile-generate=<raw>`, enable `pgo_gen` and link
  Clang's profile runtime, forcing `__llvm_profile_runtime` and
  `atexit` with `-u` and linking `libc_nonshared`. Merge with
  `llvm-profdata-21`. Both revisions have the same C sources and
  headers, so we used the same C profile.
* Rebuild uninstrumented sources with `-Cprofile-use=<rust.profdata>`
  and target C flags `-DLUA_USE_JUMPTABLE=1 -fprofile-use=<lua.profdata>`.
  Keep both plain binaries for replay checks.

## Recheck a pair of run directories

Set `root` to the experiment directory with each pair under
`rng*/<seed>` inside the named slow and fast directories. Set `work`
to an empty output directory and `p` to `tools/classic_ai/pilots/recovery`.

```bash
python3 -I "$p/copper_guided.py" "$root/rng_pg_slow" "$root/rng_pg_fast" "$work/profiles72.csv"
python3 -I "$p/copper_guided.py" "$root/rng_pg21_slow" "$root/rng_pg21_fast" "$work/profiles21.csv"
```
