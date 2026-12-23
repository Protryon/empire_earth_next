# Why a large naval plan can leave the coast undefended

A request for 64 ships can remain on the books when the dock
cannot afford even one. The choice of where the first ship waits
matters long before the fleet gets a formal attack task.

## Three ways to count a ship

* A naval position is an open place in a group when it forms.
  Groups can expire and be replaced. An existing ship can fill
  a position without a purchase.
* A training order counts only when the game accepts it. Other
  managers can order warships. The accepted count includes those
  too and says nothing about completion or survival.
* The first task is the first `army.task` recorded for that
  group after creation. A ship can already fight in its assembly
  area. A task is neither necessary nor sufficient for a kill.

In the second playtest, Classic planned 50 naval positions, 18
for counter forces. It placed one warship training order. In the
[third game](CLASSIC_GAME_3.md) it planned 56, including 22 on
counter forces, and placed none. Neither game recorded a first
naval task. The original logs did not include the new probes.

On the changed seats of the [16 construction comparisons](results/classic_pressure_fleetplot_ship.csv),
215 new groups called for 1,591 naval positions. Classic placed
145 orders for armed surface ships. Only 38 of those groups
logged a first task, seven within three minutes. The mean time to
that task for the 38 was 499 seconds. The other groups include
those whose wait outlasted the sample.

## Four paired continuations

Both sides played Classic from Prehistoric with the
[footprint check](CLASSIC_FOUNDATIONS.md) and
[upgraded unit fix](CLASSIC_ARMY_IDS.md). Each save reproduced the
rest of the original game before we tried a change in one seat.
The High game here is a new Classic mirror match on the third
playtest map. The original human's choices are absent.

| Map | Changed seat | Minutes | Peak pending ships | Wood for ships / all low priority wood at peak |
| --- | ---: | ---: | ---: | ---: |
| 674 | 1 | 44–76 | 16 | 2,000 / 2,560 |
| 698 | 2 | 44–76 | 25 | 3,125 / 3,125 |
| 702 | 1 | 50–82 | 64 | 8,000 / 9,250 |
| 1323416794 High | 2 | 42–90 | 64 | 8,000 / 8,911 |

The [queue probe](results/classic_pressure_hullbase_ship.csv) counted
one snapshot at a time. The 64 Copper Galleys at 52 minutes in
the High rematch were still there at minute 60, when their
8,000 wood accounted for 8,000 of 8,191 wood in that tier.
The [paired results](results/classic_pressure_hullbase.csv) and all
four tick files matched the uninstrumented games.

## Paying for the next ship

The [payment probe](results/classic_pressure_hullchecks_reasons.csv)
looked at one unit per eligible request on each production pass.
Repeated checks describe the obstacle over time. A request for
64 creates one check per pass while pending. We exclude passes
that never examine the request, including when population is full.

| Map | Checks | Wood alone short | Iron alone short | Several short | Epoch hold | University hold | Can try |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 674 | 1,605 | 629 | 473 | 69 | 433 | 0 | 1 |
| 698 | 1,447 | 908 | 1 | 301 | 233 | 0 | 4 |
| 702 | 2,145 | 1,981 | 0 | 0 | 156 | 0 | 8 |
| High | 3,406 | 2,755 | 16 | 583 | 20 | 17 | 15 |

There was a completed producer on every check. Six training
attempts in the High game failed with `cannot_afford` after
another command had already spent resources in the same step.
The [accepted orders](results/classic_pressure_hullchecks_ship.csv)
were 1, 4, 8 and 9, respectively. The probe preserved every
tick of all four [controls](results/classic_pressure_hullchecks.csv).

At 50:38 in the High game, two docks could make the galley.
Classic had 7 wood and 680 iron. The price was 125 of each.
Before the first accepted hull at 60:59, it ordered 20 Simple
Bowmen. The intervening spending reports show 800 wood for
soldiers, 148 for buildings and 100 for fishing boats. Protecting
a ship purchase would compete directly with land defense here.
The [earlier escort tests](CLASSIC_SUPPLY_PILOTS.md) also found
that prepaying a fleet can delay an advance.

## Four maps with different priorities

These are totals for the changed seat, from the checkpoint
to the end of the paired window. Land and boat losses count
civilians. The army columns count soldiers still alive.
A positive net advantage favors Classic in the selected seat.
Bronze counts towns that finished the advance by the cutoff.

| Test | Land / boats lost | Soldiers lost | Workers | Army / enemy | Deposits | Net advantage | Bronze |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Control | 61 / 15 | 203 | 503 | 191 / 122 | 88,655 | −5,542 | 4 |
| hullbatch | 45 / 9 | 202 | 508 | 173 / 99 | 87,933 | −3,789 | 4 |
| hullslots | 69 / 14 | 197 | 500 | 194 / 78 | 86,951 | −2,548 | 3 |
| landreply | 52 / 4 | 196 | 523 | 173 / 154 | 88,581 | +6,630 | 3 |
| portfund | 86 / 19 | 231 | 465 | 132 / 126 | 86,460 | −14,534 | 2 |
| portroom | 56 / 21 | 178 | 492 | 145 / 161 | 84,390 | −2,723 | 3 |
| sailready | 56 / 9 | 191 | 505 | 134 / 145 | 88,573 | −7,533 | 4 |
| fourfields | 74 / 15 | 209 | 478 | 135 / 168 | 86,855 | −14,223 | 3 |
| growfields | 74 / 15 | 201 | 466 | 146 / 173 | 85,495 | −10,241 | 4 |
| logcrew | 68 / 10 | 193 | 505 | 153 / 108 | 89,112 | −673 | 3 |
| picket | 51 / 8 | 191 | 520 | 187 / 107 | 90,814 | −3,215 | 4 |
| picketline | 49 / 2 | 188 | 519 | 220 / 97 | 90,348 | −756 | 4 |

### Demand, assembly and the budget

* [Three queue changes](results/classic_pressure_hulldemand.csv)
  tested limiting the wood and metal demand of ships in the
  economy, limiting requests passed on to producers, and dropping
  the sea part of a mixed counter force. The two limits allowed
  two places per class per dock. Reducing reported demand still
  [bought 24 ships](results/classic_pressure_hulldemand_ship.csv) against
  22 in control. Bronze finished about four minutes later in the
  High game. The other two changes missed it there.
* [Two earlier limits](results/classic_pressure_porttest.csv) applied
  while the army was choosing a group. `portfund` used about
  two minutes of deliveries and `portroom` used two places per
  completed dock across groups. The number of naval positions
  [fell from 270](results/classic_pressure_porttest_ship.csv) to 16
  and 38. Both rules cost workers and fighting strength.
* `sailready` released two or more ships after two minutes in
  place of waiting for the whole force or the ten-minute limit.
  Only one group got a task within three minutes. The army fell
  behind while the other side grew.
* [More farmland or lumber](results/classic_pressure_ringtest.csv) also
  failed to turn this into a reliable Bronze opening. Opening
  another Granary with four free workers instead of ten yielded
  1,154 extra food. Counting hireable workers with food to pay
  for them yielded 664 more. Allowing another six wood jobs
  when lumber ran short yielded 1,746 extra wood. None produced
  a larger army. The [ship counts](results/classic_pressure_ringtest_ship.csv)
  track what actually went into training in these games.

### Where a waiting ship goes

Classic already sends a waiting ship away from a dock so that
the next one can exit. Keep the cost and timing of the plans.
Try holding off a fishing ground while that group forms.

* [`picket`](results/classic_pressure_station.csv) looked for two or
  more boats in a cluster on the same water and a straight
  route from the first ship.
* [`picketline`](results/classic_pressure_station_ship.csv) chose
  among the existing open directions from the dock. Prefer
  coverage of the most boats within eight tiles if there
  are at least two. Break ties by distance from the dock.
* [`watchwater`](results/classic_pressure_watchwater.csv) makes that
  choice with one local boat list shared across directions.
  It produced identical ticks and [the same orders](results/classic_pressure_watchwater_ship.csv)
  on all four maps. From Copper onward this runs in the
  ordinary land economy, leaving island fleets, submarines
  and planetary ships alone.

On High, the first ship in group 13 assembled near four boats
at 66:12. Another did the same in group 15 at 74:05. This
one game accounts for all 13 fewer boat deaths, ten of the
twelve land citizens saved and 21 of the 29 extra soldiers
at the cutoff. The other maps provided little evidence about
boat defense. A separate set of whole games follows.

## Whole games

In the [16 games on maps 713–728](results/classic_pressure_harborages.csv),
`watchwater` selected an assembly point near boats 14 times
in seven seats. Five games changed ticks. The changed seats
lost 1,153 land citizens against 1,235 before. Map 714 alone
accounts for 72 of the 82 saved. Neither side of the comparison
won a game in the selected seats, with two losses in each.

The intended benefit was protecting fishing income. Boat deaths
rose from 157 to 165, fishing deliveries fell from 108,699
to 106,199 and military deaths rose from 2,976 to 3,089. There
were [38 first naval tasks](results/classic_pressure_harborages_ship.csv)
against 36 before. At the paired cutoffs the friendly army
was smaller (625 against 711) and the opposing army larger
(965 against 890). Twelve seats reached Bronze, down from 13.

On 720 the changed seat lost 11 extra boats. The last observed
station at minute 119 was near (50,99). The first boat death
at minute 131 was near (85,80). Ships standing near earlier
fishing spots can be far from a later attack. This test changes
the assembly order only. It gives no continuing escort duty.

## Reproduction

Start with the [duel functions](CLASSIC_BUILDING_PRESSURE.md#reproduction)
and the [window and score functions](CLASSIC_REPAIRS_AND_STORAGE.md#reproduction).
Use a fresh folder for this series, current reporting tools and recipes,
the release simulator at `d5087a365e` and the following runner.
For the earlier 16 construction games use the
[697–712 runs](CLASSIC_FOUNDATIONS.md#reproduction) and call
`ship_orders.py --scores "$work/fleetplot.csv" "$work/fleet/selfplan" "$work/fleet/queueclear"`
from the pilot directory. For an original local game log pass
`--log SEAT FILE` with the AI's seat number.

```bash
runner=$work/be
mkdir "$runner"
git archive be85afd5a3 data/ai data/db data/lang tools | tar -xf - -C "$runner"
set_base 35237ed6f4

four_games() {
    local group=$1 spec seed seat begin end
    shift
    games=()
    for spec in "674 1 44 76" "698 2 44 76" "702 1 50 82" "1323416794 2 42 90"; do
        read -r seed seat begin end <<< "$spec"
        play_window "$group" "$seed" "$seat" "$begin" "$end" "$@"
    done
    python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing \
        "${games[@]}" >"$work/$group.csv"
    python3 -I "$p/ship_orders.py" "${games[@]}" >"$work/${group}_ship.csv"
}

four_games hullbase orderwatch
four_games hullchecks dockwatch
python3 -I "$p/ship_orders.py" --checks "${games[@]}" >"$work/hullchecks_reasons.csv"
four_games hulldemand hullbatch hullslots landreply
four_games porttest portfund portroom sailready
four_games ringtest fourfields growfields logcrew
four_games station picket picketline
four_games watchwater watchwater
for seed in 674 698 702 1323416794; do
    cmp "$work/station/picketline/$seed/ticks" "$work/watchwater/watchwater/$seed/ticks"
done

whole_games() {
    local folder=$work/$1 tag=$2 label=$3 seed seat
    shift 3
    for seed in "${seeds[@]}"; do
        seat=$((1+seed%2))
        if [[ ! -d $folder/selfplan/$seed ]]; then
            play_pressure "$folder" selfplan "$seed" "$seat" 9000 2700000
        fi
        play_pressure "$folder" "$tag" "$seed" "$seat" 9000
    done
    score_pair "$folder" selfplan "$tag" "$label" --module army.lua "$@"
    python3 -I "$p/ship_orders.py" --scores "$work/$label.csv" \
        "$folder/selfplan" "$folder/$tag" >"$work/${label}_ship.csv"
}

seeds=({713..728})
whole_games plot watchwater harborages --audit-army assembly
```

## Fishing under attack on 729–744

We selected the four seats with the most civilian boat deaths
in the next set of 16 control games. On 731 P2, 734 P1, 735 P2
and 742 P1 the seats lost 29, 42, 40 and 19 boats in the whole
games. The test windows start at minute 45 and stop at 150,
except for 734 which stops at 95. That town never made Copper.

The [assembly test](results/classic_pressure_fishbay.csv) on the new
Classic base (`coverboats`) changed one game. On 742 the first
warship near the dock chose to cover two boats at 84:08.
This seat lost five fewer boats but delivered 440 less food from
fishing. It lost 49 extra land citizens. The [naval tasks](results/classic_pressure_fishbay_ship.csv)
and totals do not establish that assembly alone can maintain
coverage. Leave the ordinary assembly point in place.

### What a call for help could reach

`shipwatch` sampled visible hits from enemy ships on boats at
most once every 30 seconds starting in Copper. The numbers
count opportunities to respond. The same ship can fire, leave
and return, or attack several boats. We count an armed ship
on the same water regardless of its assignment.

| Game | Samples | With a ship | Within 30 tiles | Waiting and arrived beyond 6 through 30 tiles |
| --- | ---: | ---: | ---: | ---: |
| 731 | 38 | 7 | 6 | 1 |
| 734 | 0 | 0 | 0 | 0 |
| 735 | 48 | 18 | 7 | 3 |
| 742 | 42 | 35 | 19 | 13 |

The last column uses squared distance above 36 and through 900
for the nearest ship. The observer preserved all four tick
files. On 742 a frigate could repeatedly shoot boats roughly
22 tiles from a waiting fleet before that fleet got a task.

[Sending help](results/classic_pressure_boathelp.csv) used the nearest
waiting, assembled naval group on the same water within 30
tiles. `shipaid` sent it to the last known attacker position
unless it was already within six tiles. `patrolaid` also let a
moving patrol answer. Both produced identical ticks on the
three Copper games. Alongside the [fleet records](results/classic_pressure_boathelp_ship.csv),
the `sea.help` trace contains five calls, one on 731, three
on 735 and one on 742.

On 742 the call at 86:00 took three ships toward (68,98).
The first boat survived for another 43 minutes, against 37
in the control. The other two games provide little evidence of
faster interception. The first boat on 731 still died about
45 seconds after the call. The first on 735 lasted less than
three minutes against almost four before.

| Three games | Classic | Send help |
| --- | ---: | ---: |
| Civilian boat deaths | 88 | 77 |
| Fishing deliveries | 15,713 | 16,433 |
| Land citizen deaths | 206 | 256 |
| Soldiers lost | 539 | 550 |
| Workers left | 369 | 315 |
| Total deliveries | 297,760 | 285,235 |

Ten of the eleven boat deaths saved and all the additional
fishing income came from 742. On that map land citizen deaths
in minutes 130–150 rose from 16 to 76. The last twenty minutes
alone account for more than the full increase. An Arquebus
force later killed 38 land citizens in the changed game.
That is a separate land defense failure to study. We have one
positive example for the boats, too little to make the new
orders standard.

### Repeating the fishing tests

Use the second [raid setup](CLASSIC_RAID_TARGETS.md#reproduction)
through the `selfplan` saves on 729–744, including the `results`
function. This uses `d2a10c3159` with scripts at `1bf0016232`.

```bash
games=()
for spec in "731 2 150" "734 1 95" "735 2 150" "742 1 150"; do
    read -r seed seat end <<< "$spec"
    play_window fishing "$seed" "$seat" 45 "$end" shipwatch coverboats
done
results fishbay
python3 -I "$p/ship_orders.py" "${games[@]}" >"$work/fishbay_ship.csv"
games=()
for seed in 731 735 742; do
    play_window fishing "$seed" "$((1+seed%2))" 45 150 shipaid patrolaid
    cmp "$work/fishing/"{shipaid,patrolaid}"/$seed/ticks"
done
results boathelp
python3 -I "$p/ship_orders.py" "${games[@]}" >"$work/boathelp_ship.csv"
grep -h 'classic_lua sea.hit ' "$work/fishing/shipwatch/"*/game.log
grep -h 'classic_lua sea.help ' "$work/fishing/shipaid/"*/game.log
```
