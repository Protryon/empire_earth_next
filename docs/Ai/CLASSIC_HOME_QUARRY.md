# When a town cannot pay for a replacement tower

## Rule under test

A regional alarm can keep workers off a quarry inside town even
when the raiders are out of range. If current stone stock is below
the player's price for a single guard tower, try the local safety
checks used for [a protected metal mine](CLASSIC_GUARDED_METAL.md).
This affects the available jobs, staffing plan and dispatch together.
The purchase planner still sets the demand for stone and pays
for every tower. The rule adds no job at an unknown deposit.

Use the land opening with job-based hiring, Copper through Industrial.
The site must be within 18 tiles of home. Check the completed tower's
attack and reach, recent danger, known enemy towers, visible threats,
home alarm strength and travel safety. A different worker can still
fail the route check. Leave an ordinary regional exclusion intact when
the price is missing or stock already pays for the tower. No clock
forces a return.

Only an accepted assignment produces `quarry.resume`. The
`quarry.hold` report means local defenders were outnumbered while
the home alarm was active. The pilots wrote `metal.resume` and
`metal.hold` with `kind=stone`. Keep the mineral type for these
older logs. The [territory report](../../tools/classic_ai/territory_rows.py)
now distinguishes a worker hold from a group stationed at a mine.
Only the latter gives the group size `n`. The reporting regression
test covers two holds and one guard. None of the 387 published
tables containing `mine_guards` changed between the introduction
of worker holds in `c0f2ec216e` and `98115b8da1`.

## Fresh comparison registered on 1 January 2027

Freeze `cefab9ed83` against `98115b8da1` before the first game.
Use 62001–62024, a previous mirror and each seat against the
previous opponent. Keep the paid PGO executable, ordinary Classic
permissions, random civilizations, Prehistoric start and alternating
pairs of Low and High resources used for the
[previous comparisons](CLASSIC_RELEASE_COLUMNS.md). Run through
defeat or 300 minutes. Report every seat, errors, unchanged orders,
wins, losses and games still open. Average paired seat differences
on each map and give the mean, median and signs across maps.

Use stone actually spent on buildings as the primary measure.
Count the first thirty minutes from the first command or sample
difference, ending early if either game stops. Give seats with
no difference zero. Report the sign of each map's average and
the exact two-sided sign test on nonzero maps. Keep the deliveries
and safety checks alongside that result.

Check the first order, the next
ten and thirty minutes and the common finish. Count samples with
no stone crew, stone deposited, stone spent on buildings, staffed
land workers and towers. Count actual orders separately from a
hire that changes because the job became available. Check for
deaths of returning workers within five minutes, loss of land
workers overall, army, gold and iron delivered, net use, age
and both military exchange measures. Separately show the seats
with actual quarry orders. Such a subset is diagnostic. Keep the
whole panel as the estimate of the effect in play.
