# Can a siege column take a working mine?

**Classic reached the target sooner on some maps. It rarely took
lasting control.** The first trial improved the combined result on
two maps and tied on 22. At the chosen deposit, the twenty-minute
gain averaged 31 metal and the median was zero. The most useful
lead was a repeated change of orders after brief fights.

This report covers experiments. It does not change Classic's default orders.

## What changed

In [Game 7](CLASSIC_GAME_7.md) the human player's outposts made it
hard to keep up with production. The [comparison with the Game 7
reference](CLASSIC_GAME_7_CHECK.md) found several towns with healthy
food, enough iron and little prospect of expanding gold production.

The trial changes an existing Bronze through Industrial attack. It
requires at least two live siege weapons, a known enemy Settlement
or Town Center within six tiles of a gold or iron deposit, no
friendly miners there and a route. Prefer the metal that would take
longer to collect for the next age at current income. Ignore a site
farther from town than the planned objective and leave a column
already headed within eight tiles of the deposit on its way.

After contact the first version keeps closing while the center of
the column makes progress and both the guns and the known building
remain. Existing orders for home defense still take priority. The
planner can do this with a remembered drop-off. It does not read
the opponent's deliveries or know that a mine is staffed. Those
are measurements from the replay.

## The first order on each new map

Compare `98a68bff80` with `3720e23b8a` on 57401–57424. Use one
prior mirror and both replacement seats, Small Continental, Medium,
balanced, random civilizations, Standard Prehistoric, alternating
pairs of Low and High, victory or 300 minutes. The PGO executable,
data and trace settings stayed fixed. All 72 games finished without
a reported error or replay drift.

The [first orders](results/classic_pace_mineorders_starts.csv) match
all 28 changed seats. The first different command was a move, on
the same step in 27 cases and 8.208 seconds later on 57421 P1.
Sixteen targets were gold and twelve iron. Twenty starts kept their
original orders. The first changed move was at minute 74.2 or later.

For each departure we match the same formation and opponent in the
mirror. The two rows for each interval follow only the original
roster, including upgrades. Compare its attacks on the same
specified enemy building. Follow both sides' deliveries at the
same deposit even if the column receives a different order later.

| Minutes after launch | Pairs | Hits on building | Finished by column | Original members lost | Our metal | Enemy metal |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 | 28 | 120 → 144 | 0 → 2 | 45 → 45 | 0 → 0 | 2,427 → 2,412 |
| 5 | 28 | 371 → 992 | 2 → 3 | 300 → 347 | 0 → 0 | 5,386 → 5,238 |
| 10 | 28 | 1,193 → 1,464 | 2 → 5 | 558 → 536 | 162 → 364 | 9,129 → 8,772 |
| 20 | 27 | 1,506 → 1,696 | 4 → 4 | 663 → 664 | 1,092 → 1,743 | 16,212 → 16,029 |
| 30 | 24 | 1,519 → 1,385 | 4 → 4 | 652 → 643 | 2,295 → 3,457 | 21,879 → 22,966 |
| Common end | 28 | 2,072 → 1,870 | 7 → 6 | 701 → 675 | 13,454 → 11,966 | 73,681 → 78,463 |

These are cumulative totals across **complete** pairs. Each row has
its own set of games. At 57402 P1 there were only 13.6 minutes left
in common. The last row includes everything after departure to the
last shared sample, including later battles over the same ground.

Of 27 complete twenty-minute pairs, 24 had enemy deliveries at the
site in the prior five minutes. None had our own. Net metal there
improved in nine, tied in six and fell in twelve. Counting only
loads after an earlier delivery by the same worker on the same
assignment reduces the aggregate gain from 834 to 319. Friendly
miners made subsequent deliveries in seven pairs, up from five.

The column lost 59 guns, down from 60. Its losses at list price
went from 65,315 to 64,805. Within eight tiles of the ore the
opponent lost 454 citizens to our side, up from 418, and military
units worth 48,840, up from 48,205. These nearby losses include
our other forces. At the last sample before twenty minutes, the
mean change in military exchange across the whole map was −259
and the median was −640.

## An order that lasts five seconds

[The orders](results/classic_pace_mineorders_orders.csv) show
25 groups eventually receiving a different target. Twenty switched
within 90 seconds of departure. Of the 23 that had confirmed their
approach at least once before the switch, 18 changed destination
within ten seconds of the last confirmation. The median gap was
5.13 seconds. The infantry can be fighting in place while the
battery is still moving.

As a follow-up, let the nearest live gun count as progress if it
moves closer than its previous best. This compares `4b4c09be2c`
with the first mine version on six **selected** attacks. We
noticed disruption at another gold deposit along the route at
57410 P1 and extended the accounting to all known deposits.

* Over twenty minutes, enemy metal on those sites fell 479 per
  game, 9.2% of prior deliveries. Our own fell by ten. All six
  improved on the difference, with mean +469 and median +308.
  At the assigned deposit one improved, one tied and four declined.
* In 57410 P1 the objective was iron. The column instead destroyed
  towers and a Town Center at a different gold site. Over [the first hour](results/classic_pace_mineorders_route.csv)
  after launch, enemy deliveries there went from 1,710 to 114.
* Across the six, the original columns lost six more guns.
  Their losses rose by 332 resources per game on average, median
  zero. The wider measure was chosen after seeing the route.
  A separate run on fresh maps tests it with that rule set in advance.

## Whole games

Average the two seat differences for each map. Keep the 20 starts
that never used the order. Each player earns +1 for a win, −1 for
a loss and zero while unresolved.

| Minute | Prior wins / losses / open | Trial wins / losses / open | Maps up / tied / down |
| --- | ---: | ---: | ---: |
| 150 | 6 / 6 / 36 | 7 / 6 / 35 | 2 / 21 / 1 |
| 210 | 20 / 20 / 8 | 19 / 17 / 12 | 2 / 22 / 0 |
| 300 | 22 / 22 / 4 | 22 / 19 / 7 | 2 / 22 / 0 |

At 300 the mean score change was +0.0625, median zero. Resampling
the 24 maps 10,000 times gives a 95% interval of 0 to +0.167. The
two-sided sign test gives 0.5. Leaving any one map out gives
+0.022 to +0.065. The two seats on 57417 went from unfinished to
wins. Each of 57413 and 57420 exchanged a win and a loss for two
unfinished games. On 57414 P2 a loss became unfinished.

| At common time | Mean change | Median | Range omitting one map |
| --- | ---: | ---: | ---: |
| Workers | +4.0 | 0 | +1.5 to +7.1 |
| Army | +2.2 | +0.5 | +0.4 to +3.6 |
| Land citizen deaths | −5.8 | 0 | −9.0 to −2.4 |
| Metal delivered | −138 | +119 | −409 to +470 |
| Food delivered | −777 | 0 | −1,253 to +322 |
| Deposits less stores | −476 | 0 | −1,017 to +549 |
| Military exchange | +1,363 | 0 | +830 to +1,760 |
| Exchange adjusted for income less stores | +1,188 | +16 | +325 to +1,706 |

The economic result depends strongly on the map. The army and
citizen figures justify pursuing the attack. The first version
gave up the intended objective too readily to settle on its own.

## Audit the order

Run the [column report](../../tools/classic_ai/mine_columns.py)
on two deposit-traced game logs with the same starting conditions.
The trial needs a `strategy.metal` marker. The reference can use
the prior target. The comparison checks the recorded commands and
samples before departure, the roster and the sites and receipts
already known to the observer.

```sh
python3 tools/classic_ai/mine_columns.py trial.log --player 1 --reference prior.log --minutes 20
```

Freeze gold and iron positions from both players' surveys before
departure and include the assigned deposit. Each contact within
eight tiles counts once at the nearest deposit, with ties broken
by ID. Hits on the exact objective always count there. A building
kill requires the opponent's corresponding loss record and a
lethal hit from its listed attacker on that step. The totals for
towers and drop-offs exclude foundations. The delivery log gives
the store, worker and amount. We attribute metal by the most recent
observed gather assignment, which can include a first load brought
from elsewhere. Site totals can omit unobserved assignments.

* [Games](results/classic_pace_mineorders_games.csv), [outcomes](results/classic_pace_mineorders_outcomes.csv), [paired observations](results/classic_pace_mineorders_effects.csv) and [map statistics](results/classic_pace_mineorders_summary.csv)
* [Columns by interval](results/classic_pace_mineorders_columns.csv), [deposits at twenty minutes](results/classic_pace_mineorders_sites.csv) and [site totals](results/classic_pace_mineorders_districts.csv)

In these tables `objective` compares the first version with the
mirror and `gun_progress` compares the selected follow-up with that
first version. The `worked` totals include deposits with an enemy
delivery in the five minutes before launch. The `other` totals
exclude the assigned deposit from those worked sites. The field
`denied` counts worked sites with no subsequent enemy load after
discarding first loads. It cannot establish permanent control.
