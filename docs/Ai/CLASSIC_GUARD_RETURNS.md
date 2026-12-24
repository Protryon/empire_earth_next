# When a guard repeats its move after a fight

**Keep the existing return behavior.** Three defender changes
and one narrower check all reduced repeated moves. The change
that removed almost all repeats cost 342 more citizen deaths
across twelve games. Even suppressing only identical orders
to soldiers still walking cost 93 more.

## What the orders told us

[Six observer replays](results/classic_roll_march_observers.csv)
recorded the origin of each waypoint request. They matched the
corresponding games after excluding the extra prints. Of 3,558
rapid repeats, 3,556 came from army or pool defenders marked as
fighting. The observations cover both ordinary and extra training
from the [tower study](CLASSIC_TOWER_LOSSES.md), including time
before Copper. They explain which code issued these orders.

Count a rapid repeat when the same selection of three or more
units gets another accepted move to exactly the same waypoint
within 1.6 seconds. Match the logged selection hash, first unit
and count. The [separate guard repair](CLASSIC_GUARD_POSTS.md)
handles invalid destinations. Refused requests never enter these
counts.

When an engagement ends away from the post, a land defender can
keep the fighting state. This resets its waypoint timer on each
step. The [first three tests](CLASSIC_ROLL_DEVELOPMENT.md#why-are-land-defenders-repeating-their-orders)
change the state to moving. Ordinary movement skips nearby
waypoints for ten seconds. We also tested a
[narrower check](CLASSIC_ROLL_DEVELOPMENT.md#can-we-leave-a-walking-guard-alone).

* `march` resets the state for army and pool defenders.
* `poolstep` changes only the pool.
* `backpost` adds an army rule to `march`. Defer a new task
  after combat until the guard has returned to its post.
* `stride` keeps the original state. For 2.1 seconds after
  an accepted return order, skip an identical order to the same
  members while they are still moving. Allow the order if
  movement stops, the destination changes or fighting resumes.

## The common clock

Use the original hospital Classic in both seats. Keep every
change out until Copper. Start in Prehistoric on 1546, 1548,
1549 and 1551 with offsets 0, 5 and 10. Three of the maps
were selected for military losses. These [60 games](results/classic_roll_march_games.csv)
all reached the 150-minute limit. No extension was required.

| Total per 12 games | Original | March | Pool only | Wait for post | Still walking |
| --- | ---: | ---: | ---: | ---: | ---: |
| [Accepted orders since Copper](results/classic_roll_march_orders.csv) | 73,905 | 69,343 | 72,058 | 68,220 | 76,301 |
| Moves for three or more | 8,886 | 4,520 | 6,207 | 4,251 | 5,980 |
| Rapid repeats | 4,059 | 1 | 2,573 | 4 | 1,458 |
| Unit orders in those repeats | 32,133 | 4 | 20,016 | 34 | 13,513 |
| Defender samples marked arrived | 3,896 | 3,471 | 3,527 | 3,560 | 3,679 |
| All defender samples | 6,091 | 5,491 | 5,826 | 5,773 | 5,942 |
| Workers | 1,345 | 1,332 | 1,176 | 1,278 | 1,277 |
| Army | 533 | 315 | 245 | 295 | 308 |
| Own citizen combat deaths | 1,013 | 1,355 | 1,311 | 1,419 | 1,106 |
| Enemy citizen combat deaths | 527 | 334 | 298 | 350 | 478 |
| Military losses | 2,382 | 2,272 | 2,610 | 2,328 | 2,609 |
| Military exchange | +7,345 | +18,685 | −1,255 | +15,435 | +15,025 |
| Deposits | 1,168,270 | 1,104,154 | 1,117,727 | 1,101,302 | 1,139,162 |
| Enemy deposits | 1,305,404 | 1,332,081 | 1,341,271 | 1,328,095 | 1,339,354 |
| Deposit lead after losses | −153,764 | −258,267 | −277,249 | −264,533 | −216,842 |
| Bronze arrivals | 12 | 12 | 11 | 12 | 12 |

Group samples describe status about every 30 seconds. A group
staying on post can appear repeatedly. A short return between
samples can go unseen. The sample counts depend on the number
of surviving groups.

In the [first ten minutes](results/classic_roll_march_exposure.csv)
after each policy first changed an order, citizen deaths were
51 → 52 for both versions of the full state change, 46 → 36
for the pool alone and 56 → 42 for `stride`. The beginning of
the window depends on the policy, so each comparison uses its
own baseline. The initial gains disappeared later.

Every change increased [military losses close to town](results/classic_roll_march_casualties.csv)
in resources. The increases were 2,460, 8,310, 1,680 and 3,725
respectively. The exchange improved for three versions while
every army shrank. On 1546, changing the army and pool together
cost 180 more citizens. On 1548 the same change saved eleven
but left 80 fewer troops. These are reasons to examine the
timing of the next response. We cannot attribute the entire
difference in later battles to one suppressed move.

## Reproduction

Use the [screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlay functions. The first twelve runs recover
the three pairs with and without observers. The four-map
comparison uses its own ordinary controls.

```bash
campaign_arm measured units all roll-recruit roll-measured
campaign_arm watchhome army all roll-watcharmy
for off in 00 01 05 10; do
    out="$scripts/rngwatchhome$off"
    tmp=$(mktemp -d)
    mkdir -p "$tmp/classic_lua/lib"
    cp "$base/lib/groups.lua" "$tmp/classic_lua/lib/"
    (cd "$tmp" && git apply --no-index --whitespace=error "$p/roll-watchgroups.patch")
    mv "$tmp/classic_lua/lib" "$out/"
    rmdir "$tmp/classic_lua" "$tmp"
    cp -R "$out" "$scripts/rngwatchpaid$off"
    cp "$scripts/rngmeasured$off/units.lua" "$scripts/rngwatchpaid$off/"
done
for pair in 1548:10 1551:05 1549:00; do
    n=${pair%:*}
    off=${pair#*:}
    for arm in home measured watchhome watchpaid; do
        run_game "$work/tracking" "rng$arm$off" "$n" "$((1 + n%4/2))" 9000
    done
done
python3 -I "$p/copper_returns.py" "$work/tracking" "$work/repeated.csv" --cases 1548:10 1551:5 1549:0
group_arm() {
    local rule=$1 name=$2 tmp dir off
    tmp=$(mktemp -d)
    mkdir -p "$tmp/classic_lua/lib"
    cp "$base/lib/groups.lua" "$tmp/classic_lua/lib/"
    (cd "$tmp" && git apply --no-index --whitespace=error "$p/roll-$name.patch")
    for off in 00 01 05 10; do
        dir="$scripts/rng$rule$off"
        mkdir -p "$dir/lib"
        cp "$scripts/rnghome$off/main.lua" "$dir/"
        cp "$tmp/classic_lua/lib/groups.lua" "$dir/lib/"
    done
    unlink "$tmp/classic_lua/lib/groups.lua"
    rmdir "$tmp/classic_lua/lib" "$tmp/classic_lua" "$tmp"
}
campaign_arm backpost army all roll-backpost
group_arm march march
group_arm poolstep poolstep
group_arm backpost march
group_arm stride stride
for n in 1546 1548 1549 1551; do
    for off in 00 05 10; do
        for arm in home march poolstep backpost stride; do
            run_game "$work/early_fresh" "rng$arm$off" "$n" "$((1+n%4/2))" 9000
        done
    done
done
bank=$work/early_fresh
out=$work/marchFull
python3 -I "$p/copper_panel.py" score "$bank" "$out" 1546 1548 1549 1551 \
    --offsets 0 5 10 --arm home --arm march:lib/groups --arm poolstep:lib/groups \
    --arm backpost:army,lib/groups --arm stride:lib/groups --versus home
pairs=()
for arm in march poolstep backpost stride; do
    pairs+=(--pair "$bank" "$out/games.csv" home "$arm")
done
python3 -I "$p/copper_outcomes.py" "$work/early_fresh_long" "${pairs[@]}" --plan > "$out/plan"
test ! -s "$out/plan"
python3 -I "$p/copper_returns.py" "$bank" "$out/moves.csv" --games "$out/games.csv"
python3 -I "$p/copper_defenders.py" "$bank" "$out" home march poolstep backpost stride
python3 -I "$p/copper_battle_losses.py" "$bank" "$out" home march poolstep backpost stride
cmp "$work/repeated.csv" docs/Ai/results/classic_roll_march_observers.csv
cmp "$work/marchFull/games.csv" docs/Ai/results/classic_roll_march_games.csv
cmp "$work/marchFull/moves.csv" docs/Ai/results/classic_roll_march_orders.csv
cmp "$work/marchFull/exposure.csv" docs/Ai/results/classic_roll_march_exposure.csv
cmp "$work/marchFull/casualties.csv" docs/Ai/results/classic_roll_march_casualties.csv
```
