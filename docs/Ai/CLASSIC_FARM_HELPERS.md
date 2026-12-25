# How many builders does a field need?

## A hunting ground near a guard tower

On 733, eight hunters died after crossing into tower range.
On 742 we found two more. Classic avoids a herd for ten
minutes if a worker dies within five seconds of a building
hit while targeting an animal. The
[observer](../../tools/classic_ai/pilots/recovery/huntwatch.patch)
found nine citizen deaths to guard towers on 733 P1. No
victim had a matching hit still on record. Seven of the nine
observed guard tower hit events caught workers moving with
no visible target. At 69:12.408 the victim did have a
giraffe targeted, but the death came 17.7 seconds later.

We marked hunting grounds within 12 tiles of a guard tower
for ten minutes after a citizen died to it, starting in
Copper. Including nonfatal hits gave identical ticks on
[both maps](results/classic_pressure_herdtest.csv). The hunters
escaped this trap. Combat deaths on 742 P2 fell from 15 to
seven. On 733 P1 they **rose from nine to 32**. The same
tower was catching builders.

For example, the idle repair pass at 73:57.908 sent citizen
16781339 from (32,51) to build a guard tower at (59,72).
The AI remembered the enemy tower at (69,49) with a radius
of six tiles. Neither the destination nor the straight line
intersected its range. A [trace of the walk](../../tools/classic_ai/pilots/recovery/herdtrack.patch)
showed the worker at (38,41), (57,45) and finally (70,52).
That tower killed the worker at 75:40.451. The worker never
came within 22 tiles of the job in the samples. Checking
the destination or the straight line before offering an idle
repair changed no ticks on this map.

A separate source of long trips was the food assignment
pass. From Copper, if a plot over 20 tiles away already had
a worker reporting `build` on that ID, we left the idle
worker available for other jobs. We also tried remembering
a moving builder for a minute.

| [733 P1 at minute 84](results/classic_pressure_field733.csv) | Land losses | Combat | Workers | Army | Deposits |
| --- | ---: | ---: | ---: | ---: | ---: |
| Avoid the hunting ground | 37 | 32 | 133 | 58 | 30,347 |
| Also wait for active or moving builders | 28 | 26 | 140 | 50 | 29,538 |
| Wait only for active builders | 19 | 15 | 155 | 42 | 30,850 |

Both policies in each pair used the change to hunting for P1.
The opponent played the ordinary strategy.
The ordinary strategy had 13 land losses. We kept hunting
unchanged and tried the builder rules separately on other maps.

## Could the town pay for the plot?

The [simulator](../../crates/ee_sim/src/units/goals/build.rs) can
accept a repair order before the first construction payment
is possible. On 732 P2 a single field at (48,84), ID 33555413,
got 56 such orders. On 49 occasions the field had only one
hit point and the player had less than its price of 50 wood.
At 83:12.461 three other workers were already reporting
`build` with that target. Stock can recover on the walk.
One hit point does not prove that payment is still due.

We [counted](../../tools/classic_ai/pilots/recovery/plot_orders.py)
only orders from the food assignment pass and matched them
by time, seat, worker and target. Every observed order was
accepted. These [counts](results/classic_pressure_pricecheck_plot.csv)
describe repeated offers of work. The number of workers counts
each worker once per window.

| Control | Orders | Workers | Plots | Short on wood | Has builder | Both |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 731 P2 | 233 | 69 | 29 | 154 | 123 | 73 |
| 732 P2 | 337 | 110 | 46 | 177 | 198 | 84 |
| 738 P1 | 21 | 10 | 4 | 18 | 9 | 9 |

Try three reasons to wait, starting in Copper. The
[comparisons](results/classic_pressure_pricecheck.csv) keep the
same 45-minute save per map. Staffed plot counts are sums
of the periodic census, so they depend on the observation
period as well as the number of working farmers.

| 732 P2 to minute 112 | Orders | Staffed plot samples | Food delivered | Wood delivered | All deposits | Army |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Ordinary | 337 | 4,628 | 30,643 | 11,861 | 61,071 | 58 |
| Short on wood | 41 | 3,865 | 29,557 | 15,546 | 61,206 | 68 |
| Has builder | 58 | 3,770 | 25,649 | 14,442 | 56,284 | 31 |
| Either reason | 28 | 3,134 | 21,963 | 16,661 | 53,602 | 30 |

The effects varied even within these three openings. Waiting
for active builders on 731 increased food delivered by 6,425,
but left 16 fewer troops. On 738 P1 food deliveries were
identical under all four rules. Waiting for wood there
increased combat deaths from 143 to 172. The long queue of
repeat orders was real, but suppressing most of them could
leave too few workers finishing productive fields.

## When food is plentiful

Raising the builder limit or looking farther down the
list did not keep food flowing on both maps. On 732, waiting
only when a plot already had a builder **and** wood was
short (`keepacre`) left 2,720 staffed plot samples and
19,615 food deposited. With enough wood we also tried
allowing two builders (`thinacre`). That recovered most of
the food on 732 but left only 19 troops there and eight
on 731. `clearacre` skips any active builder and looks
through the rest of the fields to fill the remaining jobs.
On 731 it left 2,665 staffed plot samples and 17,610 food
from just 12 orders. See the [scores](results/classic_pressure_moreacres.csv)
and [orders](results/classic_pressure_moreacres_plot.csv).

One clue on 732 was the balance of resources at the time
of the repeat orders. At 83:02.201 food demand was
750 + 4,160 / 2 = 2,830. Stock was 4,224. The player had
30 wood and two builders were already on the plot. An
earlier [trial of extra woodcutters](CLASSIC_WORKER_ARRIVALS.md)
changed the capacity in the demand calculation. Here
we tried changing the builder assignment only when the
most recent demand calculation showed enough food.

| [732 P2](results/classic_pressure_sparefarm.csv) | [Orders](results/classic_pressure_sparefarm_plot.csv) | Most per plot | Staffed plot samples | Food | Wood | Combat deaths | Army |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Ordinary | 337 | 56 | 4,628 | 30,643 | 11,861 | 33 | 58 |
| Skip if food covered and short on wood | 292 | 19 | 4,669 | 34,271 | 13,586 | 24 | 37 |
| Same, only with an active builder | 306 | 19 | 4,898 | 31,954 | 15,550 | 15 | 96 |
| Skip helpers over 15 tiles away with an active builder | 289 | 34 | 4,048 | 27,897 | 14,638 | 22 | 16 |

Neither food rule intervened on 731. Classic can still finish
its first plot and give a paid plot extra hands with `slowacre`,
the second food rule. We chose that rule to check on other
maps with similar surpluses.

## Six more surpluses

We ran [six more windows](results/classic_pressure_foodready.csv)
with the observer and this narrower rule. Every observer
matched the original ticks. The [order counts](results/classic_pressure_foodready_plot.csv)
are for the two instrumented runs. Compare their scores only
through each window's end. Two baseline results are wins
from later in their full games.

| Six windows | Ordinary | Wait for the first builder |
| --- | ---: | ---: |
| Accepted orders | 1,078 | 888 |
| Explicit deferrals | 0 | 113 |
| Staffed plot samples | 10,201 | 10,233 |
| Food deposited | 98,917 | 97,928 |
| Total deposits | 296,970 | 294,268 |
| Land losses / combat deaths | 64 / 36 | 64 / 38 |
| Workers / troops left | 994 / 553 | 1,008 / 539 |

Waiting issued 190 fewer orders. The direct saving of 113
dispatches accounts for part of this difference. The number
of opportunities changed as the games diverged. The staffed
plot samples stayed close and deliveries did not improve.
We kept ordinary farm assignment. The large drop in orders
on 732 is a reason to measure how long helpers spend walking
and waiting for payment before changing their priority.

## Reproduction

Use [the three sets of saves and shell helpers](CLASSIC_REPAIR_WALKS.md#reproduction).
The restored games start at minute 45. Keep the matching
simulator and unchanged opponent for each set. The hunter
comparison uses both standard seats in the control. For the
field on 733 the comparison starts from the same change to
hunting on both sides of the pair, with only P1 using that
change. The remaining experiments use the standard hunter
rule in both seats.

```bash
old_jobs
games=()
play_window animals 733 1 45 84 huntwatch herdfall herdshot
play_window animals 742 2 45 84 huntwatch herdfall herdshot
results herdtest

fields=(campfieldtrace campfieldwait campfieldstall)
play_window animals 733 1 45 84 campfixtower campfixwalk campfixnote herdtrack "${fields[@]}"
paths=()
for tag in "${fields[@]}"; do paths+=("$work/animals/$tag/733"); done
python3 -I "$p/window_pairs.py" --base "$work/animals/herdshot" --module econ.lua \
    "${paths[@]}" >"$work/field733.csv"
for tag in campfixtower campfixwalk campfixnote herdtrack campfieldtrace; do
    cmp "$work/animals/herdshot/733/ticks" "$work/animals/$tag/733/ticks"
done

score_plots() {
    results "$1"
    python3 -I "$p/plot_orders.py" "${games[@]}" >"$work/${1}_plot.csv"
}
for kind in pricecheck moreacres sparefarm; do
    case "$kind" in
        pricecheck) trials=(pricewatch priceplot workplot paidplot) ;;
        moreacres) trials=(clearacre keepacre thinacre) ;;
        sparefarm) trials=(satedacre slowacre nearacre) ;;
    esac
    games=()
    play_window farmprice 731 2 45 92 "${trials[@]}"
    play_window farmprice 732 2 45 112 "${trials[@]}"
    if [[ $kind == pricecheck ]]; then
        play_window farmprice 738 1 45 98 "${trials[@]}"
    fi
    score_plots "$kind"
done

games=()
play_window priceagain 729 1 45 96 pricewatch slowacre
play_window priceagain 742 2 45 89 pricewatch slowacre
play_window priceagain 744 1 45 93 pricewatch slowacre
next_jobs
play_window priceagain 751 1 45 102 pricewatch slowacre
play_window priceagain 752 1 45 85 pricewatch slowacre
set_base 854ad8df6b
play_window priceagain 786 2 45 114 pricewatch slowacre
score_plots foodready
python3 -I "$p/plot_orders_tests.py"
```
