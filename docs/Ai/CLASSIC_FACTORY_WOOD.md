# Paying for the first siege factory

Classic can put six Catapults on the shopping list for an assault,
pay for another archer and send the soldiers out without a single
gun. The missing purchase on 61015 was the building. A new rule in
[purchasing](../../data/ai/classic_lua/purchasing.lua) protects one
foundation's wood while a land army is hiring siege. Its price comes
from the player's own cost, including any civilization discount.
The order still has to pass the usual construction, site and
affordability checks.

## Fresh comparison

Fixed before the first game of this comparison on 31 December.
Compare `b3af92afa2` against `03e34a4bd8` on 61401–61424,
Prehistoric through victory or minute 300. Use the random
civilizations, balanced Low and High schedule, paid PGO executable,
ordinary Classic permissions and map scoring from the
[release comparison](CLASSIC_RELEASE_COLUMNS.md). Start with a
control with the previous version on both sides, then substitute
the new version in each seat in turn. Keep unaffected cases.
Use the paired map for inference, count unfinished games as zero,
and identify any interrupted simulations.

Measure the times of the first foundation and first accepted gun
order, reporting missing events as well as paired means and medians.
Count land attacks with at least two guns and track what the guns
hit in ten minutes. Check for costs to civilian staffing, fishing
and the next ages. Keep the raw military exchange, the exchange
adjusted for production, deliveries excluding accumulating wood,
worker deaths, surviving force and map results at matched times.
The six earlier examples are selected for diagnosis and do not count
toward the new comparison.

## When to set aside wood

* Use work-based hiring on ordinary land maps from Bronze through
  Industrial. Require at least 16 military units, no home alarm and
  zero current threat strength.
* Require a waiting land attack with a departure size, a missing
  siege slot and an outstanding factory request. Check the tech is
  producible and current, there is no foundation yet and the last
  minute's wood deliveries cover a full foundation.
* During the purchasing pass, defer discretionary orders that would
  leave less than one factory payment. Count the full quantity.
  Continue to consider age orders, the factory itself, citizens,
  settlements, granaries, farms and anything that costs no wood.
  The other spending rules and the actual stock limit still apply.
* Recalculate each turn. Losing the crew's income or the attack order,
  starting construction or facing a threat releases the wood. Log
  `factory.save` once per affected army, including the competing
  purchase. It can record a price check before the next actual
  payment changes. See the
  [budget tests](../../tools/classic_ai/factory_budget_tests.lua).

## How much the queue mattered

The [first 34 substitutions examined](results/classic_pace_factory_workshops.csv)
on the [column release](CLASSIC_RELEASE_COLUMNS.md) contain seven
land attacks with 189 troops across five seats that marched after
ordering the building and before placing it. None had a gun.
The `enough` column uses the nominal 275 wood and serves only to
screen cases. The actual rule picked up a 233 wood price on 61008.

One additional army on 61015 canceled its unfilled slots in the same
step that the first foundation started. It left one second later.
The three attacks went out at 82.4, 86.7 and 94.7 minutes and lost
30, 30 and 23 soldiers respectively in ten minutes. The first gun
order came at 98.2. With the wood protected the factory started
9 minutes 33 seconds sooner. The first attack still went without
guns, but the second sent 40 troops including two guns and lost 18.

## Selected pilot replays

Compare `3098eb7f38` with the single change in `2bf08821c6`
against `2b8e411853` as seat two through minute 113. Include
the five affected seats above and 61009, another delayed factory.
All six [first differences](results/classic_pace_factory_checks.csv)
came at or after a price check. The
[building and research times](results/classic_pace_factory_cases.csv)
use milliseconds. `paid` means the first accepted siege training
order. `deferred` counts diagnostic messages in the pilot, at
most one per step. Changing that to one per army in `2d5ccdcbe6`
[matched](results/classic_pace_factory_traces.csv) all 47,688 state
checks and 63,243 commands and samples against the pilot.
The default also skips the check for an empty army.

| Event | Paired seats | Mean seconds sooner | Median seconds sooner |
| --- | ---: | ---: | ---: |
| First foundation | 6 | 222 | 160 |
| First gun order | 6 | 205 | 172 |
| Dark Ages | 6 | 82 | 39 |
| Middle Ages | 5 | 68 | 101 |

Both versions of 61015 were still waiting for Middle Ages.
All six paid for the first gun earlier. Total
[accepted siege orders by quantity](results/classic_pace_factory_payments.csv)
rose from 43 to 52. Match [formations](results/classic_pace_factory_requests.csv)
to [rosters and hits](results/classic_pace_factory_arms.csv) at the
first march. The table uses complete ten-minute observations.
A surviving soldier can appear on a later march.

| Ten minutes after departure | Previous | Protect wood |
| --- | ---: | ---: |
| Armies observed | 16 | 17 |
| Armies with two or more guns | 8 | 12 |
| Guns with a recorded hit | 24 of 24 | 38 of 38 |
| Guns lost | 14 | 25 |
| Soldiers lost, including guns | 342 of 453 | 313 of 491 |
| Enemy workers killed | 172 | 188 |
| Enemy towers destroyed | 18 | 21 |
| All enemy buildings destroyed | 72 | 65 |

In the [whole-game samples](results/classic_pace_factory_effects.csv)
use `minutes=300` for the common endpoint, here minute 113. Count
flows from the last sample before the first change. Across all
six, living workers rose by 148 and troops by 86. Of 112 fewer
worker deaths, 96 came from 61015. Raw military exchange improved
in five, by a median 1,895. Adjusting for production, it improved
in all six by a median 1,962. Tower counts were unchanged in
three games, up in two and down by one in the sixth.

The `including_stock` comparison on 61005, 61008, 61011 and
61015 used `e8a682482f`. Allow any positive wood income if stock
plus that income covers the foundation. First guns came a median
140 seconds sooner than the original, compared with 148 for
`deliveries` on the same four. The looser rule reduced casualties
but deliveries fell by 1,818 resources per game on average and
the three paired Middle Ages arrivals slipped a median 110 seconds.
The stricter rule increased deliveries by 1,572 and brought Middle
Ages forward a median 101 seconds on those seats. Keep the
production requirement. The pilots cannot establish a win-rate
gain.
