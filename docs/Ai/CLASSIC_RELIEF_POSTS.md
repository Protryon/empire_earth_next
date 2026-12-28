# Where to send the defenders

In [Classic's army manager](../../data/ai/classic_lua/army.lua) the
same group of enemies got **more** attention as it moved away from
a town, until it crossed the search limit. Friendly troops also
provided the most cover just before they went out of reach. The
original ComputeTownThreat calculation already had both effects.

## A guard's reach

Classic measures the distance from the center of each army to the
closest point on the town's bounding box. Starting in Bronze on land
with the jobs economy, use the inside weight multiplied by
`1 − squared distance / squared radius` outside the box. Ignore
armies at or beyond the radius. Use integer arithmetic and round
down only after applying the weight.

| Contribution | Inside weight | Radius |
| --- | ---: | --- |
| Enemy pressure on the town | 2 | 15, 30 or 55 by difficulty |
| Enemy pressure at a guard post | 1.5 | Same as above |
| Friendly cover | 1 | 15 |

Inside defenders count once toward the town. Only defenders outside
also credit a particular post. The town uses the same total army
strength to normalize the result. Ranking enemy players by total
visible strength is unchanged. [Boundary tests](../../tools/classic_ai/town_threat_tests.lua)
walk through all three radii, friendly cover and the legacy modes.

## Why moving sooner backfired

Across 16 games, 51 of 83 land counter groups assigned to relief
had a recorded first task. Of those, 46 took at least ten minutes.
In 21 cases the group had already reported at least 12 members,
a median 394 seconds before the task. Groups can fight at their
rally point. The wait alone cannot establish that a group was idle.

On 3875 group 63 had 38 troops while a separate group was gathering
two guns. An [early release](../../tools/classic_ai/pilots/campaign/aidready.patch)
sent 32 of the defenders to (61, 49) from a town at (44, 32). Four
minutes later it had three. On 3883 a group of 19 left for (61, 61)
from (47, 81). Composite bows accounted for 39 of the player's 46
military deaths in the next five minutes.

[Four pilot games](results/classic_relief_posts.csv) used maps 3875,
3877, 3882 and 3883. The [first ten minutes](results/classic_relief_post_windows.csv)
start at the first changed command or simulation tick. These totals
include all the player's units on the changed maps.

| Change | Changed | Military deaths over 25 tiles away | Civilian deaths | Military exchange |
| --- | ---: | ---: | ---: | ---: |
| Release a formed group earlier | 2 | 17 → 89 | 28 → 34 | +2,585 → −3,260 |
| Limit the search around a distant post | 4 | 84 → 85 | 92 → 71 | −2,665 → −7,955 |
| Add the search limit to early release on the two affected maps | 2 | 34 → 33 | 16 → 32 | −1,245 → −3,055 |
| Change only the weight at the post | 0 | — | — | — |

Reducing that search from 18 tiles to six saved civilians at the
cost of more soldiers dying at home, 34 to 75. Exchange fell on
all four maps. Keep the usual engagement distance and give the
strategy a better estimate of where the threat is.

## Sixteen starts

The [full distance change](results/classic_town_pressure.csv)
moved from five wins, seven losses and four time limits to six
wins, seven losses and three limits. Seven games repeated. All
paired medians were zero. The mean army grew by 6.4 and the mean
number of workers by 2.9. Military exchange fell 515. Adjusting
for the two incomes less wood in storage, it rose 1,003. Average
lead improved by 4,028 excluding stored wood and by 2,821
excluding all wood. Only 233 of the first figure remains after
dropping the largest gain and averaging the other 15 games.

[In the first ten minutes](results/classic_town_pressure_windows.csv)
after the change on nine maps, distant military deaths fell from
216 to 145, deaths at home rose from 16 to 22 and civilian deaths
fell from 130 to 102. Enemy civilian deaths fell from 44 to 36.
Military exchange went from −2,650 to +640. At three minutes the
same trade was still worse by 730.

Civilian deaths averaged 3.6 more over the whole games. On 3886
the new defense had 136 workers at minute 120 against the old
101. Forty minutes later it had four against 76. This one map added
148 deaths and changed from a time limit to a loss. The gains on
3875 and 3882 came with 79 and 98 fewer civilian deaths respectively.

## Both seats on eight fresh maps

[Sixteen more starts](results/classic_town_pressure_pairs.csv)
gave each version five wins, five losses and six time limits. On
3927 a loss and a timeout swapped seats. The change hurt the first
seat on 3920 badly, adding 170 civilian deaths. Across the whole
fresh panel, average deaths rose by 0.4. [After the first change](results/classic_town_pressure_pair_windows.csv)
ten of the 11 changed games had another ten minutes to play.
Distant military losses rose 251 to 284, civilian losses rose 61
to 84 and exchange improved by 5,720. At 20 minutes distant
losses were down 503 to 408. The first panel's immediate decline
in casualties did not repeat.

| Per game across both panels | Mean change | Median | Higher / same / lower |
| --- | ---: | ---: | ---: |
| Workers | +1.7 | 0 | 8 / 15 / 9 |
| Army | +2.6 | 0 | 11 / 12 / 9 |
| Civilian combat deaths | +2.0 | 0 | 7 / 14 / 11 |
| Military exchange | −279 | 0 | 9 / 12 / 11 |
| Exchange adjusted for income less stored wood | +1,276 | 0 | 10 / 12 / 10 |
| Lead less stored wood | +4,941 | 0 | 13 / 12 / 7 |
| Lead excluding wood | +4,070 | 0 | 12 / 12 / 8 |

The distance correction removes a preference for distant threats.
The economic gains hold even after omitting the single largest gain
on each measure. The games give less evidence of a reliable change
in casualties or win rate. There were 24 maps with two seats tested
on the last eight. Treat those seats as related observations.

## Reproduce

Use the [two targeting schedules](CLASSIC_MIXED_TARGETS.md) with
the same split PGO binary and 210-minute limit. On 3872–3887 use
the regular `powderline` opponent at `f0219b91e8`. Compare
`aimtable` at `066eb7ac23` with `nearhull` adding the distance
change. On 3920–3927 use the `queueguard` opponent from the second
schedule, comparing `aimswap` with `hullswap` in both seats.
The two implementations of the same arithmetic replayed all
14,300 ticks of 3875 and 11,376 ticks of 3886 identically.

The [pilot patches](../../tools/classic_ai/pilots/campaign/) are
`aidready`, `postreach` and `hullpost` against the original
`aimtable`. Apply `aidreach` on top of `aidready`. Use the
[distance report](../../tools/classic_ai/pilots/recovery/defense_reach.py)
with the matched panel output, for example

```sh
python3 -IB tools/classic_ai/pilots/recovery/defense_reach.py "$runs" windows.csv pairs.csv
```

The report counts priced military deaths at recorded integer distances
0–16, 17–25, 26 or more, or unknown. It checks the sum against
the whole army bill. A changed simulation tick can precede the
first changed order. Subsequent losses include unrelated fronts.
