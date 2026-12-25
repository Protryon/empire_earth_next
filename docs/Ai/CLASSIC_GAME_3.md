# Classic against the player on Continental 1323416794

The third playtest used `6f249e5364`, Medium, Small, High starting
stock and a Prehistoric start. The player took Expansionism and the
six spear bonuses. Classic played Byzantine Rome with the normal
Classic vision and garrison rules and no resource cheats. The player
won. Classic reached Bronze 171 seconds behind, but spent almost
all its food and both metals on the advance while the player was
destroying the food supply.

The [follow-up](CLASSIC_SINCE_GAME3.md) separates the effect of
the script changes from the difference between simulation builds.

| Reached | Player | Classic | Gap |
| --- | ---: | ---: | ---: |
| Stone | 18:59 | 19:57 | 0:58 |
| Copper | 43:36 | 47:43 | 4:07 |
| Bronze | 72:40 | 75:32 | 2:51 |

Times are rounded independently. In the [second playtest](CLASSIC_AI_CAMPAIGN.md#earlier-changes-after-the-second-playtest)
Classic reached Copper 651 seconds behind and never made Bronze.
The maps and play differ. That comparison does not isolate a code change.

## What the notes caught

* **Defense and the surprise raid.** Classic sent four seven-unit
  Stone parties and recovered seven, seven, seven and four. The last
  went for `(57,89)` at 36:31. The player recorded no unit or building
  losses in the samples covering it. The suggestion to commit more
  troops has a cost. The player hit a foraging group 118 seconds
  after the last party ended.
* **The reversal at 43:58.** The AI had repeatedly withdrawn workers
  to `(57,31)`. At 43:32.761 it assigned three of the eventual victims
  back to patch 309. Two died on forage at `(61,34)` at 43:44 and
  43:47, one already moving. The third died in retreat at `(58,32)`
  at 43:55. At 43:59.150 Classic sent **41 workers** to `(73,66)`.
  That move came after these deaths. No further on-map citizen combat
  death was logged before Copper, but only 38 of 81 workers were
  gathering in the 44-minute sample. Classic was still in Stone.
* **Farm placement and staffing.** The first two Granaries planted
  eight and six fields. The next four planted five, four, five and
  five. The player planted eight, seven, seven and eight. At 68:00,
  Classic staffed 18 of 20 completed fields. At 70:30 that was four
  of 20. The first two Granaries fell at 74:11 and 75:37. At 76:00
  Classic had four staffed fields, five complete but unstaffed and
  five incomplete. The player staffed all 30. A new Granary normally
  waits at four unfinished farms. The economy also rejects farms in
  danger or close to enemies. The log does not identify the individual
  checks that failed for each plot.
* **No naval response.** The player ordered two Copper battleship
  galleys at 55:41 and 55:54. They killed ten fishing boats between
  60:41 and 62:02 and two more later. All 15 accepted ship training
  orders from Classic were for fishing boats. The `army.naval` line
  at 69:54 was a plan for two ships. It had zero ships assigned.
* **The last stand.** Combat took the last land citizen at 86:51.010.
  Classic had 16 food, one built Capitol, one built Town Center, two
  fishing boats and no army. The last paid citizen order was at 85:55.
  The [recovery rule](../../crates/ee_sim/src/units/players/game_over.rs)
  checks whether the town can already pay for a citizen. Fishing
  boats do not sustain the player under this rule, even if they can
  still deliver food. The trace includes both buildings in
  `towncenters=2`. The building removals at 90:24 belong to cleanup.
  There is no recorded victory-check reason. The state is consistent
  with defeat for lack of recovery. No victory rules were changed.

## The ten-minute timer sent the last guard out

At 57:01.747 Classic requested a regular attack with 52 places in
the land group. It assembled ten soldiers. The [early departure
rule](CLASSIC_ATTACK_TIMING.md#what-the-attack-groups-actually-did)
needs 12, so it waited until the ordinary ten-minute deadline.
At 67:00.929 group 14 was at `(51,24)` defending home at `(52,24)`.
The three remaining units in group 12 were at `(45,49)`.

At 67:02.929 group 14 received an attack order targeting `(70,67)`.
At 68:00.945 the log puts it in combat at `(61,50)` with nine men
left. From 67:59.406 through 68:14.995 the player's Spearmen killed
ten Spearmen in that area. The player's 30-second samples show no
military losses in that exchange. The three Simple Bowmen died at
`(61,50)` or `(61,51)` by 69:46.666. The defense deployments at
68:18, 68:42, 69:06 and 69:30 did not restore a guard at home.

This was a regular attack. The pause on new raiding parties after
an evacuation does not apply here. The [earlier test of delaying
an attack](CLASSIC_ATTACK_TIMING.md#finishing-a-fight-at-the-deadline)
required a group to be in combat. Group 14 was waiting at home
when the order went out. [Holding a few of these soldiers near
town](CLASSIC_GUARD.md#what-if-the-attack-runs-out-of-time)
helped on two fresh maps but cost an entire workforce on a third.

## Who actually withdrew?

[Partial evacuations](CLASSIC_TARGETED_RETREATS.md#which-workers-leave)
were live. Of 88 militia withdrawal decisions, 25 tested individuals
and 21 of those reduced the group. The filter selected 359 of 877
worker appearances. Two decisions required no move. Across all sizes
there were 86 accepted moves selecting 951 workers including repeats.
Of 157 on-map citizen deaths credited to the player, 148 occurred
while moving. A militia withdrawal was the last accepted command
before contact for 124 and before death for 146. A command can
precede a fatal hit without causing it.

The [tower deaths after a militia attack](CLASSIC_FARM_JOBS.md#a-pursuit-after-a-single-hit)
on map 456 in self-play have a different explanation. In this
playtest all seven `militia fight` announcements listed zero
citizens. None of the 157 combat victims was fighting at the
start of the recorded contact.

From 81:40 onward, 109 citizens died in combat. For 79, the last
command before contact was a militia move toward `(47,52)`, the
drop point of the Settlement at `(46,51)`. This site is outside the
24-tile home area. The table counts those orders and their linked
victims. No worker is credited twice for the same death.

| Orders toward (47,52) from 81:40 | Moves | Linked deaths |
| --- | ---: | ---: |
| Filtered, at least 20 still leaving | 7 | 29 |
| Filtered, fewer than 20 leaving | 6 | 17 |
| No individual check | 17 | 33 |

The 30 moves selected 468 workers counting repeats. Only the first
seven meet the size criteria for the [later destination check](CLASSIC_RETREAT_DESTINATIONS.md).
They might have had an alternative. We cannot tell how many would
have been redirected from these logs. Even that check keeps the old
destination if it points away from the raiders and is reachable.

From the first Copper sample at 48:00.009, 349 of 788 worker
selections [repeated the same destination](CLASSIC_RETREAT_ORDERS.md)
within 12 seconds and 178 changed it. Among the 146 on-map combat
deaths from that sample onward, 73 workers had a repeat as their
last recorded command before contact.

The [order history](CLASSIC_RETREAT_ORDERS.md#orders-back-to-the-original-destination)
also identifies 32 workers sent to the outpost, home and back
toward the outpost in at most 14 seconds. All 32 died to Phalanxes
while moving. At the time there were 20 to 36 raiders in range and
at most one soldier available for a militia response.

## Why the economy failed before the last evacuation

Classic committed to the Bronze reserve at 54:15, paid at 74:24
and finished at 75:32. The reserve was 2,640 food and 1,320 each
of gold and iron. In the 24 samples after the first ten boat losses
and before payment, 16 had the 125 wood and 125 iron of a Fire
Galley at base prices. None had an extra 125 iron above the reserve.
In all 25 subsequent samples through 86:30 the stock was short of
the raw cost. This is evidence for an earlier response. It cannot
tell us exactly which ships were unlocked, whether a Dock was free
or whether an order would have succeeded.

At 70 minutes Classic had no army and 2,689 food. At the sample
just before Bronze it still had no army and only 34 food. At 81:00
it had 79 workers on wood, six on food, six on gold and five on iron,
and held 2,951 wood and 46 food. Most workers were still gathering.
Protecting food production and keeping enough defenders to hold it
are separate problems from the final repeated flight.


I repeated the map initialization with the same seed, size and
resources and printed `ai.tuning()` for both seats. The result
was `island=false planets=false water=3634`. The [dedicated
fleet](../../data/ai/classic_lua/sea.lua) guards fisheries only on
island or planet maps. On Continental the [ordinary ship
maintenance check](../../data/ai/classic_lua/army.lua) still runs
because there are more than 50 water tiles. Its two requests,
at 69:54 and 86:02, each had two slots and no ships. The first
came almost eight game minutes after the tenth boat was sunk.
The map rule helps explain the lack of a dedicated response.
It does not prevent a Continental AI from producing warships.

The [exploration manager](../../data/ai/classic_lua/explore.lua)
also asked for a War Raft at 21:12 and a Copper Frigate at
48:02. Neither request became a paid training order. There was a
short window to react before the attack. Six consecutive stock
samples from 56:00 through 58:30 covered the raw wood and iron
price of a Fire Galley, which takes 72 seconds at the listed
rate. All five samples from 59:00 through 61:00 were below 125
wood. That would make a response starting with the first boat
loss at 60:41 particularly difficult.

The [fishing audit](../../tools/classic_ai/fisheries.py) finds 13
Stone fishing boats and two Bronze fishing boats ordered. Twelve
boats were sunk by the player's galleys, one by a tower and two
were removed at cleanup with no killer recorded. The normal log
does not have per-boat deposit events, so the exact food income
from the fleet is unknown.

### What the town could buy after the last guard left

Group 14 got its attack order at 67:02.929 during the Bronze
reserve. The payment went through at 74:24.180. Sum the accepted
quantity `n` on the [training receipts](../../tools/classic_ai/recovery.py)
for seat two. These counts represent additions to a queue.
They cannot establish how many soldiers finished or fought at home.

| Accepted orders and half-minute observations | After departure until payment | After payment through the fight |
| --- | ---: | ---: |
| Citizen / fishing boat orders | 23 / 1 | 23 / 2 |
| Soldiers queued | 2 | 16 |
| Samples with zero army | 9 of 14 | 13 of 25 |
| Stock covers a Spearman at base price | 14 of 14 | 2 of 25 |
| Stock covers a Simple Bowman at base price | 14 of 14 | 6 of 25 |

A Spearman costs 30 food and 30 iron, a Simple Bowman 40 wood
and 30 gold at [base prices](../../data/db/dbtechtree.csv). None
of the 14 earlier samples had the price of either unit *above*
the reserve for the resources it uses. The 14 samples are
snapshots. The AI did pay for two Simple Bowmen between samples,
at 73:27.180 and 73:29.180. Gold stood at 1,323 after the second
order. The [budget check](../../data/ai/classic_lua/units.lua) also
has exceptions for missing gatherers. This does not prove that
the reserve blocked a specific request.

After payment Classic queued seven Simple Bowmen, three Chariot
Archers, two Javelin Throwers, two Spearmen and two Short Swords.
Twelve of the 16 used wood and gold at list prices. The town's
large wood stock could not cover a shortage of gold. Even with
23 citizen orders during that interval, 13 of the 25 samples
showed no army.

The [production follow-up](CLASSIC_PRODUCTION.md) found an
additional delay in an AI rematch on this map. Two soldiers
waited on the same Barracks despite a second one being idle.
The playtest log does not record both queues at purchase time.

The first interval starts at 4,022,929 ms. Both exclude their
upper bound. Use the player's original log and run from the
repository root.

```bash
python3 -I - <<'PY'
from collections import Counter
from pathlib import Path
import sys
sys.path.insert(0, "tools/classic_ai")
from recovery import accepted_train, game_log
p = Path.home() / "game-3.log"
samples = game_log.read(p)[2][2]
for start, stop in ((4022929, 4464180), (4464180, 5211010)):
    orders = Counter()
    for line in game_log.path_lines(p):
        entry = accepted_train(line, 2)
        if entry and start <= entry[0] < stop:
            orders[entry[1]] += entry[2]
    interval = [s for t, s in samples if start <= t < stop]
    stocks = [tuple(map(int, s["stock"].split("/"))) for s in interval]
    print(orders, sum(int(s["army"]) == 0 for s in interval))
    for bank in ((0, 1320) if start == 4022929 else (0,)):
        spear = sum(f >= 30 + 2 * bank and i >= 30 + bank for f, w, s, g, i in stocks)
        bow = sum(w >= 40 and g >= 30 + bank for f, w, s, g, i in stocks)
        print(start, bank, len(stocks), spear, bow)
PY
```

### Why there were 79 woodcutters

At 80:00, Classic reported nine complete farms, four staffed
and five unfinished. Its demand calculation 2.329 seconds later
asked for **six food, 15 wood, zero stone, six gold and zero iron**
out of 97 gatherers. That leaves 70 outside the targets. The
[assignment fallback](../../data/ai/classic_lua/econ.lua) tries the
minerals and wood, and excludes food. Wood can therefore take far
more than the 15 places in the plan. The 80-minute sample had 77
people on wood, six on food, six on gold and five on iron.

The demand check reported zero available fields. A worker with
a gather order counts as staffing a field even when walking.
The available-field check skips occupied plots, recent hits and
nearby enemy influence. Five unfinished fields also exceed the
cap of three for requesting an extra Granary. The log does not
separate those checks for individual plots or say whether a
new site would have been viable.

The start line for seat two records `sees_all=1`. Classic uses
[live enemy influence](../../crates/ee_sim/src/ai/units_world.rs)
through fog in this mode. An armed unit in the surrounding
regions can block a field it cannot actually hit. The Lua
fallback that remembers mobile threats for three minutes is for
limited vision. The recent-hit areas and the mine warning below
can still outlast an attack with either setting.

The capacity calculation also skips mines in enemy influence.
At 76:32 and 77:02 Classic had enough demand to use gold but
requested **zero** gold and iron jobs. By 77:32 it requested
six gold and two iron. At 78:00 and 78:30 iron was unstaffed.
At 79:00 five workers were on iron. The job targets, current
gatherers and accepted orders have different update times.

In [an AI match on another map](CLASSIC_LIVE_THREATS.md) the
capacity check counted dead elephants as threats, suppressing
both gold mines. Requiring positive HP fixed that case. The
log of this playtest does not identify the units counted at
each site. It does show [which fields were under recent attack
warnings](#which-farms-were-unsafe) and
[when mine crews withdrew](#where-the-miners-went).

### Why did workers keep changing farms?

Before the Bronze payment the AI sometimes reassigned a new
farmer as soon as the economy had run twice. Across this game,
62 accepted gathers targeted 21 of the 33 known farms. Of those orders,
33 ended in militia withdrawals, 22 in explicit stops, four in
construction, two in other danger recalls and one in another
gather. Fifteen of the stops moved 11 different workers directly
to another farm. **All 15 came exactly 20 seconds after the
assignment.** At 61:51.747 worker 33554686 was sent to (57,39).
Twenty seconds later it was sent to (55,39), then (61,39) and
then (65,37), all within a minute.

We reproduced this timing on a [saved position](CLASSIC_FARM_JOBS.md#why-the-next-job-looked-like-wood).
The engine reports the [worker's resource type](../../crates/ee_sim/src/ai/units_host.rs),
which can still describe the previous cargo. Classic normally
corrects that value using the target's `kind`. Only [neutral
resources](../../crates/ee_sim/src/ai/units_bind.rs) have that field.
A player-owned farm has a building type instead. As a result,
the economy could put a farmer back on the wood list during
the next ten-second assignment pass. A second pass would see
too many woodcutters and remove the new farmer.

The human log lacks the internal job lists. The order pattern is
consistent with this bug. It ended before the critical shortage.
After the Bronze payment, five farm assignments ended in militia
withdrawals and one in construction.

### Which farms were unsafe?

At 79:57.129 the militia sent one soldier to `(62,38)` and ran
two citizens home. At the next demand calculation, only 5.2
seconds had passed. In the [playtest code](../../data/ai/classic_lua/militia.lua)
a retreat like this creates a zone for 30 seconds. Even when
the order to flee is selective, the economy excludes new jobs
within ten tiles. This confirms an exclusion for **four of the
five empty complete plots**. The fifth, at `(56,29)`, is more
than ten tiles away. It also saw nearby fighting, but a hit by
itself does not establish a zone.

| Granary | Plots at the 80-minute check | Hits within ten tiles per plot in the last 30 seconds | Plots inside the known zone |
| --- | --- | --- | ---: |
| (59,15) | 4 complete, 4 staffed | 0 each | 0 |
| (69,36) | 1 complete, empty | 2 | 1 |
| (58,31) | 4 complete, empty | 14–16 | 3 |
| (43,45) | 5 unfinished | 0 each | 0 |

Positions come from later farm loss records, including the
defeat cleanup. Their counts and build states agree with the
80:00.004 census. The four matching gather orders were still
open at 80:02.329. No new Granary appeared between this sample
and cleanup. The hit counts include any friendly victim and
overlap between plots. They are neither casualty counts nor
proof that every other field was safe.

The fifth field, 33554952 at (56,29), had a second possible
reason to stay empty. The playtest ran with `sees_all=1`. The
[armed enemy check](../../crates/ee_sim/src/ai/units_world.rs) on
Continental first requires positive enemy influence. It asks for
nine tiles each way, then tests units from **all intersecting
[three-tile regions](../../crates/ee_sim/src/combat/regions.rs)**.
The [map](../../crates/ee_game/src/gamecpp/map.rs) puts this field's
query at x=45–65 and y=18–38. There is no final distance test.
The player's catapult 16778193 was at (59,38) at 80:01.029,
1.300 seconds before the check. Its offset of three by nine puts
it on the boundary. It hit a target at (57,31) at 80:05.879 and
was hit at (59,38) again at 80:19.254. The AI reported no available
completed fields. The log has neither the weapon's exact position
at 80:02.329 nor the per-field rejection reason. The weapon is
a plausible explanation, separate from the confirmed retreat zone.

```bash
rg '^EE-AI (4796329 p2 .*siege.respond target=16778193|4802329 p2 .*demand t1|48[01][0-9]{4} p[12] combat .*\b16778193\b)' ~/game-3.log
```

The construction queue had a different problem. From 74:46.180
through 84:18.410 it sent **17 citizens on 19 accepted orders**
to the same foundation, 33555016 at `(41,47)`. It was still on
one hit point at cleanup. None of the adjacent four plots got
a repair order. In this build the [queue](../../data/ai/classic_lua/build.lua)
took the first untouched plot without the economy's field check.
The economy had a separate path for idle builders.

The next event was a militia withdrawal 11 times, another
danger recall six times, a different repair once and death once.
15 of the 19 assignments ended within 30 seconds. Two builders
had been assigned to iron. One left 301 at 74:46.180. The other
left 308 at 78:54.329, just two seconds after the gather order.
A worker assigned to bush 309 was redirected in the same update.
Fourteen builders died within a minute of at least one order.
These deaths happened during a sustained attack. They cannot
all be attributed to the trip.

### A distant tower stopped local mining

The player denied gold near `(61,43)` with a tower at `(58,45)`.
The earlier tower at `(58,53)` also prevented a trip from town
to gold at `(63,74)`. Its effect on iron was harder to see.

| Time | Recorded decision or event |
| --- | --- |
| 74:42.180 | Worker 33554619 received a gather order for patch 301. |
| 74:56.180 | A recall near the tower at (58,53) marked patch 301 dangerous for ten minutes. The worker was sent to (52,24). |
| 75:04.880 | The tower killed the worker on the move at (53,54). |
| 76:42.329 | The AI rejected a trip to iron at (61,28) from (52,27) because of the same tower. |
| 77:02 and 77:12 | It rejected two more local trips. The tower was over 25 tiles from the mine. |

The [mine warning](../../data/ai/classic_lua/resource.lua) applied to
every origin. A warning can expire early if the tower is observed
gone. Even without a warning the direct route can be dangerous.
The [seed 30 regression](../../tools/classic_ai/raids/fix_tests.lua)
covers a distant mine whose actual route passes through fire.
That protection is still important.


### Where the miners went

Gold had six gatherers throughout the samples from 76:00 through
81:00. The distant warning on iron 301 explains three rejected
orders. Worker IDs tell a different story at iron 308 at `(67,28)`
and gold 307 at `(66,23)`. Each mine had a crew of six. A nearby
stone mine, 228 at `(65,27)`, also lost workers.

| Time | Orders accepted by the game |
| --- | --- |
| 77:22 | Two workers joined the four already assigned to iron 308. |
| 77:54 | All six iron workers and five stone workers left for (63,27) with a group of 17 facing six raiders. The group was below the threshold of 20 for selecting just the exposed workers. |
| 78:12 | All six former iron workers had orders to gather wood. |
| 78:32 and 78:52 | Six new assignments went to iron 308. One changed to repair two seconds later. Five remained. |
| 81:52 | Classic stopped three of the five. It logged a rejected food route from (67,27) to (46,53) past the tower at (58,45). All three received orders for spruce 447 at (59,20) in the same update with 21 food and 3,223 wood in stock. |
| 82:02 | It stopped those three and assigned them the same tree again. |
| 82:17 | A partial withdrawal took 21 of 31 workers, including the two left on iron, to (52,24). |
| 82:57 and 83:46 | Two gold workers withdrew, then a third. |
| 83:52 | Classic stopped two more, rejected a trip from (67,23) to the same food patch and assigned both the same spruce. Stock was 21 food and 3,563 wood. |
| 84:04 | The last gold worker withdrew. No one was working gold at 84:30. |

The workers were alive at each change of orders. The
[rebalancer](../../data/ai/classic_lua/econ.lua) stopped up to three
workers when any resource was short and their current job was over
target. It did this before finding a replacement job. A blocked food
trip could send them through the fallback to wood. Danger and
reassignment both depleted the crews. A less restrictive tower
warning by itself cannot solve this.

For iron, the accepted orders and the next economy report let
us identify the fallback pass even in this older log. The
[balanced personality](../../data/db/aipersonalities.yaml) caps
wood demand at 15. The three tree orders at 81:52.410 were
the only accepted gather orders in that assignment pass. There
were **68 wood workers** at 82:00.410, eight seconds later and
before the next assignment pass. No other tree orders intervened.
The list scan that can move workers between resources runs
before these orders. Even allowing for the three additions leaves
at least 65 on the list when the wood demand check ran. The
three assignments could only have used fallback. At 84:00.410
the list was down to 15 and a 14-person retreat had intervened.
This argument cannot establish which pass assigned the two
gold miners.

There is a likely reason the rebalancer chose iron in the
first place. It checks wood before metal. If the **last**
worker on the wood list is building, it skips that entire
list. At 81:32.410 the last four wood orders were for 33555215,
33554958, 33554635 and 33554433 in that order. At 81:38.410
the first worker got two repair orders in one update, first for
the unfinished field and then for Dock 33554521 at (46,32).
The other three were stopped in reverse order at 81:42.410.
The next order for 33555215 was a retreat at 82:07.410. A
galley killed the worker at 82:11.810. The death record shows
`doing=build now=move`. Neither the list order after automatic
job changes nor the last worker's action at 81:52.410 is logged.
The [new transfer trace](CLASSIC_SUPPLY.md#which-miners-switched-to-wood)
records both the wood count and the last worker's action.

```bash
rg '^EE-AI (4892410|4898410|4902410|4912410|4920410|4927410|4931810) p2 .*([.]cmd (gather|stop|repair)|classic_lua t=|33555215)' ~/game-3.log
```

At 81:52.410 there were no identifiable militia centers from the
previous 30 seconds covering these mines. One withdrawal in that
window lacks coordinates. The first worker in that order,
33555003, was hit at (60,36) 150 ms before it and again there
675 ms afterward. That is a plausible center. It would cover
iron 301 but miss iron 308 and gold 307. Treat it as an inference
and leave it out of the counts. By 83:52.410 all four were
inside repeated warnings.

| Site | Hits within ten tiles in 30 s | Known warning updates in range | Distinct centers |
| --- | ---: | ---: | ---: |
| Iron 301 (61,28) | 61 | 6 | 5 |
| Iron 308 (67,28) | 53 | 6 | 5 |
| Gold 307 (66,23) | 38 | 4 | 3 |
| Stone 228 (65,27) | 53 | 6 | 5 |

Gold was just inside the warning at (59,30) and exactly ten
tiles from both (58,29) and (60,31). The last center was marked
twice. Even (60,33) from 83:24.385 still covered both iron mines.
These circles block **new** gathering orders. They do not by
themselves set the desired crew size or explain an explicit stop.
The [economy](../../data/ai/classic_lua/econ.lua) checks potential
capacity separately from the safety of a specific new job.

### Did a new job trigger an immediate recall?

From the first Copper sample, 14 selections involved an accepted
gather order followed within three seconds by a withdrawal. These
involved 13 workers, 11 danger-zone selections and three militia
selections. None of those workers had a hit logged within three
seconds of the recall. Eight of the 14 selections came after minute
70. The original log lacks per-worker deliveries. We cannot tell
whether any of those jobs produced a deposit.

Use [the interruption report](CLASSIC_WORKER_TESTS.md#reading-a-playtest)
with `--interruptions` and filter `quick_recalls` at `ms >= 2880009`.
This is a much smaller effect than on [a town under naval
fire](CLASSIC_RECALLS.md). The 30-second interruptions below cover
a longer interval and can include some of these same recalls.

### Why the food assignment count overstated production

In the eight minutes ending at 82:00, Classic received 567 food
and 3,764 wood. The player received 2,550 food and 1,140 wood.
Of 25 half-minute samples from the Bronze payment to the end of
combat, Classic held under 50 food in 23. None had zero food jobs.
With under 200 in stock, five samples showed no gold workers and
11 no iron workers. The player had none of those shortages.

From 74:30 through 83:30, 19 consecutive samples met the
[wood and food imbalance test](CLASSIC_SUPPLY.md#counting-shortages).
In all 19 Classic had spare completed fields, at least five unfinished
plots and at least 27 more people in the work pool than the sum of
its targets. An empty plot can still be unsafe or unreachable.

After paying for Bronze, Classic made 42 accepted gather assignments
to the forage bush at `(46,53)`, resource 309. They involved 34
different workers. The next accepted orders were 27 militia
withdrawals, 14 danger recalls and one repair. Of these, 37 recalls
and the repair followed within 30 seconds. A gather assignment
alone tells us little about actual deliveries.

All 34 died later, 30 within a minute of at least one assignment.
None died within ten tiles of the bush. The final order for 28 was
a militia retreat toward `(47,52)`. The trace cannot establish who
reached the bush, what they carried or whether going there caused
a death. The [supply trace](CLASSIC_SUPPLY.md) now records a breakdown
of fields and a reference route to each of the closest mines.

### What was the job before the retreat?

Across the **whole game**, 128 of the 157 victims had a
withdrawal as their last accepted order before the recorded
contact. This includes 124 militia moves, two recent danger
recalls and two tower recalls. Looking back past those orders
reveals 111 gathers, 12 repairs, three builds and two ordinary
moves. We keep ordinary moves and stops in the history.

The table uses all 157 victims. It counts each worker once,
whether the assignment was followed by a retreat or went
straight into contact. This differs from counting all trips
after the Bronze payment or comparing orders with time of death.

| Last order excluding recalls | Workers | Issued within 60 seconds before contact |
| --- | ---: | ---: |
| Gather at bush 309 at (46,53) | 46 | 36 |
| Repair farm foundation 33555016 at (41,47) | 12 | 12 |
| Gather at spruce 448 at (59,21) | 30 | 0 |

The twelve farm orders were 21.575–44.725 seconds old at
contact. Every order to tree 448 was over ten minutes old,
enough time for a worker to do something else without a new
AI order. This makes the forage and foundation trips better
places to look for avoidable travel. The trace cannot identify
how many deaths canceling those trips would have prevented.

In a [later AI rematch](CLASSIC_GRANARY_RETRY.md) the build queue
ran out of searches before trying a safe four-plot site. After
the retry most new deaths were among distant repair crews. In
this human game only two of 24 victims at least 25 tiles away
had a repair as their last order excluding recalls. Twenty-one
had gather orders and one had a build order. The two games
need different explanations.

## Classic in the player's place

I ran Classic in both seats for 91 game minutes with the same map
seed, stock, civilizations and `6f249e5364` scripts. The first seat
had normal fog and real garrison costs. No human commands were
replayed. The positions are comparable at the start, then diverge.

| At 72 minutes | Player | Classic in seat one | Actual opponent | Second AI in the comparison |
| --- | ---: | ---: | ---: | ---: |
| Collected since start | 33,902 | 32,237 | 24,534 | 26,515 |
| Citizens including boats | 127 | 129 | 99 | 134 |
| Fishing boats | 10 | 9 | 2 | 24 |
| Military count | 45 | 86 | 0 | 34 |
| Sum of HP times attack | 229,690 | 119,988 | 0 | 60,528 |
| Towers | 10 | 15 | 7 | 10 |
| Bronze time later in the game | 72:40 | 73:06 | 75:32 | 85:43 |

The substitute collected 95.1% of the player's total at 72 minutes.
The power measure includes ships. It ignores range, armor, mobility
and counters. The second AI trained one war raft and six Copper
frigates before committing to Bronze at 67:10, 12:54 later than the
actual opponent. The game ended at the test limit with both players
alive. This is one example of the same map supporting a navy. It
does not prove the reserve was the only obstacle in the playtest.

## Replaying with the farm and militia changes

We repeated the 91-minute AI comparison four ways on the
same executable, with the same starting stock, civilizations and
vision rules. `old` means `6f249e5364`. The updated scripts are
`6d348ef447`, including [the job changes](CLASSIC_FARM_JOBS.md)
and [the militia fixes](CLASSIC_MILITIA.md). Each game ran for
6,404 ticks without a script error. The old pair reproduced every
tick of the earlier AI comparison. With both sides updated every
tick also matched the previous `41f896ce67` pair. Neither
militia fix changed play in that comparison.

| Updated seat | Player's seat to Bronze | Opponent to Bronze | Player's seat, gathered by 91 min | Opponent, gathered by 91 min |
| --- | ---: | ---: | ---: | ---: |
| Neither | 73:06 | 85:43 | 49,379 | 42,235 |
| First only | 66:59 | 78:24 | 52,832 | 40,042 |
| Second only | 73:06 | 81:07 | 50,677 | 44,741 |
| Both | 66:59 | 78:41 | 52,583 | 38,448 |

Read the [matched comparisons](results/classic_game3_updated.csv) against
the unchanged opponent. The [four timelines](results/classic_game3_samples.csv)
show how much the result depends on both players. For example,
updating only seat two gained 2,506 resources against the old
opponent. Against the updated opponent, the same change cost it
1,594 resources and delayed Bronze by 17 seconds. One map cannot
establish a general advantage.

### What changed for the first seat

The two openings matched for 3,492 ticks. At 49:05.449 both
sent citizen 16777405 to farm 16777550 at (54,76). The old AI
stopped that worker 30.645 seconds later and sent it to tree
376. The new AI kept the farmer and released 16777399 instead.
Through 55:36 that farmer delivered 45 food to Granary 16777549
against 15 wood delivered by the same citizen in the control.

At 72 minutes Classic in the player's seat staffed 24 of 26
completed fields against 15 of 22. Its total of 32,453 was 95.7%
of the human player's 33,902. Food was 14,803 against 13,501
for the human. Gold and iron together were only 8,618 against
11,358. Army strength was 98,035 against the human's 229,690.

The earlier Bronze advance also involved spending less before the
advance. Over the same 32 `cp spend` reports starting at the first
different order through 65:26.089, the soldiers category cost
3,260 resources instead of 5,760. That freed 700 food, 525 wood,
370 gold and 905 iron. At 65:30 there were 30 military units
against 81 in the control. At 91 minutes the first seat had reached
epoch 4, with six more land citizens lost and seven fewer military
units lost. Its military exchange fell from +220 to −465 and net
advantage rose from +8,714 to +13,875.

### What changed for the second seat

The first 4,800 ticks matched. At 68:10.040 the new AI sent
33555302 to gold patch 235 instead of farm 33554670. The site
trace already showed that field as free, with six gold workers
against a target of 24. Citizen 33555294 got the farm 10.215
seconds later. By 75:00 the pair had delivered 30 gold and
60 food. At minute 80 the gold crew was 24 against 12 in the
control. There were 25 of 28 completed fields staffed against
22 of 30. The advance was already paid for.

The second seat later lost 48 land citizens against 45 and 104
military units against 74. Military exchange fell from −220 to
−2,660 and net advantage from −8,714 to −9,996. Of the 22
additional building losses, 18 were farm plots and three were
Granaries. The 24 lost plots included 21 unfinished foundations.
Two of the three lost Granaries were also unfinished.

At 85:53.543 Classic chose (38,52) for seven plots. Enemy fire
had hit the existing Granary at (43,45) just 228 milliseconds
earlier. The new foundation fell at 87:50.564. Classic ordered
another six plots at (39,50) 15.333 seconds later. That foundation
fell after 25.080 seconds. Both went down before receiving food.
This is a different failure from sending a worker to the wrong
resource. It calls for checking the site before building.

[Reproduction instructions](CLASSIC_SUPPLY_TESTS.md#updating-one-seat-at-a-time-in-game-three)
cover the four runs and their common checkpoints.

### What happened to the replacement Granaries?

In the **AI rematch**, we replayed 85:00 to 102:00 with a
[verified save](CLASSIC_DANGER_SAVES.md). None of the five
Granaries ordered in that interval received a delivery. Four
were destroyed before completion. Delaying the build near a
recent attack saved 33 structures but left the AI with 1,222
less food delivered and 15 more fishing boats lost.

One [alternative](CLASSIC_FARM_JOBS.md#rebuilding-under-fire)
put the first replacement at (53,16) with three plots, in place
of seven at (38,52). Both orders went through at 85:53.543. In
the control, worker 33555275 got a new gather order 126 seconds
after starting the job. With three plots, worker 33558428 got
one after 44 seconds. Neither builder died during the construction
attempt. The new Granary took its first 15 food at 87:55.694
and received 255 in 17 deliveries. Three of the four new
Granaries took 420 food combined. Total food from all sources
fell from 6,323 to 5,886. Land losses rose from eight to 11.

This is why we track the whole economy as well as the individual
sites. The [human game](#which-farms-were-unsafe) shows how danger
excluded existing fields. The rematch tests the separate decision
of where to build after a raid.

## Checks and next tests

Use a local copy of the playtest. Raw chat and player commands
are not included in the repository.

```bash
python3 -I tools/game_log.py ~/game-3.log --citizen-losses --fields --attacks --around 15
python3 -I tools/classic_ai/fisheries.py ~/game-3.log --player 2
python3 -I tools/classic_ai/worker_orders.py ~/game-3.log --player 2 \
    --per-death --evacuations --targets 228 301 307 308 309 445 447 33555016 > /tmp/classic-game3-orders.json
python3 -I tools/classic_ai/field_orders.py ~/game-3.log --player 2 --at-ms 4802329
python3 -I tools/classic_ai/field_orders.py ~/game-3.log --player 2 --orders
for ms in 4912410 5032410; do
    python3 -I tools/classic_ai/field_orders.py ~/game-3.log --player 2 --at-ms "$ms" \
        --site 61 28 --site 67 28 --site 66 23 --site 65 27
done
```

In `evacuations`, `nearby` is present as a number when the
individual check ran. A null value means the log did not report
a filter. `pulled` counts selections. Check `result` for the
movement receipt. A casualty's `before_contact.evacuation` and
`before_death.evacuation` give zero-based indexes into this array
when the command can be linked. A linked order is not proof of
arrival. Count a group just once for each destination decision.

For the [jobs before retreat](#what-was-the-job-before-the-retreat)
use `before_recall` when available. It is the last known order
before contact after excluding identified recalls. Otherwise use
`before_contact` for workers whose last order was an ordinary job.

```bash
python3 -I - /tmp/classic-game3-orders.json <<'PY'
import collections, json, sys
with open(sys.argv[1]) as stream:
    rows = json.load(stream)["casualties"]
groups = collections.defaultdict(list)
for row in rows:
    job = row["before_recall"] or row["before_contact"]
    if job and not job.get("withdrawal") and row["contact_ms"] is not None:
        groups[job["action"], job["a"]].append(row["contact_ms"] - job["ms"])
for key in (("gather", 309), ("repair", 33555016), ("gather", 448)):
    delays = groups[key]
    print(key, len(delays), sum(t <= 60000 for t in delays), min(delays), max(delays))
PY
```

Read `target_trips` in order, including pre-Bronze assignments
that ended during the fighting. For the bush, select patch 309
with `start` from 4,464,180 to 5,211,010 ms. Compare `end` with
`start` and inspect `reason`. For the mine crews use `end` from
4,650,000 ms and check `after_stop` for a job change in the same
update. Match `worker` to `casualties` to check death locations.
The last accepted gather does not prove continuous production.
`unidentified_groups` includes orders without a membership list.
At this revision [the logger](../../crates/ee_sim/src/ai/units_bind.rs)
reports member IDs only for groups containing land citizens.
Earlier versions may have no group IDs at all.

For the foundation, filter `target_repairs` to patch 33555016.
`build_start` identifies a log message immediately following an
accepted repair in that update. An unpaired message can also
mean the queue discarded a request. Check `previous` and `next`
for displaced jobs and interruptions. The field reader uses
`militia.evacuate` directly and pairs a screen or focus report
with the withdrawal decision in the same update. A focus check
also marks the center when the individual filter pulls nobody.
It counts the same timestamp and center only once. It misses
retreats whose center was never logged. The time window is a
lower bound on active warnings as cleanup runs periodically.

`--orders` uses farm IDs from losses, `food.return` events and
accepted repairs followed by a farm queue message. The log may
lack some surviving plots. A switch needs a stop and a gather
on a different known field in the same update. Neither the
switch count nor a gather order proves arrival or a delivery.

For the AI comparison, use the [frozen scripts and executable](CLASSIC_TARGETED_RETREATS.md#reproducing-the-comparisons)
with `EE_AI_EXP=deposits,spending`. Use a fresh output directory.

```bash
mkdir -p "$work/play3/classic_lua"
git archive 6f249e5364 data/ai/classic_lua | tar -x -C "$work/play3/classic_lua" --strip-components=3
python3 -I "$scripts/local_duel.py" "$work/play3/duel" --exe "$members" \
    --incumbent "$work/play3/classic_lua" --seed 1323416794 --seconds 5460 \
    --resources high --opponent-civ "Byzantine Rome" --local-player-limits
```

To look up the resource IDs, repeat map generation and report
the resources as they become known. The check uses static map
objects only. The new AI opponent and the diagnostic logging can
both change later decisions. The original player log still supplies
all worker orders, income and casualty counts above.

```bash
mkdir -p "$work/play3/map"
cp -r "$work/play3/classic_lua" "$work/play3/map/"
sed -i '/^function M.step(view, memory)/r tools/classic_ai/pilots/recovery/locations.lua' \
    "$work/play3/map/classic_lua/main.lua"
python3 -I "$scripts/local_duel.py" "$work/play3/sites" --exe "$members" \
    --incumbent "$work/play3/map/classic_lua" --seed 1323416794 --seconds 1700 \
    --resources high --opponent-civ "Byzantine Rome" --local-player-limits
grep 'p2 .*mapsites ' "$work/play3/sites/game.log"
```

### Follow-up tests

1. Test partial retreats for smaller groups, accounting for the
   raiding force. Test the destination separately when a small group
   is already running. Track citizen deaths, total collection and
   whether the town survives.
2. Test restoring nearby food production when unsafe unfinished
   plots block construction. Track safe staffed fields and food
   deliveries alongside total gathering. Sending workers back to
   enemy-occupied fields is a failure.
3. Test whether threatened fishing grounds justify an earlier escort
   and whether one emergency purchase can save enough production
   to repay its cost. Keep Bronze timing and land defense in view.
4. Check whether a larger follow-up to a successful approach is worth
   the delay in replacing the home guard. Treat this as a separate
   Stone-opening question.
