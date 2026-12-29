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

## Results

All 80 games passed the checks above. The scripts at the
[preregistered revision](CLASSIC_PACE_PANEL.md#plan-before-the-games)
`f541df4e58` are identical to `d2b068eebd`. Both opponents faced 16
Low and 16 High starts. Each fight had its full time allowance.
[Game results](results/classic_pace_panel_games.csv) identify the
opponents as `prior` (review) and `anchor` (campaign start).
The 16 review mirrors are controls and contribute no wins here.

| Opponent | Win/loss/open at 150 | At 210 | At 300 |
| --- | --- | --- | --- |
| Review | 6/4/22 | 16/10/6 | **17/11/4** |
| Campaign start | 21/0/11 | 32/0/0 | **32/0/0** |

| Opponent | Mean | Median | Maps +/0/− | Weakest four mean | Two-sided sign p | 95% bootstrap | Omit one |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Review | +0.188 | 0 | 5/9/2 | −0.25 | 0.453 | −0.031 to +0.406 | +0.133 to +0.233 |
| Campaign start | +1 | +1 | 16/0/0 | +1 | 0.000031 | +1 to +1 | +1 to +1 |

The lead against the review survives dropping any single map. It
rests on seven maps with unequal outcomes and the interval includes
zero. The sweep against the original scripts is much clearer. A
constant sample also produces a constant bootstrap interval, which
doesn't tell us the chance of winning on a new map.

### Opening tradeoffs

The [town censuses](results/classic_pace_panel_towns.csv) compare
each updated seat with itself in the review mirror. Both games in
31 pairs reached minute 90. The other pair, 52014 seat 2, contributes
to earlier censuses and the common endpoint. A missing field line is
counted as zero plots for these runs because this build omits the line
for towns with no granary, finished farm or foundation.

| Per seat at 90 minutes | Review | Current | Median change |
| --- | ---: | ---: | ---: |
| Reached Bronze | 24/31 | 26/31 | 0 |
| Iron deposited | 6,148 | 7,678 | +1,431 |
| Gold deposited | 5,646 | 7,338 | +1,788 |
| Combined metal carried | 11,527 | 12,074 | +382 |
| Combined metal bonus | 266 | 2,942 | +2,672 |
| Iron stores accepting boosted deliveries in the last five minutes | 1.13 | 3.32 | +2 |
| Fishing receipts | 5,284 | 5,461 | +244 |
| Food credits | 21,114 | 20,178 | −713 |
| Land citizens | 138.7 | 137.0 | +5 |
| Army | 51.5 | 54.9 | +7 |

The iron increase reached 30 of 31 towns. Most of the metal gain came
from drop-off bonuses. Average iron crews over minutes 75–90 were
almost identical at 18.6 and 18.4. The cost to investigate is the
farm transition. At minute 60 staffed plots fell from 13.0 to 7.8
and by 75 from 27.7 to 21.9 across all 32 pairs. At minute 90 the
difference had narrowed to 37.4 versus 36.0.

### Same time under pressure

Use the earlier last common census of each seat pair, including every
loss, for the [endpoint measures](results/classic_pace_panel_effects.csv).
Values here are means per seat. The last column takes the median of
individual changes.

| Measure | Review | Current | Median change |
| --- | ---: | ---: | ---: |
| Land citizens | 108.6 | 134.1 | +13 |
| Army | 72.3 | 100.9 | +26 |
| Citizens killed in combat | 108.3 | 83.6 | −0.5 |
| Deposits excluding wood | 87,053 | 92,416 | +4,556 |
| Military exchange | +319 | +1,103 | +785 |
| Exchange adjusted for income after stock growth | +795 | +3,136 | +1,291 |
| Net deposits after stock growth | +2,528 | +13,244 | −1,721 |

Raw military exchange measures the cost of enemy troops lost minus
the cost of friendly troops lost. The adjusted version accounts for
both sides' income available after new stock. The deaths and net
deposit means reflect some very large swings. The typical town's
death toll barely changed. At 90 minutes army strength also had a
mixed result, down 13.9% on average with a positive median change.
Keep both short and long measures in the next comparison.

### Reproducing the town counts

After validating games with [the release scorer](../../tools/classic_ai/release_panel.py),
run [town_economy.py](../../tools/classic_ai/town_economy.py) on its
games directory. The second command accepts an ordinary playtest.

```sh
python3 -IB tools/classic_ai/town_economy.py --panel --through 120 path/to/games > towns.csv
python3 -IB tools/classic_ai/town_economy.py --seat 1 --through 90 path/to/game.log
```

Each row uses its exact 30-second census and the preceding 15 minutes
of worker assignments. The `*_credits` columns add all reported
income. The unsuffixed metal columns add delivered loads only.
`*_boosted` includes the base amount of receipts with at least a 25%
bonus. Subtract `*_carried` from total metal for the bonus alone.
Boat and store activity counts distinct IDs delivering within the
last five minutes. A boat can deliver and die within one window.
A human seat without deposit tracing leaves these columns blank.
Worker losses include boats and removals such as garrisoning. The
enemy kill measure comes from the separate combat trace.
