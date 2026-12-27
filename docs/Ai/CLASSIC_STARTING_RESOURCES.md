# Why High starts fell behind

On 13 of 16 maps, the changes since shared dispatch helped more on Low
than on High by the end of the first hour. The median difference between
those gains was 4,215 resources. The two opening economies faced
different problems. On Low, Classic kept more of its workers and inflicted
more damage on the other economy. On High, it bought more soldiers and
lost them even faster.

## Same maps, two resource settings

Repeat the [16 additional starts](CLASSIC_FRESH_STRATEGY.md#replay) with
the starting stock reversed. On each map we can now compare the old and
new player with Low resources, then make the same comparison with High
resources. These are **16 maps**, four games per map. Both sides get the
chosen stock. Classic from `a45d2e32fc` plays the other seat throughout.
The new player is `7a4ffa8308`, before the [scouting pause](CLASSIC_SCOUT_LOSSES.md).

Each cell below gives the mean and median change, measured at minute 60.
The [paired observations](results/classic_opening_resources.csv) also
include minute 45. Deposits capture deliveries to drop sites. The net
lead subtracts both sides' unit replacement costs from their deposits,
then compares the balances. A positive change favors the new player.

| Measure | Low | High |
|---|---:|---:|
| Net lead | +3,007 / +3,396 | −1,506 / −1,163 |
| Deposits | +1,174 / +1,119 | −543 / −409 |
| Enemy deposits | −1,442 / −875 | +215 / −471 |
| Workers alive | +6.4 / +2.5 | −7.1 / −5.5 |
| Citizen combat deaths | −7.1 / −3.5 | +5.6 / +0.5 |
| Enemy citizen combat deaths | +5.8 / +2 | +5.1 / +4 |
| Spending on soldiers | −124 / −238 | +587 / +985 |
| Army alive | −0.8 / +2 | −8.7 / −12 |
| Military exchange | −321 / −290 | −754 / −505 |
| Exchange adjusted for relative income | −34 / −82 | −922 / −977 |

The extra military cost mattered on High. Income-adjusted exchange
worsened on 13 maps. On Low, better income nearly covered the lower
military exchange. The raw figure is still the appropriate one for
comparing the cost of two ways to fight a particular battle.

The difference is already visible at minute 45. On High the new player
had spent 406 more on soldiers and nine more on citizens, yet had 2.6
fewer military units and 2.1 fewer workers. On Low it had spent 377 more
on soldiers and 41 more on citizens, with 4.5 more military units and
5.1 more workers. These are means. Timing, combat and the opponent's
response can all affect the result.

## Where soldiers died

The table counts infantry, archers, cavalry and siege killed by the other
player. Distances come from the integer town distance recorded for the
victim. The counts exclude ships, scouts such as the dog, and losses
with no enemy killer. The military exchange above still charges all
priced military losses.

| Setting and minute | Within 16 tiles | 17–30 tiles | Beyond 30 tiles |
|---|---:|---:|---:|
| High 45 | 65 → 93 | 70 → 78 | 133 → 222 |
| High 60 | 94 → 145 | 126 → 201 | 360 → 434 |
| Low 45 | 30 → 33 | 97 → 43 | 179 → 218 |
| Low 60 | 81 → 71 | 148 → 83 | 316 → 395 |

On High, 89 of the first 125 additional military deaths in those classes
were far from home. The next 15 minutes added 90 extra deaths within 30
tiles while the gap beyond 30 shrank by 15. The new player lost 90 extra
citizens to enemy attacks by minute 60 and killed 81 more enemy citizens.
On Low it lost 113 fewer and killed 93 more.

A distant loss can happen while defending. On 2996, at 1,710,628 ms,
two groups of one and nine defenders were fighting near (53, 41). Their
posts were (33, 44) and (34, 43). Thirty seconds later both groups were
at (63, 52). By 1,770,005 ms the larger group had lost three soldiers
and was fighting near (65, 58). The player had sent no raid. This is a
reason to test [how far a guard pursues](CLASSIC_GUARD_RANGE.md) in Stone.
The distances alone cannot tell us how many other losses followed a pursuit.

## Does spending less on universities help?

The original High maps suggested a building expense. The new player
spent an average of 435 more on buildings by minute 60 across those
24 starts. That pattern changed on the 16 maps with both settings.
On High the mean was 230 less and the median was 503 more. There is
little evidence that one building budget explains the whole gap.

In an [eight-map test](results/classic_opening_college.csv), limit
the normal count-based target for universities to one during Copper.
Keep separate requests and later epochs unchanged. Through 80 minutes
accepted university build orders fell from 45 to 21. Deposits fell
on seven maps and the mean net lead fell by 2,000, with a median
change of −1,231. The player had 8.5 fewer workers and 4.1 fewer soldiers
on average. Keep the existing target.

## Reproduction

Use the frozen [Classic setup and simulator](CLASSIC_FRESH_STRATEGY.md#replay).
Run the original 2984–2999 pairs for 10,800 seconds as `control` and
`gateactual`. For the other pair, change Low to High and High to Low,
keep the same seed and seat, and run for 4,800 seconds as `swapold` and
`swapnow`. From the repository root, set `runs` to the run directory
and use a fresh output path.

```sh
python3 -IB tools/classic_ai/pilots/recovery/starting_resources.py \
    "$runs" opening_resources.csv --labels control gateactual swapold swapnow \
    --seeds $(seq 2984 2999) --minutes 45 60
```

The [comparison](../../tools/classic_ai/pilots/recovery/starting_resources.py)
checks the configuration of each policy across settings, initial unit
state, towns, regions, simulation RNG and update order. It also checks
the original opponent within each pair and equal sample and spending
clocks across all four games. Charges include every spending report
through the last completed interval. The receipt time can trail the
sample by about 30 seconds. We compare only samples reached in all four
games. The different run lengths rule out comparing their final results.

For the university test, use High on 2932, 2942, 2956 and 2999, and Low
on 2947, 2953, 2958 and 2962. Run `7a4ffa8308` as `gate80` against
the original opponent. Replay with
[onecollege.patch](../../tools/classic_ai/pilots/campaign/onecollege.patch)
on the tested seat and score both at 4,800 seconds with
[dispatch_panel.py](../../tools/classic_ai/dispatch_panel.py).
