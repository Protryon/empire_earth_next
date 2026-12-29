# Paid upgrades for working crews

## Plan before the fresh games

Compare `5a55144617` with `fda7764fef`, the [first granary](CLASSIC_FIRST_GRANARY.md)
release. Both pay for conversions, Irrigation, primary troop improvements and
tower range. Use the same game data, PGO simulator, library and permissions.
Keep the separate tests of Copper reinforcements and fishing boats out of
this comparison.

The question is whether advancing a town with miners in place lets it
start producing more metal sooner. Measure **both Hardened Chisel and
Metal Working paid within five minutes of reaching Bronze**. Use every
switched seat through the shared sample, with the number of towns reaching
Bronze, those with a full five minutes and those buying each technology.
Report both the fraction of eligible towns and the count over all seats.
Late arrivals, early losses and stalls must stay visible. Measure iron
and gold credited by minute 120 against the extra cost. Use payments in
the command log. Recheck the delivery intervals of the same workers.
Report the time of each order and distinguish it from completion.

Freeze 53601–53624 before playing. Start in Prehistoric on Small
Continental with Standard rules, random civilizations, twelve Low and
twelve High starts and a 600 population limit. Play a mirror of the prior
release and switch each seat separately against the same prior opponent.
Verify start, command prefix and tick checksums. Use the map as the
sampling unit and average the two seat differences within it. Keep all
72 games through the 300-minute cap, including unresolved games.
Use the [campaign protocol](CLASSIC_ROLL_PROTOCOL.md) for changes in
wins at 150, 210 and 300, means and medians, direction counts, lower
quarter, map resampling, sign tests and sensitivity to dropping a map.

Look for a delay in Irrigation, late Bronze, loss of land workers,
a smaller army, heavier civilian casualties or poor military exchange.
Show the raw exchange and the exchange scaled by each economy. Count
deposits separately from spending and wood left unspent. Check minute
90 and 120 as well as the last common sample. Early research can occupy
a Town Center that would otherwise be training citizens. Keep a paid
priority if the timing and production evidence holds without a clear
loss of military performance or worker recovery. Treat a claim about
wins as a separate question.

## Purchase order

The [central spending pass](../../data/ai/classic_lua/purchasing.lua)
keeps Irrigation first. Emergency spending, conversions and tower range
still precede other crew research. In a Standard land opening, review
the new tools every five game seconds for the first two minutes of an
age and every fifteen seconds thereafter. Pay for at most one through
this rule per review. Give preference to the larger eligible metal
crew, then the largest other eligible crew, then the University.
Try another producer or option when a higher choice cannot be placed.

* Six assigned miners justify their first or later tool. Allow the
  price of one newly unlocked metal tool to accumulate during those
  first two minutes when a producer stands. Drop the hold on a home
  alert. During that alert buy only a metal tool in the initial window
  and only with at least twelve troops. Allow emergency citizen
  replacement through the hold.
* Other trades need twelve workers. Count staffed plots for plows and
  later farm research. Only workers targeting game or berries justify
  hunting or forage upgrades. Count neither fishing crews nor farmers
  for those upgrades.
* University research covers vision, buildings and the philosophy
  line. Availability, the player's actual price and the producer queue
  still apply. An order refused by the simulator earns no payment or
  credit in the needs ledger.

The [Lua tests](../../tools/classic_ai/crew_research_tests.lua) cover
arrival, prerequisites, competing prices, refusal, stale requests,
recovery and pressure. The [log reader](../../tools/classic_ai/upgrade_orders.py)
matches payments to accepted commands. With `--gather-returns` it
compares consecutive 15-unit deliveries to the same drop by the same
worker. Use at least two intervals in the six minutes before payment
and two between minutes three and nine after payment. Exclude order
windows extending beyond the shared sample in the panel analysis.
The gap leaves room for the producer queue and research. It does not
establish a completion tick or a causal estimate for the entire economy.

## Development checks

Use 53101–53116 for short alternating-seat trials through minute 120.
Use 52401–52408 for the [restricted three-player test](CLASSIC_PAID_RECOVERY.md)
and the recorded [Game 6 opening](CLASSIC_GAME_6_REMATCH.md) to check
behavior under pressure. These are development checks only. Keep them
separate from the fresh comparison.
