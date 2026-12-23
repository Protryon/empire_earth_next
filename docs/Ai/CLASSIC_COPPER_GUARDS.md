# Paying Copper defenders while saving for Bronze

**Earlier guards merit a fresh test.** In three towns known
to be exposed, they reduced citizen combat deaths from 1,658
to 1,360 across twelve games. Deposits rose 6.4%, and the
weakest score on each map improved. They also cost 259 more
soldiers and one of four advances to Bronze. Keep this out
of the default pending the [independent test](CLASSIC_ROLL_DEVELOPMENT.md#repeat-earlier-training-on-new-maps).

## Why these towns

The [development panel](CLASSIC_ROLL_PANEL.md) has 16 maps
with four draw counts each. Inspect the original games after
the request for Bronze and before payment. Count reports from
Classic where enemy strength is positive and the AI counts no
soldiers. These are periodic observations. They measure the
time the town is exposed only approximately. A soldier can be
far from the attack. The regular game sample counts a wider
group as an army.

[Only three maps](results/classic_roll_guard_screen.csv)
had such reports. Keep all four offsets on each, with the
same starting seats and opponents. We tested the rules
[separately](CLASSIC_ROLL_DEVELOPMENT.md#separate-the-cost-of-a-ceiling-from-the-benefit-of-earlier-guards).
The dock experiment that prompted the [first guard test](CLASSIC_COPPER_TRAINING.md)
is absent here.

* The existing defender exception requires a threat stronger
  than our army, at least one resource more than three income
  periods short, no military production and a pending order at
  an idle producer. Keep food for two citizens. A resource
  spent below the reserve must have recent income at least
  twice the price and cover its new shortfall in one period.
* [Earlier](../../tools/classic_ai/pilots/recovery/roll-earlyguard.patch)
  waives just the one-period refill while Copper has fewer
  than four soldiers.
* [Capped](../../tools/classic_ai/pilots/recovery/roll-copperguard.patch)
  also stops after four emergency starts in Copper. It counts
  starts that would previously have qualified.
* [Synchronized](../../tools/classic_ai/pilots/recovery/roll-syncguard.patch)
  keeps the existing purchases and permits a longer refill
  only when another resource already needs at least that
  much time. Both income rates must be positive. Compare
  ratios by cross multiplication.

## First ten minutes

All three changed the same nine games. The first decision
happened at a slightly different time with synchronization.
Compare each with its own [matched control window](results/classic_roll_guard_threats.csv).
Each column covers 180 AI reports from nine full ten-minute
windows. The troop count covers paid Slingers, Spearmen,
Macemen, Bowmen and Horsemen. A queue can take time to deliver.

| Measure | Original | Earlier | Capped | Synchronized |
| --- | ---: | ---: | ---: | ---: |
| Troops paid for | 111 | 174 | 163 | 144 |
| Temple units paid for | 29 | 14 | 14 | 11 |
| Threat with no soldiers | 83 | 33 | 55 | 27 |
| Threat stronger than defense | 128 | 129 | 125 | 118 |
| Citizen combat deaths | 152 | 110 | 153 | 99 |
| Enemy citizens killed | 0 | 3 | 5 | 6 |
| Deposits | 41,133 | 37,980 | 37,724 | 42,250 |

The synchronized control has 41,138 deposits. Its other
entries are the same. [Through the reserve period](results/classic_roll_guard_pressure.csv),
the count of exposed reports on 1228 fell from 271 of 397
to 120 with earlier guards and 109 with synchronization.
On 1240, the original stopped saving earlier on one roll.
The earlier rule had 63 exposed reports in 608 against 123
in 530. More time saving can itself change the denominator.

## How the games ended

Use the last common sample across all four rules and offsets
on each map. This is minute 125 on 1228 P1, 150 on 1240 P1
and 145 on 1238 P2. The [individual games](results/classic_roll_guard_games.csv)
include the opponent, prices of losses and epoch times.
Military exchange is the list cost of enemy soldiers lost
less the cost of ours. The [net score](CLASSIC_ROLL_PROTOCOL.md#what-to-measure)
also counts both sides' deliveries and lost citizens.

| Sum over 12 starts | Original | Earlier | Capped | Synchronized |
| --- | ---: | ---: | ---: | ---: |
| Emergency starters | 21 | 133 | 36 | 106 |
| Bronze payments | 4 | 3 | 3 | 3 |
| Citizen combat deaths | 1,658 | 1,360 | 1,467 | 1,556 |
| Military losses | 1,527 | 1,786 | 1,770 | 1,787 |
| Workers | 667 | 782 | 737 | 607 |
| Army | 106 | 110 | 88 | 83 |
| Strength | 292,122 | 342,600 | 463,034 | 286,734 |
| Buildings | 711 | 858 | 814 | 750 |
| Deposits | 693,089 | 737,373 | 707,162 | 717,819 |
| Enemy deposits | 1,530,256 | 1,524,900 | 1,531,496 | 1,531,683 |
| Military exchange | +65,835 | +50,810 | +42,675 | +44,990 |
| Net score | −868,807 | −822,492 | −878,384 | −876,274 |

For each map, take the worst value of each measure separately
over its four offsets. The worst roll can differ by measure.

| Earlier against original | Most citizen deaths | Fewest workers | Lowest net score |
| --- | ---: | ---: | ---: |
| 1228 P1 | 189 → 120 | 7 → 50 | −73,397 → −68,123 |
| 1240 P1 | 288 → 188 | 0 → 29 | −121,076 → −108,045 |
| 1238 P2 | 158 → 151 | 78 → 79 | −76,443 → −64,800 |

On 1228 alone the earlier rule saved 272 citizens, most of
the gain. On 1240 it left 34 fewer workers across the four
games. The purchase ceiling on 1238 took the worst citizen
toll from 158 to 252. This is a stress test on three selected
maps. There is no independent estimate of wins.

[Three continuations](results/classic_roll_guard_outcomes.csv)
verified all earlier ticks and events. On 1228, earlier
guards at offset one delayed a loss from minute 130.5 to
161.1. Synchronization at offset zero delayed another from
125.5 to 169.5. On 1238 offset five, synchronization lost at
145.4 and the original at 198.8. Other pairs with two time
limits stay unresolved. No win changed hands.

## What broke the forecast

We recomputed [97 longer refills](results/classic_roll_guard_prices.csv)
from the logged stocks, earnings, prices and age costs.
Iron set the date on 72 and gold on 25. The payment balance
also reproduces the forecast. Once, an earlier order in
the same update had spent 50 wood, which Bronze did not
require.

On 1240 P1 at offset zero the first extra Horseman cost
60 food and 60 gold at minute 83.2. The town had 435 iron
and received 60 per income period, putting 1,320 iron
14.75 periods away. After the purchase it had 959 gold and
received 123 per period, only 2.93 periods from the goal.

[Follow the balances](results/classic_roll_guard_mines.csv)
from the first reserve release in the synchronized game.
A local evacuation at minute 93.77 ordered 60 workers away.
At 93.99 both metals were unstaffed. With 525 iron left the
town paid 510 for 17 Spearmen within 17 seconds. Two minutes
after the release it had 20 gold and 15 iron. The original
had 1,283 and 816 at that point. The next iron deliveries
came at 99.8 and 94.55 respectively. The original paid
for Bronze at 108.54. Every alternative missed it.

The forecast held for the first purchase at the measured
rates. The economy changed and a later decision could spend
the whole reserve. The next [queue test](CLASSIC_ROLL_DEVELOPMENT.md#keep-an-active-training-line-during-a-withdrawal)
keeps a replacement behind an active soldier during a home
evacuation. The [last-guard test](CLASSIC_ROLL_DEVELOPMENT.md#buy-only-when-the-last-guard-falls)
changes when early training can start.

## Reproduce the trials

Use the [first screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through creation of the overlays. Run in the same Bash session
with a fresh work directory, or reuse matching controls.
This recipe checks 64 controls, 36 variations and three longer
replays. `garrison` is Earlier, `castle` is Capped and
`syncguard` is Synchronized.

```bash
campaign_arm garrison units all roll-earlyguard
campaign_arm castle units all roll-copperguard
campaign_arm syncguard units all roll-syncguard
bank=$work/bank
out=$work/paceTown
for n in {1225..1240}; do
    seat=$((1 + n % 4 / 2))
    for off in 00 01 05 10; do
        run_game "$bank" "rnghome$off" "$n" "$seat" 9000
    done
done
chosen=$(python3 -I "$p/copper_exposure.py" "$bank" "$work/exposed.csv" {1225..1240})
test "$chosen" = "1228 1240 1238"
for n in $chosen; do
    seat=$((1 + n % 4 / 2))
    for arm in garrison castle syncguard; do
        for off in 00 01 05 10; do
            run_game "$bank" "rng$arm$off" "$n" "$seat" 9000
        done
    done
done
python3 -I "$p/copper_temple.py" "$bank" "$out" $chosen --common \
    --arm home --arm garrison:units --arm castle:units --arm syncguard:units
python3 -I "$p/copper_pace.py" "$bank" "$out" "$out/games.csv"
python3 -I "$p/copper_withdrawal.py" "$bank" "$out/games.csv" syncguard "$out/withdrawal.csv"
settle_guards() {
    python3 -I "$p/copper_outcomes.py" "$work/bank_long" \
        --pair "$bank" "$out/games.csv" home garrison \
        --pair "$bank" "$out/games.csv" home castle \
        --pair "$bank" "$out/games.csv" home syncguard "$@"
}
settle_guards --plan > "$out/plan"
while read -r n seat i arm; do
    printf -v off '%02d' "$i"
    run_game "$work/bank_long" "rng$arm$off" "$n" "$seat" 18000
done < "$out/plan"
settle_guards > "$out/extensions.csv"
cmp "$work/exposed.csv" docs/Ai/results/classic_roll_guard_screen.csv
cmp "$work/paceTown/games.csv" docs/Ai/results/classic_roll_guard_games.csv
cmp "$work/paceTown/decisions.csv" docs/Ai/results/classic_roll_guard_threats.csv
cmp "$work/paceTown/exposure.csv" docs/Ai/results/classic_roll_guard_pressure.csv
cmp "$work/paceTown/payments.csv" docs/Ai/results/classic_roll_guard_prices.csv
cmp "$work/paceTown/withdrawal.csv" docs/Ai/results/classic_roll_guard_mines.csv
cmp "$work/paceTown/extensions.csv" docs/Ai/results/classic_roll_guard_outcomes.csv
```
