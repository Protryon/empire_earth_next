# Should the Pikeman upgrade outrank another purchase?

Keep the existing [gun infantry rule](CLASSIC_GUN_UPGRADES.md).
Extending it to the Pikeman solved a real delay. It also changed
who left town to fight. The loss of combat strength in those battles
makes it worth separating the spending and movement decisions.

## What the barracks bought

On the [57901–57924 maps](results/classic_pace_pike_plan_census.csv),
41 of 48 replacement seats reached Middle Ages. In 32 the AI paid
for the Pikeman upgrade in that age. In four of the other nine seats
it paid for another 81 Phalanxes between reaching Middle and starting
Renaissance. The other five bought no more Phalanxes in that interval.

Take six seats with delayed research on five maps. They were selected after seeing the delays.
The [reference rerun](results/classic_pace_pike_plan_traces.csv) checked
ticks, orders and samples against the longer games on the same executable
through 1.2 seconds before the earlier finish. Start in Prehistoric and
play to minute 150. Use the policy of `f120ee0017` against its original
opponent. The rerun also logs the number eligible for conversion. In
the [purchase table](results/classic_pace_pike_plan_prices.csv), times
are in milliseconds, `paid` is an accepted research receipt and
`paid_in_age` checks the date against the next age. A later payment
can still have a positive count of eligible troops in `converted`.
`old_wait` counts Phalanx orders and `old_lost` counts Phalanx
deaths up to payment or the end of the age, whichever comes first.

All three experiments allow spending the epoch reserve for tech
6082 in Middle Ages if the town has a Phalanx to upgrade. The base
price is 80 food and 80 iron. All still require the actual price
and prerequisites. No upgrade or extra resource is granted.

* **Hold** also protects the price briefly during a home alert.
* **Spare** allows immediate payment without that extra hold.
* **Queue** starts from spare and also permits taking the next
  training slot behind one paid order in a busy barracks.

| Order rule | Paid during Middle | Phalanxes ordered while waiting | Phalanxes lost while waiting |
| --- | ---: | ---: | ---: |
| Reference | 0/6 | 81 | 63 |
| Hold | 5/6 | 9 | 8 |
| Spare | 5/6 | 66 | 22 |
| Queue | 5/6 | 66 | 22 |

There is less time to lose a Phalanx in the shorter waits. On
57906 P2 all eight died before the order could go through.

## What happened to the troops

Start each [window](results/classic_pace_pike_plan_stage.csv)
at the first different command in that pair. Count only changed
seats with the full twenty minutes of follow-up. The clocks can
differ between purchases. Counts are totals across each set of
pairs. Military losses count priced combat units. Training counts
orders at land military producers. Building losses require a
finished building and an enemy killer.

| Rule | Pairs | Trained | Military losses | Opponent military losses | Our citizens killed | Our buildings destroyed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Hold | 6 | 334 → 292 | 218 → 263 | 389 → 339 | 42 → 46 | 20 → 34 |
| Spare | 5 | 130 → 156 | 188 → 286 | 373 → 394 | 24 → 32 | 20 → 19 |
| Queue | 5 | 131 → 148 | 189 → 281 | 373 → 402 | 24 → 33 | 20 → 19 |

With spare, [losses beyond 25 tiles](results/classic_pace_pike_plan_deaths.csv)
rose from 152 to 255. No soldier in either set died within twelve
tiles of home. Kills by a Phalanx or Pikeman rose from 29 to 77.
These figures include all the battles in the window and all changes
after the first order. They cannot identify the effect of the
weapon on its own.

At [minute 150](results/classic_pace_pike_plan_pilot.csv), include
all six pairs in each comparison. Report the mean and median change
per seat. Exchange values are enemy military losses less ours in
resource cost. The income adjustment discounts stored wood.

| Rule | Citizen deaths | Workers | Troops | Deposits less stores | Exchange | Adjusted exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Hold | +29 / +22 | −20 / −8 | −14 / −18 | −1,944 / −801 | −184 / −248 | −9 / −797 |
| Spare | +14 / +8 | −9 / −9 | −2 / −1 | −2,810 / −733 | −2,494 / −1,455 | −2,897 / −1,819 |
| Queue | +14 / +8 | −2 / −6 | 0 / +4 | −633 / −117 | −2,507 / −1,493 | −2,528 / −1,819 |

The delay is reproducible and the extra losses are concentrated
away from home. The next test looks at the party already in combat.
A technology order should stand on its own merits if a raid collapses
regardless of which unit the barracks trained.
