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

## Results on 24 new maps

All 72 games completed without a simulation error or replay drift.
At minute 300 the new version had **19 wins, 21 losses and 8 still
playing**. It did better across both seats on one map and worse
on three, with 20 ties. The purchase rule worked more often than
the selected problem recurred.

Of 48 substitutions, 27 on 19 maps changed a command. Both versions
requested the building, placed a foundation and ordered a gun in 47
of 48. In the affected seats 21 foundations were earlier, four later
and two unchanged. Nineteen first gun orders were earlier, seven
later and one unchanged. Times below are changes in seconds. Each
map needs both seats observed in both versions for the map columns.
The changed seats help explain the mechanism and do not define the
score.

| Milestone | Previous / current reached | Paired maps | Map mean | Map median | Changed pairs | Seat mean | Seat median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Foundation | 47 / 47 | 23 | −57 | −52 | 27 | −103 | −117 |
| First accepted gun | 47 / 47 | 23 | −61 | −8 | 27 | −110 | −93 |
| Dark | 46 / 47 | 22 | −29 | 0 | 26 | −49 | −6 |
| Middle | 39 / 40 | 14 | +15 | 0 | 23 | +31 | +6 |
| Renaissance | 38 / 38 | 14 | +144 | +65 | 22 | +202 | +198 |

Only one previous march fell between the queue and the foundation.
The new version had none. Among marches in the first 15 minutes
after commands diverged, groups with at least two guns rose from
10 of 11 to 12 of 13. In the following ten minutes from each march
27 guns fired and did 51,554 damage before the change, against
37 and 50,370 after it. Soldiers lost rose from 246 of 308 to 294
of 370. Towers destroyed fell from eight to seven.

Across the full shared windows, 193 of 254 previous marches and
182 of 239 new ones had at least two guns. Of the 242 and 229 with
a complete ten minutes of follow-up, towers destroyed by artillery
fell from 200 to 197 and artillery damage from 2,426,583 to
2,370,231. March counts can include the same soldier more than once.

| Change per map at the common samples | Mean | Median |
| --- | ---: | ---: |
| Workers | −8.6 | −5.25 |
| Land workers killed | +23 | 0 |
| Army | −7.2 | −0.75 |
| Metal delivered | −1,227 | −1 |
| Deliveries less ending stores | −1,469 | 0 |
| Military exchange | −870 | −180 |
| Exchange adjusted for usable income | −1,561 | 0 |
| Net advantage after stores | −4,527 | −770 |

Fish deliveries averaged 36 less, with a median change of zero.
Both games together per map show the same average as the individual
seats. Across the matched seats, paid fishing boats rose from
1,198 to 1,225, boats lost to enemies rose from 941 to 975 and
land worker orders rose from 15,249 to 15,974. In the first ten
minutes of divergence 19 fewer land workers died. By the common
sample total deaths rose from 7,996 to 9,100. The loss table checks
both armies' replacement costs and our land worker deaths against
the same scores, including every unchanged seat.

### Why a factory can still take fifteen minutes

Replay eight selected waits with a trace of the stock just before
construction, the price, the reserve, the alarm and the construction
pass. All 55,720 simulation checks and 67,709 recorded events
matched through the shared ends. Of 4,304 seconds between the first
recorded deferral and the foundations, 16 had enough wood at the
construction pass. When short, 1,383 had the reserve active,
2,107 had a home alarm or a reported threat and 652 had insufficient
wood income. The trace ends at Middle, leaving 146 seconds
unclassified on 61405. Times use the interval to the next recorded
pass, with mutually exclusive reasons in the order given.

The three longest waits spent 1,891 seconds under threat in total.
The rule lets defense spend during that time. Keep the ability to
pay for the first factory when an actual attack is missing guns.
Check whether the army would otherwise leave without them before
tying up wood. These games give little evidence for reserving more
wood or overriding home defense.

[All games](results/classic_pace_workshop_games.csv) ·
[Scores](results/classic_pace_workshop_result.csv) ·
[Maps](results/classic_pace_workshop_maps.csv) ·
[Open games](results/classic_pace_workshop_open.csv) ·
[Effects](results/classic_pace_workshop_effect.csv) ·
[Seat changes](results/classic_pace_workshop_seats.csv) ·
[Samples](results/classic_pace_workshop_samples.csv) ·
[First differences](results/classic_pace_workshop_change.csv) ·
[Milestones](results/classic_pace_workshop_yards.csv) ·
[First deferrals](results/classic_pace_workshop_holds.csv) ·
[Gun orders](results/classic_pace_workshop_orders.csv) ·
[Waiting groups](results/classic_pace_workshop_formations.csv) ·
[Guns after departure](results/classic_pace_workshop_shots.csv) ·
[March windows](results/classic_pace_workshop_local.csv) ·
[Paired comparisons](results/classic_pace_workshop_paired.csv) ·
[Loss checks](results/classic_pace_workshop_loss.csv) ·
[Worker jobs](results/classic_pace_workshop_jobs.csv) ·
[Costs by unit and killer](results/classic_pace_workshop_cost.csv) ·
[Replay checks](results/classic_pace_workshop_observe.csv) ·
[Waits](results/classic_pace_workshop_waiting.csv) ·
[Construction passes](results/classic_pace_workshop_trace.csv)
