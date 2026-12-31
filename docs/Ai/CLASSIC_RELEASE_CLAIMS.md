# Classic after the metal claims and worker fixes

## Release comparison

Does the current default outperform the policy used to reconstruct
[game seven](CLASSIC_GAME_7.md) on unfamiliar maps? The human
conceded to Yellow in [game eight](CLASSIC_GAME_8.md). A different map
and two computer opponents make that an encouraging example with no
matched control.

Freeze the shipped policies before the fishing and reserve trials.

| Role | Revision | Purpose |
| --- | --- | --- |
| Current | `2b8e411853` | Includes earlier defended claims, worker exits, the Copper guard and recovery at an untouched tree |
| Previous | `5303cb261f` | Game-seven comparison script |
| Fixed opponent | `a42fb5d22b` | First [paid upgrade baseline](CLASSIC_PAID_UPGRADES.md) |

Use the same paid PGO simulator for every game, SHA-256
`aa654b35d77bbe72fb9b62eef90171a29b61251f625cd7cd2228f33f1eac9764`.
Hold data at `db=a278a638706f95e4`, `lang=78dadc79d9427c8b`.
Keep ordinary Classic permissions in both seats, including enemy
reports and garrison credit. The [unassisted comparison](CLASSIC_MINE_CREWS.md)
has a separate question. Research and tower upgrades must be paid for
on every side. Enable deposit and spending traces.

Take fresh seeds 59601–59632, 16 Low and 16 High. Use random
civilizations and Prehistoric starts. Each seed has five games.
Play the previous policy against itself, switch one seat at a time
to the current policy, then play each seat against the fixed opponent.
Keep the seat, map and lobby settings unchanged across comparisons.
Play through minute 300 or the natural end. Keep short games, unchanged
seats, losses and every unfinished game. Do not replace seeds or
adjust policies during the run.

## What to compare

Use the [release protocol](CLASSIC_RELEASE_2026_12_28.md#decisions-and-reporting).
The primary result is wins less losses by 300 against the previous
policy, divided by two for each map. Average maps equally. Repeat
separately against the fixed opponent. Report the median, signs,
two-sided sign test on non-ties, range omitting any one map and
descriptive map bootstrap intervals. Give actual wins, losses and
open counts at minutes 150, 210 and 300. An unfinished game contributes
zero to the margin without implying equal strength.

Use matched times against the mirror for the economic and military
comparison. Show metal, deposits used after removing stock growth,
stored wood, land workers, army size, civilian deaths, raw and
production-adjusted military exchange. Check whether early benefits
reach later ages and inspect the largest losses. Keep the existing
[release ledger](CLASSIC_RELEASES.md) for the evidence about each
change. This test measures the combined result.
