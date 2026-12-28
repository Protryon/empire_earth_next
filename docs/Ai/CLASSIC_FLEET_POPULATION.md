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

## Results

Of 159 clean games, the logs contain 13 fleet retirement commands.
One belonged to the December 19 opponent. Three more repeat the
same player-two history on 48021. The remaining nine decisions on
the December 28 versions **deleted 422 workers**. The order receipts
match all 422 IDs. The largest order, for 89, came from a request
for a single cruiser. There was no ordinary military retirement
on either December 28 version. The December 19 opponent also used
that separate rule 136 times on seven maps, deleting 632 workers.
The current fix leaves that rule unchanged.

The replay controls reproduced the original post-load checksums at
every comparison point. Each row changes player two alone. A and B
use the December 28 release in seats two and one respectively.
"Queued" counts training jobs, which can differ in population cost.
The population and queue are from the first affected decision.

| Map | Reload ms | Checks | Pop / limit | Queued | Workers deleted before | Worker losses before → after | End minute before → after |
| --- | ---: | ---: | ---: | ---: | --- | ---: | ---: |
| 48010 B | 6,990,026 | 5,162 | 541 / 544 | 3 | 12 | 37 → 14 | 190.1 → 206.7 |
| 48021 A | 7,950,191 | 4,047 | 534 / 540 | 6 | 55, 71, 89 | 226 → 8 | 190.2 → 166.3 |
| 48021 B | 9,060,836 | 3,711 | 491 / 540 | 2 | 6, 17 | 40 → 18 | 203.9 → 216.4 |
| 48022 B | 13,350,371 | 5,464 | 511 / 540 | 19 | 21, 66, 85 | 172 → 11 | Open at 300 on both |

All nine deletions disappeared. Worker losses from reload to finish
fell from 475 to 51, including the workers off the map. The same
side won each of the three resolved games. Two victories took
longer. These were selected for the bug and have different follow-up
lengths, so use the fixed window to compare economic effects.

### The first ten minutes

Count from the first retirement in each original game, at 10,384,091,
7,979,147, 9,089,279 and 13,356,413 ms in table order. Use the same
half-open 600,000 ms interval for the modified game. Sum accepted
citizen training orders and actual deposits for the affected seat.
Count citizen deaths separately from fishing boat losses.

| Measure | Original | Fixed |
| --- | ---: | ---: |
| Citizen deaths, including deletions | 128 | 6 |
| Of these, on the map | 113 | 2 |
| Citizens ordered | 88 | 9 |
| Food | 28,582 | 28,793 |
| Wood | 8,505 | 12,255 |
| Stone | 4,382 | 4,214 |
| Gold | 11,184 | 13,253 |
| Iron | 14,222 | 14,063 |
| All deposits | 66,875 | 72,578 |

Wood accounts for 66% of the gain. Combined gold and iron rose
7.5%, entirely from gold. Do not value the entire 8.5% increase
as useful military purchasing power.

### Did the ships appear?

The fix passes actual open ship slots to purchasing. After ordinary
training consumes the available room, purchasing can fund **one**
additional class with a ready producer, no same-class training under
way, and enough resources. It respects the normal spending rules.
The engine can queue training until there is room. No worker is
deleted on the strength of a fleet target.

Five such payments produced six live ships in the assigned groups.
Both 48010 submarines joined after 162.1 seconds, against 163.1
before. Both 48021 A frigates took 73.9 seconds each. The later
48022 Warrington and submarine took 73.9 and 82.1 seconds.
The first ordinary 48022 order was paid after 177.5 seconds, down
from 185.7. Neither version could fund the first frigates on
48021 B. A battleship was bought after 738.7 seconds on both.

Across the full tails, warships ordered changed from 2 to 2, 3 to 2,
9 to 5 and 3 to 3 respectively. Keeping the workforce did not
preserve every later purchase. Two early pilots reused an existing
request field and are excluded. The corrected prototype and final
version matched on commands and checksums on all four histories.

### Fresh maritime games

All 16 ordinary games matched their profiled repeats. There were
no interrupted callbacks. Peaks were 1,732,861 of 2,000,000 step
instructions and 143,355 of 300,000 micro instructions. The longest
sampled gaps for active seats were 323.2 seconds since an accepted
order and 450.0 since a deposit. Both versions had two resolved
games with player one winning and six open. Seven maps never
triggered the old retirement and had identical command streams.
The first six ended with the same naval counts. On 48408 the fleets
included eight corvettes and eight fighters on opposite sides.

On 48407 player two deleted **13 workers** at 1,716,258 ms in
response to ten space slots it could not afford. The fix deleted
none. In the next ten minutes deaths fell from 14 to 8 and deposits
rose from 4,858 to 5,958, with metal up from 1,588 to 1,728.
Neither version paid for a ship at the limit on these eight maps.
Both sides on 48407 built a carrier and four docks but fielded no
armed space unit by minute 75. This exposes a separate problem
with the cost of equipping a carrier.

Player two lost **more** citizens over the full 75 minutes, 76 to
157. At minute 60 it had 161 citizens and 14 soldiers against
93 and 42 in the control. In the next ten minutes it lost 107
citizens. After the initial comparison window, the enemy received
credit for 143 deaths, including 95 to Watchmen and 38 to Pandora II.
This is a real late defense failure to investigate. The different
armies and attack histories prevent attributing the later rout
to the thirteen saved workers.

### Reading the logs

A previous attacker still appeared in the killer field for 38 of
the 422 deletions. `tools/game_log.py --citizen-losses` and the
worker order report now separate verified deletions from combat
credit. A matching owner, timestamp, count, first ID, ordered ID
hash and successful receipt are required. Headline losses include
deletions. No such matches were found in the six human playtest
logs. Incomplete older logs can lack the evidence to decide.
