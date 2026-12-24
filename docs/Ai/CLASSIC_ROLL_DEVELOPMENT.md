# Retesting Classic in difficult positions

The [matched roll protocol](CLASSIC_ROLL_PROTOCOL.md) specifies
the original historical cases and the independent campaign.
This log records extra development decisions. All these maps
are development data, including the games that prompted changes.
We keep the following comparisons out of the final test.

## Additional checks during the first screen

* On 1194, compare the [reserve scout](CLASSIC_ROLL_STRATEGIES.md#what-the-scout-found)
  and the ordinary hospital player with and without the early
  call or the half-sized raid. Use the same P2 offsets 0, 1,
  3 and 4 with the earlier opponent to isolate the three games
  with an extra dog and a quiet control. Check the first two
  minutes after a new command, then the full ten. Count enemy
  raids during the latter period. A change may help at first
  and still let the enemy launch again.
* On 1124 and 1135 add an observer to identify repair jobs at
  dispatch even when the wall survives. Repeat each control with
  the observer. Check exact ticks and gameplay events after
  removing its extra print statements. Compare repeat orders,
  deaths linked to the last accepted job before contact, when
  the first disputed structure fell, and deaths elsewhere.
* On 1219 P2, all the first available runs failed to reach Copper.
  Repeat with actual epoch prices logged. Check exact ticks and
  gameplay events, including after the town asked to advance.
  Test postponing a War Raft that spends the missing iron while
  the crew is away. Compare with deferring only the standing
  Spearman queue during such a gap if the army already has enough
  guards. Leave an immediate defense available. This is a separate
  Stone experiment. An unchanged opening needs only one trial
  because no Copper draws have occurred. If a pilot reaches Copper,
  retest its new position across rolls before further conclusions.
* To challenge the scouting pilots on a known shortage, use
  1194 P2, 1204 P1, 1207 P2, 1211 P2 and 1216 P1. On the latter
  four, the [earlier map study](CLASSIC_ROLL_COMPARISONS.md)
  rarely or never recorded three full crews on at least one
  metal. Use the current hospital script on both sides this time.
  Start with offsets zero and five. Compare ordinary play, a local
  survey by the regular explorer, and keeping the regular explorer
  while commissioning a second scout for a stalled town. Record
  mines appearing after the first supply report, whether a crew
  fills them, deposits over the first 30 minutes of Copper, and
  the trade against normal exploration or defense. Reject any
  implication that seeing a mine in the reports proves the scout
  found it. A working economy still needs a way to defend that site.

Use Low Continental, random civilizations and a fresh Prehistoric
start with the same binary and script revisions as the protocol.
Play to 150 minutes, subject to the standard extensions. These
extra games can distinguish mechanisms. They cannot estimate
their frequency across new maps.

## Comparing the Stone decisions

On 1219 P2, the first eligible soldier and War Raft were bought
in the same update, with 19 army units and an army strength of
22,900 against 7,890 of visible threat. We chose three policies.

1. [Skiff](../../tools/classic_ai/pilots/recovery/roll-skiff.patch)
   delays the Stone War Raft order when the army is saving the
   full advance cost, iron is below that cost and nobody is assigned
   to iron. It leaves Fishing Boats and other classes alone.
2. [Steady](../../tools/classic_ai/pilots/recovery/roll-steady.patch)
   instead delays Spearmen in the same conditions if at least
   eight army units remain and they outweigh the visible threat.
3. [Both](../../tools/classic_ai/pilots/recovery/roll-both.patch)
   applies both checks. All three leave Deathmatch, Island and
   Planets settings alone. A deferred purchase is eligible again
   as soon as the conditions change.

In all three first games the town reached Copper. It eventually
lost. For these new openings run the four offsets 0, 1, 5 and 10.
A change in Stone can move the entire Copper transition. Check
unchanged ticks through the first delay, keep the Copper clock
and opening fixed **within** each new policy, and refrain from
treating these as identical starting positions at Copper.

Try all three on 264, 266, 268 and 284 in seat one from
[the earlier production tests](CLASSIC_IRON_STORAGE.md#paying-for-training-while-saving-for-copper)
and on 507 P2 from [the live threat study](CLASSIC_LIVE_THREATS.md).
Use zero extra draws for a first check. Look at accepted military
orders and Fishing Boats, the advance, army and economy, even if
the rule does nothing in a particular game. These are targeted
historical checks. Additional tests require an observed effect.

## Test the first reason to divert the regular scout

The local survey changed all three offsets on both 1217 and
1218. The most recent report before each first diversion showed
at least 18 assigned to each metal. In five of the six cases at
least three patches of each metal already had full crews.

Add [Search](../../tools/classic_ai/pilots/recovery/roll-short.patch)
to the five scouting maps above, at the same two offsets. This
uses the Clear route on land only when Classic has positive need
for a metal and no more than two crews assigned to it. A crew
has the size of the current per-site limit. The threshold follows
the reserve scout experiment. Repeat 1217 and 1218 across the
three screen offsets with this rule as a check on unwanted
diversions. Measure how often regular exploration stays intact,
new sites seen in reports and deliveries. A later worker loss
might trigger the search even on a previously healthy opening.

## Tracing the original Canine Scout

The extra scout on 1194 received orders to attack. It recorded no
hits. We checked both players in the 14 zero-offset controls from
the historical and initial screening maps. The log names only the
first member of a command. In eight of the 28 openings at least
one accepted attack named the original dog as its first unit.
Of 4,333 such commands, 4,063 were for the dog alone.

Check the army roster when the explorer manager first claims
the scout. If the town's defense group already has it, take it
out using the same personnel transfer as for other explorers.
Keep the original purchase, timer and ordinary exploration goal.
Compare the [observer](../../tools/classic_ai/pilots/recovery/roll-roster.patch)
and the [transfer](../../tools/classic_ai/pilots/recovery/roll-draft.patch)
from Prehistoric. The observer must match the original game on
every tick and event after removing diagnostic prints.

Start with 1219 P2, 1218 P1, 1221 P2, 1135 P1 and a quiet case
on 908 P2. The remaining cases are 1217 P2, 1220 P2, 1223 P1,
1224 P1 and a quiet 989 P1. Use zero extra draws. This is an
opening change. Check the dog's actual orders before and after
the transfer, death, hits, exploration, early metal assignments,
both armies, income and game outcomes. If the transfer misses a
different group, address the underlying competition for the unit
before testing a new version on fresh maps.

## Measuring what the dog reveals

The first problem cases showed more discoveries but few local
ones. The ordinary supply report starts at Copper. For the ten
cases above and the next block, repeat the opening to minute
45 with the [map observer](../../tools/classic_ai/pilots/recovery/roll-map.patch).
Sample the player's current information on a roughly 30-second
clock. Compare all simulation ticks and game events with the same
opening without the observer. Strip only the survey receipt and
the optional roster print. An earlier probe used a missing Lua
function on 1219. Neither failed test is in the results.

Count distinct mines reported by 30 and 45 minutes, those within
24 tiles of the starting town, and mines with at least one
assignment at a sample. The 24 tiles separate the nearby deposits
from the enemy cluster on 1219. Count samples with the dog
exploring, and deaths by goal and enemy. Distinguish an explorer
discovering distant mines from a town getting more iron. These
comparisons test what the whole player knows after changing
exploration. Any unit can uncover a patch.

For the dog handoff alone, use 1257–1272 with ordinary draws
from Prehistoric, alternating P1 and P2 as in the [protocol](CLASSIC_ROLL_PROTOCOL.md).
Keep all games, including a start without a competing group.
The test is whether the army stops giving the scout new attack
orders after handoff, whether exploration and discovery improve
on average, and whether extra scouting causes material harm to
the town. Measure order changes, deliveries, age times, survival,
military exchange, worker losses and workers and troops left.
Extend one-sided timeouts. Look at weak games separately.

For a promising handoff, freeze before opening 1273–1288.
Test both seats separately at offsets 0, 1, 5 and 10. Average
within seats and then within maps. Check each policy against its
own first Copper transition since the change happens before
Copper. Keep the original pilot and baseline scripts unchanged
for this comparison. A direct bug fix can be useful even if we
cannot establish a change in win rate. Require a clean record
after handoff, evidence of extra exploration and a review of
any economic, casualty or outcome regression before promotion.
Do not use these cases to tune a radius or a spending threshold.

## A town with no defenders while saving for Copper

On 1135 P1 the scout handoff exposed a Stone collapse. At
minute 50, Classic reported zero land soldiers, a visible threat
of 5,111 and 881 food, 621 gold and 1,039 iron. The first barracks
held until minute 66.5. This town was saving for Copper. The
[emergency order](CLASSIC_DEFENDER_INCOME.md) begins in Copper.

On the handoff version of 1135 P1, and the ordinary controls
on 1217 P2, 1219 P2 and 1220 P2 that never reached Copper,
compare two policies at offset zero. Leave the opponents as in
the original tests. Start in Prehistoric with the same 150-minute
budget. Audit the first successful payment, available income,
force size before and after, deaths, food deliveries, Copper,
army losses and the final position. Repeat across the other
rolls if a case reaches Copper with the help of a new order.

* [Aid](../../tools/classic_ai/pilots/recovery/roll-aid.patch)
  extends the existing emergency purchase to Stone with the
  same limits. A town outmatched with fewer than eight soldiers
  can buy one requested defender from an idle producer if it has
  no military unit in training. It must be far from paying for
  the next epoch on at least one resource, and able to refill
  each reserve it spends within one income period.
* [Watchman](../../tools/classic_ai/pilots/recovery/roll-watchman.patch)
  keeps the same limits except for the refill time in Stone with
  fewer than four troops. Require income of at least twice each
  price that would cut into reserves, and leave the food for
  two citizens. The danger is continually buying one fighter
  at a time with food the town needs to recover.

Use Stone with the standard opening on land only. This trial
checks a response to the observed problem. The handoff still
faces its independent test on its own.

## Follow the first scout through the third patch

In the initial sample, a search at or below twelve metal
workers preserved all six runs with at least 18 workers on
each metal. On the shortage cases it sometimes skipped a useful
survey while thirteen or fourteen miners were assigned. Test
[Third](../../tools/classic_ai/pilots/recovery/roll-third.patch)
with the same Clear route when the current need is positive
and fewer than three full crews are assigned to that metal.
Use the same five shortage cases at 0 and 5 and two well-supplied
cases at 0, 5 and 10. These maps motivated the test. Look for
three staffed patches by minute 90, new sites actually staffed,
deliveries and guard losses. The control and all policies must
use a shared clock. Keep the earlier screen intact.

## Can a closer worker preserve a damaged wall?

The earlier wall trial protected workers but sometimes lost
buildings. On 1124 and 1135 repeat the four offsets, comparing
the original response, waiting and [Help](../../tools/classic_ai/pilots/recovery/roll-help.patch).
For 1221, 1223 and 1224 use offsets 0, 5 and 10, including
all quiet pairs on those maps. Replay the passive wall observer
against each new control. Count accepted trips and the workers
they exposed. Track the first disputed wall, deaths elsewhere
and any cost to production, especially wood.

Only after deciding to wait on a distant idle worker, try one
reachable woodcutter within eight tiles on the side away from
the visible attacker. Skip workers with an attacker of their
own. Update the job list only on an accepted order. The likely
failure modes are finding no one nearby, losing a more useful
worker or interrupting construction by delaying wood deliveries.

## Second independent comparison

Keep the registered 1225–1240 seats, time limit and four offsets
and use current hospital Classic on both sides. Run the control
and three separate interventions. Lock them before inspecting these
games. Verify matching openings, including the ineffective cases.
Extend one-sided timeouts and compare all four rolls with zero alone.

* The primary economic test is a local survey with fewer than
  three crews on a needed metal (Third). If it fails to trigger on
  the five shortage cases, use the earlier two-crew rule (Search).
  Count mines with full crews by minute 90, first assignments to
  new sites, iron and gold deliveries and any delay to Bronze.
  Check towns that already have enough metal for unnecessary trips.
* Test the earlier response to six raiders (Call). Count deaths
  in the two and ten minutes after a new order on both sides,
  later launches by the opponent, and the worst citizen toll
  over four rolls. Track military losses too.
* Repeat waiting on a distant wall repair under fire (Hold).
  Count exposed workers, breaches, later losses elsewhere and
  buildings. Test the woodcutter alternative on its development
  cases separately.

Retain all 16 maps for each comparison. Use one reporting clock
per map across the policies and offsets. Repeat with just the
control and each alternative to check whether a different
policy's early finish truncated the comparison. Reserve 1241–1256
for a single frozen policy if justified. Treat the secondary tests
and all subgroup comparisons as exploratory.

## Opening experiments after the first fresh dog sample

Freeze the handoff and original as written for the registered
1273–1288 comparison. In the 1257–1272 test no attack orders
named the dog first after the change. Six starts knew about
more iron at minute 30. We also saw 157 more citizen combat
deaths. Use the original time and casualty checks and inspect
the distribution of the first changed decision. Test each seat
against an unchanged opponent in a new game. The two seats
share a map. Only 16 independent maps enter the bootstrap.

Run two separate exploratory tests on earlier games.

* On the seven changed starts from the first fresh sample
  (1257, 1262, 1264, 1265, 1266, 1270 and 1271) and on 1135 P1,
  1217 P2 and 1219 P2, keep the handoff but survey nearby land
  first. Use zero extra draws and the original seats. Use the
  same 24-tile definition of local iron. Send an idle dog to
  nearby unexplored land on the same continent while still in
  Prehistoric or Stone. Avoid remembered enemies and danger
  areas. Fall back to ordinary exploration. Check which mines
  actually get crews, food production, losses and Copper. An
  overly local dog may get stuck or miss the other town.
* On 264 P1, three Prophets in one update spent 600 gold from
  a stock of 683. Test the [Temple queue limit](../../tools/classic_ai/pilots/recovery/mintgate.patch)
  in Stone and a stricter alternative delaying that order until
  the gold crew returns. Count actual delayed purchases before
  Copper, support losses, gold stock and the age reached. If
  either intervenes, try the other four historical cases as well.
  Keep this separate from the [iron shortage test](#comparing-the-stone-decisions).

## The first boat spent 41 minutes alone

In the first fresh scout block the handoff version of 1264 P1
placed its first dock earlier, paid for its first fishing boat
at minute 23, but did not buy a second until minute 66. The
first boat did deposit food. The [coast rules](CLASSIC_FISHING_SEAS.md)
check for fish within 30 tiles of the town on Low Continental.
Look for cases with at least 15 half-minute samples with one
fishing boat in Stone. In the opening scouting sample, the
historical cases, the shortage test and the two well-supplied
cases these were 1263 P2 on either script, 1264 P1 with the
handoff, and the unchanged opponent of the handoff on 1262.

Use the [shore observer](../../tools/classic_ai/pilots/recovery/roll-coast.patch)
on 1263 P2 with the default and on 1264 P1 with the handoff
through minute 75. Check exact ticks and events. Record what
the player knows about fish, the position of docks, the first
boat's target and actual food deliveries. If Classic ignores
fish near a working dock, test a small fleet based on actual
fishing there. Keep the first boat, the cap on the fleet,
food for citizens and island behavior intact. Check wasted
boats, wood and delivery times as well as age timing.

## Confirm dock access on old maps

On 1264 P1, the handoff game spent over 40 minutes on one
fishing boat. At minute 24 fish 209 was less than nine tiles
from the dock and over 34 from town. It was being worked.
On 1263 P2 instead, two paid boats were still in the queue.
These call for different checks.

The [working boat pilot](../../tools/classic_ai/pilots/recovery/roll-catch.patch)
applies only in the ordinary Stone land opening. When the
town wants no boats but already has one fishing, count live
fish with at least one active boat within 30 tiles of a built
dock. Use the existing three boats per patch, total cap of
nine, single pending order and maximum batch of three.
On 1264 this sent two more boats. It did not change 1263.

For an independent set of stress tests we searched earlier
runs for stretches of one boat in Stone. At the first pass
through 220 archives, eight positions had at least 24 minutes
on one boat with at most three minutes of gaps. These are
1212, 1210, 1075, 1044, 949, 971, 1090 and 1088 in seat
two except 1090 P1. Replay them at offset zero with current
hospital Classic against itself, without changing the dog.
Compare the pilot to the ordinary seat for 150 minutes, with
a passive [dock queue check](../../tools/classic_ai/pilots/recovery/roll-harbor.patch)
on the ordinary seat for 75 minutes. Require matching ticks
and events throughout each observer's run. Record both accepted
purchases and food delivered by distinct boats. Measure early
wood stock, military losses and age times. Include every game
even if the old problem disappeared. A farm or metal crew can
also change following the first boat purchase.

## What else spends the gold?

On 264 P1 the Temple limits cut the three paid Prophets
to one or zero, but at that same update the two paid Slingers
became 16 or 19. Extend the idle producer limit to every
unit that costs gold. Compare a second variant which defers
even the first such unit while the existing force is at least
eight and stronger than visible opposition. Neither rule
changes the food or iron checks. Both still require a full
Copper reserve, a gold shortage and no assigned gold miners.
Start on 264 P1, then use the same historical openings if
either triggers. Count all accepted units, end-of-update
stock, how quickly mining resumes, actual Copper purchases
and losses. An inactive Temple limit need not imply that
nobody else spent the gold.

## Limit the replacement force in Stone

The [emergency guard pilot](CLASSIC_STONE_RESCUES.md) paid
for 28 defenders one at a time on 1220. In a separate pilot,
cap the number of successful Stone exceptions at four. Only
these purchases count, and normal recruitment can continue.
The limit follows the size of the guard that enabled the
relaxed reserve rule. It was chosen after seeing the four
targeted trials.

Repeat the four original cases at zero draws. Compare first
with Watchman. On unchanged games check every tick and event.
On a changed one check that the first four guard payments
and all earlier orders match and that normal production can
continue. Compare the next ten minutes and the full result.
Repeat on the other roll counts for any newly reached Copper
position. Check the standard opening on the earlier five
historical cases and the 1217–1224 screen with the original
seats at offset zero, including quiet games.

The longest prior cases with actual order records also include
four with a delay of at least ten minutes before a second payment
and at least one delivery by the first boat. Repeat on 687 P1,
875 P1, 979 P2 and 767 P2. As with the first eight, keep every
replay including ones that no longer stall on the current scripts.

## Clear the berth

On 1263, 1212 and 1210 the second boat first appears within
one survey sample of the first boat leaving a close patch.
Check whether the first boat blocks the launch by briefly
sending it to explore. Start on 1263 P2. Require just one
fishing boat, gathering within six tiles of its dock, the
same fishing boat technology at the front of production for
at least 90 seconds, and population room. Try once. Retain
the existing boat manager to reassign it. Compare with an
observer that checks the same condition without changing
orders. Measure the time to a second boat, continued work
by the first, and the cost in lost deliveries, then decide
whether to replicate. No new dock and no production refund.

In the single-order experiment on 1263 the manager sent the
boat back to work after about two seconds. The next boat
did not appear until the minute 65 sample. In the follow-up
experiment, leave that boat out of idle assignment for the
remainder of the first 105 seconds since the queue check
started. That gave the boat approximately 13 seconds before
it could be reassigned. Both boats delivered food by minute 26.
Use this exact rule for all eight of the original stress tests,
with a 75-minute passive observer on each. Report the wait for
a third boat too. More boats can exhaust a patch or block one
another. Keep these trials separate from the four late payments.

## Hold missing gold alone

On 264 P1 the first deposit after the shortage arrived
roughly two minutes later. By then the threat exception
had already paid 230 gold for a Prophet and a Slinger.
Test the two remaining combinations, keeping the current
requirements for no miners, insufficient gold and a pending
Copper advance with a full reserve.

* Vault defers all units that spend gold on these updates,
  even under attack. Spearmen and other units can still train.
* Levy permits an idle producer with a soldier order under the
  same threat or low army exception as Shield. Do not start a
  Prophet in that emergency.

Check the paid balance on the first update, later receipts,
the first new gold crew and delivery, the first ten minutes
of deaths and the Copper purchase. Compare all six changes
on the original five openings. Only 264 triggered a change
in the first four experiments.

## Keep the advance intact during a short withdrawal

At the 264 P1 decision there were no assigned gold miners,
but the most recent income snapshot still showed 75 gold.
The last delivery was 12 seconds earlier. The 161 gold gap
would take just over two periods at that rate. Vault saved
the gold but seven Spearmen also spent 210 food and 210 iron.
The town held 1,014 gold at minute 93 with 1,144 food.

In Stone, if an ordered Copper advance is short of gold,
has no assigned miners and could cover the missing gold in
three income periods, keep the usual full reserve active for
another 90 seconds from the most recent qualifying check.
Use the ordinary citizen exceptions and normal purchases out
of surplus. Compare a second version that restores normal
spending when fewer than four guards remain. Try 264 first.
Check the next ten minutes of deliveries and casualties and
whether Copper is paid. Check the same five openings for
side effects before considering any wider test.

## Unselected coasts

One of 80 players on 1217–1240 and 1257–1272 in the ordinary
offset-zero games showed a delay of at least 90 seconds
from paying for the second boat to seeing two boats at a
Stone sample. This rough count is sensitive to the sample
clock, early Copper and deaths. It motivated a larger test
of the actual rule.

Freeze [the launch check](../../tools/classic_ai/pilots/recovery/roll-passage.patch)
and [its assignment delay](../../tools/classic_ai/pilots/recovery/roll-leaving.patch).
Repeat 1263 P2 and the original eight old stalls to verify
the cleaned implementation against the exploratory version.
The intervention requires one working boat close to the dock
and an unusually long wait for a second boat. Once it has
tried to clear the launch, it cannot fire a second time.
A failed order leaves assignment alone. Do not include
the separate demand change.

Use 128 consecutive seeds 1289–1416, P1 on remainders 0 or
1 modulo four and P2 on the others, unchanged opponent,
ordinary draws. Play 75 minutes from Prehistoric with and
without the rule. This covers the first fleet while keeping
the cost down. Verify all ticks and events in inactive pairs.
Count every intervention, the time to two and three boats,
the first boat's next deposit, deliveries by other boats,
cumulative fishing food at minutes 30, 45 and 60, wood and
total food received, deaths and ages. Use a common 20-minute
window from the order and flag shortened windows.

For every trigger on fresh maps, continue both players'
policies separately to 150 minutes at offsets 0, 1, 5 and
10. Extend one-sided timeouts as usual. Compare exactly
with the short runs through the first 75 minutes at zero
extra draws. Separately use all offsets on the original
eight stalls, where the direct effect is easier to measure.
Do not add the discovery game to that comparison. Evaluate
the rule on direct and repeated effects. A few distinct
openings cannot establish a change to the win rate.

## The fall of 1088 P2

The boat pilot on 1088 quadrupled early fishing deliveries.
In that game the army fell to zero before minute 65, and
losing the gold crew at 68.1 let the town pay for four
Prophets and a Priest, plus ordinary troops and a hero.
It spent 955 gold in one update and missed Bronze. Separate
the fishing and defense questions. Use the eight old stalls at all four
roll counts above, keeping 1088 even if an alternative
defense would do better.

With the launch fix in all arms, try the earlier
[Temple queue limit](CLASSIC_MINE_QUEUES.md) and a Copper
version of the four-guard rule, then both. When down to fewer
than four guards, allow the short resource to take longer
than one income period to recover. Keep the requirement of
twice the soldier's cost in recent income and cap successful
exceptions at four in Copper. Keep all ordinary orders.

Start with zero extra draws on 1088, including exact replay
checks on inactive variants. If a variant changes an order,
compare on the three other roll counts too. Check when the
army first gets a paid replacement, actual Temple charges,
the first ten minutes of losses and gold deliveries, and
whether Bronze is paid. Use these as probes of a failure,
separate from the independent comparisons.

## Repeating the Temple test

The Temple limit alone changed one of four games on 1088 P2
with the new fishing rule. It addressed the large gold payment
in that game. Test it independently of the fishing rule, with
the usual starting scripts and the same four offsets on all five
[old mine cases](CLASSIC_MINE_QUEUES.md), even ones without
a trigger at zero. Use 1078 P2, 1140 P2, 1087 P1, 1092 P2
and 1117 P2. Count changes to paid Temple orders, gold left for
other purchases, gold deliveries, Bronze, workers and troops.
Look for towns where the wait leaves them undefended. Keep this
separate from the 1088 diagnosis and from fresh maps.

## Separate the cost of a ceiling from the benefit of earlier guards

For development only, inspect the 64 control logs on 1225–1240.
Count reports from Classic between its first Copper draw and
payment for Bronze with zero soldiers and a nonzero threat.
Restrict to periods after the town has asked for Bronze. Pick
up to five maps with the most such reports, using all four offsets
to rank them, then lower seed to break a tie. Skip maps with none.
These are known failures, so this is a test of the mechanism.

On each chosen map retain all four offsets. First try relaxing
the shortage rule below four soldiers while retaining all
existing emergency purchases. If it changes orders, compare
against the four-purchase ceiling used in the [1088 diagnosis](CLASSIC_COPPER_TRAINING.md).
Record early purchases, changes to the time without soldiers
under threat, losses over ten minutes, the timing of Bronze,
land workers, income and combat. Count purchases prevented by
the cap. Only a separate block of unseen maps can test generality.

## When a missing iron crew releases gold

In the exposure screen, losing the iron crew on 1238 P2
and 1240 P1 could release savings for a Temple despite
the presence of gold miners. Try the narrow version of
the [old idle Temple rule](CLASSIC_BRONZE_QUEUES.md)
specifically when gold is still staffed, no iron miners
remain and both metals are below the Bronze price.
Repeat the original Temple experiment on those two maps
and 1228 P1 with both sets of four offsets. Compare
direct payments, ten minutes of citizen deaths, gold
deliveries, the number and type of paid troops and the
time to Bronze. Keep both sets of probes on the original
controls. Do not extend their results to newly selected
maps without retesting any combined policy.

At this age all ordinary land troops in the standard
tech tree need either iron or gold. A large wood and
food surplus alone cannot buy them. The Market building
requires the Market civilization power and the WWI age
in [the tree](../../data/db/dbtechtree.csv). A scripted
currency exchange would bypass that requirement here.

## Pay only from the faster resource

On 1240 P1 both guard rules turned the one Bronze arrival
into a miss. Try the [income idea](CLASSIC_INCOME.md) for
emergency defenders only on 1228 P1, 1240 P1 and 1238 P2.
Keep every normal purchase, the existing threat test, the
idle-producer requirement, food for two citizens, and the
requirement to receive twice each price below the reserve.

With fewer than four soldiers in Copper, allow a longer
refill only when a *different* resource already takes at
least as many income periods to cover its own deficit.
Compare each charged resource's remaining shortfall after
the order with the other resource's deficit before the
order. If there is no positive measured income on either
resource, do not use it as evidence of spare production.
Use the same four offsets as the other guard tests.

Verify each exception against the logged income, prices and
stocks. Check the ten-minute danger window, the timing of
Bronze and later defense next to the two earlier rules. A
later withdrawal can still release the rest of the savings,
and income can change between decisions. These are selected
trouble spots from the development panel.

## Keep an active training line during a withdrawal

On 1240 P1 with the synchronized emergency guards, the town
had 525 iron left despite spending gold for guards. A large
evacuation left neither metal staffed at minute 94. The town
paid 510 iron for 17 Spearmen in just over 16 seconds.
Revisit the [older queue test](CLASSIC_BRONZE_QUEUES.md)
specifically during the minute after a home evacuation.

Keep the unit in production and allow a second one behind
it. Protect the saved amount only when a required mine is
unstaffed and the order would use that metal below the full
Bronze reserve. Limit land soldiers only. Leave citizens,
Temples, boats, training from surplus and all other cases
alone. No refunds. Compare against the matching control
with ordinary emergency spending, with the earlier guards
and with the synchronized guards. Start with 1240 offset
zero for each. Use all four offsets on all three exposed
maps on a version which actually prevents a deep queue.

Measure spending over 30 and 120 seconds, the soldiers
available, later mining, deaths, actual Bronze payments
and final outcomes. Check the clock even when losing the
mine would prevent the town advancing with either rule.

## Distinguish a slow launch from a blocked one

The first new intervention on 1300 P1 brought the second
boat forward only half a minute. The first boat in that
game had met the conditions for more than 90 seconds but
under three minutes before the next one appeared. Test
twice the original wait. Keep the same assignment window
relative to the scheduled departure. Run all eight old
stalls and 1300 at offset zero first. Check whether the
rule is inactive on 1300, and whether the launch succeeds
on the stalls with less early fishing time lost than leaving
them blocked. Keep this separate from the frozen 90-second
comparison on 1289–1416.

If the three-minute wait still frees launches, compare the
later departure at the other three offsets on all eight
stalls, including any failure. Then test it on a fresh
block of 128 starts (1417–1544), using the same seat rule,
clocks, prefix verification and follow-ups as the first
coast screen. Do not pool the screens as independent tests
of a single rule.

## Buy only when the last guard falls

In the earlier-guard test on 1228, three of the four first
purchases occurred when Classic counted no soldiers. On 1240
and 1238 the first changes were while one to three soldiers
remained. Try the same relaxation with zero soldiers only.
Keep the same three maps and all offsets, including every game
with no new order. Look for savings in the ten minutes after
the first change, later protection and the Bronze loss on 1240.
This threshold comes from seeing these games. Require a new
test if it looks useful.

## Repeat earlier training on new maps

On all three known failures, the version with fewer than
four soldiers and no cap on emergency starts improved
the minimum score and the maximum citizen death toll.
It also produced fewer Bronze arrivals and more fallen
soldiers. Select this exact version, `garrison`, to test on
1545–1560 with the ordinary alternating seat rule and offsets
0, 1, 5, 10. Use hospital Classic on both sides, playing
from Prehistoric through minute 150, then follow one-sided
timeouts through 300 as usual.

Count payment times, changed games and ten minutes of threat
and combat after the first change. Include quiet games when
evaluating the worst citizen toll, deposits after losses,
workers, military trade, strength and Bronze. Keep the cases
with real changes visible separately. If there are fewer than
four active maps, increase the sample by another consecutive
16 before considering any default. Keep the zero-soldier
variant and the withdrawal test out of this comparison.

## Retest repeat retreats on the Copper rolls

In the iron-only Temple test, the five changed games lost
42 fewer citizens over ten minutes and then 236 more. The
increase included 137 additional deaths with a repeat order
to the same refuge. On 1228 P1 offset ten, 57 of the 60
deaths during the worst two minutes followed a militia move.

Repeat the [original tests](CLASSIC_RETREAT_ORDERS.md#letting-a-worker-finish-a-move)
for a moving worker with a recent withdrawal. Skip the new
order if the individual goal already matches exactly, lies
within two tiles, or the last accepted group destination
matches exactly. Use the same 12-second memory and clear
stored destinations when workers join a fight. Use an
observer that leaves the order alone for a replay check.
For the [remembered destination](../../tools/classic_ai/pilots/recovery/roll-remember.patch)
apply `watchmove` and `samemove` first. Remember a target
only if the command was accepted for the whole group.

First take the iron-only rule on 1228 offset ten and
the ordinary hospital controls on that same start, 1238
offset five and 1240 offset one. Keep these cases separate.
Use verified accepted selections to match the first changed
group, then follow the same citizens on both sides for two
minutes. Check the entire town too. Compare changed orders,
deliveries, combat deaths with a withdrawal before contact,
late orders and the worst two minutes of losses. A changed
formation can affect even the workers who received an order.

For a rule that saves lives in the first groups without a
broad increase in immediate deaths, use all four offsets
on the three ordinary maps. Include all cases with no change.
Only then consider an independent screen. Never use later
death positions to choose a destination at runtime.

## Check the gold rule on fresh maps

Repeat the [gold rule](CLASSIC_TEMPLE_ROLLS.md) independently
on 1545–1560. Share only the controls with the guard test
and again use all four offsets. Keep the direct payment,
exposure, ten-minute losses, army and Bronze comparisons
even when the overall score is flat. Check each map's worst
roll and report changed games separately. If fewer than four
maps change, add 1561–1576 to check frequency. A rare trigger
or results concentrated on just one map will require separate
evidence before promotion.

## Compare the delays on the same fresh coasts

A 90-second delay on 1300 P1 advanced the second boat
by about half a minute. On 1307 P2 it advanced that boat
by over half an hour. Check the longer timer on all
ordinary openings in 1289–1416 where the shorter timer
gave a different order, including maps where the shorter
wait hurt. Compare fish, food, wood, the first boat's
return, the second launch and ages by minute 75. Use
the same controls and do not select on any later score.
The 180-second rule can only act after satisfying the
90-second condition. Count this as exploratory evidence.
Keep the separate test of the three-minute timer on
1417–1544 intact.

## Repeat group destinations on unselected maps

[Remembering the last retreat](CLASSIC_RETREAT_ROLLS.md)
saved 490 citizens across the twelve selected games but
cost one on the ordinary draws alone. It also cost military
exchange. Test this exact rule on 1545–1560. These maps have
not been inspected. Share the original hospital controls
with the guard and Temple tests while keeping each candidate
separate. Use the same seat rule, four offsets and clocks.
Run the first four maps first as a check on the receipts.
Keep all sixteen in the result.

Look for fewer repeat selections over all workers, fewer
deaths among the first workers kept moving, fewer deaths
in the first two and ten minutes and a smaller worst death
toll on each map. Check that a reduction in repeated
destinations does not cause a rise in dangerous changes
of direction. Count payment for Bronze, worker income,
troop losses, military exchange and the weakest score in
deposits after losses. Extend one-sided timeouts to 300.
Report unchanged games and maps as well as triggers. On
unchanged games require identical ticks and gameplay events
except for the extra diagnostic notice.

If early protection and performance on the weak rolls
hold and there is no major outcome regression, reserve
1577–1592 for both seats and all four offsets before
shipping. If a failure suggests a different rule, test
the change on known failures before using new maps.

## Build up fishing during Copper

On the [first 16 maps](CLASSIC_ROLL_PANEL.md), 15 candidate
towns made it to Copper. On each map pick the highest
and lowest score in deposits after losses at the shared
clock. At ten minutes into Copper the higher-scoring roll
had more boats on four maps, fewer on none. At 30 minutes
it had more citizens on 12 maps, fewer on two. Both
comparisons are retrospective. Boat counts can go up
because an enemy attack failed.

On 1240 P1 the strong roll went from nine boats to 22 in
ten minutes. The weakest roll kept nine despite a large
wood surplus. During Copper the normal request for a
fishing boat depends on having an idle citizen on land
and a shortage of workers assigned to food. Compare two
changes, separately, from the same four offsets and frozen
controls used in the panel.

* `busy` keeps the food assignment test and lets the dock
  request one more boat even when all citizens have jobs.
* `oars` tries the same request when wood covers four boat
  purchases. It can also act when the current food assignments
  reach the target. Leave the normal request alone if eligible.

In both cases limit the extra request to Copper on the default
early economy, only when there is already an active fishing boat,
none available for reassignment, a built dock, known capacity
for more boats and at least the price in wood. Never start a
second request while a boat is wanted or in production.
Retain the normal price, cadence and population limit.

Start with the two extreme rolls on 1228 (10 and 5), 1233
(0 and 10), 1235 (5 and 0) and 1240 (0 and 5), including
the stronger controls in case they lose ground. Count requests,
paid boats, lost boats and actual fish deposits. Compare
workers, deliveries, metal crews, army, raids, deaths, Bronze
payment and arrival, and deposits after losses. A policy that
buys additional boats and raises fishing income without
repeatedly diverting workers and wood from better uses can
advance to all four offsets on the development panel. Use
a new block of 16 maps for any further test. Do not add the
Stone launch rule to this comparison.

## Protecting the dock after a delayed launch

[Two exposed coasts](CLASSIC_DOCK_COSTS.md) account for
93 of 101 boats lost without a first delivery in the old
three-minute launch trials. Try the [two historical producer
filters](CLASSIC_COASTAL_DEFENSE.md#when-the-dock-itself-is-under-attack)
again on 949 P2 and 1044 P2, offsets 0, 1, 5 and 10.
Keep the three-minute maneuver in both arms and their
control. Begin the production checks in Copper to preserve
the entire opening, and only for towns using this opening.

* `portfire` applies `dockfire` to each potential producer.
  Exclude a dock when a visible armed enemy that can damage
  fishing boats can hit within three tiles of it.
* `porthold` applies `yardhold`. Exclude a dock when the AI's
  own danger reports cover it.

In both cases retain the existing request and consider all
other producers. Military training and already paid boats
are unchanged. Compare accepted orders, first exclusions,
losses without delivery, losses to ships, actual fishing
income and wood use at the same clock as well as both towns'
army, workers, casualties, economy, advancement and result.
Check that nothing changes before the first exclusion.
If either filter prevents empty losses while maintaining
deliveries on both coasts, examine it on independent maps.
These two maps cannot confirm a change for ordinary games.
Keep this test separate from the unselected launch study.

## Which direction does the first frigate explore?

On 1240 P1 the first Copper frigate received the same
exploration command at minute 71.6 on the two extreme rolls.
Its first recorded hits were near (33,41) on the stronger
roll and (79,69) on the weaker one. The [passive demand
observer](../../tools/classic_ai/pilots/recovery/roll-demand.patch)
shows the weak roll had nine working boats and enough
wood. Its known local fish justified just two to four
boats through minute 85. Verify all eight demand replays
against the same controls as the previous fishing test.

Try one move using the exploration manager's own idle ship.
On a mainland Copper opening with at least four fishing boats
and no unmet local demand, move once to a known water tile
of the same sea on the unexplored edge near town. Prefer
a wider view of unexplored tiles. Skip recent danger and
known armed enemies near the destination. Then leave
exploration on its ordinary schedule. No extra ship or
changes to production.

Try `soundings` on the same eight selected starts. Keep
the passive observer on both sides. Record the move and
the first change in the local target, additional fishing
payments, actual food, and military costs. Assess within
five and ten minutes of the order as well as at 30 minutes
after Copper and the shared cutoff. If the town discovers
useful fish sooner and delivers more food on multiple
maps, repeat all four rolls on the panel and check for
delayed attacks and lost ships before testing fresh maps.

## Include shallow water in the survey

The original survey required the destination water tile
to have no land region. In both 1240 replays the first
frigate could see 95 charted water samples near home and
none passed that test on its sea. [Shallows can belong to
both regions](../../crates/ee_sim/src/astar/path_area_kind.rs).
Retest the same eight starts as `shoals` changing only that
check. Keep the requirement for a known tile on the same
nonzero sea and an unexplored edge. Check the accepted move
against its receipt, then verify fishing demand, income
and the later game as before.

## When a withdrawal changes direction twice

On 1545–1560, duplicate suppression removed most immediate
repeats but workers received more orders that turned back
toward an earlier retreat destination. Collapse consecutive
orders for the same tile on both sides. Within each chain of
withdrawals up to twelve seconds apart, count a return to A
after A, B, including A, B, B, A. Another job ends the chain.
The first ten minutes after the change improved from 116 to
81 such orders. Later the count rose from 490 to 714.

Check whether the group can stay on course when ordered
back to A. Track the last two distinct accepted group
destinations. Respect the existing twelve-second limit on
each leg. Leave the current victim free to redirect, allow
a new one-way change, and never keep a moving worker on
course to a destination where the AI knows of recent danger.
When targets differ by at most twelve tiles, permit the
ordinary redirect.

* `course` skips these long returns and leaves requests for
  the same destination alone.
* `holdcourse` applies the same check alongside the suppression
  of repeated destinations in `remember`.

The three maps below include large reversals under either
policy. Begin with offsets 5 and 10 on 1546 and 1557 and
1 and 10 on 1549. Keep `home` and `remember` as separate
references. Look for fewer people ordered back, survival
in the first affected group and the first two and ten minutes,
the worst later losses, recruitment, army, deliveries and
the full outcome. If the direct effect holds, retain all
four rolls on these maps. Keep any new maps separate from
this diagnosis.

## Distance and open jobs on a metal survey

On 1238 P2 the [third mine survey](CLASSIC_ROLL_PANEL.md#finding-iron)
found a productive iron site after four orders. The scout went
back and forth across town, on offset one from (60,44) to
(76,68), (52,36) and (76,76). Try two changes to that same
policy separately.

* `arc` keeps the same first four possible destinations.
  Among eligible ones, pick the smallest sum of squared tile
  distances to the idle explorer and to the town. Leave the
  40-tile radius, recent danger, known enemy and previous
  destination exclusions intact.
* `quarry` keeps the original route. Before taking the scout,
  count jobs available on active iron and gold sites within
  the survey radius. Use the economy's ordinary checks for
  a vacant job and keep occupied jobs in the count. Only
  divert the scout if a needed metal has room for fewer
  than three crews and fewer than three crews assigned.

Use the first two hospital offsets from the original shortage
screen, zero and five, on 1194, 1207 and 1211. Add the same
offsets on 1228 and 1238, one long trip without a reported
payoff and the repeated crossings. Run the ordinary player
and `third` as controls. Compare intended trip length,
delay to the next command, new sites, full staffing, useful
deliveries of both metals and the usual outcomes at matched
clocks. A shorter move alone is insufficient. If a change
keeps the staffing gains and improves deliveries or avoids
wasting a trip without losing the third mine, repeat it on
the other two offsets and check the supplied cases before
using new maps.

## The other player on each coast

The three-minute rule cleared all three fresh stalls in
1417–1544 and all three were in seat one. Repeat the exact
rule on the **other** seat on all 128 maps. Keep Low
Continental, the original script revisions, simulator and
75-minute screen. Include all the inactive pairs. Follow
all affected openings through minute 150 at offsets 0, 1,
5 and 10 with the usual one-sided extensions.

Report the two screens separately. For each changed opening
compare launch time, food from fish and from all sources by
minute 60, wood, Copper and the first boat's contribution.
Review the number of paid and lost boats, citizen deaths,
army and the weakest rolls through a common cutoff. Check
any change in outcomes and any sign that the boat failed
to return to fishing. These maps have been used before.
The two players share a map. The second seat is a check on
whether the result holds for the other player.

On 1469, four timeouts on each side concealed a large
difference in remaining troops at minute 150. As a
separate exploratory check, extend **every** timeout in
the first group of affected openings to 300 minutes,
keeping the 150-minute comparison intact. Apply this
check also to the opposite seat if a game triggers the rule.
Include all rolls and verify each extended prefix.

## A larger army while waiting for the next age

On 1469 P1 the earlier launch had 168 soldiers at minute
90 across four games. It had 98 by minute 105. The original
rose from 78 to 272. That change came before most of the
losses at sea.

Repeat both openings on all four offsets, logging the
[backup defender choices](CLASSIC_BACKUP_DEFENDERS.md)
even above 24 soldiers. Check ticks and gameplay events
against both originals. Examine 75–90, 90–105 and
105–120 minutes separately. Where there is no paid
military training, check for pending recruitment, idle
producers, money for a soldier, a hold for an age and
the number of requests that could be paid out of excess
income. Inspect attack and loss records as well. Only try
a spending change if the idle army could plausibly train
replacements from a resource that will finish saving
before the slowest one. Treat all eight games as diagnosis.

## Choosing a miner once a raid makes contact

[An older trial](CLASSIC_MINE_RAIDS.md) preferred an exposed
busy citizen within two tiles of a known gold or iron mine
to another citizen up to six tiles closer. It changed four
long games and rarely fired elsewhere. In one game the
enemy lost more than 3,700 metal. In another it earned more
than 4,200 extra. Test the same choice again. Keep route,
recruitment, tower exclusions and all other target priorities
unchanged. Apply it only to a raiding party in Copper or later.

Use the four changed maps and original seats, 895 P1,
898 P2, 899 P2 and 902 P2, this time with the hospital on
both sides and playing from Prehistoric. Start with offsets
0 and 5. If any order changes, add 1 and 10 to all four
maps. Measure the first effect, target changes, citizen
kills by the raid parties, victims working or recently
working on metal, actual gold and iron deposits, the
military cost, age timing and game outcomes. Keep the
original map set intact even when there is no opportunity.
Require identical gameplay on inactive rolls. Use the
ordinary one-sided extensions. A fresh test will require a
direct gain against enemy workers or their deliveries.

## Test the job check on new maps

On five selected maps with four offsets the job check
raised the count of games with three full iron crews at
the same time from six to 15. The gold count fell from
17 to 13. Both metals gained deliveries at the shared
cutoff. These totals may depend heavily on the selection.

Test the unchanged `quarry` rule alongside `third`
and the ordinary player on 1593–1600. Use offsets
0, 5 and 10, P1 on remainders zero and one modulo four
and P2 otherwise, through 150 minutes from Prehistoric.
Keep the Copper opening check, common observation clocks
and one-sided extensions. Test the number of new sites
staffed, simultaneous full crews and deposits for both
metals through the opening half hour and full games.
Keep games that reach neither Copper nor the first diversion.
Track the time and distance spent surveying, lost workers
and military, the adjusted deposit lead, army left and
Bronze. Use all four offsets on a separate 16-map set
only if there is evidence of actual extra working mines or
metal income. Check both seats before a general rollout.

## Train from excess income at idle producers

On the four earlier launches on 1469, the passive probe
recorded 236 production samples from game minute 90 to
105. At 127 the army had nothing in training. At 53
there was a request with a free producer and enough
stock, but the budget held it. At 39, one purchase
would have kept the slowest resource's estimated wait
unchanged. These are observations, and the same unit
can appear many times.

On the same opening with the three-minute launch, from
Bronze through Middle, permit one extra ordinary land
soldier after the normal orders. Require a fully reserved
advance, an idle military queue, a pending request, an
idle producer and the ordinary job-based economy. Leave
food for two citizens. If any required resource is short
without measured income, keep the old budget. Require
a positive projected wait at the old price. Protect that
wait after the purchase on every resource. Try the rule
with these two different limits.

* `recruit` allows a purchase as often as the line
  becomes idle.
* `measured` also restricts any one purchase drawing on
  the reserve to half the corresponding recent income.

Begin on 1469 offsets 0 and 1, where the player had
a long interruption and where it had little surplus,
respectively. If payments occur, complete all four
rolls including unaffected games. Verify purchases and
check land soldiers, later defense, ordinary citizen
training and timing of the next advance, the military
exchange and all other outcomes. A delayed advance is
possible because the forecast is a snapshot. Keep these
tests separate from the launch experiment.

## Test replacement training away from the selected dock

On 1469 both rules ended with more land troops over four
rolls and fewer observations under a stronger threat.
Both spent more on fallen soldiers and sent fewer raiders.
Try them without the earlier launch on 1545–1552, the first
eight maps of the early guard screen. Reuse the frozen home
controls. Play the same seat and all four offsets on each
map from Prehistoric to minute 150. Follow one-sided
timeouts to 300 minutes. Keep a shared scoring clock per map
and a separate pair table where a third policy ends early.

Check every payment against the published estimate. Count
the effect on the closest fifteen-minute report after the
first payment, and on later army strength and exposure.
Check ordinary citizen orders, citizen deaths on both sides,
raids, military exchange, age timing and the deposit lead.
Watch especially for spending that prevents the next age or
trains idle armies without protecting workers. Do not select
on the count of extra orders. A stronger defense with costly
delays calls for a narrower test. Use separate maps for
confirmation.

## Focus only on a working group at one mine

In the four first changed attacks under the broad miner
rule, Classic identified one likely miner twice, two
once and six once. Only the last gave more soldiers to
recent metal workers and killed more of the selected
citizens within two minutes. This suggests prioritizing
a working patch over one moving individual. It also
creates considerable selection risk.

Require a half crew of three busy workers together within
two tiles of one visible nonempty mine. Give every exposed
citizen within two tiles of that patch the same preference,
including workers walking back and forth. Require at least
one exposed alternative outside those patches. Retain the
same preference weight, cover checks and ongoing pursuits.

Check the four changed attacks first. Then play the remaining
twelve games on those four maps regardless of who won, using
the same openings and matched home controls. Follow the
initial targets for two minutes, count recent metal workers
and look at the effect on enemy deposits and army losses.
Treat this as diagnosis on selected maps. Require evidence
of broader use before any independent confirmation.

## Repeat the half-crew rule away from the old raids

All three maps where the half-crew rule changed orders
saw fewer enemy metal deliveries. Only one of the five
different initial decisions sent more attackers to recent
metal workers. On another map the same change sent 14
soldiers to five recent miners on two rolls and had opposite
long-run effects. Check subsequent raid launches, time to
a new raid and the source of the kill difference on that map.

Test the unchanged half-crew rule on 1545–1552 in the same
seats as the other pilots there. Use the ordinary controls,
four Copper offsets, 150 minutes from Prehistoric and the
ordinary one-sided extensions. Require real changes to
orders. At the first change, measure attacks on recent miners,
hits and kills on those target IDs and their deliveries in
the next two minutes. Across the game measure enemy metal
deliveries and miners killed by the active raids alongside
civilian and military losses, ages, workers and the lead
after losses. If there are fewer than four affected maps,
extend to 1553–1560 before deciding whether the opportunity
is common enough. Reserve independent maps for confirmation.

## Follow survivors into the next party

On 895 P1 offsets five and ten the half-crew rule
made the same change at 48.44 minutes. The first two
Copper raids returned the same number of soldiers.
At minute 52 both armies had 34 units in three groups
on each roll. On five the largest group had 25 and a new
party soon took 23. On ten the largest had 15 and no
party left for another thirteen minutes.

Replay those two offsets with both policies up to 75
minutes. Verify every tick and event through the replay,
excluding exactly the new log lines. Trace the soldiers
from the second party through the open orders in the main
army. Measure the mix of classes requested, who took
survivors, how many were available for a new raid and when
the next one actually left. Use that evidence before trying
to preserve a raiding force.

## Losing known mines after Copper

On 1595 P2 offset five the AI ended 150 minutes with
14,031 food, 9,483 wood and 10 iron. Both former home iron
sites were empty with a recent threat. The second full iron
crew was working by minute 72. The land army fell from
23 around then to two by minute 80. The known mines also
emptied. A scout alone could not restore those jobs.

Replay 1593 P1 and 1595 P2, the two of the first three
new survey maps with the largest citizen losses. Use offsets
0, 5 and 10 and the full passive army observer. Check each
game against the complete unaltered run. At each sample
after Copper, separate a completely idle army queue with
no usable building, a missing resource, an alternate troop
available, a reserve hold and the other reasons ordinary
orders were absent. Look at the minutes before a mine went
empty as well as the aftermath. Distinguish a town that
knows no mines from a town under siege. Test the resulting
decision first on the affected rolls.

## Keep one intact party available until the next raid decision

In the short 895 replays the main army filled eight or
nine open slots with members of the second raid on three
rolls, two on the fourth. The three smaller pools fell
below the normal launch threshold of sixteen soldiers.

From Copper through Bronze, when a retreat returns every
member alive with at least sixteen soldiers, hold the first
sixteen out of open requests for the main land attack
until the next regular raid decision, at most a minute.
Allow defenses to take them. Cancel the hold immediately
for a home threat. Keep all other ways of forming attacks,
the normal launch conditions, home reserve and orders.
Do not renew an earlier hold unless another full party
returns. Run ordinary Classic against this rule on 895
P1 offsets five and ten. If the rule changes an order,
repeat all four offsets, including zero, and test with
the half-crew targeting rule on the original four maps.

Compare departures after an intact return, the IDs reused,
active raid damage and the main force's own attacks.
Check whether faster dispatch simply repeats a retreat,
whether the AI still protects its own workers and advances
and whether the opponent actually loses metal or workers.
A higher number of dispatches does not justify adoption.

## Does the dock count as a land defender?

On 1595 P2 offset five, a frigate appeared at the same dock
in every production report from minute 109.76 to 150,
with one accepted order. This counts as a busy military
queue even if no soldiers are in training. When the town
could not buy its requested unit, it also often had a free
archery building and enough to pay for a different class.

Run two separate pilots on 1593 P1 and 1595 P2, offsets
zero, five and ten, using the frozen controls from the
[metal study](CLASSIC_METAL_SUPPLY.md). Start in Prehistoric,
follow through minute 150 and extend one-sided timeouts.
Keep both players on ordinary rules through Copper. Check
Bronze, where 49 of 52 observations with an idle land
force, a stronger threat and an affordable unrequested
alternative occurred.

* In `landguard` apply the existing emergency budget only
  when no land soldier is in production or waiting. Keep
  every other check including the income protection, soldier
  threshold and pending request. Ignore a warship or other
  non-soldier for this decision only.
* In `standin` retain normal emergency purchases. After all
  regular orders, when outmatched with fewer than four in
  the army, no land soldier in production or waiting and
  pending requests for land troops that the available
  buildings and budget cannot fill, allow a different regular
  soldier from an idle producer. Use the ordinary budget,
  reserve food for two citizens and choose the lowest total
  price, then class name. Leave the original request alone.
  Allow at most one at a time and respect population limits.

Check the order that actually changed and whether the
waiting force, class and price fit the rule. Count threats,
land strength, empty iron sites, citizen and military losses,
the adjusted deposit lead and the timing of the next age.
Separate the first ten minutes of exposure from the later
outcome. A queued unit can still be blocked from emerging.
If a rule fires and produces real improvements for the
defenders, check it on fresh maps before adoption.

## Follow the emergency purchases on other coasts

In six ordinary games on two exposed maps, `landguard`
issued just one extra order. The town lost 31 fewer
citizens in the first ten minutes but had fewer soldiers
and saw far less enemy pressure. That one result cannot
show that the soldier saved them. `standin` acted in
three games. In the ten minutes after the first purchase
20 more citizens died. Later on there were 40 fewer
reports without a soldier under threat. The eventual
citizen toll was 38 lower across both maps.

Test each Bronze rule unchanged on 1553–1560, with the
same seat and four offsets as the early defense trials.
Use ordinary Classic as control. These maps were set aside
for defense studies and had no part in choosing either
production rule. Use the last shared sample through 150
minutes on each map. Extend one-sided timeouts. Require
the new order and cost to match a payment. Compare the
first ten minutes and the rest of the game, worker deaths
and continued iron production, pressure, army strength,
the cost of casualties, age arrivals and the lead in
deposits after losses. Check whether one map or offset
accounts for any improvement.

## Stop buying replacements when the town is safe

Across 1545–1552 the additional spending helped in the
first ten minutes. With the original income projection
the army paid for 947 soldiers through the new rule by the
common cutoffs. Only 144 of those payments came with fewer
than eight soldiers on hand. The town lost fewer workers
early and more overall.

Try two restrictions separately on the original projection.
Keep the full age reserve, projected wait and two-citizen
food check, ordinary relief, military queue check, unit
requests, producer and ordinary docks. From Bronze
through Middle, `eight` stops these extra purchases at
eight soldiers. `pressure` stops whenever the detected
threat is no stronger than the current army. Record army
size, strength, threat, the troop and its payment.

Start on 1546–1549, offsets zero and five. Include the
heavy losses on 1546, the weaker military exchange on
1548 and two other maps. Continue only rules which
change orders. Complete the same eight maps and offsets
as the broad spending rule before choosing a candidate.
Use the ordinary player in the same seat, 150 minutes
and paired timeout extensions. Track the same first ten
minutes, troop strength, citizen losses on both sides,
mine staffing, enemy pressure, advance payments, age
timing and adjusted deposit lead. Another fresh test is
needed for any promising change.

## Separate ordinary attacks from raids under towers

The [loss ledger](CLASSIC_TOWER_LOSSES.md) suggests two
different questions. A released attack group may follow
civilians past a tower even when it could fight that tower.
A small group may also chase soldiers through that position.
An order aimed at the tower can already be the right play,
especially with siege or a large force.

On ordinary land attacks, compare leaving covered workers
and boats alone with looking for an exposed tower before a
protected target. Keep soldiers within fighting range,
ordinary open targets, siege, raids, defense groups, fleets
and the dedicated town assault on their existing rules.
Use the ordinary economy. First check 1548, 1549, 1551 and
1552, draws 0, 5 and 10. The first three are selected for
heavy losses. Include all offsets on the full eight maps
before extrapolating a result. Track tower loss, kills,
enemy economy, buildings destroyed, living troops, training
and outcomes. A rule that avoids fighting altogether can
improve the exchange rate while making the opponent stronger.

Independently check the unconfirmed defense moves on
1551, second seat, five draws. Instrument the actual return
value, target and intermediate point. If the town rectangle
can name a missing tile, keep both random draws and replace
only such destinations. Repeat the original case, search
for independent occurrences and check the guard's arrival.

## Can a town guard actually reach its post?

The [tower-loss audit](CLASSIC_TOWER_LOSSES.md) found 188
moves without receipts from one 15-soldier guard on 1551.
Logging the return value showed that every one failed with
`bad_argument`. A random point inside a town's building
bounds can be outside the playable map. Draw both
coordinates as before. Replace only a missing tile with
the centre of those bounds, falling back to a known
building of the same town if the centre is missing.

Replay 1551 +5, other assignments near map edges on
1550 +5, 1553 +10, 1558 +1 and 1559 +1 and +10, and
1548 +0. Count failed moves, first arrived samples,
changes of assignment and changes in outcomes. Compare
the original and new policy before any deployment with
the ordinary draw across 1545–1560. Recheck the selected
cases on the newer engine. Include saves around the actual
intervention on 1551, 1559 and 1550. Use the selected games
to test whether the groups can reach their assigned posts.

## Why are land defenders repeating their orders?

The six observer replays used for the
[tower-loss audit](CLASSIC_TOWER_LOSSES.md) include
3,558 accepted moves for at least three units that repeated
a destination within 1.6 seconds. In 3,556 of them the
caller was a land guard or pool group still marked as
fighting. That state clears the waypoint timer on every
step. A guard coming back from combat can keep reissuing a
ten-second order every second.

From Copper, use the existing Classic guard setting for
ordinary games to resume movement after a fight. Compare
all army and pool defenders (`march`) and the pool alone
(`poolstep`). Look for changed command volume and return
to posts on 1546, 1548, 1549 and 1551, draws 0, 5 and 10.
No new station changes or emergency funding in either arm.
Keep pre-Copper play identical. Count military and citizen
losses, strength, deposits on both sides, ages and outcomes.

On the first three completed maps `march` almost eliminated
rapid repeats but lost more citizens. The army can treat
the transition to moving as the cue to assign a new job.
In `backpost`, require a returning land guard to get back to
its post before that review. Use the same cases. Extend
promising versions on the same eight training maps, then
ask whether another eight maps support them.

## Can we leave a walking guard alone?

The four-map [return experiment](#why-are-land-defenders-repeating-their-orders)
cut rapid repeats from 4,059 to one. Citizen deaths rose
from 1,013 to 1,355. Waiting until arrival for task review
did not recover that loss. The moving state also changes
the timer from immediate retries to a ten-second wait, even
when a soldier is idle or engaged.

Test `stride`, a narrower rule. Preserve the state and
task review. On a post-Copper return, skip only an exact
repeat to the same waypoint within 2.1 seconds of an
accepted order when every available member is still moving.
Let a guard that has stopped, resumed fighting or changed
direction issue another order immediately. The risk is
losing control of a straggler. The direct measure is fewer
rapid repeats without losing arrivals. Compare the same
four map and seat pairs at 0, 5 and 10 draws. Include both
sides' positions and the ten-minute loss windows. Hold the
guard post repair out to isolate this comparison.

## After the miner dies

On 1545–1560 the [crew preference](CLASSIC_MINER_RAIDS.md)
killed 17 more miners without a material change in enemy metal
receipts. Check the same games for the speed of replacement.
This is exploratory. Keep the two policies separate and start
at each tested player's Copper transition. Identify raid deaths
by party roster and final hit. Count a victim doing metal work
or last delivering that metal in the previous five minutes.
Trace accepted, named gathering orders against mine IDs in the
victim's reports. Report the share of deaths we can actually
link to a mine. Do not fill in missing jobs by distance alone.

Track one five-minute interval from the first linked loss on a
patch. Keep subsequent losses in the same interval and require a
full five minutes before the shared cutoff for recovery rates.
Compare workers and shipments with the previous five minutes.
Look for the first new order after the hit, a worker absent
from the preceding deliveries making two deliveries from that
assignment, and a return to the preceding rate. Check other
sites of the same metal too. Assignment, an active new worker
and recovered production are different measures. Use receipts
only for analysis. Neither policy can see the enemy's orders
or accounting.

## Test the substitute soldier on more towns

After the two original examples, on 1553–1560 only `standin`
placed new orders, in two games. Both towns lost fewer citizens
but more completed buildings. Test the unchanged substitute
rule on 1561–1576 using the same alternating seats, Low
Continental and 150-minute clock. Use all four offsets and
share ordinary controls with the guard and gold experiments
if they reach these maps. Leave the separate 1577–1592
reservation intact. Count accepted payments, exposure and
citizen deaths in the first ten minutes, deaths and completed
building losses through the common clock, military strength,
iron, ages and the adjusted deposit lead. Repeat one-sided
timeouts through minute 300. If the trigger remains rare,
inspect the blocked classes and costs before any wider test.

## Choose a staffed mine before leaving for the next target

The [crew test](CLASSIC_MINER_RAIDS.md) kept the ordinary
destinations. Enemy receipts appeared to fall much more when
a raid actually reached a mine. Test a change at the point a
land raid needs its next destination. Do not change launch,
retreat, target selection in combat or home defense.

From Copper in a regular game, prefer a reachable gold or iron
mine with at least three of the intended opponent's visible,
busy citizens within two tiles. Skip empty patches, the
previous destination and sites close to known armed buildings.
Prefer more workers, then a shorter walk as estimated by
straight-line distance. Keep the ordinary gathering spot or
town when there is no such mine. The players see no enemy
ledger, work assignments or hidden citizens.

First use 1545, 1554, 1555 and 1559, all four offsets.
These maps had repeated losses of miners and are selected for
diagnosis. Check the number of actual target changes, losses
within three tiles, enemy metal deposits, military cost and
citizen losses for both players. If current visibility is too
rare to steer raids, test a short memory of observed crews.
Do not pick winners on this sample. Use other maps before any
decision about defaults.

## Give a party one minute and a half to use a mine sighting

On the four selected maps, several parties made a new choice
while almost no enemy workers were still visible. On 1559,
the first change turned toward six workers at 85,65.
The ordinary party named a spot just over three tiles from the mine
about 51 seconds later. Another change shifted the destination
only one tile along each axis.

Try a second destination rule on the same sample. Require
three citizens of the same opponent last seen within two
tiles of the same mine and within two seconds of each
other in the last 90 seconds. Memory has positions but
no activities. Discard a sighting contradicted by current
vision. Leave an ordinary goal within six tiles alone.
Keep the reach, previous destination, arrival and tower
checks. Do not change where a fight is pursued. Check the
first different target and all the ordinary metrics. A hit
taken by the party locates one of its members and a hit
delivered locates its victim. Neither proves that the
whole group arrived.

## What could a Bronze town buy before the cavalry arrived?

Across the five games where paying earlier for a Copper guard
changed play on 1545–1560, citizens lost in the first ten
minutes fell by 21 while later deaths rose by 171. The largest
two-minute loss on 1549 P1 offset one included 45 victims of
Knights while the defender was in Bronze. The defender had
food and wood and very little gold. The army was already
outnumbered by a wide margin. A late collapse cannot by itself
show whether the early guard should have been purchased.

Replay the five changed pairs with the existing observation
of land requests, available classes, producer queues and the
actual post-order stock. Require the observation to preserve
ticks and orders. Inspect the ten minutes before each side's
worst later two-minute interval. Look for interrupted mining,
budget and queue constraints, an idle producer that could
make a different class, and the age and force gap before the
first deaths. Treat these games as diagnosis. Use neither the
timing of a later loss nor the opponent's accounts in a rule.

## Train in a second building when one queue is full

On 1549 P1, before one of the larger cavalry losses, one
building was already training a land soldier. The town
still had outstanding requests and a free building able to
train a Phalanx with food and iron. Counting all soldiers in
a queue as available protection can leave another building
idle. This is distinct from the [empty queue test](CLASSIC_SUBSTITUTES.md).

Test a change to the ordinary Bronze policy only. Require
exactly one producer actively training a land soldier,
an outmatched army with fewer than four soldiers, a
regular land request and no ready requested class. Count
active producers separately from the paid orders behind
them. At an idle producer try the cheapest eligible regular
soldier without an existing request. Respect the normal
budget and keep food for two citizens. When both the new
unit and a pending request need the same resource, leave
enough for one unit of each requested class considered
individually. A shortage of one resource should not freeze
an idle producer that needs none of it.

Use ordinary home controls on 1546, 1549, 1551 and 1557
with the four Copper offsets. These are diagnostics selected
from the earlier guard study. Count purchases, active
production, exposure, the first ten minutes and the rest
of the game. Also check food and iron, civilian and building
losses, army strength, military trade and outcomes. Do not
change what the AI trains before Bronze. If the second
building helps, try the rule on other maps before any
decision about a default.

## Pay for a defender before an attack empties a town

In ten selected [production histories](CLASSIC_NEW_GUARDS.md#which-defenses-failed-later)
the ordinary budget denied an affordable, requested soldier
at an idle producer in 206 checks before severe citizen loss.
In 169 the military queue was empty. The late attack on 1549
had almost no gold income while some iron was still available.

Test only the second chance to fill an existing request.
Preserve every ordinary and relief purchase. Require an
outmatched town with fewer than four soldiers, at least
twelve workers, no military training active or queued, full
savings for the next age and a shortfall beyond three income
periods. Allow this only in Bronze and the Dark Ages. Keep
food for two citizens. Respect affordability, technology,
idle production and ordinary land unit restrictions.

* `earn` requires twice each price from the latest income
  if paying would touch savings. Drop the requirement to
  refill the entire age shortfall in one period.
* `buffer` keeps that option. When income is too low,
  also allow the purchase if the current stock of each
  affected resource covers six such payments. This tests
  a temporary reserve against a shortage of income.
  It can spend again after a unit finishes.

Check the ordinary openings on 1546, 1549, 1551, 1557
at offsets 0, 1, 5 and 10. Compare the first different
payment with stock, price, reserve and income. Measure
danger reports, citizen losses and the flow of resources
over ten minutes, then later losses, military cost, age
progress and the worst draw on each map. Use a separate
comparison on other maps before accepting either rule.

## Ordinary attack groups under tower cover on both seats

The first 16 maps for `shade` (1545–1560) showed fewer
citizen deaths on ten maps, more on four, two flat.
Completed building losses also fell. Military casualties
rose, and the economy changed direction across the two sets
of eight. The earlier comparison with `breaker` stays in
development. Freeze `roll-shade.patch` as tested. Use
the same ordinary game, player scripts, hospital policy
and simulator as on 1545–1560, without other candidates.

Confirm on 1601–1616, both seats on every map as the
tested player, both policies, 0, 1, 5, 10 draws from
Copper, through minute 150. Extend one-sided timeouts to
minute 300 with full prefix checks. Use the original
map-level comparison, keeping all games and all unchanged
pairs. Compare the weakest rolls within a seat first.
Report both seats, ordinary draws and whole-map results.

Check the direct cost of soldiers killed by armed
buildings and firing towers. Count military units lost,
replacement cost, enemy economy, citizen deaths on both
sides, completed farm and other building losses, troops
left and adjusted deposit lead. Winning by avoiding
unprofitable pursuits is plausible. Losing pressure while
leaving the enemy economy alone is a risk. Require support
from fresh maps before any promotion. No tuning on this
set. If the result is mixed, keep the pilot separate.

## Check a second producer away from the selected towns

After three active pairs in 16, keep the same `second`
rule on the next 16 maps (1561–1576). Use the same
controls, four offsets and baseline script as the
`standin` trial on those towns. Score the two at their
own matched times. The additional producer can act
in a different situation, so count which towns and
purchases change under each rule. Check both the first
ten minutes and all later losses. No combined arm or
changes to the queues on this set.

## Recheck the old mining budget on current towns

[Metal Hold](CLASSIC_SCREEN.md#metal-hold-on-unseen-openings)
added income and improved the exchange on the old 80–95
comparison, but the extra storage permission check and
one large change in citizen losses made attribution hard.
Keep today's permission check on both sides and replay just
the alternative mining budget. Use the same five pilot
patches with the current call signature of `update_pending`.
The overlay is `ore`. Leave the starting economy, research
timer, opponents and normal age reserve in place.

Start on 1545–1552, offsets zero and five. These are
development openings used in other trials. Count miners
at selection, accepted orders, stock after payment and
time to the first changed order. A request alone confers
no mining benefit. Compare deposits by metal, receipts per
worker, age arrivals, lost workers, soldiers and buildings,
unit exchange and adjusted lead. Check which resource is
already plentiful. If there is a measurable gain in
mining, add one and ten extra draws and the next eight
maps before proposing any follow-up. Use independent
maps for a decision. Do not combine this with emergency
training.

For each first Bronze mining order accepted under the
trial, compare both sides of its policy pair at that
same payment time. Report the preceding ten minutes and
the following ten after a two-minute allowance for the
queue and research. The allowance is an analysis choice.
An order receipt does not prove completion. For each
window count credited deposits, carried loads before the
drop-site bonus and estimated worker-minutes from the
last half-minute sample. As a second indicator compare
the time between full 15-unit loads delivered by the
same citizen to the same building. Exclude incomplete
windows from rate comparisons and count them. Retain
the whole game in the main comparison regardless of
exposure, onset or offset.

## Can the mining rule follow the current scripts?

The [first eight-map comparison](CLASSIC_MINING_BUDGET.md)
identified enough purchases to check the implementation.
Preserve the prices, waiting periods and choices from that
comparison. Use names from the game's technology tree, the
named Bronze era and the existing land economy switch.
Keep other modes on the ordinary research manager. Report
the request separately from the eventual purchase.

On 1545, 1547, 1548 and 1551, compare the historical
`ore` overlay with the named `mining` implementation.
Use the current scripts on `7284b8dc55` and the ordinary
draw from the same seats as before. Match all gameplay
events (allow the renamed selection message), ticks and
research orders through the full 150-minute budget.
Check a reload with the second upgrade selected and its
producer still waiting, if that interval recurs. This is
a replay check, separate from the policy comparison.

## Mining on the third playtest map

Keep the [third playtest setup](CLASSIC_GAME3_REMATCH.md#the-high-map)
separate. Compare the named mining rule in P2 with ordinary
Byzantine Rome. Both play an unchanged Classic opponent
in P1 with the local player's civilization bonuses. Use
the current scripts and simulator from `7284b8dc55`.
Start in Prehistoric on High Continental 1323416794 with
the same four draws, the same clocks and the same timeout
rule. Compare orders, metal work, delivery totals, the
army, building losses, citizens and age timing. One map
can show what the AI did in that situation. It cannot
supply a second estimate of general strength.

## Wood in Copper

Start on 1546, 1558, 1560 and 1559 with draws 0 and 5.
These are development maps picked for time with at least
ten cutters and under 100 wood before Hand Axe. Count
only Copper and later samples at 15 or more citizens.
Keep the standard seat and opponent from the mining pilot
and test Hand Axe alone. At 16 assigned cutters in
Copper, check every 30 seconds for the ordinary upgrade.
Retain the 150 food and 100 wood margins at order time.
Measure the paid orders, carried wood per assigned minute,
time between full loads, minutes below 100 wood, citizen
training, Bronze timing and the usual strategic outcomes.
Expand to all 16 maps and four draws if there is an
observable gain in cutting speed. The selected games are
part of that set. Test interactions with mining separately.


## Who keeps sending farm builders?

On the [High map](#mining-on-the-third-playtest-map)
some of the same unfinished plots recur in the last
repair command before a hit. On the two affected draws,
0 and 5, trace all three routes to the field, including
the player with ordinary research. Require each passive
trace to reproduce its own game. Count accepted requests,
known danger, other workers already building the plot and
deaths after dispatch. Compare this with the original
[queued farm guard](CLASSIC_FARM_JOBS.md).
Test a remedy only on the affected route, check both
research backgrounds and retain healthy field use, food,
Bronze timing and citizen survival as separate outcomes.

The verified [dispatch observer](../../tools/classic_ai/pilots/recovery/roll-fieldwatch.patch)
traced the deaths to the food planner and periodic builder
check. Compare a two-minute pause on that plot (`vacant`)
and on plots within squared distance 32 (`fallow`).
Require a death with a killer within two minutes of a
successful assignment and an unfinished plot that still
exists. A subsequent accepted gathering order cancels
the record. Clear it on a conversion or replacement.
From Copper in ordinary land games, leave other workers,
the building queue and finished fields alone. Compare
with the corresponding ordinary and mining games at 0
and 5 draws on High. If the first local incident improves,
check the remaining draws and other towns.

## Reopen decisions sensitive to a single match

Take the published multi-draw tables through `09fffe0cfc`.
Require at least eight maps. Count each policy once, weight
maps equally, and keep contrasts with shared controls
separate. Show the average, median map, median pair,
median after an actual change, weakest draws, and the
range after dropping one pair or one map. Keep ties
separate from reversals. Check both losses and gains.
Record the earlier reason a strategy stayed experimental.

### Fresh work on the close calls

* Reopen [training at half income](CLASSIC_EMERGENCY_TRAINING.md)
  on 1561–1568. Keep `measured` unchanged. Compare Classic
  versus Classic with Low resources, one rotating seat
  and the four usual Copper offsets through minute 150.
  Measure the next ten minutes separately, the median and
  mean citizen toll, weakest army and military exchange,
  tower losses, Dark delay and adjusted lead. If the
  early gain or typical lead repeats, check 1569–1576.
  If loss to towers remains material, test the combination
  with `shade` on known games against both components.
* Compare [Breaker](CLASSIC_TOWER_COVER.md) on 1553–1560,
  with the same controls as Shade. Compare the military
  cost of deaths to towers, deaths and completed buildings
  at home, losses of opposing workers, army left and the
  usual lead. Keep the independent Shade maps separate.
* Retest the [Horseman preference](CLASSIC_ROLL_STRATEGIES.md)
  on 1553–1560 with the full four offsets. Preserve both
  ordinary draws. Check the replacement of each natural
  choice separately, particularly Macemen. Distinguish
  unchanged favorites from changed commands. Check
  worker losses and Bronze timing as well as balance.

Use the [screen baseline](CLASSIC_ROLL_SCREEN.md#reproduction)
for all three. For all one-sided finishes follow the
ordinary extension rule. These are development tests
on maps used by other policies. Do not combine them
with the old games as independent confirmation.

### Decisions with an unfavorable mean

Repeat [waiting to repair a wall](CLASSIC_ROLL_PANEL.md#the-cost-of-waiting-on-a-wall)
and [looking for another mine](CLASSIC_ROLL_PANEL.md#finding-iron)
on 1569–1576 with the unchanged `hold` and `third` rules.
These were the two parked rules whose unfavorable economic
mean reversed on dropping a map. Use the same four offsets,
opponent and clocks as above. The survey should bring another
metal site up to full staff or lift receipts in the first
30 minutes of Copper. Wall crews should lose fewer workers
in the next ten minutes without a larger toll on other workers
or completed buildings. For a new advance require the direct
effect to repeat. Report the typical map and the weakest
draw as well as the average, including games with no change.
Keep the separate Canine Scout handoff experiment intact.

## Selecting other towns for the farm pause

Use the unchanged controls on 1545–1576 to find towns
where repairing fields can be hazardous. Scan four
offsets per map in the fixed seat, after Copper.
Require a repair order before first contact, a death
with a killer within two minutes of the order and a
known farm still unfinished when later destroyed. Count
one repeat per subsequent victim whose order follows
such a death by at most two minutes at squared distance
at most 32. Use the last order before a militia recall
when applicable. Leave unknown buildings out.

Choose the four maps with the most repeats, breaking ties by
number of linked losses and then lower map number. Compare
all four offsets on these maps with the ordinary and wider
pause policies on `7284b8dc55`. Use the same seats and both
sides' current guard and fishing rules. Check workers killed
in the next ten minutes, restart of field work, food, army,
citizen survival, completed farm losses and balance. These
are deliberately difficult games. A result here says little
about how often the rule matters on other maps.

## Separate map, opening and initial resources on High

The [historical screen](CLASSIC_PLOT_RISK.md) found no
consecutive dispatches meeting all conditions on Low.
The four selected maps still meet the advance condition
from the initial High test. Keep them. For a second check
use 1323416794 at Low and High with identical
player settings and fixed civilizations from that playtest.
Use the ordinary strategy and the wider pause at 0, 1, 5,
10 draws in P2. Reuse the eight High games. Compare the
actual pause notices, the next ten minutes and the
remaining results. The two starting budgets can change
the time of Copper and the decisions before it. Match
only within a starting budget.

To see if that map is unusual, try the same two policies
with the same civilizations and High opening at 1323416795
through 1323416798 with the same offsets. All five maps
are development evidence. Require activated examples on
additional maps with better first-window survival before
considering this for a fresh check.

## Test pursuit and the first raid step with current guards

Two decisions in the [earlier comparisons](CLASSIC_HISTORICAL_REVIEW.md)
merit a test with full coverage at the guard post and
the new dock opening. Use `7284b8dc55` for both players
on 1633–1640, Low, Continental from Prehistoric. Keep the
usual alternating seat, random civilizations and 0, 1, 5
and 10 extra draws at Copper through minute 150. Extend
one-sided finishes. Reuse the same controls for the
independent trials below.

* `boundary` keeps a home guard from acquiring or continuing
  to attack a target beyond the claim radius. Use the post
  to decide whether it is a home guard. Leave outposts
  alone. Check exposed reports, deaths near home, military
  losses, workers, army, enemy casualties and deliveries.
* `slip` changes the first retreat move of a same-land raid
  from Copper. Compare how many withdrawing soldiers make
  it back and the cost of losses after the retreat. Count
  enemy citizens killed before it, especially miners.
  Keep the ordinary waypoint rule on the second move.

Use a separate pair of comparisons for the [land repair
check](CLASSIC_FOOD_LOSSES.md). If there is a live, visible
attacker within its range plus three tiles, leave an idle
helper out unless a soldier fighting close by or a tower
could fire back. Exempt docks and ship attackers. One trial
does this only with an established farm economy, the other
only without it. Use current observations that Classic can
actually see. Require eight staffed farms, income over 60
AI steps worth three citizens and food in storage for five
for the established group. Keep both checks from Copper.
Use the five-minute measure separately for interpreting
deaths. Measure the first skipped repairs, survival over the
following ten minutes, losses of completed buildings,
workers left, deliveries, military trade and age timing.

Check the first four maps with draws 0 and 5. Run the
remaining games for each rule that changes a decision,
or try the next four maps with those draws first if none
changed. Keep the full comparisons on the same eight
maps when two rules change decisions. Require improvement
in the intended action and check both the median map and
the mean. Select for a separate confirmation on other
maps before changing defaults.

## Does mining complement an early Hand Axe?

The [Hand Axe pilot](CLASSIC_HAND_AXE.md) increased wood
per assigned minute. On the [larger development set](CLASSIC_HAND_AXE_FULL.md)
the other player gained more deliveries. Test the two
upgrades together on 1641–1648 with the same setup as
above. Use a four-way comparison of ordinary research,
early mining alone, an early axe alone and both. Keep
both affordability checks. New requests fall in different
epochs, with the axe in Copper and mining from Bronze.
Keep the usual order for pending research. Use 1641–1644 with 0 and 5
first. Continue to the complete panel if both requests
occur on a common map. Measure the number and timing of
payments, the first full collection window, shortages
and credited metals, spending on military units, raids,
enemy workers killed, deliveries on both sides, citizen
losses by food supply and age timing. Require a gain
over mining alone to advance the combination.

## Separating a second death from a failed replacement

The wider farm pause can interrupt field work even when
the AI never sends another citizen to die there. In the
`twice` comparison we allowed a second death in two
minutes within squared distance 32 to confirm the loss.
That included crews already on the way.

For `retry`, require an accepted order **after** the first
death and before its two-minute warning expires. If that
builder dies to a killer within two minutes of dispatch
and the plot is still unfinished, pause new assignments
near the second plot for two minutes. A pair of builders
sent before the first death does not qualify. Keep all
other conditions from `fallow`.

Run the two budgets of 1323416794 in P2 on build
`7284b8dc55` with profiling, at draws 0, 1, 5 and 10.
If it prevents repeat dispatch losses on both budgets,
check how often this narrower policy intervenes on all
eight [other towns](#selecting-other-towns-for-the-farm-pause).
Compare subsequent dispatches, deaths, food and the
workforce. Count defeats and time to defeat separately.
An order affected after the scoring cutoff cannot improve
that score. Any decision to adopt this needs a second map
with evidence of the same problem.

## Can the farm pause rescue the town?

All four High comparisons with early mining were still
playing at minute 150. The wider pause saved builders and
improved the average and median lead on this map. Extend
both arms (`mining` and `fallowm`) and both ordinary
research arms (`home` and `fallow`) to a five-hour game
limit in P2 at all four offsets. Use the guided build to
reproduce the earlier High games first. Check the Low
ordinary comparison (`home` and `fallow`) at the same
longer limit. Require identical checksums and decisions
up to the original cap. Compare outcome, paired survival
time and the last available epoch. Keep the shorter
results separate and do not count longer games as new
replications.

## Find an independent case of repeated dispatches

Screen 1323416799–1323416814 with the fixed High settings
and P2 from the [third playtest rematch](CLASSIC_MINING_HIGH.md).
Use ordinary play first, with zero and five extra draws.
Keep every opening, including games with no losses.
Select at most four maps with at least two strictly linked
repeat losses across the two draws. Rank by repeats, then
all linked deaths and then ascending seed, as in the
[Low search](CLASSIC_PLOT_RISK.md). Add draws one and ten
only for selected maps. Compare one warning (`fallow`) and
a failed replacement (`retry`) on all four draws. Report
the original draws and the two added draws separately.
This search measures frequency in one setup and tests
the mechanism under pressure. It does not estimate a
general win rate.

## Does food explain which exposed repairs to skip?

The first eight maps with current guards showed a larger
average and median lead when an established economy
skipped a repair under uncovered fire. The town ended up
with fewer workers. Compare the same decision in both food
states (`either`). This isolates whether the benefit actually
requires the food condition. Retain the exemptions for
ships, docks and nearby support.

On 1633–1640, take the first four maps and draws 0 and 5
first. Complete the remaining 24 games if the combined
rule changes a repair. For the earlier split rules, score
each against the ordinary policy. For a direct comparison
of policies, match the clock across all four games on
all draws of a map. Count how often each split exactly
reproduces the combined rule. Compare worker and building
survival, deposits, troop exchange, worker recovery and
two-sided food discounts. Check the sign when dropping
one map and publish the median map alongside the mean.
Do not promote on the basis of one screen.

## Fresh test of the food check and first retreat move

On 1633–1640 the means and median map moved in the
same direction for `fed` and `slip`. With `fed`, deaths
during the first ten minutes after the skipped repair
fell on five maps and increased on one. The apparent
decrease in deaths with scarce food reverses if 1638
is dropped. With `slip`, the median affected draw
had a worse lead even though average lead was better.
These are two reasons to test on new maps.

Use 1649–1656, on the same revision and settings as
[the eight preceding comparisons](#test-pursuit-and-the-first-raid-step-with-current-guards).
Freeze `fed` and `slip` before this test. Run both
against the same unmodified control for each offset.
Compare both original screens with this set separately.
For the repair rule count deaths and food receipts after
the first skipped order, whether that same worker or
building is lost, army, remaining jobs and workforce.
For the retreat compare exchanges after retreat and
actual arrivals, keeping the ordinary damage and mining
targets. For both, inspect cutoff age, workers and troops
on both sides, average and median map leads and omitted
maps. Require support in fresh play before a mirrored
confirmation.

## Is extra food still worth a metal delivery?

[The first repricing](CLASSIC_CITIZEN_VALUES.md) changes
only replacement food for citizens killed by the opponent.
That leaves a unit of food delivered during a surplus as
valuable as a unit of iron. Check this second assumption
before attributing any reversals to acceptable citizen deaths.

Use the same 400 matched observations plus all 128 from
the two repair and two pursuit / withdrawal screens. At
each delivery or unit loss require abundant food for the
same player in **both** versions at the last sample strictly
before the event. Retain Copper or later, eight staffed fields
and fifteen citizen prices in five minutes, using that
town's actual price. Also try requiring five prices in
stock in both versions. Score each player independently.
Keep full value outside those windows, including all of
Prehistoric and Stone. Leave held food out of income.

In those windows halve, then remove, the food component
of deliveries **and** of list-price replacement costs for
all lost units. Keep wood, gold, iron and stone as before.
Reconcile each original score and both sides' losses and
deliveries first. Report the receipt and loss corrections
separately. Compare signs of mean and median map lead,
leave-one-map-out ranges, raw deaths, production and
military margins. A change of sign under one hypothetical
price is grounds for further testing only. Time without a
worker, travel, training queues and survival still matter.

## Keep a threat to a worker in the guard's target list

The [pursuit limit](CLASSIC_GUARD_AND_RETREAT.md) improved
the value of the military exchange but lost workers and
soldiers. Near the boundary it can also prevent a guard
from fighting someone within shooting distance of a worker.
For `nearhand` keep the same limit, except when there is
a land citizen within the visible armed target's weapon
range rounded down plus three tiles. Keep the ordinary
selection order for those enemies, whether a fight is
already under way or just starting. No change to outposts
or the first two epochs.

First run 1633–1636 at zero and five draws in the
original setup. If at least one command changes relative
to the original pursuit limit, finish all four draws on
1633–1640. Keep all draws, including those with no change.
Compare against that limit and ordinary Classic. Check
worker deaths in the ten minutes from the first change
and through the common sample, losses by food and town
distance, army left, military trade, metals and balance
at full and reduced food values. Require a workforce or
survival gain over the strict limit while retaining a
military benefit over ordinary play before trying fresh
maps. Keep raw outcomes and leave-one-map-out results.

## Repeat Hand Axe with mining on fresh maps

On 1641–1648, ordinary play lost to the combination in
average and median resource lead on the common clock.
The same was true for mining alone. The median draw
against mining alone tied. At minute 150 outright
defeats and victories had both increased. Gross spending
on soldiers was lower with both upgrades than with just
mining, while spending on ages was higher. A shorter
game can mask wider differences at the end.

Take a fresh eight-map comparison on 1657–1664, one
rotating seat, Low Continental from Prehistoric on
`7284b8dc55` with the guided build. Keep `home`, `mining`
and `dual` as tested on 1641–1648. Leave the other side
on the ordinary policy. Do not include the single-axe
trial. Use draws 0, 1, 5 and 10 across all three arms
on each map. Extend all unilateral time caps and retain
positions at the original cutoff. Check the same
military and worker measures, delivery lead, income
by resource, upgrade funding, spending and age timing.
Compare the first full gathering windows and how often
low wood persists in towns with at least sixteen cutters.

The main comparison is both upgrades against mining
alone. Keep the development maps separate. For a further
mirrored test require a positive average and typical
map advantage over mining and an actual rise in wood
receipts. Check whether the result relies on one map,
whether gold and iron income suffers, and whether
military collapse or extra defeats recur. The original
mirrored mining check proceeds independently.

## Retest guards who can still protect a nearby worker

On 1633–1640 the worker exception to the pursuit limit
left 234 more workers than the strict limit. The military
exchange improved by 22,695 across 32 draws against ordinary
play. Check whether both still hold up on fresh maps. Use
the 1649–1656 controls from the repair repeat. Add just
`nearhand` with ordinary repair and raid rules. Compare
it to `home` at all four draws, same Low Continental setup
and same rotating seat. Use the common clock for these
two policies. Extend any cap facing a decided game.

Keep the original requirements for military and worker
survival against ordinary play. Report income and deaths
in the first ten minutes from intervention and later,
losses by distance and food, army remaining, military
exchange, lead, median map and paired draw, sensitivity
to one map and outcome. Require evidence on fresh maps
before a larger comparison with seats swapped.

## Can high food income alone support a surplus?

On the eight maps in the [paired upgrade study](CLASSIC_JOINT_RESEARCH.md)
there were 114 extra deaths outside the farm-based surplus
window. Fifty-one of the difference came with fewer than
eight plots staffed but still enough food coming in for
three citizens per minute. Drop the farm count in an
independent sensitivity check on the same 528 historical
pairs used in the [surplus comparison](CLASSIC_FOOD_SURPLUS.md).
Keep the Copper minimum, the prior five minutes of food
receipts (including boats), the actual price threshold
of 15 citizens in both versions of that player's game,
the optional reserve of five and the same matched clocks.

Use zero and half food value for both deliveries and
losses, on each side independently. Keep the fixed-price
and citizen-only columns unchanged for cross-checking.
Report mean, median map, median draw, one-map omissions
and any change in sign. Look for policies that failed
the eight-plot test but retain workers and strength when
the plot count is removed from the price condition.
Only a different score is expected. Do not infer that
the same policy would work if farm staffing itself were
changed. Keep the new development games separate.

## Do the guard and repair changes work together?

The [fresh repair and retreat comparison](#fresh-test-of-the-food-check-and-first-retreat-move)
and [guard check](#retest-guards-who-can-still-protect-a-nearby-worker)
are on the same 1649–1656 maps. Both the guard and the
repair rules separately increased the average lead,
workers and remaining army against ordinary play there.
They can affect each other's decisions. Allowing a chase
may remove the soldier who otherwise covers a repair.

Keep the two policies intact. Use a candidate with
both modules (`mendguard`) in the same Low Continental
setup and rotating seat. Start with 1649–1652 at zero
and five extra draws and check whether orders can
differ from each single policy. If both can matter,
complete the 32 draws. Use one common sample for all
four policies on each map. Measure the incremental
effect over each separate policy, plus overall changes
against ordinary play, losses by type, resource lead
and results with unilateral caps followed through.
A combined policy needs a gain over the two components
and a credible reason to carry them both before a
mirrored test. These maps remain development evidence.

## Check the mining balance after another purchase

Freeze the [mirrored mining test](CLASSIC_ROLL_PROTOCOL.md#frozen-mining-check)
as planned. Separately run a build of `7284b8dc55` with
one new read-only Lua operation. It reads the calling
player's current resources. For special mining and Hand
Axe requests only, use this balance at dispatch. Keep
the original opening snapshot and budget at selection.

Play 1643 P2 at zero extra draws (mining), 1645 P1
at one extra draw (mining and both upgrades) and 1641 P1
at zero extra draws (both policies). The first two
maps exercise the missed reserve and the last one is
a negative control. In each case first require the
unchanged research script under the new executable
to reproduce the frozen game through minute 150 or
the earlier result. Check the first changed command,
the eventual payment time and margin, later upgrades
and any failures to pay. Use actual orders and balances
for the test. A delayed purchase can change future
events and tells us little about ordinary win rates.
Check replay from a save with an outstanding request
before adopting a change.

## When does a worker get to safety?

The [repeat guard trial](CLASSIC_FRESH_DEFENSE.md) on
1654 P2 had 80 extra deaths after a withdrawal ordered
to the same tile. The [paired upgrades](CLASSIC_JOINT_RESEARCH.md)
on 1641 P1 had 80 extra after a change of destination.
The [earlier trials](CLASSIC_RETREAT_TURNS.md) found
that suppressing repeated orders by itself can make a
bad situation worse. Count survival and return to
work among all workers ordered out, including those
who were never hit.

Use the ordinary, repair, guard and combined games
on 1649–1656 at the common clock. Inspect the four
variants independently. Require a roster for every
accepted militia withdrawal after Copper. Start a
worker's follow-up at a militia move with no withdrawal
of any kind in the preceding 120 seconds. Track the
same person for two minutes. A worker may enter again
after another quiet period. Count truncated starts
separately. Do not equate the absence of an enemy
kill with survival or a return to work.

Record any positive deposit, enemy kill and hit in the
two minutes. Count deaths in twelve seconds separately.
For workers with no enemy death by twelve seconds,
record a second withdrawal within that interval,
distinguishing the same tile and a different tile,
and measure subsequent kills and deposits. Split by
party size, whether soldiers were present, recent hits
and food income when ordered. Keep the matched map
and roll. A later destination or a second order may
simply identify a longer fight.

Look for a specific situation, such as a crowded town
with no escort or a heavily contested refuge, before
testing a new response. Confirm the pattern in other
ordinary games before drawing a general conclusion.

For the same groups, trace which workers got another
job in the following two minutes. This is a follow-up
to a low delivery rate (311 of 4,806 ordinary selections
in full windows). Split withdrawals from orders to
gather, repair, build or construct a wall. Record a
positive deposit separately from a job assignment.
Look for further withdrawals before a delivery and
workers who had already made a delivery in the two
minutes leading up to the move. Check another set of
ordinary games on 1657–1664. Use the three-policy clock
from the Hand Axe repeat, with the same conditions as
the initial eight maps.

## Give a returning gatherer time to finish

In ordinary Classic on 1649–1656, only 311 of 4,806
two-minute withdrawal windows had a subsequent delivery
by that worker. But 4,208 got a new work order. With
five minutes to observe, 2,705 of 4,656 windows include
a deposit. In 821 cases the first command after an early
gather order and before a deposit was a stop. Many
interrupted jobs could be justified. The comparison
by itself does not show that a stop caused a missed
delivery.

Try a small intervention on the pinned ordinary AI.
For 120 game seconds after a successful militia
withdrawal from Copper onwards, leave that worker
alone in the periodic rebalance if actively gathering.
Keep automatic danger moves, jobs for idle or waiting
workers, the worker demand calculation and all other
decisions. Leave the resource list for the next pass
when such a worker would have been taken off the end.
Apply only outside Deathmatch. Log the exact skipped
stop and verify that the ordinary control actually
stopped that same worker.

Start with 1649–1652 on the original seats at zero and
five extra Copper draws. Look for more completed trips
by that exact worker in the next two and five minutes.
Also measure other workers' deliveries, fighting, age
timing, citizen deaths and the value of what each side
delivers and loses. Check whether the rule delays a
much needed transfer instead. Finish the other 24 pairs
only with a plausible direct effect or too few cases
to tell. Require other maps for any adoption.

## A returning miner and a repeated tree order

On the [returning worker test](CLASSIC_RETURN_JOB.md), most
first changes involved woodcutters. For two returning iron
miners the outcome looked more promising. In one case the
ordinary order sent the miner elsewhere and another worker
took the same mine in the same turn. Both are selected cases.
The starting point for both trials below stays `7284b8dc55`
without the other pilot. Use the same eight Low Continental
maps and rotating seats, Classic against Classic from
Prehistoric, 150 minutes and the usual checks on timeouts.

* `resumemine` narrows the 120-second grace period after a
  militia withdrawal to a working gold or iron miner. Keep
  transfers when the town wants no workers on that resource,
  the mine no longer matches, or the worker is waiting. Keep
  the rules for danger. Test the two known cases on 1650
  P2 +10 and 1656 P1 +5 and six more pairs on 1649, 1652
  and 1655 at +0 and +5. Run the two ordinary draws on
  the selected maps too so the comparison can verify the
  Copper opening and common clock. Check whether the miner makes a
  delivery and whether the whole crew brings home more
  metal in five minutes. Measure the loss of other resources.
* In the ordinary logs a stop between two orders to gather
  from the very same target is common. Often just one
  10-second assignment interval separates those orders.
  `repeatwood` tries a cooldown only after reallocating
  an active cutter and sending them straight back to the
  exact same tree. For two minutes leave that worker alone
  on that tree at rebalance. Let the worker leave if the
  job changes or they have to wait for a slot. This can
  also postpone the release of others on the same list.
  Start with 1649–1652 at +0 and +5. Count actual stops,
  deposits by that worker, total wood and resources gained
  or lost in the next five minutes. Check food and metal,
  especially when an idle worker could not fill the vacancy.

If the pilot changes too few decisions to judge, complete
the four draws on all eight maps. If direct effects look
positive, check the remaining rolls and the larger economy
including the price of losing a worker when food is ample.
Check any candidate on different maps before promotion.

## Repeat the miner test away from the first maps

The two-minute grace period for active miners after a
militia withdrawal changed ten of 32 pairs on 1649–1656.
The town delivered more metal in five minutes even
though the specific worker kept on the job delivered
less. The economic lead improved in nine of ten changed
games, including both selected cases. This could be
luck, especially with two first workers lost on the
changed side.

Use `resumemine` unchanged on 1697–1704. Keep
`7284b8dc55` and ordinary research for both sides,
Classic versus Classic from Prehistoric, Low Continental,
random civilizations and the ordinary rotating seats.
Take 0 and 5 draws first. Compare the exact interrupted
job, transfers to other work, delivery by the miner
and total metal and other deliveries over the next five
minutes. Keep all 16 pairs. If fewer than eight pairs
change or the crew gain persists, complete 1 and 10
on these eight maps and check the same measures across
all four draws. Report average, median and weakest
results on the same cutoff, both sides' receipts,
troop losses and citizen deaths under ample and scarce
food. Check one-sided timeouts. A positive score
with no repeated direct effect calls for investigation
before repeating the trial on the new research policy.

## Retreating on either side of a raid

In the [two-seat mining study](CLASSIC_MINING_BOTH_SEATS.md#were-workers-moving-to-new-jobs)
two orders less than six seconds apart turned 32 workers
around. A position trace on 1624 P1 showed 42 of 43
workers in the second group were now ordered toward the
centre of the raiders. A clear drop within 24 tiles
of the town would turn only three of those workers
away. The raid was already near town.

Test a second destination within 24 tiles of the hit.
Keep the whole group chosen for the ordinary withdrawal.
Use land-connected completed drops more than ten tiles
from the hit with no active danger and no visible armed
enemy within eight tiles. Only consider large groups
of at least 20 exposed workers at home and more than
four raiders. Keep any chosen shelter tower. Allow a
drop outside the core, as the ordinary fallback can do.
Check whether the direction from a worker to the target
points toward or away from the mean enemy position.
Choose the nearest acceptable alternative pointing away
from the centre for the workers under consideration.

* `twoways` considers the workers whose ordinary direction
  is toward the attackers. Send only those for whom the
  new goal points away. Preserve the idle list order.
* `oneway` evaluates the original goal for the group
  as a whole and either keeps it or moves everyone
  to the second destination.

Use earlier mining in the measured seat as on the
original maps and ordinary Classic in the other seat.
Keep the guided `7284b8dc55` executable, Low Continental,
Prehistoric starts, random civilizations and 150 minutes.
Start with 1624 P1 on all four draws. Also check 1620 P2,
1627 P1 and 1630 P1 with zero and five extra draws.
These are selected cases with large casualty swings.
Compare the same workers' deaths in two and ten minutes,
total losses over those windows and to a common cutoff,
deliveries, workforce, army, economic lead and outcomes.
Observe repeated turns without treating them as a proxy
for survival. Repeat promising results away from these
maps before deciding on default play.

For diagnosis only, replay 1624 P1 +1 again with each
rule enabled at 7,576,385 ms, the withdrawal immediately
before the worst two-minute interval in the control.
The full `twoways` pilot already changed a decision at
5,014,121 ms, over forty minutes earlier. Delaying
activation allows a comparison at the same attack.
Keep the extra zero-draw companions for the opening
check. Use the same game clock and verify all preceding
simulation ticks. This time limit is specific to the
diagnostic overlay and must never be used in play.
Keep the result out of all map estimates.

## Keep the withdrawal together on fresh maps

On ten selected games the two-destination rule increased
short-window losses among workers staying on the original
course. The single-destination rule changed three games.
It saved nine of the 87 affected workers in two minutes and
eight by ten minutes. Check that mechanism on 1705–1712,
starting with 0 and 5 extra draws on rotating seats.

Use `7284b8dc55` with the live stock query and `checkmine`
in the measured seat on both sides of the comparison.
Use ordinary Classic as the opponent. Keep Prehistoric,
Low Continental, random civilizations and 150 minutes.
The `clearway` trial keeps the group intact and tests
the mean direction as in `oneway`. Remove the unused
split-group code. Keep the decision receipt and require
that the worker list be identical in the first changed
move. Measure the survival of those workers and their
deliveries over two and ten minutes. Check whole-town
deaths, deliveries, remaining forces and actual results.
If few pairs change or the direct effect survives, fill
in the remaining draws before planning a larger trial.

## Test retreats in towns where workers actually encounter a large raid

On 1705–1712 the first two draws had no `militia.exits`
receipt. Finish the other two draws on those maps. To
learn why the rule rarely triggers, reuse the first
six complete `checkmine` maps from 1681–1696. This is a
mechanism check. Do not fold these games into the result
for 1705–1712 or a population win rate.

Use the original logs, before applying `clearway`. Keep a
seat on a map if at least one of its four draws had an
accepted, targeted withdrawal of 20 or more workers
with at least five attackers. Keep all four draws in
that seat. Do not select by casualty count, return to
work, result or direction of travel. The 48 original
games had 223 such orders in 17 games. This selects
1681, 1682 and 1686 on seat one and 1683, 1684 and
1686 on seat two. Only a subset can have another
drop site in a suitable direction.

Check the same workers in the first redirected group
and use the same measures and controls as on 1705–1712.
Preserve the seat when matching results on 1686.
If the rule rarely finds a destination even here, inspect
the reason before broadening the orders.

## Do costly attacks bring down the firing tower?

In [the first mining test](CLASSIC_MINING_BOTH_SEATS.md)
the change in troop exchange came almost entirely from
tower fire, yet the opponent also lost 65 more completed
towers. Before analyzing the live balance result, set up
a direct check on 1681–1696. Use it for the independent
tower pursuit test as well.

* Keep both armies, all four draws and both seats. Stop
  on the same sample as the military loss score. Reconcile
  list price totals to the two tower columns of the score.
* Count a soldier once, at a military loss to the enemy's
  tower. Check positive damage credited to that soldier
  against this opponent before death, including hits on
  that tick. Separate damage to the killing tower in the
  last 30 seconds, damage to other enemies only in those
  seconds, earlier hits only and none recorded.
* Identify a tower by owner and unit ID. Check whether the
  firing tower fell to this opponent within two minutes,
  whether the opponent damaged it within 30 seconds before
  or two minutes after the casualty, or neither. Keep a
  short follow-up, an earlier removal or a missing ID
  separate. Never infer a tower kill from coordinates.
  Count distinct fallen towers as well as troop costs.
* Compare ordinary draws, maps and totals. Report losses
  without recorded damage to either side separately from
  costly pushes in which the tower did fall. Observation
  windows can overlap. Attribute the cost of a soldier
  once and avoid assigning any building's value or a
  causal effect to each loss. A unit can absorb fire,
  scout, distract or die before its projectile lands.

After seeing the first six maps, add an exploratory
check of direct kills. The extra cost of soldiers
without recorded damage was only 275 of the additional
41,240 lost under towers there. For both armies count
the final blows of each victim of tower fire in the
same preceding 30 seconds. Require a positive hit on
the same tick and target ID and the same last attacker
when recorded. Count the list price of military kills,
citizens and completed buildings separately. These
credits omit assists and do not measure how much
damage a raid prevented.

## Revisit spending during an age request with job-based hiring

The [older rolling allowance](CLASSIC_INCOME.md#where-the-deadline-slips)
gained 16,371 in the mean lead after losses and 11,170 on
the median map. Its worst delay to Bronze was 66 minutes.
Hiring since changed to use openings and the army has a
narrow emergency rule. The question is whether the extra
orders now fill useful jobs and defend a town without
making the town wait for the next age.

* Start with the earlier policy on top of `d0bfe824d1`,
  using the same Copper boundary and order checks, now
  expressed with named eras. Both sides use the new
  mining default and the same profile-guided simulator.
  Use Classic on Low Continental from Prehistoric with
  random civilizations. Play maps 1713–1720 to 150 minutes,
  P1 where the seed modulo four is 0 or 1, P2 otherwise.
  Start with zero and five extra draws at Copper. Separately
  replay the old High rematch 1323416794 from Prehistoric
  with Rome and the original limits. Never pool these.
* Check actual training, protected resources, first
  forecast, bottleneck changes and time of payment.
  Count stalled or missed advances separately. Compare
  the first affected saving period, including deaths,
  gathering, army and local pressure while waiting.
  Then compare the usual economic and military scores,
  both food valuations, ages and results. Distinguish
  the age because mining starts only from Bronze.
* If the deadline still slips, test a limit based on
  what can be replenished by the initial date. Protect
  the current slow resource too. Consider workers and
  troops separately, and distinguish a purchase that
  delays an age from one that keeps production alive
  during a raid. Require actual stock at dispatch and
  preserve existing emergency orders. Use the same games
  for development. Further draws and fresh maps are
  warranted only if the benefit is visible.


On 1713 P1 at zero extra draws, the first estimate put
Bronze payment at 3,993,870 ms. Ordinary Classic paid
at 4,045,605 but the rolling version waited until
4,370,192. There were already over 30 switches of the
limiting resource. Apply `roll-fixedpay.patch` on top of
`roll-rolling.patch` on the same games as planned. It
caps the saving horizon at the first forecast, as in
`firstdate`. Read live balances when setting the floor
and check it just before the allowance, since another
purchase can land in the same step. Check actual receipts.


### Separate food for workers from military orders

On the first ordinary draws through 1716, 145 citizen
and 406 military purchases used the allowance. Neither
the reported floor nor the limiting resource was breached.
The first changed windows had 61 extra workers and 67 more
troops in total, but two of the four towns missed Bronze.
Run the same fixed-date calculation allowing only citizens
(`jobpay`) or only soldiers (`trooppay`) to use the
exception. Ordinary production remains active. Set the
deadline on the first eligible budget check, before the
class filter, so the two policies start from the same
forecast. Use the same Low games and High rematch.


## Is a protected civilian still worth chasing with siege?

The implementation of the [earlier test](CLASSIC_TOWER_COVER.md)
did not perform the planned exemption. Classic exposes
siege as `soldier` and the actual class is `inf02_sampson`.
Neither checking for the category `siege` nor searching
the type for `samson` excludes the unit. The [tower
priority pilot](../../tools/classic_ai/pilots/recovery/roll-breaker.patch)
uses the same check. Keep the old results as policies
for all ordinary land attack groups, including those
with siege. Preserve the original 1601–1616 comparison.

Use the same AI kinds as in Classic's counter-siege
manager to identify siege (20) or artillery (16) among
the on-map members of a group. Change only `shade`,
in the case where it would omit a covered citizen or
boat. Record the siege class and target. Start with the
first two maps 1601–1602, both seats, all four draws,
same controls and executable. Check that the receipt
precedes the first difference from `shade` and verify
identical games after removing only that diagnostic if
nothing changes. Compare the groups that were actually
exempted, the towers and workers lost and the value of
the attacking units. Use a separate small check under
the new mining default if the distinction matters.


## Send one worker first on a long repair trip

Two old comparisons favored `frontbuild` on both the
[mean and median map](results/classic_roll_old_influence.csv).
[The larger run](CLASSIC_TOWN_DEFENSE.md) also left fewer soldiers
despite similar military spending. The broader `frontstore`
only ran on eight selected windows. Reapply the exact `onecrew`,
`followfix` and final rules to the new mining baseline. The
first defers a second distant helper only for an unfinished
building. The second also defers help at completed buildings
except for storage sites.

Start with one ordinary draw on 1713–1720 plus the separate
High rematch above. Reuse their controls. For the first order
that changed, check whether the initial worker was still
on that job, whether the building survived and what the
second citizen did instead. Follow the same worker and
building IDs for up to ten minutes in each game, including
work completed, reassignment and combat losses. Keep the full
game comparison separate, including deaths on the road,
lost walls and other buildings, food, metals, military value,
surviving forces and age progression. A second draw can check
a sparse result. New maps are for confirmation.


### Does replacing the workforce justify a small draw?

In the first ordinary games only, `jobpay` reached Bronze
on 1718 and saved 65 citizen lives on 1715. It left 51
fewer soldiers on 1719 and 50 fewer on 1713. The High
game first used the exception after Bronze. The opening
was the same by construction. One delayed Bronze on Low
included attacks on the gold crew while the budget was
buying workers with food. Check when gold would actually
have been sufficient, independently of the food balance.

Try two ways to limit the extra training. Keep the regular
queue and emergency rule unchanged. Use the same controls,
starting with one ordinary draw plus the separate High
game. Compare all eight maps before deciding on more draws.

* `replacepay` buys only citizens, under the `jobpay`
  forecast. Stop if living land citizens plus training
  already paid for reach the largest living workforce so
  far. Count neither a lost boat nor a new farm as a
  missing citizen. Demand for a job is still required.
* `shortpay` keeps both classes of purchase in `fixedpay`.
  Limit the time available for replacement to one minute
  of recent income, half the time until the slowest
  resource catches up, or the time remaining to the
  original forecast, whichever is shortest. Check whether
  earlier deliveries and a standing army can coexist with
  on-time payments and enough gold and iron miners.


### Repeat citizen purchases on new maps

In the first 16 comparisons, allowing only citizen orders
used the reserve in ten games. Seven improved the lead,
three lost ground and six replayed exactly. Bronze arrivals
rose from 14 to 16 and Dark from 11 to 13. It saved 255
citizen lives outside food surplus but lost 205 more in
surplus. The army left was smaller by 159 soldiers in all.
On 1720 with five extra draws the deficit alone exceeded
the aggregate deficit. Count the collapse in full. Use
a second set to learn whether the gains recur.

Freeze `jobpay`, including its first forecast date, on the
mining release. Start 1721–1728 without extra draws,
using the same seats, map settings and 150-minute clock.
Include the +5 draws if it still changes hiring and at
least one local objective improves. Count survivors,
workers actually gathering, metal and age purchases and
deaths before and after a food surplus, then the same
end results and valuations. Review the attacks leading
to any collapse. Use new maps for a later full test if
this version warrants one.


## Check which measurements anticipate a later win

On [the full mining panel](CLASSIC_MINING_LIVE.md), 73 of
128 pairs had **both** games still running at 150 minutes.
The 10 one-sided timeouts were the only ones replayed to
300. There was no change in known winners. That leaves
open both the result of the longer games and whether the
resource lead after losses is a useful guide to them.

* Reuse the same 1681–1696 maps, two seats, four Copper
  draw counts, profile-guided simulator, ordinary opponents
  and `home` and `paymine` overlays. Extend every remaining
  double timeout to 300 minutes. Verify all earlier ticks
  and events, including games whose commands agreed at 150.
  The queue check repeated this panel. Its repeats do not
  add another observation. Keep games still open at 300
  unresolved. Report every change in known winner, including
  those against the mining upgrade.
* Assess one side's lead at 90, 120 and 150 minutes against
  the later result, only for games still running at each
  checkpoint. Use ordinary control games first. Show the
  mining games separately. Repeat views of the same control
  are not independent. Weight maps equally and show how a
  single map affects each estimate. A tie on an indicator
  receives half a point, with the number of ties reported.
* Compare the raw delivery lead, current delivery lead after
  charging unit losses, metal alone, recent delivery rates,
  military exchange, age, surviving workers, army size and
  strength. Also compare the loss-adjusted score with the
  increase in stock since the start removed, by resource.
  This last test gives unused goods zero weight. It can
  favor wasteful buying or punish sensible saving for an
  age. Use it as a sensitivity check. Use the same rules
  for both seats and no information from after the sample.
* For changed winners with both results known, ask separately
  whether the **difference between policies** at each mutually
  observed checkpoint pointed the right way. Distinguish
  predicting the stronger player from deciding which code
  to ship. Follow cases with opposing indicators back to
  economy, quantities purchased, survival and orders. Do not
  fit weights on these games.


## Do ground groups choose targets they cannot damage?

On 1714, ordinary Classic issued 46 accepted attack orders
naming Sampson 33555932 first and citizen 16777543 as the
target. The Sampson never recorded a hit. The soldier died
while moving at 4,704,440 ms. The [object table](../../data/db/dbobjects.csv)
gives it ammunition 19. In [the damage table](../../data/db/dbfamily.csv)
that weapon can hurt building families only. The group
controller checks weapons when a submarine opts in. It
can retain or choose an impossible target in a land fight.

* Start on the same eight Low maps and separate High rematch,
  ordinary draw first, on `d0bfe824d1`. Observe actual zero
  damage choices under the unmodified targeting rule with
  `aimwatch`. Require identical ticks and events apart from
  the new receipts. Record the selected unit and its target,
  their classes and whether the order would be reissued.
* Test `hitonly`, using the existing `ai.can_hurt` check for
  both remembered and fresh targets in Classic ground groups,
  from Copper outside Deathmatch. Leave the other scores,
  cover rules, range limits, marches and attack tasks alone.
  Look for a first impossible aim before each command change.
  Verify the same units after that moment in both histories.
  Count hits, direct hits on buildings, target and attacker
  losses, and actual orders. Compare complete games too.
* An unassigned soldier can cause the group to walk into
  the fight. Check whether that cancels attacks or still
  sends an excluded unit to the same target. Treat any
  movement change as a separate experiment. Test fresh
  games and restored orders before shipping.


## When a raid launches during a home fight

[Half-sized raids](CLASSIC_RAID_GUARD.md) after a citizen
was hit saved 66 citizens and added 31,171 in delivery lead
across 32 seats. Only nine departures changed. On 908 P2
the first smaller party left the farms intact. A promising
minute 150 turned into a badly depleted economy by 210.
Check for the same weakness in both making and scoring a
raid. The historic rule also forgets a citizen's hit on
death. A recent surviving victim is a proxy for danger.

* Use the mining control at `d0bfe824d1`, ordinary draw
  on 1713–20 and the separate High rematch. Replay
  `nearhalf` unchanged. Count when an actual party shrinks,
  which soldiers survive the sortie, worker losses on each
  side over two and ten minutes, and the enemy's deliveries.
* Compare `holdline`. Before taking soldiers from the home
  pool, look for a proposed member currently fighting an
  armed soldier within 24 tiles of town. Leave the engaged
  soldier where it is, send a replacement if there is one,
  or wait until the full party can launch. Use the same
  ordinary raid size. Leave Stone and Deathmatch alone. Measure the wait,
  including missed launches. Keep campaigns separate.
* Require the first order change to follow the decision.
  Report long as well as immediate results. Expand on
  different maps for a local gain or a clear explanation for
  the cost. Do not pick an offset because it changed a result.

## Check the ground weapon correction on fresh maps

The first eight ordinary games exposed a second problem.
When even one unit in a mixed group could not fight, the
controller could issue the whole group a move just after
the valid attacks. Compare `standby`, which suppresses that
move only for an unassigned unit with a rejected weapon,
with `hitonly`. Also let the dog keep its old behavior on
1714 (`letdog`). Use 1721–28 for replication. Check both
the original and corrected target selection with passive
observers, using the full tick and event streams. Test
remembered incompatible orders, an old save with the attack
still active, legitimate mobile targets for catapults, a
ram facing a guarded building and a mixed group.

* Freeze `weapons`, including the restraint on regrouping
  and cancellation of a still-active remembered pursuit
  when the unit has no replacement. This is a correctness
  change. Any movement of army strength, worker losses or
  late ages still needs reporting, especially a repeated
  decline on fresh maps.
* Use the existing `d0bfe824d1` mining controls from
  Prehistoric on 1729–1744, Low Continental, testing both
  seats independently on every map.
  Run Copper draws 0, 1, 5 and 10. Verify both ordinary
  controls and extend one-sided time limits from 150 to
  300 minutes with full prefix equality. Show each side's
  age, remaining economy and army, both kinds of losses,
  structures and military exchange. Show the full mean,
  median map and range after dropping any one map. Break
  out pairs with a command change. Trace the first affected
  fighters separately from the full games.

## A siege unit with no current attack order

On 1722 two Sampsons and on 1726 four Sampsons died
without scoring a hit in the first ten minutes after
meeting an enemy soldier. This happened with the original
rule, after checking weapon damage and after withholding
a new move order from the whole party. All six still had
a movement goal on death in the last version.

* Replay 1722 and 1726 first, then the other six maps
  from 1721–28. Use the ordinary draw and test seat
  of the weapon pilot, with `weapons` as control.
* In `siegewatch` record an uncommitted Sampson or ram
  in a mixed attacking army with no selected target after
  a weapon rejection. Record its current action, position,
  group and destination. Verify the observer by exact replay.
* In `stopmarch` cancel only an active move under those
  conditions. The escort must keep fighting. Leave explicit
  retreats, raids and other groups alone. Compare positions,
  attackers, hits on drop sites, lifespan and actual orders
  through ten minutes. Follow outcomes over the whole game.
  Do not use the two known failures as independent evidence.

## Can a raiding party use its siege?

Across 16 ordinary observers, 731 impossible raid choices
came from seven Sampsons on just two maps, 1714 and 1727.
The raid task selects citizens, nearby soldiers and boats.
None is vulnerable to the building-only weapon. Changing a
defend or attack task is a separate experiment.

* Start with the two cases on `weapons` and check all 16
  pilots on the original draw. The seven soldiers were
  observed on the older control. Count actual exposure
  again on the new one. Compare launch strength and the
  first affected raid, its surviving members, citizen and
  miner kills, completed buildings taken and deliveries
  from both sides over two and ten minutes.
* `keepback` skips building-only soldiers when filling the
  roster. Take available replacements and require seven
  raiders. Test `breach` independently, with the old roster.
  Once a party is already attacking a legitimate target,
  let only its Sampsons and rams hit a visible armed building
  or drop site within eight tiles of the group. Keep armed
  buildings first and leave the guarded-ram rule in place.
  Verify hits on the named building and what happens to
  nearby production. Keep the policy that found a tower
  separate from any later decision to attack it.

### Retest the guard departure

On the first four affected Low maps, `nearhalf` reduced
enemy citizen kills by 70 over each game's matched clock
and saved two of our own citizens in all. Keeping the
fighters already engaged at home delayed three departures
by 10–16 seconds. One left no later party. On 1719 a
35-unit party with that wait killed twelve citizens against
one. Revisit `holdline` on draw five and check both local
and full outcomes. Count the missed departure.

## Is a repair helper actually approaching?

On 1717 the first worker was still walking after a job at
a wall. In the original it never got within six tiles of
the wall over the next ten minutes. The second reached it
and the wall was finished. Withholding the second order
left the site unfinished until it disappeared. On 1716
a worker briefly showed a build order at a distance of
over ten tiles before moving away. On High the first
worker's last command had already changed.

* Apply `approach` to `frontbuild`. Track how far the
  first citizen is from the site at dispatch and on each
  repair pass. Require a decrease since the last check to
  defer a second long trip. Keep the other rules, including
  the order of idle workers and the ability to help a
  different site in the same pass.
* Replay 1713–20 and the separate High start on the ordinary
  draw. Compare outcomes to `home` and whether the earlier
  deferral still occurs. Score clock, workers, combat losses
  and completed buildings on both sides. Check whether it
  fixes the missed wall. Expand if the ten-minute evidence
  or general effects warrant it.

## Does the raiding party leave a shortage of defenders?

The largest negative result for `jobpay` was 1720 P1
with five extra draws. The rule authorized 29 citizen
purchases during the Bronze request and zero during the
next two. The first raid after requesting Dark sent
18 of 20 reserve troops at 5,361,308 ms. The group fled
4,104 ms later. It returned 13 to the pool. At minute
100 the army was down to one. Only 25 farm jobs were
listed around minute 141, with plenty of food.

Use the existing four-way comparison on 1713–20 with
draw 0 and draw 5. Add `jobline`, `holdline` over
`jobpay`, starting with the 1720 case. Compare each
pairing that changes one rule. Match the whole quartet
on the same clock. Identify the first decision in the
hiring arm and compare launches, defense, surviving farm
jobs, food and metal, then later worker deaths and
the result. A different fight before the first collapse
can change the whole game. Only call the original event
corrected if the pre-launch histories really match.

## Does a fight show up in the current action?

The guard rule kept nobody back at 5,361,308 ms on
1720 P1 +5 under the hiring experiment, even though two
of the soldiers had dealt damage in the previous second.
Keep the same proposed roster. When its center is within
24 tiles of town in Copper or later outside Deathmatch,
look for a visible, armed enemy soldier within the existing
six-tile engagement radius. Let the pool defend while
that contact persists. The next normal raid pass can try
again. Leave tower, boat and hidden threats out of this
test. Test `townclash` on its own and `jobclash` with the
citizen allowance. Begin on the original 1720 case, then
the full ordinary draw. Confirm that the initial missed
contact can be detected, check any earlier changes and
follow the first affected fight.

### Citizen orders during the saving phase

Freeze `jobpay` (`rolling`, `fixedpay`, `jobpay` in order) after the
two 8-map, two-offset panels on 1713–1728. Compare against `home` in the
mining build on **1745–1760**, both seats, 0/1/5/10 draws. Test whether
allowing affordable hires during saving actually creates additional worker
time, deposits and earlier ages. Also check the delayed ages, combat losses,
surplus vs food-constrained deaths and end results. Report the largest swings
both ways, including maps where a stronger economy precedes a collapse. Use
the same common cutoff and extension rules as the other confirmations.


### Protect the home guard when a frontier town falls

The fourth playtest showed a 21-strong force ordered to a barracks
foundation 65 tiles away after the last completed buildings fell.
The original builder also received a repair order elsewhere in the
same AI step. Try two independent changes against `home` on 1713–20
and High. Check the first order changed, builder survival, completed
sites, aid tasks, citizen and army losses, and both economies.

* `settled` removes a whole town from the own-town defense list only
  when it has no completed non-wall building and another town does.
  Keep the geometry and ID of mixed towns, the fallback if everything
  is unfinished, and the allied list unchanged.
* `forelist` and `foreman` record successful construction and resumption
  orders for a single step. Exclude these workers when the later idle
  repair pass tries to assign one again.

These checks apply before Copper too. Verify the activation time even
where the final positions match. Neither filter establishes that the
original building site was well chosen.


### Replace a portion of a shattered force during saving

On 1713–28, offsets 0 and 5, 31 of the 112 last saving attempts from
Copper onward contain a gap of at least five minutes without a nonworker
train order, starting with 16 or more troops and finishing with at most
half. This includes unpaid attempts. Game four had an even longer gap
in Industrial. Start with the eight ordinary unperturbed maps 1713–20
and the existing High case. Also extend 1720 offset 5 to look at the
unusual late-game losses, separately from the regular panel.

* `oneguard` protects two citizen costs and tries at most one existing
  land fighter request at an idle producer per step, after normal
  production. Require the waiting epoch cost in full, an army initially
  at least 16, and fewer than half that many left including trains.
  One resource must still need over two income samples. Freeze the
  extra budget for the whole attempt at one recent income sample
  of each resource. Classic's sample covers 60 AI steps.
* Verify accepted orders and the cap, the first replacement window and
  military presence, the wait to pay, loss of workers, the military
  exchange and the next age. Reconsider the threshold if help arrives
  after a fight has already been lost.


The control scan also found a reproducible instance. On 1728
seat 1 without extra draws a settlement was ordered at
6,042,572 ms, seven defenders were assigned 7.182 seconds later,
and the unfinished store was destroyed after another 15.789
seconds. Check `settled` from the start and `sitecase`, the same
rule switched on from the build receipt. Keep the latter out of
all promotion evidence. Require the original build and all earlier
orders and ticks to agree for this case.


The broad town filter changed stops, research or garrison choices
in Stone on both 1713 and 1714 and the High case, before the
defense we wanted to test. On 1713 it removed a site by 16:40.
Preserve the town list. In `loneaid`, check at the point of
assigning an existing group or creating a counterattack. From
Copper on, decline only a single unfinished building over two
guard radii away with no friendly citizen of our own within one
guard radius. Keep allied calls and Deathmatch untouched. Test
the two flagged maps 1717 and 1728, and the same 1713–20 and
High screen. Verify the old opening and inspect the first
change before any extensions.


### Local exploration before free scouting

Game four's two opening dogs went straight to Explore and later
died to towers. The longer [local search](CLASSIC_SCOUT_ROUTE.md)
on selected cases found no extra local metal. On 1713–20 test
a briefer route. Once the dog has been exclusively assigned,
send it toward the closest of up to five safe unexplored areas
within 24 tiles of town. Stop after four orders, five minutes,
the end of Prehistoric, or finding two reachable local patches
of each metal. Then resume normal Explore.

On the mining build compare `home`, `draft` and `homescan`, the
last layering `roll-homescan` on `roll-draft`. Use passive
`roll-map` observations (`sight`, `trail` and `homemap`) for
45 minutes and verify their prefixes against the unobserved
runs. Count local patches discovered and actually used, early
deaths, metal income, attacks that overrule exploration and
later age timings. Compare the route to `draft` separately
from changing who controls the dog.


### A retreat and a lost Bronze payment

On 1717 the `oneguard` seat never reached Bronze. Six gold
workers withdrew at 5,009,390 ms. In a single update Classic
accepted four Priests and a Prophet at one Temple, ten Spearmen,
three Samsons and four more units. The stock of gold and iron
went from 899/1,311 to 4/701. Hold the replacement policy fixed
and repeat that case first.

* `faithpay` withholds training for the Temple specialists while
  the metal release is active and the order would use reserved
  resources.
* `drypay` holds the missing metal itself for new training.
* `standpay` lets only land fighters that can start at an idle
  producer draw on the reserve.

All three start after `roll-oneguard`. They affect the ordinary
training pass on the land economy from Copper with the full
advance reserve and a short metal without miners. Keep the existing
emergency and limited replacement rules. Verify the first disabled
purchase, any redirection to another queue, the time to get
workers back, the actual payment, citizen survival and fighting
forces. Repeat the three policies on the other seven maps to
check how often this case occurs.

On 1728 `loneaid` did not change the threatened assignment.
The settlement's builder had received a move home 5.13 seconds
before the call. Run `outaid` over `loneaid`, ignoring workers
still in the militia's retreat list. Start with that case, then
use the same other eight plus High. The case counts separately.


### Observe Priests with and without direct orders

Red accepted twelve Priest orders in game four. No single-unit
direct orders were logged for those priests. Automatic conversion
is possible, and ordinary death records do not measure it.
Revisit the [nearby orders](CLASSIC_TEMPLE_DEFENSE.md) on the
mining build. Use 1713, 1716, 1719, 1720, 1721, 1722, 1724 and
1727 at zero extra draws. These are selected cases with Priest
orders, including both sides.

* `minister` uses `turnwatch vigilwatch convertnear roll-vestry`
  to record ownership transfers and existing opportunities. Every
  control must retain exactly the same events and ticks as `home`
  after excluding the added reports. Inspect what the Priests are
  doing, whether they have power and whether enemies reach them.
* `chantry` uses `turnwatch vigilwatch vigil convertnear`.
  Count accepted orders and units actually acquired separately.
  Match observed target IDs, measure the total cost gained and
  trace fighting and resource losses from the first chance.
  Capturing one soldier can affect later battles in either direction.


### Protecting occupied foundations

Game four lost the last developed structures of a distant town and sent both
an existing group and a fresh counter group to an unfinished barracks. Test
`withdrawtime + postcare` on the mining release. From Copper, decline a
single unfinished building outside two guard radii only if no nearby citizen
is still working or available. A militia withdrawal counts for its original
twelve seconds. Do the same check on the way out and at the existing package
review. Leave fights, developed towns, allies, home, early play and
deathmatch alone.

Recheck 1728 seat 1 draw 0 (known withdrawal), 1713–27 and the prior
1323416794 seat 2 case. Check two historical unbuilt orders separately
(1683 seat 1 draws 0 and 1, 1696 seat 2 draw 0) and run the next eight
development maps 1761–68 at draw zero. Inspect each first affected order,
whether the site survived, and what the troops did over the following
twenty minutes. For inactive games require exact replay. This is an order
validity check. A few active games cannot establish a win rate effect.

The timer fails the second call in the very same case. At 6,057,962 ms
the worker had been retreating for 13,338 ms. That clears the 12-second
gate and group 18 still departs. Switch to `postgoal`. Keep aid if
any nearby citizen has a job, has stopped, has no known destination, or
is moving within 12 tiles. Withhold it if everyone is moving elsewhere.
Use the same complete panel. The distant 12-tile rule qualifies only
unbuilt, solitary sites beyond two guard radii. Validate both the first
and second calls and check a save during the retreat.

### Departure checks

`readline` prints each prospective party's slots, current ids, orders,
home, centroid and nearby visible armed enemies. Run on the citizen
spending variant (1720, 1715) and on the control (1719, 1728, 1722,
1723), draws 0 and 5. Require replay without the added diagnostics.
This distinguishes troops actually fighting at home, fighting abroad
and being counted twice across upgrades. Compare `party.sent` with
`army.raid`. The former describes distinct group members and the latter
reports the number requested.

### Replacement from delivered resources

In 32 controls (1713–28, draws 0 and 5), 21 post-Bronze saving windows
had a training gap of at least five minutes in which an armed land
force of 16 or more fell by at least half. Count each window at most
once. Several windows came from the same game. A one-time credit while
saving for Bronze did little for later sustainment and sometimes
exposed a release of the whole reserve when a crew fled.

`rearm` starts at Bronze. Store the army count and cumulative deposits
on the first observation of each advance. If a force of 16 or more
falls below half strength including production and one reserve resource
is still over two income periods away, allow one queued land soldier
at an idle producer. Pay from at most a third of new deposits of each
resource since saving began. Keep two citizen food costs. Never borrow
from later deposits or skip the ordinary pass.

Start with 1713, 1716, 1717 and 1720, both 0 and 5. These are selected
for known losses. Require identical play through Bronze and inspect the
first purchase, the 2, 10 and 20 minute force, deaths and deposits,
and delay to the next age. Keep games without an opportunity. If the
policy actually changes training, check the next eight maps 1721–28
and report each panel separately. An extra order is useful only to the
extent it helps keep a force in the field.

### Reproduce the response pilots

Follow [the pilot setup](CLASSIC_STRATEGY_REVIEW.md#reproduce-the-new-pilots)
at the mining release `d0bfe824d1`. Use the same `make_arm` function
and base folders, then add these experimental script sets. Skip those
outside the question you are testing. Keep the original opponent for
the entire comparison, including the longer games.

```bash
make_arm approach onecrew followfix frontbuild roll-approach
make_arm foreman roll-forelist roll-foreman
make_arm settled roll-settled
make_arm sitecase roll-settled roll-sitecase
make_arm loneaid roll-loneaid
make_arm outaid roll-loneaid roll-outaid
make_arm postcare roll-withdrawtime roll-postcare
make_arm postgoal roll-postgoal
make_arm brace roll-postgoal roll-brace
make_arm oneguard roll-oneguard
make_arm standpay roll-oneguard roll-standpay
make_arm drypay roll-oneguard roll-drypay
make_arm faithpay roll-oneguard roll-faithpay
make_arm rearm roll-rearm
make_arm townclash roll-townclash
make_arm jobclash roll-rolling roll-fixedpay roll-jobpay roll-townclash
make_arm jobline roll-rolling roll-fixedpay roll-jobpay roll-holdline
make_arm jobread roll-rolling roll-fixedpay roll-jobpay roll-readline
make_arm readline roll-readline
make_arm keepback roll-weapons roll-keepback
make_arm breach roll-weapons roll-breach
make_arm siegewatch roll-weapons roll-siegewatch
make_arm stopmarch roll-weapons roll-siegewatch roll-stopmarch
make_arm draft roll-draft
make_arm homescan roll-draft roll-homescan
make_arm sight roll-map
make_arm trail roll-draft roll-map
make_arm homemap roll-draft roll-homescan roll-map
make_arm minister turnwatch vigilwatch convertnear roll-vestry
make_arm chantry turnwatch vigilwatch vigil convertnear
make_arm shrine turnwatch vigilwatch convertnear roll-vestry roll-receive roll-shrine
make_arm ward turnwatch vigilwatch convertnear roll-vestry roll-ward
make_arm veer turnwatch vigilwatch convertnear roll-vestry roll-ward roll-veer
make_arm rideby turnwatch vigilwatch convertnear roll-vestry roll-ward roll-veer roll-rideby
make_arm spire turnwatch vigilwatch convertnear roll-vestry roll-ward roll-veer roll-rideby roll-spire roll-spirepost
```

Use `brace` for the [engaged guard comparison](CLASSIC_GUARD_DECISIONS.md#keeping-a-fighting-guard-at-home).
Run `shrine` in the receiving seat for the
[Priest Tower comparison](CLASSIC_TEMPLE_DEFENSE.md#priest-towers-on-the-way-into-town).

The [first replacement results](CLASSIC_PRESSURE_PILOTS.md) include the
paired clocks, costs and short term changes. `copper_frontier.py` checks
the reserve and outpost interventions. `copper_dispatch.py` checks the
first launch and the siege and defense decisions. Use `copper_after.py`
on a paired games table with first differing order times. A report
without a change of orders contributes no before-and-after observation.

### Vary the draws at the guard decision itself

On 1728 at 6,049,754 ms a seven-soldier group could go to an
unattended foundation. Both arms lost the building. At 150 minutes
the control had inflicted many more losses in raids. At 300 minutes
both games still had no winner. Neither a single good later fight
nor a reversal on one map can price the order reliably.

Freeze the mining release, first player, draw zero through that
decision. Compare `home` and `postgoal`, plus ten pairs with one
through ten extra Lua draws at the first matching dispatch. Use
the same draw count for both sides of each pair. Check the entire
prefix against the original positions, every overlapping random
value, the site and membership on the first dispatch, and the
original settlement's loss time. Inspect any deviation. Track
armed land forces and ordinary economy samples separately for
both players. Also report raid members, civilian losses, military
exchange and deposits. Show the 20-minute effect separately
from the final 150-minute snapshot. Treat these as sensitivity
tests of one decision, never as eleven independent maps.

### Follow the home guard before a raid

The passive departure trace for 1720, draw 5, with `jobpay`
has a different explanation for the two hits just before launch.
At 5,361,308 ms the centroid of the 18 selected troops was
(55,51), about 30 tiles from (69,78). Seventeen were attacking
the same Sampson from the enemy's retreating party. The home
fight checks could not fire at this location.

Instrument the home pool as it fights. Track how many guards
are given one target, the current and desired orders, the
distance from the defended town, and whether the target
threatens a citizen. Compare the earlier `nearhand` pursuit
check on this exact opening and on control 1720. Require the
passive trace to replay the original commands and every tick.
If that rule changes an earlier encounter, isolate the decision
during this particular return. Keep direct worker defense.
Check the time until the next departure and actual results
of subsequent raids as well as losses at home.

### Pursuit, town boundaries and the farming district

Use the same mining-release files and executable as in
[the outpost comparison](CLASSIC_FRONTIER_AID.md). These
pilots reuse controls. Match the player, map and Copper draw
count. Start with small samples and look at the first change
before expanding. The first question is what the orders did
when a threat arrived.

* On 1720 the old pursuit screen changed an earlier fight
  at 2,945,449 ms. `edgecase` tests the same boundary only
  for the pool at 5,297,696 through 5,361,308 ms, with `jobpay`
  and five draws. It is a diagnostic confined to that encounter.
  For a general rule try stopping the home pool only if
  a target is outside our claim **and** inside a known tower's
  reach plus one tile. Keep direct defense of workers. Compare
  against `jobpay` on 1720 and 1715 and `home` on 1720, 1719,
  1728 and 1723. Use zero and five Copper draws.
* On defense the original threat score **rises** as an
  attacker or friendly army moves farther outside a town
  before leaving range. On 1715, 1719, 1720 and 1728 at
  zero draws, try decreasing the distance term instead.
  Use `postgoal` as reference. Test the attacking force,
  friendly support and both. Keep the contribution from a
  group inside the town and the cutoff distances unchanged.
  Only adjust our own towns from Copper outside deathmatch.
* On 1728 send the same seven soldiers to the nearby
  granary at (70, 72) where nine visible enemies were in
  range. Compare with `postgoal` across the eleven draw counts
  at the outpost decision. Check survival of the existing
  farms, the guard and the workers. Separately try sending an
  idle group to a granary inside the claim that has three or
  more visible enemy soldiers nearby. No abandoned foundation
  is required. Start with 1713, 1715–17, 1720, 1721, 1724 and
  1728 with zero draws.
* Compare `pace` against the same `home` games as `rearm`.
  At each purchase check that every age resource used can
  refill a whole income window before the slowest is ready.
  Cap the forecast at five windows. Keep the cumulative
  one-third spending limit. On 1716, 1717, 1720–24 and 1728
  at zero and five draws this includes every changed first
  decision from the initial and second `rearm` trials. This
  sample selects for the opportunity to intervene.

```bash
make_arm poolwatch roll-poolwatch
make_arm jobwatch roll-rolling roll-fixedpay roll-jobpay roll-poolwatch
make_arm jobedge roll-rolling roll-fixedpay roll-jobpay roll-boundary roll-nearhand
make_arm edgecase roll-rolling roll-fixedpay roll-jobpay roll-boundary roll-nearhand roll-edgecase
make_arm poolcover roll-poolcover
make_arm jobcover roll-rolling roll-fixedpay roll-jobpay roll-poolcover
make_arm nearfoe roll-postgoal roll-nearfoe
make_arm nearguard roll-postgoal roll-nearguard
make_arm nearboth roll-postgoal roll-nearfoe roll-nearguard
make_arm farmguard roll-postgoal roll-farmguard
make_arm fieldpost roll-postgoal roll-fieldpost
make_arm pace roll-rearm roll-pace
```

### A second set of saving positions

The original and second `rearm` pilots cover twelve maps with
zero and five Copper draws. At twenty minutes after the order,
opposing worker deposits and working time both fell on eleven
of the thirteen changed games. At the final sample the map mean
and median lead were positive even though our army had shrunk
and military exchange had worsened.

Use 1769–76 with both offsets as a separate check, keeping the
usual rotating candidate seat, the same mining release, PGO
binary, 150-minute cap and stock opponent. Run `home`, `rearm`
and `pace` on every start. Compare each to `home` before
contrasting them. Retain every inactive position. Look at
the first age payment, both field forces and departures, the
remaining buildings, citizens and the actual worker time and
deposits. Report a change of age reached separately from the
delay among payments both arms made. Use both the short
windows and the matched final sample. Extend one-sided caps
to 300 minutes and verify the original ticks and events.
Use a larger mirrored sample before choosing a general
replacement policy.

### Where does a spare guard go?

Compare `fieldpost` with `postgoal` on all of 1713–28 at zero draws.
Also replay 1717, 1721, 1724 and 1728, the four initial interventions,
under two separate restrictions. For `fieldlimit` only the group with
the new granary order should pass over targets outside the twelve-tile
post unless they threaten a citizen. Clear the marker on a new assignment.
For `fieldforce` require at least three troops and one defender per two
visible enemies. A different group can still take the assignment.
Compare where the groups actually went, local deaths and completed
buildings in the same circle in both games. Keep the 1728 comparison
with draws made at the call separate from the general trial.

`aidroute` observes an existing group just before reassignment to
a town. Record the visible opposition, friendly workers and the local
situation near the capital before a change to town selection. Replay
the baseline with exactly matching orders. `receive` observes the
opposite side of a temple transfer. Record the nearest priest if
visible in that tick, without assuming it was the caster.

In the 300-minute continuation of 1728 the farms survived the initial
fight, but later even repeated deaths at one tree did not stop fresh
orders. Try `pauseforest` together with `idleforest`. Keep the normal
alternative stand. While the route is flagged, if there is no alternate
and wood exceeds the personality's surplus, withhold new trips and
keep looking for another job. Prevent the fallback from recruiting
an explorer in place of a withheld cutter. Compare each of `home`,
`postgoal` and `farmguard` with its own change on the ordinary draw
before testing other maps. This measures three different histories
of one map.

```bash
make_arm fieldlimit roll-postgoal roll-fieldpost roll-fieldrole roll-fieldlimit
make_arm fieldforce roll-postgoal roll-fieldpost roll-fieldforce
make_arm aidroute roll-postgoal roll-aidroute
make_arm receive turnwatch vigilwatch convertnear roll-vestry roll-receive
make_arm pausehome roll-pauseforest roll-idleforest
make_arm pausepost roll-postgoal roll-pauseforest roll-idleforest
make_arm pausefarm roll-postgoal roll-farmguard roll-pauseforest roll-idleforest
```

### A limited exception to the age forecast

The [replacement comparisons](CLASSIC_REARM.md) use the same
deposit history for a third policy. Keep the cumulative third
of each resource deposited since the advance was requested.
Allow `bridge` to spend up to one measured income window per
resource on purchases that `pace` would postpone. Carry these
charges forward for the entire request. Use the eight selected
maps and eight fresh maps specified there.

```bash
make_arm bridge roll-rearm roll-pace roll-bridge
```

Compare `bridge` and the forward tower placement policy to
the same `home` controls on 1793–1808 in both seats with zero,
one, five and ten additional Copper draws. Keep the same
Prehistoric starts, mining release and 150-minute limit.
Compare the two policies separately to the unchanged opponent.
Keep inactive games and verify the ordinary controls in both
seats. Use the standard continuation for one-sided time caps.

## Gate and factory observations

See [forward towers](CLASSIC_FORWARD_TOWERS.md) and
[siege production](CLASSIC_SIEGE_PRODUCTION.md). Use the
`d0bfe824d1` Prehistoric protocol and the same mining opponent as
the replacement pilots. Apply the following with the existing
`make_arm` function. An overlay name without `roll-` is a trial
directory name. Rebuild all four offsets even if the first screen
only needs zero.

```bash
make_arm fortwatch roll-fortwatch roll-fortorders
make_arm frontgate roll-fortwatch roll-fortorders roll-frontgate
make_arm outerpost roll-fortwatch roll-fortorders roll-frontgate roll-outerpost
make_arm mend roll-fortwatch roll-fortorders roll-frontgate roll-outerpost roll-mend
make_arm wing roll-fortwatch roll-fortorders roll-frontgate roll-outerpost roll-wing
make_arm screenwall roll-screenwall
make_arm firstgun roll-fortwatch roll-fortorders roll-firstgun
make_arm fundgun roll-fortwatch roll-fortorders roll-firstgun roll-fundgun
make_arm sparegun roll-fortwatch roll-fortorders roll-firstgun roll-fundgun roll-sparegun
make_arm gunview roll-fortwatch roll-fortorders roll-firstgun roll-guntrack
make_arm fundview roll-fortwatch roll-fortorders roll-firstgun roll-fundgun roll-guntrack
make_arm shoot roll-fortwatch roll-fortorders roll-firstgun roll-guntrack roll-shell
make_arm shell roll-fortwatch roll-fortorders roll-firstgun roll-fundgun roll-guntrack roll-shell
make_arm opengap roll-fortwatch roll-fortorders roll-firstgun roll-guntrack roll-shell roll-gap
make_arm gap roll-fortwatch roll-fortorders roll-firstgun roll-fundgun roll-guntrack roll-shell roll-gap
make_arm lineview roll-fortwatch roll-fortorders roll-firstgun roll-fundgun roll-guntrack roll-lineview
make_arm twingun roll-fortwatch roll-fortorders roll-firstgun roll-fundgun roll-sparegun roll-twins roll-guntrack
```

Use the usual 150-minute game limit, zero extra Copper draws and
the ordinary alternating seat (one plus seed modulo two). Run
`home`, `fortwatch` and `outerpost` on 1713, 1714, 1716, 1718,
1720, 1723, 1724 and 1728. Repeat at offset 5. Take 1777–1784 as
new maps at zero. Use `frontgate` as a site-only check on 1716.
Compare each of `mend` and `wing` to `outerpost` at zero on 1714,
1716, 1720, 1723, 1724, 1777 and 1778. Keep `screenwall` for the
longer confirmation.

```bash
p=tools/classic_ai/pilots/recovery
original=(1713 1714 1716 1718 1720 1723 1724 1728)
gates=(1714 1716 1720 1723 1724 1777 1778)
python3 -I "$p/copper_fort.py" "$bank" "$out/draws" "${original[@]}" --arm outerpost --offsets 0 5
python3 -I "$p/copper_fort.py" "$bank" "$out/fresh" {1777..1784} --arm outerpost
for arm in mend wing; do
    python3 -I "$p/copper_fort.py" "$bank" "$out/$arm" "${gates[@]}" --arm "$arm"
done
```

Use `firstgun`, `fundgun` and `sparegun` at zero on the observer's
four original opportunities (1713, 1716, 1724, 1728) and five new
ones (1777, 1779, 1780, 1782, 1784). The passive versions `gunview`
and `fundview` need only run on maps with an actual purchase. Check
replay before attributing kills. For `shoot` and `opengap` compare
to `gunview` on 1713 and 1728. For `shell` use `fundview` on
1713, 1724 and 1728. For `gap` use `fundview` on 1724 and 1713.

To reconstruct the opposite seat, make a separate bank `reverse`
with the same seed and civilizations and invert only the candidate
seat. Use the pinned Classic opponent with `screenwall`'s
`build.lua`. Keep the candidate on the pinned stock builder with
diagnostics. Run `fortwatch` on the seven activated gates. Require
a match against `outerpost` in the original bank after removing
observer prints. Run `firstgun` and `fundgun` on all but 1723.
Repeat the purchase replays as above. Run `lineview` in the original
bank on 1713, 1724, 1777 and 1780 and in the reverse bank on 1716
and 1778.

```bash
python3 -I "$p/copper_fort.py" "$reverse" "$out/observer" "${gates[@]}" --reverse "$bank"
python3 -I "$p/copper_fort.py" "$reverse" "$out/reverse" 1714 1716 1720 1724 1777 1778 --arm fundgun --reverse "$bank"
python3 -I "$p/copper_guns.py" "$reverse" "$out/guns.csv" 1716 1720 1724 1777 1778 --arm fundgun
python3 -I "$p/copper_guns.py" "$bank" "$out/gap" 1724 1713 --arm gap
python3 -I "$p/copper_guns.py" "$bank" "$out/basic.csv" 1713 1724 1777 1780 --arm fundgun --spacing
python3 -I "$p/copper_guns.py" "$reverse" "$out/reversed.csv" 1716 1778 --arm fundgun --spacing
```

Use the ordinary after-order and force windows on `games.csv`,
including the 20-minute clip. Check each emitted `plan` and continue
one-sided caps. For the opposite seat the primary control is
`fortwatch`. For the single-gun shot tests use the corresponding
passive replay as the control. Keep an exact gate target and hits
within two tiles of it separate. Only a building loss with the
correct owner and ID counts as that gate falling.

## Escort and firing position

For the [escort study](CLASSIC_ESCORT.md) keep the pinned scripts and
gate opponent of the preceding section. In the private trial tree run

```bash
make_arm waved roll-escort
make_arm wavee roll-escort roll-withdrawguns
make_arm wavef roll-escort roll-withdrawguns roll-hitgun
make_arm waveh roll-escort roll-linkguns
make_arm wavei roll-escort roll-linkguns roll-sharehole
make_arm wavep roll-escort roll-linkguns roll-sharehole roll-deploygun
make_arm waveu roll-escort roll-linkguns roll-sharehole roll-deploygun roll-stagegun
make_arm covergun roll-fortwatch roll-fortorders roll-firstgun roll-guntrack roll-escort
make_arm bringgun roll-fortwatch roll-fortorders roll-firstgun roll-fundgun roll-guntrack roll-escort
make_arm screengun roll-fortwatch roll-fortorders roll-firstgun roll-fundgun roll-guntrack roll-escort roll-linkguns
make_arm battery roll-fortwatch roll-fortorders roll-firstgun roll-fundgun roll-guntrack roll-escort roll-linkguns roll-sharehole roll-deploygun roll-finishgun
make_arm crossgun roll-fortwatch roll-fortorders roll-firstgun roll-fundgun roll-guntrack roll-escort roll-linkguns roll-sharehole roll-deploygun roll-stagegun roll-finishgun
```

Use the same opening checks, seat reversal and after-order clip.
`covergun` compares to `gunview`. The other group changes compare
to `fundview`. The harness installs a private `trial_groups.lua`
per seat. Do not edit the shared group module in a paired run.

For the fixture, `sim` is the path to the benchmark executable,
`out` a new working directory and `p` this pilot directory. The
default map set is 1716, 1724, 1778 and 1627443. All expected
positions must be dry and reachable. Incomplete or shifted formations
fail the comparison. Use the same version of the fixture in both arms.

```bash
cases=(outside sortie two raid pair one foot solo inside open push lead follow)
probe() {
    local name=$1 source=$2
    shift 2
    python3 -I "$p/breach_probe.py" "$out/$name" --exe "$sim" --groups "$source" "$@"
}
probe control "$work/classic/lib/groups.lua" --cases "${cases[@]}"
probe staged "$work/arms/rngwaveu00/lib/groups.lua" --cases "${cases[@]}" --reference "$out/control"
probe layers "$work/classic/lib/groups.lua" --seeds 1716 1724 --seconds 420 --cases rush layer second double
probe posts "$work/arms/rngwavep00/lib/groups.lua" --seeds 1716 1724 --seconds 420 --cases rush layer second double --reference "$out/layers"
probe peek "$work/arms/rngwaveu00/lib/groups.lua" --seeds 1716 1724 --seconds 420 --cases rush layer second double --reference "$out/layers"
```

The first eleven cases also compare `waved` with the control.
On `sortie` try `wavee` and `wavef`. On `lead follow` compare
`waveh` and `wavei` to `waved`, with the same group and starting
positions in each half. Use `--score` to repeat the measurements in
place. Keep the same list of cases and seeds or write the shorter
table elsewhere first. Log and checksum files are read-only inputs.

The natural checkpoint was taken with the second seat on
`screengun` and the first on `screenwall`, no extra draws. Keep the
pinned `tools/classic_ai` path in `harness`, the same data overlay
and the same executable. For a fresh game use

```bash
export EE_AI_EXP=deposits,spending
cp -R "$work/classic" "$out/gate"
cp "$work/arms/rngscreenwall00/build.lua" "$out/gate/"
python3 -I "$harness/local_duel.py" "$out/saved" --exe "$sim" --seed 1724 --seconds 9000 --random-civ \
    --incumbent "$out/gate" --candidate "$work/arms/rngscreengun00" --candidate-seat 2 \
    --verify-save-at-ms 8598000 8650000
branch() {
    local ms=$1 name=$2
    shift 2
    python3 -I "$p/breach_resume.py" "$out/saved" "$ms" "$out/$name" --exe "$sim" --harness "$harness" "$@"
}
branch 8598000 baseline1724
branch 8598000 postP --groups "$work/arms/rngwavep00/lib/groups.lua"
branch 8598000 longP --groups "$work/arms/rngwavep00/lib/groups.lua" --raid-patch "$p/roll-finishgun.patch"
branch 8598000 longU --groups "$work/arms/rngwaveu00/lib/groups.lua" --raid-patch "$p/roll-finishgun.patch"
branch 8650000 lateRef
branch 8650000 lateU --groups "$work/arms/rngwaveu00/lib/groups.lua" --raid-patch "$p/roll-finishgun.patch"
ids=(--gun 33563528 --tower 16784045 --wall 16784036)
python3 -I "$p/breach_resume.py" impacts "$out/early.csv" "$out"/{baseline1724,postP,longP,longU} "${ids[@]}"
python3 -I "$p/breach_resume.py" impacts "$out/late.csv" "$out"/{lateRef,lateU} "${ids[@]}"
```

Check the IDs again if using a different position. Each row uses the
whole remaining game, with damage restricted to the specified gun.
The raid's returned count is the first completion message. Blank
means the raid had no such message in this window. Replay changes
take effect at load, so neither branch counts as another start from
Prehistoric.

## Replaying the escort and its orders

For the [orders study](CLASSIC_SIEGE_ORDERS.md) keep the same pinned
Classic scripts, private `lib/groups.lua`, control machine and forward
opponent as the escort study. Make the arms at offset zero.

```bash
make_arm gunmix roll-fortwatch roll-fortorders roll-firstgun roll-fundgun roll-guntrack roll-gunmix
make_arm batterycap roll-fortwatch roll-fortorders roll-firstgun roll-fundgun roll-guntrack roll-batterycap
make_arm towerlead roll-fortwatch roll-fortorders roll-firstgun roll-fundgun roll-guntrack roll-escort roll-linkguns roll-sharehole roll-deploygun roll-stagegun roll-towerlead roll-finishgun
make_arm parry roll-fortwatch roll-fortorders roll-firstgun roll-fundgun roll-guntrack roll-escort roll-linkguns roll-sharehole roll-deploygun roll-stagegun roll-parry roll-finishgun roll-recordgun
make_arm fold roll-fortwatch roll-fortorders roll-firstgun roll-fundgun roll-guntrack roll-escort roll-linkguns roll-sharehole roll-deploygun roll-stagegun roll-parry roll-fold roll-finishgun roll-recordgun
make_arm prepgap roll-fortwatch roll-fortorders roll-firstgun roll-fundgun roll-guntrack roll-prepgap roll-pushgun roll-recordgun
make_arm charge roll-fortwatch roll-fortorders roll-firstgun roll-fundgun roll-guntrack roll-prepgap roll-charge roll-pushgun roll-recordgun
make_arm rejoin roll-fortwatch roll-fortorders roll-firstgun roll-fundgun roll-guntrack roll-prepgap roll-charge roll-rejoin roll-pushgun roll-recordgun
make_arm watchgap roll-fortwatch roll-fortorders roll-firstgun roll-fundgun roll-guntrack roll-prepgap roll-charge roll-rejoin roll-watchgap roll-pushgun roll-recordgun
make_arm guardgate roll-fortwatch roll-fortorders roll-firstgun roll-fundgun roll-sparegun roll-guardgate
make_arm fundgate roll-fortwatch roll-fortorders roll-firstgun roll-fundgun roll-fundgate
make_arm gatewatch roll-fortwatch roll-fortorders roll-firstgun roll-fundgun roll-fundgate roll-guntrack roll-prepgap roll-charge roll-rejoin roll-watchgap roll-pushgun roll-recordgun
```

`copper_fort.py` defaults to the same purchase rule with the earlier
orders when comparing an escort. `--combined` on `watchgap` or
`gatewatch` uses the original budget and tactical orders together as
control. It includes accepted purchases as interventions, ignores
passive gun surveys and still checks the sequence of game commands
and simulation checksums. Example with the ordinary opponent and
the three original forward starts follows.

```bash
python3 -I "$p/copper_fort.py" "$normal" "$out/watch" 1713 1724 1777 1780 --arm watchgap
python3 -I "$p/copper_fort.py" "$normal" "$out/both" 1713 1724 1777 1780 --arm watchgap --combined
python3 -I "$p/copper_fort.py" "$forward" "$out/facing" 1716 1724 1778 --arm watchgap --reverse "$normal"
python3 -I "$p/copper_guns.py" "$forward" "$out/facing" 1716 1724 1778 --arm watchgap
```

Use the same checkpoint harness as above. On 1780 create `twinsave`
by copying `twingun` with the original private `lib/groups.lua`
from `d0bfe824d1`. Run for 6,720 seconds with checkpoints at
5455000 and 6050000 ms. Keep the same end at
6720701 ms. For the earlier position use `roll-ranks.patch` to log
group requests and test `roll-gunshare.patch`, `roll-batterycap.patch`
and `roll-gunmix.patch` separately. The one-gun tactical branches
use the last of these with the ranks logger. From the later position
use the same army patches without either change to drafting.
For the two positions on 1724 keep `screengun` through the save.

```bash
python3 -I "$p/breach_resume.py" "$base1780" 5455000 "$out/draftRank" --harness "$harness" --exe "$exe" --raid-patch "$p/roll-ranks.patch"
python3 -I "$p/breach_resume.py" "$base1780" 5455000 "$out/watchOne" --harness "$harness" --exe "$exe" --groups "$arms/rngwatchgap00/lib/groups.lua" --raid-patch "$p/roll-ranks.patch" --raid-patch "$p/roll-gunmix.patch" --raid-patch "$p/roll-recordgun.patch" --raid-patch "$p/roll-pushgun.patch"
python3 -I "$p/breach_group.py" "$out/orders.csv" 26 "$out"/{draftRank,watchOne}
```

For the volley branches apply only the army changes needed on top
of the existing purchase scripts. `waveu` uses `roll-finishgun`.
`parry` and `fold` also use `roll-recordgun`. From `prepgap` onward
use `roll-recordgun` and `roll-pushgun`. Compare only branches from
one seed, seat, checkpoint digest and end time at a time.

### Transition to default siege orders

The [release checks](CLASSIC_SIEGE_LIVE.md) use the new optional
group controller and unmodified production. For the two purchase
pilots on `d0bfe824d1`, build their exact predecessors with the earlier
recipes. Both are ordinary draws only.

```bash
make_arm staygoal roll-fortwatch roll-fortorders roll-firstgun roll-fundgun roll-guntrack roll-prepgap roll-charge roll-rejoin roll-watchgap roll-pushgun roll-recordgun roll-staygoal
make_arm readyfire roll-fortwatch roll-fortorders roll-firstgun roll-fundgun roll-guntrack roll-prepgap roll-charge roll-rejoin roll-watchgap roll-pushgun roll-recordgun roll-readyfire
```

`staygoal` keeps the assault objective in the pilot. `readyfire`
retains the original pilot orders and waits for 32 army units before
funding a gun. Score the second with `--combined` against the
ordinary opponent or the same forward-tower opponent. The related
`readygun` base for an orders-only check consists of `fundview` and
`roll-readyfire`. These are research overlays, separate from the
orders now used by Classic.
