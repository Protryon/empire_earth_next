# When does help reach a raid?

[Game five](CLASSIC_GAME_5.md) prompted a test of [individual miner
dodges](CLASSIC_MINER_DEFENSE.md). To judge whether a dodge buys time,
look at how long the attacker stayed busy, when someone could help
and who actually took damage. The first two can differ by seconds.
A soldier can walk past a fight or have orders elsewhere.

## Reading the log

Up to and including `ca3bfd9b34`, the game printed `guard=-1:-:0`,
`guard0=-1` and `guard_ms=-1` even when soldiers were already present.
Treat those three fields as missing in older logs. The counts
`own` and `own0` still give the number of soldiers within ten tiles.
In newer logs the three fields describe **physical presence**.

| Event | Field | Measurement |
| --- | --- | --- |
| `next.raid` | `guard0` | Distance from the first worker hit to the nearest soldier at that instant. |
| `next.raid` | `guard_ms` | Time in game milliseconds from that hit until the first observation of a soldier within ten tiles of the **original** hit location. Zero for immediate cover. |
| `next.death` | `guard` | Distance, unit type and unit ID of the nearest soldier at the death location, separated by `:`. |

Only the worker's own living, armed land troops and military heroes
outside transports and buildings count. A tower has separate fields.
The nearest soldier can be farther than ten tiles. Distances round
down after comparing squared distances. Equal distances resolve to
the lower unit ID. A displayed distance of ten can be just outside
the radius. Use the counts for coverage. A missing soldier or an
off-map death gives distance −1. A missing arrival gives time −1.

Hits within 20 tiles of the initial site and at most 30 seconds after
the last hit can extend a raid. The summary appears after more than
30 quiet seconds. A recording can end with an open incident. Match
a death to a summary using the seat and incident ID. Do not assign
every death near the mine to the first raid.

The [simulator](../../crates/ee_sim/src/ai/next_game.rs) checks the
first hit directly. When trace logging is enabled, the normal AI
roster scan then checks for soldiers until the first observation or
the end of the 30-second quiet period. A visit between scans can go
unseen. Help can arrive after the last hit. Compare `guard_ms` with
`ms`, the interval from first to last hit. Position alone gives no
credit for hitting the attacker. The [trace state](../../crates/ee_sim/src/ai/trace_stats.rs)
stays outside the script view and the saved simulation.

## Verification

Use the same small gold mine, six miners and both player seats
with a fixed orientation. Three swordsmen or four phalanxes appear at 18
seconds. Either no defenders spawn or a group of phalanxes spawns
3, 10 or 21 seconds later. The [replay checker](../../tools/classic_ai/battles/guard_trace.py)
compares deployment, soldier IDs and types, arrival times, proximity,
losses, end state, every timed AI event and every simulation hash.
It permits the three field changes on their own events. Wall clocks
and profiling samples are outside the comparison.

| Delay after the attackers spawn | Already nearby | Arrived later | No help |
| --- | ---: | ---: | ---: |
| 3 s | 4 | 0 | 0 |
| 10 s | 1 | 3 | 0 |
| 21 s | 0 | 4 | 0 |
| No defenders | 0 | 0 | 4 |

The 16 first incidents took between zero and 13,238 ms to receive
help when it was available. The seven positive waits ranged from
625 to 13,238 ms. Of 48 worker deaths, 23 had a soldier to identify.
One undefended worker survived the first incident and died in a
later incident that was still open at the 210-second limit. Across
the paired games 15,156 timed events including 352 hashes matched
after substituting the old placeholders.

An ordinary 45-minute Classic game from Prehistoric on seed 1954
provided a separate check of both seats. The two builds produced the
same 3,168 tick records, 7,723 game log records and 270 simulation
hashes after accounting for the three fields. Soldiers were within
ten tiles at eight of nine first hits. On the ninth, the starting
distance rounded down to ten. The first observation inside the
radius came 4,370 ms later.

## Repeat

Build `ee-sim` once from `ca3bfd9b34` and again with the two Rust
files in this change. Keep the executables in separate paths whose
names start with `ee-sim`. Use the same data and scripts for both
games. The comparison used debug builds because the usual PGO
executable predates the trace change. From the report checkout,
with `$before`, `$after` and a new `$out` as absolute paths, run

```bash
set -eu
check=tools/classic_ai/battles/guard_trace.py
python3 -IB "$check" "$out/mines" --exe "$before" "$after"
export EE_AI_EXP=deposits,spending
for build in before after; do
    python3 -IB tools/classic_ai/local_duel.py "$out/duel/$build" \
        --exe "${!build}" --random-civ --seed 1954 --seconds 2700
done
python3 -IB "$check" "$out/duel" --match
```
