# How late can Classic wait for the next guard?

**Waiting until no soldiers remained restored one Bronze
advance.** It also left a different town with 16 workers
instead of 76. Restricting military queues saved iron for
seconds but delayed reinforcements. Neither test justifies
replacing the [earlier guard](CLASSIC_COPPER_GUARDS.md) in
the fresh comparison.

## Wait until the last soldier falls

Use the same three exposed towns, Classic with the hospital
change, and extra Copper draws 0, 1, 5 and 10. The
[earlier rule](../../tools/classic_ai/pilots/recovery/roll-earlyguard.patch)
lets an empty producer start a soldier while saving for
Bronze if Classic counts fewer than four soldiers. It
relaxes one condition on the emergency purchase. Income
must be at least twice the price of each resource spent
below the reserve even if it cannot cover the remaining
gap in a single income period. The [new rule](../../tools/classic_ai/pilots/recovery/roll-emptyguard.patch)
requires zero soldiers for that relaxation. Neither rule
caps ordinary emergency orders.

All three policies share one clock per map. Adding the
control and the [zero-soldier test](CLASSIC_ROLL_DEVELOPMENT.md#buy-only-when-the-last-guard-falls)
makes the clocks 125 minutes on 1228 P1, 150 on 1240 P1 and
150 on 1238 P2. This differs from the earlier comparison
with the four-start ceiling and the income projections.

| Totals in [twelve games](results/classic_roll_last_defender.csv) | Control | Below four | Zero |
| --- | ---: | ---: | ---: |
| Reports under threat with no soldiers | 454 / 1,245 | 209 / 1,323 | 275 / 1,238 |
| Bronze arrivals | 4 | 3 | 4 |
| Citizens killed | 1,680 | 1,377 | 1,558 |
| Land workers left | 661 | 774 | 742 |
| Army losses | 1,551 | 1,831 | 1,658 |
| Standing army | 152 | 137 | 127 |
| Military exchange | +65,460 | +49,660 | +49,115 |
| Deposits | 705,318 | 750,402 | 736,159 |
| Opponent deposits | 1,555,088 | 1,549,419 | 1,544,098 |
| Lead after unit losses | −882,585 | −835,532 | −861,974 |

Count [threat reports](results/classic_roll_last_defender_threats.csv)
while waiting to pay for Bronze. The duration varies. Each
new policy changed nine games. Check [the first new payment](results/classic_roll_last_defender_orders.csv)
against the training receipt, soldier count and price.
In the [next ten minutes](results/classic_roll_last_defender_early.csv),
the earlier rule raised starts of the five monitored troop
types from 111 to 174. Waiting for zero raised them from
112 to 160. [Citizen deaths](results/classic_roll_last_defender_losses.csv)
fell from 152 to 110 and 203 to 151 respectively. The
control windows differ because the first change moves.

* At 1240 P1 offset zero, the earlier rule bought a
  Spearman at minute 83.20 with two soldiers left.
  It never paid for Bronze. Waiting for zero moved the
  purchase to minute 97.51 and the town paid for Bronze
  at 105.19, ahead of the control at 108.54.
* At 1238 P2 offset five, both rules bought a Spearman
  around minute 77. Waiting seven more seconds for the
  soldier count to fall from three to zero preceded an
  increase from 168 to 252 citizen deaths versus the
  control. The earlier rule had 156. By minute 150 the
  control had 46 army units, the zero-soldier town five
  and the earlier town 21.
* On 1228 the earlier rule saved 272 citizens, most of
  its gain. The [three longer replays](results/classic_roll_last_defender_outcomes.csv)
  all ended in defeat. More time with a functioning
  economy may help, but these games show no wins from it.

## How long do the metal savings last?

During the minute after a home evacuation alert, try
[limiting paid orders](../../tools/classic_ai/pilots/recovery/roll-line.patch)
to the unit training and one spare at each producer.
The alert requires a large group of workers and more
raiders than soldiers. The final selection can be empty
after filtering workers. Check the alert timestamp even
then. The rule applies only to soldiers costing a metal
that lacks workers and is short of the full Bronze price.
It leaves previous payments in place.

The [first pair](results/classic_roll_second_unit.csv) on
1240 P1 offset zero [never hit the limit](results/classic_roll_second_unit_stock.csv)
with ordinary emergency purchases. Per the
[test plan](CLASSIC_ROLL_DEVELOPMENT.md#keep-an-active-training-line-during-a-withdrawal)
continue both variants that did hit it. Compare the
earlier and synchronized guard rules to themselves with
the limit. Synchronized allows the shortfall when another
resource already needs that much time at current income.

### Eight changed games in each comparison

Start each measurement with the first changed command.
These balances are totals from the last logged update
before each cutoff. Paid troops cover the same five classes
as in the [Temple test](CLASSIC_TEMPLE_ROLLS.md).

| Measure | [Earlier](results/classic_roll_front_stock.csv) → limited | [Synchronized](results/classic_roll_cadence_stock.csv) → limited |
| --- | ---: | ---: |
| Iron after 30 seconds | 907 → 1,507 | 576 → 1,561 |
| Iron after two minutes | 972 → 1,179 | 567 → 1,069 |
| Troops paid after 30 seconds | 89 → 42 | 83 → 44 |
| Troops paid after two minutes | 108 → 70 | 103 → 83 |
| Troops paid after ten minutes | 143 → 106 | 130 → 118 |
| Exposure reports over ten minutes | 8 → 14 | 9 → 14 |
| Citizens killed over ten minutes | 95 → 101 | 97 → 120 |

On 1240 P1 offset zero the synchronized town held 345
iron instead of 15 after 30 seconds. By two minutes both
had 15 and paid for 21 troops. The earlier town went
from a 295-iron saving at 30 seconds to 38 less at two
minutes. Check the [earlier](results/classic_roll_front_early.csv)
and [synchronized](results/classic_roll_cadence_early.csv)
orders alongside the stock changes.

### All twelve games per comparison

Each row compares only its own matched games. Use the
last simultaneous sample across the eight games on each
map. On 1228 the two comparisons stop at 136 and 130
minutes respectively. On 1238 they stop at 150 and 145.
On 1240 both run to minute 150.

| Guard rule with queue limit | Bronze | Citizens killed | Workers left | Army left | Deposits | Lead after unit losses |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [Earlier](results/classic_roll_front.csv) | 3 → 3 | 1,506 → 1,730 | 708 → 670 | 131 → 115 | 762,203 → 750,330 | −883,394 → −911,929 |
| [Synchronized](results/classic_roll_cadence.csv) | 3 → 3 | 1,605 → 1,716 | 595 → 574 | 89 → 96 | 723,183 → 706,587 | −897,350 → −887,393 |

On 1238 P2 offset five the earlier town fell from 80
workers to one and lost 176 extra citizens. The slight
improvement in overall lead for the synchronized variant
also hides a collapse on 1228 where workers across four
rolls fell from 209 to 77.

All four extensions in the [earlier](results/classic_roll_front_results.csv)
and [synchronized](results/classic_roll_cadence_results.csv)
comparisons ended in defeat, including the delayed loss on
1238 at minute 230.79. Neither limit reversed a result.

## Reproduction

Use [the screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the campaign overlays. In the same Bash session
reuse matching games where available. This covers 73
ordinary games and six longer replays. Each longer game
must match all logged ticks and gameplay events through
the original limit.

```bash
campaign_arm garrison units all roll-earlyguard
campaign_arm syncguard units all roll-syncguard
campaign_arm backup units all roll-earlyguard roll-emptyguard
campaign_arm line units all roll-line
campaign_arm front units all roll-earlyguard roll-line
campaign_arm cadence units all roll-syncguard roll-line
bank=$work/bank
seeds=(1228 1240 1238)
for n in "${seeds[@]}"; do
    seat=$((1 + n % 4 / 2))
    for arm in home garrison backup syncguard front cadence; do
        for off in 00 01 05 10; do
            run_game "$bank" "rng$arm$off" "$n" "$seat" 9000
        done
    done
done
run_game "$bank" rngline00 1240 1 9000
out=$work/backupCheck
python3 -I "$p/copper_temple.py" "$bank" "$out" "${seeds[@]}" --common \
    --arm home --arm garrison:units --arm backup:units
python3 -I "$p/copper_pace.py" "$bank" "$out" "$out/games.csv" --first
python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" --orders --roots "$bank"
second_unit() {
    local name=$1 base=$2 trial=$3
    shift 3
    python3 -I "$p/copper_temple.py" "$bank" "$work/$name" "$@" --arm "$base" --arm "$trial:units"
    python3 -I "$p/copper_withdrawal.py" "$bank" "$work/$name/games.csv" "$trial" "$work/$name/withdrawal.csv"
}
second_unit lineStart home line 1240 --offsets 0
second_unit frontAll garrison:units front "${seeds[@]}"
second_unit cadenceAll syncguard:units cadence "${seeds[@]}"
outcomes() {
    local d=$work/$1 a=$2
    shift 2
    local args=()
    for b in "$@"; do args+=(--pair "$bank" "$d/games.csv" "$a" "$b"); done
    python3 -I "$p/copper_outcomes.py" "$work/bank_long" "${args[@]}" --plan > "$d/plan"
}
outcomes backupCheck home garrison backup
outcomes frontAll garrison front
outcomes cadenceAll syncguard cadence
while read -r n seat i arm; do
    printf -v off '%02d' "$i"
    run_game "$work/bank_long" "rng$arm$off" "$n" "$seat" 18000
done < <(sort -u "$work"/{backupCheck,frontAll,cadenceAll}/plan)
python3 -I "$p/copper_outcomes.py" "$work/bank_long" \
    --pair "$bank" "$out/games.csv" home garrison \
    --pair "$bank" "$out/games.csv" home backup > "$out/extensions.csv"
python3 -I "$p/copper_outcomes.py" "$work/bank_long" \
    --pair "$bank" "$work/frontAll/games.csv" garrison front > "$work/frontAll/extensions.csv"
python3 -I "$p/copper_outcomes.py" "$work/bank_long" \
    --pair "$bank" "$work/cadenceAll/games.csv" syncguard cadence > "$work/cadenceAll/extensions.csv"
cmp "$work/backupCheck/games.csv" docs/Ai/results/classic_roll_last_defender.csv
cmp "$work/backupCheck/starts.csv" docs/Ai/results/classic_roll_last_defender_orders.csv
cmp "$work/backupCheck/exposure.csv" docs/Ai/results/classic_roll_last_defender_threats.csv
cmp "$work/backupCheck/decisions.csv" docs/Ai/results/classic_roll_last_defender_early.csv
cmp "$work/backupCheck/losses.csv" docs/Ai/results/classic_roll_last_defender_losses.csv
cmp "$work/backupCheck/extensions.csv" docs/Ai/results/classic_roll_last_defender_outcomes.csv
cmp "$work/lineStart/games.csv" docs/Ai/results/classic_roll_second_unit.csv
cmp "$work/lineStart/withdrawal.csv" docs/Ai/results/classic_roll_second_unit_stock.csv
cmp "$work/frontAll/games.csv" docs/Ai/results/classic_roll_front.csv
cmp "$work/frontAll/withdrawal.csv" docs/Ai/results/classic_roll_front_stock.csv
cmp "$work/frontAll/decisions.csv" docs/Ai/results/classic_roll_front_early.csv
cmp "$work/frontAll/extensions.csv" docs/Ai/results/classic_roll_front_results.csv
cmp "$work/cadenceAll/games.csv" docs/Ai/results/classic_roll_cadence.csv
cmp "$work/cadenceAll/withdrawal.csv" docs/Ai/results/classic_roll_cadence_stock.csv
cmp "$work/cadenceAll/decisions.csv" docs/Ai/results/classic_roll_cadence_early.csv
cmp "$work/cadenceAll/extensions.csv" docs/Ai/results/classic_roll_cadence_results.csv
```
