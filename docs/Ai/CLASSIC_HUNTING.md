# When the first worker cannot reach food

The [release comparison](CLASSIC_RELEASE_COVERAGE.md) found a complete
opening failure on 49013. The first seat on Low, Carthage against the
December 19 Carthage, failed to deposit any food before losing at
69m43s. Against the previous release the same seat was already in
Bronze at minute 65. The map and initial settings matched. The second
opponent changed the opening.

## Which worker could reach the herd?

The worker queue was tested against the first idle worker for every
animal. After a failed reach test, the next animal was tested against
that same worker. Even a long list of idle workers could leave every
food job unfilled. The normal fallback sent workers to wood. At
30 minutes this town had 10 food and 1,320 wood.

Two meters replayed the first 15 minutes. Each matched all 1,057
simulator tick samples and 631 commands. The player knew about
horses within walking distance of the town at (30,47). The first
three workers were at (34,44) at 184 seconds. The land connectivity
test failed there. The next three were at (35,41), connected to the
town. The first few minutes mattered. The first changed command
assigned citizen 16777223 to horse 7 at 61,419 ms. Citizen 16777218
deposited 15 food at 196,756 ms and 16777223 brought another 15 at
203,403 ms.

Moving workers connected to town to the front **only when no one
was on food** restored 918 food in 25 minutes. The town still had
22 citizens and was in Prehistoric. Testing the route to the actual
animal restored 1,815 food, 33 citizens and a Stone Age town.
Limiting the number of additional checks gave the same 1,760 tick
samples and 561 orders as the unlimited pilot over this window.

## Correction and scope

`7b5f8af8c2` skips a disconnected hunter. It leaves the worker in
place for other tasks. The first reachable worker must still pass
the usual path safety check. An unsafe route ends that attempt.
The remaining demand decreases only after an accepted order. Limit
the extra probes to the existing idle assignment limit of twelve
per pass, one pass near drop sites and one farther away. Keep the
existing ranking of food sites. See the
[queue tests](../../tools/classic_ai/gather_orders_tests.lua).

## Registered check

Before changing the default, use the PGO simulator from the release
comparison for both policies. Extend the corrected 49013 game against
December 19 and check the opening prefix. Use 49017 player two as
another difficult opening against that opponent. That player had food
but lost in Copper. Report both separately as development cases.

On **49101–49124** use Small Continental, two players, Medium,
Prehistoric, Standard High on remainders zero and three modulo four,
Low otherwise. For each seed and seat keep the other player at
`dfc83bc86f` and change just the hunter code. Use
[coverage_check.py](../../tools/classic_ai/coverage_check.py) with
`--candidate-seat` and `--profile`. Check 30 minutes. Require
identical starting states, matching duplicates of the previous
mirror and matching commands and ticks with profiling. Report
script errors, callback peaks, inactive pairs and the first changed
commands. Include the first food delivery, food gathered by minutes
10 and 30, age reached, citizen deaths and the remaining workforce.
Average seat differences before comparing maps.

The correction must restore actual food deliveries on 49013, retain
the route check and avoid a new stalled opening. In particular check
for any player gaining zero food through the first 15 minutes despite
previously gathering some. Investigate later setbacks even if the new
worker delivered. These starts test the job assignment. They cannot
establish an improvement in wins.

## Two development replays

Both reruns used Low resources. Only the tested seat's `econ.lua`
changed in the loaded scripts. The first order difference was a gather
in both games. All earlier ticks and commands matched. The registered
outcomes in the [release comparison](CLASSIC_RELEASE_COVERAGE.md)
stay as played.

| Test seat against December 19 | Food delivered by minute 30 | First Copper census | Result before | Result with the fix |
| --- | ---: | ---: | --- | --- |
| 49013 seat one | 0 to 2,350 | Never to 47m | Lost 69m43s | Won 107m26s |
| 49017 seat two | 1,690 to 1,900 | 72m to 59m30s | Lost 126m29s | Won 177m13s |

On 49013 the first credit came at 196,756 ms. The extended game
matched all 1,760 tick samples and 561 orders from the 25-minute
pilot. On 49017 the first 832 orders matched. After 1,524 identical
tick samples the gather target changed from 202 to 23 at 1,299,592 ms.
The two wins show that recovery was possible. Both maps came from
losses and the later fights used different draws. Do not add these
rematches to the win count.

## Fresh results

Make the correction the default for disconnected workers. It fixed
the empty food queue. There was no new stall. These openings provide
little evidence that average income improves.

All 24 duplicate controls matched. Across 48 seat comparisons,
45 had identical tick and command histories. The other three
matched up to the first changed command. Every tested
seat reached Stone and credited food within 302 seconds under both
policies. These are ordinary deposit credits through the stated
minute. A census after the cutoff can include a later delivery.

| Across 48 tested seats | Previous | Fixed | Mean change per map after averaging seats |
| --- | ---: | ---: | ---: |
| First food, mean seconds | 186.0 | 183.0 | −3.0 |
| Delivered food by minute 10 | 26,228 | 26,401 | +3.6 |
| Delivered food by minute 15 | 60,632 | 60,655 | +0.5 |
| Delivered food by minute 30 | 182,947 | 182,731 | −4.5 |
| Land workers at last census | 2,797 | 2,793 | −0.08 |
| Citizen deaths | 110 | 113 | +0.06 |

The median map change was zero on every measure.

* 49118 seat one started a gather at 20,511 ms. The first delivery
  moved from 267 to 123 seconds. The town reached Stone one census
  earlier. The food lead fell from 173 at minute ten to 23 at minute
  fifteen. In the second half it deposited 231 less food and 45 more
  wood. Both finished with 78 citizens including boats and 18 troops.
  The new town had ten boats instead of nine and 16 buildings instead
  of 13.
* 49107 seat two changed worker 33554544's target from 27 to 538
  at 1,586,242 ms. A walrus killed that hunter 37 seconds later.
  Two further deaths came from enemy spearmen near the iron crew.
  Food fell by eight and land workers by three. The walrus is a
  reason to study dangerous herds. The other two losses happened
  after the games diverged and do not establish that hunting
  caused the raid.
* 49101 seat two assigned a gather at 1,637,429 ms when the first
  old command was to explore. Food and land workers were unchanged.

All 96 regular games and their 96 profiled repeats completed without
a script error. Profiling reproduced every tick and command. Across
both sides the 337,920 strategy calls peaked at 443,740 instructions
and the 1,382,592 micro calls at 40,660. The inputs are listed in
`HUNTS` in the coverage tool. Use separate output directories for
the two candidate seats.
