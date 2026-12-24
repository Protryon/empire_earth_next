# When should Classic stop emergency training?

Keep normal training for now. Both limits reduced the time
a threatened town had no soldiers. Both saved citizens in
the next ten minutes. Both lost more citizens by the shared
cutoff. The difference between the first small test and the
complete panel is a reason to keep the matched roll protocol.

## What changed?

The [previous trial](CLASSIC_EMERGENCY_TRAINING.md) used
income to pay for a soldier during age saving if the
purchase would leave enough food for two citizens and
would preserve the projected wait. We kept the full income
forecast, the ordinary request, job, age, producer and queue
checks and the original relief policy. We changed only the
conditions on that **additional** purchase.

* `eight` allows it below eight soldiers.
* `pressure` allows it while the threat exceeds army strength.

The [plan](CLASSIC_ROLL_DEVELOPMENT.md#stop-buying-replacements-when-the-town-is-safe)
starts with seeds 1546–1549, draws zero and five. Both
limits changed orders. In these eight games the control
ended the shared interval with 817 workers in total.
`eight` had 730 and `pressure` had 896. The latter lost
23 fewer citizens. The other 24 games reversed that result.

## Protection after the first order

The [paired windows](results/classic_roll_narrow_exposure.csv)
begin at the first additional purchase. The two rules can
activate in different games at different times. A view is
one sample of the AI's army and threat. Exposed means no
soldiers while reporting a threat. Outmatched means less
strength than that threat.

| First ten minutes or remaining time | Control for eight | Eight | Control for pressure | Pressure |
| --- | ---: | ---: | ---: | ---: |
| Activations | 16 | 16 | 18 | 18 |
| Views | 310 | 310 | 335 | 335 |
| Exposed | 82 | 8 | 85 | 10 |
| Outmatched | 156 | 82 | 172 | 108 |
| Citizens killed at home or away | 197 | 169 | 222 | 179 |
| Opposing citizens killed | 25 | 17 | 18 | 10 |
| Deposited | 129,091 | 131,443 | 141,382 | 145,080 |

Across all eight maps and all four draws the early
citizen toll fell by 0.88 per game under `eight` and
1.34 under `pressure`. The [map estimates](results/classic_roll_narrow_effects.csv)
use 10,000 resamples of whole maps and include zero effect
when there was no order. Descriptive 95% intervals are
−2.34 to +0.41 and −2.53 to −0.25. Individual offsets
reversed the sign on four maps for each rule.

In later views, `pressure` reduced exposure from 196 to
85 but increased outmatched readings from 368 to 393.
Among 1,242 later local iron reports with known mines,
reports of no workers went from two to 38. Under `eight`
they went from two to 35 out of 1,098. These are repeated
measurements of the same towns. Fewer reports of zero
defenders can coexist with a larger enemy or a missing
mining crew.

## Where the games ended up

The [96 scores](results/classic_roll_narrow_games.csv)
come from Classic against Classic on Continental,
Prehistoric through 150 minutes on seeds 1545–1552,
draws 0, 1, 5 and 10. All offsets for a map use a common
comparison clock. The outcomes count the full games.
No changed result required extending a timeout.

| Total in 32 games | Ordinary | Eight | Pressure |
| --- | ---: | ---: | ---: |
| Wins / defeats / unresolved | 5 / 0 / 27 | 5 / 0 / 27 | 5 / 0 / 27 |
| Bronze / Dark / Middle reached by cutoff | 32 / 27 / 16 | 32 / 26 / 15 | 32 / 26 / 15 |
| Workers | 4,073 | 4,003 | 3,998 |
| Own citizen combat deaths | 1,835 | 1,989 | 2,067 |
| Enemy citizen combat deaths | 1,620 | 1,675 | 1,666 |
| Army | 1,389 | 1,437 | 1,381 |
| Army losses | 5,761 | 5,997 | 5,944 |
| Enemy less own military loss cost | +5,810 | −570 | +4,125 |
| Deposited | 2,999,977 | 3,022,247 | 2,985,892 |
| Adjusted deposit lead | −149,534 | −147,953 | −166,856 |

The [pressure rule](results/classic_roll_narrow_pressure.csv)
lost more citizens on all six maps with a changed position,
averaging +7.25 per game across all eight. The interval
was +2.31 to +13.16. Offset zero alone gave the opposite
answer, −2.63. The [eight-soldier limit](results/classic_roll_narrow_eight.csv)
gained 696 deposits per game, with an interval of +130 to
+1,288. The difference in adjusted lead was +49 per game,
with a much wider interval of −1,539 to +2,037.

The [military loss audit](results/classic_roll_narrow_casualties.csv)
found that after the first ten minutes the army under
`eight` lost 16,570 more resources, 14,900 of those to
enemy troops. Under `pressure` it lost 12,150 more,
including 5,885 to towers. Check the location of the
fights and response to repeated raids separately from
whether a specific training order was affordable.

## Payment checks

The [340 additional-rule purchases](results/classic_roll_narrow_payments.csv)
split 174 and 166. In each arm another same-update charge
changed the stock available once. Every order passed its
limit and budget check using the actual balance. The audit
now reads the charge on accepted single-citizen orders from
consecutive same-step log entries. It rejects conflicting
prices. The reserve on 95 of the orders was 80 food for two
citizens, compared with 100 on the others. This corrects
the analysis for a civilization bonus. The gameplay rule
already used the quoted cost.

See the [land samples](results/classic_roll_narrow_land.csv)
and individual advance windows for
[eight](results/classic_roll_narrow_eight_windows.csv)
and [pressure](results/classic_roll_narrow_pressure_windows.csv).
Of the 16 affected pairs under `eight`, 13 reached the
next age on both sides. The corresponding count under
`pressure` was 14 of 18. Each missed one advance its
control made.

## Reproduction

Start at the [screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlay functions. The control games can be reused
from the [earlier training test](CLASSIC_EMERGENCY_TRAINING.md)
when the engine, data, scripts, rolls and seats match.

```bash
campaign_arm eight units all roll-recruit roll-eight
campaign_arm pressure units all roll-recruit roll-pressure
bank=$work/early_fresh
out=$work/narrowAll
for n in {1545..1552}; do
    for off in 00 01 05 10; do
        for arm in home eight pressure; do
            run_game "$bank" "rng$arm$off" "$n" "$((1 + n%4/2))" 9000
        done
    done
done
python3 -I "$p/copper_panel.py" score "$bank" "$out" {1545..1552} --offsets 0 1 5 10 \
    --arm home --arm eight:units --arm pressure:units --versus home
test "$(wc -l < "$out/later.csv")" -eq 1
python3 -I "$p/copper_outcomes.py" "$work/early_fresh_long" \
    --pair "$bank" "$out/games.csv" home eight \
    --pair "$bank" "$out/games.csv" home pressure --plan > "$out/plan"
test ! -s "$out/plan"
python3 -I "$p/copper_recruits.py" "$bank" "$out"
python3 -I "$p/copper_training_windows.py" "$out" home eight pressure
python3 -I "$p/copper_defenders.py" "$bank" "$out" home eight pressure --spread
python3 -I "$p/copper_battle_losses.py" "$bank" "$out" home eight pressure
for name in eight pressure; do
    python3 -I "$p/copper_stability.py" home "$name" "$out/games.csv" > "$out/$name.csv"
done
```
