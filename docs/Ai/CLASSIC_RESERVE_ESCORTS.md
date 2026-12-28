# Can a departing battery borrow the town guard?

[Large attack orders](CLASSIC_COLUMN_SIZE.md) can expire while
the ranged guns still have no escort. The first experiment checks
the actual soldiers on the first territory attack. A new order or
a count from the training screen cannot protect the battery.

## The transfer

[The first rule](../../tools/classic_ai/pilots/campaign/reservecrew.patch)
borrows healthy, available troops within twelve tiles of a home
battery and sixteen of town, leaving at least four eligible guards.
It aims for four per gun, bounded between eight and sixteen. A
reserve in combat or a current home alarm blocks lending. The
[second trial](../../tools/classic_ai/pilots/campaign/quietcrew.patch)
also waits another 24 seconds after dispatch clears the alert. It
leaves spending, alarm expiry and ongoing attacks alone.

Check the [first transfer](results/classic_guard_transfer_windows.csv)
against both rosters at the same instant. The original troops have
to be present and the extra IDs have to arrive with that group.
The table follows individuals for five minutes across assignments
and upgrades. Town statistics include fighting elsewhere.

| Map | Added | Guns lost | Enemy buildings destroyed | Enemy workers killed by group | Group exchange | Own civilian deaths across town |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 3881 | 7 | 2 → 0 | 0 → 3 | 6 → 4 | −180 → +790 | 0 → 0 |
| 3886 | 8 | 1 → 0 | 0 → 0 | 0 → 0 | −300 → −360 | 18 → 50 |
| 3878 | 2 | 2 → 2 | 0 → 0 | 25 → 22 | −780 → −740 | 0 → 1 |

On 3881 two Catapults and one soldier became a force of ten.
All ten survived five minutes. The unchanged control lost all
three soldiers. The second trial reproduced the same intervention.
On 3878 the six existing escorts and both Catapults died with or
without the extra pair. These two situations suggest checking
whether a battery already has a viable escort.

On 3886 Classic gave a lone Catapult eight Phalanxes from eighteen
available guards. The alarm expired on the same step as departure,
at 9,201,626 ms. A new hit restarted it 3,078 ms later. Seven of
those escorts died in five minutes. At fifteen minutes town
military exchange was 3,960 better and civilian deaths were five
lower. At the end the control had lost 386 civilians and the trial
260. **Both had zero land workers and zero army.** A smaller count
can reflect fewer workers available to lose. The quiet period
preserved the control's full tick recording here.

## How often it mattered

The [paired games](results/classic_guard_transfer.csv) used
[the table control](CLASSIC_TABLE_STARTS.md) at `aeb969a57e`.
The first four were 3875, 3877, 3881 and 3886. The quiet-period
test was on 3886, 3881, 3878, 3885, 3874 and 3883. There were only
two transfers affecting games in each set. The sets overlap.
Neither changed win, loss or timeout counts. All four metrics
below had median changes of zero.

| Trial | Mean exchange | Adjusted exchange | Lead less stored wood | Lead excluding wood |
| --- | ---: | ---: | ---: | ---: |
| First | +2,524 | +2,855 | −7 | +631 |
| Wait after alarm | −435 | −2,835 | −9,802 | −8,606 |

The later lead on 3878 fell by 53,291 excluding wood. Two extra
guards changed many later orders. The first fight offers little
reason to add that pair, even before those later outcomes. Keep
the broad transfers experimental.

To reproduce, apply the first patch to the control, then the
second patch to that first trial. For each set compare with the
unchanged control. Give [guard_windows.py](../../tools/classic_ai/pilots/recovery/guard_windows.py)
the run directory, a new output CSV and the paired results.
The [roster check](../../tools/classic_ai/pilots/recovery/march_support.py)
validates the transfer and the shared simulation prefix. Blank
periods mark unchanged pairs or insufficient follow-up.

## Recheck on thinner departures

[One more trial](../../tools/classic_ai/pilots/campaign/guardspare.patch)
on the [mixed targeting](CLASSIC_MIXED_TARGETS.md) version waits
another 24 seconds after an alarm and only considers borrowing if
the battery has fewer than two escorts per gun or four escorts in
total. Four healthy guards still have to stay home. On 3877 the two
eligible departures found two and zero spare troops before that
minimum. No one moved and all four [paired games](results/classic_surplus_guards.csv)
kept identical tick recordings. The next place to look for soldiers
is in other recruiting formations and the purchasing queue.
