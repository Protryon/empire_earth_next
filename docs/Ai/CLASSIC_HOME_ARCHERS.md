# A foot archer during a home attack

When Classic is below eight troops, ordinary standing orders wait
before requesting foot archers. In a prolonged defense the town
can keep paying for frontline replacements without ever reaching
eight. See [Red in the game-eight rerun](CLASSIC_GAME_8.md#what-happened-to-red).

## Check on new maps

Freeze `ac1104f9bb` against `d590fc1589` on 60101–60124. Use the
same PGO simulator, ordinary Classic permissions and Prehistoric
start in the mirror and both seat changes through 300 minutes.
Use the first command change and require a successful bow purchase
at that moment. Report exceptions and keep the unchanged seats.
Use the same timestamps for the control.

Compare citizen and military losses, listed military exchange,
worker count, surviving army and completed buildings lost at two
and ten minutes. Include hires. Killing fewer workers can be an
artifact of recruiting fewer replacements. Report outcomes at
150, 210 and 300, and the matched economic and military measures
averaged by map. Analyze urgent orders separately from standing
replacements. Check whether these purchases starve the next age.

## Why check the rule

Screen the 48 changed-policy seats from the
[blocked hire study](CLASSIC_BLOCKED_HIRES.md) through minute 210.
Thirteen had a Bronze through Middle Ages sample below eight soldiers
with another ten minutes available. For each seat take the ten-minute
window after such a sample with the most foot infantry losses without
recorded damage. Replay the six highest from Prehistoric to minute 162
with the same engine, opponent and map. This selection favors an
improvement. Use the other starts and the new maps to check how often
it applies.

Count damage to the enemy under the lost unit's final ID since the
start. Upgrades can replace IDs. A unit can also block movement or
take hits without dealing damage. Across the six original windows
190 of 339 military losses had no recorded damage. Foot infantry
accounted for 175 of those. Two of 23 lost standing foot archers
had no recorded damage. The units face different risks.

### A skipped purchase is a change too

First try including the bow quota during a home alarm below eight
(`4255ebcf43` against `d07deaa3c7`). It changed four games. On
59303 P2 the new budget dropped a Cataphract order at 123:25.613.
The first emergency archer order came 8 minutes 38 seconds later.
The other three games changed with the first bow order.

Then allow the new option first and retain the original budget for
the rest of the army if the range cannot place an order
(`4355149570` on the same base). All four changes now coincided
with a confirmed archer purchase. On 59303 it came at 126:25.163.
The full candidate at `ac1104f9bb` uses the same purchase logic on
the newer build with tests for insufficient stock, too many paid
orders, a failed bow purchase, an expired alarm and the old
eight-soldier boundary.

| Same original windows on six maps | Land workers killed | New hires ordered | Land workers left | Military losses | No recorded damage | Army left | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Original | 475 | 220 | 349 | 339 | 190 | 44 | −18,655 |
| Change quotas | 419 | 198 | 414 | 326 | 155 | 48 | −20,095 |
| Bow first | 434 | 198 | 399 | 308 | 157 | 53 | −19,360 |

Reset the comparison to the first changed order on the four affected
starts. Use the corresponding control time for each variant. The
earlier start of the first experiment on 59303 changes the baseline.

| First ten minutes from each change | Land workers killed | New hires ordered | Land workers left | Military losses | Buildings lost | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Control for change quotas | 249 | 90 | 315 | 219 | 97 | −13,070 |
| Change quotas | 171 | 53 | 349 | 274 | 98 | −14,925 |
| Control for bow first | 257 | 90 | 300 | 213 | 99 | −11,615 |
| Bow first | 185 | 53 | 331 | 244 | 101 | −13,250 |

The second version had 31 more workers left despite ordering 37
fewer. Military losses rose by 31. The first two minutes had two
more civilian deaths. At twenty minutes only two matched histories
remained long enough to score. Keep the result local to the overrun
towns. [Selection](results/classic_pace_home_bows_screen.csv) ·
[Paired windows](results/classic_pace_home_bows_windows.csv)

`defense` uses the original selection time. `early`, `first` and
`later` cover two, ten and twenty minutes after the first different
order. Stocks and counts come from samples. The casualty table counts
enemy last hits, excluding off-map entries. Exchange subtracts the
listed cost of our military losses from the other side's.

## Red on the game-eight map

Compare `1f48245a83` to `793684669a` in the same
[three-Classic paid lobby](CLASSIC_GAME_8.md#can-yellow-afford-the-army-with-no-free-garrison-credit).
Both Red and Yellow have the new choice. Blue stays on the original
playtest AI. The first 7,960 checksum lines matched through
113:10.811. Both histories agreed on 15,961 orders, samples and
tower placement records. At 113:10.868 Red had five live troops
and ten including paid queues. The next order was a Simple Bowman.
Only Red used the new option, 36 times by the cap.

| Red from 112:30 to 135:00 | Original | Bow first |
| --- | ---: | ---: |
| Citizens killed on land | 59 | 53 |
| Completed buildings lost | 53 | 27 |
| Farms lost | 22 | 9 |
| Military losses | 159 | 182 |
| Listed military cost lost | 12,110 | 13,200 |
| Yellow troops killed by Red | 30 | 44 |
| Yellow military cost lost to Red | 2,370 | 3,600 |
| Land workers at 135 | 67 | 68 |
| Army at 135 | 1 | 0 |

The extra archers helped preserve buildings. The town still ran out
of soldiers and remained in Bronze. Examine the gold shortage before
the emergency to understand that part of the defeat.

[Archer orders](results/classic_pace_home_bows_purchases.csv) ·
[Defense](results/classic_pace_home_bows_fight.csv) ·
[Losses by attacker](results/classic_pace_home_bows_losses.csv) ·
[Economies](results/classic_pace_home_bows_economy.csv)

As in the [original comparison](CLASSIC_GAME_8.md), the last defense
row for each seat combines the two preceding windows. The `built`
and `staffed` counts in the economy file refer to farm plots.

### Worker accounting

Training orders use full class names, including the boat's era.
The death records usually use `boat` or `citizen`. The first order
count treated full fishing-boat class names as military. Use the
[worker classification](../../tools/classic_ai/exchange.py) on both
forms. Include the generic boat label in the separate by-attacker
count. The revised order and boat columns leave the six selections,
land citizen losses and military exchange unchanged.

## Decision after 72 games

Make the ordinary bow order available when home is under attack
and the army has fewer than eight soldiers. Keep the eight-soldier
threshold in a quiet town. This applies from Bronze until Renaissance.
Use the current income, population room, availability of an idle
producer and food for two replacement citizens. If a bow cannot be
paid for, keep the original quotas for the other units. The change
is in `8861d95864`.

The main benefit was preserving a town under pressure. The 24 new
maps give **no evidence of a higher win rate**. All 11 players who
used the new rule in this sample lost in both versions. Eight held
out longer. The mean extension was 4.76 minutes and the median
was 41 seconds. One player held on for 25.48 extra minutes.

### At the first different order

In all 11 changed seats a paid standing bow was the first change.
Seven bought the simple bowman, three bought a composite bow and
one bought a longbow. Within ten minutes, ordinary bow orders
rose from 50 to 113. There were 63 orders below eight and no
`relief.train` orders on either side. The 37 other seats had
identical commands through the common end.

Totals below refer only to those 11 defenses. Median changes use
the difference within each defense. Buildings count finished
structures destroyed by the opponent. Troop losses and exchange
use listed prices. Positive exchange favors the defender.

| Measure | Two minutes, previous → new | Median change | Ten minutes, previous → new | Median change |
| --- | ---: | ---: | ---: | ---: |
| Land citizen combat deaths | 73 → 69 | 0 | 478 → 461 | −6 |
| Citizen hires | 24 → 27 | 0 | 224 → 212 | 0 |
| Living land workers | 1,189 → 1,189 | 0 | 950 → 974 | +3 |
| Completed buildings lost | 61 → 57 | 0 | 279 → 252 | −1 |
| Army | 58 → 63 | 0 | 72 → 100 | +1 |
| Military losses | 10,095 → 10,245 | +60 | 41,915 → 42,065 | +30 |
| Military exchange | −5,290 → −5,045 | 0 | −16,655 → −18,740 | −195 |

At ten minutes the towns used an average of 326 more resources
after subtracting stock growth, median +421. Nine spent more.
The decline in military exchange still matters. In seven of 11
defenses it went down. At the common end the aggregate gain in
exchange was 10,520 but the median was −860. Use the shorter
window to evaluate the immediate defense.

### Whole games and the next age

One previous-policy mirror and two substitutions per map.
Count a substitution by the seat that ran the test script.
At minute 150 the candidate led 12–9 with 27 open. Three
defeats had been delayed. At 210 it was 17–17 with 14 open.
At 300 it was 22–22 with four open. Every map had zero net
margin at 210 and 300. A seat finishing at the time limit counts
as open, with no estimate of its eventual winner.

Across all 24 maps at common samples, including unchanged seats,
the mean change was +2.19 land workers, +0.23 military units,
−3.60 land citizen combat deaths, +206 metal, +313 receipts
after stock growth, +187 raw exchange and +398 exchange adjusted
for receipts after stock growth. All seven map medians were zero.

Dark completions by the earlier endpoint of each pair went from
42 to 43 of 48. Middle remained 35 of 48, with one later arrival.
Renaissance went from 30 to 31. The difference in age timing was
zero at the median, including when an unfinished advance is
charged the time remaining to the matched end.

### Check on the newer build

Repeat six pressured starts that changed in the original comparison.
Use `0e9c1517e3` and `8861d95864` against the same `3098eb7f38`
opponent through minute 140. Treat these replays separately. The
earlier policies chose the sample. Two games stayed identical.
In all four others the first change was again a paid bow.

* Ten minutes later completed buildings lost fell from 60 to 44.
  Citizen deaths totaled 108 in both versions. Three towns lost
  fewer citizens. One lost 23 more. Army counts were 67 and 69.
* By each common end citizen deaths fell from 549 to 409. All
  four lost fewer. There were 62 more land workers and two more
  troops in total. Additional income of 15,159 exceeded the 9,135
  in extra troop losses. After subtracting stock growth only 5,020
  more resources went into use. The economy did not immediately
  turn all the extra production into replacements.
* Three of the four were still fighting at 140 in both versions.
  The fourth lost at minute 112 instead of 115. The two unchanged
  towns had already fallen.

### Files

[All games](results/classic_pace_home_archers_games.csv) ·
[Map margins](results/classic_pace_home_archers_maps.csv) ·
[Outcomes](results/classic_pace_home_archers_outcomes.csv) ·
[Matched endpoints](results/classic_pace_home_archers_matched.csv) ·
[Measures](results/classic_pace_home_archers_measures.csv) ·
[All maps](results/classic_pace_home_archers_panel.csv)

[First changes](results/classic_pace_home_archers_orders.csv) ·
[Payment records](results/classic_pace_home_archers_events.csv) ·
[Ten-minute orders](results/classic_pace_home_archers_payments.csv) ·
[Defense windows](results/classic_pace_home_archers_windows.csv) ·
[Age completions](results/classic_pace_home_archers_ages.csv) ·
[Repeat checks](results/classic_pace_home_archers_checks.csv)

`home` identifies the 24 new maps. `repeat` uses the six selected
starts. In the windows table, count events from the first different
command and read worker and army counts at the last common sample
in each window. A 300 label always selects the earlier endpoint,
including a defeat or the 140-minute repeat limit. `faster` gives
seconds saved until the age or the matched endpoint. `both` gives
seconds saved only if both completed. Other game timestamps use ms.
