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

## Results

The combined release won 32 games and lost 14 against the game-seven
policy. Eighteen games were still running at minute 300. Counting a win
as +1 and a loss as −1, the advantage averaged **+0.281 per map**.
Both resource settings favored the newer policy. These results support
a gain in strength over game seven. The test cannot assign that gain to
any single rule or estimate the chance of beating the human player.

| Opponent | Minute 150 W / L / open | Minute 210 | Minute 300 | Low at 300 | High at 300 |
| --- | --- | --- | --- | --- | --- |
| Previous | 10 / 5 / 49 | 22 / 11 / 31 | **32 / 14 / 18** | 15 / 8 / 9 | 17 / 6 / 9 |
| Fixed | 11 / 6 / 47 | 27 / 9 / 28 | **39 / 12 / 13** | 18 / 6 / 8 | 21 / 6 / 5 |

| Opponent | Better / tied / worse maps | Mean | Median | Sign test | 95% bootstrap | Omit any map |
| --- | --- | ---: | ---: | ---: | --- | --- |
| Previous | 14 / 16 / 2 | +0.281 | 0 | 0.00418 | +0.125 to +0.438 | +0.258 to +0.306 |
| Fixed | 19 / 13 / 0 | +0.422 | +0.5 | 0.00000381 | +0.281 to +0.563 | +0.403 to +0.435 |

Twelve of the 16 ties against the previous policy split the two seats.
On four maps both games ran to the cap. Six maps produced two wins.
The sign test excludes ties. The bootstrap draws 32 whole maps with
replacement 10,000 times with seed 48001. Earlier counts and all
secondary measures are descriptive. The 32 mirrors provide the economic
comparison and contribute no wins to either row.

### How the advantage developed

Across 64 substitutions, the first different command involved a tower
site in 62. The builder also changed in 60 of those. The two remaining
seats changed a stop order or an attack. In the first ten minutes from
that difference, average nonwood deliveries barely changed (+4). Classic
lost 2.72 land workers to combat instead of 3.11. The opponent lost
3.58 instead of 2.28. Early pressure is one explanation to investigate.

At minute 90 the 31 maps with both paired seats still observable gained
754 metal on average, including 577 carried and 177 from bonuses. The
receipts left after deducting stock grew by 2,585. At minute 120 the
27 remaining maps gained 1,684 metal and 4,968 after deducting stock,
with 16.6 more troops. These checkpoints select for longer games.
By minute 300 only three complete maps remain in that comparison.

Count each age reached by the earlier of the two game ends or minute
150. The times in the last column include only pairs that both arrived.

| Age | Previous out of 64 | Current out of 64 | Both | Median seconds earlier |
| --- | ---: | ---: | ---: | ---: |
| Stone | 64 | 64 | 64 | 0 |
| Copper | 64 | 64 | 64 | 0 |
| Bronze | 62 | 63 | 61 | 69 |
| Dark | 55 | 59 | 53 | 33 |
| Middle | 52 | 53 | 48 | 157 |
| Renaissance | 45 | 49 | 40 | 186 |
| Imperial | 26 | 35 | 21 | 143 |
| Industrial | 6 | 15 | 2 | 557 |

### All maps at matched times

For each substitution compare the last common half-minute sample with
the previous policy in the same seat of the mirror. The two seats can
end at different times. Average their changes before taking the median
or counting signs. Larger values favor Classic for the exchange rows.
The worker census excludes boats.

| Metric | Previous mean | Current mean | Mean change | Median change | Maps up / down |
| --- | ---: | ---: | ---: | ---: | ---: |
| Gold and iron | 51,742 | 58,027 | +6,286 | +7,145 | 26 / 6 |
| Food receipts | 89,176 | 95,470 | +6,294 | +5,750 | 22 / 10 |
| Wood receipts | 51,219 | 46,680 | −4,539 | −4,780 | 12 / 20 |
| Stored wood | 22,652 | 15,044 | −7,608 | −5,395 | 10 / 22 |
| Receipts less stock | 140,594 | 154,355 | +13,761 | +14,214 | 26 / 6 |
| Land workers | 106.3 | 138.6 | +32.3 | +46.3 | 25 / 7 |
| Army | 55.2 | 73.1 | +18.0 | +14.8 | 22 / 10 |
| Land workers killed in combat | 177.9 | 121.3 | −56.6 | −37.3 | 10 / 22 |
| Raw military exchange | −1,423 | +3,221 | +4,644 | +2,565 | 22 / 10 |
| Exchange adjusted for receipts less stock | −2,193 | +6,142 | +8,334 | +4,173 | 24 / 8 |

The increase survives removing stockpiles. Wood receipts actually fell.
For each resource, the [stockpile calculation](../../tools/classic_ai/stockpiles.py)
subtracts positive growth above the starting bank, capped at the
amount delivered. It gives no extra credit for spending down
opening stock. The raw exchange uses
enemy replacement cost lost minus friendly cost lost. The adjusted
version weights each loss by twice the opposing share of receipts less
stock. See [the scoring implementation](../../tools/classic_ai/release_panel.py).

The gold and iron lead over minutes 80–90 picked the eventual winner
in 41 of 46 decisive games against the previous policy. Eighteen outcomes
remain unknown. It can reflect territory already taken, so test ways of
holding and denying mines separately before using it to steer decisions.

### Where Classic still lost

* On 59614 P1 both versions lost. Current fell at minute 164 instead
  of 208. In P2 a mirror win became an unfinished game.
* On 59631 P2 the research town fell 35 seconds after paying for Bronze.
  Other towns survived. Classic never retried and stayed in Copper
  until defeat at minute 191. It lost 151 workers in ten minutes,
  including 136 to Musketeers. P1 reached the cap.
* A tied map can still contain a serious failure. On 59615 P1 Classic
  lost 65 workers from minutes 97.5 to 107.5. Of those, 56 died within
  six tiles of a tower and 47 fell to Crossbows. A relief force of 20
  received a recall after one second. P2 won. On 59632 the opposite
  seats switched results too. Keep these losses in the totals.

### Evidence

[All 160 games](results/classic_pace_claims_games.csv),
[results](results/classic_pace_claims_outcomes.csv),
[map margins](results/classic_pace_claims_margins.csv),
[resource settings](results/classic_pace_claims_split.csv) and
[unfinished sides](results/classic_pace_claims_open.csv) record the
outcomes. In the game table, `metal_90` measures the last ten minutes
of the lead over the opponent. See [lead accuracy](results/classic_pace_claims_recent.csv)
and [changes of winner](results/classic_pace_claims_swaps.csv).

[Paired seats](results/classic_pace_claims_seats.csv) and the
[summary](results/classic_pace_claims_summary.csv) use cumulative
receipts. See [checkpoints](results/classic_pace_claims_path.csv),
[changes](results/classic_pace_claims_gains.csv),
[age arrivals](results/classic_pace_claims_ages.csv) and their
[summary](results/classic_pace_claims_timing.csv).
The [loss windows](results/classic_pace_claims_losses.csv) choose the
worst ten minutes for the policy named in `focus` and measure both
sides of the substitution over that same interval. Times are simulator
milliseconds unless labeled otherwise.

To recover missing tower coordinates, we replayed all 32 mirrors with
the extra placement trace. Every checksum and every original log line
matched after removing the new records. These [verification runs](results/classic_pace_claims_proof.csv)
only supply coordinates. See the [first changed orders](results/classic_pace_claims_moves.csv)
and [immediate responses](results/classic_pace_claims_responses.csv).
