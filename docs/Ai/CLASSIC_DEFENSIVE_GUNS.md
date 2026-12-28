# Siege purchases while the town is under attack

A ranged gun helps open a fortified town. Under attack at home, the
same payment can compete with rebuilding the guard. Existing artillery
keeps fighting. The question here is which **new** purchases should
get first use of resources and training capacity.

## Keep the force target intact

[Purchasing](../../data/ai/classic_lua/purchasing.lua) divides six
minutes of income among infantry, riders and guns. Removing the gun
option also changes the total force target. In four of six replays
the first change was a missing Phalanx purchase. One other first
change was an extra rider. Only one first change deferred a gun.

The subsequent tests left the targets intact and changed how a gun
could be paid for. Every first change in training was then a gun.
We compared three ways to handle pressure.

* `defensefirst` removes artillery from the target calculation. It
  also delays attack requests for guns. This was the faulty control
  for the idea.
* `preserved` keeps the target but defers the purchase. Putting
  existing requests after the defenders in `gunscost` produced the
  same simulation records on all six maps.
* `affordguns` allows a standing replacement only if it fits the
  regular reserve. It stops the special advance payment for a
  battery and the extra purchase for a remembered enemy wall. A gun
  already requested by a formation waits for the ordinary defenders.
  `defgp` tests the same idea on the [gun infantry
  version](CLASSIC_GUN_ORDERS.md).

A visible enemy gun close to town with a finished friendly wall or
gate in reach is the counterfire exception. The check uses weapon
range plus a one-tile margin. It does not require proof of a hit.
An unfinished wall, distant sighting or remembered enemy gate alone
cannot trigger it. The normal emergency response to a siege unit
still operates.

## What the first ten minutes showed

Each column totals matched intervals beginning at the first different
accepted training command. Five `affordguns` pairs differed. The
sixth had no changed command and has no intervention clock. The
[time windows](results/classic_defensive_guns_windows.csv) also
include two, twenty and forty minute totals when both games lasted
that long.

| Change | Pairs | Guns paid | Workers paid | Civilian deaths | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: |
| Removed role | 6 | 17 → 11 | 143 → 109 | 44 → 73 | −2,165 → −5,835 |
| Kept role | 6 | 16 → 9 | 123 → 82 | 32 → 27 | −2,510 → −2,015 |
| Ordinary reserve | 5 | 15 → 8 | 123 → 81 | 32 → 26 | −5,425 → −3,170 |
| Ordinary reserve with gun infantry | 7 | 23 → 13 | 69 → 108 | 177 → 176 | −7,340 → −4,825 |

In the last seven, the first two minutes saw six more civilian deaths.
By twenty minutes deaths were 250 → 249. Military exchange then
favored the control, −4,725 → −10,520, despite the early advantage.

Over the full shared clocks on those seven maps,
[payments during home alerts](results/classic_defensive_guns_payments.csv)
fell from 37 to three. All gun purchases fell from 97 to 81.
[Armed departures](results/classic_defensive_guns_departures.csv)
fell from 23 to 20. Distinct guns hitting identified fortifications
rose from six to twelve, confirmed hits from 116 to 228, and enemy
towers destroyed from nine to twelve. Delaying the payment did not
eliminate later attacks.

## Longer games

[Paired changes](results/classic_defensive_guns.csv) are means followed
by medians. Exchange is enemy military capital lost less our own.
The adjusted column scales exchange by the economies excluding
stored wood. Lead omits wood entirely. Positive civilian figures
mean more deaths for Classic.

| Change | Pairs | Civilian deaths | Exchange | Adjusted | Lead |
| --- | ---: | ---: | ---: | ---: | ---: |
| Removed role | 6 | +69.2 / +74 | +80 / +4,940 | −3,810 / +1,127 | −13,838 / −6,710 |
| Kept role | 6 | +27.5 / +7 | +1,003 / +2,228 | +1,402 / +1,427 | +4,365 / +5,765 |
| Ordinary reserve | 6 | +27.0 / +6.5 | +1,557 / +1,740 | +1,979 / +1,182 | +4,720 / +6,025 |
| Ordinary reserve with gun infantry | 7 | −1.1 / −8 | +866 / −2,560 | +4 / −3,707 | −1,632 / +6,029 |

Neither set changed the number of finished wins or losses. The
seven-map average includes changes of −39,735 on 3803 and −25,609
on 3812. Lead improved on four maps. These were selected because
the control bought artillery while under attack. The results measure
that opportunity and cannot estimate how often a random map benefits.

## Implementation check

The trial at `166c74b378` only searches for counterfire when it
considers a gun. It schedules ordinary artillery last during an
alert and checks the normal reserve for a standing gun. Replaying
all seven `defgp` pairs with this change reproduced all 99,667 tick
records from the candidate seats. The purchase tests in that commit
cover a gun in range of a gate, a tower without a wall, a carried
enemy gun, an expired alarm and a single remaining population slot.

The broader delay stayed experimental. In the [new
starts](results/classic_counter_and_siege.csv), the first affected
purchase was a Catapult on seven maps. Over the first ten minutes
the change reduced civilian deaths by 12 and improved total military
exchange by 6,420. Over the common game clocks those seven maps
averaged 40 more civilian deaths and had a sixth loss. Restricting
the delay to an active home alarm (`lineclear`) cost a second
timeout on the same eight-map comparison. The timing of ordinary
artillery purchases stays unchanged while testing the table choices.
The [trial](../../tools/classic_ai/pilots/campaign/liveroster.patch)
can be applied to the table version to reproduce the wider delay.

## Defensive orders during a home alarm

The follow-up on [the table version](CLASSIC_TABLE_STARTS.md) changes
one conflict from Bronze onward. A queued artillery piece can use the
last place in the population cap before a waiting infantryman. During
a home alert, other queued recruits get first use of those places.
Visible enemy artillery in range of a finished friendly wall or gate
keeps the usual order. A tower by itself does not qualify.

Dispatch already pauses offensive requests during a home alarm.
The conflict can still happen with ordinary requests or a defensive
formation that asks for a gun. [The purchase
test](../../tools/classic_ai/siege_purchase_tests.lua) exercises both
reconciliation and payment. With one opening the Musketeer trains
before the Basilisk. With room for all six, a direct payment test
still funds the Musketeer and five guns, alternating Basilisks and
Bombards. Two defensive slots shared with three ordinary orders
still draw from a single queue, and the other payment stays ordinary.
The standing army target, emergency response and advance allowance
are unchanged. The advance can fund a waiting battery after the
other troops if room remains.

[Matched games](results/classic_home_order.csv) use the same opponent,
settings and seats as the sixteen starts at `aeb969a57e`. The
[first trial](../../tools/classic_ai/pilots/campaign/latefund.patch)
also reacted to threat strength alone. It reproduced 146,271 tick
records over 3873, 3875, 3877, 3878 and 3880–3887, but credited
only the two direct orders to siege in the six-place test. The
three shared ones went under ordinary spending. The current version
moves each payment with its original purpose and requires an active
home alarm. All 183,060 tick records on 3872–3887 matched the
control. Both had five wins, six losses and five games at the time
limit. The targeted queue tests establish priority. These starts
show no measured battlefield benefit from that change.

## Reproduce

Use [the PGO Classic procedure](CLASSIC_REPLACEMENT_ORDER.md)
and [trial patches](../../tools/classic_ai/pilots/campaign/).
The first six are 3742, 3744, 3746, 3748, 3747 and 3749 at 180
minutes with the mixed battery control `balancedpair` against
`twoartillery`. Apply `defensefirst` or `preserved` to the
control. For the last two steps apply `gunscost` then `affordguns`
on top of `preserved`. The seven are 3803, 3805, 3811, 3812, 3814,
3800 and 3808 in the 210-minute gun infantry check. Apply `defgp`
to `powderline` against `currentmain`. Each start uses seat one on
even seeds and seat two on odd seeds. High resources apply to seeds
with remainder zero or three modulo four. All others use low.

Run [replacement_windows.py](../../tools/classic_ai/pilots/recovery/replacement_windows.py),
[gun_payments.py](../../tools/classic_ai/pilots/recovery/gun_payments.py)
and [battery_muster.py](../../tools/classic_ai/pilots/recovery/battery_muster.py)
on each pair. Use the same game directory and the same horizon
for both sides of the comparison.
