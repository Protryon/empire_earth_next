# Getting to Stone without losing the hunting crew

Classic now borrows up to four woodcutters to pay for Stone. It needs
a pending advance, at least 27 gatherers, enough wood for a dock and
three Stone fishing boats at the player's prices, and a food gap larger
than two minutes of current income. At 30 gatherers that changes the
target from 20 food, six wood and four iron to 24, two and four.
It changes job targets through the usual allocator. No worker receives
a special move order. Paying for Stone ends the request.

The change is on by default in the [spear opening](CLASSIC_SPEAR_OPENING.md).
Use it for the earlier boats and food. The evidence for a lasting
military advantage is weak. In particular, the first settlement can
slip by more than ten minutes.

## How the rule was chosen

The [survey](results/classic_pace_opening_crew_survey.csv) covers 96
Classic games on 65301–65316, 65401–65416 and 65501–65516.
Both sides reached Stone in 95. Using rounded seconds, a lead over
three minutes went 11 wins, three defeats and one unfinished game
for the measured seat. Falling behind by that much went 2–7.
Starting resources, food access, civilizations and raid pressure
can influence both timing and survival.

The first test switched jobs even with a small crew. It got ten of
sixteen seats to Stone sooner but delayed 65504 seat two by 149 s.
Putting cutters on food too soon cost the town a hunt. Requiring
a dozen food workers, extra capacity or vacancies still let that
happen. Keeping room for six hunters alongside the usual 21 food
workers preserved the hunts at 665 and 767 seconds. Stone came 31 s
earlier on that start.

On six selected slow starts the final rule improved five. Then on
one seat per map across the second and third sets it improved 21,
tied four and delayed seven. The mean gain was 26.3 s and the median
24.6 s, ranging from a gain of 96.2 to a delay of 28.7. At 42 minutes
the same 32 starts gained 29 workers, 27 fishing boats, 4,900 food and
1,634 metal in total. They gave up 31 soldiers and 4,202 wood.
Spending fell 3,778 after subtracting stock growth, including wood.

The [92 comparisons](results/classic_pace_opening_crew_tests.csv)
check the common play up to the first different sample or order.
[Jobs](results/classic_pace_opening_crew_jobs.csv),
[differences](results/classic_pace_opening_crew_delta.csv) and
[summaries](results/classic_pace_opening_crew_sums.csv) include the
rejected variants. Time differences in those files are milliseconds,
with a negative arrival difference meaning earlier. The exploratory
runs reuse the original opponent on each map. Read spending as a
paired difference since deposits less remaining stock omit the
starting bank.

## A fresh check on both seats

Use Classic `61eab66638` against itself on 65901–65916, then replace
one seat at a time with `5f57809f3a` on the same PGO simulator.
Eight Low and eight High maps give 48 games, 32 comparisons and
16 independent map pairs. Orders changed in 27 seats on 15 maps.

| First event | Seats with both events | Sooner | Same | Later | Mean change (s) | Median change (s) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Stone | 32 | 20 | 6 | 6 | −27.4 | −25.6 |
| Fishing boat reported | 32 | 21 | 7 | 4 | −31.9 | −30.0 |
| Settlement order | 32 | 2 | 13 | 17 | +172.4 | +14.3 |
| Copper | 32 | 11 | 5 | 16 | −4.6 | +6.1 |
| Bronze | 28 | 12 | 5 | 11 | −0.1 | 0.0 |

Both versions reached Bronze on 30 starts by minute 90, with 28 in
common. Boats use the first positive sample. The settlement event
is a purchase order. These measure different parts of production.
The [timing file](results/classic_pace_opening_crew_timing.csv)
uses milliseconds for events and seconds for changes.

The [windows](results/classic_pace_opening_crew_window.csv) give the
following sums over the 32 paired starts. Workers exclude boats,
metal combines iron and gold, and losses count citizens killed by
the opposing player on land.

| Minute | Workers | Boats | Army | Food | Wood | Metal | Spent | Losses |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 34 | +42 | +24 | +19 | +2,536 | −4,530 | +3,062 | −1,027 | −15 |
| 42 | +76 | +33 | −31 | +5,161 | −3,685 | +2,646 | +1,033 | −15 |
| 60 | +159 | +25 | −27 | +9,276 | −485 | +5,234 | +8,704 | +81 |
| 90 | −59 | −23 | −1 | +29,690 | +14,918 | −2,125 | +52,206 | +377 |

At minute 90 the median change in deaths was zero. Two starts,
65907 seat two and 65901 seat one, account for 251 of the 377
extra deaths. The former reached Stone at exactly the old time.
Eight first settlements slipped by over five minutes. Check which
purchases took their wood before extending the food shift.

At defeat or minute 300 the challengers won 13, lost 15 and hit
the limit four times. Two maps favored the change, three favored
the original and eleven tied. At the last common sample, averaging
both seats per map, median changes were +16 workers, +4 soldiers,
+871 metal and 30.5 fewer citizens killed. Mean and median military
exchange were +1,763 and +8. Adjusting for economic strength gave
+2,252 and −176. These swings do not establish a win rate gain.

[Games](results/classic_pace_opening_crew_games.csv),
[first different orders](results/classic_pace_opening_crew_orders.csv),
[paired samples](results/classic_pace_opening_crew_cases.csv),
[map measures](results/classic_pace_opening_crew_measures.csv) and
[score](results/classic_pace_opening_crew_score.csv) preserve the
full comparison, including the starts that never changed.
