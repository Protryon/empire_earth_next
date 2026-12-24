# Do the farm losses from High recur in other games?

**We found twelve deaths across 128 Low-resource games
where the worker's previous job was repairing a farm that
was later destroyed unfinished.** Some workers died at
the same plot. In all these cases a replacement was
already on the way or its order came well after the first
death. A temporary pause on new orders would not stop
workers already dispatched.

In the four ordinary games on the [High playtest
map](CLASSIC_MINING_HIGH.md), we could link 135 deaths
this way. In 94 of those cases, a preceding worker had
already died near the same destination when the later
order was issued. This is an unusually good place to see
the [two-minute pause](CLASSIC_FARM_PAUSE.md) at work.

## What the older logs can show

Use the last job before first contact, going back past
a militia recall when present. Require a repair order
after entering Copper, a killer and a worker death
within two minutes of the order. Match the target by
building ID to a later record showing a farm destroyed
before completion. For a repeat, the second order must
follow another such death by at most two minutes at
squared tile distance at most 32. Count a trip once
even when several earlier deaths meet the test.

This leaves out surviving plots, destroyed plots that
were completed and repairs with insufficient evidence.
The [instrumented replay](CLASSIC_FIELD_DISPATCH.md)
supplies a separate check of the orders on draws 0 and
5. There were 151 deaths linked to accepted dispatches
with the same worker, site and order time, 135 within
two minutes. The old-log method recovered 106 of those
135, all confirmed. On ordinary research at five draws
it found 38 of 38. On mining research at zero it
found only nine of 29. Missing reports can be substantial.
A missing link does not show that the path was safe.

## Where to look next

| Controls | Games | Worker deaths | Linked | Later dispatch nearby | Same plot |
| --- | ---: | ---: | ---: | ---: | ---: |
| Low P1 | 64 | 2,412 | 0 | 0 | 0 |
| Low P2 | 64 | 3,298 | 12 | 0 | 0 |
| High ordinary P2 | 4 | 579 | 135 | 94 | 64 |
| High mining P2 | 4 | 656 | 165 | 123 | 88 |

The Low games rotate the tested seat across 32 maps.
The High games repeat one map and share some openings.
Civilizations, starting resources, player settings,
simulator and baseline scripts differ. This comparison
locates cases for investigation. It cannot show which
difference explains them.

The [selection rule](CLASSIC_ROLL_DEVELOPMENT.md#selecting-other-towns-for-the-farm-pause)
chose 1546 and 1570 with four linked deaths apiece,
1566 with three and 1547 with one. All were P2.
On 1570 at zero, three orders went to the same farm
in 41 seconds. The first death was 56 seconds after
the first order. No death-triggered pause could
prevent the other two dispatches.

Check all four draws on these towns and
[repeat with fixed civilizations](CLASSIC_ROLL_DEVELOPMENT.md#separate-map-opening-and-initial-resources-on-high)
on the High map and four more openings.

## Reproduction

Use the control games from the [tower screen](CLASSIC_TOWER_COVER.md#reproduction)
and the [training retest](CLASSIC_TOWN_RETESTS.md#reproduction)
for Low, then the [eight mining games](CLASSIC_MINING_HIGH.md#reproduction)
for High. Keep their `work` directories together. The
[selector](../../tools/classic_ai/pilots/recovery/copper_plot_risk.py)
reads each full game once per policy, independently of
the matched cutoffs in other comparisons.

```bash
p=tools/classic_ai/pilots/recovery
python3 -I "$p/copper_plot_risk.py" "$work/plotRisk" \
    --panel "$work/early_fresh" 1545 1560 --panel "$work/towns" 1561 1576
python3 -I "$p/copper_plot_risk.py" "$work/plotHigh" \
    --panel "$work/high" 1323416794 1323416794 --arms home mining
python3 -I - "$work/plotHigh/trips.csv" docs/Ai/results/classic_roll_mining_high_dispatches.csv <<'PY'
import sys,csv
risk,full=[list(csv.DictReader(open(t)))for t in sys.argv[1:]]
def key(r):return (r["policy"],r["offset"],r["worker"],r.get("site",r.get("target")),r.get("death_ms",r.get("death")))
marked={key(r)for r in risk if r["offset"] in ("0","5")}
linked={key(r) for r in full if r["death_ms"]}
recent={key(r) for r in full if r['death_ms']and int(r["death_ms"])-int(r['ms'])<=120000}
assert len(linked)==151 and len(recent)==135 and len(marked)==106
assert marked <= recent
print('Verified all',len(marked),'workers against the accepted repair commands on High')
PY
cmp "$work/plotRisk/risk.csv" docs/Ai/results/classic_roll_farm_low_risk.csv
cmp "$work/plotRisk/trips.csv" docs/Ai/results/classic_roll_farm_low_jobs.csv
cmp "$work/plotHigh/risk.csv" docs/Ai/results/classic_roll_farm_high_risk.csv
cmp "$work/plotHigh/trips.csv" docs/Ai/results/classic_roll_farm_high_jobs.csv
```
