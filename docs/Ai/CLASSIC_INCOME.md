# Can Classic spend on the way to the next age?

Suppose gold will take five minutes. If iron needs only one
minute of production, there is room to buy spearmen. A purchase
that pushes the iron wait past five minutes would delay the
advance. A purchase with any gold would do the same. The next
check can give a different answer after deliveries, losses or
a change of crew.

This is a test of **spending while saving**. The existing
decision to ask for the next age, the cost, research time, the
minimum workforce exception and the demand used to assign
gatherers stay in place. The [empty mine rule](CLASSIC_RESERVES.md)
can still release savings. It gets its own tests below.
See the [commands to reproduce the study](CLASSIC_SUPPLY_TESTS.md#timing-income-against-the-next-advance).

## How predictable is the next payment?

We used the [16 Low controls and the High rematch](results/classic_income_forecasts.csv)
from the [Granary trial](CLASSIC_GRANARY_RETRY.md). The log
contains 51 Copper or later requests and 41 accepted epoch
research commands before cutoff. One Bronze request, two Dark,
four Middle and three later requests remained unpaid. These
are repeated observations from 17 games, including games where
one side came under sustained attack.

For each required resource, divide the amount still needed by
its credited deliveries per game minute. Take the longest time.
A zero rate with a real shortfall gives an unknown estimate.
Forecast at the first demand report showing the price, then again
at the first such report at least three and six minutes after
the request. Compare with when the town **paid**, before the
research time. See the [reader](../../tools/classic_ai/pilots/recovery/income_windows.py).

| Forecast point | Paid with all three estimates | Last minute | Lower of last minute and two-minute average | Three-minute average |
| --- | ---: | ---: | ---: | ---: |
| First price report | 40 | 3.30 min | 3.37 min | 1.91 min |
| After three minutes | 40 | 4.44 min | 4.44 min | 1.21 min |
| After six minutes | 41 | 2.83 min | 3.46 min | 1.16 min |

These are median absolute errors on matched orders. The
three-minute average alone could estimate all 41 paid orders at
the first report. Its median error on those was 1.93 minutes,
with 21 forecasts within two minutes. We leave unpaid requests
visible in the data and out of timing errors. A calculation
based only on games that finished saving can miss exactly the
failure we care about under a raid.

Using the three-minute estimate, gold was slowest on 31 initial
reports, iron on 18 and food on two. The limiting resource
changed in 11 of 49 orders with at least two estimates. In the
High rematch, gold initially needed about 18:35. Three minutes
later iron needed about 14:10. Six minutes in, the iron estimate
had risen to 19:03. Actual time remaining then was 11:27. The
last few deposits at a mine are an imperfect guide to what that
mine will do next.

## How the experiments work

Each pilot changes only the challenger's `units.lua`. The
first controls use the Granary retry at `180185c136`. The
forecasts use game time and the AI's own credits. The engine
also reports [income over 60 AI steps](../../crates/ee_sim/src/ai/next_state.rs).
That interval can differ from 60 seconds. The Lua trials use
successive samples of `income_total` at least 60,000 game
milliseconds apart and normalize each by its actual duration.
The rolling average starts with two full intervals, then uses
three. In a replay of an older save the first two minutes
therefore have no new spending authority. The offline study
can instead measure exact trailing windows from the log.

For a projected wait of `L` milliseconds and a rate of `r`
per minute, keep at least `max(0, price − floor(r × L / 60000))`
of that resource after the purchase. Check every resource the
unit costs. When a short resource has no recent income, the
forecast grants nothing. When the stock covers the full price,
keep it ready to pay. From Copper on, the trials apply to
a fully reserved, ordered advance on land outside Deathmatch.

* `byminute` sets one target using the lower of the last minute
  and the two-minute average for each resource. Future rates can
  reduce the estimated income available before that target.
  One additional check per step can pass, including a batch.
* `onefromrate` uses the same target but restricts the allowance
  to one citizen or soldier with an idle producer. `duedate` also
  caps the target at the ordinary scheduled advance.
* `sync` recalculates the wait using the current slowest resource.
  `syncmean` does so with the three-minute average. `syncanchor`
  permits the date to move earlier but never later.
* `pace` also protects the initial stock and requires a straight
  line of savings from that starting balance to the full price.
  `paceguard` limits extra military orders once at least six
  defenders are present and local enemy strength does not exceed
  the army's strength.
* `quietmetal` retains the ordinary reserve during an empty crew
  interval if that metal had income in the last measured minute.
  `minuterest` adds that pause to `onefromrate` and gives no
  future credit for metal with an empty crew. `keepmetal` blocks
  spending the missing metal alone, allowing the other resources
  to stay available. `syncmetal` adds this to `syncmean`.

## Selected checkpoints

Read changes against the control at the same save and common
cutoff. The two 517 positions overlap in history. Each starts
again from its own save. The 506 and 511 observations use
the regular town, without the trial changes to wall repair.

| Window | Rule | Land losses | Military losses | Gathering at end | Food delivered | All delivered | Military exchange |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [517, 57:30–72:00](results/classic_income_early.csv) | Existing | 2 | 22 | 111 | 4,080 | 8,370 | +420 |
| | Fixed, one unit | 8 | 29 | 116 | 4,385 | 8,915 | −250 |
| | Rolling three minutes | 4 | 23 | 127 | 4,265 | 8,315 | +10 |
| [517, 84:00–105:00](results/classic_income_late.csv) | Existing | 92 | 60 | 76 | 4,958 | 14,663 | +915 |
| | Fixed, one unit | 37 | 48 | 142 | 6,003 | 16,038 | +1,040 |
| | Rolling three minutes | 84 | 50 | 103 | 5,888 | 15,698 | +290 |
| [506, 110:00–150:00](results/classic_income_guards.csv) | Existing | 179 | 70 | 204 | 23,176 | 44,693 | −1,955 |
| | Fixed, one unit | 155 | 78 | 182 | 24,084 | 49,226 | −4,185 |
| | Rolling three minutes | 196 | 80 | 239 | 20,005 | 43,564 | +1,030 |
| [511, 110:00–150:00](results/classic_income_guards.csv) | Existing | 102 | 63 | 184 | 10,496 | 28,018 | +1,965 |
| | Fixed, one unit | 50 | 96 | 227 | 12,252 | 34,756 | +1,275 |
| | Rolling three minutes | 63 | 111 | 166 | 12,156 | 32,555 | +2,375 |
| [High, 83:08–120:00](results/classic_income_high.csv) | Existing | 55 | 71 | 82 | 5,461 | 21,676 | +1,285 |
| | Fixed, one unit | 48 | 83 | 116 | 5,611 | 23,183 | +3,885 |
| | Rolling three minutes | 48 | 80 | 140 | 5,716 | 23,247 | +4,745 |

The 506 control reached Middle Age. Neither spending rule did.
On 511, the existing rule ended at zero army strength in Bronze.
The rolling rule ended with 11 military units and strength
49,626 but 18 fewer workers gathering. `pace` did reach Dark
on 511 and ended with only 44 gathering and strength 1,837.
Keep income, relative losses and ability to defend alongside
the age reached.

### Two risks in the estimates

In the first 517 save the initial estimate at 59:31.118 put
gold 19:17 away. The batch version immediately paid 250 food
for five citizens. When the last gold miner left about 38
seconds later, the existing spending exception opened the gold
reserve. It fell from 671 to 11 before the crew returned.
Holding the metal during an interruption can leave the army
short. In the later save, `keepmetal` saved 65 land workers but
lost 4,830 deliveries and ended with 17 fewer military units
than the control. None of the policies reached Bronze in
either short window.

In the 506 replay the fixed single-unit rule predicted a
Dark Age payment at 119:41.864 and paid at 119:45.536. Its error
was less than four seconds. Yet the old AI had already paid at
118:43.976. A rule can make its own forecast come true by
spending the difference. In the rolling trial the bottleneck
switched among all three resources during the final 20 seconds.
It paid at 119:53.744 and had 56 food, 22 gold and 12 iron left.
The balances came close together but this still delayed payment
by about 70 seconds.

## Fixed estimates from Prehistoric

In [two fresh starts](results/classic_income_open.csv), `onefromrate`
reduced land losses on 506 from 271 to 70 and on 517 from
368 to 192. Together the towns delivered 90,009 more, lost 160
more military units and gave up 1,430 in military exchange.
On 506, Bronze payment slipped by 8:43 and the AI ended in
Dark against Middle. On 517, Classic reached Bronze at 81:03.413
and later reached Dark. Its control still had 42 workers in
Copper at minute 150, against 234 for the candidate.

The [receipt audit](results/classic_income_fixed_orders.csv) finds
offers that really led to a single accepted order. In the
first age-up on 506, 92 allowances led to 49 citizens and 42
soldiers. In 18 cases the purchase used some of the originally
limiting iron after it had gained ground. In a fixed estimate
that can be allowed. Recalculating the bottleneck gives a
different guarantee to check against the actual receipt.

## Recalculating the bottleneck

With a [three-minute mean on the same maps](results/classic_income_mean_open.csv),
506 paid for Bronze at 77:23.108, 24.624 seconds ahead of the
control. It had 16 food, 138 gold and 20 iron left after paying.
On 517 the AI paid at 77:41.063 with only 3 food, 14 gold and 63
iron left. Across the pair, `syncmean` saved 359 land workers,
lost 110 additional military units, delivered 90,838 more and
lost 3,130 in military exchange. Classic finished in Dark
on 506 and Bronze on 517. These maps were selected precisely
because the original AI was losing so many workers.

### Where the deadline slips

`syncpay` restricts the same rolling calculation to the actual
training pass, so that asking about a price in another manager
cannot consume an allowance. Its full games start with the
[backup Granary](CLASSIC_BACKUP_GRANARY.md) already in both
controls and challengers for the changed seat. The opponent
remains the same as in that study.

On the [High rematch](results/classic_income_game3.csv) the first
forecast at 62:14.558 had gold slowest. It predicted a payment
at 87:55.468. The following [receipts](results/classic_income_mean_orders.csv)
show 118 citizens and 94 military orders using 8,390 food,
1,560 gold and 1,950 iron by the time the town paid. Every
one left the current bottleneck alone. There were 58 changes
of bottleneck. The town paid at 114:32.093, against 79:57.521
for the old policy. At minute 120 it had lost 58 additional
land workers and 56 additional military units, delivered 3,337
less and had no remaining military strength.

These are receipts immediately following a price allowance.
A citizen or soldier might have been purchased later under
the old rule. Adding up receipts measures what was approved,
without answering what other purchases they displaced.

## A full set of Low starts

The [16 paired games](results/classic_income_final.csv) ran from
Prehistoric with Classic on both sides. The only change was
`syncpay` for the test seat. Each pair uses the same cutoff,
the last complete sample before either game ended. The
results and end times cover the whole games. Bronze and later
ages count here only if reached by the common cutoff.

| Total for the test seats | Standard | Rolling allowance | Difference |
| --- | ---: | ---: | ---: |
| Worker deliveries | 1,751,643 | 1,963,472 | +211,829 |
| Food | 652,205 | 734,382 | +82,177 |
| Wood | 671,593 | 780,342 | +108,749 |
| Gold + iron | 337,623 | 354,064 | +16,441 |
| Opposing deliveries | 1,772,390 | 1,734,592 | −37,798 |
| Land citizens lost | 1,796 | 1,529 | −267 |
| Boats lost | 297 | 292 | −5 |
| Military units lost | 2,901 | 3,705 | +804 |
| Military exchange at resource cost | −8,375 | −32,315 | −23,940 |
| Delivery advantage after unit losses | −42,397 | +219,540 | +261,937 |
| Gathering at cutoff | 3,065 | 3,282 | +217 |
| Army at cutoff | 718 | 1,073 | +355 |

Deliveries rose 12.1%, with gains on 13 maps. Food rose on
14 maps. The delivery advantage after losses rose on 11 and
fell on four. Both sides of the comparison had a win on 509,
a loss on 513 and 14 games at the time limit. The win came
29:08 earlier with the allowance.

The [training receipts](results/classic_income_final_orders.csv) show
2,906 offers across 47 saving periods. Of those, 1,250 paid
for citizens and 1,655 for soldiers. One was unused. The
purchases used 104,045 food, 31,072 gold and 29,855 iron.
None spent the limiting resource or broke the calculated floor.

Bronze came later on 12 of 13 maps where both reached it.
The median delay was 2:13. On 515 it was 66:15. The allowance
gained Bronze on 517 and lost it on 511. Dark came a median
11:43 later across 11 pairs and one town no longer reached it.
This makes the arithmetic useful for judging a purchase. It
also makes the current rule a poor default for deciding **how
many** units to buy. A permanently high population target can
consume every new allowance.

## Limiting the extra purchases

* `firstdate` keeps the first forecast as the latest deadline.
* `grossrate` counts new income against the initial shortfall.
  Buying a soldier cannot by itself create more time to spend.
* `standrate` ends extra military spending once the standing
  army is at target and there is no stronger local threat.
* `afterbronze` starts the allowance one age later.

[Early](results/classic_income_limits_early.csv) and
[late](results/classic_income_limits_late.csv) replays on 517,
[late Low saves](results/classic_income_limits_guards.csv) and
[the High save](results/classic_income_limits_high.csv) compare the
first three limits with the original rolling estimate. They
begin in existing positions. The following tests play the High
map from the start. Times for payment and arrival differ by
the research duration.

| Rule | Paid for Bronze | Arrived | Land lost | Army lost | Delivered | Working |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Standard | 79:57 | 81:16 | 88 | 142 | 58,730 | 136 |
| [Rolling](results/classic_income_game3.csv) | 114:32 | 115:39 | 146 | 198 | 55,393 | 80 |
| [First date](results/classic_income_date.csv) · [orders](results/classic_income_date_orders.csv) | 85:07 | 86:14 | 147 | 141 | 63,006 | 136 |
| [Gross receipts](results/classic_income_gross.csv) · [orders](results/classic_income_gross_orders.csv) | 92:47 | 93:54 | 74 | 176 | 56,179 | 125 |
| [Standing force](results/classic_income_stand.csv) · [orders](results/classic_income_stand_orders.csv) | 90:53 | 92:00 | 140 | 158 | 61,849 | 149 |
| [After Bronze](results/classic_income_after.csv) · [orders](results/classic_income_after_orders.csv) | 79:57 | 81:16 | 88 | 143 | 59,737 | 176 |

On three Low maps chosen for heavy raids, all three limits
reached Bronze on 517 and lost it on 511. All three delivered
more in total while ending with fewer active gatherers. See
[first date](results/classic_income_firstdate_low.csv) and its
[receipts](results/classic_income_firstdate_low_orders.csv),
[gross receipts](results/classic_income_grossrate_low.csv) and its
[orders](results/classic_income_grossrate_low_orders.csv), and
[standing force](results/classic_income_standrate_low.csv) and its
[orders](results/classic_income_standrate_low_orders.csv).

The [defense audit](results/classic_income_mid.csv) identifies another
cause of losses. The standard High run lost no workers to field
weapons. With a rolling allowance they killed 21. With a standing
force limit they killed 46, with a deadline 47. Those losses
call for a separate defense check.

## Does holding a retreat order solve the loss on 511?

In [the last ten minutes](results/classic_income_last511.csv) of
`syncpay` on 511, 212 land citizens died within twelve tiles of
home. Of these, 210 were withdrawing before fatal contact.
The militia sent 159 distinct workers back toward their first
destination after an intervening change of direction. There
were 2,816 selections of 245 individuals. These are overlapping
counts. The original control lost 16 near home and had no such
reversals in the same interval.

We [replayed the attack](results/classic_income_flight.csv) from
138:10. With at least 20 attackers and at most four defenders
in the local response, keep moving workers on their previous
course if they are still at least four tiles from their goal.
The [last ten minutes](results/classic_income_flight_deaths.csv) show
why looking at nearby deaths alone can be misleading.

| Rule | Workers who reversed | Deaths within 12 tiles | At 13–24 tiles | Total land lost from save |
| --- | ---: | ---: | ---: | ---: |
| Control and trace only | 159 | 212 | 25 | 254 |
| Keep all such orders | 40 | 207 | 42 | 266 |
| Keep only when asked to turn back | 65 | 179 | 67 | 264 |
| Keep only with a destination outside recent danger | 75 | 198 | 51 | 266 |

The change cut reversals, with deaths moving farther from town.
All three versions lost more citizens overall. This result is
specific to a late collapse in a spending experiment. It gives
no reason to change the default retreat policy.

## Which workers can a response to field weapons save?

The [pilot](../../tools/classic_ai/pilots/recovery/fieldgun.patch)
adds enemy soldiers with AI kind 10, including the Stone
Thrower and Ballista, to the existing siege response. It
keeps the search radius of 22 tiles around home and the
same pool of defenders. These checks follow the
[earlier losses](#limiting-the-extra-purchases). The
three High rows use different strategies on **one map**.

| High strategy | Worker deaths to field weapons | Total land deaths | Boat deaths | Military deaths | Change in deliveries | Change in military exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [Rolling, from minute 66](results/classic_income_field_saved.csv) | 21 → 15 | 105 → 94 | 19 → 24 | 143 → 128 | +833 | +2,255 |
| [Standing force](results/classic_income_fieldstand.csv) | 46 → 20 | 140 → 126 | 7 → 6 | 158 → 149 | +236 | −665 |
| [First date](results/classic_income_fielddate.csv) | 47 → 7 | 147 → 130 | 13 → 4 | 141 → 179 | +282 | −2,235 |

In [the replay](results/classic_income_field_saved_deaths.csv), the
AI sent two defenders after Stone Thrower 16780680 at
96:55.313. The first hit landed 8.949 seconds later. At
97:34.130 the enemy death report credited a Maceman at
(55,34). By minute 120 the town had 25 more gatherers
working, but had missed Bronze. The original reached it at
115:39.695. In the other two High games Bronze was unchanged.

In the [three Low controls](results/classic_income_regularfield.csv)
with the standard budget, [only 508 responded](results/classic_income_field_contacts.csv).
Two cavalry went after a Stone Thrower. Neither side of
that comparison recorded a citizen killed by a field weapon.
Total land losses rose by two. In [three more Low games](results/classic_income_fieldsync.csv)
with rolling spending, the change [never fired](results/classic_income_field_contacts_low.csv).
The replay on 517 still had 78 identifiable worker deaths
to these weapons, 52 to Stone Throwers and 26 to Ballistas.
All six Low comparisons used new Prehistoric starts. The
response left five of the six simulations unchanged.

Keep this as a pilot. A task force near the capital can
intercept a weapon that comes into range. It did nothing
for the worst Low losses. An outpost needs a check of the
force already nearby before pulling defenders from home.
See [the test commands](CLASSIC_SUPPLY_TESTS.md#answering-field-weapons).
