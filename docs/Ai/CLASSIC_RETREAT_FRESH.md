# Repeated retreat orders on 16 fresh maps

**Keep the change experimental.** The first ten minutes
improved, even when counting workers who received no
orders. Over the whole game the [three handpicked maps](CLASSIC_RETREAT_ROLLS.md)
had suggested a saving of 490 citizens across 12 games.
On 64 fresh pairs the new policy lost eleven more. By
the shared cutoff it had 323 fewer soldiers in total.
Investigate reversals late in a raid.

## What repeated

Start with two Classic opponents in Prehistoric. The
[registered comparison](CLASSIC_ROLL_DEVELOPMENT.md#repeat-group-destinations-on-unselected-maps)
used maps 1545–1560 and four Copper offsets on one
alternating seat per map. Compare all eight games on
a map at their last common sample. In `remember` a worker
already moving to the same group destination skips a
new evacuation order. A worker's individual position in
a formation can differ from that destination.

* Commands changed in 48 of 64 pairs, on 14 maps.
  The other 16 reproduced every tick and gameplay
  event apart from the diagnostic notices.
* In the [first changed groups](results/classic_roll_retreat_fresh_workers.csv)
  all 266 workers left out of another move already had
  an accepted withdrawal to that exact tile within
  twelve seconds. In the next two minutes their deaths
  fell from 70 to 66, and their further selections fell
  from 290 to 124.
* [Town-wide combat deaths](results/classic_roll_retreat_fresh_losses.csv)
  fell from 93 to 85 in the first two minutes and from
  245 to 221 in the first ten. From then to the shared
  sample they rose from 1,639 to 1,674. These windows
  start at the first changed order on each affected roll.
  They exclude earlier losses and unchanged games.
* In the [full games](results/classic_roll_retreat_fresh_games.csv)
  each side of the comparison reached Bronze in 60 games.
  The [payment check](results/classic_roll_retreat_fresh_routes.csv)
  also found 60 purchases apiece. At 150 minutes the policy
  led 13 wins to 12. The [one unfinished control](results/classic_roll_retreat_fresh_extensions.csv)
  on 1559 P2 offset one matched 10,544 earlier checks and
  62,351 events, then won at 175.8 minutes. Both arms
  therefore had 13 victories, four defeats and 47 unresolved
  games after extending the one-sided timeout.

## Counting reversals fairly

When duplicate orders disappear, A, B, B, A becomes A, B, A.
The shorter sequence meets the original definition of a
turnback even though both histories asked for the same
changes in direction. The [new check](../../tools/classic_ai/pilots/recovery/copper_redirects.py)
also counts the last three **distinct consecutive destinations**
on both sides. A gap over twelve seconds between withdrawals
or a different job ends the chain. We count a return just once
when the new order changes the target. The worker's actual
path can differ from the requested route.

| Orders from the first change | Control | Remember |
| --- | ---: | ---: |
| Worker selections | 19,366 | 16,684 |
| Same destination | 5,697 | 86 |
| Different destination within twelve seconds | 3,203 | 4,350 |
| Back to A on three consecutive orders | 487 | 791 |
| Back to A after collapsing repeats | 606 | 795 |
| Of those, in the first ten minutes | 116 | 81 |
| Workers with a return, counted once per game | 403 | 493 |
| Killed while moving after a militia order | 1,189 | 1,257 |
| Of those, last distinct destinations A, B, A | 57 | 76 |

The change in counting explains some of the difference.
It still leaves **189 extra returns**. The late excess
is concentrated. On 1557 P2 offset ten there were 25
versus 242 returns, with one versus 20 deaths after a
return. That game lost 66 versus 122 citizens and held
32 versus nine soldiers at cutoff. On 1546 P2 offset
ten the control alone had 188 returns. Removing a repeated
order can change the next battle for everyone, including
the enemy. A later death after a turn cannot establish
that the order caused it.

## What ordinary randomness would have suggested

| Metric | Zero offset, 16 pairs | All offsets, 64 pairs |
| --- | ---: | ---: |
| Citizen combat deaths | 882 → 820 | 3,296 → 3,307 |
| Workers left | 2,104 → 2,133 | 8,544 → 8,471 |
| Army left | 953 → 849 | 2,861 → 2,538 |
| Military units lost | 2,926 → 2,974 | 11,629 → 12,195 |
| Military exchange | +15,255 → +3,125 | +18,800 → +22,235 |
| Deposits | 1,471,376 → 1,516,039 | 5,927,635 → 5,936,362 |
| Enemy deposits | 1,432,672 → 1,482,166 | 5,854,178 → 5,988,302 |
| Deposit lead after losses | +64,059 → +40,223 | +109,007 → −20,355 |

[Across maps](results/classic_roll_retreat_fresh_spread.csv)
the mean change in deaths was +0.17 per game. Resampling
whole maps gave a descriptive 95% interval from −6.0 to
+6.3. On eleven maps the sign depended on the offset.
The mean of each map's worst death toll improved from
73.1 to 71.8. The weakest army fell from 24.2 to 21.0.
The mean difference in deposits after losses was −2,021
per game, with an interval from −4,990 to +722. Removing
any one map kept that estimate negative. The weakest
score improved by 158.

## Reproduction

Use the [first screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the campaign overlays, with the same frozen
opponents and simulator. The following Bash commands
reuse 64 controls shared with the guards and Temple
comparisons and run 64 candidates and one extension.

```bash
campaign_arm remember militia all watchmove samemove roll-remember
bank=$work/early_fresh
d=$work/remFreshAll
for n in {1545..1560}; do
    seat=$((1 + n % 4 / 2))
    for off in 00 01 05 10; do
        for arm in home remember; do run_game "$bank" "rng$arm$off" "$n" "$seat" 9000; done
    done
done
python3 -I "$p/copper_retreats.py" "$bank" "$d" {1545..1560} --arms remember
outcomes() {
    python3 -I "$p/copper_outcomes.py" "$work/early_fresh_long" --pair "$bank" "$d/games.csv" home remember "$@"
}
outcomes --plan > "$d/plan"
while read -r n seat i arm; do
    printf -v off '%02d' "$i"
    run_game "$work/early_fresh_long" "rng$arm$off" "$n" "$seat" 18000
done < "$d/plan"
outcomes > "$d/extensions.csv"
python3 -I "$p/copper_casualties.py" "$d/losses.csv" "$d/games.csv" --orders --roots "$bank"
python3 -I "$p/copper_redirects.py" "$bank" "$d" "$d/routes.csv"
python3 -I "$p/copper_stability.py" home remember "$d/games.csv" > "$d/spread.csv"
for name in games workers losses routes spread extensions; do
    cmp "$d/$name.csv" "docs/Ai/results/classic_roll_retreat_fresh_$name.csv"
done
```
