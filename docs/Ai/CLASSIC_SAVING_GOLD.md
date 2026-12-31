# Saving the last gold for Dark

Classic can know it wants the Dark Age and still spend every delivery
of gold. While a standing cavalry or bow order keeps the army supplied,
it can prevent the advance even when both food and iron pile up.

## What to try

Keep the usual conditions for [standing orders](CLASSIC_ARMY_BALANCE.md).
Require a pending Dark Age, the full reserve, positive gold income,
at least twelve troops alive and twenty with the military queue.
The existing rule holds these orders once the other two resources
are covered. Start earlier when gold will take longest to collect.

1. Calculate the extra gold needed after **one** purchase.
2. Compare that wait with the current food and iron shortfalls,
   using the measured income of each resource. Compare the products
   directly so two waits over ten minutes remain distinguishable.
3. Train as usual on ties, with an unmet food or iron need that has
   no income, or when gold will already cover the advance after the
   purchase. Leave the frontline, guns and emergency orders alone.

This rule only covers gold on the Bronze standing order. In particular
it does not try to reserve food, or predict when mining will stop.

## How to decide

Freeze `877619b802` against `d590fc1589` on 60201–60224. Use ordinary
Classic permissions, Prehistoric starts, the paid PGO engine and a
mirror plus both seat changes through minute 300. Keep unchanged
games, both resource levels and all early ends. Verify the first
omitted order. Compare each seat's Dark completion against its own
mirror, counting failure to finish by the common endpoint at that
endpoint. Report reach, both-completed timing and the censored
comparison separately. Track later ages, deposits less stock growth,
armies, land losses, raw and adjusted exchange and outcomes at
150, 210 and 300 minutes. Count maps equally.

Before that check, look at the 48 original trial seats from the
[blocked hire study](CLASSIC_BLOCKED_HIRES.md) through minute 165.
Forty-five had at least one sample while waiting, and 43 of those
paid. Take all eight seats where the standing queue took gold for
a rider or foot bow while at least twelve troops were alive and
twenty were in the field or in training. Replay `d73827af76` on
`d07deaa3c7` through minute 145. Compare loss, replenishment and
exchange two and ten minutes after the first change, and both
economies and ages at the last common sample. This is a selected
test of the mechanism. An order with the right army size need
not satisfy the other conditions.

## What happened on the game-eight map

Use the [paid mine comparison](CLASSIC_GAME_8.md#can-yellow-afford-the-army-with-no-free-garrison-credit).
Blue plays the same script in each game. Both opponents get the
rule under test. All three pay for their mine promotions and play
without the extra reports. The map supplies the example. None of
these runs recreates human commands.

Red requested Dark at **87:27**. The price was 3,168 food, 1,650
gold and 1,650 iron. In the first replay, food and iron first
covered the bill together in the 107:30 sample. The standing queue
first waited for gold at 109:10. By then twenty minutes had gone by.

Change a single rule between adjacent replays. The time in the
table is the first different command. The preceding records include
all three players' commands, samples and
logged tower sites. Check the simulation hashes as well.

| Row | Revision | First change for Red | Same records | Same hashes |
| --- | --- | --- | ---: | ---: |
| Paid | `793684669a` | Original savings rule | | |
| Protect | `a8bf36f334` | 87:58, held a rider | 10,337 | 6,190 |
| Pair | `ecdc258fbd` | 96:36, held a Catapult | 12,429 | 6,796 |
| Cover | `178851f520` | 114:33, bought a Simple Bowman | 16,149 | 8,056 |

Protect compared the collection times above. Red had 18 soldiers
and 21 including the queue when it skipped the first cavalry order.
It more than doubled its highest sampled gold balance while saving.
But it still bought eight Catapults for 1,200 gold at listed prices.
It lost eight, seven to Trebuchets. Pair also delayed extra standing
Catapults when it already had two, including those in production.
Cover kept Pair and allowed [emergency foot archers](CLASSIC_HOME_ARCHERS.md).
All three changes affect spending. None slows the simulation clock
or changes the price of the next age.

| Red while waiting | First hold | Peak gold sampled | Training orders in gold | Soldier spending in gold | Paid for Dark | Reached Dark |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Paid | 109:10 | 618 | 4,410 | 4,260 | — | — |
| Protect | 87:58 | 1,369 | 3,315 | 3,315 | — | — |
| Pair | 87:58 | 1,581 | 765 | 765 | 111:05 | 111:54 |
| Cover | 87:58 | 1,581 | 765 | 765 | 111:05 | 111:54 |

Stop counting when Red pays or at 135 minutes. These spans differ.
Use the accepted orders at list prices and the spending records
separately. A repeated decision to wait does not mean another
unit would have been bought. Half-minute samples can miss a full
balance just before a payment.

Use a **common** window from 112:30 to 135:00 for the defense. Count
enemy kills on land citizens and completed buildings, military deaths
and the associated listed military cost. The last two columns give
the surviving numbers at 135.

| Red | Citizens killed | Buildings lost | Military lost | Cost | Land workers | Army |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Paid | 59 | 53 | 159 | 12,110 | 67 | 1 |
| Protect | 24 | 14 | 102 | 8,810 | 119 | 26 |
| Pair | 123 | 56 | 111 | 8,650 | 24 | 0 |
| Cover | 46 | 31 | 114 | 8,160 | 88 | 18 |

The cheapest military losses were in Cover. Protect kept the most
workers and the largest army without advancing. The age itself
does not give the defender Pikemen. The Dark standing line still
requests Phalanxes. Red ordered 53 in Pair and 56 in Cover. Cover
also ordered 25 Simple Bowmen. A lost worker or a saved building
cannot be attributed to one order after the two matches diverge.
In particular, the attacking forces also changed.

[Age payments](results/classic_pace_save_gold_bills.csv) ·
[Towns](results/classic_pace_save_gold_towns.csv) ·
[Defense](results/classic_pace_save_gold_defense.csv) ·
[Last hits](results/classic_pace_save_gold_attackers.csv) ·
[Earlier waits](results/classic_pace_save_gold_waiting.csv)

The defense table's `lost` column counts military losses. The
attackers table separates completed buildings. Rows over the whole
22½ minutes include the two shorter intervals.

## Why the reserve matters during a defense

In the Cover replay a diagnostic copy (`73ef6de05d`) reproduced all
19,791 commands, samples and placement records and 9,492 checksums.
Inspect Composite Bow at each upgrade review. The first attempt
to trace it mishandled an empty queue and raised Lua errors. Exclude
that run. No scoring rows come from it.

Red checked the upgrade 271 times after reaching Dark. On 102 checks
the purchase never reached the budget test. Red lacked gold on 129.
On the other **40** it had enough gold and held it for the next age.
All 40 had archers eligible for immediate conversion. At 116:52, for
instance, Red had four Simple Bowmen and 71 gold. Converting them
would have cost 65 wood and 65 gold for the entire line. These are
repeated checks on the same technology.

[Matched traces](results/classic_pace_save_gold_proof.csv) ·
[Every Composite Bow review](results/classic_pace_save_gold_quotes.csv)

## Eight selected starts

Seven changed, all at an omitted purchase of the expected type.
The other seat (59306 P1) played identically through the last
common sample. No new worker, siege or tactical intervention
went into this version.

| Measure | Previous | Protect |
| --- | ---: | ---: |
| Reached Dark by the earlier end | 7 | 8 |
| Reached Middle | 5 | 6 |
| Reached Renaissance | 3 | 3 |
| Army ten minutes from the change, seven seats | 260 | 301 |
| Citizens killed in those ten minutes | 22 | 38 |
| Enemy citizens killed | 20 | 9 |
| Military exchange | −5,435 | −3,900 |
| Army at the matched endpoint, all eight | 215 | 164 |
| Land workers at that point | 612 | 728 |
| Metal delivered from the original request | 149,750 | 155,638 |
| Deposits less stock growth from that request | 393,770 | 400,346 |

On the seven starts where both reached Dark, the saving averaged
78 seconds with a median of 70. On 59317 P2 only Protect reached
Dark. It did so at 139:12. The original lost at 144:34. At 144:30
the land worker counts were 88 and one respectively.

Across all eight, with a missing age set to the common end, Dark
came 109 seconds earlier on average and 88 seconds earlier at
the median. Middle among the five common completions was 127
seconds later on average with zero median change. The median
worker change at the end was −1 and the median army change zero.
Three armies were smaller, two larger, three tied. The two biggest
drops were 35 on 59301 P2 and 27 on 59323 P1.

Endpoint spending includes the advance itself. The pilot supports
a faster Dark Age on these starts. Check whether Classic makes
good use of it before treating this as a gain in strength.

[First orders and age times](results/classic_pace_save_gold_pilot.csv) ·
[Matched windows](results/classic_pace_save_gold_windows.csv)

The `two`, `ten` and `twenty` rows start at the first different
command. The `waiting` and `end` rows start at the original
request and stop after 25 minutes and at the earlier end
respectively. Stocks and populations use the latest common
sample. `dark_delay` is in minutes. Event times are milliseconds.
