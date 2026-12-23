# What the stronger rolls did in Copper

**The route of one frigate explains an early gap on 1240 P1.**
Ordering it toward unexplored water near home reproduced the
stronger roll's 22-boat fleet on the weaker roll. It even kept
a town alive that previously ended with no citizens. On 1235
P2 the same change hurt a strong start. Keep it experimental.

## Reading the first half hour

Rank the [four ordinary Classic games](CLASSIC_ROLL_PANEL.md)
on each map by deposits after unit losses relative to the opponent,
at the last sample shared with the rest of that panel. This selects
the extremes **after** seeing the outcome. The AI has no access to
the ranking. Average tied extremes on the same map. Give each of
the 15 towns that reached Copper one vote. On 1234 that player
never got there, so all four runs remain in the [history](results/classic_roll_growth_paths.csv)
with blank Copper measurements.

| [Average on stronger and weaker rolls](results/classic_roll_growth_tails.csv) | After 10 minutes | After 30 minutes |
| --- | ---: | ---: |
| Workers | 103.0 vs 105.1 | 135.8 vs 123.5 |
| Enemy workers | 102.1 vs 103.9 | 117.2 vs 135.7 |
| Army | 28.5 vs 28.5 | 39.6 vs 33.5 |
| Gold workers | 18.7 vs 17.9 | 19.4 vs 18.1 |
| Iron workers | 16.2 vs 14.8 | 16.9 vs 16.0 |
| Boats | 11.9 vs 10.5 | 11.3 vs 10.0 |
| Food from fish | 817 vs 785 | 2,240 vs 2,025 |
| Food gathered | 2,290 vs 2,217 | 8,476 vs 7,350 |
| All resources gathered | 6,242 vs 6,174 | 22,119 vs 21,056 |
| Soldiers sent on raids | 12.7 vs 10.2 | 57.4 vs 31.5 |

Count payments, deliveries and departures in the exact elapsed
window. Use the preceding half-minute sample for the town's stock,
crews and workforce. A soldier can go on several raids. The
largest number of Copper troops paid for at one producer in two
minutes was higher on eight maps and lower on two by minute ten.
That measures purchases. There may already be units in the queue,
and some can finish during that window.

The more successful town had more workers on 12 maps and fewer
enemy workers on 13 after half an hour. It sent more raiders on
only six. On 1235 the weaker roll paid for 26 Bowmen and had
four raids end in flight in 20 minutes. The stronger one paid
for five Macemen, had 17 unaffordable attempts, added nine fishing
boats and sent no raids in that time. At minute 30 the stronger
town had 134 workers against 102, and delivered 3,180 fishing
food against 1,580. These examples suggest testing both military
spending and target selection separately. They give no reason to
force the same army composition in every game.

## Could a larger order fix it?

After ten minutes the stronger roll had more boats on four maps
and fewer on none. On 1240 the weaker roll still had nine boats
and 2,132 wood while the stronger one had 22 boats and 651 wood.
In [eight selected games](CLASSIC_ROLL_DEVELOPMENT.md#build-up-fishing-during-copper)
we tried ordering a boat even when all citizens had jobs, or when
wood could cover four boats and the usual request was inactive.
Both still required spare capacity in the local fishing estimate.

| [Eight games per rule](results/classic_roll_growth_orders.csv) | Usual | All citizens busy | Spare wood |
| --- | ---: | ---: | ---: |
| Games with an extra request | 0 | 1 | 4 |
| Extra requests | 0 | 1 | 8 |
| Fishing boats paid for | 294 | 274 | 305 |
| Fishing boats lost | 217 | 205 | 231 |
| Fishing food | 63,160 | 63,600 | 62,520 |
| Citizen combat deaths | 868 | 801 | 818 |
| Workers left | 773 | 801 | 794 |
| Army left | 327 | 327 | 275 |
| Deposits | 667,644 | 672,224 | 665,736 |
| Lead after losses | −197,173 | −198,047 | −210,846 |

On 1233 the spare wood rule added 2,360 fishing food on one
roll and lost 2,480 on the other. Neither rule ordered an extra
boat on the weak roll of 1240 until minute 86.3. The [first half
hour](results/classic_roll_growth_opening.csv) and the demand
replays explain why.

## Which way did the ship go?

The [passive checks](results/classic_roll_growth_scout.csv)
recorded frigate 16777910 receiving an exploration order at
71.61 minutes on both rolls of 1240, from (77,27) near the
town at (68,31). At that point the player had nine fishing
boats and a target of two. On offset zero the frigate's first
recorded hit was on a target at (33,41). On offset five it
was at (79,69). An enemy's hit location is only a clue to
the course the ship took.

An [initial survey](results/classic_roll_growth_deep.csv) required
a known water tile on the same sea with no land region. The
first frigate had 95 charted water samples near town, zero
satisfying both tests. This version never changed an order in
eight games. The [demand windows](results/classic_roll_growth_deep_windows.csv)
show the two unmodified fleets diverging.

Shallow water [can have both region IDs](../../crates/ee_sim/src/astar/path_area_kind.rs).
[Allowing it](../../tools/classic_ai/pilots/recovery/roll-shoals.patch)
kept the check for a known tile on the same sea. This changed
three games. On 1240 the same frigate moved to (64,15) on
both rolls, then returned to normal exploration. The probe
used the player's own chart, with no access to unseen fish.

| [Ten minutes from the order](results/classic_roll_growth_survey_windows.csv) | Target peak | Boats at last check | Fishing food |
| --- | ---: | ---: | ---: |
| 1240 P1 offset 5 | 4 → 22 | 9 → 22 | 560 → 920 |
| 1240 P1 offset 0 | 22 → 22 | 22 → 22 | 940 → 960 |
| 1235 P2 offset 5 | 20 → 20 | 18 → 14 | 900 → 740 |

At five minutes the weak roll already had 17 boats against
nine, but just 20 more food delivered. At the [shared sample](results/classic_roll_growth_survey.csv)
it had 103 workers instead of zero, fishing food rose from
7,970 to 10,324, and the town reached Bronze at minute 125.4.
The other roll of 1240 now missed Bronze and lost 56 extra
citizens. On 1235 P2 the town lost twelve boats against zero,
and its army fell from 125 to 60. Across the eight games the new
route added 3,115 fishing food, with 71 fewer citizen deaths,
but the total lead after losses fell by 50,891. Each policy had
one loss and seven unfinished games at minute 150. Only one
map provided a direct improvement in discovery and food.
The [condition for expanding this trial](CLASSIC_ROLL_DEVELOPMENT.md#which-direction-does-the-first-frigate-explore)
was not met.

## Reproduction

Start with the [first screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the campaign overlays. Reuse the 64 original controls
of the panel if available. Add 42 games, including two passive
explorer checks and eight passive demand checks. The reader
compares the passive controls against the originals tick for tick.
On the four development maps the investment and survey comparisons
each use one common clock across their policies and selected rolls.

```bash
for arm in busy oars demand; do campaign_arm "$arm" econ all "roll-$arm"; done
campaign_arm channels explore all roll-channels
campaign_arm soundonly explore all roll-soundings
campaign_arm shoalonly explore all roll-shoals
for off in 00 01 05 10; do
    for pair in soundings:soundonly shoals:shoalonly; do
        target=$scripts/rng${pair%:*}$off
        cp -R "$scripts/rngdemand$off" "$target"
        cp "$scripts/rng${pair#*:}$off/explore.lua" "$target/"
    done
done
bank=$work/path
for n in {1225..1240}; do
    seat=$((1 + n % 4 / 2))
    for off in 00 01 05 10; do
        run_game "$bank" "rnghome$off" "$n" "$seat" 9000
    done
done
for pair in 1228:05 1228:10 1233:00 1233:10 1235:00 1235:05 1240:00 1240:05; do
    n=${pair%:*}
    off=${pair#*:}
    seat=$((1 + n % 4 / 2))
    for arm in busy oars demand soundings shoals; do
        run_game "$bank" "rng$arm$off" "$n" "$seat" 9000
    done
    if [[ $n == 1240 ]]; then run_game "$bank" "rngchannels$off" "$n" "$seat" 9000; fi
done
table=docs/Ai/results/classic_roll
python3 -I "$p/copper_growth.py" "$bank" "${table}_panel_games.csv" "$work/growthPath.csv" --summary "$work/growthTail.csv"
python3 -I "$p/copper_invest.py" "$bank" "$work/growFirst" selected
python3 -I "$p/copper_soundings.py" "$bank" "$work/chart" --channels "$work/channels.csv"
python3 -I "$p/copper_soundings.py" "$bank" "$work/shallow" --policy shoals
cmp "$work/growthPath.csv" docs/Ai/results/classic_roll_growth_paths.csv
cmp "$work/growthTail.csv" docs/Ai/results/classic_roll_growth_tails.csv
cmp "$work/growFirst/games.csv" docs/Ai/results/classic_roll_growth_orders.csv
cmp "$work/growFirst/opening.csv" docs/Ai/results/classic_roll_growth_opening.csv
cmp "$work/chart/games.csv" docs/Ai/results/classic_roll_growth_deep.csv
cmp "$work/chart/windows.csv" docs/Ai/results/classic_roll_growth_deep_windows.csv
cmp "$work/channels.csv" docs/Ai/results/classic_roll_growth_scout.csv
cmp "$work/shallow/games.csv" docs/Ai/results/classic_roll_growth_survey.csv
cmp "$work/shallow/windows.csv" docs/Ai/results/classic_roll_growth_survey_windows.csv
```
