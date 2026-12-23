# Paying for training while the miners are away

**Decision.** Keep the current Copper reserve policy. The large Prophet
orders on [623 and 625](CLASSIC_BUILDING_PRESSURE.md#where-did-bronze-go)
really did spend most of the gold in one update. Restricting the
Temple did little to preserve iron. Restricting all military queues
saved iron too, but could leave a town with no army. Neither change
improved the number of towns reaching Bronze and staying alive
through the test.

## The decision under test

Classic normally reserves the full price after requesting Bronze.
When a required resource is short and has no workers, the
[existing exception](CLASSIC_RESERVES.md) can release the reserve.
The first affordability check may fail to result in any payment.
Follow the accepted commands to see whether the money was spent.

Each experiment only limits an order drawing on the saved amount in
Copper while actively seeking Bronze with the full reserve and
`claim_needed` enabled. At least one of gold and iron must be short
with no assigned miners. Islands, planets and Deathmatch are excluded.
Citizens remain exempt from the new limit. The unpaid part stays in the
AI's request list. The building queue contains only paid orders.
These checks use the stock visible to the AI in that update. A player
can spend the uncommitted surplus on a different order in the same pass.

- `templeslots` permits one immediate start at each idle Temple.
  Priests, Emissaries and Prophets share that capacity.
- `templeone` permits one such start only when every eligible Temple
  is idle.
- `nowbatch` applies the idle-producer limit to every non-citizen
  class trained through the ordinary request list.
- `standby` also permits one replacement behind the current unit.
  It cuts the normal round-robin list at the first full producer.
- `rearline` limits Temple units and warships. Ordinary land troops
  retain the existing policy.

Buildings can still use surplus resources for longer queues. No
experiment cancels a paid order or changes a citizen's assignment.

## The first 30 seconds

These are four selected positions in Classic versus Classic, Low
resources, starting in Prehistoric with random civilizations. The
[Temple receipts](results/classic_pressure_temple_orders.csv) and the
[broader limit](results/classic_pressure_now_orders.csv) start at each
rule's first intervention. All four Temple decisions were about
Prophets. Stock is the last logged value up to 30 seconds after
that decision, including other activity and deliveries.

| Seat | Requested / idle Temples | Gold and iron before | Unchanged after | Idle Temples only | All idle producers |
| --- | ---: | ---: | ---: | ---: | ---: |
| 605 P1 | 2 / 1 | 636 / 906 | 36 / 66 | 11 / 66 | 376 / 846 |
| 620 P2 | 1 / 0 | 471 / 1,011 | 36 / 21 | 486 / 21 | Different start |
| 623 P2 | 6 / 2 | 1,309 / 606 | 79 / 26 | 629 / 26 | 629 / 446 |
| 625 P2 | 5 / 1 | 1,031 / 686 | 46 / 26 | 781 / 26 | 781 / 626 |

On 605, the original bought two Prophets and two Emissaries. With the
Temple limit it bought one Prophet, six Horsemen and one Samson.
Both versions ordered 28 Macemen and one citizen. On 623 the gold
also paid for an additional warship. On 625 both trained 20 Macemen
and two Spearmen despite the absence of an iron crew. On 620 the
broader rule first held a Bowman at 89:03.353. The first Temple
intervention came four minutes later at 93:04.463.

## Outcomes

Compare the [two Temple policies](results/classic_pressure_temple.csv),
[all producers](results/classic_pressure_now.csv), and
[two further rules](results/classic_pressure_plus.csv). Each row compares
against the original through the last sample shared with that trial.
The common end is 110 minutes except for the early loss on 625
with `nowbatch`, where both positions stop at 106 minutes. The
original then has 164 land losses, 213 military losses, 68,121
deposits and 72 soldiers left across the four maps.

| Four windows | Bronze | Land losses | Boats lost | Military losses | Deposits | Army left | Military exchange | Net advantage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Original at 110 min | 1 | 166 | 45 | 220 | 68,266 | 71 | +1,815 | −98,014 |
| Idle Temples | 1 | 124 | 29 | 250 | 76,266 | 50 | +145 | −84,459 |
| One per town | 1 | 129 | 28 | 237 | 76,439 | 56 | +1,380 | −84,031 |
| All idle producers | 2 | 207 | 21 | 203 | 70,789 | 51 | +2,625 | −92,214 |
| One replacement | 0 | 299 | 49 | 225 | 65,635 | 46 | +615 | −118,141 |
| Temple and warships | 1 | 137 | 29 | 260 | 75,856 | 48 | −625 | −85,943 |

The original reached Bronze at 108:52.886 on 605. Both Temple limits
missed it there and reached it on 625 at 99:11.657. In the latter
town either limit left 93 workers against 14, with just one soldier
left. That one pair gained 8,611 deposits, more than the total gain.
There is no evidence here that the town could survive another wave.

With `nowbatch`, 605 reached Bronze 273 seconds earlier. On 625 the
AI reached Bronze at 95:15.677 and lost at 106:10.151. It had only
one land worker remaining by minute 106. On 620 the extra slot
behind the current order left the town with zero land workers. The
[additional order traces](results/classic_pressure_plus_orders.csv) show
which requests changed.

## Two additional towns

We chose two more towns where a missing metal crew had opened the
reserve, before testing the queue rules on them. Both sides used
the [new placement policy](CLASSIC_BUILDING_PRESSURE.md).
The [orders](results/classic_pressure_holdcash_orders.csv) and
[positions](results/classic_pressure_holdcash.csv) cover 634 P2 from
minutes 108–150 and 643 P2 from 68–110. No version reached Bronze.

Both Temple limits gave identical results on these seats. On 634
land losses rose by 33, fishing boat losses by 15 and deposits fell
by 4,294. On 643 land losses fell by 23 and deposits rose by 4,913.
Together the two towns had ten soldiers left against 39.
The broader limit increased land losses by 26 and lowered deposits
by 4,825. These results do not justify a larger comparison.

## Reproduction

Use the [building test setup](CLASSIC_BUILDING_PRESSURE.md#reproduction)
through the shell function definitions with `exe` at `f10cf52b72`.
Keep `base` at `f2a454d330` for the first four. Use `selfplan`
on 605 P1 at 74 minutes and 620 P2 at 89. Use `safeyards` on
623 P2 at 74 and 625 P2 at 71. For 634 and 643 use `selfplan` with
both seats at `d75ce8945f`. Rebuild the scripts using the indicated
commits so later changes to the tech tree cache do not enter the
comparisons.

```bash
mkdir "$work/placed"
git archive d75ce8945f:data/ai/classic_lua | tar -xf - -C "$work/placed"
folder=$work/temple
run_queues() {
    local seed=$1 seat=$2 start=$3 cap=$4 src=$5 tag
    local at=$((start*60000))
    shift 5
    local -a extra=()
    if [[ $src != selfplan ]]; then extra=(--control "$work/scripts/$src/classic_lua"); fi
    play_pressure "$folder" "$src" "$seed" "$seat" "$cap" "$at"
    for tag in "$@"; do
        mkdir -p "$folder/$tag"
        python3 -I "$runner/tools/classic_ai/local_trial.py" "$folder/$tag/$seed" \
            --exe "$exe" --source "$folder/$src/$seed" --at-ms "$at" \
            --incumbent "$base" "${extra[@]}" --candidate-seat "$seat" \
            --until-seconds "$cap" --candidate "$work/scripts/$tag/classic_lua"
    done
}
regular=(templewatch templeslots templeone nowwatch nowbatch)
all=("${regular[@]}" standwatch standby rearwatch rearline)
run_queues 605 1 74 6600 selfplan "${all[@]}"
run_queues 620 2 89 6600 selfplan "${all[@]}"
run_queues 623 2 74 6600 safeyards "${all[@]}"
run_queues 625 2 71 6600 safeyards "${all[@]}"
base=$work/placed
run_queues 634 2 108 9000 selfplan "${regular[@]}"
run_queues 643 2 68 6600 selfplan "${regular[@]}"
```

For each output prefix below use `territory_rows.py --deposits
--withdrawals --fishing` with `--trial "$tag" "$folder/$tag/$seed"`
for each tag and seed. For the `_orders.csv` files use
[reserve_orders.py](../../tools/classic_ai/pilots/recovery/reserve_orders.py)
with `--pair "$folder/$observer/$seed" "$folder/$tag/$seed"` once
per active policy and seed. The reader checks the save, seat,
observer's checksums, changed module, first matching opportunity,
first changed purchase and first changed sampled tick. The
`limit` column records the proposed maximum, including for the
observer, which kept the original behavior. The same control may
appear twice when one trial ended early. Join by seed, seat and
last common sample.

| Prefix | Seeds | Observer and active policies |
| --- | --- | --- |
| temple | 605 620 623 625 | templewatch with templeslots and templeone |
| now | Same four | nowwatch with nowbatch |
| plus | Same four | standwatch with standby, rearwatch with rearline |
| holdcash | 634 643 | Both temple and now sets |
