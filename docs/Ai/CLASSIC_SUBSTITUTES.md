# Buying a substitute defender

[Two towns](CLASSIC_EMERGENCY_TRAINING.md#can-the-town-get-a-defender-when-ships-are-in-production)
suggested that a ship in production or a blocked training
request could leave the town undefended. This [repeat](CLASSIC_ROLL_DEVELOPMENT.md#follow-the-emergency-purchases-on-other-coasts)
uses eight different maps, 1553–1560, four Copper offsets
each. Play from Prehistoric with ordinary hospital use.
Allow the training changes only in Bronze.

In [96 games](results/classic_roll_substitute_games.csv)
the land queue check alone (`landguard`) changed no orders.
Allowing a substitute (`standin`) changed two games. All
three policies recorded seven wins, four losses and 21
unfinished games each at 150 minutes. There were no
one-sided timeouts or [longer pair clocks](results/classic_roll_substitute_later.csv).

## Which requests were blocked

All [five purchases](results/classic_roll_substitute_defenders.csv)
were Phalanxes at 60 each. A regular request stays in the
queue if the AI cannot fill it. With fewer than four
soldiers, greater enemy strength and no land training
underway or pending payment, the pilot can buy the cheapest
eligible regular soldier at an idle building. The usual
budget and food for two citizens must remain available.

* On 1557 P1 at zero draws the AI bought four between
  minutes 114.77 and 116.97 while waiting for Javelins.
  After the first it still had 6,988 food and 1,679 iron.
* On 1558 P2 at ten draws it bought one at minute 88.94
  while waiting for a Horseman. Afterward it had 3,173
  food and 1,694 iron. The previous case by itself would
  miss a situation with only 25 stone.

The receipt proves a purchase while no pending regular
choice passed the readiness checks. It does not isolate
the failed check or prove that a particular unit saved a
worker.

## Who survived

Across the two changed games the first ten minutes after
the purchase had 39 [reports](results/classic_roll_substitute_exposure.csv)
per policy. Reports with a threat and no soldiers fell
from seven to one. Citizen deaths rose from five to seven,
and enemy citizen deaths fell from three to one. In the
remaining 148 reports threats with no soldiers fell from
37 to 19. These reports describe the same two games.

| Metric at common cutoff | Ordinary | Substitute |
|---|---:|---:|
| Citizen deaths on 1557 at zero draws | 108 | 81 |
| Citizen deaths on 1558 at ten draws | 71 | 60 |
| Citizen deaths, all 32 games per policy | 1,461 | 1,423 |
| Workers | 4,471 | 4,481 |
| Soldiers | 1,472 | 1,467 |
| Enemy citizen deaths | 1,874 | 1,876 |
| Military exchange | +12,990 | +13,830 |
| Iron delivered | 368,248 | 367,052 |
| Total delivered | 2,927,658 | 2,928,729 |
| Adjusted deposit lead | +258,541 | +257,799 |

The [building breakdown](results/classic_roll_substitute_structures.csv)
helps explain the trade. All removals rose from 912 to 930.
Counting only completed buildings last hit by the enemy,
excluding walls and gates, gives 536 to 566. Each changed
town lost 15 more. **Farms account for 27 of the 30 net
additional losses**, from 215 to 242. Granaries went from
36 to 35. The number of town buildings stayed at 88 and
production buildings at 75. A count of all removals would
obscure the difference between a farm, an unfinished
building and a lost town. More farms built can also put
more at risk.

The adjusted lead rose 4,504 on 1557 and fell 5,246 on
1558. See [land queue results](results/classic_roll_substitute_landguard.csv),
[substitution results](results/classic_roll_substitute_standin.csv),
[exposure by map](results/classic_roll_substitute_effects.csv)
and [military losses](results/classic_roll_substitute_casualties.csv).
Keep both rules experimental. The [next test](CLASSIC_ROLL_DEVELOPMENT.md#test-the-substitute-soldier-on-more-towns)
preserves all requirements and prices.

## Reproduction

Use the [screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlay functions. The completed categories
exclude barriers and require the other player as the last
attacker. The `hit_` columns include unfinished construction.

```bash
campaign_arm landguard units all roll-estimate roll-split roll-landguard
campaign_arm standin units all roll-estimate roll-split roll-standin
bank=$work/early_fresh
long=$work/early_fresh_long
out=$work/landNew
for n in {1553..1560}; do
    for off in 00 01 05 10; do
        for arm in home landguard standin; do
            run_game "$bank" "rng$arm$off" "$n" "$((1+n%4/2))" 9000
        done
    done
done
python3 -I "$p/copper_panel.py" score "$bank" "$out" {1553..1560} --offsets 0 1 5 10 \
    --arm home --arm landguard:units --arm standin:units --versus home
follow() {
    python3 -I "$p/copper_outcomes.py" "$long" \
        --pair "$bank" "$out/games.csv" home landguard --pair "$bank" "$out/games.csv" home standin "$@"
}
follow --plan > "$out/plan"
while read -r n seat i arm; do
    printf -v off '%02d' "$i"
    run_game "$long" "rng$arm$off" "$n" "$seat" 18000
done < "$out/plan"
follow > "$out/extensions.csv"
python3 -I "$p/copper_defenders.py" "$bank" "$out" home landguard standin --spread
python3 -I "$p/copper_battle_losses.py" "$bank" "$out" home landguard standin
for arm in landguard standin; do
    python3 -I "$p/copper_stability.py" home "$arm" "$out/games.csv" > "$out/$arm.csv"
done
python3 -I "$p/copper_structures.py" "$bank" "$out/games.csv" "$out/structures.csv" --completed
test ! -s "$out/plan"
cmp "$work/landNew/games.csv" docs/Ai/results/classic_roll_substitute_games.csv
cmp "$work/landNew/later.csv" docs/Ai/results/classic_roll_substitute_later.csv
cmp "$work/landNew/exposure.csv" docs/Ai/results/classic_roll_substitute_exposure.csv
cmp "$work/landNew/effects.csv" docs/Ai/results/classic_roll_substitute_effects.csv
cmp "$work/landNew/casualties.csv" docs/Ai/results/classic_roll_substitute_casualties.csv
cmp "$work/landNew/landguard.csv" docs/Ai/results/classic_roll_substitute_landguard.csv
cmp "$work/landNew/standin.csv" docs/Ai/results/classic_roll_substitute_standin.csv
cmp "$work/landNew/structures.csv" docs/Ai/results/classic_roll_substitute_structures.csv
cmp "$work/landNew/defenders.csv" docs/Ai/results/classic_roll_substitute_defenders.csv
```
