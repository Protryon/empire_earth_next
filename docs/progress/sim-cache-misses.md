# Where a simulation tick misses the processor's caches (2026-12-22)

Ten headless games at once each take about one and a half times as long as one alone. They share no lock and no
memory, only the processor. So these notes count what one tick asks of the caches. Nothing here has been built yet.

**How it was measured.** Single-step traces of EE-SIM (Classic against Classic, Hard, Small, seed 2; the build of the
third performance batch), 8 million instructions each, played through a model of the Ryzen 5 3600X: 32 KB L1 for code
and for data, 512 KB L2, 16 MB L3. "Half a core" halves L1, L2 and TLB, as when two games share a core. The model has
no prefetcher and starts with empty caches, so real misses are fewer. The trace starts at the tick of the game time
given.

## Misses in a tick, a full core -> half a core

| game time | instructions | L1 code | L2 code | L1 data | L2 data |
|---|---|---|---|---|---|
| 300 s | 1.79 M | 49.0k -> 69.9k | 3.6k -> 8.0k | 16.9k -> 28.3k | 6.0k -> 9.4k |
| 700 s | 1.10 M | 62.0k -> 81.1k | 3.2k -> 7.6k | 12.1k -> 21.9k | 5.0k -> 7.6k |
| 1200 s | 1.66 M | 76.9k -> 103.1k | 4.6k -> 10.2k | 18.9k -> 31.7k | 8.0k -> 11.6k |
| 1700 s (one planning tick, cut short) | 5.42 M | 166.9k -> 218.0k | 11.6k -> 25.7k | 63.5k -> 96.2k | 29.9k -> 39.7k |
| 2600 s | 2.17 M | 124.8k -> 153.8k | 5.4k -> 13.3k | 25.0k -> 44.5k | 11.2k -> 16.1k |

Code misses L1 about three times as often as data does. Every unit's turn runs through most of the unit code once, so
the next unit finds little of it left. TLB misses are too few to matter.

## Cache lines of data in a tick, by structure

| structure | 300 s | 2600 s | bytes used of 64 |
|---|---|---|---|
| all | 4,722 | 13,715 | |
| `Unit` records | 1,972 | 5,920 | 13-17 |
| groups, in the per-tick validation of every running group | 420 | 1,518 | 8-19 |
| `UnitPhase::prepare`: the table of unit ids and the 56-byte arena slots | 260 | 462 | 22-23 |
| `AiStep::advance`, outside the units | 127 | 399 | 18-24 |
| orbital angles (`UnitEdit::AdvanceOrbitals`; only the renderer reads them) | 167 | 158 | 27-28 |

## The `Unit` record: what packing it could win

A record is 24 lines (1,536 bytes). A tick touches 13 to 15 of them for each unit. Nine are touched for every unit, and
use about 105 of their 576 bytes. The fields lie in the nested records `rts`, `unit`, `complex` and `physical_model`, so
reordering the fields inside one of them does not bring them together. Two trials of that kind showed no gain, but they
were timed with one game at a time only.

A third trial, on 2026-12-22, also made it slower: the fields of `complex` that most turns use, moved together onto 7
lines. It took 2.7% ±0.9 more processor time with one game alone and 0.9% ±0.6 more with ten games at once (quick
builds without LTO, not repeated in release). So don't reorder the fields inside one record again.

The upper bound: the same trace (seed 2, at about 1200 s, 213 units) with every 4-byte word of the record moved, the
words most units use first.

| misses in a tick | a full core | half a core |
|---|---|---|
| L2 data | 10,138 -> 8,091 | 14,171 -> 12,215 |
| L2 code | 6,006 -> 5,692 | 12,278 -> 11,731 |
| L1 data | 26.4k -> 23.9k | 41.6k -> 38.4k |

That is at most about 5% of a tick, if a miss costs 40 cycles. Real code would get a part of it: 14 of the 384 words
are used by nine units in ten, and 45 by half of them.

**To try it:** move the fields every unit needs into one small nested struct. The compiler keeps a nested struct
together, so this needs no `repr(C)`. Every user of those fields changes. Make the map of touched lines again first,
since the work on the units' turns changes it, and time the trial with ten games at once as well as with one.
