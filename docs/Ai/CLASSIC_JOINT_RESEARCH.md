# Does Hand Axe complement earlier mining?

**Repeat the pair of upgrades on fresh maps.** On these
eight maps the combination raised the average lead over
mining alone by 6,954 and the median map by 7,820. The
median paired draw tied. The combination delivered more
wood without sacrificing metals. The extra defeats by minute 150
came on draws where ordinary play lost soon afterwards.

## Four policies on one clock

Use the [planned test](CLASSIC_ROLL_DEVELOPMENT.md#does-mining-complement-an-early-hand-axe)
on Low Continental, Classic against Classic, random
civilizations, Prehistoric start. The tested player on
1641–1648 gets zero, one, five or ten extra draws upon
reaching Copper. Use one rotating seat on each map.
Take the last sample shared by all 16 games on a map up
to minute 150. Each column below has 32 games.

* Ordinary research (`home`) remains available in every trial.
* [Mining](../../tools/classic_ai/pilots/recovery/roll-mining.patch)
  adds a check from Bronze for a metal with at least
  eight assigned miners. Leave five minutes between
  requests.
* [Hand Axe](../../tools/classic_ai/pilots/recovery/roll-axe.patch)
  adds a check in Copper with at least 16 woodcutters.
* [Both](../../tools/classic_ai/pilots/recovery/roll-mining-axe.patch)
  adds the axe to the mining patch. Both requests
  occurred in the first eight comparisons, so the
  trial continued to the full development set.

| [Total through the common cutoff](results/classic_roll_axe_mining_games.csv) | Ordinary | Mining | Axe | Both |
| --- | ---: | ---: | ---: | ---: |
| Own deliveries | 2,783,885 | 2,858,309 | 2,904,624 | 2,999,511 |
| Wood | 949,621 | 911,386 | 1,041,044 | 1,027,291 |
| Gold | 278,517 | 313,912 | 288,196 | 325,619 |
| Iron | 298,711 | 332,017 | 298,557 | 342,071 |
| Enemy deliveries | 3,336,688 | 3,319,045 | 3,342,945 | 3,266,964 |
| Own citizens killed | 2,562 | 2,786 | 2,611 | 2,626 |
| Enemy citizens killed | 1,030 | 1,206 | 1,060 | 1,279 |
| Own workers left | 2,722 | 2,760 | 2,835 | 2,915 |
| Own troops left | 920 | 1,110 | 850 | 1,023 |
| Military exchange | +35,580 | +22,770 | +40,435 | +28,930 |
| Bronze / Dark reached | 22 / 22 | 22 / 21 | 24 / 23 | 24 / 23 |
| Middle / Renaissance reached | 16 / 4 | 18 / 7 | 15 / 3 | 20 / 9 |

Subtract unit replacement charges from credited deliveries
for each side, then compare the two sides. A positive
change means the tested player improved its relative
position. It still trailed overall. The map median takes
one average per map. Every draw counts, including ties.

| [Change in lead](results/classic_roll_axe_mining_value_results.csv) | Mean | Median map | Median pair | Positive / negative maps | Positive / negative pairs |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mining over ordinary | +2,403 | +1,509 | 0 | 4 / 3 | 11 / 11 |
| Axe over ordinary | +3,888 | +3,553 | 0 | 6 / 1 | 13 / 13 |
| Both over ordinary | +9,357 | +10,128 | +1,445 | 6 / 1 | 17 / 11 |
| Both over mining | +6,954 | +7,820 | 0 | 5 / 2 | 15 / 11 |

Dropping any one map leaves the [average over mining](results/classic_roll_axe_mining_over_influence.csv)
between +4,700 and +9,174. Setting [surplus food](CLASSIC_FOOD_SURPLUS.md)
to zero in deliveries and unit costs on both sides
leaves +7,194 on average and +7,282 on the median map
over mining, or +8,250 and +8,067 over ordinary play.
The earlier [axe trial](CLASSIC_HAND_AXE_FULL.md) on
different games lost ground to the other economy.
This panel alone cannot establish a general gain.

## Which purchases paid off?

Both requests occurred in the same game on 22 draws.
Of the [84 special mining purchases](results/classic_roll_axe_mining_metal_research.csv)
with both rules, 76 were requested below 200 gold.
The standard manager made one more mining purchase.
All [26 Hand Axe requests](results/classic_roll_axe_mining_timber_research.csv)
were paid, one after 5.64 minutes. The median payment
came at minute 56.71, compared with 68.48 in the six
ordinary games with a purchase. Those groups differ.

Compare the same ten minutes beginning two minutes after
the first trial payment for each material. Require full
windows, assigned workers and consecutive full loads to
the same store on both sides. Compare medians of the
per-game measurements. These use carried quantity before
bonuses. Assignment can change even before mining is paid
because of the axe.

| Ordinary → both | Paired windows | Carried per assigned minute | Seconds between full loads |
| --- | ---: | ---: | ---: |
| [Wood](results/classic_roll_axe_mining_timber_rates.csv) | 26 | 6.53 → 7.36 | 119.6 → 103.5 |
| [Gold](results/classic_roll_axe_mining_metal_rates.csv) | 23 | 5.60 → 6.69 | 149.8 → 127.3 |
| [Iron](results/classic_roll_axe_mining_metal_rates.csv) | 24 | 5.93 → 6.81 | 149.8 → 127.3 |

Among [Copper reports](results/classic_roll_axe_mining_wood.csv)
with at least 15 citizens and 16 cutters, wood was below
100 in 406 / 2,109 with mining and 393 / 1,933 with both.
That share rose from 19.3% to 20.3% despite higher
[total receipts](results/classic_roll_axe_mining_supplies.csv).
Through all later ages combined with Copper the shares
were 483 / 5,136 and 422 / 5,124. These reports measure
time in the condition. Adjacent reports are correlated.

Both rules try to leave 150 food and 100 wood at selection
and payment. The order log shows a defect. In 1643 P2
with zero extra draws the [mining-only request](results/classic_roll_axe_mining_singlemine_research.csv)
saw 340 wood. An archery range took the balance to 115
in the payment turn. Research left 15. In 1645 P1 with
one extra draw a training order took 224 wood to 164,
then research left 64 with either mining policy. The
price check still saw the opening stock for the turn.
Keep these observations in the frozen comparison and
test an updated balance separately.

## Who paid for the extra progress?

[Gross payments](results/classic_roll_axe_mining_payments.csv)
for soldiers fell by 20,590 relative to mining alone.
Age spending rose by 47,124. Check every spending report
from opening through the last identical payment interval
for all draws and policies on a map. The last report
can trail the economic cutoff by up to 27.189 seconds
here. More games reached later epochs. In the 22 pairs
where both reached Bronze, the combined policy arrived
0.9 minutes later on average, with zero median change.

[Raiding parties](results/classic_roll_axe_mining_sorties.csv)
with both rules killed 377 citizens versus 299 with
mining, including 80 versus 76 working or recently
working metal. The raiders lost more military value
than they killed, 59,065 versus 56,865. Across the whole
army military exchange improved by 6,160 over mining,
but fell by 6,650 against ordinary play. The combination
lost [1,050 completed non-barrier buildings](results/classic_roll_axe_mining_structures.csv)
and destroyed 476 compared with 1,185 and 424 for mining.

## What did the extra citizen deaths mean?

Relative to ordinary research, the combination lost
64 more citizens but finished with 193 more workers
and 103 more troops. Using [each game's food conditions](results/classic_roll_axe_mining_food_summary.csv),
50 fewer died during a surplus and 114 more outside it.
The second number is sensitive to the map and to what
we call a shortage.

* On 1641 alone there were 160 extra deaths outside
  surplus. On the seven other maps combined there were
  46 fewer. Draws one and ten on 1641 added 122 and 105.
  Draw five saved 104.
* Of the 114 net extra deaths outside surplus, 51 came
  with enough income for 15 citizens per five minutes
  but fewer than eight plots staffed. The other 63 came
  below that income. In [all 1,646 trial deaths](results/classic_roll_axe_mining_cover_escapes.csv)
  after the first changed order the last sample had
  food for at least five replacement citizens. The
  same held for 1,581 of 1,582 control deaths. A reserve
  for five need not cover a mass loss.
* On 1641, counting both food states, movement deaths
  rose by 126. Deaths while moving with a withdrawal
  as the last accepted order rose by 119. Just two
  extra moving workers had a gather, repair or build
  order immediately after a withdrawal within 12 seconds.
  There were 80 extra deaths after a change of retreat
  destination within 12 seconds. This points to the
  evacuation itself or the defense around it. It does
  not establish that changing destinations caused deaths.
* Across maps, [the first ten minutes](results/classic_roll_axe_mining_cover_places.csv)
  had 60 deaths in the control and 93 in the trial,
  including 26 and 55 during surplus. Later, deaths
  outside surplus rose by 110 and deaths during surplus
  fell by 79. The observations start with the first
  changed order in each of the 28 affected pairs.
  The [order analysis](../../tools/classic_ai/pilots/recovery/copper_escape_losses.py)
  uses the last accepted order strictly before death
  and income and reserve from the last prior sample.
  The tables give death counts, without claiming a
  probability of surviving a withdrawal.

## Did the early wins hold up?

At 150 minutes ordinary play had one win and four
losses. Mining had one and five. Both upgrades had
three and seven. Extend only games facing a decided
result for each policy versus ordinary play and for
both versus mining. The [16 longer runs](results/classic_roll_axe_mining_extensions.csv)
repeated 168,704 checksums and 1,305,951 events through
the shorter limit. Each of these extended comparisons then agreed
except 1648 P1 with five extra draws. Ordinary play
lost at minute 156, mining lost by minute 150 and
the combined trial was still playing with 84 workers
and 27 troops at minute 300 against 169 and 105.
Games still running on both sides at minute 150 were
left alone. This does not establish a higher win rate.

Run the [fresh test](CLASSIC_ROLL_DEVELOPMENT.md#repeat-hand-axe-with-mining-on-fresh-maps)
against mining before considering a larger comparison.

## Reproduction

Use the [pinned setup](CLASSIC_MINING_REPLAY.md#reproduction)
through the definition of `game` with the [guided build](CLASSIC_GUIDED_BUILDS.md)
of `7284b8dc55` in a fresh directory.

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
make_arm axe roll-axe
make_arm dual roll-mining roll-mining-axe
for n in {1641..1648}; do
    for tag in home mining axe dual; do
        for off in 00 01 05 10; do
            game "$work/woodpair" "rng$tag$off" "$n" "$((1 + n % 4 / 2))" 9000
        done
    done
done
game "$work/woodpair_long" rngmining01 1644 1 18000
game "$work/woodpair_long" rnghome10 1644 1 18000
game "$work/woodpair_long" rnghome05 1648 1 18000
game "$work/woodpair_long" rngaxe01 1644 1 18000
game "$work/woodpair_long" rnghome00 1646 2 18000
game "$work/woodpair_long" rnghome01 1646 2 18000
game "$work/woodpair_long" rnghome01 1648 1 18000
game "$work/woodpair_long" rnghome00 1644 1 18000
game "$work/woodpair_long" rngdual01 1644 1 18000
game "$work/woodpair_long" rnghome05 1644 1 18000
game "$work/woodpair_long" rngmining00 1644 1 18000
game "$work/woodpair_long" rngmining05 1644 1 18000
game "$work/woodpair_long" rngmining00 1646 2 18000
game "$work/woodpair_long" rngmining01 1646 2 18000
game "$work/woodpair_long" rngmining01 1648 1 18000
game "$work/woodpair_long" rngdual05 1648 1 18000


bank="$work/woodpair"
out="$work/jointMain"
arms=(--arm home --arm mining:research --arm axe:research --arm dual:research)
python3 -I "$p/copper_panel.py" score "$bank" "$out" {1641..1648} --offsets 0 1 5 10 "${arms[@]}" --versus home
pairs=()
for arm in mining axe dual;do
 pairs+=(--pair "$bank" "$out/games.csv" home "$arm")
done
pairs+=(--pair "$bank" "$out/games.csv" mining dual)
python3 -I "$p/copper_outcomes.py" "${bank}_long" "${pairs[@]}" >"$out/extensions.csv"
python3 -I "$p/copper_influence.py" "$out" --games "$out/games.csv" --trial axe --trial mining --trial dual
for tag in metal timber singlemine singleaxe;do
   mkdir -p "$out/$tag"
   arm=dual
   flags=()
   if [[ $tag == singlemine ]];then arm=mining;fi
   if [[ $tag == singleaxe ]];then arm=axe;fi
   if [[ $tag == timber || $tag == singleaxe ]];then flags=(--wood);fi
   awk -F, -v a="$arm" 'NR==1 || $3=="home" || $3==a' "$out/games.csv" > "$out/$tag/games.csv"
   python3 -I "$p/copper_mining.py" "$bank" "$out/$tag" --trial "$arm" "${flags[@]}"
done
python3 -I "$p/copper_panel.py" score "$bank" "$out/over" {1641..1648} --offsets 0 1 5 10 "${arms[@]}" --versus mining
python3 -I "$p/copper_influence.py" "$out/over" --base mining --games "$out/over/games.csv" --trial dual
python3 -I "$p/copper_supplies.py" "$bank" "$out" --payments --crews
python3 -I "$p/copper_sorties.py" "$bank" "$out"
wc -l "$out"/*/research.csv
for k in mining axe dual;do
 python3 -I "$p/copper_stability.py" home "$k" "$out/games.csv" > "$out/$k.csv"
done
python3 -I "$p/copper_stability.py" mining dual "$out/over/games.csv" > "$out/over/dual.csv"
python3 -I "$p/copper_food_losses.py" "$out/food" --study joint "$bank" "$out/games.csv" home -
python3 -I "$p/copper_battle_losses.py" "$bank" "$out" home mining axe dual
python3 -I "$p/copper_structures.py" "$bank" "$out/games.csv" "$out/structures.csv" --completed --both
python3 -I "$p/copper_surplus.py" "$out/value" --study standard "$bank" "$out/games.csv" home - \
    --study mining "$bank" "$out/games.csv" mining -
mkdir -p "$out/cover"
awk -F, 'NR==1 || $3=="home" || $3=="dual"' "$out/games.csv" > "$out/cover/games.csv"
python3 -I "$p/copper_casualties.py" "$out/cover/losses.csv" "$out/cover/games.csv" --base home --roots "$bank"
python3 -I "$p/copper_loss_places.py" "$bank" "$out/cover"
python3 -I "$p/copper_escape_losses.py" "$bank" "$out/cover"
cmp "$work/jointMain/games.csv" docs/Ai/results/classic_roll_axe_mining_games.csv
cmp "$work/jointMain/influence.csv" docs/Ai/results/classic_roll_axe_mining_influence.csv
cmp "$work/jointMain/over/influence.csv" docs/Ai/results/classic_roll_axe_mining_over_influence.csv
cmp "$work/jointMain/extensions.csv" docs/Ai/results/classic_roll_axe_mining_extensions.csv
cmp "$work/jointMain/supplies.csv" docs/Ai/results/classic_roll_axe_mining_supplies.csv
cmp "$work/jointMain/payments.csv" docs/Ai/results/classic_roll_axe_mining_payments.csv
cmp "$work/jointMain/wood.csv" docs/Ai/results/classic_roll_axe_mining_wood.csv
cmp "$work/jointMain/sorties.csv" docs/Ai/results/classic_roll_axe_mining_sorties.csv
cmp "$work/jointMain/structures.csv" docs/Ai/results/classic_roll_axe_mining_structures.csv
cmp "$work/jointMain/value/pairs.csv" docs/Ai/results/classic_roll_axe_mining_value_pairs.csv
cmp "$work/jointMain/value/results.csv" docs/Ai/results/classic_roll_axe_mining_value_results.csv
cmp "$work/jointMain/metal/research.csv" docs/Ai/results/classic_roll_axe_mining_metal_research.csv
cmp "$work/jointMain/timber/research.csv" docs/Ai/results/classic_roll_axe_mining_timber_research.csv
cmp "$work/jointMain/metal/rates.csv" docs/Ai/results/classic_roll_axe_mining_metal_rates.csv
cmp "$work/jointMain/timber/rates.csv" docs/Ai/results/classic_roll_axe_mining_timber_rates.csv
cmp "$work/jointMain/singlemine/research.csv" docs/Ai/results/classic_roll_axe_mining_singlemine_research.csv
cmp "$work/jointMain/singlemine/rates.csv" docs/Ai/results/classic_roll_axe_mining_singlemine_rates.csv
cmp "$work/jointMain/food/summary.csv" docs/Ai/results/classic_roll_axe_mining_food_summary.csv
cmp "$work/jointMain/food/food.csv" docs/Ai/results/classic_roll_axe_mining_food_food.csv
cmp "$work/jointMain/dual.csv" docs/Ai/results/classic_roll_axe_mining_dual.csv
cmp "$work/jointMain/mining.csv" docs/Ai/results/classic_roll_axe_mining_mining.csv
cmp "$work/jointMain/over/dual.csv" docs/Ai/results/classic_roll_axe_mining_over_dual.csv
cmp "$work/jointMain/metal/metals.csv" docs/Ai/results/classic_roll_axe_mining_metal_metals.csv
cmp "$work/jointMain/timber/timber.csv" docs/Ai/results/classic_roll_axe_mining_timber_timber.csv
cmp "$work/jointMain/singleaxe/research.csv" docs/Ai/results/classic_roll_axe_mining_singleaxe_research.csv
cmp "$work/jointMain/singleaxe/rates.csv" docs/Ai/results/classic_roll_axe_mining_singleaxe_rates.csv
cmp "$work/jointMain/axe.csv" docs/Ai/results/classic_roll_axe_mining_axe.csv
cmp "$work/jointMain/cover/losses.csv" docs/Ai/results/classic_roll_axe_mining_cover_losses.csv
cmp "$work/jointMain/cover/places.csv" docs/Ai/results/classic_roll_axe_mining_cover_places.csv
cmp "$work/jointMain/cover/escapes.csv" docs/Ai/results/classic_roll_axe_mining_cover_escapes.csv
```
