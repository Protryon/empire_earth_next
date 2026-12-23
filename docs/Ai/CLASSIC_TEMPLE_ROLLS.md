# Temple payments during a mine evacuation

**Retest the gold rule on new maps. Drop the iron variant.**
On the [five old mine cases](CLASSIC_MINE_QUEUES.md) the
gold rule added two Bronze arrivals. Both gains came from
the ordinary draw. On three [exposed maps](CLASSIC_COPPER_GUARDS.md)
the iron variant left every ordinary game unchanged. It cost
194 more citizens across the other draws.

## The purchase decision

Use the [same Classic](CLASSIC_ROLL_PROTOCOL.md) with the
hospital changes and match the opponent, seat, map and
extra Copper draws (0, 1, 5 and 10). Start from Prehistoric.
The [two tests](CLASSIC_ROLL_DEVELOPMENT.md#repeating-the-temple-test)
compare against the original controls separately. Neither
uses any experimental guards or boats.

* [Gold](../../tools/classic_ai/pilots/recovery/mintgate.patch)
  limits Priests, Prophets and Emissaries while saving at
  the full rate for Bronze, short of gold and without a
  gold crew. It permits one order per idle Temple and
  leaves the rest of the request unpaid. This uses the
  job-based economy with `claim_needed`.
* [Iron](../../tools/classic_ai/pilots/recovery/roll-ironqueue.patch)
  applies the same limit when gold **is** staffed, iron has
  no workers and both metals are short. This tests a
  [different cause](CLASSIC_ROLL_DEVELOPMENT.md#when-a-missing-iron-crew-releases-gold)
  of the reserve being released.

At the first changed order count actual payments in that
update. From that time follow both sides for up to ten
minutes, stopping at the shared clock.
Count individual paid Slingers, Spearmen, Macemen, Bowmen
and Horsemen, including grouped starts. Exposure counts
Classic's reports of a threat while it has no soldiers.
A changed command can be a rejected purchase. On 1087 and
1092 at offset one, removing an attempt changed no ticks.

## When gold has no miners

On the [ten changed pairs](results/classic_roll_temple_gold_cost.csv)
the first Temple bill fell from 4,675 to 1,900 gold. Over
ten minutes Temple starts fell from 39 to 20, troop starts
rose from 173 to 218 and exposure fell from 38 to 22 of
194 reports. Citizens delivered 3,172 gold against 2,655.
They lost [161 people against 169](results/classic_roll_temple_gold_recall.csv).

Compare the [positions](results/classic_roll_temple_gold.csv)
at the last sample common to every game for each map.
The totals include all four offsets per seat. A deposit
counts actual deliveries. Net lead subtracts losses on
each side before taking the difference.

| Map and seat | Minute | Bronze before → after | Citizen deaths | Workers left | Deposits |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1078 P2 | 150 | 4 → 4 | 265 → 265 | 421 → 421 | 359,644 → 359,644 |
| 1140 P2 | 150 | 3 → 4 | 485 → 352 | 309 → 320 | 314,569 → 336,087 |
| 1087 P1 | 150 | 2 → 2 | 526 → 584 | 204 → 186 | 239,422 → 237,679 |
| 1092 P2 | 138 | 0 → 1 | 752 → 741 | 147 → 169 | 225,826 → 223,993 |
| 1117 P2 | 126.5 | 0 → 0 | 644 → 664 | 210 → 185 | 175,371 → 188,831 |
| Total | | 9 → 11 | 2,672 → 2,606 | 1,291 → 1,281 | 1,314,832 → 1,346,234 |

The two new arrivals were at minutes 105.98 and 123.73.
1140 alone saved 133 lives, more than the entire net
improvement. Army losses fell from 3,287 to 3,260 and
standing army from 206 to 198. The net lead improved from
−1,353,567 to −1,328,856. At 150 minutes five controls
and three challengers had lost. [Extending the two mismatches](results/classic_roll_temple_gold_results.csv)
produced two more defeats at 153.66 and 180.65. The rule
bought time there. It has yet to reverse a result.

## When only iron has no miners

On the three [exposed maps](results/classic_roll_temple_iron.csv)
the gold rule changed two orders across twelve pairs and
reduced citizen deaths by 24. The iron rule changed five
games, all with extra draws. It cut the [first Temple bill](results/classic_roll_temple_iron_cost.csv)
from 3,200 to 900 and raised first-update Horsemen from
three to fifteen. Over ten minutes troops rose from 99 to
109, gold deliveries fell from 2,468 to 2,423 and citizen
deaths fell from 150 to 108.

Then **each of the five towns lost more citizens** over
the rest of the shared clock. The [casualty records](results/classic_roll_temple_iron_recall.csv)
show 534 later deaths in the controls and 770 under the
iron rule. Deaths while moving rose from 415 to 637.
Deaths without a friendly soldier within ten tiles rose
from 409 to 600. These groups overlap.

| Twelve games | Bronze | Citizens killed | Workers left | Army left | Deposits | Net lead |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Control | 4 | 1,680 | 661 | 152 | 705,318 | −882,585 |
| Gold | 4 | 1,656 | 679 | 160 | 705,346 | −883,687 |
| Iron | 4 | 1,874 | 510 | 130 | 708,637 | −899,843 |

Score 1228 P1 at minute 125, 1240 P1 and 1238 P2 at
150. A [longer replay](results/classic_roll_temple_iron_results.csv)
of 1228 P1 offset ten confirmed the control also lost,
at minute 151.18. No additional advances came from iron.

## Trace orders before blaming a retreat

The [reader](../../tools/classic_ai/pilots/recovery/copper_casualties.py)
matches citizen IDs and death times against the order
history, rejects unknown accepted evacuation rosters and
checks the totals against the position scores. Exclude
off-map garrison consumption. Consider people moving when
they died whose last accepted order was a militia retreat.
Among the later deaths that count rose from 388 to 603.
Of those, a previous withdrawal within twelve seconds went
to the same tile in 98 versus 235 cases and a different
one in 132 versus 153. A return to the earlier of two
different destinations rose from 28 to 46.

On 1228 P1 offset ten the worst two minutes began around
minute 122.70. Of 60 fallen citizens, 57 were moving
after a militia retreat. Of those, 27 had a repeated
target and 24 a redirect, including nine turnbacks.
Repeated orders could be a symptom of losing the defenders.
[Follow the same people](CLASSIC_ROLL_DEVELOPMENT.md#retest-repeat-retreats-on-the-copper-rolls)
under a changed retreat order before attributing the deaths
to movement.

## Reproduction

Use the [first screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the campaign overlays, in Bash from the repository
root. Keep the original controls if they match. The 76
ordinary runs and three longer runs include reused games.
Longer games must replay the ticks and events at 150 minutes.

```bash
campaign_arm offerings units all mintgate
campaign_arm ironqueue units all mintgate roll-ironqueue
gift_seeds=(1078 1140 1087 1092 1117)
gift_seats=(2 2 1 2 2)
for k in "${!gift_seeds[@]}"; do
    for arm in home offerings; do
        for off in 00 01 05 10; do
            run_game "$work/gifts" "rng$arm$off" "${gift_seeds[k]}" "${gift_seats[k]}" 9000
        done
    done
done
exposed=(1228 1240 1238)
for n in "${exposed[@]}"; do
    seat=$((1 + n % 4 / 2))
    for arm in home offerings ironqueue; do
        for off in 00 01 05 10; do
            run_game "$work/bank" "rng$arm$off" "$n" "$seat" 9000
        done
    done
done
python3 -I "$p/copper_temple.py" "$work/gifts" "$work/offerAll" "${gift_seeds[@]}" \
    --arm home --arm offerings:units
python3 -I "$p/copper_temple.py" "$work/bank" "$work/ironPairs" "${exposed[@]}" \
    --arm home --arm offerings:units --arm ironqueue:units --common
test_temple() {
    local games=$1 target=$2 n seat i arm off
    shift 2
    local pairs=()
    for arm in "$@"; do pairs+=(--pair "$games" "$target/games.csv" home "$arm"); done
    python3 -I "$p/copper_outcomes.py" "${games}_long" "${pairs[@]}" --plan > "$target/plan"
    while read -r n seat i arm; do
        printf -v off '%02d' "$i"
        run_game "${games}_long" "rng$arm$off" "$n" "$seat" 18000
    done < "$target/plan"
    python3 -I "$p/copper_outcomes.py" "${games}_long" "${pairs[@]}" > "$target/extensions.csv"
    python3 -I "$p/copper_casualties.py" "$target/losses.csv" "$target/games.csv" --orders --roots "$games"
}
test_temple "$work/gifts" "$work/offerAll" offerings
test_temple "$work/bank" "$work/ironPairs" offerings ironqueue
cmp "$work/offerAll/games.csv" docs/Ai/results/classic_roll_temple_gold.csv
cmp "$work/offerAll/decisions.csv" docs/Ai/results/classic_roll_temple_gold_cost.csv
cmp "$work/offerAll/extensions.csv" docs/Ai/results/classic_roll_temple_gold_results.csv
cmp "$work/offerAll/losses.csv" docs/Ai/results/classic_roll_temple_gold_recall.csv
cmp "$work/ironPairs/games.csv" docs/Ai/results/classic_roll_temple_iron.csv
cmp "$work/ironPairs/decisions.csv" docs/Ai/results/classic_roll_temple_iron_cost.csv
cmp "$work/ironPairs/extensions.csv" docs/Ai/results/classic_roll_temple_iron_results.csv
cmp "$work/ironPairs/losses.csv" docs/Ai/results/classic_roll_temple_iron_recall.csv
```
