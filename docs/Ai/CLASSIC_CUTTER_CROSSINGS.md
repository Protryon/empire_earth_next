# A two-tile dodge on the walk to a tree

The [inland tree choice](CLASSIC_INLAND_WOOD.md) handles ship fire.
This trial concerned land forces that move into a previously clear walk.
Keep the existing dispatch and shelter orders. The extra detour failed
to keep the woodcutters productive.

## Selecting the cases

Review the 64 changed seats on 51001–51032 in the
[December comparison](CLASSIC_RELEASE_2026_12_28.md). During a home
alarm in Bronze or later, count a citizen killed on the map by an
enemy soldier while assigned to wood. Require a successful individual
gather order in the preceding minute, no deposit since that order and
at least 1,250 wood at both events. This finds 368 deaths. A last
order and the absence of a deposit do not prove that every route
was safe at dispatch.

Take the four seats with the largest counts. Apply
[the crossing trial](../../tools/classic_ai/pilots/recovery/cutter_cross.patch)
to the changed player at `0d2064827f`, keeping `dfc83bc86f` in the
opposing seat. Replay 51031 seat 2 through minute 270, 51026 seat 2
through 285, 51028 seat 2 through 270 and 51003 seat 1 through 300.
Use their original player settings. Check that the first different
command is at the first successful `cutters.cross` event.

The trial checks up to eight recent walks on a home alarm. A worker
with an exposed approach or tree can take a short step away from a
visible soldier. The return order goes through the usual route checks.
Leave the rest of the crew in place.

## What happened

There were 80 moves. Among 75 distinct workers with a minute left
in the shared window, 21 died in that first minute and none made a
deposit. Only the first redirected citizen in a game has a direct
same-history control. Compare each of those four at the same elapsed
time on both sides.

| Time after the first order | First workers dead | Wood from those four | Town citizen combat deaths | Deposits excluding wood |
| --- | ---: | ---: | ---: | ---: |
| 2 minutes | 1 → 0 | 0 → 0 | 28 → 26 | 5,319 → 5,284 |
| 10 minutes | 2 → 2 | 15 → 30 | 211 → 236 | 27,125 → 24,712 |
| 20 minutes | 2 → 2 | 15 → 30 | 382 → 468 | 50,735 → 49,689 |

[Paired windows](results/classic_pace_cross.csv) use the first
intervention as time zero. The order and one-minute counts repeat on
each window for the same game. The later fight can diverge, so the
town totals alone do not establish harm. On 51031 the first worker
lived long enough for one more delivery, then died within ten minutes.
That is too little evidence for another recall rule. A more promising
test would give an interrupted worker a new safe job.
