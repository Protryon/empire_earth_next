# How much did the opening changes help?

## Plan before the games

Compare the shipped Classic at `d2b068eebd` against the scripts at
[Fable's methodology review](CLASSIC_METHOD_REVIEW.md) (`09e4c3a36e`)
and, separately, against the [campaign start](CLASSIC_GENERATIONS.md)
(`7901a983cd`). The old scripts play on the same current simulator and
assets. This measures script changes. It cannot reconstruct the old
simulation or isolate which single rule caused a result.

Use maps 52001–52016, one mirror of the review release and both sides
of each matchup, 80 games. These seeds are separate from the tuning
and confirmation sets. Start Standard Prehistoric on Small Continental,
Medium difficulty with random civilizations. Balance Low and High
resources. Use the same PGO build and trace switches as the
[worked mine confirmation](CLASSIC_WORKED_MINES.md#results-on-fresh-maps).
Verify the seat change, settings, shared opening and the prefix up to
the first new order against the review mirror. Report any failed map
or script error separately. Keep the two opponents separate.

The main endpoint is the paired margin against the review release
at victory or minute 300. Score a win +1, a loss −1 and a game still
open zero. Average both seats within each map. Report mean, median,
signs, weakest quarter, sign test, map bootstrap interval and range
when omitting any one map. Show the same statistics against the first
campaign scripts. Include results at 150 and 210 minutes. A positive
margin surviving every single omission supports a directional gain.
Use the uncertainty interval to describe how precise that estimate is.

The mirror comparison asks how the same seat changes. Report the
economy and military at a common endpoint, including raw military
exchange and the adjustment for income after removing stored
resources. Check when Bronze is reached, army size, citizen losses
and iron receipts. The games can diverge from the first changed
order. This cross-check uses no random offsets or early stopping.
