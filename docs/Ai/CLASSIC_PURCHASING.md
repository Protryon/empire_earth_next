# How Classic decides what to buy

Start with [P.step](../../data/ai/classic_lua/purchasing.lua). It is the
ordered list of spending decisions for one player. Every Classic order
for a unit, structure, repair, gate, wall, technology, promotion, epoch
or improvement, and every cancellation or retirement, lives in this file.
The same policy runs by default on both seats.

[Main](../../data/ai/classic_lua/main.lua) exposes the game hooks.
[Strategy](../../data/ai/classic_lua/strategy.lua) owns the player step,
timers and first-town bootstrap. It updates the shared threat picture,
asks purchasing for a forecast, runs assignments and movement, then calls
`P.step` once. The exceptional opening without a town calls `P.first_town`
and ends the step. See [the operations log and results](CLASSIC_OPERATIONS.md) for the
decision to deploy troops. Movement reports facts through `D.needs(view)` or the
unfilled slots of an active formation. Only strategy imports purchasing.

The [paid queue checks](CLASSIC_LAND_ORDERS.md) count only land
orders when evaluating field strength and home defense. General
military demand still includes ships and aircraft.

## Reading the rules

| Question | Entry point in purchasing.lua |
|---|---|
| Which optional jobs can run now? | `priorities` and `P.eligible` use contact, damage, timers and resources. |
| How many workers? | `P.worker_target` and `P.wanted_citizens_now` |
| Which replacement line? | `P.choose_favorites` rolls each domain at entry and `P.prefer_line` checks the land choice before funding. |
| How many infantry, riders and guns? | `lines`, `P.army_limit` and `P.force_targets` |
| How long would replacing a planned assault take? | [`P.replacement` and the strategy thresholds](CLASSIC_CAMPAIGN_BUDGET.md#which-battles-to-take) |
| How much work should be in training? | `P.pipeline_need` and `P.replenish` |
| Who needs reinforcements? | `P.requests`, `P.reconcile` and `P.emergency` |
| In what order are they trained? | `P.train_units` calls `fund`, `standing` and `start_battery`. |
| Can we afford the order while saving? | `P.can_afford` and `P.reserve_share` |
| What should gatherers work towards? | `P.forecast`, `P.spend_income` and `P.demand` |
| What about construction and upgrades? | `P.food_and_mines`, `P.construct`, `P.walls`, `P.research` and `P.upkeep` |
| Who issues commands? | `issue` and the checked crew path `P.send_crew` |

### Baselines

* On ordinary land starts with demand-based staffing, use jobs on patches,
  farms, hunt and wood plus twelve spare workers. Add boats to both sides
  of the workforce count and respect the personality ceiling. Special
  scenarios retain their staffing rules.
* From Bronze through Industrial, cap the replacement force at a quarter
  of population capacity or 36 plus four per age after Bronze, whichever
  is smaller. Budget six times the income in the last 60 AI steps
  (roughly one game minute) across four batches. A fully funded Bronze force of 36 has 24 infantry, eight riders
  and four guns. Each resource has its own budget. A missing producer
  leaves that allocation available to other classes.
* [An imminent advance](CLASSIC_REPLACEMENT_WAIT.md) can defer a
  replacement when the next era changes that slot and borrowing would
  delay payment. The army must have at least 24 soldiers including paid
  trainees. A threat or home alert overrides the hold. A different
  slot may still spend resources that the advance can spare.
* The replacement rule checks every five game seconds and can start one
  unit when there is spare room. If it buys a unit that was already
  requested, it consumes one matching unpaid order. The older, slower
  personality rule `P.replenish` asks for up to five favourite units per
  30 seconds. Its target is a fraction of worker count, bounded by the
  military share of population capacity. It subtracts unpaid orders and
  trainees, including those for active missions. An existing field army
  can coexist with a full training queue. See the
  [trial counting fielded troops](CLASSIC_OPERATIONS.md#training-experiments).

For a Prehistoric land start, the opening records whether the initial
wood covered the 650 set aside for a dock and boats. With that much
wood, the [Stone policy](CLASSIC_OPENING_STOCK.md) can fill some of
the same replenishment slots with Slingers. It needs Spearmen as
the preferred class, at least four covered and enough in the bank
for one Slinger plus 60 wood. Aim for one Slinger per two Spearmen.
Both counts include units on the map, paid training and unpaid orders.
Dedicated mission requests keep their original class. A rejected
Slinger request leaves room for the original Spearman order.
`stone.support` records how many slots it filled. The training
receipts report actual purchases.

### Construction and opening jobs

When four failed building requests leave later age queues untouched,
`P.construct` resumes there on its next review. A priority site retry
counts against the same limit. See [first siege factories](CLASSIC_FACTORY_QUEUE.md)
for the effect on raid timing.

`P.free_workers` slows hiring when wood is plentiful and no more
than twelve workers are on food. [The local search](CLASSIC_FORAGE_SEARCH.md)
uses the same observation to look for more food if the shortage lasts.
Only purchasing changes how many workers to hire.

### Additional requests

Dispatch assigns free troops first. A slot records one missing unit.
A home alert pauses unpaid offensive slots. Damage from enemy artillery
can trigger an immediate reinforcement at a nearby idle producer.
Count accepted training, including that response, before opening new
orders. Match ordinary pending supply once, then cover defense, missing
siege equipment and the remaining raid slots in that order. A disbanded
column gives up its unpaid requests. Paid trainees remain available.

For example, a floor of 24 with 20 in the field leaves four places.
Two columns missing three and five of that class need eight in total
after free assignments. Two paid trainees leave **six** to buy. A single
payment can cover both a baseline deficiency and a formation slot.

`P.train_units` funds workers, defense, immediate standing replacements,
the first battery, siege, other orders and raid reinforcements. A blocked
purchase yields to later ones. An iron shortage can leave a gun affordable.
An ordinary order shared with a higher-priority role gets that priority
for exactly the matching quantity. For example, if six spearmen are on
order and two guards need spearmen, those two come before the guns.
The other four keep their normal place. An accepted trainee counts first.

Check immediate defense after normal funding. Try relief for a
pending order first. With fewer than eight troops and a stronger
enemy attacking home, from Copper in a land game with job-based
hiring, a full advance reserve and no land unit training, try one
[alternative defender](CLASSIC_CAMPAIGN_BUDGET.md#defenders-during-an-advance)
about every five seconds. Use an idle producer and a trainable land
class with no open order. Prefer later epochs, then higher attack.
Keep food for two citizens. A resource below its reserve after buying
must cover twice the cost from recent deposits and recover a minute
before the projected bottleneck. Forecast at most ten minutes ahead.
A paid alternative occupies a place in the population and is charged
once. Look for `classic_lua relief.alternate` in the log for the
class, army count, estimated deadline in seconds and reserve used.

During a [Copper home alarm](CLASSIC_COPPER_ALARMS.md), a town with a
recovered workforce and a full advance reserve has a wider option.
If outmatched, count field troops and paid land trainees together.
Below 24, try to fill one pending order that recent deposits can
repay by the projected Bronze deadline (`relief.train slow=spare`).
Try an alternative under the stricter repayment rule next. Both
checks run each funding pass. Only below six can an existing order
draw on the bottleneck itself (`slow=breach`). All three paths keep
food for two citizens, require an idle producer and stop after one
successful order. A full training queue still counts toward the limit.

For a [Prehistoric land opening](CLASSIC_COPPER_TIMING.md), reaching
the standing army ratio in Stone keeps the normal timetable for
Copper. An enemy ahead can still accelerate the order. Once ordered,
the full reserve can outlast the first army, so check both the time
of the request and when the town pays for it.

Tower range is checked before ordinary training. Buildings, research and
maintenance use the remaining resources. Scouting, shipping, missile
defense and improvements have explicit positions in `P.step`. Requests
added after a funding pass wait for the next one.

This is an ordered policy. The order matters across categories. Placement,
formation composition, target selection, routes and local combat still
have their own helpers. They supply candidates and execute movement.
Add new spending decisions to purchasing, including their priority,
eligibility, quantity and expiry.

### Construction and garrison crews

A [shared worker assignment](CLASSIC_CREW_ORDERS.md) lasts for one
strategy update. After an accepted order, the same worker can help
finish that foundation but cannot be sent to another site. Choose
a free worker before forming a crew. Check the whole group again
in `P.send_crew` before issuing the command. A partial receipt
protects the proposed group from new work this step without guessing
which members actually left their jobs. Failed orders claim nobody.
Only a complete receipt removes named workers from the previous job.

## State and diagnostics

`issue` reads the live balance after accepted commands. An estimate
cannot debit it. `rm.needs` is a signed demand signal. It increases
when requests arrive and decreases with income or withdrawn orders.
A negative value is possible. The simulator owns paid queues.

The player retains requests and cooldowns over a save. Old unlabelled
army orders are reconciled once, before a slot can disappear. The
per-step needs, budget observations and reasons for deferral are transient.
Epoch changes can put waiting citizens behind the advance. Check how
many actually left the queue before restoring them, including when
the queue also contained a scout or technology.

Search the game log for `classic_lua purchases`. At roughly 30-second
intervals it records the following fields.

* `pending` counts unpaid **units** in ordinary, defense, siege and raid order.
* `paused` counts slots withheld during a home alert.
* Named counters record accepted **commands** since the last sample.
  A crew or a batch can have multiple members. `refused` counts rejections.
* `deferred` explains the current unpaid units. A resource name means
  funds are short. `reserve_gold` and the other `reserve_` entries identify
  the resource protected for the next epoch. `batch` marks an order reduced
  to one unit that still has stock for another. `opening_wood` and
  `opening_materials` protect the opening, `army_cap` enforces the early
  force limit, and `recovery` and `hiring` protect worker replacement.
  Older logs group several reasons as `policy`. `promotion` holds the town queue.
  `producer` includes a failed attempt. `cap` means no population room.
  `epoch` is a future order. `next` was submitted after the funding pass.

For a playtest, choose a single AI seat and a time range. The report
checks that the counts by reason account for every pending unit. The
queue averages include repeated observations of the same wait. Command
totals include the complete interval ending at each selected sample.

```sh
python3 -IB tools/classic_ai/purchasing_report.py game.log --seat 2 --from-ms 3600000
```

## Verification

Run from the repository root with Lua 5.5 and Python 3.

```sh
lua tools/classic_ai/purchasing_tests.lua
lua tools/classic_ai/epoch_request_tests.lua
lua tools/classic_ai/copper_timing_tests.lua
python3 -IB tools/classic_ai/purchasing_tests.py
```

The Lua scenarios use the real request book and training pass. The
source checks flag new command paths outside purchasing. The
[dispatch panel](CLASSIC_DISPATCH.md#reproduce) measures actual games
against a shared opponent. Preserve the per-seat cutoffs and show both
the mean and median of paired differences.

### First four-map screen

The [initial records](results/classic_purchasing_screen.csv) compare
the dispatch release (`prior`) with a2402a92f5 (`authority`) against the
same a45d2e32fc opponent. Seats alternate by seed parity. Seeds 2932
and 2935 use high resources, 2943 and 2939 low. Every match reached
the three-hour limit. No new attacks launched during an alert.

| Candidate minus control | Mean | Median |
|---|---:|---:|
| Own land citizen combat deaths | −6 | −7 |
| Enemy land citizen combat deaths | +107.25 | +94.5 |
| Military exchange in resource cost | +9,938.75 | +9,360 |
| Own deposits | −12,769.25 | −8,435 |
| Deposit advantage | +5,557.75 | +3,547 |
| Workers | −7.5 | −2 |
| Army | +22.25 | +9.5 |
| Raids sent | +8 | +9.5 |
| Buildings lost | −15.75 | −6 |

These four maps also appear in the full panel. They indicate where to
investigate spending and economic losses. They cannot establish a win rate.

### First 16-map release

The [full records](results/classic_purchasing.csv) compare the previous
dispatch release with the central purchaser. Classic sent more raids on
13 maps and improved the military exchange on 11. Both versions won four.
The control lost twice and reached the time limit ten times. Purchasing
lost once and reached the limit eleven times. Only 2936 changed outcome,
from a loss to the limit. Nobody launched a new attack under a home alert.
Orders near retired targets and immediate returns both stayed at zero.
Releases for stalled objectives rose from 30 to 33.

| Measure | Control mean | Purchasing mean | Mean change | Median change |
|---|---:|---:|---:|---:|
| Raids sent | 14.94 | 18.81 | +3.88 | +2.5 |
| Buildings lost | 36.81 | 30.88 | −5.94 | −5.5 |
| Own citizen combat deaths | 71.19 | 63.38 | −7.81 | −1 |
| Enemy citizen combat deaths | 137.69 | 167.38 | +29.69 | +12 |
| Military exchange | 2,561.56 | 4,759.69 | +2,198.13 | +3,175 |
| Own deposits | 130,772.56 | 131,957.56 | +1,185 | −3,849 |
| Net deposit advantage | 18,580.19 | 26,061.5 | +7,481.31 | −2,992.5 |
| Workers | 138.38 | 137.63 | −0.75 | −3 |
| Army | 114.63 | 107.31 | −7.31 | −2 |
| Epoch | 5.44 | 5.94 | +0.5 | 0 |
| Food delivered | 55,597.56 | 54,209.56 | −1,388 | −596 |
| Wood delivered | 32,833.69 | 31,462.13 | −1,371.56 | −844.5 |
| Stone delivered | 7,321.13 | 8,196.75 | +875.63 | +588 |
| Gold delivered | 17,154.25 | 18,623.88 | +1,469.63 | +1,309.5 |
| Iron delivered | 17,865.94 | 19,465.25 | +1,599.31 | +281 |

The mean and median are paired at the last common sample on each map.
Seven maps improved own deposits and seven improved the lead in deposits.
The positive means rely on large gains in some games. On 2946 Classic
lost its workforce in Copper. At the shared cutoff it had 109 fewer
workers and 43,618 fewer deposits than the old AI. Both versions lost.
On 2938 the new AI had 69 more workers and 49,594 more deposits.

Both versions reached Bronze before the shared cutoff on 13 maps.
Purchasing was 2.20 game minutes earlier on average there and 1.59
earlier at the median. Across all 16, the control had reached Bronze
at that cutoff 15 times and purchasing 13. The purchasing runs on
2936 and 2944 reached Bronze after the shared cutoff. By each game's
own end 15 of 16 had reached Bronze in each arm.

The 13 post-Bronze windows contain 2,417 purchasing reports. All had
unpaid requests. The average queue included 28.57 ordinary, 6.30
defense, 0.94 siege and 11.91 raid units. The original broad policy
label covers 65.31% of observed unpaid units. Gold accounts for 18.34%
and iron for 9.38% where the stock itself was insufficient. Break down
savings by resource and distinguish partial fills before relaxing any
rule. These figures weight long queues and long-running maps more.

#### Reproduction

Use the [Game 6 runner](CLASSIC_GAME_6.md#reproduction) and a fresh
disk-backed directory. Run the PGO simulator with
`EE_AI_EXP=deposits,spending`. Export the same Classic modules and
`lib/groups.lua` for a45d2e32fc as the common opponent, 9fcd65dd19
as `dispatch`, and 7066b0eb6e as `purchases`. Use seed 2932 through
2947, changing seat by parity. High resources apply to 2932–2935
and the even seeds from 2940 onward. The other eight use Low.
The three-hour cap is in game time. The four screen seeds are
included in this panel.

The release adds a diagnostic correction in 6543756aeb. The original
`cap` category included orders created too late for this cycle.
Replaying the four screen maps produced the same 50,600 tick records
and identical economy CSVs. A separate game on seed 2932 with both
seats running the new policy reloaded at 2,400.592 and 4,100.539
seconds. All 3,752 and 1,755 remaining ticks matched through 5,600.651
seconds. The 69 Lua checks and 1,766 Python tests also passed.

### Resolving the policy label

On the four screen maps, a second replay separated reserve checks by
resource. The same 50,600 tick records and four economy CSVs matched.
From each player's Bronze time through the shared cutoff, 858 reports
attributed 39.67% of sampled unpaid units to holding gold for the epoch,
20.60% to holding iron and 5.78% to holding food. Basic shortages of gold
and iron accounted for another 15.25% and 8.69%. Just 0.02% were left
by a reduction in batch size with one more unit affordable from stock.

This measures a tradeoff. Most of those requests may already have
sufficient troops on the field. Review which objective a request serves
before spending the reserve.

### Testing the Copper choice

With the current layout the epoch hook lives in `strategy.lua` and
the actual class draw in `purchasing.lua`. Run from the repository
root with a fresh, disk-backed `$arm` directory.

```sh
p=tools/classic_ai/pilots/recovery
python3 -IB "$p/copper_roll.py" data/ai/classic_lua/strategy.lua "$arm/strategy.lua" 3 --focus land
```

A focused experiment writes both modules. With `--focus all` only the
epoch module changes. The scorer reconstructs the overlay from the
opponent's copies. For an older one-file policy, supply its original
`main.lua` or `strategy.lua` instead.

## What a construction start means

A successful return from `start_building` removes the request and
its reserved cost. The old trace counted every removal as a new
foundation. On 48605 player two actually ordered two granaries in
the first 90 minutes. The trace reported 42.

Starting at `554362fa6b`, queued construction prints one of three
messages when a request leaves the queue.

- `build.start` means a builder got an accepted build order.
- `build.resume` assigns a worker to an existing plot through the
  repair command.
- `build.drop` records the reason the request was removed without
  starting work. A request retained for another attempt has no such
  marker.

For all accepted builds, including direct storage orders outside
the queue, count `next.cmd build` with `result=ok` by object row.
It can still stall or be destroyed. Check the finished building
separately. For older logs, treat `build.start` as a queue event
and check the actual command before counting a new building.
[Local bank](../../tools/classic_ai/local_bank.py) now counts
temples from commands. [Worker orders](../../tools/classic_ai/worker_orders.py)
and [territory](../../tools/classic_ai/territory.py) understand the
old and new plot messages.

### Construction audit

On 48605–48608, the 758 old messages represented 630 new builds,
43 assignments to existing plots, 69 drops without a builder and
16 with no plot. Another 74 accepted orders were outside the queue.
Replaying the new trace preserved all 25,059 checks and 30,242
commands. The old 49001–49032 release mirrors, excluding interrupted
49022, had 100 temple messages for 76 orders and 873 granary
messages for 619 orders. The counts for 181 docks and 18 yards
held up. So did the 55 docks and 25 yards in the shoreline check
on 49301–49308. The six human playtests agreed on all 13 temples
and 67 granaries.

For independent verification use the eight `RECEIPTS` starts
49601–49608 in [coverage_check.py](../../tools/classic_ai/coverage_check.py).
Compare mirrors of `6d0514e7b0` and `554362fa6b` both with and
without profiling. Require identical commands and simulation checks
and match each new start or resume to the last accepted command
for that same player and instant, checking the class for new builds.
Check that drops and resumed plots account for the change in totals.

### Fresh construction results

All eight comparisons and all 16 profiled repeats matched.
There were 40,826 simulation checks and 54,064 commands per side
of the mirror comparison. Across the eight ordinary games the
1,064 old starts became 923 new builds, 83 assignments to existing
plots (45 regular and 38 robotic) and 58 drops (45 with no builder
and 13 without a plot). Each new start or resume had the expected
accepted command. Including 84 settlements outside the queue, the
command log showed 1,007 accepted builds on both versions.
Six temple markers had lacked a build command on the old version.
No callback failed. The largest measured step used 892,181
instructions.

Keep the trace correction. The new evidence changes how we should
read historical reports of too many buildings. Check actual orders
and completions before changing the purchasing policy.

## Fixed plots that stop being available

**A queued building can remember a plot for an entire game.**
On 49236 seat two chose a legal settlement at (59,86) after
5,681 ms. At the first attempt at 583,479 ms, `ai.can_place`
returned false. The settlement still had (59,86) after the
refusal. The original order trace shows 963 placement refusals
involving 118 builders, all at x = 59. A refusal reports the
x coordinate only. Two diagnostic replays recovered the first
13 full coordinates and the original 845 checks and 309 commands
through minute 12. A refusal does not send the citizen to work.

The first 11 completed mirrors of the new Space comparison
(49233–49241, 49245 and 49247) showed 33,267 settlement
refusals on nine maps. Separate from that comparison, five of
the 64 archived release mirrors had 6,426 house refusals at
one x coordinate per affected player. Examples include 48013
and 49021. Multiple refusals can come from a single request. Check
both a late start without the spear opening and houses. The
earlier patch checks on a new Town Center or an opening
settlement do not cover every fixed request.

### Check before changing the default

Compare `9ecbe4a1fb` with `3e586b94b2` on the 12 new
`FIXED_SITES` maps in [the coverage runner](../../tools/classic_ai/coverage_check.py).
Use the PGO runtime from the [coverage comparison](CLASSIC_RELEASE_COVERAGE.md),
the previous mirror and the same opponent with only the first
or second seat changed. Match civilizations and upgrades with
`--match-opponent-civ`. Repeat with profiling. Compare checks,
commands, results, script hashes and callback limits. The
first eight maps cover 45 minutes from Space on Planets Earth
and Continental at both resource levels. The others cover an
hour from earlier ages on land and islands. Score them separately.

The primary check is that a fixed order refused with
`cannot_place` leaves the queue and releases its recorded cost
once. Keep the next request eligible in the same pass. A new
request may select a site again. Preserve dynamic searches and
temporary payment failures. Exercise the queue and its ledger
directly in [the Lua tests](../../tools/classic_ai/granary_queue_tests.lua).
For active games verify the receipt, the drop message and the
identical prefix through the first refusal. Compare total placement
refusals, repeated attempts, accepted foundations and early
purchases. Flag any new refusal loop or queue starvation.
The short comparison tests the repair. It cannot establish a
change in win rate.

Before launching the new maps, include the coordinates from
`9ecbe4a1fb` in the drop message. The logic in `da82006933`
is unchanged. Its short development replays reduced placement
refusals from 349 to five and increased new foundations from 59
to 64 across 49236 seat two (22 minutes), 49233 seat two (15)
and both seats of 49237 (16 each). The fifth refusal was a
different request on 49237, with x changing from 56 to 69.

### Results with eight Space starts

**Retire a fixed request on the first placement refusal.** In
eight of 16 seat comparisons the game changed. All eight first
refusals involved settlements. Every one matched the previous
command stream through that receipt, with matching simulation
checks up to the decision. Each recorded the discarded plot. On
50205 the first player later lost a different plot. No player
retried the same rejected class and coordinates. On the eight
quiet seats, all 25,344 checks and 16,412 commands matched.

Compare each player with the same seat in the original mirror at
45 minutes. For a map difference, average the two seat differences.
Totals count both seats. Higher military exchange means the enemy
lost more in replacement costs than the player did.

| Measure | Prior | Release | Mean change | Median change | Up / down / tied maps |
| --- | ---: | ---: | ---: | ---: | ---: |
| Placement refusals | 3,299 | 9 | −205.6 | −199 | 0 / 6 / 2 |
| Accepted new foundations | 744 | 799 | +3.4 | +1 | 6 / 0 / 2 |
| Settlements | 119 | 138 | +1.2 | +0.75 | 5 / 1 / 2 |
| Citizen orders | 1,451 | 1,530 | +4.9 | +0.25 | 4 / 2 / 2 |
| Land workers | 1,391 | 1,471 | +5.0 | +0.75 | 5 / 1 / 2 |
| Citizen combat deaths | 95 | 93 | −0.12 | 0 | 1 / 3 / 4 |
| Income excluding wood | 245,079 | 254,569 | +593 | +12 | 5 / 1 / 2 |
| Building payments | 166,921 | 179,412 | +781 | +231 | 5 / 1 / 2 |
| Soldier payments | 143,245 | 154,860 | +726 | +281 | 4 / 2 / 2 |
| Army | 415 | 513 | +6.1 | 0 | 3 / 3 / 2 |
| Military exchange | 0 | +2,365 | +148 | −74 | 2 / 4 / 2 |

The two-sided sign test on new foundations gives 0.031. Leaving
out any one map leaves a mean gain of 1.6 to 3.9 foundations per
seat. Individual players still lost ground. The first player on
50204 placed eight fewer foundations. The second gained 17 but
lost 21 more civilians to enemy action.

### One slow start

On 50207 the second player gave up a settlement at 83,408 ms.
Six seconds later it placed another one. Across all construction paths
the number of accepted settlements rose from two to seven. The new player ordered 91
citizens against 34, accounting for 57 of the 79 extra orders
in this comparison.

Both first granaries had eight plots. The prior version began
its granary sooner, at (53,46) after 289 seconds, but at minute
20 only one plot was finished. The changed game started at
(59,29) after 488 seconds and finished all eight plots by minute
20. By minute 40 the counts were four and 16. Check the
`EE-GAME fields` line before inferring that low food means bad
placement or too few farmers. Automatic plots make food only
after construction. The later choices can depend
on changed draws.

In a diagnostic replay of the original start, all 845 checks
and 304 commands matched through minute 12. At 368,727 ms the
builder review saw eight unfinished plots. It found 16 workers
for the first. On the next seven it could reach the plots with
every one of the 15 remaining builders, but none passed the
dispatch checks. After sending the first distant builder,
[the route guard](../../data/ai/classic_lua/resource.lua)
limits extra help to an eight-tile walk. Even the smallest
squared distance was 104. There was no local enemy or recent
attack flag on those plots. The same pattern recurred at
491,442 ms. A short first walk deserves a separate test.

### Houses in older starts

Repeat with the current pair of scripts on the affected seat
on 49014 (seat one, 38 minutes), 48013 (seat two, 40) and
49021 (seat one, 66). Use Small Continental, Medium,
Prehistoric and Standard Low for all three. Replay each with
profiling. These are selected tests. They do not add maps to
the Space comparison.

House refusals fell from 74, 76 and 116 to one per game. The
dropped sites were (62,23), (67,78) and (71,82). Both versions
started three houses in total, all before the rejection on
49021. Houses are optional morale purchases. On the first two
maps, after the drop the highest observed balance on an AI log
line was 225 wood, below the usual 300 for considering another
house. The two towns could still order settlements.

Across the three seats, new foundations rose from 69 to 71 and
settlements from 32 to 34. Citizen combat deaths fell from 41
to 29. Soldier spending fell from 8,840 to 7,990 and armies from
50 to 40. The lost spending was all on 49021.

### Earlier starts and decision

The two Prehistoric land maps had identical orders and checks.
On the two Bronze island maps, three players discarded one
refused settlement each. Across the eight seats on these four
maps, placement refusals fell from 1,187 to three. New foundations
rose from 281 to 298. The change came mostly from seat two on
50212 with 20 extra foundations and 129 extra citizen orders.
The first player lost one foundation there. On 50211 the second
player lost two.

Soldier spending fell from 38,115 to 34,528 and the combined
army fell from 325 to 258. Land workers rose from 938 to 1,048
and income excluding wood from 130,062 to 138,310. Each version
lost 45 citizens to enemy action on the map. An occupied site
is a poor way to hold money back for soldiers. Watch the balance
of new workers and army purchases in long island games. The
earlier short Space trials also spent less on soldiers, 2,775
against 1,685, despite ordering more buildings.

**Keep the repair.** In the main 12 maps all 12 fixed placement
refusals logged a drop. None repeated a class and plot. In the
[seat results](results/classic_fixed_sites.csv), `repeat_x`
counts later refusals of the same class at the same x and may
include other plots. Only the new `repeat_plot` check can use
both coordinates. `common_cmds` and `common_ticks` count the
identical prefix. `starts` counts accepted build commands across
all paths. `deaths` excludes off-map removals and losses without
an opposing killer. Compare the unadjusted military exchange in
`raw` with the deposit-adjusted exchange in `relative`.

All 36 ordinary games matched their profiled repeats on 126,732
checks and 86,930 commands. No callback failed. The largest step
used 1,067,526 instructions. Both players had `sees_all` and
`fills_garrison` enabled even with `--cheats none`. This is a
comparison between Classic players under the same game rules.
