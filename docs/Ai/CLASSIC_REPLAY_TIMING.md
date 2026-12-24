# Classic replay speed on identical battles

The [earlier performance work](CLASSIC_SAVE_REPLAY.md#performance-on-the-same-battles)
also helped in longer runs through the middle of the game.
All 440 timed replays matched their uninterrupted games,
including AI state and simulation checksums. We [replay
each save](../../tools/classic_ai/replay_timing.py) two or four
times per executable.

## Through `d1b877558c`

Across [the full interval from `f540575408`](results/classic_pressure_fishspan.csv)
the same 105 game minutes took 260.34 seconds before and
163.22 seconds after. Throughput rose **59.50%**. Each
build played both maps four times. All eight pairs ran
faster and all 118,016 checks matched. Seed 888 gained
58.00% and seed 889 gained 61.20%. This direct comparison
includes the earlier gains below.

| Measure | `f540575408` | `d1b877558c` |
|---|---:|---:|
| Speed in simulation | 24.20× | 38.60× |
| Speed including startup | 22.10× | 36.06× |
| Total simulation seconds | 2,082.68 | 1,305.78 |
| Total seconds with startup | 2,280.58 | 1,397.49 |
| Total child CPU seconds | 2,260.46 | 1,385.10 |
| Mean peak memory per game | 300.1 MiB | 181.1 MiB |

### Last step from `47154a0c78`

Seven of eight [long pairs](results/classic_pressure_fishmid.csv)
and all 16 [late battle pairs](results/classic_pressure_fishbench.csv)
ran faster. The builds took turns on the same pairs of CPUs.
The long run saved 4.06 seconds of simulation per 105 game
minutes. All 187,616 checks matched. This measures the
whole batch, including the change to how fish swim.

| Window and measure | `47154a0c78` | `d1b877558c` | Throughput change |
|---|---:|---:|---:|
| Minutes 45–150, average simulation seconds | 168.11 | 164.06 | +2.47% |
| Average seconds including startup | 179.98 | 175.95 | +2.29% |
| Speed during simulation | 37.47× | 38.40× | |
| Mean peak memory per game | 180.9 MiB | 181.0 MiB | |
| Minutes 119–150, average simulation seconds | 54.44 | 52.28 | +4.12% |
| Average seconds including startup | 66.44 | 64.29 | +3.35% |
| Speed during simulation | 34.16× | 35.57× | |
| Mean peak memory per game | 175.8 MiB | 176.4 MiB | |

Long games gained 2.83% on 888 and 2.08% on 889. Late
battles gained between 3.35% and 6.13% per map. Other
tests shared this machine. Compare builds within a batch.

## Through `47154a0c78`

This batch showed little change. Across [two games from
minute 45 to 150](results/classic_pressure_crewmid.csv), four of
eight pairs got faster. Over [four late battles](results/classic_pressure_crewbench.csv),
seven of 16 pairs got faster. Builds took turns using each
core in a pair. The slightly slower mean is small relative
to the differences between passes.

| Window and measure | `013c27381a` | `47154a0c78` | Throughput change |
|---|---:|---:|---:|
| Minutes 45–150, average simulation seconds | 163.61 | 164.17 | −0.34% |
| Average seconds including startup | 174.80 | 175.42 | −0.35% |
| Speed during simulation | 38.50× | 38.37× | |
| Mean peak memory per game | 181.1 MiB | 181.4 MiB | |
| Minutes 119–150, average simulation seconds | 53.88 | 54.03 | −0.29% |
| Average seconds including startup | 65.79 | 65.89 | −0.16% |
| Speed during simulation | 34.52× | 34.42× | |
| Mean peak memory per game | 175.8 MiB | 176.4 MiB | |

All 187,616 checks matched. The starting executable here
includes [the attacker tile repair](CLASSIC_ATTACKER_TILE.md).
Both builds used the same frozen AI on each map. On the old
build, a separate batch of 16 simultaneous games from
Prehistoric covered 38.04 simulated hours in 212.23 seconds,
or 645 times real time including startup. Each job peaked at
242.4 MiB on average. A release build shared the machine.
The parallel workload tests how quickly we can compare
policies. Its speed depends on when each game finishes.

## Through `d4b53524c7`

Over [105 game minutes](results/classic_pressure_handmid.csv),
six of eight pairs were faster. The new build saved 1.05
seconds per simulation. Almost all the gain came from 888
(+1.13%). Seed 889 gained 0.08%. In the
[four late battles](results/classic_pressure_handbench.csv),
16 runs took 878.58 seconds against 878.80. The median pair
was 0.62% slower. The direction varied with the map and pass.

| Window and measure | `2e1a94c3c9` | `d4b53524c7` | Throughput change |
|---|---:|---:|---:|
| Minutes 45–150, average simulation seconds | 167.75 | 166.69 | +0.63% |
| Average seconds including startup | 179.03 | 177.90 | +0.64% |
| Speed during simulation | 37.56× | 37.79× | |
| Mean peak memory per game | 181.3 MiB | 181.1 MiB | |
| Minutes 119–150, average simulation seconds | 54.93 | 54.91 | +0.025% |
| Average seconds including startup | 67.27 | 67.11 | +0.24% |
| Speed during simulation | 33.86× | 33.87× | |
| Mean peak memory per game | 175.7 MiB | 175.5 MiB | |

All 187,616 checks matched. Absolute speed also changed for
the same executable between sessions. Compare each build to
its partner running at the same time on the same CPU pair.

## Through `2e1a94c3c9`

In [two 105-minute games](results/classic_pressure_tulipmid.csv),
six of eight pairs were faster. The new build saved 1.05
seconds of simulation per game. It gained 0.62% on 888
and 0.58% on 889. In the [late battles](results/classic_pressure_tulipbench.csv)
it took 0.18 seconds longer per game. Only one of those
four maps improved overall. Both changes are small compared
with the variation between individual runs.

| Window and measure | `e36e8e30d7` | `2e1a94c3c9` | Throughput change |
|---|---:|---:|---:|
| Minutes 45–150, average simulation seconds | 175.20 | 174.15 | +0.60% |
| Average seconds including startup | 186.72 | 185.95 | +0.41% |
| Speed during simulation | 35.96× | 36.17× | |
| Mean peak memory per game | 181.8 MiB | 181.2 MiB | |
| Minutes 119–150, average simulation seconds | 56.39 | 56.57 | −0.33% |
| Average seconds including startup | 68.69 | 68.93 | −0.35% |
| Speed during simulation | 32.98× | 32.87× | |
| Mean peak memory per game | 176.0 MiB | 176.1 MiB | |

All 118,016 checks on the long games and 69,600 on the late
ones matched. This tests the whole batch, including changes
to resource lookups. It cannot isolate a single change.

## Direct comparison over 105 game minutes

Across [four passes on each of two maps](results/classic_pressure_netleaf.csv)
`e36e8e30d7` ran **54.60% faster** than `f540575408`.
The average time to play from minute 45 to 150 fell from
268.50 seconds to 173.67 seconds. This saved 94.83 seconds
per game before loading. Seed 888 gained 54.17% and seed
889 gained 55.09%. Every pair improved. Mean peak memory
fell from 300.1 to 181.6 MiB per game.

| Measure | `f540575408` | `e36e8e30d7` | Throughput change |
|---|---:|---:|---:|
| Simulation speed | 23.46× | 36.27× | +54.60% |
| With startup | 21.37× | 33.87× | +58.49% |
| Total simulation seconds | 2,147.98 | 1,389.37 | +54.60% |
| Total seconds with load and startup | 2,358.19 | 1,487.87 | +58.49% |
| Total child CPU seconds | 2,327.76 | 1,467.36 | +58.64% |

The [last step on the same long games](results/classic_pressure_longleaf.csv)
from `855379d01a` to `e36e8e30d7` accounted for a 15.02%
gain, from 31.55× to 36.29× real time. The total simulation
seconds fell from 1,597.44 to 1,388.78. With startup the
totals fell from 1,689.08 to 1,480.90 seconds, a 14.06%
gain. Mean peak memory rose from 168.6 to 181.8 MiB.
Each of these two comparisons passed 118,016 checks,
including both AI states. The direct comparison measures
the full change without multiplying results from separate
sets of runs.

## The next simulator batch

On the [same four late battles](results/classic_pressure_leafbench.csv)
`e36e8e30d7` improved simulation throughput **17.14%**
over `855379d01a`. Game speed rose from **28.38× to
33.25×** real time, or 23.89× to 27.19× including startup.
All 16 pairs improved. The gains by seed were 17.21% on
914, 17.42% on 918, 15.20% on 922 and 19.50% on 928.
Each executable repeated each game four times. All
69,600 checks matched. Mean peak memory rose from 164.7 to
176.3 MiB per game.

| Seconds across 16 runs per build | `855379d01a` | `e36e8e30d7` | Throughput change |
|---|---:|---:|---:|
| Simulation | 1,048.39 | 894.96 | +17.14% |
| With load and startup | 1,245.42 | 1,094.46 | +13.79% |
| Child CPU | 1,224.15 | 1,073.27 | +14.06% |

The batch changed unit queries from Lua, script garbage
collection, counting workers on resources, turning to
gather and the formation search, among other work. The
timings measure the whole batch.

### Older checkpoints on a newer release

The [longer comparison](results/classic_pressure_widebench.csv)
reused the two minute 45 saves made on `7b5928825a`.
Both executables ran the original AI scripts through
minute 150. All eight pairs improved. Seed 888 gained
34.26% in simulation and 889 gained 35.01%. All
118,016 checks matched. Mean peak memory fell from
300.1 to 168.5 MiB per game.

| Seconds across eight runs per build | `f540575408` | `855379d01a` | Throughput change |
|---|---:|---:|---:|
| Simulation | 2,132.46 | 1,584.16 | +34.61% |
| With load and startup | 2,343.63 | 1,681.99 | +39.34% |
| Child CPU | 2,307.69 | 1,660.37 | +38.99% |

Game speed rose from 23.63× to 31.81×, or from 21.50× to
29.96× with startup. This older build interval overlaps
the 31.72% comparison below. The old executable has no
debug information. The later releases keep line tables.

## Later builds on the same four saves

These three tests use the same late battles on both sides.
Each comparison has four passes per executable per seed.
The [change to `41d8679e1e`](results/classic_pressure_newhandles.csv)
left throughput almost unchanged. The [next build](results/classic_pressure_modbench.csv)
was slower on three of the four maps. Twelve of its 16 paired
runs were slower in the simulation. The median change was
−0.87%. Peak memory averaged 165 MiB per game in both builds.

| Release pair | Simulation seconds | Change | With load and startup | Change | Child CPU seconds |
|---|---:|---:|---:|---:|---:|
| `1b1cb2f7f6` → `41d8679e1e` | 1,016.36 → 1,017.06 | −0.07% | 1,207.54 → 1,207.44 | +0.01% | 1,192.94 → 1,192.74 |
| `41d8679e1e` → `855379d01a` | 1,042.66 → 1,051.57 | −0.85% | 1,238.40 → 1,246.89 | −0.68% | 1,219.66 → 1,226.98 |
| `340e483175` → `855379d01a` | 1,062.12 → 1,045.11 | +1.63% | 1,260.63 → 1,245.66 | +1.20% | 1,239.96 → 1,222.91 |

The [direct comparison](results/classic_pressure_netbench.csv)
between the first and last builds in this series gives the
best estimate of the total change. The last build ran faster
in 14 of 16 pairs. Simulation throughput improved 1.73% on
914, 1.89% on 918, 1.19% on 922 and 1.78% on 928. Overall
speed rose from **28.01× to 28.47×** real time. Mean peak
resident memory fell 12.8%, from 189.2 to 164.9 MiB.
Including load and startup, speed rose from 23.60× to 23.89×.

All three comparisons matched 69,600 checks each. CPU load
varied between tests, so the absolute seconds for a given
release can differ across rows. Each comparison keeps the
same scripts from `cede6555d2` throughout. These figures
isolate the executable change from the new guard orders.
They do not identify the cost of any one commit.

## Four passes per build

[Four saves from minute 119](results/classic_pressure_clockbench.csv)
each ran four times per executable through minute 150.
Throughput improved by **1.47%** in the simulation and
**1.27%** with loading and startup. Game time advanced
27.84× and 28.25× as fast as real time in simulation. Average
peak resident memory fell 12.9%, from 189.3 to 164.9 MiB.
Across 16 simultaneous games that would save about 390 MiB
if all reached their peaks at once.

| Total seconds | `6b139ebb8a` | `1b1cb2f7f6` | Throughput change |
|---|---:|---:|---:|
| Simulation | 1,068.69 | 1,053.25 | +1.47% |
| With load and startup | 1,264.14 | 1,248.27 | +1.27% |
| Child CPU | 1,241.94 | 1,229.98 | +0.97% |
| With launcher | 1,273.17 | 1,256.85 | +1.30% |

Fourteen of 16 paired simulations were faster. The median
gain by pair was 1.08%. The average over four runs of each
save was positive on all four. Throughput improved 0.88%,
1.39%, 1.85% and 1.80% on 914, 918, 922 and 928. In the
first pass 922 alone ran 6.88% faster. With that pass
removed for 922, the total simulation gain over the other
15 pairs was 1.05%. All 69,600 comparisons matched.

The builds differ in several places, including the handling
of audio, object updates and animation. These timings
measure their combined effect in headless play. The share due to each
individual change remains unknown.

## Earlier comparison on the same four saves

[Four saves at minute 119](results/classic_pressure_handlebench.csv)
ran through minute 150 on each build. With two repeats that
is 16 replays with 2,175 checks each. The new build saved 0.89
simulation seconds across eight matched runs. CPU time rose
by 0.31 seconds. Differences this small can change sign on
another run.

| Total seconds | `340e483175` | `6b139ebb8a` | Throughput change |
|---|---:|---:|---:|
| Simulation | 526.72 | 525.83 | +0.17% |
| With load and startup | 623.43 | 623.29 | +0.02% |
| Child CPU | 615.66 | 615.97 | −0.05% |
| With launcher | 627.92 | 627.34 | +0.09% |

Seed 914 ran 0.82% slower in simulation. Seeds 918, 922
and 928 ran 0.73%, 0.69% and 0.10% faster. Average peak
resident memory was 189.3 and 189.1 MiB per run. The two
builds ran these busy late games at 28.24× and 28.29× game
speed before load time. A complete game includes a much
lighter opening.

## A longer test of the earlier gain

[Two games from minute 45](results/classic_pressure_midgamespeed.csv)
ran to minute 150. Each of the eight replays matched all
7,376 checks. These are different maps and a wider build
interval than the [original 26.2% result](CLASSIC_SAVE_REPLAY.md#performance-on-the-same-battles).
They measure overlapping work. Do not multiply the two gains.

| Total seconds | `f540575408` | `7b5928825a` | Throughput change |
|---|---:|---:|---:|
| Simulation | 1,034.94 | 785.70 | +31.72% |
| With load and startup | 1,132.14 | 830.04 | +36.40% |
| Child CPU | 1,124.08 | 824.13 | +36.40% |

Game speed rose from 24.35× to 32.07×. Average peak
resident memory fell from 300.0 to 192.7 MiB per run.

## What was held constant

Each pair ran concurrently on adjacent logical CPUs. We
swapped CPU assignments after each pass. Other games were
running concurrently. Each pair shared the same input file,
recorded scripts, data and tracing. We check the original
checkpoint with its own executable fingerprint, then compare
both replays to continuous play, including the load time on
the game clock, Lua memory, end time, winners, outcome and
complete tick stream. The [standard load comparison](../../tools/sim_oracle.py)
accounts for the local input counter resetting on load.

Use a save both releases can read. We discarded an initial
check with a 0.301 file because the 0.300 executable could
not start that game. The long tests use 0.300 saves. The
later executable read these older saves. All late comparisons
use 0.301 saves.

We divide the **time actually replayed** by wall time.
For example, a save at 7,140,506 ms reached 9,000,131 ms
in 70.4 seconds on 914. This is 26.4× real time. The driver
used to display 128× because it credited the entire game
to the replay. [The fix](../../crates/ee_game/src/sim_driver/driver.rs)
subtracts the clock at load for the console speed only.
The final game clock, reports, timings and checks are unchanged.

Throughput change is the ratio of earlier to later summed
seconds minus one. Peak memory is Linux child process maximum
resident set size in KiB. These measurements include tracing
and are specific to these seeds and builds.

## Reproduction

Run on Linux with two distinct logical CPUs per seed. Use
a new work directory with [group_base and its frozen
runner](CLASSIC_PLAYTEST_RECHECK.md#reproduction),
[play_pressure](CLASSIC_BUILDING_PRESSURE.md#reproduction)
and [set_base](CLASSIC_REPAIRS_AND_STORAGE.md#reproduction).
Set `bin` to a directory containing the ten release
executables, each named `ee-sim-<commit>`. Build with the same
profile, linker and compiler. The data path is `build/data-root`.
Use `EE_AI_EXP=deposits,spending` for capture and timing.

```bash
set -eo pipefail
export EE_AI_EXP=deposits,spending
bench_pair() {
    local dir=$1 seed=$2 at=$3 other=$4 cpu=$5
    python3 -I tools/classic_ai/replay_timing.py "$dir/out/$seed" \
        --source "$dir/selfplan/$seed" --incumbent "$base" \
        --runner "$runner" --at-ms "$at" --before "$exe" \
        --after "$bin/ee-sim-$other" --cpus "$cpu" "$((cpu+1))"
}
wait_all() {
    local pid rc=0
    for pid in "$@"; do wait "$pid" || rc=1; done
    return "$rc"
}

group_base ebc298f42b
exe=$bin/ee-sim-7b5928825a
for n in 888 889; do
    play_pressure "$work/early" selfplan "$n" 1 9000 2700000
done
bench_pair "$work/early" 888 2700000 f540575408 0 & one=$!
bench_pair "$work/early" 889 2700000 f540575408 8 & two=$!
wait_all "$one" "$two"

group_base cede6555d2
exe=$bin/ee-sim-340e483175
for n in 914 918 922 928; do
    play_pressure "$work/late" selfplan "$n" 1 9000 7140000
done
jobs=()
for spec in '914 2' '918 4' '922 10' '928 12'; do
    read -r n cpu <<<"$spec"
    bench_pair "$work/late" "$n" 7140000 6b139ebb8a "$cpu" &
    jobs+=("$!")
done
wait_all "${jobs[@]}"
```

The saved data here included an extra checkpoint at 90
minutes for 914, 922 and 928. To duplicate those capture
commands, pass `--verify-save-at-ms 5400000 7140000` together.
The extra save is unnecessary for the timings. In the
earlier comparison the harness labels the build that made
the save `before`, which is the *newer* of those two builds.
Read the full binary digest in each `timing.csv`, or use the
commit in these tables. Compare elapsed seconds across
all passes together. Running other jobs and changing the
CPU placement will affect the absolute numbers.

For the four-pass comparison, keep the same `late` saves
and run both newer executables against each one. The
`--source-exe` argument checks the original fingerprint
even when neither timed build produced the checkpoint.

```bash
jobs=()
for spec in '914 2' '918 4' '922 10' '928 12'; do
    read -r n cpu <<<"$spec"
    python3 -I tools/classic_ai/replay_timing.py "$work/clockbench/$n" \
        --source "$work/late/selfplan/$n" --incumbent "$base" \
        --runner "$runner" --at-ms 7140000 --rounds 4 \
        --source-exe "$bin/ee-sim-340e483175" \
        --before "$bin/ee-sim-6b139ebb8a" --after "$bin/ee-sim-1b1cb2f7f6" \
        --cpus "$cpu" "$((cpu+1))" &
    jobs+=("$!")
done
wait_all "${jobs[@]}"
```

Use the same four passes for the later pairs. Keep the
original executable for validating each saved game.

```bash
for pair in 'newhandles 1b1cb2f7f6 41d8679e1e' \
            'modbench 41d8679e1e 855379d01a' \
            'netbench 340e483175 855379d01a' \
            'leafbench 855379d01a e36e8e30d7' \
            'tulipbench e36e8e30d7 2e1a94c3c9' \
            'handbench 2e1a94c3c9 d4b53524c7' \
            'crewbench 013c27381a 47154a0c78' \
            'fishbench 47154a0c78 d1b877558c'; do
    read -r out before after <<<"$pair"
    jobs=()
    for spec in '914 2' '918 4' '922 10' '928 12'; do
        read -r n cpu <<<"$spec"
        python3 -I tools/classic_ai/replay_timing.py "$work/$out/$n" \
            --source "$work/late/selfplan/$n" --incumbent "$base" \
            --runner "$runner" --at-ms 7140000 --rounds 4 \
            --source-exe "$bin/ee-sim-340e483175" \
            --before "$bin/ee-sim-$before" --after "$bin/ee-sim-$after" \
            --cpus "$cpu" "$((cpu+1))" &
        jobs+=("$!")
    done
    wait_all "${jobs[@]}"
done
```

Repeat the long comparison with the original minute 45
saves. The newer loader reads the older checkpoint version.

```bash
group_base ebc298f42b
jobs=()
for spec in '888 0' '889 8'; do
    read -r n cpu <<<"$spec"
    python3 -I tools/classic_ai/replay_timing.py "$work/widebench/$n" \
        --source "$work/early/selfplan/$n" --incumbent "$base" \
        --runner "$runner" --at-ms 2700000 --rounds 4 \
        --source-exe "$bin/ee-sim-7b5928825a" \
        --before "$bin/ee-sim-f540575408" --after "$bin/ee-sim-855379d01a" \
        --cpus "$cpu" "$((cpu+1))" &
    jobs+=("$!")
done
wait_all "${jobs[@]}"
```

The longer tests use the same early checkpoint. Run
each pair on its listed CPUs.

```bash
group_base ebc298f42b
for spec in 'longleaf 855379d01a e36e8e30d7 0' \
            'netleaf f540575408 e36e8e30d7 6' \
            'tulipmid e36e8e30d7 2e1a94c3c9 0' \
            'handmid 2e1a94c3c9 d4b53524c7 0' \
            'crewmid 013c27381a 47154a0c78 0' \
            'fishmid 47154a0c78 d1b877558c 0' \
            'fishspan f540575408 d1b877558c 6'; do
    read -r out before after first <<<"$spec"
    jobs=()
    for n in 888 889; do
        cpu=$((first + 8*(n-888)))
        python3 -I tools/classic_ai/replay_timing.py "$work/$out/$n" \
            --source "$work/early/selfplan/$n" --incumbent "$base" \
            --runner "$runner" --at-ms 2700000 --rounds 4 \
            --source-exe "$bin/ee-sim-7b5928825a" \
            --before "$bin/ee-sim-$before" --after "$bin/ee-sim-$after" \
            --cpus "$cpu" "$((cpu+1))" &
        jobs+=("$!")
    done
    wait_all "${jobs[@]}"
done
```
