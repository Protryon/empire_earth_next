# Should the scout keep looking for metal?

**Keep ordinary exploration on these maps.** In the
[first trial](CLASSIC_METAL_JOBS.md) a survey helped five
towns selected for shortages or long trips. Across eight
fresh maps only one of 24 openings sent the scout anywhere
different. The new destination revealed no nearby mine in
the reports. The town subsequently lost production.

## How often is discovery a problem?

We [registered the comparison](CLASSIC_ROLL_DEVELOPMENT.md#test-the-job-check-on-new-maps)
before playing 1593–1600. Start Classic against Classic
in Prehistoric. Play P1 for remainders zero and one modulo
four and P2 otherwise. At Copper use zero, five or ten
additional draws. Compare ordinary exploration, a survey
when short of three crews (`third`) and that survey with a
check for known jobs (`quarry`). All openings reached the
draw point. Score through the first finish on each map or
150 minutes. All paired results agreed on whether the game
finished. No timeout extension was needed.

| Measure across 24 games per policy | Ordinary | Either survey |
| --- | ---: | ---: |
| Games reporting three full iron crews together | 23 | 22 |
| Games reporting three full gold crews together | 22 | 22 |
| New iron / gold sites in the first 30 minutes after Copper | 7 / 12 | 8 / 13 |
| Newly reported sites fully staffed in the first 30 minutes after Copper, iron / gold | 0 / 2 | 0 / 2 |
| Iron / gold delivered in those 30 minutes | 68,183 / 58,346 | 68,183 / 58,346 |
| Iron / gold delivered through the shared cutoff | 279,601 / 239,840 | 278,539 / 238,896 |
| Friendly / enemy citizens killed in land combat | 1,816 / 1,434 | 1,812 / 1,429 |
| Military exchange in resources | +14,015 | +17,320 |
| Deposit lead | −126,121 | −128,223 |
| Military units lost | 4,149 | 4,158 |
| Workers at cutoff | 2,689 | 2,658 |
| Army at cutoff | 1,087 | 1,083 |
| Reached Bronze | 22 | 22 |
| Wins / losses / timeouts | 2 / 3 / 19 | 2 / 3 / 19 |

The two survey policies matched on every tick and ordinary
event in all 24 pairs. They matched the control in 23.
On 1595 P2 offset ten, at minute 80.61, the Horseman
received a move order from (85,58) to (60,76), a straight
line of 30.81 tiles. Its next exploration order came
61.56 seconds later. The ordinary player first reported
three full iron crews at minute 145.5 and finished with
100 workers. Both surveys finished with 69 workers. One
changed opening cannot estimate the effect of surveying
where metal really is scarce. It does tell us how rarely
this rule fired here.

See the [games](results/classic_roll_metals_games.csv),
[orders](results/classic_roll_metals_orders.csv),
[distances](results/classic_roll_metals_distances.csv)
and map comparisons with [ordinary](results/classic_roll_metals_home.csv)
and [unrestricted survey](results/classic_roll_metals_third.csv).

## Where did the miners go?

On [two of the first three maps](CLASSIC_ROLL_DEVELOPMENT.md#losing-known-mines-after-copper),
we replayed all three ordinary openings twice. The
[first observer](../../tools/classic_ai/pilots/recovery/roll-observe.patch)
asks which classes can be made. During a hypothetical price
check the [estimate flag](../../tools/classic_ai/pilots/recovery/roll-estimate.patch)
suppresses the usual message about dipping into reserves.
The [second observer](../../tools/classic_ai/pilots/recovery/roll-front.patch)
also separates the [current unit and waiting list](../../tools/classic_ai/pilots/recovery/roll-queues.patch)
at each building. Each replay matched every tick and all
gameplay events of the preceding run after excluding only
the added observation types and the usual draw receipts.

Of 2,202 observations about 15 seconds apart after Copper,
2,172 had a complete iron report from the preceding 45
seconds with a known mine within 20 tiles of town. On
1593 P1 there was always a miner at one of those sites.
On 1595 P2, 164 samples had none. In 140 of those, all
the nearby sites had an enemy or a recent threat. In 141
there were no iron assignments anywhere in the report.

At those 164 samples the military queue was busy 154 times,
but a land soldier occupied the active production slot
only 108 times. A ship, another military class or a
waiting order can also cause the AI to skip emergency
training. An occupied production slot does not guarantee
the unit will appear.

| Status after routine orders | All samples | Threat exceeds army strength | Nearby iron sites empty |
| --- | ---: | ---: | ---: |
| Land soldier at the front | 1,140 | 460 | 108 |
| No free building for a listed class | 44 | 13 | 0 |
| None of those choices affordable now | 118 | 52 | 13 |
| Requested class unavailable, another affordable | 129 | 81 | 33 |
| Requested and affordable, denied while saving | 771 | 367 | 10 |
| Total | 2,202 | 973 | 164 |

The last two columns overlap. The choices cover requested
and current regular soldiers. Check the simulation's price
test after ordinary orders. A reserve observation requires
a full reserve, a denied request with a free producer and
a purchase that would spend below a goal. Other restrictions
can apply at the same time. `stock` records the view at the
start of the step and `after` the balance printed after orders.
In [per-sample results](results/classic_roll_bare_samples.csv)
and [five-minute intervals](results/classic_roll_bare_intervals.csv),
`idle` checks all military production. `no_land` checks
only the active soldier slot. Report counts measure time
in these states. Each map supplies just three game histories.

## Why one dock matters

On 1595 P2 offset five the AI bought one Bronze frigate
at dock 33554724 at minute 109.71. That unit type was
still in production there on all 155 samples in the last
40 minutes. During 92 of them the enemy threat exceeded
friendly strength and no land soldier was in active
production. The frigate alone sufficed to block the
ordinary check for an extra defender. We cannot tell from
the counter why the ship stayed there or how many of
those checks would have led to a purchase.

Across both maps there were 244 samples with a stronger
threat and an occupied military queue but no land soldier
at the front. In 173 of those the reserve test found a
denied request. Separately, in 52 of all 973 outmatched
samples a regular soldier with a free producer passed
both the price and budget tests while the army had no
active land production and had requested none of the
available classes. Forty-nine were in Bronze.

The [next trials](CLASSIC_ROLL_DEVELOPMENT.md#does-the-dock-count-as-a-land-defender)
separate the meaning of a busy queue from the decision
to substitute a different soldier. Both need to show
that changing training actually helps protect the town.

## Reproduction

Use the [screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlay functions. The extra army and budget
observers only run on the six mine histories. The script
checks each against the corresponding ordinary game.

```bash
campaign_arm third explore all roll-clear roll-third
campaign_arm room resource all roll-room
campaign_arm quarry explore all roll-clear roll-third roll-quarry
campaign_arm estimate units all roll-estimate
campaign_arm consider army all forcewatch roll-force roll-observe
campaign_arm queues units all roll-estimate roll-queues
campaign_arm heads army all forcewatch roll-force roll-observe roll-front
for off in 00 01 05 10; do
    cp "$scripts/rngroom$off/resource.lua" "$scripts/rngquarry$off/"
    cp -R "$scripts/rngheads$off" "$scripts/rngfrontline$off"
    cp "$scripts/rngqueues$off/units.lua" "$scripts/rngfrontline$off/"
    cp -R "$scripts/rngconsider$off" "$scripts/rngquiet$off"
    cp "$scripts/rngestimate$off/units.lua" "$scripts/rngquiet$off/"
done
bank=$work/metalfresh
out=$work/metalNew
for n in {1593..1600}; do
    seat=$((1 + n%4/2))
    for off in 00 05 10; do
        for arm in home third quarry; do
            run_game "$bank" "rng$arm$off" "$n" "$seat" 9000
        done
        if (( n == 1593 || n == 1595 )); then
            run_game "$work/orearmy" "rngfrontline$off" "$n" "$seat" 9000
            run_game "$work/orearmy" "rngquiet$off" "$n" "$seat" 9000
        fi
    done
done
python3 -I "$p/copper_panel.py" score "$bank" "$out" {1593..1600} --offsets 0 5 10 \
    --arm home --arm third:explore --arm quarry:explore,resource --versus home
python3 -I "$p/copper_routes.py" "$bank" "$out/games.csv" "$out" --jobs
python3 -I "$p/copper_outcomes.py" "$work/metalfresh_long" \
    --pair "$bank" "$out/games.csv" home third \
    --pair "$bank" "$out/games.csv" home quarry --plan > "$out/plan"
test ! -s "$out/plan"
for original in home third; do
    python3 -I "$p/copper_stability.py" "$original" quarry "$out/games.csv" > "$out/$original.csv"
done
python3 -I - "$p" "$bank" <<'PY'
import sys
from pathlib import Path
sys.path.insert(0,sys.argv[1])
from copper_panel import audit
root=Path(sys.argv[2])
seen={}
for seed in range(1593,1601):
    for offset in (0,5,10):
        home=audit.load(root,seed,"home",(),offset,seen)
        third=audit.load(root,seed,"third",("explore.lua",),offset,seen)
        quarry=audit.load(root,seed,"quarry",("explore.lua","resource.lua"),offset,seen)
        audit.check_replay(third,quarry.path)
        if (seed,offset)!=(1595,10):
            audit.check_replay(home,third.path)
print("Repeated 24 comparisons of the two surveys and 23 quiet pairs")
PY
python3 -I "$p/copper_depletion.py" "$bank" "$work/orearmy" "$work/bareMines" 1593 1595
```
