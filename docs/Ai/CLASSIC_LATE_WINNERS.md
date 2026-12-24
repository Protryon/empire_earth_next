# What the long games say about earlier mining

The [worker follow-up](CLASSIC_CUTTER_REPAIRS.md) uses these same
games to check who survives when a dangerous work order is refused.

**Earlier mining gained 14 wins in 128 paired games.** At the shorter
cutoff the two policies had identical results. Extending the remaining
games shows why the [original economic gain](CLASSIC_MINING_LIVE.md)
was worth shipping. The side delivering more gold and iron over the
previous ten minutes also predicted the eventual winner more often
than military exchange alone.

## How the verdict changed

We kept the original Prehistoric starts. The 16 maps, two candidate
seats and four draw counts give eight paired comparisons per map.
The control is Classic before the mining change. Only the assigned
side gets earlier mining in the trial. Both play against Classic.

| Evaluation | Policy | Wins | Losses | Unresolved |
|---|---|---:|---:|---:|
| 150 minutes plus one-sided extensions | Control | 30 | 25 | 73 |
| Same cutoff | Earlier mining | 30 | 25 | 73 |
| All runs allowed 300 minutes | Control | 44 | 43 | 41 |
| Same cutoff | Earlier mining | 58 | 40 | 30 |

The [game ledger](results/classic_mining_final_games.csv) includes
the 10 one-sided extensions from the first study. We ran 146 more
games to settle pairs that both reached 150 minutes. All 156 longer
games reproduced the earlier checks and events through the original
cutoff, totaling 1,644,864 checks and 11,598,727 events.

| Original policy at 300 minutes | Earlier mining wins | Earlier mining loses | Earlier mining unresolved |
|---|---:|---:|---:|
| Win | 43 | 0 | 1 |
| Loss | 1 | 40 | 2 |
| Unresolved | 14 | 0 | 27 |

Seven maps gained wins, eight were unchanged and one lost a win.
The mean gain was 0.875 wins per map out of eight comparisons.
The median was zero. Leaving out the largest gain, five on 1694,
still gives nine extra wins on the remaining 15 maps. Removing
the next largest too leaves five. Most of the benefit is finishing
games within the time available. Only one pairing switched from
an outright loss to an outright win. Treat unresolved games as
unknown outcomes. The eight comparisons on a map are correlated.

## Which numbers predicted a later win?

We measured 11 indicators at minutes 90, 120 and 150 before resolving
the remaining games. Each indicator compares the two players at
the same instant. A positive lead predicts that player's win.
The [position samples](results/classic_mining_final_positions.csv)
and [predictions](results/classic_mining_final_predictions.csv)
cover only games still running at each cutoff. Within a policy and
map, identical tick streams count once, including a mirrored replay
viewed from the opposite seat. We score only games decided by minute
300. Unknowns remain in the table so the selection is visible.

| Policy | Minute | Decided later | Unknown | Correct by recent metal | By net deliveries | By army strength | By military exchange |
|---|---:|---:|---:|---:|---:|---:|---:|
| Control | 90 | 55 | 36 | 53 | 51 | 50 | 21 |
| Earlier mining | 90 | 76 | 30 | 74 | 67 | 70 | 34 |
| Control | 120 | 43 | 36 | 42 | 42 | 42 | 13 |
| Earlier mining | 120 | 60 | 30 | 58 | 53 | 54 | 27 |
| Control | 150 | 34 | 36 | 34 | 34 | 33 | 7 |
| Earlier mining | 150 | 46 | 30 | 46 | 42 | 43 | 13 |

**Recent metal** is the difference in gold plus iron deposited
during the previous ten game minutes. Net deliveries subtract lost
units at their resource prices, including workers and support.
Military exchange compares only lost military capital. It can
favor the defender of a failing economy. A player with more
production can afford a worse exchange.

The [accuracy table](results/classic_mining_final_accuracy.csv)
also weights maps equally and drops each map in turn. At minute
90, recent metal was right on 74 of 76 resolved mining games,
or 97.4%. Giving each of 15 maps equal weight gives 98.3%.
Omitting one map gives 98.2% to 100%. Both misses were on 1694.
The perfect 46 of 46 at minute 150 excludes 30 unresolved games.
These figures describe the same panel used to evaluate mining.
Test the signal again on fresh maps before using it to rank changes.
Only a single paired winner reversal was available to check whether
a **change** in the signal predicts a **change** in the winner.

### A comeback that a lifetime total misses

On 1694 in seat 1 with zero extra draws, both runs were identical
on all 11 indicators at minute 90. At 150, earlier mining still
trailed by 15,245 in net deliveries and had 32 fewer workers than
the opponent. It led by 855 in recent metal and 29 soldiers.
The original policy was behind by 654 in recent metal and 28
soldiers. It lost at 264m01s. Earlier mining won at 291m27s.

At that same checkpoint, subtracting resources left in storage
put the mining side ahead by 4,689. This calculation deducts
only the increase in each resource since the start. Spending
starting food cannot cancel a pile of unused wood. This adjusted
measure also identified all 46 later winners at 150 minutes,
but only 66 of 76 at 90 minutes.

For future experiments keep the actual results, recent metal,
delivery and loss totals, army, workers, age timings and the
targeted action. A favorable fight and a sustainable attack
answer different questions. No game logic uses these outcomes
or the opponent's private economy.

## Reproduce the finish

Start with the pinned scripts, compiler and `game` function in
[the mining study](CLASSIC_MINING_LIVE.md). Keep its original banks
and one-sided extensions. The extra draw count in `offset` is a
number of draws for one seat at Copper. Each long run starts over
in Prehistoric with the original seed.

```bash
set -eo pipefail
catalog=docs/Ai/results/classic_roll_ore_live_games.csv
for side in 1 2; do
    python3 -I "$p/copper_winners.py" collect "${bank}$side" "$side" "$catalog" \
        "$work/read$side" {1681..1696}
    while read -r seed arm; do
        game "${bank}${side}_end" "$arm" "$seed" "$side" 18000
    done < <(python3 -I - "$work/read$side/originals.csv" <<'PY'
import csv, sys
with open(sys.argv[1]) as source:
    for row in csv.DictReader(source):
        if row["double"] == "1":
            print(row["seed"], "rng"+row["policy"]+row["offset"].zfill(2))
PY
    )
    python3 -I "$p/copper_winners.py" collect "${bank}$side" "$side" "$catalog" \
        "$work/end$side" {1681..1696} --longer "${bank}${side}_end"
done
python3 -I "$p/copper_winners.py" join "$work/later" {1681..1696} \
    --parts "$work/read1" "$work/read2" --finish "$work/end1" "$work/end2"
for part in games positions predictions accuracy; do
    cmp "$work/later/$part.csv" "docs/Ai/results/classic_mining_final_$part.csv"
done
```
