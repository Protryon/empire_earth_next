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
