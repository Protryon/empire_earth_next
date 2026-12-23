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
