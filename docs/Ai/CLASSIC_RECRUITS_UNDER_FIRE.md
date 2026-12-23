# Replacements under attack

On 549, the four emergency swordsmen changed a game where
86 of the next 214 recruits delivered something into one
where **none of 221 did**. The troops were ordered before
minute 113. Most losses came later. We used the same start
to ask when a recruit was first in trouble and whether
changing the training queue or the first assignment could
help.

## What the control covers

All games started in Prehistoric. We selected three seats
with high loss counts in the [16 new games](CLASSIC_RESERVE_DEFENSE.md#sixteen-new-maps)
between two copies of the job-based Classic AI. We made a
verified save at minute 70 on 546 and minute 110 on 543 and
549. Both the ordinary save test and the added observers
had to match the control tick by tick. The emergency purchase
replays also matched their full games for 5,614 and 2,807
ticks on 546 and 549 respectively.

The [matched positions](results/classic_workforce_front.csv) stop
at 130:30 on 543, the last regular sample before the original
defeat, and 150:00 on 546 and 549. There are two different
counts of losses before a first delivery.

* [Recruits](results/classic_workforce_front_paths.csv) are citizens
  created after the save. Each can deliver, die on the map,
  leave the map or still be waiting at the cutoff.
* [All workers](results/classic_workforce_front_deaths.csv) include
  workers already present on loading. The reader checks for
  positive deposits in the original game through the save.
  On 543 one of the 32 deaths before delivery was an older
  worker. Off-map removals appear separately.

The first test moved training to quiet buildings during a
home evacuation when five or more visible armed enemies
outnumbered soldiers within 12 tiles of town. It required
at least two clear sites and retained the [existing extension
of the emergency](CLASSIC_FIRST_DELIVERY.md#hiring-during-a-home-evacuation).
It changed only 549. The second test was the [four emergency
purchases](CLASSIC_RESERVE_DEFENSE.md). We left the training
sites alone for that test.

| Map | Policy | Created | Delivered | Died on map before delivery | Off map | Waiting | Town deliveries | Land citizens left |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 543 | Control | 44 | 11 | 31 | 0 | 2 | 2,205 | 2 |
| 546 | Control | 169 | 117 | 46 | 6 | 0 | 17,860 | 1 |
| 546 | Four soldiers | 240 | 152 | 56 | 3 | 29 | 28,481 | 74 |
| 549 | Control | 214 | 86 | 113 | 1 | 14 | 6,994 | 34 |
| 549 | Two clear sites | 213 | 30 | 179 | 2 | 2 | 5,994 | 2 |
| 549 | Four soldiers | 221 | 0 | 219 | 2 | 0 | 5,776 | 2 |

On 546, ten more recruits died before delivering, yet 35
more delivered and the economy produced 10,621 more resources.
On 549 the extra troops left the town dependent on workers
already there. The [purchase history](results/classic_workforce_front_labor.csv)
shows only eight extra citizen orders on 549. The two games
give different answers to whether the spending was worthwhile.

## Where the retreat began

The [shelter records](results/classic_workforce_front_shelters.csv)
join a casualty to its last accepted group withdrawal before
recorded contact. We require the worker to be on the roster.
The [defense counts](results/classic_workforce_front_defense.csv)
include repeated orders. The table below counts each victim
once. All rows concern combat deaths before any delivery.

| Map | Rule | Deaths | Linked withdrawal | Hit within 5 s | Died within 10 tiles of incident | Died within 8 of goal |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 543 | Control | 32 | 15 | 4 | 12 | 6 |
| 546 | Control | 47 | 33 | 24 | 31 | 2 |
| 546 | Four soldiers | 57 | 32 | 23 | 30 | 3 |
| 549 | Control | 113 | 98 | 78 | 92 | 4 |
| 549 | Four soldiers | 219 | 173 | 147 | 162 | 8 |

All these destinations had a land connection from the
incident. The center of the group was moving sideways or
toward the attackers on 65 of the 98 linked casualties in
the control on 549. That group average cannot tell us
whether the individual citizen started outside enemy range.

The [individual positions](results/classic_workforce_front_steps.csv)
use the observed raiders at the time of the order. The
[range calculation](../../tools/classic_ai/withdrawal_routes.py)
allows one extra tile around the nominal weapon range and
a minimum radius of two tiles. We also counted the change
in overlapping enemy ranges after at most three tiles in
a straight line. The attackers are held still for this
estimate. It is a geometric check, with no simulation of
navigation, attack cooldowns or pursuit.

| Map | Rule | Linked | Already in range | First exposed on segment | Clear | More / fewer / same ranges after three tiles |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 518 | Control | 62 | 51 | 9 | 2 | 21 / 34 / 7 |
| 543 | Control | 15 | 11 | 2 | 2 | 3 / 6 / 6 |
| 546 | Control | 33 | 28 | 2 | 3 | 5 / 23 / 5 |
| 549 | Control | 98 | 96 | 2 | 0 | 43 / 42 / 13 |
| 549 | Four soldiers | 173 | 171 | 2 | 0 | 87 / 64 / 22 |

There were no cases first exposed only at the goal.
Changing the end tile might help a worker escape. On 549
it would rarely prevent the initial exposure. Switching
on the [small group destination rule](CLASSIC_MINE_TRANSFERS.md)
at minute 110 reproduced every control tick. The first
changed order in the full game came earlier, at 108:40.

## Before an enemy appeared

Look one decision earlier using [five-second observations](results/classic_workforce_front_routes.csv)
for the first five minutes after creation. For comparison
[the earlier positions](results/classic_workforce_routes.csv) used
the previous Classic opponent. These samples omit workers
without an outdoor position before the cutoff or death.
The counts below are conditional on subsequently dying
before delivery. They cannot establish the risk for a
worker offered a particular job.

| Map | Observed losses | Initially clear | Later saw an enemy before first hit | Last order was gather | Gathering in prior sample | Tree job in prior sample | Tree over 12 tiles from start |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 506 | 46 | 38 | 36 | 23 | 20 | 11 | 0 |
| 514 | 65 | 14 | 14 | 5 | 6 | 4 | 0 |
| 518 | 94 | 16 | 16 | 9 | 3 | 3 | 2 |
| 543 | 31 | 6 | 3 | 1 | 1 | 0 | 0 |
| 546 | 46 | 21 | 21 | 15 | 13 | 10 | 0 |
| 549 | 113 | 71 | 71 | 58 | 41 | 29 | 18 |

Clear means no visible armed enemy within eight tiles.
For those starting clear, take the first outdoor sample
with an armed enemy in that circle strictly before the
first hit, or before death if no hit was logged. Check the
last accepted order strictly before that observation. Read
the action independently at the previous outdoor sample.
Orders can change between samples and a gathering order
can precede walking. The last four columns are parallel
checks on the same first sighting.

On 549, 68 of the 71 initially clear recruits were exposed
without a nearby soldier or tower coverage before the first
hit. The [coverage definition](CLASSIC_FIRST_DELIVERY.md#following-the-walk)
measures proximity. It cannot tell whether the worker or
the enemy closed the distance. On 518 most recruits were
already exposed in the first observation.

## Can the next order wait?

[The queue test](../../tools/classic_ai/pilots/recovery/safebatch.patch)
kept the normal job count and 12 spare workers. During the
30 seconds after an evacuation it checked whether more than
four armed enemies outnumbered soldiers within 12 tiles of
town. From Copper onward on ordinary land maps, if at least
one producer was exposed, each idle producer with no visible
armed enemy within eight tiles got at most one hire. If all
were exposed and no citizen was in production, the least
exposed idle building could start one. Already paid orders
were left alone. The AI reconsidered unpaid requests on
its next pass.

| Map | First deliveries | New recruits lost before delivery | All land losses | Nonwood deliveries | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: |
| 506 | 102 → 102 | 46 → 46 | 0 | 0 | 0 |
| 514 | 23 → 31 | 65 → 41 | −35 | −447 | −1,470 |
| 518 | 49 → 54 | 94 → 71 | −21 | −1,339 | +830 |
| 543 | 11 → 11 | 31 → 19 | −12 | 0 | +200 |
| 546 | 117 → 88 | 46 → 147 | +70 | +1,763 | +5,525 |
| 549 | 86 → 67 | 113 → 100 | −10 | +326 | −860 |

The last three columns are changes from the control.
Military exchange measures the opponent's military losses
in resources minus our own. The delays on 514 and 543 bought
another 5:10 and 2:11 respectively before defeat. On 546
the attack cost the opponent more, yet Bronze came 303
seconds later. On 549 land citizens fell from 34 to zero
by the end. Keep the current queue. Holding back replacement
orders did not reliably preserve a working economy.

The earlier positions have separate [scores](results/classic_workforce_batcholder.csv),
[recruits](results/classic_workforce_batcholder_paths.csv),
[all losses](results/classic_workforce_batcholder_deaths.csv),
[orders](results/classic_workforce_batcholder_labor.csv) and
[defense](results/classic_workforce_batcholder_defense.csv).
The newer positions have [scores](results/classic_workforce_batchdefense.csv),
[recruits](results/classic_workforce_batchdefense_paths.csv),
[all losses](results/classic_workforce_batchdefense_deaths.csv),
[orders](results/classic_workforce_batchdefense_labor.csv) and
[defense](results/classic_workforce_batchdefense_defense.csv).

## A nearby tree instead of crossing the fight

The [local tree test](../../tools/classic_ai/pilots/recovery/sidewood.patch)
keeps hiring and the choice of resource unchanged. In the
job-based land economy from Copper on, consider the normal
wood order if its straight walk exceeds 12 tiles and passes
within eight tiles of a danger marker. At either end of the
economy's assignment pass a worker already near a completed
settlement, town center or capitol can take a shorter job.

* Require a drop within eight tiles of the worker. Use
  the closest qualifying drop and consider up to twelve
  trees within six tiles of its center.
* Require the worker, drop and tree to be outside the
  ordinary ten-tile danger check, with no visible armed
  enemy within eight tiles of each.
* Use the first tree within ten tiles of the worker
  with room under the usual six-worker limit, a land
  connection and no known tower risk. If none qualifies,
  keep the original order.

The [control observer](../../tools/classic_ai/pilots/recovery/sidemark.patch)
found alternatives while keeping every control tick.
The [order comparison](results/classic_workforce_sidetrips.csv)
checks each worker ID and gather target against the game
receipt. All 154 qualifying orders in the control and
133 in the trial were accepted.

The **first changed group** across the six saved positions
contained 12 workers. We can follow the same IDs from the
same game clock. With the ordinary tree all twelve received
another order within two minutes. None deposited wood in
five minutes. With the alternative, eight received another
order within two minutes and four returned 120 wood before
reassignment. The four came from 506, 546 and 549.

The **full series** can contain different people. Count
each cutter once from their first qualifying order in
each game, with a complete observation window. Credit
wood only before another accepted order. Count hits and
deaths for the full interval regardless of reassignment.

| Measure | Ordinary, 2 min | Nearby, 2 min | Ordinary, 5 min | Nearby, 5 min |
| --- | ---: | ---: | ---: | ---: |
| Distinct cutters followed | 101 | 100 | 83 | 96 |
| Received a new order | 92 | 46 | 79 | 54 |
| Returned wood | 1 | 38 | 5 | 53 |
| Wood delivered | 15 | 570 | 120 | 1,605 |
| Hit | 40 | 14 | 49 | 23 |
| Lost on the map | 33 | 12 | 39 | 19 |

Most of the extra wood came from 506 and 546. On 543,
all six cutters died on both sides of this comparison.
For a separate measure, follow only recruits whose first
qualifying assignment preceded any positive delivery.
In the control 21 of 44 eventually delivered something,
15 died and eight were still waiting. With local trees
34 of 41 delivered, three died and four were waiting.
The five-minute window drops 18 cutters in the control
and four in the trial whose first order was late in the
game. These are selected workers in changing games, so
the differences need checking against the entire town.

### Whole towns after the save

Changes are relative to the ordinary tree. The first
two columns cover recruits created since the save.
All land losses include off-map removals.

| Map | Delivered before cutoff | Lost before delivery | Land losses | Food | Wood | All except wood | Military exchange | Land citizens left |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 506 | 102 → 88 | 46 → 28 | −43 | +2,452 | +3,096 | +4,456 | −4,690 | 108 → 114 |
| 514 | 23 → 21 | 65 → 47 | −20 | −740 | −83 | −773 | −2,385 | 1 → 5 |
| 518 | 49 → 32 | 94 → 135 | +27 | −735 | −687 | −1,485 | +620 | 57 → 41 |
| 543 | 11 → 13 | 31 → 17 | −13 | 0 | +30 | 0 | +380 | 2 → 15 |
| 546 | 117 → 91 | 46 → 128 | +55 | +3,255 | +824 | +4,658 | +1,925 | 1 → 2 |
| 549 | 86 → 88 | 113 → 56 | −40 | +355 | +1,232 | +1,677 | −705 | 34 → 20 |

On 518, just one worker received the new order. That
worker eventually delivered. The 41 additional losses
before delivery elsewhere in town illustrate how far
the rest of the game can diverge. On 546, 11 of the
12 diverted recruits delivered something. Across the
whole town there were 26 fewer first deliveries and
5,482 more resources deposited. The town still ran
out of soldiers. On 549 the AI hired 160 citizens
instead of 214 and finished with 18 soldiers against
14 in the control.

Check the earlier [scores](results/classic_workforce_sideolder.csv),
[creation records](results/classic_workforce_sideolder_paths.csv),
[losses](results/classic_workforce_sideolder_deaths.csv),
[hiring](results/classic_workforce_sideolder_labor.csv) and
[defense](results/classic_workforce_sideolder_defense.csv).
For 543, 546 and 549 see [scores](results/classic_workforce_sidefresh.csv),
[creation records](results/classic_workforce_sidefresh_paths.csv),
[losses](results/classic_workforce_sidefresh_deaths.csv),
[hiring](results/classic_workforce_sidefresh_labor.csv) and
[defense](results/classic_workforce_sidefresh_defense.csv).

## Starting before the first fight

We replayed from Prehistoric with both seats using job-based
Classic. We used the same three seats and added the regular
test seats on 542, 545 and 550. The [paired results](results/classic_workforce_sidepre.csv)
compare the earlier of the two regular samples. The clock
in this table marks the first changed command. A change of
tree can take several samples to affect the simulation
hashes. The [command check](../../tools/classic_ai/pilots/recovery/tree_choices.py)
compares both players' receipts up to that point.

| Map | First change | Land losses | Without a delivery | Building losses | Nonwood deliveries | Military exchange | Army left |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 542 | 107:39 | −6 | −1 | +8 | −187 | +2,600 | 57 → 64 |
| 543 | 77:33 | −10 | −3 | −33 | −76 | −2,915 | 0 → 1 |
| 545 | None | 0 | 0 | 0 | 0 | 0 | 126 → 126 |
| 546 | 77:54 | +55 | +82 | +20 | +4,658 | +1,925 | 0 → 0 |
| 549 | 74:59 | −195 | −107 | −36 | +9,959 | +1,530 | 14 → 7 |
| 550 | 50:47 | +160 | +74 | +65 | −25,246 | +4,965 | 17 → 0 |

On 549 [eight orders](results/classic_workforce_sidepre_trips.csv)
changed the destination for six workers. Classic reached
Dark and ended with 67 land citizens against 34. It
[spent](results/classic_workforce_sidepre_spend.csv) 8,100 less
on citizens. The gains included 10,149 extra wood and
the stock of wood grew from 304 to 13,892. The increase
in other receipts matters here.

On 550 the [same hiring rule](results/classic_workforce_sidepre_labor.csv)
had to replace an economy under attack. The first diversion
was for worker 16777362 just released from gold mine 315.
The worker received a second order ten seconds later
and ultimately delivered 30 wood in five minutes. In
the control this worker repaired, returned to mining
and delivered 15 iron. Over the game the pilot redirected
90 cutters on 148 occasions. At the shared sample it had
lost all land workers. It lost the game at 134:01 in
Copper. The control reached Dark and lasted to the time
limit. A better return from that one wood order does
not account for the whole collapse. The broad rule
is too risky for the default.

### Only on the first assignment

[This test](../../tools/classic_ai/pilots/recovery/firstwood.patch)
uses the membership table the resource manager already
builds. A worker is eligible only in the first assignment
pass where it appears on the lists. The rule misses a new
worker already mobilized into the idle list, or one that
cannot gather on that pass. It leaves previously assigned
workers on the ordinary policy.

[Four orders changed](results/classic_workforce_firstpre_trips.csv)
on two of the six maps. The other four games matched
the control, including 550. On 542, worker 16782321
received a different tree and then switched jobs on both
sides. The first deposit was food in both cases. The
[whole town](results/classic_workforce_firstpre.csv) gained 102
resources and lost one fewer land worker, but the opponent
ended with 22 more military units.

On 549 at 126:48.761, worker 33556922 started at (35,44).
The usual destination was (45,26). The control called
the worker back 28.7 seconds later and the first recorded
hit followed at 40.6 seconds. This worker survived and
brought back 15 wood after 531.6 seconds. With the tree
at (36,45), the same worker brought back 15 wood after
123.9 seconds and later delivered 22 iron. Only two other
workers received the changed order. Across the town,
[worker losses](results/classic_workforce_firstpre_trips.csv)
fell from 356 to 237, including 113 to 26 before delivery.
The final land workforce grew from 34 to 95. The idle
count rose from one to 38 and gathering orders, including
boats, rose from 29 to 38. Headcount overstates the
gain in production.

[Spending](results/classic_workforce_firstpre_spend.csv) on
replacement citizens fell by 2,900 and spending on
soldiers grew by 2,365. The town lost 25 more military
units and the exchange deteriorated by 970, but the
opponent ended with 43 fewer military units. The same
[workforce limits](results/classic_workforce_firstpre_labor.csv)
were in effect throughout. The test seat reached Bronze
at the same time in both games and never reached Dark.

### Use the militia's evacuation radius

The [militia](../../data/ai/classic_lua/militia.lua) records
a four-tile radius for a local flight and uses eight
otherwise. The first test gave every marker eight tiles.
In the six games from Prehistoric it issued 258 redirected
orders. In [50 of those](results/classic_workforce_sidepre_trips.csv)
no marker from the preceding 30 seconds actually covered
the straight walk within its own radius. The first such
change on 550 was 5.55 tiles from a four-tile alert.

[The corrected test](../../tools/classic_ai/pilots/recovery/zonewood.patch)
uses the same radius as the militia and checks each marker's
age at assignment, before the economy clears expired
markers at the end of the update. It keeps the broad
ten-tile exclusion around the worker, drop and alternative
tree. It allows any otherwise qualifying assignment,
including a new job for an existing worker.

| Map | First changed order | Accepted redirects | Land losses | Lost before delivery | Military losses | Buildings lost | Nonwood deliveries | Military exchange |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 542 | 109:11 | 15 | −8 | 0 | +12 | +12 | −2,848 | −3,415 |
| 543 | 124:34 | 6 | −13 | −14 | 0 | 0 | 0 | +380 |
| 545 | None | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| 546 | 77:54 | 33 | +55 | +82 | +10 | +20 | +4,658 | +1,925 |
| 549 | 74:59 | 8 | −195 | −107 | +45 | −36 | +9,959 | +1,530 |
| 550 | 148:21 | 4 | 0 | 0 | +2 | −2 | +38 | −560 |
| Total | | 66 | −161 | −39 | +69 | −6 | +11,807 | −140 |

[All 66 walks](results/classic_workforce_zonepre_trips.csv)
intersected a current evacuation circle. The full games
on 546 and 549 reproduced every tick of the broader
rule. The first command on 550 came 99 seconds before
the limit. This preserved the control's advance to Dark.
On 542, land combat losses rose from seven to eleven
despite eight fewer land losses overall. Changes in
off-map removals can obscure combat losses.

The [six paired games](results/classic_workforce_zonepre.csv)
ended in the same five time limits and one loss. Relative
to the control, [spending on citizens](results/classic_workforce_zonepre_spend.csv)
fell by 5,630 and spending on soldiers rose by 1,986.
See also [hiring and job targets](results/classic_workforce_zonepre_labor.csv).
The overall gain in lives depends on 549. Without that
map the other five lost 34 more land citizens. This
justifies trying the rule on new maps while keeping
the production and survival measures separate.

[Reproduction instructions](CLASSIC_RESERVE_TESTS.md#the-siege-and-the-first-delivery)
cover the saves, the independent receipt checks and the
full games.

## Sixteen fresh games with the evacuation radius

The first wood order improved. The case for making this
the normal rule across the whole map is weaker. In the
[16 comparisons](results/classic_workforce_zoneheld.csv) seven pairs
ran identically. On the other nine, the [trip audit](results/classic_workforce_zoneheld_trips.csv)
found 367 accepted changes for 293 citizens through the
common cutoffs. Every original straight walk intersected
a recent evacuation circle. The engine determines the
actual route.

### The first five minutes

Track the IDs in the first changed batch on both sides
of each comparison. Include deposits and losses after a
new assignment in the group totals. Count wood before
another order separately. A worker can deliver more than
once or die after a successful delivery.

| Measure | Ordinary tree | Nearby tree |
| --- | ---: | ---: |
| Workers in the first batches | 22 | 22 |
| Delivered wood before a new order | 7 | 13 |
| Wood delivered before a new order | 165 | 345 |
| Given another order within two minutes | 15 | 10 |
| Delivered any resource within five minutes | 14 | 21 |
| Total resources delivered by these workers | 289 | 540 |
| Died in the first minute | 1 | 0 |
| Lost in five minutes | 2 | 3 |
| All deposits by these towns in the same intervals | 26,242 | 26,953 |
| All land citizens killed by the opponent | 38 | 62 |
| Of those, recorded as moving at death | 29 | 55 |

On 567 the first changed orders came at 74:49.721. Of
the two cutters, the control lost one within a minute
and both within five. With the new trees both lived for
one minute and one lived for five. In that same interval
the opponent killed six land citizens in the control
and 32 in the trial. Of the latter, 25 were within the
0–12 distance band of the town and 31 were moving. The
movement field alone cannot identify the order. The
extra casualties were outside that pair of cutters.

### What happened by the end

Count the test seat through the last shared regular sample.
Include off-map removals in land losses. The military
exchange measures the base price of enemy military losses
less the price of our own. Remaining army counts and income
matter independently.

| Across the 16 Low starts | Control | Nearby tree |
| --- | ---: | ---: |
| Wins / losses / time limits | 1 / 4 / 11 | 1 / 3 / 12 |
| Reached Bronze / Dark / Middle or later | 11 / 8 / 6 | 11 / 9 / 6 |
| Total deposits | 1,263,088 | 1,235,016 |
| Food | 531,821 | 519,562 |
| Wood | 380,360 | 370,516 |
| Gold | 140,689 | 134,307 |
| Iron | 140,286 | 145,316 |
| Stone | 69,932 | 65,315 |
| All except wood | 882,728 | 864,500 |
| Land losses / killed by opponent | 1,968 / 1,691 | 2,130 / 1,873 |
| On-map losses before first delivery | 410 | 450 |
| Fishing boats lost | 296 | 347 |
| Military losses / buildings lost | 2,565 / 1,090 | 2,490 / 1,052 |
| Military exchange | +12,655 | +31,300 |
| Army left / opposing army left | 612 / 1,093 | 678 / 1,024 |
| Raids sent | 121 | 132 |

* On 554 the loss became a time limit. At the shared
  minute 144 sample the trial had zero military units
  against 61. Both towns in the test seat were in Copper.
* The 567 control lost 124 land citizens and the trial
  lost 326. Its losses before delivery rose from eight
  to 105. The other 15 games combined lost 40 fewer
  land citizens and 57 fewer before delivery.
* On 555, 560 and 567 the trial reached Bronze 27:14,
  11:24 and 14:12 later. On 561 it got there 5:17 sooner.
  On 555 fishing food fell by 1,640 while total food fell
  by 10,397. On 560 fishing accounted for 3,260 of a
  4,333 drop. Boat losses alone do not explain both.
* On 563 the test side finished with 70 more military
  units and the opponent had 100 fewer. Without this
  game the change in relative army size was −35. The
  exchange improved on seven of the nine changed maps.

The [matched orders](results/classic_workforce_zoneheld_spend.csv)
show 10,970 more spent on citizens and 10,559 less spent
on military training. The [hiring audit](results/classic_workforce_zoneheld_labor.csv)
includes the extra six minutes on 554. Both sides still
use the same job-based limit.

### High resources on the third playtest map

In the [two-hour rematch](results/classic_workforce_zonehigh.csv)
against the earlier Classic, there was [one changed order](results/classic_workforce_zonehigh_trips.csv)
at 79:06.221. The worker delivered 15 wood in five minutes
in both games. In the trial this happened before any
reassignment. Bronze came at the same time. Dark came
at 105:54 instead of 110:46. The trial gained 2,364 food
and 3,304 nonwood resources in total. It lost six fewer
land citizens and 14 fewer military units, plus two more
boats and 38 more buildings. It finished with 61 military
units against 62, up from 21 against 102. Both games
ran to the limit. A single different order can precede
large changes in either direction. This was an AI rematch.
See [orders](results/classic_workforce_zonehigh_spend.csv),
[workforce](results/classic_workforce_zonehigh_labor.csv) and
[commands](CLASSIC_RESERVE_TESTS.md#fresh-maps-and-the-high-rematch).

## Keeping the new trees inside town

We replayed the 20 minutes around the first change on seven
maps. This includes 543, 546 and 549 from the original study,
the three large Bronze delays on 555, 560 and 567, and 563
with its large army gain. These are selected positions.
The [ordinary observer](../../tools/classic_ai/pilots/recovery/zonemark.patch)
checked the available alternative, then sent the original
order. Both this observer and `zonewood` reproduced their
respective full games on all 9,834 ticks per rule.

[The town test](../../tools/classic_ai/pilots/recovery/homewood.patch)
requires the tree and completed drop to be within 12 tiles
of the **current** town. It can choose another drop if
the nearest one lies outside. On 563, for example, the
first new tree stayed at (71,64). The drop used in the
search changed from (71,60) to (75,61), within the
12-tile circle around (76,71).

The [crew results](results/classic_workforce_woodwindows.csv)
count each worker once per game and require five minutes
of observation after the first eligible accepted order.
On the ordinary orders nine of 52 returned wood before
another order. The nearby rule had 48 of 71. The town
rule had 25 of 28 and none of those 28 took a hit.
These groups differ after the first order. Excluding
outposts also excludes many threatened workers from the
count. Compare the [entire towns](results/classic_workforce_woodtowns.csv)
over the same interval before choosing a rule.

| Across seven short windows | Control | Nearby | Inside town |
| --- | ---: | ---: | ---: |
| Land citizens lost | 246 | 249 | 276 |
| Killed by opponent | 236 | 240 | 267 |
| Fishing boats lost | 42 | 54 | 52 |
| Military losses | 234 | 190 | 202 |
| Buildings lost | 112 | 131 | 118 |
| Deposited | 78,528 | 72,657 | 78,083 |
| Food deposited | 32,259 | 31,618 | 32,410 |
| Wood deposited | 22,942 | 19,236 | 22,690 |
| Military exchange | +3,655 | +8,020 | +7,620 |

The town rule reproduced every control tick on 543,
555 and 567. On 546 the control lost 93 land citizens,
the nearby rule 86 and the town rule 118. At 78:04 the
nearest clear drop in the control was at (66,89), 13
tiles from (71,77). Cutting off the search at 12 can
exclude useful work. On 560 the ordinary fleet lost five
boats, the nearby one 18 and the town one 20. Restricting
the new wood assignments does little to protect that
income. Keep the town limit out of the defaults.

The [verification commands](CLASSIC_RESERVE_TESTS.md#twenty-minutes-around-the-first-order)
also compare two full games with the updated Lua host.
On 549 and 560 all 21,088 ticks and 189,541 log lines
matched after removing save notifications. Resuming the
two saves reproduced 5,333 and 7,235 ticks respectively.

## All 32 Low starts

The [second table](results/classic_workforce_zoneother.csv) completes
the earlier block on seeds 536–551. It includes four pilots
that used the scheduled seat. Seeds 543 and 546 were played
again in the other seat. The two sets of 16 have no games in
common. Only the second set of seeds, 552–567, was new when
the rule was selected. See the [job counts](results/classic_workforce_zoneother_labor.csv),
[orders and receipts](results/classic_workforce_zoneother_trips.csv)
and [spending](results/classic_workforce_zoneother_spend.csv).

In 18 of the 32 pairs, every tick matched. In the other
14, Classic issued 402 accepted orders for 320 workers.
All 402 original walks intersected a recent evacuation
circle. These workers still chose a tree close to a drop
site. The changed rule additionally checked the trip to
the tree from the worker's current position. The first
windows last five minutes or until the common cutoff.
Two of the 30 workers had only 99 seconds on seed 550.

| Across both blocks | Ordinary tree | Nearby tree |
| --- | ---: | ---: |
| First batch returned wood before another order | 7/30 | 15/30 |
| Wood returned before another order | 165 | 405 |
| Any resource returned during those windows | 18/30 | 26/30 |
| Same workers lost during those windows | 2 | 4 |
| Town deposits in those windows | 42,383 | 43,144 |
| Land combat deaths in those windows | 53 | 101 |
| Wins / losses / time limits | 3 / 7 / 22 | 3 / 6 / 23 |
| Bronze / Dark / Middle or later | 24 / 19 / 16 | 23 / 21 / 16 |
| On-map losses before first delivery | 661 | 599 |
| Land losses / killed by opponent | 3,498 / 2,873 | 3,532 / 2,948 |
| Fishing boats / military / buildings lost | 490 / 5,094 / 1,856 | 496 / 5,111 / 1,805 |
| Own / opposing army at cutoff | 1,404 / 2,067 | 1,482 / 1,974 |
| Military exchange | +15,340 | +27,030 |
| Deposits / excluding wood | 2,711,590 / 1,933,522 | 2,696,409 / 1,917,349 |
| Opponent deposits | 3,227,163 | 3,242,987 |

The first workers returned more wood on six maps and
the same amount on the rest. The town gained 761 in
deposits during the first windows, 675 of it wood. The
48 additional combat deaths in town include at least 44
outside the first batch, even counting all four nearby
cutters who died as combat losses. That comparison alone
cannot establish why other workers died.

By the common cutoffs, 549 had saved 195 land citizens
and 567 had lost 202 extra. On 539 ordinary Classic
reached Bronze at 132:52 and the nearby rule was still
in Copper at 150 minutes. On the 23 maps where both got
to Bronze, it came earlier once, later three times and
at the same time on 19. The larger army and better early
deliveries justify keeping the experiment reproducible.
The loss of nonwood production across eight towns and the
missed Bronze on 539 leave the default unchanged.

[Reproduction and build checks](CLASSIC_RESERVE_TESTS.md#completing-the-32-wood-comparisons)
cover the additional games and a second update to Sim.
Repeating 549, 555 and 560 on `2e1867c3c2` reproduced
31,632 full-game tick samples and 255,235 log lines after
excluding save notifications. All 18,112 continuation
samples matched the corresponding full games.
