# Storage, Stone defense and army deployment

## Results on the frozen maps

The changes from `22944dd305` to `0f79ddd6b2` finished level against
the previous package. They retained a large lead over the fixed paid
opponent. The largest concern was the number of land workers still
alive late in the game.

This comparison predates the later playtest changes. It covers
[metal delivery](CLASSIC_MINE_UNLOADING.md), moving new fishing
boats away from raiders, Stone guards leaving cover to rejoin
their posts, when to release the reserve, and which towns to
attack with a Copper force. The comparison cannot assign the
result to any one of these changes.

Follow the [previous release comparison](CLASSIC_RELEASE_ARCHERS.md)
on 64501–64532. Use the same PGO executable and prices, a
Prehistoric start on Small Continental, Medium difficulty, with
both seats played on Low and High resource maps. Each seed includes
one mirror of the previous package, both seat orders against that
package and both seat orders against the fixed paid Classic
`a42fb5d22b`. All 160 simulations passed. None were excluded.

| Opponent | Game minutes | Wins | Losses | Open | Maps ahead / even / behind |
| --- | ---: | ---: | ---: | ---: | ---: |
| Previous | 150 | 8 | 9 | 47 | 1 / 29 / 2 |
| Previous | 210 | 14 | 19 | 31 | 1 / 25 / 6 |
| Previous | 300 | 27 | 27 | 10 | 2 / 28 / 2 |
| Fixed paid | 150 | 24 | 3 | 37 | 20 / 12 / 0 |
| Fixed paid | 210 | 33 | 7 | 24 | 21 / 10 / 1 |
| Fixed paid | 300 | 43 | 11 | 10 | 20 / 11 / 1 |

Win, loss and open score +1, −1 and zero. Average the two seats on
each map. The mean score at 300 minutes was zero against the
previous version, with a 95% map bootstrap interval of −0.063 to
+0.063. The average against the fixed paid version was +0.500
(+0.344 to +0.656). Against the previous release, Low finished
14–14 with four open and High 13–13 with six open.

## Comparing the same seat

Use the mirror to compare each policy in the same seat against the
same opponent. Take the last common sample within the shorter game.
First average the seats, then give each map one vote. These are
secondary measures. The worker change warrants investigation even
though the overall result was level.

| Change from the previous package | Mean | Median |
| --- | ---: | ---: |
| Land workers alive | −12.6 | −2.25 |
| Land workers killed in combat | +12.7 | 0 |
| Army alive | −1.6 | 0 |
| Metal delivered | −282 | 0 |
| Spending | −328 | 0 |
| Military exchange at cost | −1,441 | −36 |
| Military exchange adjusted for relative income, discounting stored wood | −1,707 | 0 |

Half the 64 seat comparisons changed orders across 23 maps. The
worker deficit appears largely after the opening. At 90 minutes on
the 31 maps still measurable in both seats, the mean worker change
was −2.2. At 150 minutes on 22 maps it was −5.4. The samples
shrink as games end, so these figures do not track the same cohort.
At the last common observation, worker counts fell on 17 maps and
rose on six. Even omitting the worst map leaves a mean loss of
10.9. Check crew replacement and the fighting near mines before
using stockpiles to justify a lower hiring target.

[Games](results/classic_pace_guardrails_games.csv) ·
[Same-seat effects](results/classic_pace_guardrails_effects.csv) ·
[Outcomes](results/classic_pace_guardrails_outcomes.csv) ·
[Map scores](results/classic_pace_guardrails_margins.csv) ·
[Means and medians](results/classic_pace_guardrails_summary.csv) ·
[Epoch timing](results/classic_pace_guardrails_ages.csv) ·
[Earlier observations](results/classic_pace_guardrails_trajectory.csv)
