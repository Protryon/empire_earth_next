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

## Fresh maps and the actual bills

Keep the existing standing orders. The first eight starts overstated
the effect on Dark. The trial did buy more later advances, which is
worth following separately from how it protected gold.

All 72 games ran cleanly. In 39 of the 48 seat comparisons the order
stream and measured state agreed through the cutoff. The other nine
came from nine different maps. The change omitted four Bronze Spear
Cavalry and five Simple Bowmen. In two of those decisions the trial
paid for a Phalanx instead. Check the actual orders on that tick, since
the planner can consider more than one candidate.

| Cutoff in minutes | Wins | Losses | Unfinished | Maps up / tied / down |
| --- | ---: | ---: | ---: | ---: |
| 150 | 5 | 5 | 38 | 1 / 22 / 1 |
| 210 | 12 | 11 | 25 | 1 / 23 / 0 |
| 300 | 19 | 19 | 10 | 0 / 24 / 0 |

At 300 minutes every changed seat kept the same outcome as its mirror.
One won later, seven still lost and one reached the limit. Five of
the seven losses came later. At a matched clock these games can have
a better surviving army and more workers without ever recovering.

| Age | Seats reaching it, old → trial | Mean seconds earlier, all 48 | Mean among both completions | Median among both |
| --- | ---: | ---: | ---: | ---: |
| Dark | 43 → 43 | −0.53 | −0.60 | 0 |
| Middle | 39 → 40 | +54.25 | +27.18 | 0 |
| Renaissance | 35 → 37 | +103.41 | +17.71 | 0 |

Use the earlier end for a missing completion. Among the nine changed
seats, four reached Dark sooner, three later, one at exactly the same
time and one never reached it in either run. The eight common
completions averaged 3.2 seconds later with a median 5.6 seconds
earlier. On seven of those eight starts the standing order paid for
the same class within 5 to 46 seconds of the hold.

At the last shared sample before either successful Dark order, the
eight pairs held **50 more gold in total** with a median change of
−9.5. While still waiting, the seven pairs observed two minutes after
the change held 150 more in total. At five minutes six eligible
pairs held 565 less. The population changes as the earlier side
pays. The table uses the accepted research command for this boundary.
A later spending report can already include the advance.

### What the extra spending bought

Over all 24 maps, the paired means at the matched endpoint were
+6.85 workers, +3.35 troops, +503 metal, +928 deposits less growth
in storage and −8.19 land citizen deaths. Raw military exchange rose
506, income-adjusted exchange 1,247 and exchange adjusted after
removing stored wood growth 941. All these medians were zero.
Deposits less stock growth increased on eight maps and fell on one.
The two-sided sign test gives 0.039 on that measure alone across
many correlated comparisons.

Use the separate purchase records to see how that happened. Sum the
nine changed seats from the last common report before the first
different order through the last shared report in each window.

| Minutes from the change | All charges | Epochs | All other charges | Median other charges |
| --- | ---: | ---: | ---: | ---: |
| 2 | −645 | 0 | −645 | 0 |
| 5 | +961 | 0 | +961 | +150 |
| 10 | −7,089 | −6,468 | −621 | −355 |
| 30 | +12,904 | +7,656 | +5,248 | +1,061 |
| Matched end | +43,080 | +53,724 | −10,644 | +414 |

At 30 minutes eight seats invested more in buildings. At the end
the largest other shifts were −10,855 for soldiers and +8,900 for
techs. Five spent more on soldiers, so the aggregate drop came from
the other four. These are recorded charges. Credits, stock movements
and report boundaries can make deposits less stock growth differ.

### Extending the rule to the last input

Try `238db374b6` on the first eight changed seats available before
60224 finished. Keep the gold rule and also protect food or iron
when paying would lengthen the longest projected wait. Require a
calm home and a full reserve. Leave guns and emergencies available.
Compare with both earlier policies through minute 147.

Only three decisions changed relative to gold alone. All three
withheld a Phalanx over iron. Dark came 78 and 67 seconds earlier
on two starts and 17 seconds later on the third. At two minutes
all three had fewer troops. At ten minutes they had five fewer
troops and four more land citizen deaths combined. These eight
starts were selected for a previous gold decision. A test of iron
constraints needs its own starts. Keep both changes off.

### Records for 60201–60224

[Panel](results/classic_pace_gold_clock_panel.csv) ·
[Games](results/classic_pace_gold_clock_games.csv) ·
[Outcomes](results/classic_pace_gold_clock_outcomes.csv) ·
[Map scores](results/classic_pace_gold_clock_maps.csv) ·
[Seat pairs](results/classic_pace_gold_clock_matched.csv) ·
[Measures](results/classic_pace_gold_clock_measures.csv)

[Order checks](results/classic_pace_gold_clock_orders.csv) ·
[First transactions](results/classic_pace_gold_clock_events.csv) ·
[Refills](results/classic_pace_gold_clock_payments.csv) ·
[Age times](results/classic_pace_gold_clock_ages.csv) ·
[Balances](results/classic_pace_gold_clock_flow.csv) ·
[Purchases](results/classic_pace_gold_clock_bills.csv) ·
[Follow-up](results/classic_pace_gold_clock_windows.csv)

[Three-way checks](results/classic_pace_gold_clock_arms.csv) ·
[Changed orders](results/classic_pace_gold_clock_tickets.csv) ·
[Age orders and completions](results/classic_pace_gold_clock_arrivals.csv) ·
[Follow-up against both policies](results/classic_pace_gold_clock_later.csv)

Times are game milliseconds except the columns for seconds saved.
In the follow-up and purchase tables, 300 denotes the matched end.
In the three-way comparison, `gold` means the single-resource trial
and `both` includes the additional constraint.
