# When a counter reaches the battlefield

A target could put Cuirassiers at the top of the [counter
table](CLASSIC_GUN_COUNTERS.md) and still never face one in an attack.
The [gun infantry rule](CLASSIC_GUN_ORDERS.md) replaced the unfilled
slots after the army picked its counters.

## What left town

[Attack plans](results/classic_gun_line_plans.csv) covers 190 land
attacks on the 16 `powderline` seats and ten `riflemetal` seats in
the gun infantry study. [The reader](../../tools/classic_ai/pilots/recovery/attack_plans.py)
matches a plan to its first issued march and exact unit roster. It
uses the latest economy sample before or at the plan. A three minute
release frees unfilled orders. It does not prove the group marched.

Of the 131 Bronze or later plans with at least 11 minutes of
observation left, the median plan asked for 75 units and the median
army had 51. There were 105 releases, cancelling 5,203 open slots.
Six released groups never marched. Of 120 departures the median
carried only 16 soldiers, 94 included siege and 32 sent at least 24
units. In Renaissance through Industrial, 28 of 31 plans marched.
The median departure was 21 units, 22 groups carried artillery and
zero brought a melee rider. The size mismatch deserves a separate
test even with better purchases.

## Three ways to supply support

* The first trial bought a counter with spare food and gold when
  two gun infantry were unaffordable. It chose between Cuirassiers,
  mounted guns and Hand Cannoneers using sightings, table weights,
  army size and replacement income. The cap was 20.
* The second required eight gun infantry and six relevant sightings
  belonging to one enemy. It limited cavalry to eight, at most a
  third of the line and what six minutes of production supported.
* The third kept up to four melee riders per attack from slots
  the table had selected. It added no new standing demand.

Mean / median paired changes to the shared end are below. A negative
civilian number means fewer land workers killed in combat. Adjusted
exchange accounts for both economies after removing stored wood.
Lead excludes wood entirely. These pilots reused some maps. They are
not 30 independent draws.

| Purchase | Pairs | Civilians | Raw military exchange | Adjusted | Lead |
| --- | ---: | ---: | ---: | ---: | ---: |
| Spare gold | 14 | −1.5 / 0 | −365 / 0 | −690 / 0 | −1,564 / −41 |
| Small cavalry reserve | 8 | −10.4 / 0 | +518 / +70 | +489 / +33 | +1,857 / +70 |
| Table slots | 8 | −2.5 / −0.5 | −36 / +98 | −514 / −172 | +112 / +495 |

The first two policies disagreed with their own opening ten minutes.
Across the eight complete windows after a spare gold decision, raw
exchange rose from 9,105 to 14,900. For the small cavalry reserve it
fell from 11,190 to 4,185 across six windows. The reserve is worth
revisiting. Its late lead gain was −112 per pair after dropping the
largest gain. Neither policy changed a win or loss.

The table choice fired in seven games. In the six complete ten minute
windows, civilians killed fell from 83 to 68 at home and 70 to 50 on
the other side. Raw exchange fell from +655 to −1,395. Across the
eight complete comparisons one timeout became a win on 3813. The
first four averaged −3,308 in lead and the later four +3,532.

The reason to keep selected slots is that Classic finally used the
counter in the right group. The 17 late departures in the controls
had no melee riders. Of 18 trial departures, 11 had melee riders
and eight carried at least three with eight or more gun infantry.
Across the recorded gun infantry periods, paid gun infantry rose
from 963 to 1,051, Cuirassiers from 61 to 103 and siege from 34
to 36. Neither side ordered pikes. Riders killed 34 versus 58
soldiers and lost 48 versus 83 of their own. Their approach still
matters.

## Default

[Army selection](../../data/ai/classic_lua/army.lua) records which
attack slots came from the target's counter weights of 3, 2 and 1.
Changing the class to fill a battery invalidates that selection.
[Purchasing](../../data/ai/classic_lua/purchasing.lua) keeps up to
four open slots for the current, available Cuirassier. Random
favorites and obsolete riders still convert to gun infantry. The
improvement budget sees the same choices. Existing veterans remain
eligible, so this is a cap on replacement slots, not all riders
that might march. A `counter.pick` in a playtest is the group's
first retained preference. It does not count paid riders.

## Reproduce

Use the [matched PGO procedure](CLASSIC_REPLACEMENT_ORDER.md), the
[gun infantry overlays](CLASSIC_GUN_ORDERS.md) and the
[trial patches](../../tools/classic_ai/pilots/campaign/).
`goldcountera` and `smallwing` apply the same change to each
line policy. Apply `riderpickA` to `riflemetal` and `riderpick`
to `powderline`. The final implementation also checks producibility,
mission and upgrade consistency.

* [Shared game results](results/classic_counter_choices.csv) and
  [clock matched events](results/classic_counter_receipts.csv) have
  the same pair order. Use the seed, seat and both policies for joins.
* [counter_windows.py](../../tools/classic_ai/pilots/recovery/counter_windows.py)
  checks that ticks match before the first `gold`, `support` or
  `pick` event. Blank windows have insufficient observation time.
  `requested` counts direct orders. A retained slot has no order
  quantity. Other missions can pay for the same class.
* [Training and fights](results/classic_counter_orders.csv) and
  [attack rosters](results/classic_counter_plans.csv) cover the
  eight table comparisons. Filter the plans on `follow_11` and
  eras 6 through 8 for the late composition counts.

## How much weight to give the table

Two follow-ups used the [same starts](CLASSIC_TABLE_STARTS.md)
and opponent as `aeb969a57e`. These were [small paired
screens](results/classic_table_weight.csv) on maps where known
enemies could change the choices. They measure a particular set
of opportunities.

* [Keep up to eight](../../tools/classic_ai/pilots/campaign/eightcounter.patch)
  instead of four available melee Cuirassier counter picks. On
  3873, 3875 and 3877, [gun-era hiring and
  combat](results/classic_table_weight_payments.csv) recorded
  35 → 46 riders and 338 → 348 gun infantry. Rider kills of
  enemy soldiers rose from 47 to 60, with 31 → 37 riders lost.
  The larger force did more damage individually. All three
  maps lost military exchange and lead excluding wood. A win
  on 3873 became a timeout.
* [Count fighters of each type](../../tools/classic_ai/pilots/campaign/countpicks.patch)
  instead of giving each observed type a single vote. A land
  type could contribute up to eight copies of its 3, 2 and 1
  weights to a general attack from Bronze through Industrial.
  This also let the selection displace the line. In the ten
  minutes starting at the [first different training
  command](results/classic_table_weight_orders.csv) on 3875,
  foot soldiers fell from 17 to zero while melee riders rose
  from four to nine. On 3877 the first different order switched
  from a Phalanx to a Frigate. Foot orders fell from 30 to 12
  and the timeout became a loss.

On 3873 and 3875 in the second test, the games diverged before
the first different purchase. The ten-minute counts describe
the resulting production. They do not isolate the effect of that
purchase. Use the training iterator, first differing command
and summary in [replacement_windows.py](../../tools/classic_ai/pilots/recovery/replacement_windows.py)
with the common clock, retaining the first differing tick time
separately. A blank order means the other side ordered first.

| Change | Seeds | Extra civilian deaths | Exchange | Adjusted exchange | Lead excluding wood |
| --- | --- | ---: | ---: | ---: | ---: |
| Eight picks | 3873, 3875, 3877 | +19 / 0 | −7,112 / −7,785 | −8,257 / −7,740 | −12,336 / −8,495 |
| Count fighters | Same plus 3878 | +87 / +85 | −12,085 / −5,780 | −24,469 / −21,802 | −62,875 / −64,909 |

Changes show the paired mean and median. Adjusted exchange uses
economic strength excluding unspent wood. The four-pick limit
stays in place. A useful follow-up would preserve an infantry
minimum before asking the table to fill the remaining places.
