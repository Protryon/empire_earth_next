# Mining on 16 development maps

**Advance the named mining rule to confirmation.** The gain
survived four draws on twice as many maps. Classic received
11.1% more gold and iron combined and 4.3% more resources
overall. The weaker draws also improved. More soldiers
died, especially to towers. There is no demonstrated win
rate gain.

## What changed

The [pilot](CLASSIC_MINING_BUDGET.md) separates the cost
of improving extraction from the amount of gold in the
treasury. Use its [original overlay](../../tools/classic_ai/pilots/recovery/roll-ore.patch)
on the same base for all comparisons here. Keep the
[replay-tested version](CLASSIC_MINING_REPLAY.md) for
[fresh maps in both seats](CLASSIC_ROLL_PROTOCOL.md#frozen-mining-check).

These are 64 [pairs](results/classic_roll_mining_full_games.csv)
on 1545–1560, one rotating seat, 0, 1, 5 and 10 extra
draws, including the original 16 pairs. Both sides played
Classic from Prehistoric. Take the last report
shared by all eight games on each map, up to 150 minutes. All 60 Bronze
arrivals matched exactly. On 1556 the player lost on all
four draws before reaching Bronze, with either script.

Of the 59 games with a changed order, 58 first changed to a
mining research order. On 1546 P2 with ten extra draws the
AI requested Metal Working at 84.15 minutes and waited
8.89 minutes to pay for it. The first difference came
at 90.56 minutes while that order was pending, a stop
instead of a gather. The player had only 15 wood left
at that point.

## Does a miner actually work faster?

The trial paid for 190 upgrades versus 21 in ordinary
play. Of the [187 special requests](results/classic_roll_mining_full_research.csv),
139 came below 200 gold. All 187 were paid for, five
after a wait of over a minute. All left the intended
reserve at purchase. Ordinary research still used the
old budget.

Use the [same ten minutes](results/classic_roll_mining_full_rates.csv)
on each side beginning two minutes after the trial paid
for the first upgrade of each metal. Compare carried
material before bonuses with assigned worker time. A
full trip is the interval between consecutive loads of
15 from one worker to the same store. Report the median
of the game medians.

| Material | Complete pairs | Carried per assigned minute, ordinary → trial | Full trip in seconds |
| --- | ---: | ---: | ---: |
| Gold | 54 of 57 | 5.55 → 6.53 | 149.8 → 127.3 |
| Iron | 52 of 54 | 5.65 → 6.61 | 149.8 → 127.3 |

The corresponding rates in the ten minutes before the
order were 5.48 → 5.48 for gold and 5.54 → 5.59 for
iron. The short games stay in the [full receipts](results/classic_roll_mining_full_metals.csv).

## How much depends on the opening?

The [map analysis](results/classic_roll_mining_full_spread.csv)
gives equal weight to maps. The last column compares
each map's weakest draw separately under each policy.
For deaths the weakest draw is the highest toll.

| Measure | Ordinary total | Mining total | Mean change per game | Change on weakest draws |
| --- | ---: | ---: | ---: | ---: |
| Gold received | 674,997 | 768,277 | +1,458 | +1,076 |
| Iron received | 711,387 | 772,488 | +955 | +739 |
| All receipts | 5,851,750 | 6,100,626 | +3,889 | +1,675 |
| Lead after unit losses | 67,066 | 400,709 | +5,213 | +4,328 |
| Citizens killed by the opponent | 3,295 | 3,273 | −0.34 | −4.69 |
| Workers left | 8,566 | 8,779 | +3.33 | +4.75 |
| Army left | 2,811 | 3,202 | +6.11 | +6.88 |
| Military exchange | +18,745 | −35,595 | −849 | −1,513 |

Deliveries rose on 15 maps and tied on one. Adjusted lead
rose on 13, fell on two and tied on one. The ordinary
draw alone suggested +8,080, with a reversal between
draws on 12 maps. The whole-map bootstrap interval was
+2,073 to +9,377. Omitting any one map left at least
+2,964. These are development results on selected maps.

Among 54 matched Dark arrivals, 37 were earlier, eight
later and nine tied. Median arrival was 51 seconds
earlier. Middle arrivals rose from 37 to 42 and
Renaissance from 11 to 21. On 35 matched Middle arrivals
the median gain was 2.87 minutes.

## What did the extra losses buy?

Military deaths rose by 1,049 at a cost of 101,865
resources. Opposing losses rose by 535 at a cost of
47,525. [Towers](results/classic_roll_mining_full_casualties.csv)
accounted for 62,980 more of our losses while the
opponent lost 23,615 less to towers. The military
exchange worsened even after dropping any one map.
It deserves a separate test of when to engage a tower.

The opponent also lost 629 more citizens, 327 more
[completed buildings excluding barriers](results/classic_roll_mining_full_structures.csv)
and had 462 fewer soldiers left. Our completed building
losses fell by 77. In the [58 pairs with a decision before
the common sample](results/classic_roll_mining_full_losses.csv),
citizen deaths in the first ten minutes fell from 226 to
185. Later deaths rose from 1,019 to 1,038. On 1545 at
zero extra draws the purchase followed the map cutoff.

At the limit the outcomes
went from 12 wins and four losses to 13 and four.
[Replaying the timeout](results/classic_roll_mining_full_extensions.csv)
on 1559 P2 with one extra draw matched 10,544 ticks
and produced a control win at 175.81 minutes. The
resolved counts are equal at 13 wins, four losses and
47 undecided per side.

## Reproduction

Start from the [screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlay functions. Deathless games omit
the worker history's casualty list. Check it against
the independent victim log before counting zeroes.

```bash
campaign_arm ore research all roll-ore
bank=$work/early_fresh
long=$work/early_fresh_long
out=$work/oreWhole
for n in {1545..1560}; do
    for off in 00 01 05 10; do
        for arm in home ore; do
            run_game "$bank" "rng$arm$off" "$n" "$((1+n%4/2))" 9000
        done
    done
done
python3 -I "$p/copper_panel.py" score "$bank" "$out" {1545..1560} --offsets 0 1 5 10 \
    --arm home --arm ore:research --versus home
follow() {
    python3 -I "$p/copper_outcomes.py" "$long" \
        --pair "$bank" "$out/games.csv" home ore "$@"
}
follow --plan > "$out/plan"
while read -r n seat i arm; do
    printf -v off '%02d' "$i"
    run_game "$long" "rng$arm$off" "$n" "$seat" 18000
done < "$out/plan"
follow > "$out/extensions.csv"
python3 -I "$p/copper_mining.py" "$bank" "$out" --trial ore
python3 -I "$p/copper_battle_losses.py" "$bank" "$out" home ore
python3 -I "$p/copper_stability.py" home ore "$out/games.csv" > "$out/spread.csv"
python3 -I "$p/copper_structures.py" "$bank" "$out/games.csv" "$out/structures.csv" --completed --both
python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" --orders --base home --roots "$bank"
cmp "$work/oreWhole/games.csv" docs/Ai/results/classic_roll_mining_full_games.csv
cmp "$work/oreWhole/later.csv" docs/Ai/results/classic_roll_mining_full_later.csv
cmp "$work/oreWhole/spread.csv" docs/Ai/results/classic_roll_mining_full_spread.csv
cmp "$work/oreWhole/research.csv" docs/Ai/results/classic_roll_mining_full_research.csv
cmp "$work/oreWhole/rates.csv" docs/Ai/results/classic_roll_mining_full_rates.csv
cmp "$work/oreWhole/metals.csv" docs/Ai/results/classic_roll_mining_full_metals.csv
cmp "$work/oreWhole/casualties.csv" docs/Ai/results/classic_roll_mining_full_casualties.csv
cmp "$work/oreWhole/structures.csv" docs/Ai/results/classic_roll_mining_full_structures.csv
cmp "$work/oreWhole/losses.csv" docs/Ai/results/classic_roll_mining_full_losses.csv
cmp "$work/oreWhole/extensions.csv" docs/Ai/results/classic_roll_mining_full_extensions.csv
```
