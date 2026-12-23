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
