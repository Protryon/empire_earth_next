# Should a lack of gold stop a gold-mining upgrade?

**Give the mining budget a larger test.** Across eight
development maps, the AI bought the two Bronze upgrades in
15 of 16 games. Gold deposits rose 15.1%, iron 9.5% and
all deposits 6.2%. Deliveries rose on all eight map means.
The military exchange worsened and the worst result for
citizen deaths barely moved. Keep the rule experimental.

## Why revisit this decision?

The [old Metal Hold comparison](CLASSIC_SCREEN.md#metal-hold-on-unseen-openings)
included a change to storage permissions. Its apparent
citizen benefit depended on one map. The [retest](CLASSIC_ROLL_DEVELOPMENT.md#recheck-the-old-mining-budget-on-current-towns)
puts the same storage check on both sides. It applies the
five historical mining patches with the current argument
list for `update_pending`. Only the tested player gets
the [research change](../../tools/classic_ai/pilots/recovery/roll-ore.patch).

Ordinary research can be disabled below 200 gold. The
Bronze gold and iron upgrades each list 150 food and
100 wood. Neither costs gold. The pilot checks the
ordinary age budget even when the research manager is
disabled. From Bronze, it looks every 30 seconds for
an available mining upgrade with at least eight assigned
workers on that metal. Prefer the larger crew. Leave
150 food and 100 wood beyond the displayed price. Check
that margin again before ordering. After a selection,
wait five minutes before looking again. Ordinary research
continues on its original timer.

The [32 games](results/classic_roll_mining_games.csv)
start from Prehistory with both sides on the
[frozen scripts](CLASSIC_ROLL_SCREEN.md#reproduction).
Use the usual rotating seat on 1545–1552 and zero or
five extra draws at Copper. Each map uses a shared cutoff
across both policies and offsets. There were
[no separate later samples](results/classic_roll_mining_later.csv)
or one-sided timeouts. Outcomes use the full 150-minute
limit. Ages below count arrivals by the shared cutoff.

## Did work get faster?

The [order history](results/classic_roll_mining_research.csv)
shows 48 accepted mining orders against five in the
control. The trial paid for Metal Working and Hardened
Chisel 15 times each, then Amalgamation and Shaft Mining
nine times each. Of 48 selections, 36 came below 200
gold. The median wait to pay was 1.026 seconds, with
three waits over a minute. No post-payment balance in
this sample fell below either margin. In all 15 changed
games the first different order was a mining purchase.

Use the first trial payment of each Bronze upgrade as
the clock for both players in its pair. Compare the
previous ten minutes and a ten-minute period starting
two minutes after payment. Queue acceptance alone cannot
verify completion. These [measurements](results/classic_roll_mining_rates.csv)
check the delivered resource separately. One iron window
ended after the cutoff and stays out of both after rates.

| Matched period | Pairs | Control carried per worker-minute | Trial | Control cycle | Trial cycle |
|---|---:|---:|---:|---:|---:|
| Gold before | 15 | 5.04 | 5.07 | 149.8 s | 149.8 s |
| Gold after | 15 | 5.57 | 6.53 | 149.8 s | 127.3 s |
| Iron before | 15 | 5.48 | 5.48 | 149.8 s | 149.8 s |
| Iron after | 14 | 5.41 | 6.35 | 149.8 s | 127.3 s |

Divide total carried metal before drop-off bonuses by
estimated worker-minutes, carrying each half-minute
sample's assignments forward to the next. The cycle
column is the median of game medians for consecutive
15-unit loads by one worker at the same building within
the window. An intervening delivery of another resource
or a partial load breaks the sequence. Ordinary research
can buy the same upgrade. The control had paid by the
end of one gold and two iron follow-up windows.

At offset five on 1545 the trial received 349 more gold
but 126 less iron in the two windows. The iron crew
worked for roughly 180 worker-minutes against 302. A
faster miner cannot always make up for a missing crew.

## How the games went

| Across 16 pairs | Ordinary | Mining budget |
|---|---:|---:|
| Gold delivered | 170,621 | 196,462 |
| Iron delivered | 177,546 | 194,378 |
| All deliveries | 1,501,402 | 1,594,434 |
| Opponent deliveries | 1,522,311 | 1,483,953 |
| Workers left | 2,073 | 2,167 |
| Friendly / enemy citizen combat deaths | 930 / 1,013 | 925 / 1,157 |
| Military units lost | 2,722 | 3,039 |
| Military units left | 881 | 935 |
| Opponent military units left | 796 | 486 |
| Military exchange at list price | +16,345 | −1,850 |
| Completed buildings lost / enemy lost, excluding barriers | 477 / 294 | 449 / 429 |
| Delivery lead after unit losses | +3,386 | +122,431 |
| Bronze / Dark / Middle / Renaissance | 16 / 15 / 9 / 1 | 16 / 16 / 10 / 5 |
| Wins / losses / timeouts | 3 / 0 / 13 | 3 / 0 / 13 |

Bronze timing matched throughout. On the 15 pairs
reaching Dark together, the pilot arrived sooner in
11, later in two and at the same time in two. The median
gain was 2.86 minutes. See [metal loads](results/classic_roll_mining_metals.csv),
[citizen deaths](results/classic_roll_mining_losses.csv)
and [comparisons by map](results/classic_roll_mining_spread.csv).

Average adjusted lead improved by 7,440 resources per
game across all draws, compared with 10,387 on the
ordinary draw. Six map means rose and two fell. A
whole-map bootstrap gave +1,720 to +15,374. Leaving out
one map at a time gave +3,840 to +8,851. The average
weakest lead per map rose by 8,764. The average maximum
citizen toll rose by 0.25. The map count is small and
both offsets belong to the same opening.

## What the soldiers bought

The [loss ledger](results/classic_roll_mining_casualties.csv)
shows 36,015 more military resources lost, including
22,925 more to towers, and 17,820 more losses for the
opponent. On 1548 alone the exchange worsened by 18,490.
Without that map the other seven netted +295. Check the
cost against [what was destroyed](results/classic_roll_mining_structures.csv).

On 1548 P1 with the ordinary draw the pilot had 93 troops
against the control's 199. It also had 43 more workers and
was an age ahead. The opponent's building removals rose
from 32 to 128. Of the 96 additional removals, three were
unattributed to the tested player, two were attributed
barriers, 48 were unfinished non-barriers and 43 were
completed non-barriers. Those 43 included 23 farms, eight
granaries, three town buildings and two towers. Counting
only the price of dead soldiers misses part of this trade.

## Reproduction

Start from the [screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlay functions. The [reader](../../tools/classic_ai/pilots/recovery/copper_mining.py)
reconciles each metal against the original deposit total.
The [script checks](../../tools/classic_ai/pilots/recovery/ore_tests.lua)
cover selection, timing and deferral at dispatch.

```bash
campaign_arm ore research all roll-ore
bank=$work/early_fresh
long=$work/early_fresh_long
out=$work/oreA
for n in {1545..1552}; do
    for off in 00 05; do
        for arm in home ore; do
            run_game "$bank" "rng$arm$off" "$n" "$((1+n%4/2))" 9000
        done
    done
done
python3 -I "$p/copper_panel.py" score "$bank" "$out" {1545..1552} --offsets 0 5 \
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
cmp "$work/oreA/games.csv" docs/Ai/results/classic_roll_mining_games.csv
cmp "$work/oreA/later.csv" docs/Ai/results/classic_roll_mining_later.csv
cmp "$work/oreA/spread.csv" docs/Ai/results/classic_roll_mining_spread.csv
cmp "$work/oreA/research.csv" docs/Ai/results/classic_roll_mining_research.csv
cmp "$work/oreA/rates.csv" docs/Ai/results/classic_roll_mining_rates.csv
cmp "$work/oreA/metals.csv" docs/Ai/results/classic_roll_mining_metals.csv
cmp "$work/oreA/casualties.csv" docs/Ai/results/classic_roll_mining_casualties.csv
cmp "$work/oreA/structures.csv" docs/Ai/results/classic_roll_mining_structures.csv
cmp "$work/oreA/losses.csv" docs/Ai/results/classic_roll_mining_losses.csv
```
