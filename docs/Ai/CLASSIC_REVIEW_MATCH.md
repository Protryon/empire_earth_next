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
