# Faster miners in a town losing its workers

**Rome mined faster per worker and received less metal.**
On [the third playtest map](CLASSIC_GAME3_REMATCH.md#the-high-map),
research changed two of four games. Rome lost 77 more
citizens across those two games. Mining was the reported
job at first contact for three of the later victims,
compared with six in ordinary play.

## What the upgrade did

We [replayed the opening](CLASSIC_ROLL_DEVELOPMENT.md#mining-on-the-third-playtest-map)
on High Continental 1323416794. Both seats used Classic
from Prehistory through 150 game minutes. P1 kept the
local player limits, Expansionism and all six spear
bonuses. P2 played Byzantine Rome. Only P2 could change
its mining policy. Neither player repeated human orders.

Rome reached Bronze between 84.08 and 88.54 minutes with
both scripts. P1 sent 18 to 24 raids per control game.
P2 sent one to four. All eight games reached the time
limit without a decision.

| Extra draws | [First payment](results/classic_roll_mining_high_research.csv) | Iron change | Gold change | All receipts | Citizens killed | Workers left |
| ---: | --- | ---: | ---: | ---: | ---: | ---: |
| 0 | Chisel at 105.04 min | −1,517 | −2,313 | −13,332 | +35 | −45 |
| 1 | None | 0 | 0 | 0 | 0 | 0 |
| 5 | Chisel at 89.79 min | −1,525 | −651 | −10,132 | +42 | −12 |
| 10 | None | 0 | 0 | 0 | 0 | 0 |

On zero draws Rome also paid for Metal Working at 110.57
minutes. All three orders left the intended food and
wood margins. On the unaffected draws the full replays
matched. No control bought a mining upgrade.

[Iron carried per assigned minute](results/classic_roll_mining_high_rates.csv)
rose from 5.50 to 6.60 in the ten minutes beginning
two minutes after purchase. Assigned time across these
two windows was about 202 worker-minutes per side.
Gold rose from 5.15 to 6.13 per assigned minute, but
the trial had only 115 worker-minutes on gold against
204. Rome [collected](results/classic_roll_mining_high_metals.csv)
705 gold before bonuses in this interval against 1,049.

## Where did the citizens die?

Compare only the two [changed pairs](results/classic_roll_mining_high_games.csv).
The [victim records](results/classic_roll_mining_high_losses.csv)
agree through the first changed order, 58 prior combat
deaths on zero draws and 44 on five. The counts below
describe what followed. A citizen can appear in more
than one descriptive row.

| Time from first changed order | Ordinary | Mining |
| --- | ---: | ---: |
| First two minutes | 9 | 8 |
| First ten minutes | 58 | 53 |
| Later | 56 | 138 |
| Later, 13–24 tiles from town | 37 | 91 |
| Later, no friendly soldier within ten tiles | 31 | 82 |
| Later, moving when killed | 33 | 93 |
| Later, mining gold or iron at contact | 6 | 3 |

On five draws Rome had only five soldiers in the control
at minute 105. The trial also had five soldiers. In the
trial the heaviest later interval began at 104.63 minutes
and cost 17 citizens in two minutes. On the ordinary draw
the trial lost 14 in two minutes from 120.91.

[Completed buildings lost excluding barriers](results/classic_roll_mining_high_structures.csv)
rose by five across four draws. The [military exchange](results/classic_roll_mining_high_casualties.csv)
improved by 1,745, while the lead after all unit losses
fell by 26,356. These results describe one position.
The first order changed many later decisions on both
sides. It would take a separate test to show whether
changing construction or retreat orders protects the town.

## Reproduction

Use the [named replay setup](CLASSIC_MINING_REPLAY.md)
through the `game` function. It sets both the player
limits and the High start for this seed.

```bash
bank=$work/high
out=$work/metalHigh
for off in 00 01 05 10; do
    for arm in home mining; do
        game "$bank" "rng$arm$off" 1323416794 2 9000
    done
done
python3 -I "$p/copper_panel.py" score "$bank" "$out" 1323416794 --offsets 0 1 5 10 --arm home --arm mining:research --versus home
python3 -I "$p/copper_outcomes.py" "${bank}_long" --pair "$bank" "$out/games.csv" home mining --plan > "$out/plan";cat "$out/plan"
python3 -I "$p/copper_mining.py" "$bank" "$out" --trial mining
python3 -I "$p/copper_battle_losses.py" "$bank" "$out" home mining
python3 -I "$p/copper_structures.py" "$bank" "$out/games.csv" "$out/structures.csv" --completed --both
python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" --orders --base home --roots "$bank"
test ! -s "$out/plan"
cmp "$work/metalHigh/games.csv" docs/Ai/results/classic_roll_mining_high_games.csv
cmp "$work/metalHigh/later.csv" docs/Ai/results/classic_roll_mining_high_later.csv
cmp "$work/metalHigh/research.csv" docs/Ai/results/classic_roll_mining_high_research.csv
cmp "$work/metalHigh/rates.csv" docs/Ai/results/classic_roll_mining_high_rates.csv
cmp "$work/metalHigh/metals.csv" docs/Ai/results/classic_roll_mining_high_metals.csv
cmp "$work/metalHigh/casualties.csv" docs/Ai/results/classic_roll_mining_high_casualties.csv
cmp "$work/metalHigh/structures.csv" docs/Ai/results/classic_roll_mining_high_structures.csv
cmp "$work/metalHigh/losses.csv" docs/Ai/results/classic_roll_mining_high_losses.csv
```
