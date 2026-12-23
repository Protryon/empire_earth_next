# Clearing the dock on 128 fresh maps

**Keep the 90-second rule experimental.** It freed two
long stalls. On the third map, the second boat would have
appeared almost immediately. Moving the first boat changed
a game that needed little help and the town fared much worse.

We used the [registered screen](CLASSIC_ROLL_DEVELOPMENT.md#unselected-coasts).
On the [128 openings](results/classic_roll_coast_90_screen.csv)
the rule acted three times (2.34%). The other 125 pairs
matched through the end of the short comparison. The
denominator includes every assigned player, even a town
without a working dock. These are Low resources on Small
Continental, random civilizations and Classic against
Classic from Prehistoric. At 75 minutes we stop looking
for new triggers.

## What changed at the dock?

The first two columns of times show the first half-minute
reports with at least two and at least three fishing boats.
All results run from the original to the 90-second rule.

| Map | Two boats, minutes | Three boats, minutes | Fish delivered by minute 60 | Total food by minute 60 | Copper, minutes |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1300 P1 | 26 → 25.5 | 30 → 29.5 | 2,080 → 2,440 | 9,773 → 9,839 | 49.46 → 50.56 |
| 1307 P2 | 62.5 → 24 | 63 → 44 | 420 → 1,640 | 7,988 → 9,350 | 48.60 → 53.04 |
| 1376 P1 | 58 → 27.5 | 58.5 → 45 | 500 → 1,380 | 6,636 → 8,273 | 65.58 → 53.90 |

Every pair had 20 minutes of observation from the order.
In that window on 1300 the first boat delivered 200 food
in both games, and the rest of the fleet delivered 700
either way. On 1307 the first boat gave up 20 food and
the others brought in an extra 200. On 1376 the first
gave up 60 and the others earned an extra 260. By the
75-minute cutoff the original player on 1300 had lost
ten fishing boats to warships. The other five games had
no boat losses. This [corrected count](CLASSIC_DOCK_COSTS.md)
uses the naval worker events.

## Does it hold across Copper rolls?

We [followed all three](results/classic_roll_coast_90_games.csv)
through 150 minutes at offsets 0, 1, 5 and 10. The
offset-zero replays matched their first 75 minutes.
The move happens in Stone, so each side has a separate
Copper transition. The four rolls share one opening per
policy. All 24 games reached the time cap. There were no
one-sided timeouts to extend.

| Map | Bronze arrivals | Land citizen combat deaths | Troops left | Change in deposits after losses vs enemy |
| --- | ---: | ---: | ---: | ---: |
| 1300 | 4 → 3 | 123 → 481 | 117 → 105 | −79,966 |
| 1307 | 4 → 4 | 322 → 161 | 54 → 155 | +36,374 |
| 1376 | 4 → 3 | 341 → 263 | 16 → 87 | +99,031 |

All figures in that table are totals over four rolls. With
ordinary draws alone the rule saved 26.7 citizens per game
on average. The [four-roll mean](results/classic_roll_coast_90_spread.csv)
cost 9.9. The mean change in advantage was +4,620, with the
whole-map bootstrap interval spanning −19,992 to +24,758.
The average of each map's lowest score fell by 31,633.
Three active maps are too few to pin down long-run strength.
The added fishing on two maps is directly observable.
The later casualties also depend on what happened after
the opening changed.

## Waiting longer

We [replayed those openings](results/classic_roll_coast_90_revisit.csv)
with the [three-minute delay](CLASSIC_DOCK_TIMING.md).
On 1300 the order disappeared. On 1307 and 1376 the
second boat appeared by minutes 26 and 29. Those towns
delivered 1,560 and 1,840 fish by minute 60. We chose the
longer wait after inspecting 1300. These three games
cannot serve as an independent test of the new delay.
Use 1417–1544 for that comparison.

## Reproduction

Start with [the campaign setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlays. Reuse matching runs from the
[timing study](CLASSIC_DOCK_TIMING.md#reproduction) or use a
fresh workspace. Run the following in Bash. Each command
in a batch of games is independent. Keep the scoring
steps after their games and rerun any incomplete trial
from the same start. A temporary storage limit interrupted
the original batch. We reran every affected configuration
before scoring.

```bash
campaign_arm passage spears all roll-passage
campaign_arm late spears all roll-passage roll-late
campaign_arm yield econ all roll-leaving
for off in 00 01 05 10; do
    for arm in passage late; do
        cp "$scripts/rngyield$off/econ.lua" "$scripts/rng$arm$off/"
    done
done
coast() { python3 -I "$p/copper_coasts.py" "$@"; }
for n in {1289..1416}; do
    seat=$((1 + n%4/2))
    for arm in home passage; do run_game "$work/ocean" "rng${arm}00" "$n" "$seat" 4500; done
done
for i in {0..7}; do
    start=$((1289+16*i))
    coast screen "$work/ocean" $(seq "$start" "$((start+15))") > "$work/ocean$i.csv"
done
coast join "$work/oceanAll.csv" "$work/ocean"{0..7}.csv > "$work/coasts"
active=()
while read -r n seat; do
    active+=("$n")
    run_game "$work/ocean" rnglate00 "$n" "$seat" 4500
    for off in 00 01 05 10; do
        for arm in home passage; do
            run_game "$work/ocean_full" "rng$arm$off" "$n" "$seat" 9000
        done
    done
done < "$work/coasts"
coast screen "$work/ocean" "${active[@]}" --policy late > "$work/compareLate.csv"
coast join "$work/compareLateChecked.csv" "$work/compareLate.csv" --policy late
coast full "$work/ocean_full" "${active[@]}" --prior "$work/ocean" --plan > "$work/oceanFinal.plan"
while read -r n seat i arm; do
    printf -v off '%02d' "$i"
    run_game "$work/ocean_long" "rng$arm$off" "$n" "$seat" 18000
done < "$work/oceanFinal.plan"
coast full "$work/ocean_full" "${active[@]}" --prior "$work/ocean" \
    --longer "$work/ocean_long" > "$work/oceanFinal.csv"
python3 -I "$p/copper_seats.py" home passage "$work/oceanFinal.csv" --offsets 0 1 5 10 \
    --extra fish_45 fish_60 food_60 wood_60 first_food other_food boats_delivering > "$work/oceanSpread.csv"
cmp "$work/oceanAll.csv" docs/Ai/results/classic_roll_coast_90_screen.csv
cmp "$work/oceanFinal.csv" docs/Ai/results/classic_roll_coast_90_games.csv
cmp "$work/oceanSpread.csv" docs/Ai/results/classic_roll_coast_90_spread.csv
cmp "$work/compareLateChecked.csv" docs/Ai/results/classic_roll_coast_90_revisit.csv
```
