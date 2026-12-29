# Paying for upgrades while the crews are working

## Decision before confirmation

Compare the [outpost release](CLASSIC_OUTPOST_CREWS.md) at
`5b14cc6081` with the new payment rule. Test Standard land openings
from Prehistoric. Use the [farm test plan](CLASSIC_FARM_TRANSITION.md#test-plan)
with 52801–52824, twelve Low and twelve High, a previous mirror and
both changed seats on every map. Keep the simulator, difficulty,
civilization settings and 600 population per player fixed. Run up
to 300 game minutes. Keep all results including worker collapses
and time limits. Score wins, losses and open games per map as usual.
Report the mean, median, direction counts, weakest quarter, sign
test, bootstrap interval and leave-one-out range, including the
earlier 150 and 210 minute outcomes.

First verify that the simulator accepted each payment. Measure
Irrigation, Hardened Chisel and Metal Working by minute 120 and
report pairs that end sooner separately. Check first payment
relative to the arrival of Copper or Bronze. Compare food and
metal deliveries, staffing, army and strength at 90 and 120, with
age progress, deaths, exchange and stock growth at the last
common sample. An earlier upgrade should increase production while
the crew can benefit from it. Keep the rule if it does so without
a clear loss of military performance. A win advantage requires
separate evidence in the final outcomes.

A separate development sample uses 52701–52716, one changed
seat versus its previous mirror, Low and High, through minute 120.
Another uses the first eight [three-player maps at 400](CLASSIC_OUTPOST_CREWS.md#three-player-games)
with restricted Blue and unchanged opponents. Neither set can
confirm the result.

## What changes

The [central purchasing pass](../../data/ai/classic_lua/purchasing.lua)
checks once every 15 game seconds after emergency orders and tower
range and before regular training. From Copper, when home is quiet,
pick the largest eligible group with at least twelve assigned
miners of the relevant metal or twelve worked plots. Try one
payment. The ordinary research queue keeps its turn, and a failed
order leaves the upgrade available. No extra money or sight is granted.

* Irrigation can spend wood earmarked for the next plot. It leaves
  the first granary and University budgets intact.
* The first iron and gold upgrades become candidates in Bronze.
  Later upgrades keep the ordinary rules.
* If food or wood is being saved for an advance, allow an exception
  only when the limiting resource is at least two minutes away.
  A resource that would fall short must be coming in at least
  twice as fast per minute as the price, and must recover at least
  a minute before the limiting resource.

[Focused tests](../../tools/classic_ai/crew_research_tests.lua) cover
size, eligibility, payment, the live receipt and reserve boundaries.
