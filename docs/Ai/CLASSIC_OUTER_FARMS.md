# Who defends the outer farms?

**Keep the existing recall and post-raid tower rules for now.** A
forming army can win time at one worksite and leave another exposed.
An earlier tower at a staffed outer granary deserves a wider test.
At five sites observed for 30 minutes, the new orders left more fields
standing and the stores took in more food. One location accounted for
most of the lives saved.

## Where farmers died

The [Game 7](CLASSIC_GAME_7.md) towns had different problems.
Red lost 26 farmers, 24 with no friendly soldier within ten tiles.
Yellow lost 40, 30 of them with ten or more enemies within ten tiles.
These are counts when a worker died. Enemy strength here includes
armed towers and warships. Neither count measures support on its way.

For the [48 tested seats](results/classic_pace_edges_coverage.csv)
in the [Copper comparison](CLASSIC_COLUMN_READINESS.md#copper-on-24-new-maps)
use the worker's assignment at death. Exclude deletions confirmed by
the game and workers already off the map. Compare the integer distance
to the nearest finished armed tower with the last reported guard tower
range in whole tiles. Count a missing tower as outside. Equality gets
its own column because of rounding. The nearest tower can be a different
type, the range can change between reports and an attacker can fire
from another tile. This is an estimate of cover.

| [Reported distance from town](results/classic_pace_edges_bands.csv) | Farmer deaths | No friendly soldier | Ten or more enemies | Outside | Equal | Inside |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Through 16 tiles | 560 | 186 | 324 | 184 | 42 | 334 |
| 17–25 tiles | 900 | 397 | 592 | 403 | 80 | 417 |
| Beyond 25 | 185 | 140 | 82 | 69 | 6 | 110 |

Of the 403 outside in the middle band, five had no finished armed
tower anywhere. There are no counts here of safe farming minutes,
so these numbers cannot establish the risk per farmer.

## Send the army that is still forming

Replay eight selected seats with home alarms on 55201–55224. Use the
[Copper orders](results/classic_pace_edges_pilots.csv) in the same seat
against the same older opponent. Each pair stops at its last shared
sample. End games at minute 300. Selection favors places where the
rule might matter. The comparisons overlap.

* **Respond** sends a forming land attack with at least ten available
  soldiers to the current alarm outside its 12 tile rally area. Keep
  both town and group within 25 tiles of the alarm. Require at least
  three visible land enemies within ten tiles and a usable route.
  Avoid sending them into fire from a ship or a tower. Leave a group
  in combat alone.
* **Hold** can stay on the same assignment with just one remaining
  enemy in that area. A different alarm still needs the full response
  condition.

[Assembly records](results/classic_pace_edges_orders.csv) show 132
dispatches by 55 groups with Respond. Six groups marched on to attack,
38 stalled, ten were recalled and one remained open. With Hold the
counts were 102 orders to 45 groups. Three marched, 34 stalled, seven
were recalled and one remained open.

### The first alarm

Use the [first dispatch](results/classic_pace_edges_local.csv) per
changed seat to set the time and location for both games. Measure ten
minutes from the order. Nearby means within ten tiles of that point.
The comparison is for both towns' units in the area. Credit for a kill
can go to a soldier that was already there.

| Measure | Ordinary | Respond | Hold |
| --- | ---: | ---: | ---: |
| Citizen losses nearby | 16 | 16 | 11 |
| Military losses nearby | 81 | 90 | 96 |
| Enemy military losses nearby | 125 | 164 | 172 |
| Military exchange nearby | +5,310 | +6,205 | +6,430 |
| Citizen losses anywhere | 35 | 47 | 42 |
| Farmer deaths 17–25 tiles from town | 6 | 14 | 9 |
| Military exchange anywhere | +4,805 | +12,615 | +11,970 |

[Farmer deaths](results/classic_pace_edges_farmers.csv) in all areas
went from 14 to 20 with Respond and 15 with Hold. Over twenty minutes
each trial recorded 101 citizen deaths against 71 before. The attacks could
have moved on, another fight could have started elsewhere or both.
The two policies aimed at the same places and used the same initial
forces. The short fight favors staying with the crew a little longer.

## Place a tower before the raid

For a separate set of eight seats take the most farmer deaths at
17–25 tiles that fell outside estimated tower range. The **Outer** rule
keeps existing tower orders and prices. After specific sites, worked
metal, assigned crews and gates, look for a claimed granary at least
16 tiles from town with at least six staffed fields. Require a safe
site that can cover at least five staffed fields. Try it before the
general tower search even if the [ordinary alarm](CLASSIC_FIELD_TOWERS.md)
has yet to fire.

Six seats changed. All six first commands were accepted tower orders
with three builders. Each granary had six or eight staffed plots.
Compare the [same granary](results/classic_pace_edges_granary.csv)
over intervals with a full observation in each game. Count credited
food delivered there, local citizen deaths and finished farms lost to
the opponent within six tiles. Incoming hits include all enemy damage
events in that radius. Count the new tower's own hits using the
original foundation ID. The table uses the trial site as the landmark
in both games.

| Time from order | Pairs | Food delivered | Incoming hits | Citizens lost | Fields lost | Granaries lost |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 10 minutes | 6 | 4,635 → 4,440 | 58 → 61 | 11 → 4 | 1 → 1 | 0 → 0 |
| 30 minutes | 5 | 9,450 → 10,920 | 1,266 → 241 | 35 → 9 | 11 → 5 | 1 → 0 |
| 60 minutes | 4 | 10,755 → 14,610 | 2,765 → 2,296 | 102 → 58 | 18 → 23 | 1 → 1 |
| All remaining time | 6 | 33,180 → 34,740 | 4,455 → 4,390 | 134 → 89 | 47 → 47 | 3 → 5 |

On 55214 there were 21 fewer deaths and 840 more food after 30
minutes. The original tower accounted for just three hits in that
window. On 55223 there were no hits by the new tower at all. The
granary took in 3,360 more food over the remaining game. Across all
six sites three original towers registered a total of 29 hits.
A placement changes where the crew works and which buildings the
opponent meets next. The local counts alone cannot credit tower fire
for the food gain.

## Whole games

Each cell gives mean / median change by seat, retaining unchanged
seats and the extremes. Positive values for [losses](results/classic_pace_edges_jobs.csv)
mean more deaths. Used is deposits less growth in stock. Adjusted
exchange includes the production advantage after removing stored wood.

| Rule | Citizens lost | Farmers lost | Metal delivered | Used | Raw exchange | Adjusted exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Respond | +38.1 / +63.5 | +3.3 / +6.5 | +1,388 / +219 | −1,568 / −1,578 | −8,581 / −3,205 | −8,046 / −3,765 |
| Hold | +62.9 / +33 | +7.3 / +7 | +391 / −389 | +1,236 / +2,936 | −390 / −1,383 | +145 / −3,215 |
| Outer | −3.4 / +7 | −2.8 / 0 | −697 / −216 | −1,327 / −857 | +4,309 / +1,463 | +3,591 / +363 |

Respond left four losses and four open, converting a win to a timeout.
Hold kept the original one win, four losses and three open. Outer kept
six losses and two unfinished games. Its raw exchange rose on five
maps, fell on one and was unchanged on two. It also left 99 fewer
soldiers on 55202 and 26 fewer on 55205. Check if a second choice of
tower site can preserve the original guard as well as the food supply.
