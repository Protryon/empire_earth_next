# Opening mines and food security

## Decision recorded before confirmation

Compare `0b66fb7915` with `01a29fa3f5` on fresh maps 51701–51716.
Each map gets a control mirror and two games changing one seat at a
time. Play Standard Prehistoric, Medium Classic, random civilizations,
Small Continental, balanced Low and High resources, to victory or 300
game minutes. Keep the simulator, assets and the other seat fixed.
The 514xx development maps are excluded.

The primary outcome is the change in match points per map, averaging
both seats with a half point for a game still running at the limit.
Report wins, losses, unresolved games, median, signs, weakest quarter
and the range after omitting any one map. Look for a positive lead
that survives each omission. Distinguish promising evidence from a
decisive win. An inconclusive result needs a separate decision about
its component changes.

Check iron, gold, food, non-wood income, staffed mines, land workers,
army, worker losses and age reach through minutes 60, 75 and 90.
Inspect military losses both raw and in terms of replacement income.
The main risks are exhausting the food supply in Stone, losing the
army while saving for farms, and exposing extra workers on the road.
Investigate early failures and any repeatable Stone stall before release.

## Second decision recorded before confirmation

The first version finished 14–15 with three games unresolved. It
collected 596 more iron per seat by minute 90 in 30 complete pairs.
485 of that difference remained in stock. Two towns still had not
reached Copper. That version stays experimental.

Test the same opening with two changes in `116d4d1b97`. An idle
producer may hire one citizen for an actual vacancy if food will
refill at least one minute before the limiting resource. A Stone
town under attack can use Copper's emergency defender selection.
On 51401–51416 the pair of changes and the earlier plan together
gave a median 28 more workers and 1,482 more metal by minute 90.
The failed map 51702 is now a diagnostic only.

Use 51801–51824 against the same fixed `01a29fa3f5` with the same
settings and scoring, including all mirrors. The primary outcome
is the mean map margin at 300 minutes, with ±1 for a win or loss
and zero for a game still running, averaged over both seats. A
positive margin that survives dropping any single map supports
release. Check whether the new orders rescue the early army and
keep the extra workers alive without starving the age payment.
Report any stalled towns, stored iron and relative exchange. This
is a second attempt on fresh maps, with no pooling of the first
attempt. Use the sign test to describe uncertainty.
