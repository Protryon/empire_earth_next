# Keeping a well-fed town's hunters near home

## When to change jobs

A new hunt can take a citizen up to 45 tiles from home. An animal
can wander or flee, taking a hunting party past a tower. In the
normal spear economy from Copper, limit **new** hunts to the 16-tile
core when both conditions hold.

* At least twelve completed fields have a gatherer assigned. This
  matches the maximum number of hunting slots. Count fields, not
  workers on the same plot.
* Food in store covers all three tiers of the purchasing plan,
  including the full lowest tier.

[Resource selection](../../data/ai/classic_lua/resource.lua) and
[worker demand](../../data/ai/classic_lua/econ.lua) use the same rule.
Leave existing orders alone. Reopen longer hunts at the next assessment
if fields or stock fall short. The rule excludes automatic fields,
deathmatch, Prehistoric and Stone. The `hunt.local` message records
changes and both food amounts. The [herd tests](../../tools/classic_ai/herd_tests.lua)
exercise the boundary.

## Selected cases

In the earlier conversion study, both seats on 56018 sent hunters
past towers long after their farms were running. Repeat both of those
games plus 56004 seat 1 and 56024 seat 2 with `8aafade99e` against
the same opponent. The two other games were unchanged. Across all
four pairs, hunters killed by towers fell from 185 to 7 and all
deaths classified as hunting fell from 294 to 36. Land citizen deaths
fell by 107. Other jobs absorbed much of the difference.

Food deposits fell 0.23% and resource use fell 2.55% at equal time.
Armies grew by 60 and one in the two changed seats. One win became
unfinished. A single selected map does not establish a general gain.

## Test registered before 56601–56624

Compare `61ec924398` against `720cc39785` on 24 new maps. Start in
Prehistoric. Play both seats and a reference mirror to minute 300
or game end. Keep the same tower conversion and mine placement
rules in every game.

1. Check when the restriction is active, what changed first, how
   often it reopens and whether it prevents long assignments. Compare
   completed and staffed fields, food stocks and deliveries, workers
   and new orders at five, ten and twenty minutes after the change.
2. At the common end count hunting losses, tower losses, all other
   jobs and all land citizens killed. Check for losses displaced to
   other work and for food shortages or stalled armies. Show the
   most affected maps separately.
3. Average the two seat differences for each map. Keep unchanged
   cases and report means, medians and sensitivity to removing
   either extreme. Check spending, metal, army, raw military exchange
   and exchange adjusted for production after stored wood. Show game
   outcomes through minutes 150, 210 and 300.

## What changed in the 24 new maps

Keep the rule for the smaller number of unnecessary job changes. There
is little evidence for a general improvement in hunting safety. **Both
versions lost 137 hunters.** The early tower result on 56018 did not
repeat here.

Across 48 seats, 44 entered the well-fed state at least once, first at
a median 85.2 minutes. The 144 entries and 115 reversals include cases
where the food plan grew again. Only eight seats on five maps changed
a command. All eight had the rule active at the first change.

### What the workers actually did

Replay those eight pairs through 20 minutes after the first changed
order. Add traces at the decision to stop a worker as surplus or send
one to an animal. Match 117,950 tick records, 186,180 command receipts
and 6,728 samples to the original runs across both sides of the test.
Use the existing [job history reader](../../tools/classic_ai/pilots/recovery/job_reassignments.py)
for repeated orders.

| First 20 minutes after the change, summed over eight seats | Reference | Local hunts |
| --- | ---: | ---: |
| New trips to animals outside the core | 4 | 0 |
| Woodcutters stopped as surplus on the first tick | 21 | 3 |
| Woodcutters stopped as surplus over 20 minutes | 1,608 | 562 |
| Stop and resume the same gathering target | 1,050 | 258 |
| Same target within 12 seconds without a deposit | 931 | 177 |
| Fourth or later such repeat in a row | 425 | 19 |

All four distant trips came from 56602 seat 1. In the other seven
seats, the economic effect started with a change to demand. Removing
faraway food jobs reduced the number of workers pulled off wood.
A repeated order counts each time it happens to the same worker.

| Minutes from change | Food delivered | Food in store | Staffed fields | Workers | Army |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 5 | +13 | −74 | −0.1 | −0.25 | +3.8 |
| 10 | +28 | −636 | −0.6 | +1 | +3.1 |
| 20 | −450 | +561 | −0.6 | −0.75 | +2.6 |
| 30 | −736 | +754 | −0.4 | −4.88 | −4.8 |

Means over the eight changed seats. Subtract fishing boats from the
citizen count for land workers throughout. At 30 minutes the median
differences were −804 delivered, −58 in store, zero staffed fields, +4 workers
and −5 troops. The food and army costs warrant attention.

### A town fell with food still in store

On 56609 seat 1, both towns had 188 workers, seven boats, 58 troops, 75 staffed
fields and 6,490 food when orders first differed at 110.05 minutes.
The old orders stopped three woodcutters. Neither town sent anyone on
a new hunt over the next 20 minutes. After five minutes the new side
had three more workers and six more troops.

Thirty minutes after the change the reference had 120 workers, 46
troops, 45 staffed fields and 9,727 food. The new side had 53 workers,
two troops, ten staffed fields and **11,349 food**. Enemy attacks
destroyed 19 versus 59 completed farms, four versus twelve granaries
and zero versus nine towers. Citizen combat losses rose from 89 to 136,
including six versus 45 idle workers. Deaths while farming were 38
versus 37. In the new game, arquebusiers and musketeers killed 85
workers and trebuchets and basilisks killed 34. The town lost the
ability to defend and work its fields. This comparison cannot establish
which earlier decision caused the military collapse.

### Both seats at the common finish

Use the last common sample in each seat and average the two seat
differences per map. The median map change was zero in every row.

| Per seat | Mean change | Maps higher / lower | Mean after dropping highest map |
| --- | ---: | ---: | ---: |
| Workers | +3.4 | 3 / 2 | +0.9 |
| Army | +1.5 | 3 / 2 | −0.2 |
| Citizen combat deaths on land | −12.6 | 1 / 4 | −15.7 |
| Iron and gold delivered | +532 | 4 / 1 | +171 |
| Food delivered | +953 | 2 / 3 | +76 |
| Deposits less stock growth | +1,202 | 4 / 1 | +476 |
| Military exchange | +728 | 4 / 1 | +215 |
| Exchange adjusted for resource use | +1,007 | 3 / 2 | +337 |

Dropping the map with the largest reduction in deaths still gives
6.2 fewer deaths per seat. The two largest reversals were 56602
seat 2 and 56608 seat 1, with 357 and 308 fewer deaths respectively.
Those two account for more than the whole reduction from 8,792 to
8,187. Losses to towers across all jobs fell from 97 to 72. Deaths
on wood fell from 1,808 to 1,716, farming from 1,256 to 1,206 and
stone from 511 to 489.

Wins, losses and unfinished games were 5/6/37 at minute 150, 17/16/15
at 210 and 21/19/8 at 300. Against 21/21/6 in the reference mirrors,
two losses became unfinished on the same seats with large reductions
in deaths. No extra wins. Treat this as a narrow worker management
decision.

### Evidence

* [Switches](results/classic_pace_local_hunts_switches.csv),
  [first different commands](results/classic_pace_local_hunts_orders.csv),
  [observer verification](results/classic_pace_local_hunts_verification.csv),
  [trips and surplus stops](results/classic_pace_local_hunts_trips.csv),
  [destinations](results/classic_pace_local_hunts_destinations.csv)
  and [repeated orders](results/classic_pace_local_hunts_repeats.csv).
* [Economy](results/classic_pace_local_hunts_economy.csv),
  [30-minute losses](results/classic_pace_local_hunts_damage.csv),
  [attackers, tasks and buildings](results/classic_pace_local_hunts_attackers.csv)
  and [jobs at common finish](results/classic_pace_local_hunts_jobs.csv).
* [Games](results/classic_pace_local_hunts_games.csv),
  [matched seats](results/classic_pace_local_hunts_effects.csv),
  [outcomes](results/classic_pace_local_hunts_outcomes.csv)
  and [map statistics](results/classic_pace_local_hunts_summary.csv).

### Recheck on the shipping policy

Repeat the first seat of 56602, 56608 and 56609 through minute 145.
Use the same pinned engine and data as the panel with the scripts
from `217362a01e` and `b648213685`. They match the gameplay code at
`e9e7a40b6a` and `5c1e11a228`, respectively. No command changed on the
first two maps. The first change on 56609 came at 113.12 minutes.
That town again lost more workers. At the last common sample it had
20,038 food. In a separate check add `aa86984b01` to let defenders
target visible siege firing at workers beyond the town search radius.

| 56609 seat 1 at minute 145 | Land workers | Fishing boats | Army | Land citizen combat deaths | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: |
| Reference | 204 | 18 | 57 | 58 | −5,120 |
| Local hunts | 161 | 2 | 62 | 106 | −4,695 |
| Local hunts plus artillery response | 182 | 2 | 30 | 83 | −6,710 |

After the first new artillery order, 47 worker deaths became 24.
The army suffered in this replay. Keep that experiment separate.
The two losses at sea and on land need distinct follow-up.
These are [selected replays](results/classic_pace_local_hunts_replays.csv)
and [response windows](results/classic_pace_local_hunts_response.csv).
They do not add three new independent maps to the study above.
