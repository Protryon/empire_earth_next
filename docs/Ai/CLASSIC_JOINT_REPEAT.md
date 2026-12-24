# Does Hand Axe still help after adding mining?

**Leave the added Hand Axe rule out.** It sped up wood
gathering but added only 1,993 wood across 32 games
compared with earlier mining alone. Its incremental
lead was negative on both the mean and the median map.
The [first test](CLASSIC_JOINT_RESEARCH.md) had given it
a gain of 6,954 on average and 7,820 on the median map.
The [separate mining check](CLASSIC_ROLL_PROTOCOL.md#frozen-mining-check)
continues from both seats.

## Same maps, three policies

Run the [fresh repeat](CLASSIC_ROLL_DEVELOPMENT.md#repeat-hand-axe-with-mining-on-fresh-maps)
on 1657–1664 with one rotating seat per map. Classic
versus Classic, Low Continental from Prehistoric, random
civilizations, `7284b8dc55`. Play ordinary Classic, earlier
mining, and mining with early Hand Axe. All 12 games on
each map use that map's last common sample through minute
150. Each policy lost eight games and hit the time limit
in 24. No one-sided timeout required an extension.

| Change in delivery lead after unit losses | [Mining vs ordinary](results/classic_roll_timber_repeat_mining.csv) | [Both vs ordinary](results/classic_roll_timber_repeat_dual.csv) | [Both vs mining](results/classic_roll_timber_repeat_over_dual.csv) |
|---|---:|---:|---:|
| Ordinary draw alone | +15,744 | +24,853 | +9,109 |
| Mean across four draws | +9,195 | +7,553 | −1,642 |
| Median map | +10,626 | +5,590 | −1,750 |
| Median paired draw | +9,415 | +1,889 | 0 |
| Median changed draw | +14,390 | +5,373 | −5,118 |
| Positive / negative maps | 6 / 0 | 4 / 3 | 2 / 5 |
| Positive / negative draws | 21 / 3 | 18 / 8 | 5 / 15 |
| Change in each map's worst lead, averaged | +10,366 | +15,714 | +5,348 |
| Lowest mean after dropping one map | +7,797 | +5,323 | −3,878 |
| Highest mean after dropping one map | +10,508 | +8,790 | +646 |
| Mean at [zero surplus food value](CLASSIC_FOOD_SURPLUS.md) | +5,632 | +4,896 | −733 |
| Median map at zero surplus value | +4,553 | +5,001 | −193 |

The [increment over mining](results/classic_roll_timber_repeat_over_influence.csv)
changed sign within four maps. Dropping 1658 would
make the mean positive, but would still leave four
negative maps and two positive. The improvement in the
worst roll deserves separate attention. It compares
each policy's minimum independently on each map. Those
minima can occur on different draws. For actual matched
draws, 15 of the 20 changes lost ground.

## What the towns bought and delivered

These are totals across 32 games per policy. Use
[matched receipts](results/classic_roll_timber_repeat_supplies.csv)
including bonuses, [gross spending](results/classic_roll_timber_repeat_payments.csv)
and [losses and remaining forces](results/classic_roll_timber_repeat_games.csv).
A positive military exchange favors the player being
tested. Count each building only on completion for
the [building loss comparison](results/classic_roll_timber_repeat_structures.csv),
excluding barriers.

| Measure | Ordinary | Mining | Both |
|---|---:|---:|---:|
| Food delivered | 1,199,709 | 1,268,517 | 1,251,894 |
| Wood delivered | 875,298 | 896,527 | 898,520 |
| Stone delivered | 224,747 | 230,600 | 224,492 |
| Gold delivered | 318,566 | 381,412 | 384,883 |
| Iron delivered | 343,446 | 403,307 | 401,805 |
| All deliveries | 2,961,766 | 3,180,363 | 3,161,594 |
| Enemy deliveries | 3,118,495 | 3,020,488 | 3,052,209 |
| Spent on soldiers | 596,665 | 733,270 | 731,118 |
| Spent on ages | 665,024 | 733,796 | 750,824 |
| Spent on technology | 17,550 | 41,175 | 42,300 |
| Citizens lost | 1,608 | 1,509 | 1,641 |
| Enemy citizens killed | 1,058 | 1,523 | 1,599 |
| Workers remaining | 3,640 | 3,802 | 3,773 |
| Soldiers remaining | 1,175 | 2,109 | 1,883 |
| Enemy soldiers remaining | 1,668 | 1,416 | 1,273 |
| Total strength | 8,604,732 | 21,972,277 | 23,566,424 |
| Military exchange | +39,845 | −13,025 | −16,970 |
| Completed buildings lost | 617 | 530 | 524 |
| Enemy completed buildings lost | 442 | 571 | 678 |
| Games reaching Bronze / Dark | 24 / 24 | 24 / 24 | 24 / 24 |
| Games reaching Middle / Renaissance | 22 / 9 | 24 / 13 | 24 / 16 |

The extra Hand Axe rule cost 132 more citizens than
mining alone. The [food split](results/classic_roll_timber_repeat_food_summary.csv)
places 118 extra deaths in strong food and 14 outside.
Even giving surplus food no value, the combined rule
lost ground on its average and median map. Its larger
strength and three extra Renaissance arrivals are real
benefits. Among the 11 pairs reaching Renaissance both
ways, however, the median arrival with both was half
a minute later. Bronze was unchanged on the median
of 24. Dark was one minute earlier on average.

[Raids](results/classic_roll_timber_repeat_sorties.csv)
with both upgrades killed 465 citizens including 110
current or recent miners, versus 500 and 102 with
mining. Larger town attacks killed 137 and 63 respectively.
Both sets left more troops than the ordinary AI,
at a cost in military exchange. On these maps the mining
rule earned its lead through deliveries and damage to the
other economy.

## The upgrades themselves

The [single mining rule](results/classic_roll_timber_repeat_singlemine_research.csv)
paid all 95 special requests. With both rules, the
AI paid all [96 mining requests](results/classic_roll_timber_repeat_metal_research.csv)
and all [20 Hand Axe requests](results/classic_roll_timber_repeat_timber_research.csv).
Both requests occurred on 18 of the same draws.
Including ordinary purchases, Hand Axe was paid in
23 games with both rules and seven with mining only.
Median payment times among those buyers were 59.88
and 93.61 minutes. Those are different groups.

The first full ten minutes starting two minutes after
trial payment give the following medians. Require workers
assigned and comparable trips with full loads at the same
store in both games. Use carried units before bonuses.

| Rate compared with ordinary play | Pairs | Carried per assigned minute | Seconds between loads |
|---|---:|---:|---:|
| [Wood with both](results/classic_roll_timber_repeat_timber_rates.csv) | 22 | 6.47 → 7.57 | 120.8 → 104.1 |
| [Gold with mining](results/classic_roll_timber_repeat_singlemine_rates.csv) | 24 | 5.91 → 6.92 | 149.8 → 127.3 |
| Iron with mining | 24 | 5.84 → 6.83 | 149.8 → 127.3 |
| [Gold with both](results/classic_roll_timber_repeat_metal_rates.csv) | 24 | 5.87 → 6.83 | 149.8 → 127.3 |
| Iron with both | 24 | 5.80 → 7.02 | 149.8 → 127.3 |

Among [half-minute samples with 16 or more cutters](results/classic_roll_timber_repeat_wood.csv),
wood below 100 occurred 687 times in 4,767 samples with
mining and 635 times in 4,759 with both. In Copper alone
the counts were 486 of 1,359 and 467 of 1,356. This is a
modest decrease despite the faster trips.

One special purchase repeated the [wood reserve failure](CLASSIC_RESEARCH_PAYMENT.md).
On 1663 P2 at ten extra draws, the AI ordered a barracks
at 4,701.077 seconds. It had 117 wood left. Hardened Chisel
went through on the same step, leaving 17. The other low
balances followed ordinary purchases. Preserve the original
policy for this comparison and the mirrored mining trial.

## Reproduction

Use the [pinned setup](CLASSIC_MINING_REPLAY.md#reproduction)
through `game` and the [guided executable](CLASSIC_GUIDED_BUILDS.md).
The second scoring pass changes the reference only. Verify
no continuation is needed before comparing the tables.

```bash
make_arm() {
    local name=$1
    shift
    local off path patch file
    for off in 00 01 05 10; do
        path="$work/arms/rng$name$off"
        mkdir -p "$path/classic_lua"
        cp "$work/arms/rnghome$off/main.lua" "$path/classic_lua/"
        for patch in "$@"; do
            while read -r file; do
                if [[ ! -f $path/$file ]]; then
                    mkdir -p "$path/$(dirname "$file")"
                    cp "$work/classic/${file#classic_lua/}" "$path/$file"
                fi
            done < <(awk '/^--- a\/classic_lua\// {print substr($2,3)}' "$p/$patch.patch")
            (cd "$path" && git apply --no-index --whitespace=error "$p/$patch.patch")
        done
        for file in "$path/classic_lua/"*; do mv "$file" "$path/"; done
        rmdir "$path/classic_lua"
    done
}
make_arm dual roll-mining roll-mining-axe
for n in {1657..1664}; do
    for tag in home mining dual; do
        for off in 00 01 05 10; do
            game "$work/polish" "rng$tag$off" "$n" "$((1 + n % 4 / 2))" 9000
        done
    done
done



bank="$work/polish"
out="$work/freshThree"
arms=(--arm home --arm mining:research --arm dual:research)
python3 -I "$p/copper_panel.py" score "$bank" "$out" {1657..1664} --offsets 0 1 5 10 "${arms[@]}" --versus home
pairs=()
for arm in mining dual;do
 pairs+=(--pair "$bank" "$out/games.csv" home "$arm")
done
pairs+=(--pair "$bank" "$out/games.csv" mining dual)
python3 -I "$p/copper_outcomes.py" "${bank}_long" "${pairs[@]}" >"$out/extensions.csv"
test ! -s "$out/extensions.csv"
python3 -I "$p/copper_influence.py" "$out" --games "$out/games.csv" --trial mining --trial dual
for tag in metal timber singlemine;do
   mkdir -p "$out/$tag"
   arm=dual
   flags=()
   if [[ $tag == singlemine ]];then arm=mining;fi
   if [[ $tag == timber ]];then flags=(--wood);fi
   awk -F, -v a="$arm" 'NR==1 || $3=="home" || $3==a' "$out/games.csv" > "$out/$tag/games.csv"
   python3 -I "$p/copper_mining.py" "$bank" "$out/$tag" --trial "$arm" "${flags[@]}"
done
python3 -I "$p/copper_panel.py" score "$bank" "$out/over" {1657..1664} --offsets 0 1 5 10 "${arms[@]}" --versus mining
python3 -I "$p/copper_influence.py" "$out/over" --base mining --games "$out/over/games.csv" --trial dual
python3 -I "$p/copper_supplies.py" "$bank" "$out" --payments --crews
python3 -I "$p/copper_sorties.py" "$bank" "$out"
wc -l "$out"/*/research.csv
for k in mining dual;do
 python3 -I "$p/copper_stability.py" home "$k" "$out/games.csv" > "$out/$k.csv"
done
python3 -I "$p/copper_stability.py" mining dual "$out/over/games.csv" > "$out/over/dual.csv"
python3 -I "$p/copper_food_losses.py" "$out/food" --study joint "$bank" "$out/games.csv" home -
python3 -I "$p/copper_battle_losses.py" "$bank" "$out" home mining dual
python3 -I "$p/copper_structures.py" "$bank" "$out/games.csv" "$out/structures.csv" --completed --both

python3 -I "$p/copper_surplus.py" "$out/value" --study standard "$bank" "$out/games.csv" home - \
    --study mining "$bank" "$out/games.csv" mining -
mkdir -p "$out/cover"
awk -F, 'NR==1 || $3=="home" || $3=="dual"' "$out/games.csv" > "$out/cover/games.csv"
python3 -I "$p/copper_casualties.py" "$out/cover/losses.csv" "$out/cover/games.csv" --base home --roots "$bank"
python3 -I "$p/copper_loss_places.py" "$bank" "$out/cover"
python3 -I "$p/copper_escape_losses.py" "$bank" "$out/cover"
cmp "$work/freshThree/games.csv" docs/Ai/results/classic_roll_timber_repeat_games.csv
cmp "$work/freshThree/influence.csv" docs/Ai/results/classic_roll_timber_repeat_influence.csv
cmp "$work/freshThree/over/influence.csv" docs/Ai/results/classic_roll_timber_repeat_over_influence.csv
cmp "$work/freshThree/supplies.csv" docs/Ai/results/classic_roll_timber_repeat_supplies.csv
cmp "$work/freshThree/payments.csv" docs/Ai/results/classic_roll_timber_repeat_payments.csv
cmp "$work/freshThree/wood.csv" docs/Ai/results/classic_roll_timber_repeat_wood.csv
cmp "$work/freshThree/sorties.csv" docs/Ai/results/classic_roll_timber_repeat_sorties.csv
cmp "$work/freshThree/structures.csv" docs/Ai/results/classic_roll_timber_repeat_structures.csv
cmp "$work/freshThree/value/pairs.csv" docs/Ai/results/classic_roll_timber_repeat_value_pairs.csv
cmp "$work/freshThree/value/results.csv" docs/Ai/results/classic_roll_timber_repeat_value_results.csv
cmp "$work/freshThree/metal/research.csv" docs/Ai/results/classic_roll_timber_repeat_metal_research.csv
cmp "$work/freshThree/timber/research.csv" docs/Ai/results/classic_roll_timber_repeat_timber_research.csv
cmp "$work/freshThree/metal/rates.csv" docs/Ai/results/classic_roll_timber_repeat_metal_rates.csv
cmp "$work/freshThree/timber/rates.csv" docs/Ai/results/classic_roll_timber_repeat_timber_rates.csv
cmp "$work/freshThree/singlemine/research.csv" docs/Ai/results/classic_roll_timber_repeat_singlemine_research.csv
cmp "$work/freshThree/singlemine/rates.csv" docs/Ai/results/classic_roll_timber_repeat_singlemine_rates.csv
cmp "$work/freshThree/food/summary.csv" docs/Ai/results/classic_roll_timber_repeat_food_summary.csv
cmp "$work/freshThree/food/food.csv" docs/Ai/results/classic_roll_timber_repeat_food_food.csv
cmp "$work/freshThree/dual.csv" docs/Ai/results/classic_roll_timber_repeat_dual.csv
cmp "$work/freshThree/mining.csv" docs/Ai/results/classic_roll_timber_repeat_mining.csv
cmp "$work/freshThree/over/dual.csv" docs/Ai/results/classic_roll_timber_repeat_over_dual.csv
cmp "$work/freshThree/metal/metals.csv" docs/Ai/results/classic_roll_timber_repeat_metal_metals.csv
cmp "$work/freshThree/timber/timber.csv" docs/Ai/results/classic_roll_timber_repeat_timber_timber.csv
cmp "$work/freshThree/cover/losses.csv" docs/Ai/results/classic_roll_timber_repeat_cover_losses.csv
cmp "$work/freshThree/cover/places.csv" docs/Ai/results/classic_roll_timber_repeat_cover_places.csv
cmp "$work/freshThree/cover/escapes.csv" docs/Ai/results/classic_roll_timber_repeat_cover_escapes.csv
cmp "$work/freshThree/singlemine/metals.csv" docs/Ai/results/classic_roll_timber_repeat_singlemine_metals.csv
```
