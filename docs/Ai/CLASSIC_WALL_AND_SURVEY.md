# Wall crews and extra metal searches on eight more maps

**Keep both decisions experimental.** The wall delay
reduced deaths linked to long repairs again. Other citizens
died more often during the same ten minutes. The extra
survey changed two games on one map and did not bring
a new iron patch to full staffing.

Use the [planned comparison](CLASSIC_ROLL_DEVELOPMENT.md#decisions-with-an-unfavorable-mean)
from Prehistoric on Low Continental maps 1569–1576. Use
Classic against Classic on `21cd0102dd` in the same
alternating seats as the [earlier panel](CLASSIC_ROLL_PANEL.md).
Each rule shares 32 controls with the other. The extra
Copper draws are 0, 1, 5 and 10. Measure each map at the
last sample available across both rules, their controls
and the four draws. Each rule also gives this same cutoff
when scored separately. All three policies had seven wins,
zero losses and 25 unresolved games at 150 minutes. No
extension was needed.

## Does one game change the verdict?

The resource lead is the difference in deliveries after
unit replacement costs. Average draws within each map,
then give each map equal weight. Compare the worst draw
in each policy separately. The median changed pair
includes only orders that differed before the cutoff.

| Resource lead change | Wall delay | Extra search |
| --- | ---: | ---: |
| [Changed](results/classic_roll_hold_again_games.csv) [pairs](results/classic_roll_third_again_games.csv) | 9 / 32 | 2 / 32 |
| Mean | +41 | −324 |
| Median map | 0 | 0 |
| Median changed pair | −766 | −5,178 |
| Mean change in worst draw | −801 | 0 |
| Ordinary draw only | +51 | −5,535 |
| Mean leaving out one pair | −230 to +230 | −1,845 to +1,413 |

Both averages can [change sign for the wall](results/classic_roll_hold_again_influence.csv)
or [the survey](results/classic_roll_third_again_influence.csv)
when a single pair is omitted. Across all 24 development
maps, the [wall mean](results/classic_roll_hold_again_overall.csv)
is +23 and the [survey mean](results/classic_roll_third_again_overall.csv)
is −787. Both map medians are zero. The older games helped
select these rules for another try, so only the eight new
maps test what repeated.

## Why count other citizen deaths?

The trial [withholds a worker](../../tools/classic_ai/pilots/recovery/breachfire.patch)
more than 12 tiles away when a completed wall or gate is
under fire from a visible enemy. The original dispatched
the worker in all nine first disagreements. Replay each
of those controls with [passive notices](../../tools/classic_ai/pilots/recovery/breachwatch.patch)
and require identical ticks and game events after removing
the notices.

For each pair start at the first withheld order. Count
accepted trips and deaths during the next ten minutes,
limited by the common sample. On 1574 with ten extra
draws only 236 seconds remain. Link a death to a repair
when the last accepted job before contact, or before a
related militia recall, matches the worker, target and
order time of an accepted wall repair in that interval.
Count a building only when it was complete and the last
attacker was the other player.

| [First interval](results/classic_roll_hold_again_trips.csv) across nine pairs | Control | Delay |
| --- | ---: | ---: |
| Wall repair orders accepted | 43 | 11 |
| Citizen deaths linked to these trips | 15 | 5 |
| Other citizen deaths | 17 | 36 |
| All citizen combat deaths | 32 | 41 |
| Completed buildings lost | 55 | 53 |
| Completed buildings lost excluding barriers | 41 | 40 |

The other deaths are a residual category, including people
already on their way at the first disagreement. A repair
assignment alone cannot prove what caused a death.
Through the common sample, deaths linked to all wall
repairs fell from 29 to 18. All other citizen deaths in
these nine pairs rose from 533 to 538. The first disputed
wall fell in five controls and four delay games. In the
[original panel](CLASSIC_ROLL_PANEL.md#the-cost-of-waiting-on-a-wall)
it fell in eight controls and twelve delay games. The
short-term crew saving deserves a more targeted test on
the safest approach to a damaged wall. We still lack a
reliable gain for the town as a whole.

## Did scouts turn up useful metal?

[The existing rule](../../tools/classic_ai/pilots/recovery/roll-third.patch)
allows further exploration through Bronze if the town
needs iron or gold and has fewer miners assigned than
three full crews for that resource. Three search orders
changed play on 1570 P2. Within 30 minutes of Copper
across all games, shortened where necessary, reported new
iron sites fell from 26 to 24. Six reached full staffing
under each policy. Neither changed game staffed a new
iron site fully.

| 1570 P2, extra draws | Iron delivered | Gold delivered | Change in resource lead at common sample |
| --- | ---: | ---: | ---: |
| 0 | 2,385 → 2,070 | 2,285 → 2,460 | −44,279 |
| 1 | 2,085 → 2,295 | 2,475 → 2,565 | +33,923 |

The two games together brought 160 more metal. Iron
fell by 105 and gold rose by 265. The early iron gain
in the first panel did not repeat. Check access to
already known sites before changing how long the scout
searches.

## Reproduction

Use the [screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlay functions, including `hold` and `watch`
from the [earlier trials](CLASSIC_ROLL_RETESTS.md#reproduction).
Reuse the same controls for both comparisons.

```bash
campaign_arm third explore all roll-clear roll-third
bank=$work/towns
for n in {1569..1576}; do
    for off in 00 01 05 10; do
        for arm in home third hold; do
            run_game "$bank" "rng$arm$off" "$n" "$((1+n%4/2))" 9000
        done
    done
done
for arm in third hold; do
    if [[ $arm == third ]]; then out=$work/sCheck; module=explore
    else out=$work/wCheck; module=civ; fi
    python3 -I "$p/copper_panel.py" score "$bank" "$out" {1569..1576} --offsets 0 1 5 10 \
        --arm home --arm "$arm:$module" --versus home
    python3 -I "$p/copper_outcomes.py" "${bank}_long" --pair "$bank" "$out/games.csv" home "$arm" --plan > "$out/plan"
    test ! -s "$out/plan"
    python3 -I "$p/copper_stability.py" home "$arm" "$out/games.csv" > "$out/$arm.csv"
    python3 -I "$p/copper_stability.py" home "$arm" docs/Ai/results/classic_roll_panel_games.csv \
        "$out/games.csv" > "$out/overall.csv"
    python3 -I "$p/copper_influence.py" "$out" --games "$out/games.csv" --trial "$arm"
    python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" --orders --base home --roots "$bank"
    python3 -I "$p/copper_battle_losses.py" "$bank" "$out" home "$arm"
    python3 -I "$p/copper_structures.py" "$bank" "$out/games.csv" "$out/structures.csv" --completed
done
out=$work/wCheck
python3 -I "$p/copper_panel.py" repairs "$out" "$out/trips.csv" >"$out/repairs"
while read -r n seat off; do
    run_game "$bank" "rngwatch$(printf '%02d' "$off")" "$n" "$seat" 9000
done < "$out/repairs"
python3 -I "$p/copper_walls.py" "$bank" "$out/trips.csv" --early > "$out/first.csv"
cmp "$work/wCheck/first.csv" docs/Ai/results/classic_roll_hold_again_trips.csv
cmp "$work/wCheck/games.csv" docs/Ai/results/classic_roll_hold_again_games.csv
cmp "$work/wCheck/influence.csv" docs/Ai/results/classic_roll_hold_again_influence.csv
cmp "$work/wCheck/hold.csv" docs/Ai/results/classic_roll_hold_again_spread.csv
cmp "$work/wCheck/overall.csv" docs/Ai/results/classic_roll_hold_again_overall.csv
cmp "$work/wCheck/structures.csv" docs/Ai/results/classic_roll_hold_again_structures.csv
cmp "$work/wCheck/losses.csv" docs/Ai/results/classic_roll_hold_again_losses.csv
cmp "$work/wCheck/casualties.csv" docs/Ai/results/classic_roll_hold_again_casualties.csv
cmp "$work/sCheck/games.csv" docs/Ai/results/classic_roll_third_again_games.csv
cmp "$work/sCheck/influence.csv" docs/Ai/results/classic_roll_third_again_influence.csv
cmp "$work/sCheck/third.csv" docs/Ai/results/classic_roll_third_again_spread.csv
cmp "$work/sCheck/overall.csv" docs/Ai/results/classic_roll_third_again_overall.csv
cmp "$work/sCheck/structures.csv" docs/Ai/results/classic_roll_third_again_structures.csv
cmp "$work/sCheck/losses.csv" docs/Ai/results/classic_roll_third_again_losses.csv
cmp "$work/sCheck/casualties.csv" docs/Ai/results/classic_roll_third_again_casualties.csv
```
