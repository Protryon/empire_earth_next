# Where should Classic send a large group of workers?

**Keep the change to the fallback destination.** On 16 new Low maps
from both seats, land losses fell by 426 and building losses by 104.
All six positions that played differently saved citizens. Military
losses grew by 93 units. Collection rose 0.5% and the outcomes
stayed the same. The [High games](#high-games-from-prehistoric)
also recovered most of the losses introduced by filtering who ran.
[Reproduction](CLASSIC_DESTINATION_TESTS.md) includes the pilot
patches and the checks on both sets of games.

## How the destination failed

[Targeted withdrawals](CLASSIC_TARGETED_RETREATS.md) change who
runs. Classic still chooses the nearest suitable tower first, or
town for a distant hit. Close to town with no tower, it tries the
farthest built Town Center, Capitol or Settlement over ten tiles
from the hit. That choice can send a large group into the raid.

On 351, Target lost 80 land workers in ten minutes. For 76, the
last command before contact was a militia withdrawal. A trace
of the worker and raider positions found 51 orders to the farthest
drop site. They selected workers 1,497 times. Of those selections,
994 sent the group toward the raiders or sideways and 534 failed
the land connection check from the hit. The two sets overlapped.
1,460 failed at least one test. One worker can appear many times.
Checking only land connections actually raised the loss to 116.

### A second choice inside the core

`Core` changes only the farthest-site fallback when at least 20
workers still need to move **after** the exposure check.

1. Take the mean position of the selected workers and the mean
   position of the raiders. Keep the existing destination if the
   direction from the workers to it points away from the raiders
   and `ai.reach` finds a land connection from the hit.
2. Otherwise try the closest completed drop beyond ten tiles of the
   hit and within 24 tiles of town. Require both checks above, no
   active danger zone there and no known armed enemy within eight
   tiles. Keep the existing choice if there is no qualifying site.

These checks assess direction and the destination. They cannot
guarantee a safe path. A tower or soldiers on the route, how long
a citizen takes to arrive and whether it is worth stopping work
are separate questions. There is no new path search.

## Tests on saved positions

The [results](results/classic_withdrawal_destinations.csv) cover eight
Low windows and two High windows from the
[original experiment](CLASSIC_TARGETED_RETREATS.md#short-tests-and-their-controls).
`control` is the AI before targeted withdrawals, `target` is
`6e9db75f5b`. `Away` also redirected small groups and could send
them to an outpost. `Core` added the size and distance limits.

| Eight Low windows | Target | Away | Core |
| --- | ---: | ---: | ---: |
| Land citizens lost | 221 | 178 | 172 |
| Sum of worst minutes | 88 | 83 | 83 |
| Boats lost | 65 | 58 | 58 |
| Buildings lost | 82 | 82 | 82 |
| Soldiers lost | 168 | 158 | 160 |
| Military exchange | +6,940 | +7,580 | +7,010 |
| Army strength left | 369,357 | 382,376 | 383,336 |
| Total collection | 59,271 | 59,132 | 59,683 |
| Gatherer minutes | 10,841 | 10,863 | 10,975 |
| Land workers left | 1,272 | 1,316 | 1,322 |
| Net resource advantage | −70,689 | −67,883 | −67,532 |

Nearly the entire change came from 351, where Core redirected
seven withdrawals, saved 50 workers and ended with 104 gathering
instead of 32. It lost one more on 353. The other six tied on
land losses. On 344, Away changed the route for six workers and
land losses rose from 21 to 27. Core kept the original route.

| Land losses on 1627443 | Control | Target | Away | Core |
| --- | ---: | ---: | ---: | ---: |
| 5,280 to 6,180 seconds | 38 | 47 | 27 | 27 |
| 6,900 to 7,800 seconds | 58 | 112 | 168 | 111 |

Two other ideas failed. `outward` let workers continue toward a
job outside all the danger zones if it took them away from the
hits. It cost nine citizens on 344. Restricting it to moments when
home was under fire (`outward_home`) tied on 344 but cost another
68 lives on the second High window. The earlier Ring and Navy
variants lost 158 and 144 there.

### Testing from the same opening

A [third comparison](results/classic_withdrawal_opening.csv) started at
3,090 seconds, before Copper, on the same map. Target lost 87
citizens through 5,100 seconds. Core lost 65. The original lost
35. Core lost 14 buildings to Target's 31 and gathered 24,968
to its 23,814. Both versions reproduced their own games from
Prehistoric for all 2,357 ticks of the window, accounting for the
local input counter on load. This is a check on where the change
begins. It does not add an independent map.

## High games from Prehistoric

The [four maps](results/classic_withdrawal_high.csv) use the playtest
civilizations from [the earlier comparison](CLASSIC_TARGETED_RETREATS.md#full-high-games).
Keep the same sample for all three versions on each map. That is
7,830 seconds except on 1627446, where the original lost and
the last common sample was at 7,140. Here `control` means Target,
the starting point for the new change. The simulated opponent
plays from the human seat.

| Map | Original land losses | Target | Core | Target collection | Core |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1627443 | 219 | 357 | 246 | 77,662 | 84,547 |
| 1627444 | 56 | 46 | 46 | 114,346 | 114,346 |
| 1627445 | 43 | 93 | 77 | 65,516 | 84,684 |
| 1627446 | 252 | 212 | 212 | 33,829 | 33,829 |
| **Total** | **570** | **708** | **581** | **291,353** | **317,406** |

On 1627443 the first change came at 4,681.925 seconds. Thirty-four
citizens were redirected from `(51,64)` to `(31,64)`. There were
three later changes and just one on 1627445. Both other games
matched Target for all 9,176 ticks each. On 1627443 the AI reached
Bronze at 6,031.115 seconds, 127.224 earlier than Target. The worst
minute cost 27 citizens, down from 55. Eight combat deaths were
within 12 tiles of town, down from 63.

Core lost 37 fewer buildings and ended with 180 more workers than
Target across the four maps. It also lost 20 more soldiers and
eight more boats. Military exchange improved by 985 but army strength
fell from 702,075 to 550,047. On 1627445 it saved 110 workers at
the cutoff while army strength fell by 210,165. Neither Target nor
Core won any of these games. On 1627446 both had only one citizen
left by 7,830 seconds. A time limit can conceal a collapse.

## Sixteen new Low maps

The [64 rows](results/classic_core_validation.csv) compare targeted
withdrawals alone (`control`) and the new destination check
(`core`). Maps 376 through 391 each have one Classic versus Classic
control and two games changing one starting seat at a time. All
start in Prehistoric with random civilizations, Small Continental,
Medium difficulty and a limit of 150 minutes. Each comparison uses the
last 30-second sample all three games reached. The outcome and end
time come from the full run. Both seats share the same control game.

All 467,320 communication ticks passed the trace checks. We found
no script or instruction budget failures. All 140,237 ticks before
the tested side reached Copper matched, including the four games
where that side never reached Copper. Twenty-six of 32 runs matched
throughout. There were 110 destination changes across the other six
games, counting time after the common cutoff. One group can receive
several orders.

| Both starting seats | Target | Core |
| --- | ---: | ---: |
| Wins / losses / time limits | 6 / 6 / 20 | 6 / 6 / 20 |
| Reached Bronze / Dark / Middle | 26 / 23 / 15 | 26 / 23 / 15 |
| Land citizens lost | 3,385 | 2,959 |
| Killed by the opponent within 12 tiles of town | 1,362 | 1,058 |
| Killed by the opponent 13–24 tiles away | 1,057 | 924 |
| Killed by the opponent beyond 24 tiles | 400 | 418 |
| Killed while moving | 2,170 | 1,805 |
| Sum of worst minutes | 573 | 448 |
| Fishing boats lost | 434 | 445 |
| Buildings lost | 1,538 | 1,434 |
| Soldiers lost | 5,096 | 5,189 |
| Military exchange | 0 | −3,220 |
| Land workers left | 5,531 | 5,866 |
| Workers gathering including boats | 5,133 | 5,250 |
| Army strength | 13,721,992 | 13,881,333 |
| Collection | 3,381,638 | 3,399,788 |
| Opponent collection | 3,381,638 | 3,367,909 |
| Net resource advantage | 0 | +50,559 |

Age counts are cumulative. Every matched Bronze time was the same.
The two control seats cancel on exchange and net advantage. The AI
lost 7,915 more resources in military units, the opponent 4,695
more. Worker losses cost the AI 20,750 less. Net advantage includes
collection and the relative cost of workers, military and support
units lost. Five of the six affected positions improved on that measure.

| Map and seat | Land losses saved | Change in collection | Change in buildings lost | Change in army strength |
| --- | ---: | ---: | ---: | ---: |
| 376 second | 95 | +22,585 | −38 | +236,588 |
| 378 first | 163 | −5,537 | +35 | −4,651 |
| 381 first | 5 | −4,639 | +4 | −193,178 |
| 382 first | 55 | +159 | −3 | −5,580 |
| 389 first | 66 | +4,390 | −98 | +39,655 |
| 390 second | 42 | +1,192 | −4 | +86,507 |

The benefit is strongest near home. On 389 the worst minute fell
from 111 deaths to 27. Core still lost, at 149 minutes 37 seconds
instead of 129 minutes 33 seconds. Without 376 the collection
change becomes −4,435 and the army ends weaker by 77,247. The
remaining maps still save 331 land citizens and improve net
advantage by 20,257.

The follow-up problem is getting back to work. Recalls within
three seconds of a gather order rose from 2,511 to 3,056.
On 378 alone they increased by 483. Across 4,862 samples from
Copper with at least one worker, the share of citizens and boats
gathering was at or below a quarter in 27 samples, up from six.
The extra survivors can spend the next minute running again.

## Do defenders arrive in time?

A training trace showed two different towns that had almost no
army during a raid. Neither was at its population limit.

* On 1627443 at 4,680.557 seconds the AI had one soldier, three
  idle producers and 50 simple bowmen requested. With 1,011 gold
  and 1,042 iron, the reserve for Bronze blocked even one bowman
  at 30 gold. Both mining crews had produced 63 units over the
  last 60 updates. An immediate iron purchase of up to 31 would
  have left gold the limiting resource at those rates.
* On 370 at 8,940.509 seconds the AI had no soldiers. With three
  idle producers for each type, 49 chariot archers and ten
  barbarians were requested. Both were blocked by the next age's
  reserve of 1,914 of each metal. The town had 1,127 gold and 733
  iron. Recent iron income was zero. The 50,594 wood in stock was
  little help.

The [six pressure windows](results/classic_withdrawal_recovery.csv) start
from verified saves of Target. Read `control` as Target. Core, Spare
and Levy are separate changes, all measured against that same save.

* [Spare](CLASSIC_TARGETED_RETREATS.md#when-the-miners-leave)
  allowed a single requested defender after a failed payment.
* Levy looked across all producible mobile land soldiers after the
  normal queues ran, leaving at least two population slots and the
  food for two new citizens. With at least twelve workers left, it
  picked the highest attack times speed from idle producers. Both
  trials required a recent home evacuation and a stronger enemy,
  fewer than four troops including those being trained and enough
  recent production to cover a recruit by the estimated age payment.
  The forecast can fail if production changes.

| Map and interval in seconds | Target land losses | Core | Spare | Levy |
| --- | ---: | ---: | ---: | ---: |
| 1627443, 4,230–5,100 | 68 | 46 | 55 | 56 |
| 1627443, 7,140–7,830 | 130 | 123 | 98 | 93 |
| 362, 6,150–7,290 | 106 | — | — | 119 |
| 362, 6,150–7,470 | 132 | 132 | 147 | — |
| 368, 6,450–7,410 | 79 | 33 | 33 | 34 |
| 369, 5,250–6,300 | 80 | 80 | 80 | 80 |
| 370, 8,190–9,000 | 86 | 45 | 82 | 82 |

On the second 1627443 window Levy trained a stone thrower and seven
phalanxes. It retained 11,160 strength while both Target and Spare
had zero. On 370, Core saved 41 workers but sacrificed 3,512 in
collection, lost four extra buildings and still had no army. Levy
survived with 27,080 strength there. There was no intervention on
369. On 362 Levy lost outright at 7,304.666 seconds. Target lasted
until 8,163.941. This accounts for the two different cutoffs. The
experiment gives no assurance that the extra defenders can get
there soon enough or that the AI pays for the next age on time.

## Should fewer workers run while the troops are coming?

Tested two narrower withdrawals [with the same destinations](results/classic_withdrawal_cover.csv).
Both apply only when militia actually assigned troops to cover a
large withdrawal. Screened cuts the extra distance beyond weapon
range by one tile. Victim moves only the citizen under attack.
Follow-up recalls still use the four-tile rule. An order to
reinforce gives no guarantee the troops have arrived.

| Losses on land | Core | Screened | Victim |
| --- | ---: | ---: | ---: |
| 351, 4,110–4,710 s | 30 | 27 | 37 |
| 1627443, 4,230–5,100 s | 46 | 38 | 28 |
| 1627443, 5,280–6,180 s | 27 | 49 | 36 |
| Total | 103 | 114 | 101 |

On the earlier High window, Victim cut militia selections from
586 to 250 and raised collection from 11,781 to 13,483. Army
strength at the end fell from 69,510 to 14,318. The saving of
18 citizens in this window shrank to two across all three.
Screened left no army on the later High window. Keep both as
experiments. The two original windows have the earlier Classic
control. At 4,230 seconds on High the control is Target.

See the [commands and checks](CLASSIC_DESTINATION_TESTS.md)
to repeat the trials.
