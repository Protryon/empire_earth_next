# Repairing a guard tower under attack

Classic now tries a nearby worker as soon as a defended tower needs
repairs. The [attacker can see the work](CLASSIC_NAVAL_COUNTERS.md#spotting-repairs)
and deliberately fire on the repairer. The builder has to survive
the trip and start work for this trade to make sense.

## Orders

* [Strategy](../../data/ai/classic_lua/strategy.lua) reports a hit on a
  finished guard tower. If several take damage in one update, report
  the one with the lowest fraction of its health left.
* [Purchasing](../../data/ai/classic_lua/purchasing.lua) handles one
  alert at a time. Start looking at 90% health. Stop at over 90%, on
  loss of the tower or after 90 seconds without another hit. Do not
  dispatch below 20%. The search can retry after eight seconds and
  an accepted order gets at least twenty seconds.
* Use one idle citizen or gatherer within eight tiles, with at least
  half health and a clear approach. Check the existing builder,
  route, scout, ferry and assignment rules. Leave a repair in progress
  alone. A dead or converted repairer gets no replacement during
  the alert. An idle worker doing routine maintenance on a finished
  guard tower has a 16-tile limit and skips the active alert.
* `guard.mend` logs the tower, HP, worker, squared distance and
  previous action after acceptance. [The regression cases](../../tools/classic_ai/builder_safety_tests.lua)
  cover conflicting orders, danger, distance, death, expiry, healing
  and a change of owner.

## Did the worker get there?

Use the [Game 9 lobby and 67026](CLASSIC_ISLAND_FISHING.md) for
200 game minutes. Replace all seven seats together. Add identical
sampling to the three policies based on `eaeff0c734`. On accepting
a repair on a completed tower, follow that worker for up to 90
seconds or the next assignment being measured. Record action and
target changes as well as periodic health samples. The start column
requires the owner to see the worker building on this tower within
four tiles. A health increase alone can come from another worker
or an upgrade.

| [Sampled orders](results/classic_pace_tower_repairs_sample.csv) | Orders | Over 16 tiles | Started | Tower HP rose |
| --- | ---: | ---: | ---: | ---: |
| Original routine | 106 | 88 | 11 | 18 |
| Routine with distance limit | 11 | 0 | 7 | 8 |
| Distance limit and alert, routine only | 2 | 0 | 2 | 2 |
| Distance limit and alert, urgent only | 17 | 0 | 17 | 17 |

Only four of the 88 distant orders reached a sampled start.
Three distant orders had less than 90 seconds left at the cutoff.
The 106 original orders included 50 distinct worker and tower
pairs. Repeated orders are part of the cost. For urgent orders
the median observed time to start was 6.84 seconds. Five jobs
showed a health increase within 15 seconds of another hit.
No urgent repairer or target was lost in the 90-second window.
The instrumented alert could switch to the latest target.

## Default check

Repeat without sampling on the newer [ferry baseline](CLASSIC_ISLAND_JOBS.md#reserving-and-returning-workers)
`1f2676dadb` and with `cf1758a29b`. The latter keeps one alert
through subsequent hits. [The alert log](results/classic_pace_tower_repairs_alert.csv)
follows tower IDs across upgrades. Fifteen orders went to gatherers
and one to an idle worker. Four towers took another hit within 90
seconds. All 16 workers and towers survived that interval. These
are accepted orders with known survival. The start measurement
above belongs to the diagnostic games.

| [Seven seats](results/classic_pace_tower_repairs_seats.csv) | Ferry baseline | Local repairs |
| --- | ---: | ---: |
| Completed towers hit / lost | 31 / 12 | 30 / 8 |
| Land worker deaths to enemies | 204 | 405 |
| Of those, last job wood | 62 | 233 |
| Woodcutters killed by surface warships | 38 | 60 |
| Metal delivered / used | 377,563 / 367,940 | 371,437 / 349,161 |
| Military units alive | 806 | 835 |
| Troops reported ashore | 351 | 525 |

The local order solves a real arrival problem. The whole games
give a mixed result. On the Game 9 map alone the first two players
lost 221 woodcutters, up from 44. Enemy infantry accounted for
many of those losses. Workers can keep cutting or walking along
the forest long after the initial order. A warning tied to the
tree named in that order can miss the actual fight. The next
test checks dispatch by the location of recent losses. The two
maps give no independent estimate of win rate and no causal
estimate of the extra losses from one specific decision.
