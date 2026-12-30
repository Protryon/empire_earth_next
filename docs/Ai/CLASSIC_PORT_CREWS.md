# A reachable coast can still have no safe builder

In the [earlier Navy Yard test](CLASSIC_FINAL_TARGETS.md), the late
search ran out of instructions when workers could not reach an island.
The shared land check handles that case. A different failure came up in
seat 1 on 55418 with the army assembly trial. Classic was down to one
soldier, with 34 of its 53 citizens idle at the previous sample. It was
turning down work because the approach was exposed. At 11,804,588 ms,
during a port search, the callback exhausted its two million instructions
in the builder reach check. This invalidated the comparison.

## Change in `199e0c58ae`

[Port placement](../../data/ai/classic_lua/build.lua) only needs to know
whether a free builder could reach a Dock or Navy Yard safely. For this
search, check command reservations before grouping workers by origin.
A reserved worker must never hide another free citizen on the same tile.
Given a free citizen, the route and danger checks for the port depend
on the worker tile and the destination. Stop on the first safe route.
Keep the usual reach check for crews on several islands and the common
land shortcut for workers on one island. Final dispatch still chooses
the nearest eligible worker with the existing ID tie break.

The [regression](../../tools/classic_ai/shore_builder_tests.lua)
puts 209 workers on two tiles. Rejecting all 48 sites takes 96 route
checks. Opening one route at the last site finds the right worker.
The test also covers a reserved worker sharing a tile with a free
one and an isolated worker on another island.

## Replay

Use the same Prehistoric start, low resources on seed 55418,
assembly in seat one and unchanged Classic in seat two. Compare
`862a1239e3` and `3e88cbe7de` with the same simulator. The latter
has the same port change as the release. Through 11,804,075 ms,
the final command before the failure, all **23,068 command receipts**
matched byte for byte including balances, 10,255 in seat one and
12,813 in seat two. The fixed replay passed the original failure
and ended at 12,220,916 ms without an AI error. Seat two won.

Keep the original result flagged. Repeat all three games of this map
with the port change in both controllers to measure army assembly.
A losing game still has to run to completion.
