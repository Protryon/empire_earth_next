# Waiting three minutes for the second fishing boat

**Every blocked dock in this screen got moving.** In 128
new openings the AI intervened three times. Each time a
second boat appeared over 36 minutes earlier. All three
towns reached Copper by minute 75. Only one did so in
the controls.

This is the [separate test](CLASSIC_ROLL_DEVELOPMENT.md#distinguish-a-slow-launch-from-a-blocked-one)
of the [longer delay](CLASSIC_DOCK_TIMING.md) on seeds
1417–1544. Use the same hospital player on both sides,
Prehistoric starts, Low resources, Small Continental
and random civilizations. Alternate the tested seat in
pairs. We keep every opening, including those with no
dock, in the [75-minute screen](results/classic_roll_coast_180_screen.csv).
All 125 unaffected pairs reproduced the original ticks
and gameplay events. All three changes were in seat one.

## The opening

The first boat must remain on a gathering order within
six tiles of its dock while the dock is producing another
fishing boat and the town has population room. The town
tries to clear the launch once by issuing an explore order.
It holds off assigning the boat again until fifteen seconds
past the scheduled departure. No extra boats are granted.

| Map | Second boat, minutes | Fish at minute 60 | All food at 60 | Wood at 60 | Copper by minute 75 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1424 | 62.5 → 26 | 420 → 1,440 | 10,876 → 10,560 | 6,585 → 7,935 | 57.82 → 53.76 |
| 1461 | 64.5 → 27.5 | 400 → 940 | 7,445 → 7,672 | 4,411 → 4,771 | Miss → 72.26 |
| 1469 | 66.5 → 30 | 380 → 1,180 | 5,978 → 7,138 | 4,575 → 3,810 | Miss → 57.46 |

These are ordinary draws. The first column uses half-minute
fleet reports. All food includes fishing. The first boat
resumed delivering on each map. Over the 20 minutes after
the order the first boats together delivered 680 versus
660 food, the others zero versus 600. On 1424, the town brought in 1,020 more food
from fish but 316 less food overall.

## After the launch

We repeated each affected opening at Copper offsets 0, 1,
5 and 10. The first 75 minutes of each offset-zero game
matched its original run. The policy changes an order in
Stone. Additional draws test what happens later. They
cannot give four independent observations of one launch.
The [full results](results/classic_roll_coast_180_games.csv)
use 150 minutes with the standard one-sided extensions.

| Total across 12 games per policy | Original | Clear the launch |
| --- | ---: | ---: |
| [Fishing boats purchased](results/classic_roll_coast_180_fleet.csv) | 181 | 193 |
| Fishing boats lost | 48 | 53 |
| Lost without making a delivery | 20 | 0 |
| Food from fish | 27,840 | 54,872 |
| Deposits | 576,835 | 672,770 |
| Enemy deposits | 834,170 | 877,952 |
| Deposit lead after losses | −270,615 | −213,072 |
| Workers | 1,293 | 1,360 |
| Citizens killed on land | 642 | 324 |
| Enemy citizens killed on land | 310 | 336 |
| Army | 588 | 435 |
| Enemy army | 261 | 627 |
| Military losses | 1,155 | 1,394 |
| Military exchange | +1,020 | −10,140 |
| Buildings left | 1,133 | 1,260 |
| Buildings lost | 122 | 270 |
| Bronze arrivals | 8 | 8 |
| Wins / losses / unresolved | 4 / 4 / 4 | 4 / 4 / 4 |

Positions use the last common sample on each map, at
minutes 80.5, 86.5 and 150 respectively. Victories and
defeats use the entire game. The [mean change](results/classic_roll_coast_180_spread.csv)
in the adjusted deposit lead was +4,795 per game. Ten
pairs improved. With ordinary rolls alone the estimate
was +6,377, and dropping any map gave +3,491 to +6,439.
Resampling three whole maps gave a descriptive 95% range
from +1,508 to +7,405. The mean of the weakest scores on each map
improved by 385. The weakest army fell by eight. The
difference in citizen deaths ranged from −47.75 to +8
on dropping one map. The large reduction in deaths comes
from one town surviving longer.

* On 1424 both versions of the player won all four times.
  Bronze arrived between 75.84 and 77.63 minutes under
  the original and 72.11 and 73.15 after the release.
* On 1461 the original lost at 86.55 minutes before any
  intervention at Copper. Its four offsets are the same
  game. The new player lost between minutes 125.98 and
  154.46. We extended two timeouts and verified their
  prefixes. The fishing fleet lost 48 boats versus two
  by the shared cutoff.
* On 1469 the original reached Copper at 84.04 and
  Bronze at 109.41–138.58. The new player reached
  Bronze at 78.96–95.92. All eight games ran to the
  time limit.

## Was the army difference all at sea?

[Land soldiers](results/classic_roll_coast_180_land.csv)
come from the last Classic view before each mark. These
are armed land units and heroes. The game sample's army
count includes ships. The first two columns below sum
four rolls on 1469. The last two count losses and paid
citizens in the preceding 15 minutes.

| Minute | Land soldiers | Citizens | Boats lost | Citizens purchased |
| ---: | ---: | ---: | ---: | ---: |
| 75 | 68 → 200 | 296 → 393 | 0 → 0 | 20 → 116 |
| 90 | 78 → 168 | 300 → 490 | 0 → 0 | 0 → 110 |
| 105 | 272 → 98 | 368 → 611 | 0 → 8 | 99 → 139 |
| 120 | 369 → 74 | 518 → 582 | 0 → 35 | 162 → 48 |
| 135 | 358 → 56 | 672 → 529 | 0 → 0 | 200 → 18 |
| 150 | 298 → 105 | 703 → 483 | 0 → 8 | 51 → 25 |

The gap on land opened before the biggest loss of boats.
By the 150-minute sample the earlier launch had lost
64 more citizens, even after reaching Bronze more than
13 minutes earlier on every roll. The original had
actually sent more raiders from minute 90 through 105,
48 versus 14. These records give no grounds for blaming
the army difference entirely on losing boats or on
sending too many raiders.

## Following the unresolved games

After seeing the army losses we [extended all eight](results/classic_roll_coast_180_extended.csv)
games on 1469 to 300 minutes as an extra check. All
84,352 earlier ticks and 520,470 gameplay events matched
the original runs. No game finished. Across the four
rolls, workers left fell from 501 to 458, army size
from 348 to 169, and buildings from 600 to 576. The
opponent went from 495 workers to 578 and from 307
troops to 353. The tested player finished level with
the opponent's age on one roll either way. Its largest
deficit grew from one age to four.

The release addresses an observed production stall.
We still need to test the [other seats](CLASSIC_ROLL_DEVELOPMENT.md#the-other-player-on-each-coast)
and [investigate the army](CLASSIC_ROLL_DEVELOPMENT.md#a-larger-army-while-waiting-for-the-next-age).
The evidence on this map rules out describing the faster
opening as a consistent improvement in fighting strength.

## Reproduction

Use the [first screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlay functions. The first full table retains
the original extension rule. The second also follows paired
timeouts. In both tables the position columns use the same
original cutoff. Extended results use the `final_` columns.

```bash
campaign_arm late spears all roll-passage roll-late
campaign_arm yield econ all roll-leaving
for off in 00 01 05 10; do
    cp "$scripts/rngyield$off/econ.lua" "$scripts/rnglate$off/"
done
coast() { python3 -I "$p/copper_coasts.py" "$@"; }
for n in {1417..1544}; do
    seat=$((1 + n%4/2))
    for arm in home late; do run_game "$work/haven" "rng${arm}00" "$n" "$seat" 4500; done
done
for i in {0..7}; do
    start=$((1417+16*i))
    coast screen "$work/haven" $(seq "$start" "$((start+15))") --policy late > "$work/haven$i.csv"
done
coast join "$work/havenAll.csv" "$work/haven"{0..7}.csv --policy late > "$work/coasts"
active=()
while read -r n seat; do
    active+=("$n")
    for off in 00 01 05 10; do
        for arm in home late; do
            run_game "$work/haven_full" "rng$arm$off" "$n" "$seat" 9000
        done
    done
done < "$work/coasts"
compare() {
    coast full "$work/haven_full" "${active[@]}" --policy late --prior "$work/haven" "$@"
}
compare --all-caps --plan > "$work/planned"
while read -r n seat i arm; do
    printf -v off '%02d' "$i"
    run_game "$work/haven_long" "rng$arm$off" "$n" "$seat" 18000
done < "$work/planned"
compare --longer "$work/haven_long" > "$work/havenFinal.csv"
compare --all-caps --longer "$work/haven_long" > "$work/havenExtended.csv"
python3 -I "$p/copper_seats.py" home late "$work/havenFinal.csv" --offsets 0 1 5 10 \
    --extra fish_45 fish_60 food_60 wood_60 first_food other_food boats_delivering > "$work/havenSpread.csv"
python3 -I "$p/copper_fleet.py" "$work/haven_full" "$work/havenFinal.csv" "$work/havenFleet.csv" \
    --land "$work/havenSoldiers.csv"
cmp "$work/havenAll.csv" docs/Ai/results/classic_roll_coast_180_screen.csv
cmp "$work/havenFinal.csv" docs/Ai/results/classic_roll_coast_180_games.csv
cmp "$work/havenExtended.csv" docs/Ai/results/classic_roll_coast_180_extended.csv
cmp "$work/havenSpread.csv" docs/Ai/results/classic_roll_coast_180_spread.csv
cmp "$work/havenFleet.csv" docs/Ai/results/classic_roll_coast_180_fleet.csv
cmp "$work/havenSoldiers.csv" docs/Ai/results/classic_roll_coast_180_land.csv
```
