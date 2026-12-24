# When a second building can train a defender

**The second building saved citizens in all three towns where it
acted.** It also came with an expensive military exchange in two
of them. A [selected sample](CLASSIC_EMERGENCY_PRICES.md)
had already shown that this can help a particular town.
In the new sample it changed orders just three times in 64
pairs. All three came after at least five extra draws. Keep
this candidate for a separate check with both seats.

For the [other substitute](CLASSIC_SUBSTITUTES.md), one costly
defeat in a fight flips the sign of the economic average. Both
policies saved citizens after removing any one pair or map.
Neither solved every collapse.

## The comparison

Start in Prehistory, with one policy per seat and Classic as
the opponent. Try maps 1561–1576 at 0, 1, 5 and 10 extra
draws on reaching Copper. Each policy gets the same seat on a
given map and the same controls. All three policies finished
with 12 wins, no losses and 52 games still running at 150
minutes. No pair required a longer run.

Both changes apply in Bronze when the town has fewer than
four troops, the threat outweighs the army, and the citizen
and employment checks pass. If the town cannot start an ordinary
requested soldier, train a cheaper available defender and
keep the requests. The [first rule](../../tools/classic_ai/pilots/recovery/roll-standin.patch)
requires no land soldier in production or in the queue. The
[second rule](../../tools/classic_ai/pilots/recovery/roll-second.patch)
requires exactly one in active production and protects
the largest pending price for each resource it would spend.
We tested them separately as [planned](CLASSIC_ROLL_DEVELOPMENT.md#check-a-second-producer-away-from-the-selected-towns).

| Difference per pair | Empty land queue | Second building |
| --- | ---: | ---: |
| Pairs with a different order | 6/64 | 3/64 |
| Mean receipts after losses relative to the opponent | −13.92 | +31.53 |
| Median map and median pair | 0 | 0 |
| Median when active | +386.5 | +355 |
| Mean change in the worst balance on each map | +149.94 | +126.13 |
| Mean citizen deaths | −1.13 | −1.41 |
| Median map and median pair | 0 | 0 |
| Median deaths when active | −11 | −30 |
| Mean military exchange | −175.63 | −95.94 |
| Median military exchange when active | −1,062.5 | −2,415 |

## The towns that changed

All differences in the last four columns are trial minus
control through the shared cutoff. Lower citizen deaths and
higher receipts, balance and military exchange are favorable.
The two interventions can reach the same town at different times.

| Queue | Map and draw | First purchase in minutes | Purchases | Deaths | Receipts | Balance | Military trade |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Empty | 1561 P1 +5 | 93.5 | 1 | −35 | +614 | −227 | −2,105 |
| Empty | 1562 P2 +10 | 112.8 | 2 | +7 | −897 | +1,000 | +1,900 |
| Empty | 1566 P2 +5 | 140.5 | 1 | +12 | −31 | −749 | +10 |
| Empty | 1570 P2 +5 | 138.4 | 1 | −34 | +1,437 | +3,148 | −20 |
| Empty | 1571 P2 +0 | 98.2 | 9 | −1 | −3,983 | −6,539 | −2,925 |
| Empty | 1571 P2 +5 | 99.8 | 6 | −21 | +5,995 | +2,476 | −8,100 |
| Second | 1561 P1 +5 | 92.2 | 14 | −30 | +5,929 | +355 | −3,855 |
| Second | 1570 P2 +5 | 138.5 | 1 | −32 | +145 | +1,621 | +130 |
| Second | 1571 P2 +10 | 120.1 | 2 | −28 | +1,571 | +42 | −2,415 |

The first rule bought 17 Phalanxes and three Simple Bowmen.
Fifteen purchases followed a blocked Stone Thrower request.
On 1571, leaving out the ordinary draw lifts the average
balance from −14 to +101. The same map accounts for 11,025
of the 11,240 lost in military exchange across all games.
At five draws the extra expense still left 33 troops against
45 instead of four against 107. At zero draws the enemy
kept 81 troops instead of 60.

The second building produced 17 Phalanxes. Fourteen followed
blocked Simple Bowman orders. On 1561 it kept 44 troops
instead of 35 but Dark came at 137.07 minutes against 123.10
and the town missed Middle. On 1570 the final army went
from one to zero against 57 enemies. On 1571 the enemy army
fell from 109 to 39 while the home army fell from 11 to nine.
Losing fewer citizens during a fight did not always leave
more workers by the end. Across these three games the
second building finished with nine fewer workers.

## Where the benefits appeared

Measure each town from its first changed order. The first
interval lasts up to ten minutes, limited by the common
cutoff. Exposure counts reports with a threat and no soldiers.
Building losses require a completed building and an opposing
attacker. Leave barriers out.

| Across affected pairs | Empty control | Empty trial | Second control | Second trial |
| --- | ---: | ---: | ---: | ---: |
| Early citizen deaths | 112 | 84 | 82 | 52 |
| Later citizen deaths | 91 | 47 | 99 | 39 |
| Early exposed reports | 50/115 | 25/115 | 7/59 | 17/59 |
| Later exposed reports | 79/308 | 36/308 | 36/133 | 15/133 |

Across the 64 games per policy the control lost 981
completed buildings. The first rule lost 945, including
29 fewer farms. The second lost 963, including 15 fewer
farms. Both rules reached Dark 57 times and Middle 45
times against 57 and 46. Look for a repeat of the later
survival gain before changing ordinary training. Check
army survival and the delay to Dark separately.

[Empty queue games](results/classic_roll_town_sub_games.csv)
and [influence](results/classic_roll_town_sub_influence.csv)
share their controls with the [second building games](results/classic_roll_town_two_games.csv)
and [influence](results/classic_roll_town_two_influence.csv).

## Reproduction

Use the [screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlay functions. Reuse the controls.

```bash
campaign_arm standin units all roll-estimate roll-split roll-standin
bank=$work/towns
long=$work/towns_long
out=$work/townMore
for n in {1561..1576}; do
    for off in 00 01 05 10; do
        for arm in home standin; do
            run_game "$bank" "rng$arm$off" "$n" "$((1+n%4/2))" 9000
        done
    done
done
python3 -I "$p/copper_panel.py" score "$bank" "$out" {1561..1576} --offsets 0 1 5 10 \
    --arm home --arm standin:units --versus home
follow() {
    python3 -I "$p/copper_outcomes.py" "$long" \
        --pair "$bank" "$out/games.csv" home standin "$@"
}
follow --plan > "$out/plan"
while read -r n seat i arm; do
    printf -v off '%02d' "$i"
    run_game "$long" "rng$arm$off" "$n" "$seat" 18000
done < "$out/plan"
follow > "$out/extensions.csv"
python3 -I "$p/copper_defenders.py" "$bank" "$out" home standin --spread
python3 -I "$p/copper_battle_losses.py" "$bank" "$out" home standin
for arm in standin; do
    python3 -I "$p/copper_stability.py" home "$arm" "$out/games.csv" > "$out/$arm.csv"
done
python3 -I "$p/copper_structures.py" "$bank" "$out/games.csv" "$out/structures.csv" --completed
python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" --orders --base home --roots "$bank"
python3 -I "$p/copper_influence.py" "$out" --games "$out/games.csv" --trial standin

campaign_arm second units all roll-estimate roll-split roll-standin roll-second
bank=$work/towns
long=$work/towns_long
out=$work/secondMore
for n in {1561..1576}; do
    for off in 00 01 05 10; do
        for arm in second; do
            run_game "$bank" "rng$arm$off" "$n" "$((1+n%4/2))" 9000
        done
    done
done
python3 -I "$p/copper_panel.py" score "$bank" "$out" {1561..1576} --offsets 0 1 5 10 \
    --arm home --arm second:units --versus home
follow() {
    python3 -I "$p/copper_outcomes.py" "$long" \
        --pair "$bank" "$out/games.csv" home second "$@"
}
follow --plan > "$out/plan"
while read -r n seat i arm; do
    printf -v off '%02d' "$i"
    run_game "$long" "rng$arm$off" "$n" "$seat" 18000
done < "$out/plan"
follow > "$out/extensions.csv"
python3 -I "$p/copper_defenders.py" "$bank" "$out" home second --spread
python3 -I "$p/copper_battle_losses.py" "$bank" "$out" home second
for arm in second; do
    python3 -I "$p/copper_stability.py" home "$arm" "$out/games.csv" > "$out/$arm.csv"
done
python3 -I "$p/copper_structures.py" "$bank" "$out/games.csv" "$out/structures.csv" --completed
python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" --orders --base home --roots "$bank"
python3 -I "$p/copper_influence.py" "$out" --games "$out/games.csv" --trial second
cmp "$work/townMore/games.csv" docs/Ai/results/classic_roll_town_sub_games.csv
cmp "$work/townMore/later.csv" docs/Ai/results/classic_roll_town_sub_later.csv
cmp "$work/townMore/effects.csv" docs/Ai/results/classic_roll_town_sub_effects.csv
cmp "$work/townMore/defenders.csv" docs/Ai/results/classic_roll_town_sub_defenders.csv
cmp "$work/townMore/exposure.csv" docs/Ai/results/classic_roll_town_sub_exposure.csv
cmp "$work/townMore/losses.csv" docs/Ai/results/classic_roll_town_sub_losses.csv
cmp "$work/townMore/casualties.csv" docs/Ai/results/classic_roll_town_sub_casualties.csv
cmp "$work/townMore/structures.csv" docs/Ai/results/classic_roll_town_sub_structures.csv
cmp "$work/townMore/influence.csv" docs/Ai/results/classic_roll_town_sub_influence.csv
cmp "$work/townMore/standin.csv" docs/Ai/results/classic_roll_town_sub_spread.csv
cmp "$work/secondMore/games.csv" docs/Ai/results/classic_roll_town_two_games.csv
cmp "$work/secondMore/later.csv" docs/Ai/results/classic_roll_town_two_later.csv
cmp "$work/secondMore/effects.csv" docs/Ai/results/classic_roll_town_two_effects.csv
cmp "$work/secondMore/defenders.csv" docs/Ai/results/classic_roll_town_two_defenders.csv
cmp "$work/secondMore/exposure.csv" docs/Ai/results/classic_roll_town_two_exposure.csv
cmp "$work/secondMore/losses.csv" docs/Ai/results/classic_roll_town_two_losses.csv
cmp "$work/secondMore/casualties.csv" docs/Ai/results/classic_roll_town_two_casualties.csv
cmp "$work/secondMore/structures.csv" docs/Ai/results/classic_roll_town_two_structures.csv
cmp "$work/secondMore/influence.csv" docs/Ai/results/classic_roll_town_two_influence.csv
cmp "$work/secondMore/second.csv" docs/Ai/results/classic_roll_town_two_spread.csv
```
