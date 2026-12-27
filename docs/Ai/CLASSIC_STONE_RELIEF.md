# How much Copper money should an emergency defense spend?

Classic keeps its [normal Copper timer](CLASSIC_COPPER_TIMING.md).
A severe raid can leave a town saving for Copper with very few soldiers.
Two purchases saved many workers on 2946. The same policy cost
workers elsewhere, especially in two subsequent games. All changes
on this page are experiments. The default still allows relief purchases
from Copper onward.

## Screening the idea

All trials start in Prehistoric against the same Classic opponent.
Compare the same player and seat at minute 80. Columns give paired
means over all listed maps, including unchanged games. Net is the
change in resource advantage after recorded capital losses.
Deaths count our land citizens lost to combat.

| Rule | Maps | Net | Raw military exchange | Deaths | Soldiers alive |
|---|---:|---:|---:|---:|---:|
| [Wait up to five minutes before saving](results/classic_stone_wait.csv) | 4 | −1,553 | −776 | −14.3 | −0.5 |
| [Allow another relief unit type](results/classic_stone_alternate.csv) | 6 | −2,067 | −108 | +2.8 | −10.3 |
| [Use an existing defender request](results/classic_stone_queued.csv) | 6 | +1,136 | +537 | +0.2 | +2.8 |
| [Protect food for two more citizens](results/classic_stone_floor.csv) | 6 | +1,746 | +240 | −8.5 | +4.7 |
| [Require a long food shortage](results/classic_stone_food.csv) | 6 | +2,757 | +636 | −16.7 | +10.7 |
| [Same rule on four other maps](results/classic_stone_food_next.csv) | 4 | −684 | −128 | −6.0 | +1.5 |
| [Strict limit on eight fresh maps](results/classic_stone_relief_next.csv) | 8 | −2,496 | −144 | +8.5 | −5.9 |

Protecting the next two citizens looked effective on average. But 2946
lost 99 fewer people and 2954 lost 52 more. With [one, five and ten
extra random draws](results/classic_stone_floor_draws.csv), 2946 saved
65–112 citizens and 2954 lost 15–36 more. On 2954 the town was waiting
for gold. The next trial required the food needed for Copper to exceed
current food plus three minutes of income.

The strict version also checked that the reserve was the reason a
purchase failed. It allowed only existing requests while the town was
under attack, had fewer than four troops, saw a stronger threat and
had no military unit in production. It could fund at most eight emergency
units in Stone. In the eight fresh games only 2973 and 2980 changed.
Both got worse.

## Random draws and longer games

On each of the six affected maps, add one, five or ten random draws
in both policies at the first qualifying threat. The draws happen before
a potential purchase. They do not guarantee a purchase. The control
and trial used the same trigger timestamp and matched all checks before
the trigger. There are six independent maps here, with three repeats per
map. An improvement on all three draws is still evidence from one map.

| Comparison | Net mean | Net median | Positive pairs | Deaths mean | Deaths median |
|---|---:|---:|---:|---:|---:|
| [60 minutes, extra draws](results/classic_stone_relief_60.csv) | +691 | +455 | 11/18 | −7.6 | 0 |
| [80 minutes, extra draws](results/classic_stone_relief_80.csv) | +63 | +902 | 10/18 | −6.2 | +6 |
| [Full games, original draws](results/classic_stone_relief_full.csv) | −2,064 | −8,037 | 2/6 | +28.8 | +40.5 |

The 12 repeats on the first four affected maps had a median gain
of 3,499 at minute 80. All six repeats on the two additional maps
lost ground. In the longer games one loss became a time limit, two
limits became losses and two defeats came sooner. The controls had
three losses and three time limits. The trial had four losses and two
limits. None won. Although the average military exchange rose by
853 raw and 1,325 adjusted for income, the median town had 50 fewer
workers and eight fewer troops. That is a poor trade in these towns.

## Replaying the trials

Use the Copper study's PGO binary and `2522330964` scripts. The two
seats and resource settings stay fixed inside each pair. Even seeds
use player one and odd seeds player two. In each 80-minute table the
first game of each pair of maps has high resources and the second
has low resources. In the waiting experiment, 2940 also starts high.
For repeats and longer comparisons retain the original setting of each
map. The six long games use high resources on 2946, 2933, 2972 and
2980, and low resources on 2977 and 2973.

The [trial patches](../../tools/classic_ai/pilots/campaign/) apply to
disposable script copies. Start with `stonewait`, `stonealt` or
`stonequeue`. For the last approach apply `stonefloor`, `stonefood`
and `stonerescue` successively after `stonequeue`. Apply `offprobe1`
to the control, `onprobe1` after `stonefloor`, or `earned1` after
`stonerescue` for the matched draws. Change the loop bound and printed
count together for five and ten draws. Score `dispatch_panel.py` at
3,600 and 4,800 seconds for repeats. Run the long games without the
draw hooks to 10,800 seconds or game end. Score at the common cutoff
and use each game's own outcome for the result.
