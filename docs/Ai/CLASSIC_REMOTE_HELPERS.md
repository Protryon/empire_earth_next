# What brings citizens to a fight at a distant wall?

The [Granary retry](CLASSIC_GRANARY_RETRY.md) got food flowing
earlier in a rematch of game three. Nine citizens died far from
home after orders to other building sites. That raised a separate
question. When should Classic send another repairer from town?

## How to read a change

Start with the intended action. Did Classic find a build site,
start the job, finish the building and actually receive food there?
For repair orders, check the destination, what Classic knew before
sending someone, who got hit, and what happened to the building.
Then check total food, metal, income, losses, army strength and
progression. Keep a useful change when the evidence for the harm
points to a separate problem. If the change itself keeps sending
people into fire or leaves food production stranded, tackle that
mechanism. A difference at the end of a match cannot identify the
cause by itself.

## Deaths after repair orders

We [counted the changed seat](results/classic_crew_losses.csv) in each of
the 16 Low games with the retry, seeds 504–519. Here we use the
entire game. Paired comparisons elsewhere stop at the last shared
sample. Of 1,481 identified combat deaths of land workers, 440
were at least 25 tiles from home. The last accepted order before
contact was to gather in 189 cases, repair in 174, attack in 38
and build in 18. We look past consecutive recalls, keeping stops
and ordinary moves. The remaining 21 include other orders and
missing histories.

* In **173 of 174** repair cases, contact came within three
  minutes of the order. In **107**, an enemy had hit the building
  less than 30 seconds before the order.
* We matched 126 repair targets to subsequent building loss
  records by ID. Of these deaths, **90** followed orders to walls
  or gates and **94** occurred within six tiles of the target.
  These are overlapping counts. For the other 48 we have no
  matching building record. A missing record cannot establish
  whether the building survived.
* Seeds 506 and 518 account for 123 of the 174. On 506, 92 of
  118 distant casualties followed repair orders. On 518 it was
  31 of 47. We kept 505 and 511 as additional checks. Each had
  nine, mostly at other kinds of buildings.

The [reader](../../tools/classic_ai/pilots/recovery/crew_losses.py)
uses the original building ID even after a recall. The worker
history records `site` for a construction job at contact and
`site_before_recall` for an interrupted one. A recent order is
evidence of a trip, with no guarantee that the citizen got there.
Neither a builder's assigned destination nor the attacker's
location is a substitute for the citizen's position.

## One hit point can mean a new site or a stalled one

The regular construction pass checks for missing builders every
120 seconds. The civilization manager can separately send the
nearest reachable idle citizen every 31 seconds to each non-farm
building under 80% health. All the repair tests below change only
the latter. They leave the original builder and the construction
pass intact.

[Immediate local help](../../tools/classic_ai/pilots/recovery/localhelp.patch)
requires these extra helpers to be within 12 tiles when an
unfinished site has one hit point beyond 24 tiles from town.
This starts in Copper outside Deathmatch. From the 83:08 save
the simplified rule matched the earlier
[positive test](CLASSIC_GRANARY_RETRY.md#controlling-for-earlier-decisions)
on every one of the 2,587 replay ticks. It cut land worker
losses from 55 to 21 and gained 5,523 deliveries through minute
120. That result depends on what had already happened.

### Starting from Prehistoric

In a [fresh High rematch](results/classic_crew_high.csv) on 1323416794
the first omitted order at 49:09.024 was a trip by citizen
33554697 to Settlement 33554656, 50 tiles from home. The worker
got a gather order 7.151 seconds later in the test. Both games
eventually removed that Settlement at one hit point. The first
different tick was 49:09.649. We cannot attribute the entire
subsequent battle to the fate of this one building.

| Second seat at 120 minutes | Current | Local help on all distant foundations |
| --- | ---: | ---: |
| Bronze | 81:16.010 | Still Copper |
| Land workers lost / left | 102 / 96 | 188 / 39 |
| Distant combat deaths | 38 | 72 |
| Distant deaths following repairs | 20 | 42 |
| Workers gathering, including boats | 82 | 20 |
| Deposited food | 19,547 | 15,644 |
| Deposited gold / iron | 4,350 / 6,630 | 2,525 / 3,312 |
| All deposits | 51,857 | 37,741 |
| Military exchange | +805 | +1,750 |
| Net advantage from deliveries | −60,324 | −70,602 |

[Granary receipts](results/classic_crew_high_sites.csv) show that both
versions placed a five-plot site that received no food. The
control lost 33555134 at (43,45) 18:08.757 after starting it.
The test lost 33555448 at (73,48) after 27:41.151. Both still had
one hit point. **Keep the broad restriction experimental.** Even
its target measure, deaths after distant repairs, got worse in
the fresh game. The stronger military exchange did not compensate
for losing most of the workforce.

## What happened to the Bronze payment?

The local-help game requested Bronze at 57:01.979. An
`epoch.advance` message is a request. The payment appears in
`cp spend`, and the new epoch appears later. At 79:00.065 the town
held 2,663 food, 1,322 gold and 1,269 iron. It needed 51 more iron.
A danger recall took the last six iron miners. With nobody
assigned to a missing resource, the AI released the reserve
and paid for **47 recruits** in the same update. The receipts
used 2,340 food, 230 wood, 1,295 gold and 1,265 iron. The first
subsequent iron deposit came 938.961 seconds later.

We checked the next purchase separately, using the same
72-minute save from this game. All three tests limit non-citizen
training while the full Bronze cost is reserved, a metal is
short and unstaffed and the advance is pending on a land map
outside Deathmatch. They leave citizen training and research
alone. Existing orders keep running. The existing
[Stone rule](../../data/ai/classic_lua/units.lua) and
[earlier Copper experiments](CLASSIC_RETREATS.md#what-the-training-queues-looked-like)
used different exceptions for classes of units.

* `freehead` fills free producers. `nexthead` allows one extra
  unit waiting behind the one in production.
* `closehead` uses free producers while the stock covers at
  least 90% of each resource needed for Bronze. Once a purchase
  puts the town below that threshold, the restriction can lapse.

| [Through 90:30](results/classic_crew_reserve.csv) | Current spending | Free producers | One waiting | Only near the price |
| --- | ---: | ---: | ---: | ---: |
| Purchases at 79:00.065 | 47 | 7 | 12 | 7 |
| Seconds to next iron deposit | 939 | 393 | 642 | 647 |
| Land workers lost | 43 | 56 | 32 | 27 |
| Gathering at cutoff | 38 | 62 | 116 | 121 |
| Deposited food | 2,510 | 3,100 | 2,609 | 2,925 |
| All deposits | 8,409 | 8,580 | 8,891 | 8,675 |
| Military exchange | −580 | +4,280 | +570 | 0 |

No version had reached Bronze. The control's next deposit time
uses its longer run. The 121 gatherers in the last column
included **97 on wood and just 12 on food** at the last nearby
AI report. The AI saw the completed vacant plots as unsafe
and counted the unstarted Granary against its expansion limit.
A bigger active workforce alone says little about whether the
town can afford another army.

### Did the army hold through minute 120?

We checked that every run shared the corresponding shorter
run's entire tick history before comparing the [longer results](results/classic_crew_reserve_full.csv).
The losses and income count the interval beginning at the save.

| At 120 minutes | Current spending | Free producers | One waiting | Only near the price |
| --- | ---: | ---: | ---: | ---: |
| Land workers lost / left | 141 / 39 | 130 / 45 | 91 / 86 | 182 / 4 |
| Workers gathering | 20 | 47 | 95 | 7 |
| Military lost / left | 70 / 4 | 101 / 5 | 81 / 20 | 101 / 1 |
| Deposited food | 4,239 | 5,060 | 7,379 | 4,677 |
| All deposits | 15,604 | 15,763 | 24,483 | 23,911 |
| Military exchange | +950 | +4,550 | +1,565 | +3,270 |
| Net advantage from deliveries | −56,610 | −48,027 | −38,919 | −41,826 |

All were still in Copper. The single waiting recruit gave the
best result for the surviving workforce, food and army size.
The 90% rule left only four land workers, even though it
collected 8,307 more resources and had a better exchange than
the control. The enemy still outnumbered even the strongest
surviving force 128 to 20.

### Two gold withdrawals on a Low map

On 517 we could test the same spending rule in the current AI
without the broad local-help experiment. The two positions come
from the same game. Starting each from its own save isolates the
later purchase from the earlier decision.

At 60:09.935 the town was 619 gold short. In the
[first window](results/classic_crew_metal_early.csv) the 90% test matched
every tick of the control. With one recruit waiting Classic
paid for 18 instead of 20 in that update. It had eight more land
workers by minute 72 but eight fewer military units and a 1,260
worse military exchange.

At 86:17.426 the militia withdrew the last six gold workers. The
town was just 39 gold short. It paid for 39 recruits 741 ms
later and had one gold left. The following
[21-minute comparison](results/classic_crew_metal.csv) begins at 84 minutes.

| Through minute 105 | Current | Free producers | One waiting | Only near the price |
| --- | ---: | ---: | ---: | ---: |
| Purchases in that update | 39 | 8 | 16 | 8 |
| Gold left after the batch | 1 | 816 | 191 | 816 |
| Land workers lost / left | 92 / 141 | 99 / 134 | 51 / 183 | 84 / 151 |
| Workers gathering | 76 | 136 | 92 | 158 |
| Military left | 21 | 31 | 11 | 37 |
| Food delivered | 4,958 | 5,188 | 4,863 | 5,808 |
| All delivered | 14,663 | 15,358 | 14,957 | 15,213 |
| Military exchange | +915 | +940 | +940 | −155 |

All four stayed in Copper through minute 105. Limiting the
prepaid queue changed the immediate bill and left more citizens
in the one-waiting case. It did not ensure another full delivery
from the missing resource before the next large purchase.
An advance needs the three balances at once.

[Reproduce both withdrawals](CLASSIC_SUPPLY_TESTS.md#two-gold-withdrawals-on-517).

## Timing the next repair

The [earlier wall test](CLASSIC_OUTPOST_REPAIRS.md) relied on
enemy influence. Here we test two more specific warnings. In both
cases the manager can still send a worker already within 12 tiles
of the job. We apply the distance check only beyond 24 tiles from
town, starting in Copper, outside Deathmatch.

1. `wallwatch` remembers the last 24 citizen deaths with a killer
   and a known hit position from the preceding ten seconds. Only
   deaths within six tiles in the last two minutes count. The
   location comes from the last hit the AI observed while the
   citizen was alive. A lethal first strike may leave no such
   observation. The probe records a repair choice without changing
   it. `riskwall` acts on that information for walls and gates.
   `riskarea` covers all buildings eligible for extra repairs.
   `riskguard` covers them only if no friendly soldier is within
   ten tiles of the building.
2. `hithelp` reacts to a hit on the building itself in the last
   30 seconds, even before anybody dies. The observation comes
   from the AI's building damage event. Each repair pass consumes
   the preceding interval of observations.

### Results from minute 110 to 150

On 506 and 518 the observer matched 5,614 resumed ticks plus
the two initial checkpoint records. It flagged 89 help orders.
Of these, 86 were at wall sections, two at gates and one at a
guard tower. These are choices the AI made when running without
restrictions. A flag does not imply a death or an order blocked
in a different match.

Here are [worker histories](results/classic_crew_replays-jobs.csv) and
[whole-town results](results/classic_crew_replays.csv) for four saved
positions, including 505 and 511. Each row sums the tested
seats only. Death counts in the first three columns require
identifiable combat deaths. The fourth column includes all
land worker losses.

| Policy | Distant deaths | After repairs | After repair of a recently hit building | All land workers lost | Walls and gates lost | Completed buildings lost |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Current | 137 | 105 | 76 | 483 | 25 | 97 |
| Walls and gates | 87 | 49 | 37 | 433 | 25 | 117 |
| All sites after a death | 103 | 39 | 29 | 435 | 25 | 131 |
| Unguarded after a death | 96 | 39 | 29 | 409 | 25 | 142 |
| After the building was hit | 81 | 35 | 3 | 430 | 29 | 133 |

| Change vs current | Workers left | Gathering | Military lost | Buildings lost, including foundations | Food delivered | All delivered | Enemy delivered | Military exchange | Net advantage from deliveries |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Walls and gates | +4 | +30 | −11 | +53 | +649 | +2,516 | −3,078 | −710 | +5,984 |
| All sites after a death | +19 | +95 | −15 | +57 | −3,370 | +9,849 | −10,017 | +1,805 | +22,721 |
| Unguarded after a death | +19 | +90 | −11 | +70 | −2,725 | +11,802 | −9,730 | +715 | +24,697 |
| After the building was hit | −60 | −175 | +19 | +94 | −9,682 | +12,572 | −3,091 | +930 | +20,618 |

Waiting for the building itself to take a hit was very effective
at reducing deaths after such orders. The loss of active workers
and food is large enough to investigate separately. On 511 the
town ended with 132 fewer workers gathering. Counting wood and
other deliveries together concealed that setback.

### Did the walls hold?

The wall-only rule left the entire 505 and 511 replays
unchanged. On 506 and 518, it cut distant deaths after repair
orders from 88 to 32. It also cut total land losses by 50.
The same number of walls and gates fell on those two maps, 20
each way. But **the time they fell changed**. On 506 seven wall
or gate sections fell in minutes 120–130 against two in the
control. On 518 three fell in those minutes against zero.

The extra 53 building losses include 33 unfinished structures.
Of the increase, 42 came in the final ten minutes. On 506,
36 of the 39 buildings lost in that interval were at least 25
tiles from town. In that match food fell by 1,994. On 518 it
rose by 2,643. The timing is consistent with an earlier breach
but cannot prove what caused a later farm loss. The only verdict
possible from these saves alone is that Classic can prevent a
large fraction of the repeated trips. Games from Prehistoric can
test the effect of giving up repairs earlier in the match.

## Fresh games with fewer distant helpers

Two rules went back to Prehistoric after the shorter tests. Both
retain the original builder and regular construction check. They
limit the extra 31-second pass after a nearby citizen death.
`wallcrew` applies to distant walls and gates, `covercrew` to
distant buildings without a friendly soldier nearby. These are
selected examples with a high number of repair deaths in at
least one arm. The two groups overlap and should stay separate.

| [Wall test](results/classic_wall_open.csv) | [Distant deaths after repair](results/classic_wall_open-jobs.csv) | Of those at known wall or gate targets | Change in all land losses | Change in buildings lost | Change in food | Change in all deposits |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 506 | 92 → 27 | 63 → 3 | −45 | +15 | −2,107 | −1,234 |
| 518 | 31 → 10 | 20 → 9 | −16 | +12 | +2,643 | +4,175 |
| 515 | 8 → 29 | 2 → 2 | −76 | −118 | +11,208 | +8,993 |
| 517 | 7 → 11 | 3 → 8 | +44 | +19 | +3,821 | +2,782 |

The difference in **documented wall targets** was 88 → 22.
Unknown targets went from 36 to 36. A site can remain unknown if
it survives, so we also count *all* repair targets, 138 → 77.
The largest fall in total losses came on 515, where known wall
deaths were unchanged. On 517 most of the increased losses
occurred closer to home. The change in total deaths by itself
overstates both the success on 515 and the harm at the wall on
517. Keep testing the wall rule. We still need to know whether
the sections buying response time are the ones abandoned early.

The [broader rule](results/classic_cover_open.csv) cut
[distant deaths after repair](results/classic_cover_open-jobs.csv)
from 141 to 62 across 505, 506, 511 and 518. On 506 it cut that
count from 92 to 43, but 23 more land workers died in total.
There were 41 active gatherers left against 204. Every map lost
more buildings and the group delivered 11,725 less food.
Keep this version experimental. Its test of defensive cover
does not tell us the value of completing a particular building.

### The army after the breach

In the wall test on 506, Classic stopped buying soldiers at
128:12.380. At 128:17.510 it requested Middle Age. Both safe
iron sites still had six workers apiece. In the final minutes
Classic had no armed land force despite other units in its
military count. At the end it had 8,926 food, 2,214 gold and
1,676 iron. The price was 3,828 food and 1,914 of each metal.

The [observer](../../tools/classic_ai/pilots/recovery/bankwatch.patch)
found an affordable soldier, a request, an idle producer, a stronger
nearby enemy and an active reserve that blocked the purchase.
This includes composite bowmen and cataphracts needing gold and
barbarians and Vikings needing iron. Repeated checks can refer to
the same soldier. From 110:00, the observer matched the unmodified
replay on all 2,807 ticks.

A [one-time group](results/classic_guard_506.csv) tried up to six
requested troops per age at idle producers when the armed land
force was empty. Total cost was capped separately by each
resource delivered during the preceding 60 AI updates. This
changed the replay immediately in Bronze and paid for a phalanx
and a short sword. Later it paid for two barbarians and a
composite bowman. The group ended with zero strength again,
65 more land losses, 118 fewer active gatherers and 13,537 fewer
deposits. This tests a purchase rule across both ages. It cannot
tell us how sending a specific defender in the final minutes
would have affected the outcome.

### One waiting recruit on 517 from Prehistoric

In the [full 517 comparison](results/classic_nexthead_open.csv) the
first change at 60:09.935 was 18 accepted training receipts
against 20. The town spent 60 less food and 60 less iron that
step. It paid for Bronze at 80:52.925 and reached it at
**82:26.519**. The control remained in Copper through minute 150.
At the end 166 workers remained against 42, including 74 actively
gathering against 40. Food rose by 13,631, total deposits by
16,271 and the cost of military losses relative to the enemy
worsened by 3,020. There were 42 extra land losses. Identified
combat deaths within 12 tiles fell from 134 to 11, while those
at least 25 tiles away rose from 68 to 147. This is a promising
case for controlling prepaid queues. It is one game and includes
a substantially longer stretch with a large workforce exposed.

[Reproduce these trials](CLASSIC_SUPPLY_TESTS.md#full-games-with-a-different-repair-or-recruitment-rule).
