# Paying for Pikemen during Middle Ages

The [equipment comparison](CLASSIC_TREBUCHETS.md) found a substantial
benefit from upgrading the escort as well as the battery. The open
question is whether to use food and iron intended for Renaissance to
convert the Phalanxes already deployed.

## Fresh games

Before the first new game, freeze `eb72ba62aa` against `a47d995077`.
Both have the same Trebuchet exception and the coastal worker fix.
Only the new policy can use a minute of food and iron deliveries
to fund eight or more conversions when the age reserve blocks the
order. The player still needs the full price in stock. This decision
ends in Middle Ages. There is no change here to the choice of barracks,
the research queue or the units selected for training.

Use seeds 61301–61324 with the same PGO executable, data,
permissions and settings as the [release comparison](CLASSIC_RELEASE_COLUMNS.md).
Play the previous policy in both seats, then change each seat in turn.
Start in Prehistoric with random civilizations and use the fixed Low
and High schedule. Run to victory or minute 300. Keep the unchanged
games. Preserve interruptions separately from complete maps.

Compare time to the accepted upgrade, Phalanxes at departure,
replacements observed in combat and time to Renaissance. Distinguish
missed payments and unreached ages from the paired timing sample.
Count living troops and workers, worker losses, actual spending,
military exchange and exchange adjusted for production at common
times. State mean and median. Count both seats together for map
outcomes. This comparison is separate from the selected cases that
suggested the rule. A second pilot tests using a busy barracks.

## What blocked the purchase

We examined six cases with Phalanxes marching during Middle Ages and
a late or missing upgrade. Replays with an observer matched all 55,098
state checks and 80,271 recorded commands and samples. The observer
checked at intervals of at least 15 seconds. The longest stalls are
overrepresented.

* Of 404 checks, 283 had a free barracks. The age reserve blocked 219
  of those, 210 for iron and nine for food. Actual iron was short in
  the remaining 64.
* In the 46 checks when the upgrade was affordable, every barracks was
  busy. On 60814 there were 34 Phalanxes and 40 jobs across three
  barracks at the first check. Once all three barracks were idle the
  town held 1,119 iron but was saving it for the next age.

See the [observer checks](results/classic_pace_pikemen_checks.csv)
and [barracks readings](results/classic_pace_pikemen_barracks.csv).
The latter record iron and gold. The actual Pikeman upgrade costs
80 food and 80 iron in this tree. The purchasing test uses the live
food and iron costs. `escort.convert` records the eligible unit count
and both income rates. Only an accepted command counts as a payment.

## Selected games

Before the Trebuchet change we tested just the Pikeman budget rule.
Start each control and trial together from Prehistoric using the same
side, opponent and settings. On 60706 P2 and 60712 P1 use
`1a739fec0e` against `b3e1a46c8b` through minute 165. On 60801 P2,
60808 P2, 60814 P1 and 60819 P2 use `e2f38e1c85` against
`dec522ef8a` through minute 149. Stop at the earlier finish.

On 60801 P2 the control bought the upgrade for seven troops and both
versions matched. The other five games first changed at the purchase.
Three different events matter here. The commander pays at a barracks,
the game completes the upgrade and the formation later reports the
replacement IDs. Those times can differ. Follow every Phalanx that
**already marched in Middle Ages before the first changed command**
in each pair. Analyze the same IDs in both policies through the same
game time, including later hits from the replacements. Count a unit
once even if it marched twice. The 60706 attack departed after the
decision, so it contributes to the whole-game figures only.

| Seed | Payment earlier by | Units at new payment | Already marching | Damage by those units | Deaths among them | Renaissance delay |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 60706 | 1,676 s | 23 | 0 | — | — | 50 s |
| 60712 | 1,423 s | 23 | 6 | 477 → 2,342 | 6 → 6 | 19 s |
| 60808 | 1,583 s | 11 | 10 | 421 → 3,025 | 10 → 9 | 33 s |
| 60814 | 1,267 s | 39 | 23 | 19,081 → 28,392 | 16 → 21 | 7 s |
| 60819 | Control never paid | 20 | 10 | 5,243 → 14,599 | 9 → 4 | 26 s |

Of the same 49 soldiers, seven had a recorded ID change in the controls
and 46 in the trials. Damage rose from 25,222 to 48,358 and recorded
deaths went from 41 to 40. This is a gain in firepower. It offers
little evidence of generally better survival. Across the five changed
games Renaissance moved back 27 seconds on average and 26 at the
median.

For a single log run
`python3 tools/classic_ai/upgrade_orders.py game.log --seat 1 --phalanxes`.
Use the appropriate player number. `988de13a09` shares the replacement
tracking with [Catapults](CLASSIC_TREBUCHETS.md). Review the
[pairs](results/classic_pace_pikemen_pairs.csv), [age and production totals](results/classic_pace_pikemen_ages.csv),
[payments and commands](results/classic_pace_pikemen_payments.csv)
and [individual soldiers](results/classic_pace_pikemen_troops.csv).
The individual table also contains later departures. Filter on
`first_march < trigger` for the fixed group above.

## What happened to the whole town

Use trial minus control after the first purchase in the five games it
changed. At ten minutes the opponent lost 59 more workers overall,
with increases of 4, 4, 31, 8 and 12 by game. Friendly worker deaths
were down one. Income minus opposing income plus military exchange
improved in all five. Later results were mixed.

| Difference | Ten-minute mean | Median | Final mean | Median |
| --- | ---: | ---: | ---: | ---: |
| Troops alive | +2.0 | −2 | +4.4 | −1 |
| Workers alive | +0.6 | 0 | +3.2 | −3 |
| Enemy worker deaths | +11.8 | +8 | +27.0 | +25 |
| Military exchange | +684 | +120 | +2,997 | +1,065 |
| Exchange adjusted for production | +1,048 | +659 | +4,681 | +1,195 |
| Income difference plus exchange | +1,347 | +1,161 | +6,220 | +18 |

The [matched windows](results/classic_pace_pikemen_towns.csv) label
the last common sample with 300. Only one trial had more living workers
at that endpoint. On 60808 the trial won 1,937 seconds earlier and
improved its final military exchange by 11,245. On 60819 it won 626
seconds later and lost 2,225 in exchange relative to its control.
This is why both the mean and the median matter. Keep the income rule
for the same soldiers' combat gains and the early pressure. These
selected games cannot establish a long-run victory advantage.

## Separate test with busy barracks

When multiple barracks exist, Classic normally takes the first idle
one. In five of the six cases there was a chance to buy earlier by
joining the shortest queue. We tested that separately on top of the
income rule, keeping the existing production jobs. We compared the
two policies directly from the first changed order.

On 60814 the shortest queue had 13 jobs. Paying 575 seconds sooner
moved the first observed replacement forward by only 92 seconds.
A home alarm canceled formation 41 at 6,571,988 ms. Five raids left
before the next large column at 7,783,694 ms. The version that waited
for a free barracks sent 48 troops at 6,682,796 ms. On 60808 paying
41 seconds earlier led to the same first recorded replacement at
5,433,641 ms.

Over ten minutes all five queued trials killed fewer enemy workers.
They lost 58 worker kills in aggregate and averaged 5.2 fewer troops
alive. The median exchange change was −1,170. At the longer endpoint
the exchange improved in four cases, but the trials killed fewer enemy
workers in every game. Keep this change **off**. Choosing a short queue
does not guarantee an earlier conversion and can displace production.

* [Direct comparisons](results/classic_pace_pikemen_queue_checks.csv)
* [Payments, first observed conversions and marches](results/classic_pace_pikemen_queue_orders.csv)
* [Matched towns with and without the queue change](results/classic_pace_pikemen_queue_towns.csv)

## Results on the new maps

See [Pikemen on 24 maps](CLASSIC_UPGRADE_RESULTS.md#pikemen) for payment timing,
combat, worker losses and the paired results.
