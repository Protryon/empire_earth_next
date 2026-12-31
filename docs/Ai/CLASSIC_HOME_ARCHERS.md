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
