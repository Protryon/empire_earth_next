# Making room for ships

The [release panel](CLASSIC_RELEASE_2026_12_28.md) exposed an
unintended loss of workers while tracing the galley on 48010. A
naval request for two submarines led to an order to delete twelve
workers. Another player lost 89 to a single warship request.
The military target share can be negative after subtracting the
army and its requests. A negative remainder measures how far the
army exceeds the target. It tells us nothing about the number of
workers a ship could displace.

## Replay plan

* Census all the clean logs for fleet retirements. Count identical
  histories once. Check the request, the accepted command, the
  class and the real population and queue at the decision.
* Replay every affected history involving either December 28
  version. Start with the original scripts and verify the reload
  before changing player two. Compare continuing the existing
  requests under ordinary training and population rules, with
  neither naval nor space maintenance retiring workers itself.
* Follow that first ship from request to payment, plus all ships
  bought, worker losses, production and income for the next ten
  minutes where possible. Check the end through the 300-minute
  cap. Inspect any new failure to launch the requested ship.
  Keep the unmodified opponent and distinguish a different game
  from a loss of the requested capability.
* These are four selected late games on three maps, two from the
  same opening. Use them to diagnose the fault. Do not use them
  to estimate a win rate. Check both naval and space maintenance
  at full population and below the limit in the Lua tests.

## What to verify on new maps

The first attempt removed the special retirement. Ships still
had to wait for space to enter the ordinary training queue. On
48010 that delayed purchasing two submarines for 2,253 seconds.
Test a second version that can queue a fresh maintenance order
while training would otherwise be blocked by population.
Use the engine receipt and then look for actual units. In
particular, another request for the same class must account for
paid orders. Keep general worker retirement fixed.

For the fresh check freeze the scout and shoreline fixes on
both versions and play each against itself, with normal and
profiled repeats. Use the [coverage runner](CLASSIC_COVERAGE.md#reproduce)
and seeds 48401 through 48408. Take the map, era, difficulty and
stock from the scout cases 48301, 48302, 48303, 48304, 48305,
48307, 48308 and 48308 in order. Change the last to Medium.
Use 210, 210, 150, 150, 120, 90, 75 and 75 game minutes.

Primary check for the defect is how many citizens are ordered
out for maintenance. Examine reported retirement against accepted
delete commands. Follow the blocked ships to a live fleet or
failure to appear. Count games with no such request separately.
Report command changes, instruction limits, gaps in orders and
deposits, live ships and outcomes. A target is never a victory.

Compare `f38348e4d5` with `8e44a372d5` in the fresh games.
Run the original saves with their original versions plus only
the fleet fix so the previous observations remain comparable.

```sh
python3 -IB tools/classic_ai/coverage_check.py "$runs" "$runs/games" \
    --exe "$exe" --data "$data" --profile --seeds {48401..48408}
```
