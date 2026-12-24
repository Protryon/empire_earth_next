# Is a citizen worth risking to repair a building?

**The strongest case for tolerating higher citizen losses came
from changing which repairs Classic attempted.** When food was
plentiful, skipping an uncovered repair improved the average
and median resource lead. Fewer citizens died in the first ten
minutes, more died by the common cutoff and the army was larger.
The advantage persisted when replacement food was free for
both players. The opposite rule lost ground.

Keep this experimental until [the fresh test](CLASSIC_ROLL_DEVELOPMENT.md#fresh-test-of-the-food-check-and-first-retreat-move).
The change saved some helpers and lost some of their buildings.
It also left fewer citizens at work in the long run.

## What the AI can see

Both players use Classic from `7284b8dc55`. Play from Prehistoric
on Low Continental 1633–1640. Rotate seats across maps. Repeat
the same map, seat and civilizations at zero, one, five and ten
extra draws on entering Copper. Each trial uses the same 32
controls. Match all four draws of each map and both policies at
the last common sample through minute 150. A different early
finish can shorten a trial's scoring window.

[The rule](../../tools/classic_ai/pilots/recovery/roll-fed.patch)
applies from Copper to an idle helper about to repair a damaged
land building. The last attacker must still be visible, alive,
attacking and within its weapon range plus three tiles of the
building. Keep repairs when a soldier fighting nearby can damage
the attacker or a friendly building can shoot it. Leave docks,
ship attackers and Deathmatch alone. The helper can take another
job. No one already working gets recalled by this rule.

* `fed` skips the order when at least eight completed farms have a
  gatherer, food income over 60 AI steps covers three citizens and
  stored food covers five. Use the current citizen price.
* [`thin`](../../tools/classic_ai/pilots/recovery/roll-thin.patch)
  skips it when any of these conditions is missing.

The [trial plan](CLASSIC_ROLL_DEVELOPMENT.md#test-pursuit-and-the-first-raid-step-with-current-guards)
also asks whether a cheaper death changes the decision. We use a
separate, measured [five-minute income test](CLASSIC_CITIZEN_VALUES.md)
for that question. It can classify a death differently from the
earlier repair decision.

## The first helper and the town

Match the first changed order to the original accepted repair.
Check the worker ID, target ID, food test and the first change
in the command stream. Measure both games for ten minutes from
that decision. These totals cover only pairs that changed in time.

| In the next ten minutes | [`fed`](results/classic_roll_repair_fed_builders.csv) | [`thin`](results/classic_roll_repair_thin_builders.csv) |
|---|---:|---:|
| Pairs | 24 | 21 |
| First workers killed | 6 → 2 | 9 → 1 |
| First buildings lost | 13 → 17 | 14 → 15 |
| All citizens killed | 122 → 82 | 150 → 160 |
| Median change in citizens killed per affected pair | −1 | +1 |
| Food delivered | 84,022 → 87,968 | 48,020 → 48,499 |
| Median change in food per affected pair | +95 | −5 |

In `fed` the target was a settlement seven times and a wall or
gate eight times. Thirteen pairs had fewer deaths, six more and
five tied. Five maps had fewer early deaths, one had more.
The avoided first-worker losses account for four of the 40 fewer
deaths. Other orders also changed. In `thin`, saving the first
worker more often did not translate into lower town losses.

## Economy and fighting through the cutoff

Resource lead combines deliveries and lost unit value on both
sides. Average the four draws of each map before taking the
median map. Include pairs with no changed orders.

| Change against ordinary play | [`fed`](results/classic_roll_repair_fed_influence.csv) | [`thin`](results/classic_roll_repair_thin_influence.csv) |
|---|---:|---:|
| Average resource lead | +2,740 | −2,713 |
| Median map | +3,531 | −503 |
| Median individual pair | +113 | 0 |
| Maps ahead / behind / tied | 5 / 2 / 1 | 3 / 4 / 1 |
| Average after excluding any one map | +1,679 to +4,140 | −3,335 to −1,296 |
| Mean military exchange | +177 | +168 |
| Mean land citizens left | −3.19 | −8.81 |
| Mean soldiers left | +4.47 | 0 |
| Total deliveries | +17,571 | −42,423 |
| Total enemy deliveries | −55,673 | +38,466 |
| Total enemy citizens killed | +194 | +42 |

In the [`fed` positions](results/classic_roll_repair_fed_games.csv)
28 of 32 reached Bronze under each rule. Dark Age counts were
25 → 27. For [`thin`](results/classic_roll_repair_thin_games.csv)
the corresponding figures were 28 → 28 and 25 → 24. The four
draws on 1634 were defeats under all three policies. On 1638 at
one draw `thin` lost at minute 143.97. [Extending its control](results/classic_roll_repair_thin_extension.csv)
reproduced 10,544 checksums and 63,496 events and gave a defeat
at minute 217.05. The other pairs reached the time limit.

[Completed building losses attributed to the opponent](results/classic_roll_repair_fed_structures.csv)
excluding walls and gates rose from 833 to 924 under `fed`.
There were 92 more farm losses, 19 more granary losses and 47
fewer production building losses. [Under `thin`](results/classic_roll_repair_thin_structures.csv)
completed losses rose from 774 to 912. Keep building capital
separate from the resource lead. Losing a farm can also remove
the job a replacement would have taken.

## Which workers died?

For each victim use the last sample before death. Abundance
requires Copper or later, at least eight staffed plots and food
delivered in five minutes worth 15 citizens. A different pattern
of deaths is possible even with identical economic policy when
one side survives longer or a battle moves.

| Aggregate change | [`fed`](results/classic_roll_repair_fed_summary.csv) | [`thin`](results/classic_roll_repair_thin_summary.csv) |
|---|---:|---:|
| Land citizens killed | +62 | +276 |
| During abundance | +108 | +151 |
| At other times | −46 | +125 |
| During abundance with five prices in stock | +92 | +145 |
| Average lead at half replacement food | +2,721 | −2,638 |
| Average lead at zero replacement food | +2,702 | −2,564 |
| Median map at zero replacement food | +3,943 | −566 |

The [`fed` games](results/classic_roll_repair_fed_food.csv)
include 105 extra deaths during abundance on 1633 alone.
Removing 1638 changes the count outside abundance from 46
fewer deaths to 120 more. The [`thin` games](results/classic_roll_repair_thin_food.csv)
also include big swings. Treat the distribution as descriptive.
It is unsafe to assume a food surplus guarantees recovery.

[Repricing each pair](results/classic_roll_repair_price_pairs.csv)
also discounts enemy deaths. In `fed` the enemy lost 132
additional well-fed citizens, so the [adjusted lead](results/classic_roll_repair_prices.csv)
actually falls slightly. Under either rule zero maps changed
the sign of their lead when all well-fed replacements became free.

## Reproduction

Start with [the pinned game setup](CLASSIC_MINING_REPLAY.md#reproduction)
through the `game` function. Use the same [guided executable](CLASSIC_GUIDED_BUILDS.md)
for all games and extensions. The `either` overlay is built here for
the separate comparison of the two rules with one unconditional
check. The tables below cover the individual rules.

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
repair=(fixwatch fixfire fixguard shorecover roll-fed)
make_arm fed "${repair[@]}"
make_arm thin "${repair[@]}" roll-thin
make_arm either "${repair[@]}" roll-either
for n in {1633..1640}; do
    for off in 00 01 05 10; do
        for tag in home fed thin; do
            game "$work/boundary" "rng$tag$off" "$n" "$((1 + n % 4 / 2))" 9000
        done
    done
done
game "$work/boundary_long" rnghome01 1638 2 18000
bank="$work/boundary"
for tag in fed thin; do
    out="$work/edge_$tag"
    python3 -I "$p/copper_panel.py" score "$bank" "$out" {1633..1640} --arm home --arm "$tag:civ" \
        --versus home --observation repair.supply
    python3 -I "$p/copper_influence.py" "$out" --games "$out/games.csv" --trial "$tag"
    python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" --orders --base home --roots "$bank"
    python3 -I "$p/copper_builders.py" "$bank" "$out" "$tag"
    python3 -I "$p/copper_structures.py" "$bank" "$out/games.csv" "$out/structures.csv" --completed
    python3 -I "$p/copper_food_losses.py" "$out/food" --study "$tag" "$bank" "$out/games.csv" home -
    python3 -I "$p/copper_outcomes.py" "$work/boundary_long" --pair "$bank" "$out/games.csv" home "$tag" \
        > "$out/extensions.csv"
done
python3 -I "$p/copper_loss_value.py" "$work/edgeValue2" \
    --study fed "$bank" "$work/edge_fed/games.csv" home - \
    --study thin "$bank" "$work/edge_thin/games.csv" home -
cmp "$work/edge_fed/games.csv" docs/Ai/results/classic_roll_repair_fed_games.csv
cmp "$work/edge_fed/influence.csv" docs/Ai/results/classic_roll_repair_fed_influence.csv
cmp "$work/edge_fed/structures.csv" docs/Ai/results/classic_roll_repair_fed_structures.csv
cmp "$work/edge_fed/builders.csv" docs/Ai/results/classic_roll_repair_fed_builders.csv
cmp "$work/edge_fed/food/food.csv" docs/Ai/results/classic_roll_repair_fed_food.csv
cmp "$work/edge_fed/food/summary.csv" docs/Ai/results/classic_roll_repair_fed_summary.csv
cmp "$work/edge_thin/games.csv" docs/Ai/results/classic_roll_repair_thin_games.csv
cmp "$work/edge_thin/influence.csv" docs/Ai/results/classic_roll_repair_thin_influence.csv
cmp "$work/edge_thin/structures.csv" docs/Ai/results/classic_roll_repair_thin_structures.csv
cmp "$work/edge_thin/builders.csv" docs/Ai/results/classic_roll_repair_thin_builders.csv
cmp "$work/edge_thin/food/food.csv" docs/Ai/results/classic_roll_repair_thin_food.csv
cmp "$work/edge_thin/food/summary.csv" docs/Ai/results/classic_roll_repair_thin_summary.csv
cmp "$work/edge_thin/extensions.csv" docs/Ai/results/classic_roll_repair_thin_extension.csv
cmp "$work/edgeValue2/pairs.csv" docs/Ai/results/classic_roll_repair_price_pairs.csv
cmp "$work/edgeValue2/prices.csv" docs/Ai/results/classic_roll_repair_prices.csv
```
