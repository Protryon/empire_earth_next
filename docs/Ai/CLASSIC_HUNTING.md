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
