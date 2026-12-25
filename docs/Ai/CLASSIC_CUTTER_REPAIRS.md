# When an unsafe wood order becomes a repair

Keep the [existing tree reassignment](CLASSIC_RETURN_MINERS.md).
A surplus let Classic refuse a dangerous return even when it had no
safer tree to offer. The refusal worked every time, but two of the
first workers died soon after receiving repair orders instead. The
economy lost ground in 12 of 16 comparisons.
The trial stays off.

The [later shoreline test](CLASSIC_SHORELINE.md) isolates ships that
can fire on the tree and tries a longer walk to a working drop site.
That narrower change is enabled.

## Which jobs changed

Start with [the long mining games](CLASSIC_LATE_WINNERS.md) where both
opening plans reached the 150-minute limit. Search each of the 146
original logs through that cutoff, before looking at the longer run.
Count a chance when the regular picker logged no alternative tree and
wood exceeded 1,000. Classic marks a tree dangerous for two minutes
after two recent deaths on the job. It records each death within 90
seconds of the assignment and requires the deaths to be at most 90
seconds apart. These marks can survive another order.

There were [16 qualifying games](results/classic_cutter_screen.csv)
on six maps, with ten distinct combinations of map, seat and draw
count. Some opening plans had identical histories. This set selects
players under pressure and cannot estimate the frequency or benefit
of the rule in normal play. The first disputed trip came between
97 and 145 minutes. I repeated each game from Prehistoric for up to
300 minutes, changing only the wood decision and its fallback to
exploration. The first changed command matched the first qualifying
offer in all 16 pairs. Other job types remained available.

The [first trip records](results/classic_cutter_trips.csv) match the
worker, tree, starting point and destination before comparing five
minutes of play. All 16 controls immediately sent the same worker to
the marked tree. None of the 16 trials sent that worker to it during
the warning. Three returned after it expired. The next recorded
individual order was another gather order in 11 trials and a repair
in three. Two workers died before another such order. Among the 14
with an order the median wait was 10.26 seconds. Of the three asked to
repair, the archery range and granary workers died 30.6 and 48.5
seconds after the refusal. The house worker survived. Overall the
original worker died in five controls and seven trials within five
minutes.

## Count who is still producing

[From the first different order](results/classic_cutter_after.csv),
through the earlier finish of each pair, these are cumulative totals
for the affected player. The last column counts accepted orders to
train citizens. A queued worker can still be lost with its building.

| Minutes | Pairs cut short | Citizen combat deaths | Deliveries by value | Buildings lost | Citizen orders |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 2 | 0 | 168 → 144 | 9,161 → 9,004 | 50 → 58 | 80 → 77 |
| 10 | 2 | 608 → 599 | 52,967 → 51,436 | 271 → 268 | 533 → 496 |
| 20 | 2 | 1,160 → 1,028 | 106,716 → 105,820 | 482 → 453 | 927 → 811 |
| 50 | 5 | 2,511 → 2,377 | 215,782 → 213,401 | 1,095 → 1,114 | 2,018 → 1,793 |

At the last [shared economy sample](results/classic_cutter_games.csv)
15 losses and one timeout were unchanged. Across full histories,
combat losses went from 4,974 to 5,013 citizens, while enemy citizen
losses fell from 276 to 230. Surviving workers fell from 400 to 321
and army from 68 to 42. Military exchange fell by 4,620 in total.
The delivery lead fell on 12 of 16 pairs, by 3,071 on average and
3,159 at the median. Giving each of the six maps equal weight gives
a mean of −5,368, median −2,928, and means of −6,610 to −3,181 when
leaving one map out. The short-term death count missed the reduction
in replacement orders. It also missed the drop in enemy citizen losses.

## Which work still drew fire

For the last 50 minutes both sides played, clipped at the disputed
order, match each citizen combat death to its most recent accepted
single-unit order. Group commands and automatic changes of task can
intervene. The underlying log does not establish where the citizen
was going when killed.

| Most recent individual order | Control | Refusal |
| --- | ---: | ---: |
| All deaths in this interval | 2,759 | 2,708 |
| Gather, any resource | 1,790 | 1,678 |
| Repair, any site | 320 | 406 |
| Repair wall or gate | 28 | 92 |
| Repair tower | 49 | 36 |
| Repair farm or granary | 75 | 66 |
| Repair, site unknown | 29 | 36 |

[Repair targets](results/classic_cutter_repairs.csv) use the original
accepted build order if available. For an unmatched target, its owner's
later building loss can identify the type through the same object ID
before the paired endpoint. The latter is offline evidence only and
underrepresents buildings that stood. Of 28 and 92 deaths after a
wall or gate repair order, 19 and 50 respectively had a build action
at death. Two runs on map 1683 each include seven deaths after orders
to repair the same wall segment. Those histories repeat the same
danger. The extra losses include workers who never received a disputed
wood order.

A useful follow-up is to inspect repeat dispatches to one exposed
segment. Check whether the worker arrives, whether friendly defenders
can engage whoever is damaging it and how long the repair holds. Keep
tower repairs and ordinary undefended maintenance separate.

## Reproduce

Use the setup, `make_arm` and `game` functions from the
[original mining release](CLASSIC_MINING_LIVE.md). Keep the banks
and run the [long control games](CLASSIC_LATE_WINNERS.md#reproduce-the-finish)
first. The seat on each line is the only player given the patch.

```bash
make_arm pausehome roll-pauseforest roll-idleforest
make_arm pausemine roll-mining roll-paymine roll-pauseforest roll-idleforest
screen="$work/wood_screen.csv"
python3 -I "$p/copper_woodorders.py" "$bank" "$screen" --screen \
    --catalog docs/Ai/results/classic_mining_final_games.csv --base home --base paymine
while read -r seed seat arm; do
    game "${bank}${seat}_end" "$arm" "$seed" "$seat" 18000
done < <(python3 -I - "$screen" <<'PY'
import csv, sys
with open(sys.argv[1]) as f:
    for row in csv.DictReader(f):
        if row["first_ms"]:
            arm = dict(home="pausehome", paymine="pausemine")[row["arm"]]
            print(row["seed"], row["seat"], "rng" + arm + row["offset"].zfill(2))
PY
)
out="$work/wood_orders"
python3 -I "$p/copper_woodorders.py" "$bank" "$out" --selected "$screen" --base home --base paymine
cmp "$screen" docs/Ai/results/classic_cutter_screen.csv
for table in games trips after repairs; do
    cmp "$out/$table.csv" "docs/Ai/results/classic_cutter_$table.csv"
done
```

The [scorer](../../tools/classic_ai/pilots/recovery/copper_woodorders.py)
also writes the full pause, death and force histories. Repeated
requests for the same tree by one worker in a single tick count
once in `late_offers`. A request is an opportunity to issue a command.
The trip table separately records when the simulator accepted one.
