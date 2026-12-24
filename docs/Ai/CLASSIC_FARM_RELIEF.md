# Does the granary need the guard?

**In one repeated fight, yes.** On 1728, seven soldiers sent directly
to a granary saved local workers and farm plots, and the rest of the
army stayed stronger. A standing order to repeat that move across
16 maps called troops away from other positions with mixed results.

## One fight with eleven continuations

[The outpost order](CLASSIC_FRONTIER_AID.md) left group 18 at
(55, 80) when a remote construction site lost its crew. Use that
released behavior, `postgoal`, as the control. In `farmguard` the
same refusal also checks for an undefended granary inside our claim.
A free land guard within 36 tiles can respond. Here it picked
(70, 72) where nine enemy soldiers were visible. The group was
last seen 22.83 tiles away. All eleven versions kept the same
seven troops through the decision at 6,049,754 ms. In each pair,
make zero to ten extra draws immediately before this call. Verify
the full opening, matching draws and first changed command. The
one-hit-point outpost fell at 6,065,543 ms in all 22 games.

The [local counts](results/classic_farm_relief_district.csv) include
completed buildings lost within twelve tiles of the order and land
citizens killed there by the enemy. Food sites are granaries or
farms. Use the exact same center and time window in the control.
These are totals across eleven versions of **one start**.

| Since order | Local buildings lost, old → new | Food sites lost | Local citizen deaths | Groups seen within 12 |
| --- | ---: | ---: | ---: | ---: |
| 2 min | 55 → 44 | 44 → 33 | 0 → 0 | 1 → 11 |
| 10 min | 74 → 44 | 63 → 33 | 23 → 0 | 2 → 11 |
| 20 min | 85 → 60 | 65 → 43 | 47 → 29 | 5 → 11 |

At ten minutes the whole town lost 63 buildings instead of 100.
Thirty of the 37 saved buildings were in that circle. All eleven
had a bigger [armed land force](results/classic_farm_relief_forces.csv)
and more [deposits](results/classic_farm_relief_after.csv).
The mean increase was 11.8 troops and 822 resources. The medians
were ten and 908. Military exchange improved in all eleven at
two minutes and ten at ten minutes. A disbanded group can have
surviving members. The table counts the first sampled visit, so
it can miss a short crossing.

At [150 minutes](results/classic_farm_relief_games.csv) the
replacement-adjusted deposit lead improved in nine of eleven,
by 11,127 on average and 11,693 at the median. Our citizen
deaths fell by 10.7 per game on average, five at the median.
The enemy lost more citizens in every replay. None had ended.

### What happened later

[Extend the unmodified draw](results/classic_farm_relief_finish.csv)
to 300 minutes. Verify 10,544 earlier samples of the simulation
and 66,105 or 68,911 events respectively. Neither game ended.
The control had 129 workers to 126. The trial had 61 to 129.
The early advantage did not prevent a different problem later.

From minute 250 to the end in the trial, 346 on-map citizens
died to the opponent. Marines killed 320 of them. Of the 346,
251 were moving at death. At least 113 had tree 642 as the
target of their last observed individual gather order with
no subsequent individual work or move command seen. A group
command or the engine can change a worker's job. This is a
clue to the repeated exposure.

At 15,108,308 ms the AI reported `cutters.offer`, `tree=642`
and `dest=0` with 31,751 wood. It knew the approach had been
costly and had found no safer alternative. Over that interval
there were 205 such offers for tree 642. Offers can repeat
within one worker's lifetime. The [existing fallback](CLASSIC_CUTTER_LOSSES.md)
still accepts the original tree. Test the surplus exception
separately on the same history to avoid conflating the two fights.

## What generalizes?

Each eight-second defense pass in `fieldpost` looks for at least
three armed enemies near a completed granary inside the claim.
A land guard must have arrived at its current assignment, be free
of a town commitment and be within 36 tiles. Skip a site with an
existing post within six tiles. Run one ordinary draw on 1713–28.
Four games changed. At 20 minutes those games saved 22 buildings
overall, lost seven fewer citizens and had 46 more armed land
troops. At the final paired sample the 16 games averaged −94 lead
with median zero. Twelve additional citizens died and enemy deaths
rose by 26.

* On 1717, 18 soldiers advanced toward four seen at the granary.
  After coming close to the site the group was observed 19.42
  tiles away. All 18 were lost.
* On 1721 seven soldiers went against nine. The group was gone
  within a minute but the AI lost fewer buildings.
* On 1724 the initial order used one guard against three enemies.
* On 1728 the same seven went to the same granary 32.832 seconds
  earlier, with five enemies already in sight. Seven fewer buildings
  and three fewer citizens were lost locally over ten minutes.

Replay the four active games with two changes in isolation. Restrict
pursuit to the granary radius except when the target can attack a
citizen (`fieldlimit`). Or require three troops and at least half
the visible enemy count (`fieldforce`). The latter can choose a
different group. All lead figures below use the same four starts.
The casualty and building columns sum the twenty minutes after
the first order.

| Trial | Local deaths | Local buildings lost | Total change in our citizen deaths | Change in our building losses | Mean lead change at last sample |
| --- | ---: | ---: | ---: | ---: | ---: |
| postgoal | 7 | 24 | 0 | 0 | 0 |
| fieldpost | 19 | 21 | −7 | −22 | −375 |
| fieldlimit | 7 | 15 | +23 | −26 | −560 |
| fieldforce | 20 | 21 | −2 | −21 | −6,462 |

On 1717, limiting pursuit reduced the farthest observed excursion
to 12.81 tiles, but lost all 18. On 1724, requiring more soldiers
drew twelve from 25.46 tiles away and lost ten within ten minutes.
Check the source post as well as the destination before expanding
these orders. See [first calls](results/classic_farm_order_district.csv),
[window measurements](results/classic_farm_order_details.csv),
[games](results/classic_farm_order_games.csv) and
[summary](results/classic_farm_order_totals.csv).

## Reproduction

Use the [same build and controls](CLASSIC_FRONTIER_AID.md)
and [overlay recipes](CLASSIC_ROLL_DEVELOPMENT.md). Add
`--farmguard` and the path to the changed `army.lua` when
preparing the case scripts. Set `p` to `tools/classic_ai/pilots/recovery`,
`bank` to the game directory and `out` to a new output directory.

```bash
python3 -I "$p/copper_foundation.py" measure "$bank" "$out/local" {0..10} \
    --reference postgoal --trial farmguard
python3 -I "$p/copper_district.py" "$bank" "$out/local"
python3 -I "$p/copper_guarding.py" "$bank" "$out/ordinary" fieldpost {1713..1728}
python3 -I "$p/copper_district.py" "$bank" "$out/ordinary"
```

Use the same commands with `fieldlimit` or `fieldforce` on the four
maps above. For detailed summaries run the two window readers and
`copper_pressure_results.py` as in the [guard trials](CLASSIC_GUARD_DECISIONS.md).
Use the `follow` check in `copper_scores.py` on the two ordinary-draw
runs before reporting their extended outcomes.
