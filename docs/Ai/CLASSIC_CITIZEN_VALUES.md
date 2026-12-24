# Does cheap food change the verdict on a citizen loss?

**No previously negative average resource lead turned
positive.** Across 16 comparisons, only one mean changed
sign when we removed the food cost of replacing well-fed
citizens. Reinforcement training went from +171 to −248.
That policy killed many enemy workers under conditions
where they too were inexpensive to replace.

## What changes in the score

Use the [food study](CLASSIC_FOOD_LOSSES.md) and the
[full Hand Axe comparison](CLASSIC_HAND_AXE_FULL.md).
These are 400 matched pairs with some controls reused.
Each historical policy is judged against its own
contemporaneous control. These games do not measure
400 independent maps.

For every enemy-caused land citizen death, take the last
sample strictly before the death. The owner must have
reached Copper, staffed at least eight farms and received
enough food in the previous five minutes to buy 15 citizens.
Use that owner's actual food price and include deliveries
from boats. Do this for both players in both games.

The standard lead uses credited deliveries less unit
losses at list prices. It charges 50 food per citizen
even if a civilization pays less. The sensitivity test
removes either 25 or 50 of that charge per qualifying
death. Keep the cost of all other losses, including
fishing boats and citizens consumed when upgrading
buildings. Keep actual production throughout. A citizen
who stops delivering iron still affects the score through
those missing deliveries. The alternative weights cannot
estimate how much the worker would have produced.

For example, the [second land repair comparison](CLASSIC_REPAIRS_AND_STORAGE.md)
had 127 more well-fed deaths of our own and 63 fewer on
the other side. With free replacements the lead changes
by 50 × (127 + 63) / 16, or +594 per pair. This narrows
the shortfall on the median map. The same rule on the
next set still loses 3,716 on average.

## Average and typical changes

The [per-game data](results/classic_roll_food_price_pairs.csv)
give differences from each matched control. Average the
draws in each map before computing the mean and median
across maps. Positive means a larger lead. The two deaths
columns are total changes for well-fed owners across the
whole comparison. A negative enemy number means the
opponent lost fewer qualifying citizens.

| Trial | Pairs | Own deaths | Enemy deaths | Mean at 50 | Mean at 25 | Mean at 0 | Median map at 0 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Horsemen 1201–1208 | 16 | +109 | +113 | +11,019 | +11,013 | +11,007 | +3,746 |
| Horsemen 1553–1560 | 32 | +125 | −9 | −6,453 | −6,349 | −6,244 | −6,466 |
| Reinforcements 1545–1552 | 32 | −12 | +256 | +171 | −39 | −248 | −712 |
| Half-income limit 1545–1552 | 32 | −29 | +325 | +1,151 | +874 | +598 | +1,501 |
| Half-income limit 1561–1576 | 64 | −43 | −1 | −602 | −618 | −635 | −774 |
| Extra stone demand 584–599 | 16 | +249 | +91 | +2,902 | +3,149 | +3,396 | +6,896 |
| Extra stone demand 600–615 | 16 | +252 | −254 | −10,470 | −9,679 | −8,888 | −8,068 |
| First move home 1169–1184 | 16 | −133 | −92 | +2,415 | +2,351 | +2,287 | 0 |
| First move home 1185–1200 | 16 | +20 | −28 | +1,016 | +1,091 | +1,166 | 0 |
| Retire old positions 713–728 | 16 | −11 | −111 | +5,088 | +5,244 | +5,401 | 0 |
| Land repairs 649–664 | 16 | −73 | +112 | +4,095 | +3,806 | +3,517 | +6,066 |
| Land repairs 665–680 | 16 | +127 | −63 | +3,638 | +3,934 | +4,231 | −469 |
| Land repairs 681–696 | 16 | +51 | −84 | −4,138 | −3,927 | −3,716 | 0 |
| Second tower 665–680 | 16 | +75 | +33 | +1,753 | +1,818 | +1,884 | 0 |
| Tower and repair 665–680 | 16 | +37 | −53 | +885 | +1,026 | +1,166 | 0 |
| Hand Axe 1545–1560 | 64 | +73 | −111 | −1,429 | −1,357 | −1,285 | 0 |

Only three of the 224 map comparisons crossed from one
side of zero to the other at zero cost. No median map
crossed zero. Hand Axe reached zero from −58. A median
of zero can reflect many games with no changed orders.

The [other definitions](results/classic_roll_food_price_results.csv)
give the same set of mean sign changes. These include
requiring Bronze, adding stored food for five citizens,
moving the farm threshold to four or sixteen, or changing
the rate to two or four citizens per minute. The `both`
row removes the charge only if the same owner qualified
in **both versions of the match** at that time. This
guards against classifying more losses as affordable
simply because a policy brought farms online earlier.

## Implications for Classic

Treating production and the workforce as separate checks
still matters. On the first Horseman test, an extra 109
well-fed citizen deaths were nearly offset by the enemy's
113. Our workers and troops left rose by 176 and 68. In
the repeat, the counts left fell by 253 and 250. Even
free replacements leave the repeat far behind. For the
repair test, inspect whether a worker could save the
building, how much food and metal arrive afterwards and
how the surviving army trades. Keep the full charge in
the main series and use this comparison to flag cases
where the conclusion depends on that choice.

## Reproduction

Use the [same source directories and settings](CLASSIC_FOOD_LOSSES.md#reproduction)
and include the [64 Hand Axe pairs](CLASSIC_HAND_AXE_FULL.md#reproduction)
in `early_fresh`. Set `p` to `tools/classic_ai/pilots/recovery`
from the repository root. The check at the end reconciles
each of the 400 pairs with its original worker, military,
delivery and food counts.

```bash
python3 -I "$p/copper_loss_value.py" "$work/discounts" \
    --study horses "$work/first" docs/Ai/results/classic_roll_riders.csv ward - \
    --study repeat "$work/early_fresh" docs/Ai/results/classic_roll_rider_again_games.csv home - \
    --study orders "$work/early_fresh" docs/Ai/results/classic_roll_training_games.csv home - \
    --study towns "$work/towns" docs/Ai/results/classic_roll_half_again_games.csv home - \
    --study stone "$work/final" docs/Ai/results/classic_range_funding.csv control bulwark \
    --study mining "$work/recent" docs/Ai/results/classic_range_jobs.csv control breakwater \
    --study withdraw "$work/march" docs/Ai/results/classic_pressure_raidlater.csv control selfplan \
    --study homeward "$work/finals" docs/Ai/results/classic_pressure_checkraid.csv control selfplan \
    --study obsolete "$work/plot" docs/Ai/results/classic_pressure_obsolete.csv control selfplan \
    --study labor "$work/metals" docs/Ai/results/classic_pressure_shore.csv control selfplan \
    --study help "$work/lookoutall" docs/Ai/results/classic_pressure_helper.csv control selfplan \
    --study tower "$work/lookoutall" docs/Ai/results/classic_pressure_post.csv control selfplan \
    --study both "$work/lookoutall" docs/Ai/results/classic_pressure_combined.csv control selfplan \
    --study crews "$work/crewtest" docs/Ai/results/classic_pressure_crewland.csv control selfplan \
    --study axe "$work/early_fresh" docs/Ai/results/classic_roll_axe_full_games.csv home -
cmp "$work/discounts/pairs.csv" docs/Ai/results/classic_roll_food_price_pairs.csv
cmp "$work/discounts/prices.csv" docs/Ai/results/classic_roll_food_price_results.csv
python3 -I - "$work/discounts/" <<'PY'
from pathlib import Path
from csv import DictReader
import sys
d=Path(sys.argv[1])
def rows(name):return list(DictReader(open(name)))
published=Path('docs/Ai/results')
base={}
for name in ("food_games","axe_full_food"):
 for r in rows(published/f'classic_roll_{name}.csv'):
  base[(r['study'],r['seed'],r['seat'],r['offset'],r['sample_ms'],r['policy'])]=r
pairs=rows(d/'pairs.csv')
for r in pairs:
 k=tuple(r[f] for f in ('study','seed','seat','offset','sample_ms'))
 a,b=base[k+(r['base'],)],base[k+(r['policy'],)]
 for f in ('deposit_net_advantage','military_exchange','workers','army','deposited','enemy_deposited','rich','deaths','later_rich','rich_2','rich_4','rich_cash','rich_4plots','rich_16plots'):
  key='own_'+f if 'own_'+f in r else f
  assert int(b[f])-int(a[f])==int(r[key]),(k,f)
assert len(pairs)==400
print('verified',len(pairs),'matched comparisons')
summary=rows(d/'prices.csv')
normal={(r['study'],r['policy']):r for r in summary if r['method']=='normal'}
assert len(normal)==16 and len(summary)==160
print("maps",sum(int(x['maps']) for x in normal.values()))
for field in ('mean','median_map'):
 flips={(r['study'],r['policy'],r['method']) for r in summary if float(normal[r['study'],r['policy']][field])*float(r[field])<0}
 print(field,len(flips),sorted(set(a[:2]for a in flips)))
for x in summary:
 if x['method']=='rich' and x['map_flips']!='0':print(x['study'],x['map_flips'],x['mean'],x['median_map'])
PY
```
