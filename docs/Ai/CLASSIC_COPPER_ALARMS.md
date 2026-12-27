# Training a defense while saving for Bronze

The town on 3562 Low reached Copper at minute 62 in the
[earlier opening](CLASSIC_OPENING_SURVEY.md) test. At 4,708,772 ms
dispatch reported a hit at home and there was no army. At the
next check it had 2,712 food, 451 gold and 521 iron. The ordinary
purchasing pass protected the cost of Bronze. It took nearly 67
seconds to pay for the first emergency maceman in the control.

## Who can spend?

The usual rule keeps food for two replacement citizens and
looks for a defender when the army is below eight and no land
troops are being trained. When one material takes more than three
income periods to save, another can pay if the town can refill
quickly. A separate search considers trainable alternatives.

The [first change](../../tools/classic_ai/pilots/campaign/townwave.patch)
requires a Copper town on the normal land plan, a current home
alarm, at least twelve workers, stronger enemy pressure and a
full reserve target for the next epoch. Below 24 troops including
paid land training it can fill one existing request per review.
The request must be for an ordinary land fighter at an idle
producer. Check that the reserve itself denied it, the engine
still accepts the price and two citizens can still be bought.
Normal recruitment, including the workers, gets first choice.
This is a change to [purchasing](../../data/ai/classic_lua/purchasing.lua).
The movement decision stays with dispatch.

## Follow the first purchase

The [alarm observer](../../tools/classic_ai/pilots/recovery/copper_alarms.py)
matches each emergency order to an accepted training command in
the same simulation step, checking the unit technology and
remaining stock. Compare time, class and producer, including
shared purchases before the first difference. Require equal
tick histories up to that decision. If neither side changes an
order, check the complete history. Count only complete five- and
ten-minute windows beginning at the decision. A sample with
zero army is a half-minute status observation. Count a civilian
loss here only for a land citizen killed by the opponent.

On seven selected positions with the normal opening and one
additional opening of 3562, the first change saved citizens in
all eight ten-minute windows. These are eight situations on
seven maps. The [receipts and windows](results/classic_copper_relief.csv)
include other trials on the same positions. The following totals
use only `backfill` and `townwave`.

| Over ten minutes | Standard | Up to 24 |
| --- | ---: | ---: |
| Emergency training payments | 21 | 120 |
| Observations with no army | 37 | 3 |
| Observations with enemy strength above army | 77 | 41 |
| Citizen combat losses | 168 | 104 |
| Enemy citizen combat losses | 11 | 4 |
| Own deliveries excluding wood | 33,599 | 35,527 |
| Enemy deliveries excluding wood | 68,189 | 68,092 |
| Military exchange | +2,510 | +785 |
| Delivery lead excluding wood plus military exchange | −32,080 | −31,780 |

The combined lead was 1,018 worse after five minutes. By ten
minutes the additional production covered the extra fighting
cost overall, with only 300 to spare. The towns still had about
half the enemy income.

The [105-minute comparisons](results/classic_copper_whole.csv)
give a larger average workforce by 11.6, a median gain of four
and a split of five gains to three losses. Average citizen losses
fell seven. The median rose 1.5. Average army change was zero.
Military exchange changed −644 on average and −868 at the median.
Relative to income less stored wood those changes were −1,208
and −1,181. The lead less growth in wood stocks improved on five
starts. The average changed −1,852 and the median +1,006.
Removing all wood gave −1,383 and +923. All sixteen runs hit
the time limit.

## Where the money went

* In the early 3562 opening the additional defense saved 39
  citizens, and left 32 more workers and six more soldiers. Of
  55 purchases under the new rule, 43 were simple bowmen.
  Bronze moved from minute 98.8 to beyond the cutoff.
* On 3566, 27 of 36 were horsemen. By minute 80 the town
  had 4,100 food, 1,379 iron and 965 gold. At minute 105
  it still had only 518 gold. The control reached Bronze at
  minute 83. The test had not reached Bronze at the cutoff
  and lost 28 more citizens to combat.
* The largest lead change came on 3571. Bronze moved from 62.4
  to 63.6 minutes. The control killed 67 more enemy workers and
  finished with 23 more troops. The lead less stored wood fell
  15,761 in the trial. That map alone changes the sign of the
  average.

## Spend the other metal first

The [next choices](results/classic_copper_options.csv) compare
a hard limit of eight urgent orders, a rule that meters further
purchases against half of recent production and a rule that looks
for a fighter using a different resource before delaying Bronze.

For the [third rule](../../tools/classic_ai/pilots/campaign/townsteel.patch),
estimate how long the slowest resource will take to reach its
target. The first option is a pending request that can be repaid
in that time. The second is a different class at an idle producer,
keeping the usual extra minute of slack. Below six troops including
paid training, a town can spend the scarce material on an existing
request if neither option works. The rule preserves two citizen
prices in food in all three cases.

In eight matched ten-minute windows this cut civilian deaths
from 178 to 112, with savings on all eight. Observations with
no army fell from 53 to four. Deliveries excluding wood rose
2,654 while the enemy gained 110. The military exchange fell
3,430 for a combined change of −886. On 3594 the first changed
payment came 512 seconds later than under the first rule. That
changes the comparison window, so only compare the two versions
directly at their common game time.

| Change by [minute 105](results/classic_copper_options_end.csv), mean / median | Workers | Citizen losses | Raw exchange | Relative exchange | Lead without wood |
| --- | ---: | ---: | ---: | ---: | ---: |
| Stop at eight orders | −2.9 / −11.5 | +7 / +5 | +367 / +328 | +175 / −188 | −1,797 / −241 |
| Meter spending after eight | +2.6 / −6 | +7 / +2 | +866 / +950 | +892 / +473 | +450 / +186 |
| Choose the resource first | +13.9 / +11.5 | −13.9 / −10.5 | +103 / −570 | −91 / −307 | −31 / +43 |

The table uses the last common sample if a game ended early.
Relative exchange accounts for income after taking the growth
of unused wood out of deposits. Metering improved the average
resource score but lost 3594 before the cap. Trying other
recruits kept the average lead close to level, saved workers on
six starts and protected 24 workers on 3594 where the control
had only one left. On 3566 it reached Bronze at 92.5 minutes,
9.5 minutes behind the control. On the earlier 3562 start it
still missed Bronze by minute 105.

## Broader check of the first rule

The [16 original starts](results/classic_copper_alarm16.csv)
on 3592–3607 include three of the problem maps above. Only 3594,
3595, 3603 and 3606 changed. Across those four ten-minute windows
citizen losses fell from 62 to 43. The military exchange fell
625. The [80-minute sample](results/classic_copper_alarm_80.csv)
showed a mean change of −103 less stored wood and −58 without
wood across the panel. At the [three-hour cutoff](results/classic_copper_alarm_end.csv)
both sides had six wins, two losses and eight timeouts. The
mean changes were +1,029 and +983. The median was zero in
both cases. Only three of four changed games improved. Average
citizen combat losses rose 2.3 over all sixteen.

## Reproduce

Use the [opening setup](CLASSIC_OPENING_SURVEY.md#reproduce-the-opening-tests)
at `bb9f697fee`. Keep the original start, seat, resource level,
opponent and 105-minute cap. Use High on 3563, 3571 and 3603,
Low on 3562, 3566, 3594 and 3606. For the separate 3562 opening
add `spread` then `afterfour` to both sides and use `tighttown`
for that control. The normal control is `metalbase`. Apply
[patches in the pilot directory](../../tools/classic_ai/pilots/campaign/)
in this order.

* Use `townwave` for the first rule, called `backfill` on the
  earlier opening. Apply `townfirst` or `townsave` on top for the
  order limit or the income test. Their earlier opening names
  are `firstaid` and `seedsave`.
* Use `townclass` and `townsteel` separately on the controls for
  alternatives only and the resource choice. The earlier opening
  names are `otherschools` and `seedsteel`.
* On `tighttown` alone test `besieged` for a twelve-unit limit.
  On `backfill` test `frontpay` for earlier detection or
  `pacebell` for the repayment test with an exception below six.
  Apply `firstpace` to `pacebell` to drop that exception. Add
  `paceclass` to `firstpace` for alternatives. Use `pacefront`
  on `frontpay` and `presspace` on `pacefront` for the same
  repayment tests with early detection.
* For the three-hour check `townhold` is `townwave` against
  `landpaid`. For each arm use `dispatch_panel.py` to score it
  against its own control before measuring windows.

```sh
p=tools/classic_ai/pilots/recovery
python3 -IB "$p/copper_alarms.py" "$runs" windows.csv matched.csv
python3 -IB "$p/stone_profile.py" "$runs" matched.csv whole.csv
```

## Default after the three-hour check

Use the resource choice rule during a Copper home alarm. The
[central budget](CLASSIC_PURCHASING.md) keeps two citizens' food,
counts paid land trainees towards the field limits and checks for
an affordable alternative before borrowing the slow resource.
The normal advance budget still applies outside the alarm.

Replay 3592–3607 with the same seats and starting stocks. Compare
`landpaid` against `guardbronze` (`c9eaa2a58c`). The three earlier
`townsteel` cases on 3594, 3603 and 3606 each matched all 7,386
checks through minute 105. The other affected game was 3595.
That leaves twelve starts with no change, so every paired median
in the whole panel below is zero.

[Ten minutes after the first purchase difference](results/classic_copper_reserve_alarms.csv),
the four changed towns together had one empty-army sample instead
of 21. Outmatched samples fell from 31 to 19 and citizen deaths
from 72 to 53. Emergency payments rose from three to 45. The
military exchange fell 575 and the lead without wood fell 354.
Three towns lost fewer citizens and one lost twelve more. Bronze
came 128 and 117 seconds later on 3595 and 3603, and 22 seconds
earlier on 3606. Neither side of the 3594 comparison reached Bronze.

| Change per start | [Minute 80](results/classic_copper_reserve_80.csv) | [Last common sample](results/classic_copper_reserve_end.csv) |
| --- | ---: | ---: |
| Workers | −0.2 | +0.4 |
| Field army | +0.2 | −0.2 |
| Citizen deaths in combat | +0.5 | −8.6 |
| Military exchange | −73 | +1,728 |
| Exchange relative to income after removing added wood stocks | −94 | +1,539 |
| Lead after removing added wood stocks | −123 | +1,771 |
| Lead excluding wood | −145 | +2,134 |

The final lead excluding wood improved three times and fell once.
Removing the largest gain still gave +589 per start. Wins held at
six. Losses fell from two to one. The rest timed out. The new
timeout on 3603 was still a severe defeat in progress, with 36
workers and one soldier against 171 and 257 at three hours.
On 3594 the 25 orders that dipped into the bottleneck bought
another 260 seconds before defeat. On 3606 the opening defense
saved fourteen citizens in ten minutes, but the town stalled in
Bronze and ended with 26 more citizen deaths. The larger problem
in both late collapses is restoring the army after Copper.
