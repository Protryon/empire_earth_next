# When two berry bushes share a drop site

On map 821, Classic had six people picking berries and another
2,500 food sitting untouched six tiles east and four south of
town. The scout already knew a path. The seventh worker went to
wood because both bushes belonged to the **same resource centre**.

## What the worker saw

* At 286,917 ms player two had given six workers jobs at bush
  224. The [first command difference](results/classic_pressure_fullbush_forage.csv)
  was worker 33554453 going to 223 instead of 437. Both orders
  succeeded.
* At 481,216 ms the [scout trace](../../tools/classic_ai/pilots/recovery/lookpatch.patch)
  still showed 2,357 food at (35,64) and 2,500 at (33,66), both
  reachable from (27,62). The extra logging matched all 1,233
  checksums through 17:30 on each of 813, 821 and 858.
* [Resource grouping](../../data/ai/classic_lua/resource.lua)
  combines neighbours within one drop distance. The old search
  took the first food item in each group, then checked room.
  Six accepted jobs at the first bush hid the second until a
  place opened or the first bush ran out.
* Classic now checks the individual bushes in the same order,
  respecting the configured cap on each. It still checks the
  claim boundary, distance, reachability, need for a nearby drop
  site, enemy presence and tower warnings. A refusal leaves the
  place open. The [fixture](../../tools/classic_ai/pilots/recovery/shared_forage_tests.lua)
  forms the group, sends two crews and exercises the exclusions.
  The old version fails on worker seven.

## Finding the cause

We deliberately picked seven weak openings from previous Low
games on seeds 809–864. A half-minute sample from minute 8
through 15 showed six or fewer workers on food. Replay each
from Prehistoric against the unchanged opponent with a limit
of 80 minutes. Compare at the last sample shared by each pair.
The totals below cover only the seat we changed.

| On the same seven starts | Reached Stone / Copper / Bronze | Defeats | Workers | Land combat deaths | Army | Food gathered |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [Original](results/classic_pressure_fullbush.csv) | 5 / 4 / 2 | 3 | 406 | 233 | 98 | 57,807 |
| [Scout longer](results/classic_pressure_openingsearch.csv) | 6 / 4 / 1 | 1 | 649 | 99 | 142 | 67,796 |
| [Check each bush](results/classic_pressure_fullbush.csv) | 7 / 5 / 3 | 0 | 762 | 122 | 179 | 87,450 |
| [Also count bushes when ending exploration](results/classic_pressure_countboth.csv) | 7 / 5 / 1 | 1 | 656 | 149 | 204 | 84,359 |

The [minute 20 comparison](results/classic_pressure_fullbush_forage.csv)
is before any defeat. Checking each bush raised food from
8,913 to 11,943 while wood fell from 5,565 to 4,575. The count
of samples with at most six on food between minutes 8 and 15
fell from 52 to zero out of 105. Of five towns reaching Stone
both ways, all got there earlier, with a median saving of 147
seconds. On 821 the town gathered 1,126 food instead of 601
and had 31 workers instead of 20 at minute 20. It entered
Stone at 27:53. The control lost in Prehistoric.

These are selected cases. Scouting out to 20 tiles until minute
15 with a small food crew helped some. [Skipping the last five
destinations](results/classic_pressure_openswitch.csv) still left all
three trial towns short of Bronze. On 813 and 821 [limiting
early worker training](results/classic_pressure_openinghands.csv) left
both towns losing in Prehistoric. Changing when to end exploration
alongside the gathering fix gave [similar early food](results/classic_pressure_countboth_forage.csv)
and fewer Bronze arrivals. Keep scouting and training unchanged.

### Why the workers went to war

On 813 and 821 the last stand involved 24 and 32 citizens around
minute 40. From the verified minute 39 saves, `guardlast` kept
the citizens at work when at least six and a finished capital
or town centre remained. `worklast` kept the same check after
choosing a target for the army. Both [replays](results/classic_pressure_retaliate.csv)
produced the same outcome. The towns fell 69 and 20 seconds
earlier. We kept the last stand. Long before the charge, the two
towns were short of food.

## Fresh low-resource games

Use the new simulator for every control and candidate below.
All 16 maps started in Prehistoric with random civilizations and a
150-minute limit. Even seeds changed P1 and odd seeds changed P2.
Only `resource.lua` changed for that seat. The other side used
the same Classic scripts on both runs. The 12 pairs with
identical checksums remain in the totals.

| [865–880, paired samples](results/classic_pressure_berryfull.csv) | Original | Individual bushes |
| --- | ---: | ---: |
| Wins / defeats / at limit | 2 / 1 / 13 | 2 / 0 / 14 |
| Reached Copper / Bronze by the common sample | 15 / 14 | 15 / 14 |
| Workers left | 2,066 | 2,145 |
| Citizen deaths in land combat | 690 | 602 |
| Within 12 tiles of home | 203 | 118 |
| Deposits | 1,476,540 | 1,522,739 |
| Food / wood deposited | 628,710 / 403,440 | 644,397 / 419,896 |
| Gold / iron deposited | 156,888 / 190,360 | 161,642 / 196,695 |
| Enemy deposits | 1,498,812 | 1,456,627 |
| [Soldier spending](results/classic_pressure_berryfull_spend.csv) | 326,109 | 330,812 |
| Army left / lost | 756 / 3,070 | 778 / 3,117 |
| Own military losses at list prices | 236,810 | 241,325 |
| Enemy military losses at list prices | 232,830 | 230,775 |
| Military exchange | −3,980 | −10,550 |

Only **four games changed**. Across the full set food at minute
20 rose by just 30. The [first order](results/classic_pressure_berryfull_forage.csv)
in each changed game went to another gathering target. That order
preceded the first changed checksum by under a second. Age times
below stop at the paired cutoff. Columns starting with `own_last`
and `opponent_last` in the opening report use each game's own
final regular sample.

* On 865 P2 won at 42:23 instead of 73:53. On 869 P2 won at
  74:35 instead of 91:33 despite reaching Bronze 127 seconds later.
* On 878 P1 reached Bronze 32:58 sooner and finished in Middle
  with 22 soldiers against 64. Its military exchange worsened
  by 4,825. The old position was Dark with 17 against 102.
* On 879 the old town fell at 122:46. The new one had 79 workers
  and 28 soldiers at the last shared sample. It made Bronze
  after that, but at 150 minutes only two soldiers defended 86
  workers against 93. This one map accounts for 27,255 of the
  46,199 extra deposits. Staying alive left another problem to
  solve in military replacement.

On three otherwise identical games, the log changed at 3, 9 and
21 decision times respectively. Classic prints one tower warning
per step. Excluding an unsuitable patch before checking towers can
free the log slot for another resource. The explicit
`--audit-forage` check permits an old food warning to disappear
or yield to another resource at the same time and stock. It
checks both seats' orders and the rest of the event stream, and
only applies when all simulation checksums match. The normal
comparison stays strict.

## Longer repeats

On [821 and 858](results/classic_pressure_berrysaved.csv) the new build
also ran both versions to 150 minutes. On 821 the town still
lost, at 112:12 instead of 56:25. On 858 the old town fell at
69:41. The [last sample](results/classic_pressure_berrysaved_forage.csv)
of the new one showed 120 workers and 31 soldiers in Middle.
The [High playtest setup](results/classic_pressure_berryhigh.csv) was
unchanged through minute 120, with all 8,439 checksums equal and
57,227 in deposits for P2.

We verified reloads from minute 45 on both sides of those three
comparisons and on the new versions of 866, 870, 874 and 878.
Each of the latter four repeated all 7,376 checksums after the save.

## Reproduction

In an empty work directory use the [duel helpers](CLASSIC_BUILDING_PRESSURE.md#reproduction),
[window helpers](CLASSIC_REPAIRS_AND_STORAGE.md#reproduction)
and [frozen runner and group_base](CLASSIC_PLAYTEST_RECHECK.md#reproduction).
Prepare scripts using the current `prepare.py`. Keep
`EE_AI_EXP=deposits,spending`. The output names below drop the
`classic_pressure_` prefix. Start with `exe` set to the release
build of `aa31a60a73`.

```bash
set -eo pipefail
forage_score() {
    local label=$1 tag=$2 dir=$3 n
    local -a args=(--label "$tag")
    shift 3
    case $tag in
        twobush) args+=(--module resource.lua --module spears.lua) ;;
        anybush|safeberries) args+=(--module resource.lua) ;;
        *) args+=(--module spears.lua) ;;
    esac
    if [[ $label == berryfull ]]; then args+=(--audit-forage); fi
    for n in "$@"; do args+=(--pair "$dir/selfplan/$n" "$dir/$tag/$n"); done
    python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$work/$label.csv"
    if [[ $label == berryfull ]]; then
        python3 -I "$p/matched_spending.py" "${args[@]}" >"$work/${label}_spend.csv"
    fi
    case $tag in
        anybush|twobush|safeberries)
            python3 -I "$p/forage_pairs.py" --scores "$work/$label.csv" \
                "$dir/selfplan" "$dir/$tag" >"$work/${label}_forage.csv" ;;
    esac
}
group_base eaf883cd64
dir=$work/saves
maps=(813 821 839 851 858 859 863)
games=()
for n in "${maps[@]}"; do
    seat=1
    if [[ $n == 813 || $n == 821 || $n == 863 ]]; then seat=2; fi
    at=
    if [[ $n == 813 || $n == 821 ]]; then at=2340000; fi
    play_pressure "$dir" selfplan "$n" "$seat" 4800 "$at"
    for tag in findmore anybush twobush; do play_pressure "$dir" "$tag" "$n" "$seat" 4800; done
    if [[ -n $at ]]; then
        play_pressure "$dir" onepatch "$n" "$seat" 4800
        for tag in guardlast worklast; do window_pressure stillwork "$tag" "$n" "$seat" "$at" 4800; done
    fi
    if [[ $n == 813 || $n == 821 || $n == 858 ]]; then
        play_pressure "$dir" switchtile "$n" "$seat" 4800
        play_pressure "$dir" lookpatch "$n" "$seat" 1050
        cmp -n "$(wc -c <"$dir/lookpatch/$n/ticks")" "$dir/lookpatch/$n/ticks" "$dir/findmore/$n/ticks"
        grep -m1 'scoutpatch ' "$dir/lookpatch/$n/game.log"
    fi
done
python3 -I tools/classic_ai/territory_rows.py --withdrawals --fishing "${games[@]}" >"$work/retaliate.csv"
forage_score openinghands onepatch "$dir" 813 821
forage_score openswitch switchtile "$dir" 813 821 858
forage_score openingsearch findmore "$dir" "${maps[@]}"
forage_score fullbush anybush "$dir" "${maps[@]}"
forage_score countboth twobush "$dir" "${maps[@]}"
```

Set `exe` to the release build of `7b5928825a`. These comparisons
started while the [conversion cleanup](CLASSIC_CUTTER_LOSSES.md)
was being tested. Reproduce the exact control with `cutclear`.
The shipped gathering code includes the subsequent cleanup in
`militia.lua`.

```bash
dir=$work/food
cp "$work/scripts/cutclear/classic_lua/"{militia,resource}.lua "$base/"
for n in {865..880}; do
    at=
    if (( n%4 == 2 )); then at=2700000; fi
    play_pressure "$dir" selfplan "$n" "$((1+n%2))" 9000
    play_pressure "$dir" safeberries "$n" "$((1+n%2))" 9000 "$at"
done
for tag in selfplan safeberries; do
    play_pressure "$dir" "$tag" 821 2 9000 2700000
    play_pressure "$dir" "$tag" 858 1 9000 2700000
    play_pressure "$dir" "$tag" 1323416794 2 7200 2700000
done
cmp "$dir/selfplan/1323416794/ticks" "$dir/safeberries/1323416794/ticks"
forage_score berryfull safeberries "$dir" {865..880}
forage_score berrysaved safeberries "$dir" 821 858
forage_score berryhigh safeberries "$dir" 1323416794
for tool in forage_pairs granary_pairs matched_spending; do
    python3 -I "$p/${tool}_tests.py"
done
cmp "$work/scripts/safeberries/classic_lua/resource.lua" data/ai/classic_lua/resource.lua
for f in docs/Ai/results/classic_pressure_{retaliate,openinghands,openswitch,openingsearch,fullbush*,countboth*,berryfull*,berrysaved*,berryhigh*}.csv; do
    cmp "$f" "$work/${f#docs/Ai/results/classic_pressure_}"
done
```
