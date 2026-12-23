# Why an affordable Granary waited twenty minutes

In a Classic rematch on the third playtest map, one Granary
request waited **20:26.070**. With one fresh turn at the site
search it waited **4.104 seconds**. We can reproduce the delay
from the same save. The player's [original game](CLASSIC_GAME_3.md)
has evidence of [unsafe plots](CLASSIC_GAME_3.md#which-farms-were-unsafe)
but lacks a trace of these searches.

## Three searches, two chances to run

At 83:06.305 player two had 18 food and 1,364 wood. It queued a
Granary. At its first attempt a second later it had 107
available workers and 1,379 wood. The Granary cost 106 wood.
It took until 103:32.375 to start it on the existing build order.

The [build queue](../../data/ai/classic_lua/build.lua) tries up to
four requests per update. Older requests can spend the entire
limit of 16 [site searches](../../data/ai/classic_lua/resource.lua)
in that step. The Granary first asks for space around the site in
two rings, here at distances 4–13 and 14–21. If it finds fewer
than four plots, it can search the full area using just the
footprints of the Granary and its farms. All three searches
require safe sites.

In the 72:00 save we traced the 144 attempts between that order
and the end of the replay at 90:30.

| Searches the engine actually ran | Attempts |
| --- | ---: |
| None | 102 |
| Both rings with the extra border | 42 |
| Included the last search without the border | 0 |

A request that ran out of searches went to the back of its
queue. Each update ran out in the same order. A safe four-plot
site at (61,26) was available the next time the budget reset.

## Comparing retries

The [replay results](results/classic_granary_replays.csv) include an
observer (`watchgranary`) with the original behavior. It matched
all 1,298 simulation ticks after loading. Four variants started
the same four-plot Granary at 83:10.409. Their simulation ticks
matched one another through 90:30.

* `nextgranary` put the next queued Granary ahead of older
  requests after exhausting the site budget.
* `compactgranary` tried only the exact footprints next time.
  This could miss a better site or keep waiting on a turn with
  no budget left.
* `firstgranary` remembered the queue that was interrupted and
  left priority with the first Space Dock.
* `turngranary` keeps those priorities. It also leaves the
  food-based delay alone and avoids searching twice for the
  same Granary in one update. A full search can still expand
  the claim and regular requests still get up to four attempts
  in total. This is the [default](../../data/ai/classic_lua/build.lua).

The limit is still 16 searches per step. A new tower warning or
a better available site can change the answer on the second
attempt. The AI pays for the Granary once. It still has to be
able to afford it then.

### What the new site produced

The first food arrived at 84:15.389. The new Granary received
seven loads worth 105 food through 90:30, and 77 loads from eight
workers worth 1,155 food through minute 120. A deposit identifies
a drop site. A nearby farm can also supply a different Granary.

| Same High map, seat two | Before | Retry |
| --- | ---: | ---: |
| Staffed fields at 90 minutes | 9 | 15 |
| Staffed fields at the last check before 120 minutes | 7 | 13 |
| Mean staffed fields in 70 reports after the order | 6.04 | 11.00 |
| Food delivered in 120 minutes | 17,757 | 19,547 |
| Wood delivered | 21,211 | 19,200 |
| All deliveries | 52,618 | 51,857 |
| Land workers lost / left | 94 / 85 | 102 / 96 |
| Active gatherers including boats | 58 | 82 |
| Military lost / left | 167 / 2 | 155 / 2 |
| Buildings lost | 41 | 65 |
| Military exchange | −530 | +805 |
| Net advantage from deliveries | −61,392 | −60,324 |

The control eventually found a five-plot site at (59,20). It
received 945 food. The retry also used this site later with four
plots. Four of its seven new sites received no loads by minute
120. Two of those had less than three minutes to operate.
Both armies collapsed. Food production improved while total
deliveries fell by 761. We checked the extra deaths separately.

### Where the extra workers died

In the last seven minutes of the short replay, the control
lost four land workers and the retry lost twelve. Nine of the
twelve were killed 37–39 tiles from town with zero nearby
friendly soldiers. None died at the new Granary.

The [order trace](../../tools/classic_ai/worker_orders.py) found
five repairs and four militia withdrawals immediately before
contact. Looking behind the withdrawals exposed four more
repairs. The jobs came in two groups at 84:02.735 and 87:45.377.
Ten state dumps from 81:40 through 89:45 showed **one HP at
all six targets**. The new Granary already had 3,000 HP before
the first group left.

| Target | ID | Tile | Workers killed in those groups |
| --- | ---: | ---: | ---: |
| Settlement | 33554844 | 46,51 | 1 |
| Earlier Granary | 33555134 | 43,45 | 1 |
| Bronze Guard Tower | 33555398 | 44,52 | 2 |
| University | 33555415 | 42,49 | 2 |
| Hospital | 33555416 | 41,52 | 1 |
| University | 33555425 | 39,49 | 2 |

Two workers assigned to the universities started at (52,24)
and (59,25). Before the withdrawals they were already at
(56,59) and (60,58), well beyond the target latitude. The
orders and positions explain how workers reached a distant
fight. They do not establish what route each worker intended
to take. We changed only the extra repair assignments in a
[separate test](#controlling-for-earlier-decisions).

## Sixteen Low maps

The [position rows](results/classic_granary_final.csv) include the High
game as a separate last pair. The following figures cover only
504–519. Each test changes `build.lua` for one seat, starting
from Prehistoric with the [corrected threat scan](CLASSIC_LIVE_THREATS.md)
on both sides. We checked 325,263 ticks in 32 runs. On 11 maps
every simulation tick and non-profile decision matched. On
the other five the first different event in the trial was
`granary.site` for the same queued request, before the first
different simulation tick.

| First changed request | Wait before → after | Plots | Food received at that Granary | All food, change | All deliveries, change |
| --- | ---: | ---: | ---: | ---: | ---: |
| 506 p1 | 7:04.764 → 6.156 s | 3 → 5 | 120 → 405 | +801 | +2,072 |
| 509 p2 | 1:12.846 → 5.130 s | 4 → 4 | 1,215 → 1,590 | +4,052 | +927 |
| 511 p2 | 1:55.938 → 5.130 s | 5 → 4 | 600 → 675 | +2,584 | +6,034 |
| 514 p1 | 21:24.552 → 4.104 s | 8 → 5 | 1,740 → 3,015 | +20,836 | +11,046 |
| 518 p1 | 33.858 s → 3.078 s | 7 → 4 | 1,200 → 705 | −462 | +978 |

The [request history](results/classic_granary_sites.csv) counts each
foundation separately. There were 191 orders and 189 foundations
before the retry, 208 orders and 208 foundations after. Three
rebuilds in the control and two in the trial reused coordinates.
The [standard site score](CLASSIC_LOCAL_DUEL.md) counts a
coordinate only once. First plantings at these sites rose from
1,134 to 1,203. Sites with at most three plots rose from four
to 13. The retry keeps the old safety checks and preferences
but can start a small site before a better one becomes available.
Seed 518 is a real cost of taking the earlier offer.

| Updated seat across 16 comparisons | Before | Retry |
| --- | ---: | ---: |
| Wins / losses / time limits | 0 / 1 / 15 | 1 / 1 / 14 |
| Reached Copper / Bronze / Dark / Middle | 15 / 14 / 13 / 10 | 15 / 14 / 13 / 9 |
| Land workers lost / left | 1,950 / 3,185 | 1,826 / 3,251 |
| Land workers killed within 12 tiles of town | 358 | 367 |
| Land workers killed at 25 tiles or farther | 485 | 440 |
| Active gatherers | 2,984 | 3,063 |
| Military lost / left | 3,051 / 760 | 2,944 / 714 |
| Military strength | 6,743,140 | 7,155,581 |
| Boats lost / buildings lost | 287 / 945 | 297 / 951 |
| Food delivered | 644,811 | 672,622 |
| Wood delivered | 697,414 | 689,053 |
| All deliveries | 1,779,651 | 1,800,708 |
| Military exchange | −12,185 | −13,420 |
| Net advantage from deliveries | −43,440 | +3,349 |

Position and delivery totals use the last common sample.
The only lost Middle advance was on 509, where Classic won at
142:38.096 in Dark. On 511 the army had just one unit left
with zero recorded strength. On 514 there were 41 fewer
military units but strength rose by 304,328. Keep the retry.
Every changed game started the interrupted request within
seven seconds, all five gained total deliveries and none lost
more land workers. Only five changed games give little evidence
on win rate. Town defense still needs separate work.

[Reproduce the replays](CLASSIC_SUPPLY_TESTS.md#replaying-granary-requests)
and [full matches](CLASSIC_SUPPLY_TESTS.md#testing-the-retry-over-a-whole-match).

## Controlling for earlier decisions

Every 31 seconds [Classic](../../data/ai/classic_lua/civ.lua) can
send an idle citizen to help at a building under 80% health.
The list includes unfinished non-farm buildings. The nearest
reachable citizen can have a long walk. At 84:02.735 the AI
sent five to unstarted buildings in a single update. After the
Granary order it sent 31 such helpers to the five targets beyond
24 tiles. The sixth target in the casualty table, the older
Granary, was inside this radius.

Test two rules from Copper outside Deathmatch. At a one-HP
foundation over 24 tiles from town, `firsthelp` uses only idle
helpers within 12 tiles. `nearhelp` waits until the site has
gone a minute without progress before applying this restriction.
Both leave the original builder, the normal two-minute check
for missing builders and repairs to completed structures alone.
The [observer](../../tools/classic_ai/pilots/recovery/crewlog.patch)
records every additional assignment of this kind.

**Starting at minute 72** changed events before the Granary
request. By 90:30 the observer reached Bronze with 19 military
units. The immediate and delayed versions were both in Copper
with nine and twelve military units respectively. They lost
seven and 13 land workers versus 19. See the
[earlier start](results/classic_remote_help.csv). The row labeled
`control` still uses the previous Granary rule in this file.
Compare both repair rules with `crewlog`, which has the retry.

**Starting at 83:08.471** holds the request and the state of
the town fixed. The saved queue is between its first search
and its next attempt. The reload and observer each matched
all 2,587 ticks through minute 120. All three versions started
the same four-plot Granary at 83:10.409. Each extended replay
matched the first 517 ticks of its [shorter run](results/classic_remote_late.csv).

| Seat two after the order | Extra help as usual | Local immediately | Local after one minute |
| --- | ---: | ---: | ---: |
| Extra assignments to distant one-HP sites through 90:30 | 31 | 1 | 5 |
| Land workers lost through 90:30 | 12 | 1 | 9 |
| Of these, killed by the opponent at 25+ tiles | 9 | 0 | 6 |
| Active gatherers at 90:30 | 121 | 89 | 78 |
| Deliveries through 90:30 | 3,375 | 5,010 | 3,455 |
| Land workers lost / left at 120 minutes | 55 / 96 | 21 / 133 | 105 / 58 |
| Killed by the opponent at 25+ tiles | 17 | 0 | 13 |
| Active gatherers at 120 minutes | 82 | 139 | 62 |
| Military lost / left | 71 / 2 | 49 / 7 | 88 / 2 |
| Buildings lost | 46 | 33 | 24 |
| Food delivered | 5,461 | 6,373 | 5,710 |
| All deliveries | 21,676 | 27,199 | 19,951 |
| Military exchange | +1,285 | +4,820 | +6,700 |
| Net advantage from deliveries | −35,677 | −24,755 | −35,942 |

The [longer test](results/classic_remote_full.csv) shows the limit of
a snapshot taken during a fight. Immediate local help ended
with the most workers gathering and reached Dark. Delayed local
help had the best military exchange but lost more than a
hundred workers. The immediate rule still faced 198 military
units with seven. It did worse [from Prehistoric](CLASSIC_REMOTE_HELPERS.md#starting-from-prehistoric)
and remains a separate experiment from the Granary retry.

[Reproduce the helper tests](CLASSIC_SUPPLY_TESTS.md#extra-helpers-at-distant-buildings).
