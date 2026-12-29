# Classic since the methodology review

## Direct comparison

The Classic files at the [outside review](CLASSIC_METHOD_REVIEW.md)
in `09e4c3a36e` are identical to `3287277b25`. The
[first release](CLASSIC_RELEASE_COVERAGE.md) went 28–28 with
six games open against that version. The [worker release](CLASSIC_RELEASE_WORKERS.md)
went 29–25 with ten games open against its own predecessor.
Those tests used different opponents and maps. Measure the
cumulative change directly.

Freeze `1088815175` against `09e4c3a36e`. Only use the shipped
scripts, including each side's version of the Navy library.
Run maps 51601–51616, Standard High on remainders zero and three
modulo four and Low otherwise. Use the worker release's PGO
executable `9ec10009657f`, game data, Medium difficulty, balanced
personality, ordinary draws, random civilizations and Small
Continental with Prehistoric starts. Run one review mirror per
map and switch each seat separately against the review. Verify
the openings, civilizations, scripts, first changed commands
and preceding checks. Report runtime failures separately and
leave out a map with a missing game or a mismatched setup.

At minute 300 score a win as +1, a loss as −1 and an unfinished
game or draw as zero. The primary outcome is the mean across
maps of the two-seat average. Report wins, losses, open games,
the median, the weakest quarter, the sign test and sensitivity
to any one map. Check how many trajectories actually change.
Compare army and workers at minutes 60 and 75, Bronze and
credited metal at minute 90 and both towns at the earlier
finish. Check combat deaths, both exchange measures, income
after subtracting stored resources and cases where a town
stops producing. Early upgrades could cost army strength.
Report reversals even if both sides of the map cancel out.
These games cannot test Space starts or attribute a win to
one particular change.

## Results through 300 minutes

**A small lead with little separation.** The comparison gave 14 wins,
12 losses and six time limits against the reviewed Classic. Counting
both seats of the mirror gives 15 wins, 15 losses and two time limits.
Three maps improved, twelve tied and one worsened. The average
map score was +0.0625, median zero, bottom quarter −0.125. Dropping
one map leaves +0.033 to +0.100. The two-sided sign test on four
changes gives 0.625. This does not establish a stronger player.

All [48 games](results/classic_direct_review_games.csv) completed
with matching setups and without a runtime or budget failure. Of
32 changed seats, 28 produced different trajectories. The first
order difference involved a Copper promotion in twenty, a local
farm retreat in seven and another order in one. At 150 minutes
the running record was 7 wins, 5 losses and 20 games open. At
210 it was 11 wins, 12 losses and nine open.

| First seat changed on each map, then second | Effect |
| --- | --- |
| 51604 | The win and the loss both became time limits. |
| 51607 and 51608 | Each first seat held a former loss to the limit. |
| 51609 | The first seat won a former time limit. |
| 51613 | The first seat reached the limit in a former win. |

On 51613 the losing side in the previous run had no land workers
or buildings for the final 153.5 minutes of the new game. A pair
of defenders kept returning to (1, 57). A Watchman killed a Bronze
galley at 17,566,196 ms. One military unit survived against a town
with 206 workers and 294 army units. This was the only final
stretch of at least 30 minutes without buildings or land workers
across either side. The survivor matters under the [survival
rules](../../crates/ee_sim/src/units/players/game_over.rs).
Keep the time limit in the score. Investigate the naval defense
group separately from economic progress.

### How the towns changed

The [paired observations](results/classic_direct_review_effects.csv)
use each changed seat and the same seat of its mirror. Timed
measurements require both runs to reach the sample. The last
comparison for each pair uses their earlier finish. Army counts
include other military domains. Armed land counts require a
recent army report, which was present for only sixteen pairs
at minute 75.

| Measurement | Pairs | Reviewed | Current | Median change per pair |
| --- | ---: | ---: | ---: | ---: |
| Land workers at 60 | 32 | 3,401 | 3,411 | 0 |
| Army at 60 | 32 | 1,066 | 1,030 | 0 |
| Armed land at 60 | 32 | 1,050 | 1,013 | 0 |
| Land workers at 75 | 32 | 3,839 | 3,935 | +0.5 |
| Army at 75 | 32 | 1,235 | 1,326 | 0 |
| Armed land at 75 | 16 | 553 | 588 | +1 |
| Land workers at 90 | 30 | 4,261 | 4,169 | 0 |
| Army at 90 | 30 | 1,523 | 1,461 | 0 |
| Reached Bronze by 90 | 30 | 24 | 25 | 0 |
| Credited metal by 90 | 30 | 348,262 | 349,929 | 0 |
| Land workers at shared finish | 32 | 3,274 | 3,778 | +2 |
| Army at shared finish | 32 | 2,487 | 2,618 | 0 |
| Worker combat deaths | 32 | 4,103 | 3,373 | −1 |
| Deliveries excluding wood | 32 | 3,110,956 | 3,262,937 | 0 |
| Raw military exchange | 32 | −25,890 | −30,105 | 0 |
| Exchange adjusted for income | 32 | −31,811 | +40,271 | +69 |
| Same, after discounting new stock | 32 | −26,750 | +29,534 | +198 |
| Net lead after discounting new stock | 32 | −31,707 | +253,289 | +412 |

Own deposits after removing growth in all stores rose from
3,207,976 to 3,354,451. Wood deposits rose by 16,366 while
stored wood rose by 17,212. Most of the economic gain came from
food and metals. The end totals are encouraging, but the
minute-90 comparison and many zero medians show how unevenly
the gains arrived. The next [readiness tests](CLASSIC_PACE_IDEAS.md)
can use the opening to look for a repeatable advantage.
