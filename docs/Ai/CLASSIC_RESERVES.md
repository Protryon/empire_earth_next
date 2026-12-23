# When the last miner leaves

Classic can spend most of its Bronze savings in a single
production pass. One seat on 494 needed only 14 gold and 99 iron.
An automatic recall emptied both iron mines. The AI paid for
52 units in the same update. The next assignment to either
iron mine came 58.482 seconds later.

[The production rule](../../data/ai/classic_lua/units.lua) normally
reserves the full cost once the AI has decided to advance.
If any required resource is short and has no gatherer, the
`claim_needed` personality setting lets it use the savings for
other purchases. Losing the crew for even one update can have
a lasting effect. Orders in the queue are already paid for.
Changing [soldier purchases alone](CLASSIC_RETREATS.md#where-the-bronze-savings-went)
can leave the money available to a Temple or fleet instead.

## Reading the decisions

The [home guard experiment on 496](CLASSIC_GUARD.md#four-more-maps)
showed a large purchase right after a retreat. We searched other
games for training orders that used at least 100 gold or iron
combined in an update, below the price of the pending age and
within 20 seconds of a retreat. This selects unusual events. It
cannot measure their frequency in random games. We checked
seven such positions with the current AI in both seats. An eighth
replayed the guard split on 496 for diagnosis. All began from
Prehistoric with Low resources, random civilizations and no cheats.

[The observer](../../tools/classic_ai/pilots/recovery/watchcash.patch)
compares assigned gold and iron workers before and after a
militia retreat or the subsequent automatic danger check. It also
records the first check in each step that lets a purchase other
than a citizen use the savings. The [order table](results/classic_savings_orders.csv)
links the first such check for the same resource within 20 seconds.
The trace leaves 9,591 resumed communication ticks unchanged,
including the split game. The sources contain 55,652 ticks.

| Map, seat | Pulled from | Last crew | Unlocked after | Training orders | First assignment | First delivery |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 478, 1 | Iron | 6 | 0.114 s | 28 | 197.1 s | 362.5 s |
| 480, 2 | Iron | 6 | 0.171 s | 12 | 199.2 s | 410.9 s |
| 480, 2 | Gold | 1 | 0 s | 1 | 302.7 s | — |
| 483, 2 | Iron | 14 | 0 s | 17 | 84.8 s | 274.7 s |
| 490, 2 | Gold | 1 | 0 s | 41 | 125.2 s | 284.8 s |
| 490, 2 | Iron | 1 | — | 0 | 80.4 s | 198.4 s |
| 491, 1 | Iron | 1 | 0.399 s | 15 | 269.2 s | 425.8 s |
| 494, 2 | Iron | 12 | 0 s | 52 | 58.5 s | 213.1 s |
| 497, 1 | Gold | 6 | 0.684 s | 6 | — | — |
| 496, 2 with split | Iron | 1 | 0.228 s | 14 | 13.6 s | 195.0 s |
| 496, 2 with split | Gold | 1 | — | 0 | — | — |
| 496, 2 with split | Iron | 4 | 0.741 s | 44 | — | 20.9 s |

Times start at the withdrawal. The [reader](../../tools/classic_ai/pilots/recovery/savings.py)
counts accepted training commands at the time of the release
and after that message, including citizens. The number describes
the batch. Some units may have been affordable anyway. Another
resource can release the same reserve. A dash means no matching
event was observed. Mine IDs come from preceding `supply.mines`
reports, which can omit sites. A credited load can come from
cargo already in transit. Each new empty crew of the same metal
ends observation of the previous one.

In ten of twelve cases the first recorded release for that metal
came in less than a second and the reserve share had been 100%.
At the first withdrawal on 496, site 239 stopped working. Classic
sent the next crew to 247 at 79:26.741. It did not need to recover
the original site. A later withdrawal took the last gold worker,
but the AI already had enough gold. When four iron workers
withdrew 23 seconds later, the AI still needed 127 iron.

An empty mine can also have a different cause. Earlier on 497
the AI had six workers on gold mine 192 at `(52,63)`. At 73:37.388
it moved a miner to a tree. A ship hit at `(91,66)` preceded an
automatic recall of 20 at 73:43.544. At 73:47.648 Classic moved
another gold miner to wood with a target crew of zero. At
73:52.778 it counted zero gold workers and released the reserve.
No observed recall took the *last* miner in this episode. The
naval warning was 39 tiles from the mine. This is separate from
the later withdrawal of six in the table.

## Delaying the purchase

The [two policies](results/classic_reserves.csv) start in Copper, only
during a pending advance on land outside Deathmatch. Start a
timer for the affected metal if the withdrawal took the last
miner. Further hits with an empty crew do not restart it. If
that resource is missing during the wait, keep the full reserve
for ordinary purchases. Citizens still have the old exemption.
Other purchases can still use surplus stock, and an uncovered
shortage of a different resource can still release the reserve.

* `cashpause` waits up to 20 seconds, about two job assignment cycles.
* `cashminute` waits up to 60 seconds, enough for a 30-second
  warning to expire and several more assignment cycles.

The 24 replays, including the observer and the split position,
covered 28,402 ticks. The table compares only the seven regular
positions at the last common sample. Losses include abandoned
foundations. A negative loss count means fewer deaths or removals.
The last two columns are differences between sides using the same
[production and replacement costs](CLASSIC_SUPPLY_TESTS.md#compare-the-right-rows)
as the other playtest comparisons.

| Delay | Land lost | Boats lost | Soldiers lost | Buildings lost | Land workers left | Food | Gathered | Military exchange | Net advantage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 20 seconds | +24 | +4 | −25 | +28 | −29 | −2,052 | −3,666 | +3,460 | −4,003 |
| 60 seconds | +70 | +6 | −15 | +40 | −56 | −1,081 | −4,214 | −595 | −12,098 |

**Reject both blanket delays.** The longer one cost 29 more
land workers on 478 and 18 more on 490. The shorter one lost
fewer soldiers overall, but had only one position with fewer
land deaths. On 497 both rules kept the original citizen orders.
The 20-second version simply shifted the other purchases to
85:44.822 and spent the same 260 gold and 215 iron on them.

Separately, the split on 496 ended at the 110-minute cap with
no land workers. A 20-second wait lost at 104:45.506. A minute
lost at 109:57.581. Their scores use the control through 104:30
and 109:30 respectively. Neither is evidence for changing the
current army's departure rule.

## A town close to Bronze

At 73:10.199 on 494 a danger check recalled 24 workers, including
the twelve on iron. Classic held 3,553 food, 1,306 gold and 1,221
iron. It spent 2,180 food, 1,130 gold and 1,200 iron on 17
Spearmen, 23 Macemen, eight Horsemen, two Priests and two
Prophets. Waiting 20 seconds moved all 52 orders to 73:30.719.

With the longer delay, Classic sent miners back to 285 at
74:08.681. It paid for Bronze and reached it at 78:28.829.
The unchanged game reached Bronze at 97:57.101, **19:28.272
later**. That control time comes from the 110-minute run.
All 6,123 ticks of the shorter source matched its opening.

| Second seat at 87 minutes | Control | 20 seconds | 60 seconds |
| --- | ---: | ---: | ---: |
| Land workers | 187 | 185 | 202 |
| Soldiers | 50 | 52 | 55 |
| Army strength | 66,378 | 62,346 | 203,643 |
| Land lost | 5 | 9 | 4 |
| Soldiers lost | 55 | 53 | 20 |
| Gathered | 15,079 | 14,620 | 16,615 |
| Net advantage | +4,399 | +3,219 | +5,502 |

Losses and production cover the replay window.
The 35 fewer soldier losses came with a decrease of 230 in
military exchange. The troop count and army strength also tell
different stories about the effect of advancing.

## Could one delivery from each worker cover the gap?

This [narrower check](../../tools/classic_ai/pilots/recovery/oneload.patch)
asks if the stock plus one more load from each assigned worker
would cover the entire price. Use 15 per worker as a simple
estimate. For a missing metal, use the size of the departing
crew for up to a minute. Count only workers on that resource.
No worker can fill two shortages. This deliberately ignores
travel time, partial loads and drop bonuses. It bounds the gap
worth waiting for. It does not predict when a deposit will arrive.

On 494 twelve workers had left iron, a nominal 180 against the
99 still needed. The 27 remaining gold workers could plausibly
cover 14. On 478 the iron crew of six left with 754 iron still
needed. At the earlier crisis on 496 the single iron worker left
a gap of 589. Neither qualified.

[All eight comparisons](results/classic_oneload.csv) covered 9,591 ticks.
On 494 every tick matched the 60-second delay. On the other seven
every tick matched the unchanged game, including the original
guard split on 496. This explains the improvement on the map that
inspired the rule. It cannot show how often the rule will work
elsewhere. [Replay commands and boundary tests](CLASSIC_SUPPLY_TESTS.md#tracking-the-cost-of-losing-a-mine-crew)
cover the assigned crew counts, both metals, advances, exclusions
and expiry.

## Did the faster advance last?

The [extended comparison](results/classic_late_games.csv) on 494 used
the minute delay from Prehistoric, in the second seat, alongside
an unchanged game. The control reproduced all 7,737 ticks through
110 minutes. The trial repeated all 1,052 ticks of the earlier
checkpoint replay. Only one withdrawal started a delay.
Both games ran to the 150-minute limit. Neither side had won.

| Second seat at 150 minutes | Control | Minute delay |
| --- | ---: | ---: |
| Land workers lost | 77 | 65 |
| Fishing boats lost | 43 | 29 |
| Soldiers lost | 199 | 202 |
| Buildings lost | 55 | 36 |
| Land workers left | 241 | 242 |
| Gatherers active | 171 | 41 |
| Soldiers left | 22 | 19 |
| Army strength | 29,905 | 67,334 |
| Resources gathered | 155,577 | 146,649 |
| Opponent gathered | 120,235 | 114,244 |
| Military exchange | +1,900 | −4,125 |
| Net advantage | +33,942 | +27,130 |

Each town reached the Dark Age. The opponent reached the Middle
Ages against the control and the Renaissance against the trial.
In the last five minutes, the trial collected 5,271 resources
and the control collected 7,191. Only three land workers in the
trial died in combat during that interval, compared with five.
Automatic danger checks took workers off jobs 243 times in the
trial and 62 times in the control. Militia withdrawals counted
another 293 versus 121. These counts include repeated selections.
The last danger check selected one worker at 150:00.017.

At 149:58.991 the trial called back 42 of 183 nearby workers in
response to four raiders, with one soldier nearby. It had 28,593
food and 38,130 wood. The earlier Bronze advance did not prevent
another attack from interrupting work. The experiment changed
both sides' later decisions. It cannot attribute the full
production deficit to any one withdrawal.
[Repeat both long games](CLASSIC_SUPPLY_TESTS.md#following-the-two-longer-games).

## Six more positions

We looked for older logs with spending spikes near the Bronze
price and reran those starts with the updated AI. The [six
positions](results/classic_nearbank.csv) include a later window on 478.
The earlier AI's timing sometimes disappeared. For example, the
second seat on 445 had already reached Bronze at the start of
the new test. Across 46,704 source ticks, all 6,421 resumed
ticks matched. Both the logging replay and the single delivery
check matched every tick on every save.

There was [one more withdrawal](results/classic_near_orders.csv) that
emptied a mine crew. At 106:22.178 on 478 a danger warning
pulled the last iron worker. Classic had 1,316 of the 1,320 iron
it needed, but only 710 of 1,320 gold. Even at 15 each the 17
gold workers could account for only 255 of the missing 610.
All 46 training orders went through. Classic assigned another
iron worker 97.470 seconds later. The next iron delivery took
269.781 seconds from the withdrawal.

**Keep the current spending rule.** Of the 14 windows only 494
changed under the narrow test. It was the case used to design
the check and the advantage there weakened by the later cutoff.
The distinction worth recording in another human game is between
losing the last assignment, releasing the reserve and actually
paying for a purchase. Each can happen without the next.

## Reading a human playtest

Use a log made with `d34fc015af` or later. Replace `2` with the
computer's player number.

```bash
python3 -I tools/classic_ai/pilots/recovery/savings.py ~/game.log --player 2
```

* `reserve.empty` gives the assigned gold and iron crews before and
  after a militia, tower or danger-zone withdrawal in Copper.
  `pending=1` means the AI is trying to advance. One withdrawal can
  empty two crews. A worker who dies or changes jobs without a
  withdrawal can also leave a mine vacant. Check the
  [transfer reader](CLASSIC_SUPPLY.md#which-miners-switched-to-wood)
  separately.
* `reserve.release` marks the first check that would spend any of
  the full Bronze reserve in that step for something other than a
  citizen. `kind` and `need` give the unstaffed metal and its
  shortfall. `draw` is the first resource in the purchase that
  would put the stock below the reserve. `class` and `n` describe
  the request. The AI can do an affordability check without issuing
  the order. A release without an earlier withdrawal is still in
  the log.
* The [reader](../../tools/classic_ai/pilots/recovery/savings.py)
  starts from a withdrawal and links at most one release of the
  same metal in the next 20 seconds. `orders` counts accepted
  training commands after that check in the same millisecond.
  `net_*` measures the stock decrease from that check through
  the last of those receipts. It includes any intervening activity.
  A blank amount means no measurement. It is possible for the
  original request to be refused and a different purchase to
  succeed.
* `gather_ms` identifies the next accepted job on a known mine
  of that metal. `deposit_ms` usually stays blank in ordinary
  play. It requires the optional deposit trace.

In [15 replay windows](results/classic_reserve_trace.csv), 13 crews went
to zero, nine in militia retreats and four in automatic recalls.
Eleven had a matching release. The first check was for a Prophet
five times, a Priest twice, an Emissary once and a Spearman three
times. The 276 accepted orders across those updates drew down
9,980 food, 2,631 wood, 6,726 gold and 6,400 iron. The windows
were selected for investigation. They include a guard experiment
on 496 and two different portions of 478. The examples show
how the behavior works. Typical costs across random games remain unknown.

On 494 the first check asked for **two Priests**. The AI was
short **99 iron**, but the order would draw on **gold**. In a
fresh 75-minute run without the benchmark switches the regular
log still showed all 52 orders and the same 2,180 food, 1,130
gold and 1,200 iron spent. There was no delivery trace.
[Verification steps](CLASSIC_SUPPLY_TESTS.md#checking-the-playtest-reserve-trace)
cover both kinds of logs.

The trace reuses the ordered transfer of workers to the idle
list for militia, tower and danger-zone recalls. The receipt and
the reason for a move remain adjacent. Logging added 142 lines
in the 15 replays. The new check stores no extra state in a save.

| Comparison | Matching ticks | Matching existing game and AI events |
| --- | ---: | ---: |
| 15 checkpoint replays | 17,310 | 184,465 |
| 494 from Prehistoric, 150 minutes | 10,544 | 85,011 |
| 496 from Prehistoric, until defeat | 9,305 | 65,117 |
| 494 from Prehistoric, ordinary log to 75 minutes | 5,281 | 13,383 |

All matched. Exclude only profiling and the new trace lines
from event comparison. The two full games use the ordinary army
in both seats. On 496 it had no qualifying withdrawal in Copper.
The split guard on that map is a separate diagnostic.

## Did the Temple displace an immediate defender?

The [earlier Temple experiments](CLASSIC_RETREATS.md#where-the-bronze-savings-went)
showed that another building can spend the savings. This time
we checked whether a later request for an armed land soldier
had an idle producer. We required a short, unstaffed metal and
a full reserve while trying to advance from Copper. We excluded
Deathmatch, islands and planets. When a Temple could use that
reserve and the soldier could be bought, `soldierfirst` left
that Temple request for the next production pass. It added no
orders and kept no extra timer. The rule can apply again.

The [first eight positions](../../tools/classic_ai/pilots/recovery/priority.txt)
had an earlier Temple check following a withdrawal. We added
490 where Spearmen were checked first, 372 where production
drew on the reserve without an observed withdrawal, and a High
game on the playtest map. One of the original eight uses a
different home guard. A window can start with a mine already
empty. On 497 the first change came before the withdrawal that
led us to select the save.

Of the [11 paired replays](results/classic_priority.csv), 490 and High
never met the conditions. **In all nine changes the first
eligible soldier type received exactly the same number of
orders in that update.** The [accepted orders](results/classic_priority_orders.csv)
include requests to other buildings. They count units entering
a queue, even if they never finished training.

* On 494 the town still bought 17 Spearmen, 23 Macemen and eight
  Horsemen. It deferred two Priests and two Prophets.
* On 491 both sides of the comparison ordered just one of the 53
  requested Spearmen. The trial ordered 25 more Bowmen and two
  more Samsons as well as an extra ship. It lost 14 fewer land
  workers but 15 more soldiers. Food collection fell by 425.
* On 483 the town still bought seven Spearmen. It lost three
  fewer land workers and 22 more boats. Food collection fell
  by 748.

Across the ten regular windows the trial lost 11 fewer land
workers, 13 more boats, 26 fewer soldiers and five fewer buildings.
Collection fell by 364 including 1,217 less food. Military exchange
rose by 1,045 and net advantage by 1,654. The entire reduction
in land deaths depended on 491. On 496 with the split guard the
trial lost at 109:49.886. Its control had no land workers left at
the 110-minute limit. The paired sample for that trial is 109:30.

**Keep the current Temple purchase policy.** The proposed
priority did not help the specific soldier order it was meant
to protect. The [replay procedure](CLASSIC_SUPPLY_TESTS.md#temple-requests-ahead-of-a-soldier)
also checks which producer was available.
