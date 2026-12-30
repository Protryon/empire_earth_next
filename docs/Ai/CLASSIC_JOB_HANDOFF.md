# When a gatherer changes jobs

## Correction and test plan

A food shortage can make Classic stop an iron miner, then choose
another worker for the mine in the same update. Before `0234ee6795`,
[the rebalancer](../../data/ai/classic_lua/econ.lua) marked a worker
idle without checking the stop receipt. If the stop succeeded after a
count of occupied places, that count could still include the miner.
A later accepted gather order could correct the count, too late for
a worker already looking for an opening. The old approach could also
leave the prior trip in the response to danger at a field or a tree.

The rebalancer now uses the existing worker recall routine. It waits
for acceptance of exactly one stop before releasing a job and retiring
its trip, invalidating the worker record and putting the worker on
the idle list. A refusal ends that search for surplus workers so it
cannot keep picking the same worker. A completed builder uses the same
rule. Only an accepted release counts for the miner-to-wood trace.

[The worker test](../../tools/classic_ai/crew_orders_tests.lua) checks
a refusal, a success code with nobody stopped and a single accepted
stop. Read the crew count before the stop and check it immediately
afterwards, then again when the worker starts another job. Check the
other miner and the trace too. The old behavior fails this test.
The scripts at `26051d4499` keep the same worker and spending targets.

## Fresh game check

Compare with `cd72942ed4`, the paid working crew release. Use the
[release protocol](CLASSIC_ROLL_PROTOCOL.md) on 53801–53824. For
each map play the previous version against itself, then change
each seat separately against the previous version. Start in
Prehistoric on Small Continental with random civilizations, Medium
difficulty, Standard rules, 600 population per player, twelve Low
starts and twelve High. Keep the PGO simulator, game data and
permissions fixed. Stop on a result or at 300 game minutes.

The primary check is agreement between the accepted order, occupancy,
worker record and next placement. An accurate count can change the
distribution of labor. Check whether releasing places immediately
causes repeated stops and orders for the same site, particularly
before a delivery. Compare stops and repeated orders from Copper
through the last common sample. Report the number of affected seats
and check five and twenty minutes from the first differing command.
Check for stalls and callback failures.

Report food, metals, staffed fields, workers, army and citizen combat
deaths at 90 and 120 minutes where available and the common endpoint.
Keep production separate from growth in stores and actual payments.
Check raw military exchange and military exchange relative to production.
For each map compare the mean win margin of the two changed seats
to the mirror, scoring wins +1, losses −1 and open games zero.
Keep the median, weaker quarter and effect of omitting one map.
Treat these games as a check for side effects. A better count remains
useful even if the resulting orders need adjustment.

Development games on 53101–53116, the restricted Game 6 start and
other three-player checks are separate. Changes to which workers
to move or which jobs to buy need their own evaluation.
