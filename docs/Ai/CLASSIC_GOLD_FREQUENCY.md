# Fewer Temple purchases on sixteen more maps

**Keep ordinary Temple spending.** On 1561–1576 the
[gold limit](CLASSIC_TEMPLE_ROLLS.md) changed four games
in 64 pairs. Two reached Bronze earlier, one later and
one failed to advance. Combined with the
[first independent test](CLASSIC_NEW_GUARDS.md#temple-spending)
it changed orders in four of 128 pairs on 32 maps. Each
unchanged game matched through its full replay.

## Saving the gold worked

From Prehistory use one rotating seat, 0, 1, 5 and 10
extra draws at Copper, Classic against Classic. Use
the [same planned checks](CLASSIC_ROLL_DEVELOPMENT.md#check-the-gold-rule-on-fresh-maps)
as on the earlier maps. Count Temple spending through
the first ten minutes after a different command. The
[receipts](results/classic_roll_gold_fresh_decisions.csv)
show a reduction from 2,600 gold to 450. All four pairs
kept at least one soldier during all 80 reports per side.

| Map and draws | Gold spent, ordinary → limit | Bronze in minutes | Change in deaths | Change in lead after losses |
| --- | ---: | ---: | ---: | ---: |
| 1562 P2 +0 | 650 → 125 | 105.62 → 109.10 | +3 | +5,726 |
| 1564 P1 +0 | 700 → 0 | 110.49 → missed | +48 | −12,560 |
| 1564 P1 +1 | 925 → 200 | 123.28 → 113.29 | −4 | −16,659 |
| 1564 P1 +5 | 325 → 125 | 110.10 → 106.93 | +109 | −13,040 |

## Which losses came later?

The [victim histories](results/classic_roll_gold_fresh_losses.csv)
show 18 → 23 deaths in the first ten minutes. On 1564
with five extra draws, later losses rose from nine to
116. The worst two minutes began at 135.14 minutes
and cost 45 citizens, with Barbarians the most frequent
killer. Dropping that entire game pair would still leave
47 more deaths across the rest.

Across [all 64 pairs](results/classic_roll_gold_fresh_games.csv)
the mean lead fell by 571, the median map tied and the
median of the four changed pairs was −12,800. The
[weakest draw per map](results/classic_roll_gold_fresh_spread.csv)
fell by 399 on average. Dropping any single pair leaves
a negative average. Removing the whole 1564 map flips
the sign, leaving just one active pair. The movement
in citizen deaths stays unfavorable after dropping
any one map.

Both versions recorded 12 wins and 52 timeouts with
no losses at minute 150. No one-sided timeout required
an extension. This screen found a repeatable change in
what the Temple could buy but no reliable gain in when
the town advanced.

## Reproduction

Start with the [screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlay functions.

```bash
campaign_arm offerings units all mintgate
bank=$work/towns
out=$work/earlyB
for n in {1561..1576}; do
    for off in 00 01 05 10; do
        for arm in home offerings; do
            run_game "$bank" "rng$arm$off" "$n" "$((1+n%4/2))" 9000
        done
    done
done
python3 -I "$p/copper_temple.py" "$bank" "$out" {1561..1576} --arm home --arm offerings:units
python3 -I "$p/copper_outcomes.py" "$work/towns_long" --pair "$bank" "$out/games.csv" home offerings --plan > "$out/plan"
test ! -s "$out/plan"
python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" --orders --base home --roots "$bank"
python3 -I "$p/copper_stability.py" home offerings "$out/games.csv" > "$out/spread.csv"
cmp "$work/earlyB/games.csv" docs/Ai/results/classic_roll_gold_fresh_games.csv
cmp "$work/earlyB/decisions.csv" docs/Ai/results/classic_roll_gold_fresh_decisions.csv
cmp "$work/earlyB/spread.csv" docs/Ai/results/classic_roll_gold_fresh_spread.csv
cmp "$work/earlyB/losses.csv" docs/Ai/results/classic_roll_gold_fresh_losses.csv
```
