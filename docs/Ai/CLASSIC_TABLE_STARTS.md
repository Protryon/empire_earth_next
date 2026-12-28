# Preserving a counter from the target to the attack

Classic still uses [gun infantry](CLASSIC_GUN_ORDERS.md) as its line
from Renaissance through Industrial. When the target's actual unit
families call for melee Cuirassiers, [up to four open attack
slots](CLASSIC_COUNTER_SLOTS.md) keep that choice. In the field the
[riders wait for the infantry](CLASSIC_COUNTER_APPROACH.md). An
artillery escort keeps its existing orders.

## Sixteen Prehistoric starts

[Matched games](results/classic_table_starts.csv) against the
`f0219b91e8` Classic had five wins, six losses and five time limits
under each policy. Thirteen matches reproduced the entire control
tick recording. The three others bought Royal Cuirassiers and all
three improved raw exchange, adjusted exchange and both measures
of lead. The sample is small. Nothing here establishes a change
in win rate.

| Candidate change | All 16 mean | All 16 median | Three affected mean | Three affected median |
| --- | ---: | ---: | ---: | ---: |
| Civilian combat deaths | −1.7 | 0 | −9 | 0 |
| Military exchange | +818 | 0 | +4,363 | +3,625 |
| Exchange adjusted for both incomes, less stored wood | +1,094 | 0 | +5,834 | +4,016 |
| Lead less stored wood | +1,640 | 0 | +8,746 | +2,359 |
| Lead excluding all wood | +1,318 | 0 | +7,027 | +1,829 |

Removing the largest gain leaves mean raw exchange up 423 and lead
without wood up 191 across the remaining fifteen. On 3875, the
largest swing, Classic finished the common clock with 34 more
workers, 21 more soldiers and 12 fewer buildings lost. On 3877 it
had 28 more soldiers but three fewer workers, eight more civilian
deaths and 15 more destroyed buildings. On 3873 both won, with six
more soldiers and six fewer workers at the common clock.

## What changed in battle

* From the [first different payment](results/classic_table_decisions.csv)
  through the next ten game minutes, across the three affected
  games, civilian deaths fell from 26 to 16 and raw exchange rose
  from +2,295 to +6,155. Both seats still had the same tick history
  before the changed order.
* During [Renaissance through Industrial](results/classic_table_purchases.csv)
  the tested seats paid for 575 versus 572 gun infantry, zero pikes
  on either side, 16 versus 35 melee Cuirassiers and 14 versus 11
  siege weapons. Riders killed 17 versus 47 soldiers and lost 11
  versus 32 riders. This does not assign the overall gain to those
  kills alone.
* Of eight [late land departures](results/classic_table_marches.csv)
  with at least eleven minutes of follow-up from planning, four
  contained riders and three had at least eight gun infantry with
  three or more riders. No control departure brought melee riders.
  `counter.screen` fired twice on 3875 and once on 3877.
* The [battery audit](results/classic_table_siege.csv) over all
  ages found 37 versus 38 armed marches with 84 guns in each
  policy. Firing guns rose from 42 to 43. Hits went from 621 to
  606 and towers from 82 to 78. The tradeoff in late artillery
  warrants a separate test.
* On 3875 and 3877 the first receipt to differ was a rider in place
  of a Galleon in the command sequence. Both still paid for the
  Galleon in that tick. Of +13,090 total exchange, [ship losses](results/classic_table_ships.csv)
  explain +3,000 and other military losses +10,090. For that split,
  use the first differing training time through the common cutoff,
  [unit category 4](../../tools/classic_ai/pilots/recovery/copper_battle_losses.py)
  and [list prices](../../tools/classic_ai/exchange.py) for both
  sides. Fishing boats are workers.

## Changes kept separate

A wider [siege delay](CLASSIC_DEFENSIVE_GUNS.md) also improved some
ten-minute results. It cost a timeout on 3886. Keeping counter orders
and restoring ordinary artillery payments reproduced all 14,755
ticks of that control. On all eight seeds 3880–87, temporarily
disabling the delay and then removing its code gave identical
90,919 tick records. The [combined decisions](results/classic_counter_and_siege_orders.csv),
[purchases](results/classic_counter_and_siege_payments.csv),
[formations](results/classic_counter_and_siege_plans.csv) and
[siege audit](results/classic_counter_and_siege_batteries.csv) refer
to the sixteen `lineaim` trials with the delay.

The first fix for a rider under a separate order also prevented
ordinary early formations from walking forward. In the [broad
version](results/classic_volley_scope.csv), exchange fell in 11 of
16 games, averaging −5,666 with a median of −4,950. The first
difference on each of the 15 changed maps was a missing move.
A limit to mixed gun infantry and melee riders reproduced all
181,310 tick records from before the broad fix while preserving
the volley in [the reservation test](../../tools/classic_ai/charge_tests.lua).

On 3884 the reporting check rejected a roster whose last Pilum
had died 114 game milliseconds earlier. A defender returning to
attack now rechecks living owners and forwarded IDs on a private
copy. Empty rosters give no departure. The corrected `liveguard`
record repeated all 12,922 simulation records of `guardaim` and
removed the false march. The [test](../../tools/classic_ai/aid_tests.lua)
also checks that the report leaves the live group unchanged.

## Reproduce

Use the [split PGO procedure](CLASSIC_REPLACEMENT_ORDER.md).
Run 3872–3887 from Prehistoric for up to 12,600 game seconds. Use
seat one for even seeds, seat two for odd, high resources on
remainders 0 and 3 modulo four, low on 1 and 2. `powderbase` is
the previous Classic on both seats. `tablelive` uses the current
selection, purchasing and group modules on the tested seat.
Read results on the last common sample per comparison. A different
opponent finish can change the value for the same control.

Use [the trial patches](../../tools/classic_ai/pilots/campaign/)
to check intermediate decisions. Apply `liveroster` to the table
version for `lineaim`. Applying `lineclear` then limits that
delay to an active home alert. Alternatively apply `guardaim`
to `lineaim` to reproduce the broader movement, then `guardclear`
for that version's eight home-alert tests. Early trials preceded
the roster correction. Only the logger changed for the 3884 replay.
The [extra cutter tests](CLASSIC_EXTRA_CUTTERS.md) use this broader
movement as their base.
