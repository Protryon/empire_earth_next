# A town guard needs a real tile

On 1551, Classic sent 15 defenders to (101, 33). They
started moving, stopped well short and spent the rest of
the game trying to get there. They finished near (89, 46).
The group lost one member along the way. With the repair,
all 15 reached (77, 50) within 30 game seconds.

## Why orders failed

Classic clusters nearby buildings and draws a point in the
rectangle enclosing them. A corner of the rectangle can lie
outside the playable map even when every building has a
valid position. The engine can accept the first few legs
of that trip. Eventually the next leg ends on a missing
tile. The order fails with `bad_argument` before the
normal command trace is written. This explains the
[188 unanswered requests](CLASSIC_TOWER_LOSSES.md)
on 1551. Changing the path search cannot make such a
destination exist.

[Guard assignment](../../data/ai/classic_lua/army.lua) still
draws both coordinates. On a missing tile the army uses
the middle of the same town's bounds, falling back to
its representative building if necessary. An unexplored
tile still has a tile record and is left alone. Land,
air and aid assignments use the same check. The
`army.station` event records the original and replacement
coordinates with the group and town IDs.

## What changed in the seven comparisons?

We chose the original failure, five more cases near map
edges and a comparison on 1548 from the same batch. Each
version also ran with a passive observer. All 14 observer
games matched their originals after dropping the extra
lines. Six repairs occurred in the five changed games.
The two remaining pairs, 1553 +10 and 1548 +0, matched
exactly. There was no earlier difference in ticks or either
player's orders in the five changed games.

| Seed and draws | Guards | Missing post | Replacement | Refused moves before | First arrival after |
| --- | ---: | --- | --- | ---: | ---: |
| 1551 +5 | 15 | 101, 33 | 77, 50 | 188 | 29.8 s |
| 1559 +1 | 3 | 29, 22 | 45, 39 | 359 | 10.3 s |
| 1550 +5 | 14 | 76, 13 | 60, 35 | 120 | 11.3 s |
| 1559 +10 | 7 | 36, 20 | 44, 39 | 2,719 | 22.5 s |
| 1558 +1 | 13 | 18, 81 | 34, 63 | 24 | 52.3 s |

[Assignment records](results/classic_roll_station_posts.csv)
match the first intervention by game time, group, destination
and size. None of the original assignments recorded an
arrival. All five replacements did. The next group repaired
in the changed 1559 +1 run arrived in 54.4 seconds. Its game
had already diverged, so it has no paired control assignment.
The arrival clock is the first group sample marked arrived,
normally logged every 30 seconds. It describes the group
centre. Individuals can still be straggling.

The [seven games per side](results/classic_roll_station_games.csv)
had 3,410 invalid waypoint requests before the change and
zero after. The high count on 1559 +10 also reflects what
happens after combat. A defender can remain marked as
fighting while walking back and retry movement on every
step. The [separate movement trial](CLASSIC_ROLL_DEVELOPMENT.md#why-are-land-defenders-repeating-their-orders)
addresses that question.

Both policies won once and reached the 150-minute limit six
times. The victory on 1559 +10 took 116.0 minutes before
and 110.2 after. At each pair's common clock the total
citizen toll went from 160 to 155, opposing citizen deaths
from 670 to 740, workers from 1,072 to 1,079, army from
655 to 650 and deposits from 819,132 to 814,527. The
decision rests on order validity and arrival. Selection
for difficult positions and the small sample limit any
conclusion about economic strength or match outcomes.

## Reproduction

Use the [screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlay functions. `campaign_arm` supplies the
army change to one seat. The observer uses a private
copy of the group library to print failed moves. The
ordinary game and its observer must have identical tick
bytes and gameplay events after removing those prints.

```bash
campaign_arm station army all roll-station
tmp=$(mktemp -d)
mkdir -p "$tmp/classic_lua/lib"
cp "$base/lib/groups.lua" "$tmp/classic_lua/lib/"
(cd "$tmp" && git apply --no-index --whitespace=error "$p/roll-waypoint.patch")
for off in 00 01 05 10; do
    cp -R "$scripts/rnghome$off" "$scripts/rngwaypoint$off"
    cp -R "$scripts/rngstation$off" "$scripts/rngstationcheck$off"
    for arm in waypoint stationcheck; do
        cp -R "$tmp/classic_lua/lib" "$scripts/rng$arm$off/"
    done
done
unlink "$tmp/classic_lua/lib/groups.lua"
rmdir "$tmp/classic_lua/lib" "$tmp/classic_lua" "$tmp"
cases=(1551:5 1559:1 1550:5 1559:10 1553:10 1558:1 1548:0)
for pair in "${cases[@]}"; do
    n=${pair%:*}
    printf -v off '%02d' "${pair#*:}"
    for arm in home station waypoint stationcheck; do
        run_game "$work/tracking" "rng$arm$off" "$n" "$((1 + n%4/2))" 9000
    done
done
python3 -I "$p/copper_stations.py" "$work/tracking" "$work/stationAll" "${cases[@]}"
```
