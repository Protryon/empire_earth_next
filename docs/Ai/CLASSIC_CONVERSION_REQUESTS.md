# Keep requests current when an upgrade replaces a unit

## The failure

On 55205 seat 1 in the short queue pilot, the Barracks accepted
six Macemen between 4,578,470 and 4,585,652 ms. The Short Sword
upgrade had already finished. A read of the cached technology tree
said Macemen were available. A live read at every one of those six
payments showed the class was obsolete. A private trace of the
producer showed an empty queue before each command, an accepted
unit immediately after it and an empty queue again by the next
observation. For example, the first payment took iron from 42 to
12 and the next sample showed 42 again. No Maceman was produced
by those orders.

The [simulation](../../crates/ee_sim/src/units/unit/cu_body/production.rs)
can admit an order and then refund an unavailable class when it
reaches the front of the queue. A command receipt is evidence of
admission. It cannot establish that a recruit is in training, that
the cost remains spent or that the soldier ever arrives.

## Fix

* At payment, [purchasing](../../data/ai/classic_lua/purchasing.lua)
  checks the live status of a class that can still be replaced in
  this age. If the class has retired, withhold the command and keep
  the money free. The same decision uses one consistent snapshot.
  The next one reads a new tree, even after a save and reload.
* [The unit queries](../../data/ai/classic_lua/units.lua) follow
  conversions in the player's researched upgrades. Require an
  obsolete predecessor and a trainable successor. A chain has a
  bounded search. Merely entering a new age cannot force a change.
* Update favorite classes and unpaid formation slots. Reconcile at
  the original mission priority with current prices. Count existing
  paid replacements before asking for additional spending. Leave
  the engine's own queue, veterans, population cap, resource checks,
  home defense and pause rules intact.
* In a game log, `recruit.changed` is a withheld stale order.
  `recruit.renew` counts replacements of open formation slots.
  A paused raid can have an updated slot and still spend nothing.

The [regression test](../../tools/classic_ai/conversion_requests_tests.lua)
loads a cached tree before and after a refused payment, follows two
successive upgrades, accounts for a replacement already at a producer
and reprices the remaining defense request. A raid stays paused.

## Test registered before 56001–56024

Use `80236ec3a8` as the prior version and `adb6b8b308` for gameplay.
Run both seats and the prior mirror from Prehistoric to minute 300
or game end. Both versions have the same rule for surplus wood.
No limit on Bronze queue depth is in this test.

1. Audit the first different command against changes of formation,
   favorite and live eligibility. Check whether a changed decision
   preceded any relevant upgrade. Record the time from an observed
   stale payment to a new order on that line. Do not count the old
   and new unit as two jobs. A missing order can be correct if there
   is no longer demand, a raid has been held or the money is gone.
2. Report how many seats encounter a stale class, how many slots
   change and how often orders for retired classes continue past
   the nominal research time. Nominal duration is a screen for
   replays. Verify actual retirements with live checks on a separate
   panel selected for unusually large bursts.
3. Compare common samples for citizen deaths, surviving workers,
   army, deposits, net spending, raw and income-adjusted exchange.
   Include unchanged seats. Average the two seat changes per map,
   then show mean, median and sensitivity to one extreme map.
   Report wins and losses separately at 150, 210 and 300 minutes.
4. Treat an accepted and immediately refunded order for an obsolete
   class as a correctness problem. Weigh strength changes separately
   from the correctness fix. Investigate an overshoot in new spending
   or an excessive delay to the next age on its own merits.

## Checking eligibility at the instant of payment

The [eight selected seats](results/classic_pace_convert_live.csv)
include large bursts of apparent late orders and the Maceman example.
The replay instrument read the live training technology just before
each payment. On a missing, obsolete or unavailable technology it
recorded the class, producer, cached and live availability and queue state.
Each [exception](results/classic_pace_convert_retired.csv) had to
match the next command by time, issuing player, training technology
and producer.

| Measured over each entire replay | Earlier | Renewed |
| --- | ---: | ---: |
| Live exceptions followed by an accepted order | 251 | 0 |
| Of those, live technology already obsolete | 249 | 0 |
| Obsolete with an empty producer | 238 | 0 |

The other two earlier exceptions were Carrier Fighters unavailable
at the live check. Their technology was still current. This trial
targets retirement. It cannot establish a general fix for a missing
prerequisite. On 55201 seat one the Barracks accepted 52 retired
Doughboy orders in 26.2 seconds.

Check the instrument itself by replaying each version with the probe
off. All command receipts, simulation samples, end times and outcomes
matched. The earlier games contained 269,238 commands and 7,656
samples, the renewed ones 211,569 commands and 6,890 samples. See
the [replay checks](results/classic_pace_convert_replays.csv).
The counts differ between the versions because the games changed.

### What actually reached the field

Two more [unit traces](results/classic_pace_convert_created.csv)
matched their uninstrumented games. An upgrade can report both a
creation and a swap for a single veteran. Keep those separate from
reinforcements.

* On 55205 seat one, 12 Short Swordsmen appeared on the swap tick.
  One more came before renewal. Eight outstanding slots changed class
  and seven new Short Swordsmen appeared from 32.1 to 114.4 seconds
  after renewal.
* On 55209 seat two, two archers were swapped. A stale Slinger
  payment was withheld and 29 slots changed to Flaming Bowmen on
  the next step. The first new order came after 26.6 seconds. Eleven
  new Bowmen appeared from 27.6 through 406.0 seconds after the
  withheld payment. Training already in progress can contribute.
  The trace does not identify the original payment for each birth.

### Losing a game after making a better purchase

[The pilot](results/classic_pace_convert_pilot.csv) compared the full
change and the eligibility check alone to the same earlier games.
Earlier play had five wins, two losses and one game still open. The
check alone had four wins, three losses and one open. Renewal had
three wins, three losses and two open. Both changes lost the original
win on 55209 and left the win on 55201 unfinished.

Twenty minutes after the first difference on 55209, renewal left
32 soldiers against the original 14. It lost 14 land citizens against
20 and had +910 military exchange against −190. The later loss is
real. It does not tell us to discard those 29 requests. On 55201 the
first difference with renewal was a Frigate order. The land army
also changed. Within 20 minutes Phalanxes killed 33 Horsemen and
Bronze Spear Cavalry compared with nine in the earlier game. Military
exchange fell from −65 to −4,025. With only the eligibility check,
the first difference in this game came more than 38 minutes later.
These are different fights.

The [early comparisons](results/classic_pace_convert_pilot_early.csv)
include nominal prices of accepted training and actual changes in
stocks after accounting for income. The second measure includes all
spending. Neither can identify the cost of one particular engagement.

In the full pilot, 90 [slot changes](results/classic_pace_convert_pilot_changes.csv)
covered 1,120 unpaid places including 374 on naval lines. Within
the shared observation windows the number of old orders after the
[listed completion time](results/classic_pace_convert_pilot_lines.csv)
fell from 248 to 50. Within 30 seconds of that nominal time it fell
from 238 to 14. A technology may wait behind another order, so the
live eligibility check takes precedence over either estimate.

## The 24 new maps

The [72 games](results/classic_pace_convert_games.csv) used the
registered pair and the same executable. Both sides started in
Prehistoric with the paid upgrade rules. Each change is relative to
the same player's mirror seat. The [48 pairs](results/classic_pace_convert_effects.csv)
share the last sample before the earlier ending or the cap. Match
outcomes follow the full games.

In 47 seats a command changed. The first came at minute 42.6,
the median at 70.8 and the last at 138.1. In all 47 there was a
[corresponding event](results/classic_pace_convert_lines.csv) by that
time, sometimes a change in what the group wanted long before the
first visible order. In 38 of the 47 there had already been a change
in outstanding slots, in seven a withheld payment and in 24 a change
of favorite on a researched line. These categories overlap. A blank
first command can mean the previous version issued an order and the
new one issued none.

* [The event record](results/classic_pace_convert_approvals.csv)
  contains 89 checks that withheld 108 requested units in 36 seats.
  At 73 of the 89 checks there was an accepted successor order before
  the end of observation. Among those 73 the median wait was 7.2
  seconds. In 52 cases it was under a minute. More than one check
  can lead to the same next order.
* The planner updated 6,562 outstanding slots in 596 groups of changes,
  including 3,049 naval slots. A slot that survives another upgrade
  can change more than once. There was no subsequent order for the
  old class after any of these changes or withheld payments.
* On the [listed training schedule](results/classic_pace_convert_later.csv),
  apparent late orders fell from 601 to 173. In the first 30 seconds
  after nominal completion they fell from 476 to 39. Timing alone
  cannot distinguish a queued upgrade from a completed one.

### Rechecking the 173 apparent late orders

**All 173 were legal when issued.** In the renewed version
(`dfd97227e5`), 20 of the 48 seats contributed these orders.
We replayed each of those seats through its original finish. The
[checks by seat](results/classic_pace_convert_readbacks.csv) matched
all 514,532 command lines and 17,726 sample lines in order, as well
as the winners, outcome and end time. These are extra observations
of the same games.

Before sending a train command for a class under review, query
`ai.techs{id=tech.id}[1]` and record the class, producer, reason,
cached availability, current availability and current obsolescence.
Match the next command to that player, millisecond, training
technology and producer. The two groups of eight and twelve seats
gave 3,236 live reads. Match the [flagged payments](results/classic_pace_convert_verified.csv)
to the earlier schedule by seat, old class, upgrade ID, research
site and research order time. Check multiplicity against the original
train receipts, since one producer can accept five orders in a tick.

The 173 orders include 96 ordinary, 39 raid, 33 defense, four siege
and one emergency purchase. The delay past the listed duration was
74.1 seconds at the median and 418.9 seconds at the maximum. The old
technology was still available and had not been retired in every
case, including the 39 in the first 30 seconds. An upgrade can wait
in a queue. A positive availability check establishes that the AI
could place the order. It cannot tell us how soon that unit appeared
or whether it was worth buying. Use the live check when diagnosing
obsolete requests. Keep the schedule as a way to find cases.

### How the army and the economy responded

All 47 changed seats have [twenty complete minutes](results/classic_pace_convert_early.csv)
after the first command difference. These are **mean / median** seat
changes at the same elapsed time. Expenditure is collected resources
less the change in stores. Military exchange values kills minus losses
at unit cost. Positive figures for citizen deaths mean more losses.

| Minutes later | Soldiers | Land workers | Expenditure | Exchange | Citizen deaths |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 2 | +0.1 / 0 | +0.2 / 0 | +67 / +24 | −29 / 0 | +0.1 / 0 |
| 5 | +1.8 / +1 | −1.6 / 0 | +168 / +113 | −19 / 0 | +1.0 / 0 |
| 10 | +1.9 / +1 | +0.6 / 0 | +317 / +183 | −255 / −120 | +0.7 / 0 |
| 20 | +2.9 / +2 | −5.9 / −5 | −237 / −326 | −81 / −60 | +1.7 / +1 |

The early army gain comes with a reproducible concern. At twenty
minutes, 32 of the 47 seats had fewer workers and 29 had fewer
occupied plots. Median changes were three fewer plots and five
fewer occupied plots. Food deposits declined 176 on average and 75
at the median. Test how much of the shortfall comes from training
workers, finding jobs or paying for the next field. A comparison
of later games alone would miss this opening cost.

Across the whole shared interval the [party trace](results/classic_pace_convert_parties.csv)
shows 83 assembled pushes against 50 previously and 924 raids against
1,020. The 83 pushes sent 2,756 soldier appearances and made contact
75 times. Check contact separately from the mission's combat value.

### Outcomes and variation

At minute 150 there were three wins, four losses and 41 open games.
At 210 there were 16 wins, 12 losses and 20 open. At 300 there were
**20 wins, 21 losses and seven open**. The last [paired result](results/classic_pace_convert_outcomes.csv)
improved three maps, tied 17 and worsened four. The sign test is
inconclusive.

These [map changes](results/classic_pace_convert_summary.csv) average
both seats within each of the 24 maps. The final columns recalculate
the mean after omitting the lowest or highest map for that row.
Omitting the lowest map gives the largest remaining mean, called
`omit_high` in the table file. Omitting the highest gives `omit_low`.
Keep [losses by activity](results/classic_pace_convert_jobs.csv)
separate from the total.

| Change | Mean | Median | Omit lowest | Omit highest |
| --- | ---: | ---: | ---: | ---: |
| Workers | +5.9 | +14.8 | +9.2 | +2.6 |
| Army | −2.7 | +1.5 | −0.6 | −4.8 |
| Land citizens killed | +1.4 | −27.8 | +8.7 | −10.2 |
| Military exchange | −257 | +588 | +563 | −1,007 |
| Exchange adjusted for production less stored wood | +910 | +1,372 | +1,968 | −200 |
| Gold and iron deposited | −209 | +1,890 | +803 | −894 |
| Food deposited | −3,768 | −4,582 | −2,899 | −5,230 |
| All deposits | −3,482 | +1,987 | −1,064 | −5,373 |
| Resources used | +2,158 | +2,667 | +3,840 | +857 |

Keep the eligibility and formation correction. The resource use
gain survived either omission. So did the food reduction. This
experiment leaves overall competitive strength unresolved.
