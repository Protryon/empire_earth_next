# What happens when workers finish a retreat?

**Keep the current partial evacuation.** A narrower rule cut
orders to turn back by 64% on these maps. More of the first
workers it affected died, and two later battles cost the
towns much of their workforce. Ordering fewer turns by itself
is a poor measure of a good retreat.

## Trial

Use the [registered test](CLASSIC_ROLL_DEVELOPMENT.md#when-a-withdrawal-changes-direction-twice).
We went back to three towns where the
[earlier rule](CLASSIC_RETREAT_FRESH.md) or the ordinary AI
had repeatedly changed withdrawal destinations. These are
selected cases. They tell us how the mechanism behaved when
tested under pressure. They give no estimate of how often
a player would see it.

* `home` uses the ordinary hospital player, including
  selective withdrawals under fire.
* `remember` skips another order to the same group destination
  when the worker is already moving there.
* [`course`](../../tools/classic_ai/pilots/recovery/roll-course.patch)
  allows repeated requests. In a sequence A, B, A it keeps a
  moving worker headed to B if the destinations are more
  than 12 tiles apart. It leaves the current victim free to
  turn and checks for danger at B. The group orders need to
  be less than twelve seconds apart.
* [`holdcourse`](../../tools/classic_ai/pilots/recovery/roll-holdcourse.patch)
  does both.

Use the shared Copper opening and the same offsets on every
policy. Follow orders from the first changed withdrawal in
each comparison, with the earlier destinations verified
against accepted commands. Stop measuring positions at a
common sample across policies and rolls on each map. Count
a chain A, B, B, A as one return. Another job interrupts
the chain.

## The first six pairs and the full twelve

On the [first six pairs](results/classic_roll_turn_sample_games.csv)
`course` reduced [returns](results/classic_roll_turn_sample_course.csv)
from 325 to 84. The town lost 57 versus 43 citizens in two
minutes, 114 versus 99 in the first ten and 209 versus 392
later. Of the 37 workers first allowed to continue, 23
versus 22 died within two minutes. We added the two
remaining offsets on each map because the orders changed.
The following numbers include the original six.

| From the first change under `course` | Ordinary | Stay on course |
| --- | ---: | ---: |
| Workers in the first groups affected | 64 | 64 |
| Of these, dead within 30 seconds | 18 | 22 |
| Of these, dead within two minutes | 24 | 27 |
| Of these, resources delivered within two minutes | 45 | 47 |
| Returns to an earlier destination | 391 | 142 |
| Workers turning, once per game | 233 | 109 |
| Deaths while moving after a return | 36 | 24 |
| Requests to go to the same destination | 1,252 | 2,098 |
| Town's total citizen deaths within two minutes | 69 | 52 |
| Within ten minutes | 151 | 146 |
| After ten minutes | 352 | 554 |

[Ten pairs changed](results/classic_roll_turn_all_workers.csv).
All 64 workers in the first affected groups had the earlier
destination in their order history. The
[order counts](results/classic_roll_turn_all_course.csv)
include later decisions. A worker who reaches a different
tile may receive completely different orders later. All
first groups have two minutes of follow-up. On 1546 P2
offset five we observed only 2.4 minutes after the first
change. Both policies have that same cutoff.

On 1546 P2 offset ten, [later deaths](results/classic_roll_turn_all_losses.csv)
rose from 65 to 155. In the worst two minutes after
the change there were 53 victims, 21 killed by Pilum.
On 1557 P2 offset five, late deaths rose from seven to
104. Persian Cavalry killed 21 of 26 in the worst two
minutes. Together the two games account for 187 of the
202 extra late deaths. The battles happened tens of
minutes after the first order. These counts locate the
risk without attributing each death to a turn.

## What one roll would have suggested

Ordinary draws on the three maps gave 313 citizen deaths
under `home` and 292 under `course`. The deposit lead
after losses improved by 5,594. Using all four rolls
reverses both results.

| Across 12 games each | Ordinary | Repeat check | Turn check | Both |
| --- | ---: | ---: | ---: | ---: |
| Citizen combat deaths | 1,153 | 1,241 | 1,350 | 1,490 |
| Workers | 1,326 | 1,227 | 1,205 | 1,044 |
| Soldiers | 300 | 335 | 340 | 224 |
| Soldiers lost | 2,184 | 2,339 | 2,212 | 2,331 |
| Military exchange | +33,555 | +36,240 | +56,820 | +47,775 |
| Bronze arrivals | 12 | 12 | 12 | 11 |
| Deposits | 1,055,253 | 1,003,433 | 1,023,296 | 954,264 |
| Enemy deposits | 1,376,337 | 1,394,925 | 1,389,418 | 1,455,104 |
| Deposit lead after losses | −325,604 | −404,277 | −362,427 | −520,165 |

In [the full games](results/classic_roll_turn_all_games.csv),
the turn check cost 81 more citizens on 1546 and 120 on
1557. It saved four on 1549. Adding repeat suppression
to that rule reduced the deposit lead after losses on
all three maps. The higher military exchange under the turn
check came with 121 fewer workers.

There was one defeat before 150 minutes, on 1546 P2
offset five with both rules. [All three extensions](results/classic_roll_turn_all_extensions.csv)
matched the entire earlier game. All four policies lost
there, at minute 204.2 for the ordinary player, 162.7
for the repeat check, 189.8 for the turn check and 146.3
for both. The other eleven pairs all remained unresolved
at 150 minutes.

## Reproduction

Start with the [screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlay functions. Keep both seats on the hospital
baseline from the protocol. Reuse any matching games from
[the previous test](CLASSIC_RETREAT_FRESH.md#reproduction).
Run this Bash block from the repository root.

```bash
campaign_arm remember militia all watchmove samemove roll-remember
for arm in course holdcourse; do
    campaign_arm "$arm" militia all watchmove samemove roll-remember "roll-$arm"
done
bank=$work/early_fresh
long=$work/early_fresh_long
for n in 1546 1549 1557; do
    seat=$((1 + n % 4 / 2))
    for off in 00 01 05 10; do
        for arm in home remember course holdcourse; do
            run_game "$bank" "rng$arm$off" "$n" "$seat" 9000
        done
    done
done
outcomes() {
    python3 -I "$p/copper_outcomes.py" "$long" \
        --pair "$bank" "$d/games.csv" home remember \
        --pair "$bank" "$d/games.csv" home course \
        --pair "$bank" "$d/games.csv" home holdcourse \
        --pair "$bank" "$d/games.csv" course holdcourse \
        --pair "$bank" "$d/games.csv" remember holdcourse "$@"
}
turns() {
    local label=$1 n seat i arm off name
    local d=$work/turn_$label
    shift
    python3 -I "$p/copper_retreats.py" "$bank" "$d" "$@" --arms remember course holdcourse
    outcomes --plan > "$d/plan"
    while read -r n seat i arm; do
        printf -v off '%02d' "$i"
        if [[ ! -s $long/rng$arm$off/$n/report.json ]]; then
            run_game "$long" "rng$arm$off" "$n" "$seat" 18000
        fi
    done < "$d/plan"
    outcomes > "$d/extensions.csv"
    python3 -I "$p/copper_casualties.py" "$d/losses.csv" "$d/games.csv" --orders --base home --roots "$bank"
    for arm in remember course holdcourse; do
        python3 -I "$p/copper_redirects.py" "$bank" "$d" "$d/$arm.csv" --change "$arm"
    done
    for name in games workers losses remember course holdcourse extensions; do
        cmp "$d/$name.csv" "docs/Ai/results/classic_roll_turn_${label}_$name.csv"
    done
}
turns sample 1546,5,10 1549,1,10 1557,5,10
turns all 1546 1549 1557
```
