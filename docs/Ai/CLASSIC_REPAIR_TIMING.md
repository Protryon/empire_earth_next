# When should a citizen skip a repair under fire?

Skipping the job only in the well-fed towns gave the largest
gain in resource lead. **Its advantage over skipping every
exposed repair depends on one map.** The weakest policy was
to skip only in towns below the food threshold. That suggests
some early repairs are worth the risk.

[The earlier comparison](CLASSIC_FOOD_REPAIRS.md) used two
policies against ordinary play. This test adds a third,
`either`, which skips exposed jobs regardless of food.
Each uses the same test for immediate danger. From Copper,
when a live attacker is still attacking a land building
within weapon range plus three tiles, a worker can skip
the job if no fighting soldier or tower can help. Ships,
docks and Deathmatch remain exempt.

`fed` skips only with eight staffed plots, income over
60 AI steps worth at least three citizens and five citizen
prices in stock. `thin` skips only when one or more of those
tests fails. A new job is considered at the next regular check.
The rule does not cancel a citizen already on the way.

## Compare all four games at the same moment

Classic starts in Prehistoric with Low resources on
1633–1640, using a rotating seat and 0, 1, 5 and 10 extra
draws at Copper. Use the last common sample for all 16
games per map, through minute 150. That includes an
earlier cutoff on 1638 where `thin` lost at 143.97 minutes.
This is why the well-fed and unconditional results differ
from their individual comparisons with ordinary play.

[All figures](results/classic_roll_repair_cross_influence.csv)
measure the change in lead over the opponent in deliveries
less list-price unit losses. The last column gives the
mean range when dropping one whole map.

| Skip when | Changed pairs | Mean | Median map | Median pair | Median affected | Range |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Well fed | 24/32 | +2,856 | +3,531 | +113 | +6,469 | +1,812 to +4,273 |
| Below threshold | 21/32 | −2,713 | −503 | 0 | −1,334 | −3,335 to −1,296 |
| Either | 24/32 | +558 | +377 | 0 | −1,220 | −1,282 to +2,319 |

The [direct comparison](results/classic_roll_repair_cross_versus_influence.csv)
against skipping in either state gave the well-fed rule
+2,297 on average with a median map of zero. It gained
on three maps, lost on three and tied on two. Removing
1640 takes the mean to −110. Skipping only below the
threshold lost 3,271 on average against `either`. The
mean stayed below −1,932 on removing any map.

In the [direct game records](results/classic_roll_repair_cross_versus_games.csv)
11 well-fed and eight below-threshold games had exactly
the same orders as `either`. The check includes all
simulation ticks and other AI and game events for
unchanged games that reached Copper. Ignore only the
passive food diagnostic.

## Where the gains came from

These are totals across the [32 games per policy](results/classic_roll_repair_cross_games.csv),
including the four early defeats on 1634.

| Policy | Citizen deaths | Enemy citizen deaths | Workers | Soldiers | Military trade | Deposits | Enemy deposits |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Ordinary | 1,991 | 1,060 | 3,937 | 1,190 | +51,705 | 3,122,820 | 3,463,012 |
| Well fed | 2,039 | 1,253 | 3,842 | 1,343 | +58,330 | 3,141,524 | 3,407,560 |
| Below threshold | 2,267 | 1,102 | 3,655 | 1,190 | +57,090 | 3,080,397 | 3,501,478 |
| Either | 2,025 | 1,068 | 3,800 | 1,382 | +65,525 | 3,119,611 | 3,460,378 |

Well-fed games gained 18,704 in receipts while the enemy
lost 55,452. Gold and iron combined fell by 2,242.
[Raid parties](results/classic_roll_repair_cross_sorties.csv)
killed 434 enemy workers versus 369, but their military
trade fell by 5,930 even as the overall exchange improved.
The town lost [416 completed farms and 64 granaries](results/classic_roll_repair_cross_structures.csv)
versus 300 and 42. Changes much later in a match can
come from different combat and random draws.

## What happened to the first repair?

In the [first ten minutes](results/classic_roll_repair_cross_builders.csv),
take the first different order in each trial and its ordinary
counterpart. Verify the same helper and building on the
earlier accepted repair. Track both IDs and the wider town.
The first skipped job occurred under different conditions
for each rule. Compare each row only to its own reference.

| Skip when | Cases | First worker killed | Site lost | All citizen deaths | Food delivered |
| --- | ---: | ---: | ---: | ---: | ---: |
| Well fed | 24 | 6 → 2 | 13 → 17 | 122 → 82 | 84,022 → 87,968 |
| Below threshold | 21 | 9 → 1 | 14 → 15 | 150 → 160 | 48,020 → 48,499 |
| Either | 24 | 9 → 1 | 17 → 21 | 106 → 89 | 67,761 → 68,707 |

Eleven of the first 24 unconditional skips occurred
while well fed. Protecting the selected helper was common
to all three rules. The number of deaths in the rest of
the town did not always fall.

## What if extra food counts for very little?

Reprice the [same player in both games](CLASSIC_FOOD_SURPLUS.md).
When both versions have staffed farms and enough food income,
reduce the food component of deliveries and lost units on
that player's side. This uses a five-minute window distinct
from the live check. Recompute qualifying periods when
changing the control. Subtracting the [separate prices](results/classic_roll_repair_cross_food_results.csv)
would compare different clocks. The [direct price comparison](results/classic_roll_repair_cross_vs_prices.csv)
uses the two policies being compared.

| Trial and reference | Mean at full | Mean at half | Mean at zero | Median map at zero | Minimum mean at zero |
| --- | ---: | ---: | ---: | ---: | ---: |
| Well fed vs ordinary | +2,856 | +2,309 | +1,763 | +1,537 | +990 |
| Below threshold vs ordinary | −2,713 | −1,614 | −515 | −368 | −1,065 |
| Either vs ordinary | +558 | +864 | +1,169 | +449 | +183 |
| Well fed vs either | +2,297 | +1,350 | +404 | 0 | −731 |
| Below threshold vs either | −3,271 | −2,560 | −1,850 | −817 | −2,444 |

The minimum drops one whole map at a time. The
[pairs with ordinary play](results/classic_roll_repair_cross_food_pairs.csv)
and [pairs with unconditional skips](results/classic_roll_repair_cross_vs_pairs.csv)
retain the original flow and price corrections.

## Finishes

On 1638 P2 at one extra draw, the below-threshold trial
lost at 143.97 minutes. The other three games [reproduced
every original tick and event](results/classic_roll_repair_cross_extensions.csv)
through 150 minutes. The well-fed trial lost at 179.50
and ordinary play at 217.05. Unconditional skipping was
still in play at 300 minutes, with no workers, no buildings
and three soldiers against 204 workers and 107 soldiers.
No additional victory was recorded. Keep the next
[fresh screen](CLASSIC_ROLL_DEVELOPMENT.md#fresh-test-of-the-food-check-and-first-retreat-move)
independent.

## Reproduction

Use the [pinned setup](CLASSIC_MINING_REPLAY.md#reproduction)
through `game` with the [guided executable](CLASSIC_GUIDED_BUILDS.md)
and an empty experiment directory. The two comparisons
use the same 128 games, plus the three continuations.
The scorer checks unchanged games separately against
each reference.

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
        for tag in home fed thin either; do
            game "$work/boundary" "rng$tag$off" "$n" "$((1 + n % 4 / 2))" 9000
        done
    done
done
for tag in home fed either;do game "$work/boundary_long" "rng${tag}01" 1638 2 18000;done

bank="$work/boundary"
out="$work/repairCross"
arms=(--arm home --arm fed:civ --arm thin:civ --arm either:civ)
python3 -I "$p/copper_panel.py" score "$bank" "$out" {1633..1640} "${arms[@]}" --versus home --observation repair.supply
pairs=()
for trial in fed thin either; do
    pairs+=(--pair "$bank" "$out/games.csv" home "$trial")
done
for trial in fed thin;do pairs+=(--pair "$bank" "$out/games.csv" either "$trial");done
pairs+=(--pair "$bank" "$out/games.csv" fed thin)
python3 -I "$p/copper_outcomes.py" "${bank}_long" "${pairs[@]}" > "$out/extensions.csv"
python3 -I "$p/copper_influence.py" "$out" --games "$out/games.csv" --trial fed --trial thin --trial either
python3 -I "$p/copper_panel.py" score "$bank" "$out/versus" {1633..1640} "${arms[@]}" --versus either --observation repair.supply
python3 -I "$p/copper_influence.py" "$out/versus" --games "$out/versus/games.csv" --base either --trial fed --trial thin
python3 -I "$p/copper_structures.py" "$bank" "$out/games.csv" "$out/structures.csv" --completed --both
python3 -I "$p/copper_sorties.py" "$bank" "$out"
wc -l "$out/"*.csv
python3 -I "$p/copper_surplus.py" "$out/food" --study repair "$bank" "$out/games.csv" home -
python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" --orders --base home --roots "$bank"
python3 -I - "$p" "$bank" "$out" <<'PY'
import sys
from pathlib import Path
p,bank,out=map(Path,sys.argv[1:])
sys.path.insert(0,str(p))
import copper_builders as c
games=list(c.panel.stats.read([out/"games.csv"]))
losses=list(c.panel.stats.read([out/"losses.csv"]))
builders=[]
for trial in ("fed","thin","either"):
    builders.extend(c.paired(bank,games,losses,"home",trial))
c.panel.write(out/"builders.csv",builders)
PY
python3 -I "$p/copper_surplus.py" "$out/versus/food" --study combined "$bank" "$out/games.csv" either -
cmp "$work/repairCross/games.csv" docs/Ai/results/classic_roll_repair_cross_games.csv
cmp "$work/repairCross/structures.csv" docs/Ai/results/classic_roll_repair_cross_structures.csv
cmp "$work/repairCross/sorties.csv" docs/Ai/results/classic_roll_repair_cross_sorties.csv
cmp "$work/repairCross/influence.csv" docs/Ai/results/classic_roll_repair_cross_influence.csv
cmp "$work/repairCross/versus/games.csv" docs/Ai/results/classic_roll_repair_cross_versus_games.csv
cmp "$work/repairCross/versus/influence.csv" docs/Ai/results/classic_roll_repair_cross_versus_influence.csv
cmp "$work/repairCross/extensions.csv" docs/Ai/results/classic_roll_repair_cross_extensions.csv
cmp "$work/repairCross/builders.csv" docs/Ai/results/classic_roll_repair_cross_builders.csv
cmp "$work/repairCross/food/pairs.csv" docs/Ai/results/classic_roll_repair_cross_food_pairs.csv
cmp "$work/repairCross/food/results.csv" docs/Ai/results/classic_roll_repair_cross_food_results.csv
cmp "$work/repairCross/versus/food/pairs.csv" docs/Ai/results/classic_roll_repair_cross_vs_pairs.csv
cmp "$work/repairCross/versus/food/results.csv" docs/Ai/results/classic_roll_repair_cross_vs_prices.csv
```
