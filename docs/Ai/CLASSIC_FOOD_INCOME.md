# Is a steady supply of food enough?

**Using income alone to identify a food surplus leaves the
same candidates in front.** The rule that skips an exposed
repair when food is plentiful gained 1,915 on average and
1,756.5 on the median map when surplus food counted for
nothing. The extra 62 citizen deaths and the 102 fewer
workers at the end still matter. These are the same eight
maps used to [develop the repair rule](CLASSIC_FOOD_REPAIRS.md).

## What changed

[The upgrade study](CLASSIC_JOINT_RESEARCH.md) found workers
dying with few staffed plots but enough food arriving to
train three more citizens per minute. Fishing can cover a
poor farm season. Reprice the [same 528 comparisons](CLASSIC_FOOD_SURPLUS.md)
without requiring eight staffed plots, as [planned](CLASSIC_ROLL_DEVELOPMENT.md#can-high-food-income-alone-support-a-surplus).
The simulated decisions and their consequences stay fixed.

* For each player require Copper or later and enough food
  deposited in five minutes to train 15 citizens at that
  player's price. Use the last sample strictly before the
  delivery or loss. Require that condition in both versions
  of that player's game.
* Apply the same discount to food received and to the
  food in lost citizens, troops, boats and support units.
  Keep other resources at full value. A second calculation
  also requires five citizen prices in stock.
* Compare the experimental player's lead in deposits less
  unit losses against the same lead under ordinary play.
  Higher favors the experiment. Inspect deaths, workers,
  military strength and outcomes separately.

## Decisions close to zero

The first four columns give mean changes. The median map,
median paired draw and smallest mean after dropping one
map use zero surplus value with income alone. The map
median uses the mean of paired draws on each map.

| Rule | Full credit | Zero with plots | Half with income | Zero with income | Median map | Median draw | Lowest mean |
|---|---:|---:|---:|---:|---:|---:|---:|
| Skip exposed repairs with ample food | +2,740 | +1,748 | +2,327 | +1,915 | +1,756.5 | +182 | +1,164 |
| Skip exposed repairs when food is scarce | −2,713 | −515 | −1,545 | −378 | −368 | 0 | −881 |
| Limit guard pursuit | −320 | +580 | +88 | +497 | +262 | +64.5 | −403 |
| Direct first step home | +2,423 | +935 | +1,680 | +936 | −82 | 0 | −243 |
| Limit training at half income | +1,151 | −487 | +388 | −374 | −379 | 0 | −923 |
| Emergency reinforcements | +171 | −610 | −190 | −550 | +488 | −224 | −1,154 |

Across [all 20 comparisons](results/classic_roll_income_only_results.csv),
removing the plot minimum changed no sign at either half
or zero value using income alone. With the extra stock
requirement it changed one sign at half value. The pursuit
limit went from +8 to −17. Its mean after omitting one map
ranged from −1,849 to +2,103 at the new price. Given that
uncertainty and the [394 extra deaths](CLASSIC_GUARD_AND_RETREAT.md),
this gives little reason to adopt the limit.

The repair rule is the best of these six to check on fresh
maps. A surplus makes the food bill less important. It does
nothing to restore a missing miner, protect the replacement
on the walk out or give a town center a spare training slot.

## Reproduction

Use the [same input directories](CLASSIC_FOOD_SURPLUS.md#reproduction)
and original logs. The [paired ledger](results/classic_roll_income_only_pairs.csv)
keeps the older columns for comparison. Only `flow` and
`stock` use the new condition. The check below compares
the original charges and observations and both sets of
unchanged summary rows.

```bash
python3 -I "$p/copper_surplus.py" "$work/income" --income-only \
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
    --study axe "$work/early_fresh" docs/Ai/results/classic_roll_axe_full_games.csv home - \
    --study boundary "$work/boundary" docs/Ai/results/classic_roll_boundary_games.csv home - \
    --study slip "$work/boundary" docs/Ai/results/classic_roll_slip_games.csv home - \
    --study fed "$work/boundary" docs/Ai/results/classic_roll_repair_fed_games.csv home - \
    --study thin "$work/boundary" docs/Ai/results/classic_roll_repair_thin_games.csv home -
python3 -I - "$work/income" <<'PY'
import csv,sys
from pathlib import Path
d=Path(sys.argv[1])
def records(path):
    with path.open() as f:
        return list(csv.DictReader(f))
def key(r):
    return tuple(r[k] for k in ("study","base","policy","seed","seat","offset","sample_ms"))
prior={}
for label in ("food", "guard", "repair"):
    for r in records(Path(f"docs/Ai/results/classic_roll_{label}_price_pairs.csv")):
        assert key(r) not in prior
        prior[key(r)]=r
pairs=records(d/"pairs.csv")
assert len(pairs)==len(prior)==528
for r in pairs:
    old=prior.pop(key(r))
    assert all(r[k]==v for k,v in old.items())
assert not prior
results=records(d/"results.csv")
assert len(results)==20*6
def cell(r):
    return tuple(r[k] for k in ("study","base","policy","method"))
baseline=records(Path("docs/Ai/results/classic_roll_surplus_results.csv"))
old={cell(r):r for r in baseline}
changes=[]
for row in results:
    prev=old.pop(cell(row))
    if row["method"] in ("normal","victims"):
        assert prev==row
    if float(prev["mean"])*float(row["mean"]) < 0:
        changes.append(cell(row))
assert not old and changes==[("boundary","home","boundary","stock_half")]
print("Matched all", len(pairs), "observations. One change of sign with the extra stock check.")
PY
cmp "$work/income/pairs.csv" docs/Ai/results/classic_roll_income_only_pairs.csv
cmp "$work/income/results.csv" docs/Ai/results/classic_roll_income_only_results.csv
```
