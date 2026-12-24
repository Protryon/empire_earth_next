# Classic since the third playtest

The playtest used `6f249e5364`. The comparison freezes the
shipped Classic scripts at `ab0824fb50`, still the defaults at
`1e4f52fe63`. The [income experiments](CLASSIC_INCOME.md) are
separate. No player commands were replayed. The
[original log](CLASSIC_GAME_3.md) remains the source for what
happened in the human game.

For the subsequent change from a population target to hiring
against jobs, see the [workforce follow-up](CLASSIC_WORKFORCE.md#sixteen-low-starts).
Its control uses the same `ab0824fb50` scripts tested here.
For a later comparison using both seats on 16 different maps
and the original High setup, see the
[new rematch](CLASSIC_PLAYTEST_RECHECK.md).

## Why the 15% drop needed another control

At 91 minutes the old AI rematch had collected 42,235 in
Byzantine Rome. The current rematch had 35,943, a fall of
14.9%. With the **old scripts on the current simulator** the
total fell further to 33,216. On the same engine the script
update gained 2,727 (+8.2%). Wood accounted for 2,004 of
the gain. Excluding all wood leaves +723 (+2.9%).

[All three histories](results/classic_since3_windows.csv) have
the same seed, stock preset and civilizations. A Classic AI
in the player's position uses Expansionism, the six spear
bonuses, local vision and normal garrison costs. Its scripts
stay at `6f249e5364`. The two builds with both scripts frozen
first differ at 10:55.346, long before the period of interest.
The difference across builds includes subsequent decisions by
both sides. We cannot assign it to one change in the engine.

| Second seat at 91 minutes | Earlier rematch | Old scripts on current engine | Shipped scripts on current engine |
| --- | ---: | ---: | ---: |
| Age | Bronze | Copper | Bronze |
| Food collected | 18,444 | 14,827 | 15,522 |
| Wood collected | 11,576 | 8,701 | 10,705 |
| Stone collected | 1,639 | 1,516 | 1,639 |
| Gold collected | 4,249 | 3,138 | 3,352 |
| Iron collected | 6,327 | 5,034 | 4,725 |
| All collection | 42,235 | 33,216 | 35,943 |
| Wood in stock | 91 | 1,012 | 2,415 |
| Land citizens / boats left | 156 / 24 | 72 / 14 | 129 / 12 |
| Working, including boats | 170 | 84 | 140 |
| Farm plots staffed / built | 37 / 38 | 1 / 15 | 17 / 20 |
| Military left | 61 | 34 | 25 |
| Minutes on gathering orders | 7,158 | 5,860 | 6,349 |

The two runs on the current simulator match through tick
3,540. At 50:17.465 the first different accepted order sent
citizen 33554489 to gold patch 235. The old script sent that
worker to repair farm foundation 33554674 at (55,38).
The next tick differs. Later casualties cannot all be
attributed to that worker's orders.

## What was happening to the wood?

In the comparison that prompted the question, 2,922 of the 6,292
missing resources were food, 1,602 iron, 897 gold and 871 wood.
The earlier build had 809 more gatherer-minutes. At its rate of
5.90 resources per gatherer-minute, that corresponds to about
4,773 of the gap. This is a decomposition of the total, with
no claim that an extra citizen would have worked at that rate.
Gatherer time integrates the two sampled worker counts over
each 30-second interval. Walking to work can still count.

There were almost as many minutes on wood in the two builds
(1,867 versus 1,845). **The shift came late.** Between minutes
80 and 91, wood took 217 more worker-minutes in the newer run.
Food lost 416 and metals lost 194. During that interval the new
town delivered 915 more wood and 2,530 less food. Deliveries
here are actual receipts, excluding credits such as refunds.

* The earlier rematch had 22 staffed fields at minute 80.
  The new one had four. At 80:00.599 the AI marked 15 of 20
  completed plots inside a recent attack zone, leaving one
  vacancy. Nearby attacks included a naval hit at (47,34)
  and a militia alarm at (60,39). At 80:30.353, 14 plots were
  marked for enemy presence. Seven completed fields and eight
  unfinished plots were lost by 91 minutes, against six
  unfinished plots alone in the earlier match.
* At 80:00.599 three gold sites were marked for recent attacks.
  The crew at (66,23) had six miners, the normal limit. Three
  more distant sites had enemies. At 90:30 the
  town had two full gold crews. Gold income recovered more
  slowly than wood.
* Enemy ships killed 15 fishing boats before minute 91 in
  the new game. The earlier run lost none. Fishing deliveries
  fell by 1,413. Food delivered on land fell by 1,567.
* At 90:33 the [planner](../../data/ai/classic_lua/econ.lua)
  asked for 15 on wood out of 141 workers. At the next sample
  80 were on wood. After the main assignment, the idle-worker
  pass tries minerals and wood in order of unmet demand. It can
  send a worker to the forest even when the wood quota is full.

At 108 minutes five unfinished fields were all unsafe. Four
unfinished plots can prevent a new Granary request. Read the
[site history](results/classic_since3_high-sites.csv) alongside the
[backup rule](CLASSIC_BACKUP_GRANARY.md), which handles a
threatened Granary foundation.

In [one replay](results/classic_income_clear_saved.csv) from minute 81
we permitted a backup when all the unfinished fields were
unsafe. At 107:39.641 Classic queued one for five blocked plots.
At 107:44.771 a field had reopened and the safety recheck
discarded the request. All 2,737 ticks matched the control.
This rule would have made no difference to this rematch.

## Two hours on the current simulator

Only the second seat changes. Both reached Copper at 47:38.565.
Both ran to the two-hour limit. See the [paired results](results/classic_since3_high.csv)
and [last 29 minutes](results/classic_since3_finish.csv).

| Second seat | Playtest scripts | Shipped scripts |
| --- | ---: | ---: |
| Bronze reached | Still in Copper | 81:16.010 |
| Total collection | 45,008 | 61,079 |
| Collection without wood | 29,945 | 36,483 |
| Food collected | 17,909 | 21,909 |
| Gold + iron collected | 10,131 | 12,125 |
| Wood collected / left over | 15,063 / 4,637 | 24,596 / 13,843 |
| Land workers lost / left | 114 / 73 | 88 / 149 |
| Fishing boats lost | 37 | 15 |
| Active gatherers | 85 | 136 |
| Military lost / left | 212 / 9 | 142 / 5 |
| Military strength | 11,025 | 87,436 |
| Military exchange at resource cost | −5,840 | +3,135 |
| Buildings lost | 59 | 40 |
| Farm plots staffed / built | 10 / 23 | 19 / 22 |
| Delivered by Classic | 42,390 | 58,730 |
| Delivered by the opponent | 111,642 | 109,220 |
| Net advantage using deliveries | −82,292 | −52,205 |

Total collection rose 35.7%, and excluding wood it rose 21.8%.
Of 9,533 extra wood collected, the difference in the ending
stock alone was 9,206. The new town lost no further boats in
the final 29 minutes while the old town lost another 22.
The remaining gap to the opponent is large. At cutoff the
newer town had only five military units left.

## What changed in play

* [Retreats](CLASSIC_RETREAT_DESTINATIONS.md) were already
  selective. Large groups can now head for a safer drop site.
  The [militia](CLASSIC_MILITIA.md) can complete orders in a
  crowded raid and stops citizen pursuits far from home.
* [Farm jobs](CLASSIC_FARM_JOBS.md) count the target even when
  the citizen is carrying wood. Short trips to [local mines](CLASSIC_SUPPLY.md#return-to-a-home-mine)
  can resume beyond a distant tower's reach. [Dead units](CLASSIC_LIVE_THREATS.md)
  no longer block work in the danger scan. That engine fix is
  shared by both sides of the current comparison.
* [Producer queues](CLASSIC_PRODUCTION.md) reflect orders
  already accepted in the same pass. Classic releases builders
  from [crowded drop sites](CLASSIC_BLOCKED_STORAGE.md) stuck
  on one HP. A [Granary retry](CLASSIC_GRANARY_RETRY.md) and a
  [backup site near home](CLASSIC_BACKUP_GRANARY.md) prevent
  two separate stalls in food expansion.
* The [danger grid](CLASSIC_DANGER_SAVES.md) and
  [field heights](CLASSIC_FARM_HEIGHTS.md) survive reloading.
  [Targeted metal raids](CLASSIC_METAL_RAIDS.md) were reverted.
  Both independent trials left the opponent with more metal.

## Sixteen Low starts on one simulator

The [full pairs](results/classic_since3_low.csv) and
[Granary orders](results/classic_since3_low-sites.csv) use seeds 504
through 519, one test seat per map, alternating by parity.
On each Low map the other player uses the same fixed Classic
opponent as the [backup study](CLASSIC_BACKUP_GRANARY.md).
The High map keeps the original game-three scripts in seat one.
These are two different starting conditions. See the
[reproduction commands](CLASSIC_SUPPLY_TESTS.md#comparing-the-shipped-scripts-with-game-three).

The games start in Prehistoric and run up to 150 minutes.
End results use the entire game. The economic and combat
figures stop at the last regular sample shared within each
pair. Totals from a comparison against another policy can
differ for the same control when the other game ends earlier.

| Test seat, 16 pairs | Game-three scripts | Shipped scripts | Change |
| --- | ---: | ---: | ---: |
| Wins / losses / limits | 0 / 2 / 14 | 1 / 1 / 14 | +1 win, −1 loss |
| Bronze reached by cutoff | 14 | 14 | 0 |
| Total collected | 1,829,645 | 1,808,550 | −21,095 |
| Food | 691,847 | 671,681 | −20,166 |
| Wood | 701,864 | 700,602 | −1,262 |
| Stone | 93,579 | 91,443 | −2,136 |
| Gold + iron | 342,355 | 344,824 | +2,469 |
| Wood left in stock | 378,100 | 374,570 | −3,530 |
| Worker deliveries | 1,804,303 | 1,779,879 | −24,424 |
| Deliveries excluding wood | 1,120,764 | 1,100,963 | −19,801 |
| Opposing deliveries | 1,792,527 | 1,754,093 | −38,434 |
| Land deaths | 1,712 | 1,809 | +97 |
| Fishing boat losses | 277 | 297 | +20 |
| Military losses | 2,731 | 2,907 | +176 |
| Military exchange | +26,575 | −11,175 | −37,750 |
| Advantage after unit losses using deliveries | +32,451 | +5,536 | −26,915 |
| Citizens left on land | 3,197 | 3,238 | +41 |
| Gathering at cutoff | 2,749 | 3,032 | +283 |
| Military units left | 764 | 738 | −26 |
| Military strength | 5,646,955 | 7,189,383 | +1,542,428 |
| Surviving asset value | 447,933 | 458,366 | +10,433 |
| Asset value plus stock | 1,108,979 | 1,067,477 | −41,502 |

Collection fell **1.15%**, with gains on eight maps and losses
on eight. Food fell 2.9%, wood 0.18%. On 517 alone the new
town collected 52,878 less, lost 201 more land citizens and
finished in Copper with 42 left. This one loss was large enough
to reverse the total over the other 15 maps. On 512 the old town
lost before Copper. The new one reached Dark and still had 180
land citizens at the matched sample. The changes in strength
were similarly uneven. The gain on 519 alone exceeded the net
gain across all maps. Eleven armies had less strength left.

Of the 13 maps that reached Bronze in both versions, eight
were faster. The median difference was 1:46 earlier. Dark
was 14 seconds earlier over 12 pairs. Middle was 2:32 later
over seven pairs. Across the set, 509 became a win, 512
avoided a defeat and 513 remained a loss.

Both versions had over half as much wood in stock at cutoff
as they had collected over the games. Stock includes the
initial endowment. A large balance is a warning that the AI
may be assigning more labor than it can use. The
[workforce study](CLASSIC_WORKFORCE.md) follows the food spent
on the workers themselves.
