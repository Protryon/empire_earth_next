# More defenders and a narrower tower rule on other maps

**Buying reinforcements left more troops alive, even on the
weakest draws.** Its early protection did not repeat. In a
separate test the narrower tower rule cost more in soldiers
lost to towers. Keep the [wider rule](CLASSIC_TOWER_COVER.md)
in confirmation. Keep the training idea for a joint test.

The [plan](CLASSIC_ROLL_DEVELOPMENT.md#fresh-work-on-the-close-calls)
uses Classic against Classic from Prehistoric on Low. Keep
one seat per map, P1 on remainders zero and one modulo four,
P2 otherwise. Take zero, one, five or ten extra random draws
at Copper. Score positions at the last sample shared by
both policies and all four draws on a map through minute
150. Extend one-sided finishes separately, checking the
earlier ticks and events. These are development maps used
for other policies.

## Replacement soldiers

From Bronze through Middle, [Measured](CLASSIC_EMERGENCY_TRAINING.md)
can pay for one requested unit at an idle building during
the wait for the next age. Keep two citizens' food. Preserve
the projected wait and spend at most half the recent income
of any resource the order would take below the reserve.
On 1561–1576 the first different order fell inside the
common clock in 56 of 64 comparisons.

| First ten minutes from that order | Control | Measured |
| --- | ---: | ---: |
| Observations | 1,073 | 1,073 |
| Threat and no soldiers | 47 | 20 |
| Threat stronger than army | 80 | 59 |
| Citizens killed | 104 | 123 |
| Enemy citizens killed | 487 | 697 |

The [extra purchases](results/classic_roll_half_again_payments.csv)
reduced the time with no soldiers. The first eight maps
had nine extra deaths. The second eight added ten. The
[earlier test](CLASSIC_EMERGENCY_TRAINING.md) had saved
25 citizens in this window. Measured lost fewer citizens over
the full shared clock.

| Through the common cutoff, 64 games each | Control | Measured |
| --- | ---: | ---: |
| Workers left | 9,612 | 9,643 |
| Troops left | 3,529 | 3,954 |
| Friendly citizens killed | 2,384 | 2,346 |
| Enemy citizens killed | 5,011 | 4,946 |
| Completed buildings lost, excluding barriers | 979 | 1,041 |
| Military cost lost to towers from the change onward | 182,975 | 186,820 |
| Friendly deliveries | 6,618,273 | 6,613,240 |
| Enemy deliveries | 5,691,870 | 5,729,587 |

Bronze timing was identical. Both reached Dark in 56
pairs by the cutoff. Measured took another 0.69 minutes
on the median of those pairs and 1.12 on average. One
additional control and two additional trials reached
Dark. The 150-minute results were 12 wins versus eight.
[Extending the six one-sided finishes](results/classic_roll_half_again_extensions.csv)
left each policy with 13 wins in the same 13 comparisons. The other 51 hit the limit on both sides.

## Ordinary attacks near towers

[Breaker](CLASSIC_TOWER_COVER.md#what-the-army-can-see)
drops a covered worker as a target only when the group
can attack that tower and no other remembered defense
covers the tower. It leaves the group's other targets
available. Compare 1553–1560 with the same controls as
the wider rule, without changing raids or town assaults.

It changed commands in 15 of 32 pairs. From the change
onward, tower kills cost 42,755 versus 40,140 and the
total military bill rose from 101,220 to 114,250.
Completed buildings lost excluding barriers fell from
536 to 533 and friendly citizen deaths from 1,461 to
1,438. The AI finished with 57 fewer workers and 14
fewer troops. Both had seven wins and four losses after
[one later win](results/classic_roll_breaker_again_extensions.csv).
Both games still ran at the limit in 21 pairs.

## How much did individual games matter?

Positive numbers mean the trial had more of that quantity.
A lower friendly toll is better. The lead counts deliveries
after losses relative to the opponent. Take the mean of
four paired differences per map, then the median across
maps. The fourth column of differences uses only pairs
with a changed order by the common cutoff. The final column
compares the weakest result under each rule on each map.

| Policy and difference per game | Mean | Median map | Median pair | Median changed pair | Mean change in worst draws |
| --- | ---: | ---: | ---: | ---: | ---: |
| Measured lead | −602 | −406 | 0 | +44 | −3,038 |
| Military exchange | +138 | +361 | 0 | +95 | +194 |
| Own citizen deaths | −0.59 | −0.13 | 0 | 0 | −5.31 |
| Enemy citizen deaths | −1.02 | +1.50 | 0 | +1 | −3.81 |
| Workers | +0.48 | +0.63 | 0 | 0 | −0.56 |
| Army | +6.64 | +4 | +2 | +6 | +2.69 |
| Breaker lead | −867 | −468 | 0 | −1,244 | −1,113 |
| Military exchange | −433 | −278 | 0 | −470 | −139 |
| Own citizen deaths | −0.72 | −0.38 | 0 | 0 | −3.25 |
| Enemy citizen deaths | +0.41 | −0.38 | 0 | −3 | +0.63 |
| Workers | −1.78 | −0.25 | 0 | 0 | +2.13 |
| Army | −0.44 | −0.38 | 0 | +1 | −0.13 |

For friendly deaths the worst draw is the highest toll,
and for enemy deaths it is the lowest. See the
[full spread](results/classic_roll_half_again_spread.csv). Leaving out any one map kept the
[Measured army gain](results/classic_roll_half_again_influence.csv)
between 4.58 and 8.38 troops. One offset can reverse
its average lead, but omitting a whole map always
leaves a deficit. The [Breaker deficit](results/classic_roll_breaker_again_influence.csv)
persists after dropping any one map or any one pair,
both in resources and in the military trade.

Adding the original maps gives [24 maps for Measured](results/classic_roll_half_again_overall.csv)
with a mean lead change of −18, median −88, and 2.40
extra troops on average. On [16 maps for Breaker](results/classic_roll_breaker_again_overall.csv)
the mean is −102, median −93 and army change −3.58.
Keep the military benefit of training separate from
the reasons those extra soldiers are lost.

[Measured games](results/classic_roll_half_again_games.csv)
and [Breaker games](results/classic_roll_breaker_again_games.csv)
contain both sides of every comparison.

## Reproduction

Use the [screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlay functions. Define [group_arm](CLASSIC_TOWER_COVER.md#reproduction)
from the first function in that recipe. Reuse the controls.
Run each scoring command from the repository root.

```bash
campaign_arm measured units all roll-recruit roll-measured
bank=$work/towns
long=$work/towns_long
out=$work/retestMfull
for n in {1561..1576}; do
    for off in 00 01 05 10; do
        for arm in home measured; do
            run_game "$bank" "rng$arm$off" "$n" "$((1+n%4/2))" 9000
        done
    done
done
python3 -I "$p/copper_panel.py" score "$bank" "$out" {1561..1576} --offsets 0 1 5 10 \
    --arm home --arm measured:units --versus home
follow() {
    python3 -I "$p/copper_outcomes.py" "$long" \
        --pair "$bank" "$out/games.csv" home measured "$@"
}
follow --plan > "$out/plan"
while read -r n seat i arm; do
    printf -v off '%02d' "$i"
    run_game "$long" "rng$arm$off" "$n" "$seat" 18000
done < "$out/plan"
follow > "$out/extensions.csv"
python3 -I "$p/copper_defenders.py" "$bank" "$out" home measured --spread
python3 -I "$p/copper_battle_losses.py" "$bank" "$out" home measured
for arm in measured; do
    python3 -I "$p/copper_stability.py" home "$arm" "$out/games.csv" > "$out/$arm.csv"
done
python3 -I "$p/copper_structures.py" "$bank" "$out/games.csv" "$out/structures.csv" --completed
python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" --orders --base home --roots "$bank"
python3 -I "$p/copper_influence.py" "$out" --games "$out/games.csv" --trial measured
python3 -I "$p/copper_recruits.py" "$bank" "$out"
python3 -I "$p/copper_training_windows.py" "$out" home measured
python3 -I "$p/copper_stability.py" home measured docs/Ai/results/classic_roll_training_games.csv \
    "$out/games.csv" > "$out/overall.csv"

group_arm breaker breaker
bank=$work/early_fresh
long=$work/early_fresh_long
out=$work/bCheck
for n in {1553..1560}; do
    for off in 00 01 05 10; do
        for arm in home breaker; do
            run_game "$bank" "rng$arm$off" "$n" "$((1+n%4/2))" 9000
        done
    done
done
python3 -I "$p/copper_panel.py" score "$bank" "$out" {1553..1560} --offsets 0 1 5 10 \
    --arm home --arm breaker:lib/groups --versus home
follow() {
    python3 -I "$p/copper_outcomes.py" "$long" \
        --pair "$bank" "$out/games.csv" home breaker "$@"
}
follow --plan > "$out/plan"
while read -r n seat i arm; do
    printf -v off '%02d' "$i"
    run_game "$long" "rng$arm$off" "$n" "$seat" 18000
done < "$out/plan"
follow > "$out/extensions.csv"
python3 -I "$p/copper_defenders.py" "$bank" "$out" home breaker --spread
python3 -I "$p/copper_battle_losses.py" "$bank" "$out" home breaker
for arm in breaker; do
    python3 -I "$p/copper_stability.py" home "$arm" "$out/games.csv" > "$out/$arm.csv"
done
python3 -I "$p/copper_structures.py" "$bank" "$out/games.csv" "$out/structures.csv" --completed
python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" --orders --base home --roots "$bank"
python3 -I "$p/copper_influence.py" "$out" --games "$out/games.csv" --trial breaker
python3 -I "$p/copper_stability.py" home breaker docs/Ai/results/classic_roll_cover_games.csv \
    "$out/games.csv" > "$out/overall.csv"
cmp "$work/bCheck/games.csv" docs/Ai/results/classic_roll_breaker_again_games.csv
cmp "$work/bCheck/later.csv" docs/Ai/results/classic_roll_breaker_again_later.csv
cmp "$work/bCheck/effects.csv" docs/Ai/results/classic_roll_breaker_again_effects.csv
cmp "$work/bCheck/exposure.csv" docs/Ai/results/classic_roll_breaker_again_exposure.csv
cmp "$work/bCheck/losses.csv" docs/Ai/results/classic_roll_breaker_again_losses.csv
cmp "$work/bCheck/casualties.csv" docs/Ai/results/classic_roll_breaker_again_casualties.csv
cmp "$work/bCheck/structures.csv" docs/Ai/results/classic_roll_breaker_again_structures.csv
cmp "$work/bCheck/influence.csv" docs/Ai/results/classic_roll_breaker_again_influence.csv
cmp "$work/bCheck/extensions.csv" docs/Ai/results/classic_roll_breaker_again_extensions.csv
cmp "$work/bCheck/breaker.csv" docs/Ai/results/classic_roll_breaker_again_spread.csv
cmp "$work/bCheck/overall.csv" docs/Ai/results/classic_roll_breaker_again_overall.csv
cmp "$work/retestMfull/games.csv" docs/Ai/results/classic_roll_half_again_games.csv
cmp "$work/retestMfull/later.csv" docs/Ai/results/classic_roll_half_again_later.csv
cmp "$work/retestMfull/effects.csv" docs/Ai/results/classic_roll_half_again_effects.csv
cmp "$work/retestMfull/exposure.csv" docs/Ai/results/classic_roll_half_again_exposure.csv
cmp "$work/retestMfull/losses.csv" docs/Ai/results/classic_roll_half_again_losses.csv
cmp "$work/retestMfull/casualties.csv" docs/Ai/results/classic_roll_half_again_casualties.csv
cmp "$work/retestMfull/structures.csv" docs/Ai/results/classic_roll_half_again_structures.csv
cmp "$work/retestMfull/influence.csv" docs/Ai/results/classic_roll_half_again_influence.csv
cmp "$work/retestMfull/extensions.csv" docs/Ai/results/classic_roll_half_again_extensions.csv
cmp "$work/retestMfull/measured.csv" docs/Ai/results/classic_roll_half_again_spread.csv
cmp "$work/retestMfull/overall.csv" docs/Ai/results/classic_roll_half_again_overall.csv
cmp "$work/retestMfull/payments.csv" docs/Ai/results/classic_roll_half_again_payments.csv
cmp "$work/retestMfull/measured_windows.csv" docs/Ai/results/classic_roll_half_again_windows.csv
```
