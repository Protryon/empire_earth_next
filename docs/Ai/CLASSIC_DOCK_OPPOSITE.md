# Clearing the launch from the other side

On the [opposite seats](CLASSIC_ROLL_DEVELOPMENT.md#the-other-player-on-each-coast),
**five more towns cleared a blocked dock**. A second boat appeared
25 to 37 minutes earlier every time. Four of those five towns reached
Copper by minute 75, up from two. One town lost sooner.

These are the other players on the [128 maps](CLASSIC_DOCK_CLEARANCE.md)
from 1417 to 1544. We kept the same Classic opponents, Low resources,
Small Continental, random civilizations and Prehistoric start. The
only change to the test was flipping the tested player on every map.
All 123 inactive pairs in the [screen](results/classic_roll_opposite_180_screen.csv)
matched. Together the screens found eight cases across 256 player
openings on 128 maps. The two sides share geography and opponents.

## The five launches

The tested player sends its first boat exploring once when it has
been gathering near a busy dock for three minutes with population
room for another boat. As before, use the first half-minute report
with two boats. All food includes fish.

| Map and seat | Second boat, minutes | Fish at 60 | All food at 60 | Wood at 60 | Copper by 75, minutes |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1432 P2 | 61.5 → 25 | 420 → 1,160 | 10,486 → 8,764 | 5,741 → 7,256 | 48.90 → 55.76 |
| 1459 P1 | 54 → 29 | 400 → 980 | 4,506 → 5,656 | 2,941 → 2,287 | Miss → miss |
| 1473 P2 | 63.5 → 26.5 | 400 → 1,240 | 6,959 → 8,585 | 4,526 → 4,796 | Miss → 49.94 |
| 1478 P1 | 58.5 → 29.5 | 450 → 2,020 | 5,750 → 7,296 | 4,140 → 3,150 | Miss → 61.24 |
| 1505 P2 | 57.5 → 29 | 500 → 1,820 | 6,048 → 7,177 | 4,935 → 4,185 | 67.75 → 55.64 |

All five of the first boats delivered again. Over the next 20 minutes
they brought in 1,140 food against 1,240 in the original. Other boats
brought in 1,400 against zero. The trade was worthwhile for fishing
on every map. On 1432 the town also collected 1,722 less food overall
and entered Copper nearly seven minutes later.

## After the launch

We followed the five openings to 150 minutes at offsets 0, 1, 5
and 10. The additional draws happen at Copper. On 1459 neither
side of the comparison got that far. On 1473 and 1478 the original
never reached Copper. Each such case contributes four copies of
one game to preserve equal map weights. The unit of comparison is
the map. Offsets test sensitivity after the opening.

[Position totals](results/classic_roll_opposite_180_games.csv) use
the last shared sample for each map, at 150, 92.5, 139, 93.5 and
150 minutes respectively. This avoids crediting one side with
more time to earn income simply because it survived longer.

| Across 20 rows per policy | Original | Clear the launch |
| --- | ---: | ---: |
| [Fishing boats purchased](results/classic_roll_opposite_180_fleet.csv) | 309 | 433 |
| Fishing boats lost | 147 | 167 |
| Lost without a delivery | 17 | 14 |
| Food from fish | 86,225 | 164,043 |
| Deposits | 913,746 | 1,255,885 |
| Enemy deposits | 1,888,997 | 1,664,961 |
| Deposit lead after losses | −983,461 | −437,806 |
| Workers | 881 | 1,781 |
| Army | 178 | 768 |
| Enemy army | 1,443 | 838 |
| Citizens killed on land | 1,996 | 1,365 |
| Enemy citizens killed on land | 206 | 505 |
| Military losses | 1,853 | 2,846 |
| Military exchange | +76,090 | +6,045 |
| Buildings lost | 986 | 513 |
| Bronze arrivals | 8 | 12 |

The [adjusted deposit lead](results/classic_roll_opposite_180_spread.csv)
improved on all five map means and 19 of 20 pairs. The mean gain
was 27,283 per game with a descriptive whole-map bootstrap interval
of 8,751 to 45,815. Ordinary rolls gave 23,047. Dropping any map
gave 20,217 to 33,912. The mean of each map's weakest adjusted lead
improved by 24,943. On 1478 the weakest fell from −41,105 to −45,479.

The [land counts](results/classic_roll_opposite_180_land.csv) at
minute 60 show fewer citizens (1,450 → 1,350) and more soldiers
(149 → 237). By minute 90 the totals were 1,114 → 1,580 citizens
and 95 → 301 soldiers. Military losses increased on all five map
means. The improving economy came with a much worse exchange.
On 1459 the town lost 124 citizens per run against 83 before,
spent heavily on boats and still failed to get to Copper.

## Following every timeout

The usual one-sided extension followed four games on 1473. The
[additional check](results/classic_roll_opposite_180_extended.csv)
followed all 20 timeouts to 300 minutes, including pairs where
neither player had won. The prefixes matched over 210,880 ticks
and 1,295,826 gameplay events. Position comparisons above still
use the shorter shared cutoffs.

* On 1432 the original won once. With the earlier launch it won
  three times. The rest were unresolved.
* On 1459 the loss moved from minute 95.5 to 92.7. Neither policy
  reached the draw point. This is one earlier loss.
* On 1473 the original fell at minute 139. All four new rolls
  reached Bronze and survived to 300. None won.
* On 1478 the loss moved from 93.6 to between 95.8 and 123.4.
  Copper alone did little for the weakest roll.
* On 1505 three losses at minutes 162–174 became two losses at
  277 and 283 and an additional unresolved game.

These results support freeing a genuinely blocked launch. They also
keep two follow-ups open. Look at the land army on 1469 in the
[first screen](CLASSIC_DOCK_CLEARANCE.md#following-the-unresolved-games)
and the exposed workers on 1459 here. Screening for a stall selects
unusual openings. We cannot estimate a general win rate from these
five maps.

## Reproduction

Use the [first screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlay functions. The `final_` columns record the
extended games. The first table of full games keeps the one-sided
extension rule, the second includes every timeout.

```bash
campaign_arm late spears all roll-passage roll-late
campaign_arm yield econ all roll-leaving
for off in 00 01 05 10; do
    cp "$scripts/rngyield$off/econ.lua" "$scripts/rnglate$off/"
done
coast() { python3 -I "$p/copper_coasts.py" "$@"; }
for n in {1417..1544}; do
    seat=$((2 - n%4/2))
    for arm in home late; do run_game "$work/mirror" "rng${arm}00" "$n" "$seat" 4500; done
done
for i in {0..7}; do
    start=$((1417+16*i))
    coast screen "$work/mirror" $(seq "$start" "$((start+15))") --policy late > "$work/mirror$i.csv"
done
coast join "$work/mirrorAll.csv" "$work/mirror"{0..7}.csv --policy late --opposite > "$work/coasts"
active=()
while read -r n seat; do
    active+=("$n")
    for off in 00 01 05 10; do
        for arm in home late; do
            run_game "$work/mirror_full" "rng$arm$off" "$n" "$seat" 9000
        done
    done
done < "$work/coasts"
compare() {
    coast full "$work/mirror_full" "${active[@]}" --policy late --prior "$work/mirror" "$@"
}
compare --all-caps --plan > "$work/planned"
while read -r n seat i arm; do
    printf -v off '%02d' "$i"
    run_game "$work/mirror_long" "rng$arm$off" "$n" "$seat" 18000
done < "$work/planned"
compare --longer "$work/mirror_long" > "$work/mirrorFinal.csv"
compare --all-caps --longer "$work/mirror_long" > "$work/mirrorExtended.csv"
python3 -I "$p/copper_seats.py" home late "$work/mirrorFinal.csv" --offsets 0 1 5 10 \
    --extra fish_45 fish_60 food_60 wood_60 first_food other_food boats_delivering > "$work/mirrorSpread.csv"
python3 -I "$p/copper_fleet.py" "$work/mirror_full" "$work/mirrorFinal.csv" "$work/mirrorFleet.csv" \
    --land "$work/mirrorSoldiers.csv"
cmp "$work/mirrorAll.csv" docs/Ai/results/classic_roll_opposite_180_screen.csv
cmp "$work/mirrorFinal.csv" docs/Ai/results/classic_roll_opposite_180_games.csv
cmp "$work/mirrorExtended.csv" docs/Ai/results/classic_roll_opposite_180_extended.csv
cmp "$work/mirrorSpread.csv" docs/Ai/results/classic_roll_opposite_180_spread.csv
cmp "$work/mirrorFleet.csv" docs/Ai/results/classic_roll_opposite_180_fleet.csv
cmp "$work/mirrorSoldiers.csv" docs/Ai/results/classic_roll_opposite_180_land.csv
```
