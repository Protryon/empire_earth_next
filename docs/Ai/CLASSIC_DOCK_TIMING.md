# When to clear a blocked fishing launch

**The first boat can make room for the next one.** Both
delays restored fishing on every old stall. The shorter
delay brought in more food and more towns reached Bronze.
A slow launch on a new map also triggered it unnecessarily.
The [first independent screen](CLASSIC_DOCK_FRESH.md)
found two long stalls and one slow launch in 128 openings.

## Does the release still work?

The [single-roll dock study](CLASSIC_DOCK_LAUNCH.md)
found a paid boat stuck behind the town's only fishing
boat. Use the [eight old stalls](CLASSIC_ROLL_DEVELOPMENT.md#unselected-coasts)
as a test of the maneuver. Keep the discovery game
1263 P2 out of the scores. First check the revised code
against the exploratory version in all [nine replays](results/classic_roll_opening_replays.csv).
Each matched all 10,544 ticks and all logged gameplay
events at offset zero.

* Wait for a single fishing boat gathering within six
  tiles of a built dock producing the next boat. Require
  more than two population spaces. Restart the clock if
  the boat, dock or conditions change.
* After [90 seconds](../../tools/classic_ai/pilots/recovery/roll-passage.patch)
  or [180 seconds](../../tools/classic_ai/pilots/recovery/roll-late.patch)
  give that boat one explore order. On success, keep the
  economy from [assigning it again](../../tools/classic_ai/pilots/recovery/roll-leaving.patch)
  through the scheduled delay plus fifteen seconds. AI
  steps can shorten the actual assignment break. Other
  boats are free to gather immediately.
* Check both timers with [Lua tests](../../tools/classic_ai/pilots/recovery/launch_tests.lua),
  including cancellation, a rejected order, reassignment
  and the single-attempt limit. No changes to boat demand,
  costs, launch tiles or pathfinding.

All games start in Prehistoric. The order happens in Stone.
Confirm the initial match against Classic up to that order
and compare offsets 0, 1, 5 and 10 at each policy's own
Copper transition. Moving a boat can alter the date of
Copper and its RNG state. The four rolls share one opening
per policy and count as **one map**. These selected cases
estimate what the AI can do after a stall. They cannot
tell us how common stalls are.

The [longer wait](CLASSIC_ROLL_DEVELOPMENT.md#distinguish-a-slow-launch-from-a-blocked-one)
was chosen after seeing a slow launch on 1300 P1. There
the first regular sample with two boats moved from minute
26 to 25.5 under the 90-second rule. The [three-minute test](results/classic_roll_launch_180_quiet.csv)
left the game identical through minute 150 at offset zero.
Keep that case separate from the eight old stalls and the
fresh test of the longer timer.

## First deliveries

The [90-second games](results/classic_roll_launch_90.csv)
first showed a second boat at minutes 22–29.5 and the
[180-second games](results/classic_roll_launch_180.csv)
at 24–31. The controls took until 49.5–71. These are
regular samples at half-minute intervals. In every trial
the original boat returned to work. Other boats also made
deliveries in the twenty minutes after the command in all
32 games at each delay. None did in the controls at either
matching time. All windows lasted the full twenty minutes.

| Mean deliveries per game | Control at 90 s | Leave at 90 s | Control at 180 s | Leave at 180 s |
| --- | ---: | ---: | ---: | ---: |
| First boat over next 20 min | 252.5 | 222.5 | 250 | 227.5 |
| Other boats over next 20 min | 0 | 340 | 0 | 260 |
| Fish by minute 45 | 245 | 530 | 245 | 433 |
| Fish by minute 60 | 468 | 1,671 | 468 | 1,392 |
| Total food by minute 60 | 7,503 | 9,009 | 7,503 | 8,630 |
| Wood by minute 60 | 3,948 | 4,058 | 3,948 | 4,140 |

The controls are the same games. Only the start of the
twenty-minute window differs. By minute 60 both timers
improved mean fishing deliveries on every map. The
90-second timer raised total food on all eight. The
180-second timer did so on seven.

## Through Bronze and beyond

The [fleet audit](CLASSIC_DOCK_COSTS.md) covers the
additional boat orders and losses at these same clocks.

Count Bronze arrivals by minute 150 and results including
the longer replays. For positions on each map take the
last sample common to that timer and the controls across
all four offsets. This gives different clocks on two maps.
Use each control column only for its own comparison.
All rows after the first two are means per game.

| Measure | Control | [90 s](results/classic_roll_launch_90_spread.csv) | Control | [180 s](results/classic_roll_launch_180_spread.csv) |
| --- | ---: | ---: | ---: | ---: |
| Bronze arrivals | 25 | 31 | 25 | 28 |
| Defeats / unresolved | 4 / 28 | 4 / 28 | 4 / 28 | 2 / 30 |
| Citizens killed | 83.8 | 66.1 | 87.1 | 88.5 |
| Workers left | 108.5 | 125.0 | 106.7 | 118.6 |
| Army left | 34.6 | 44.8 | 34.1 | 40.5 |
| Army losses | 170.4 | 195.0 | 169.3 | 175.0 |
| Buildings | 100.7 | 117.5 | 99.3 | 112.8 |
| Military exchange | +1,702 | −397 | +1,918 | +958 |
| Deposits | 82,424 | 96,644 | 82,249 | 92,273 |
| Opponent deposits | 119,656 | 109,754 | 120,401 | 113,410 |
| Lead after unit losses | −38,454 | −14,846 | −39,471 | −23,236 |

With ordinary draws alone, neither timer added any Bronze
arrivals on balance. The 90-second timer improved the
mean lead on seven maps. The gain was 23,608 per game,
with a whole-map interval of −2,903 to +52,523. The
three-minute timer gained 16,235 on average, with an
interval of −12,015 to +48,308 and four maps worse.
The weakest score per map rose by about 8,100 for both
timers. The worst citizen toll on each map fell by 2.5
on average under the shorter timer and rose by 33.1 under
the longer one. Both cost military exchange.

Follow a one-sided timeout to 300 minutes, requiring every
earlier tick and gameplay event to replay. The two fewer
defeats with the longer timer were both on 1212 P2.
At minute 300, offset one had 96 workers and 30 army
units against 179 and 81. Offset five had 150 workers
and 92 army units against 99 and 31. Both remained
unresolved. The losses at offsets ten on 1075 with the
shorter wait and 1044 with the longer wait also became
losses in the extended controls.

## Reproduction

Use the [screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the campaign overlays. In Bash, run the following
in the same session. Keep any matching prior runs. For
standalone behavior checks run `lua "$p/launch_tests.lua" "$scripts/rngpassage00" 90000` and repeat with `rnglate00`
and `180000`. The script uses the Lua debug library to test
the assignment step.

```bash
campaign_arm berth spears all roll-berth
campaign_arm leave econ all roll-depart
for off in 00 01 05 10; do
    cp -R "$scripts/rngberth$off" "$scripts/rngdepart$off"
    cp "$scripts/rngleave$off/econ.lua" "$scripts/rngdepart$off/"
done
campaign_arm passage spears all roll-passage
campaign_arm late spears all roll-passage roll-late
campaign_arm yield econ all roll-leaving
for off in 00 01 05 10; do
    for arm in passage late; do
        cp "$scripts/rngyield$off/econ.lua" "$scripts/rng$arm$off/"
    done
done
port=$work/shore
old=(1212 1210 1075 1044 949 971 1090 1088)
for n in 1263 "${old[@]}"; do
    seat=2
    if ((n == 1090)); then seat=1; fi
    run_game "$port" rngdepart00 "$n" "$seat" 9000
    run_game "$port" rngpassage00 "$n" "$seat" 9000
    if ((n == 1263)); then continue; fi
    for off in 00 01 05 10; do
        run_game "$port" "rnghome$off" "$n" "$seat" 9000
        run_game "$port" "rnglate$off" "$n" "$seat" 9000
        if [[ $off != 00 ]]; then run_game "$port" "rngpassage$off" "$n" "$seat" 9000; fi
    done
done
for arm in home late; do run_game "$work/ocean_full" "rng${arm}00" 1300 1 9000; done
coast() { python3 -I "$p/copper_coasts.py" "$@"; }
coast verify "$port" 1263 "${old[@]}" > "$work/exactCoast.csv"
coast full "$work/ocean_full" 1300 --policy late --zero --longer "$work/ocean_long" > "$work/late1300.csv"
for arm in passage late; do
    coast full "$port" "${old[@]}" --policy "$arm" --plan > "$work/$arm.plan"
    while read -r n seat i variant; do
        printf -v off '%02d' "$i"
        run_game "$work/shore_long" "rng$variant$off" "$n" "$seat" 18000
    done < "$work/$arm.plan"
    name=$arm
    if [[ $arm == passage ]]; then name=sea; fi
    coast full "$port" "${old[@]}" --policy "$arm" --longer "$work/shore_long" > "$work/${name}Old.csv"
    python3 -I "$p/copper_seats.py" home "$arm" "$work/${name}Old.csv" --offsets 0 1 5 10 \
        --extra fish_45 fish_60 food_60 wood_60 first_food other_food boats_delivering > "$work/${name}Spread.csv"
done
cmp "$work/exactCoast.csv" docs/Ai/results/classic_roll_opening_replays.csv
cmp "$work/seaOld.csv" docs/Ai/results/classic_roll_launch_90.csv
cmp "$work/seaSpread.csv" docs/Ai/results/classic_roll_launch_90_spread.csv
cmp "$work/lateOld.csv" docs/Ai/results/classic_roll_launch_180.csv
cmp "$work/lateSpread.csv" docs/Ai/results/classic_roll_launch_180_spread.csv
cmp "$work/late1300.csv" docs/Ai/results/classic_roll_launch_180_quiet.csv
```
