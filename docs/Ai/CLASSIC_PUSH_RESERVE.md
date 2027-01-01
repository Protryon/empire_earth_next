# A guard for the next attack

A [raid got home](CLASSIC_RAID_WITHDRAWAL.md) with 34 survivors.
Fewer than 30 seconds later, the town sent 30 of those survivors
back out. This tests the size of that second attack.

## Scope

[Strategy](../../data/ai/classic_lua/strategy.lua) in `2037077d4b`
leaves twelve armed defenders within twenty tiles of the town,
each with at least half health, when **both** of these tests pass.

* The original push has no siege, no raid is active, and it needs
  the fast replacement allowance to attack a position with towers.
  It has less than twice the estimated resistance.
* The smaller force still meets the minimum size. Strategy prices
  its actual roster again. It has to clear the new power margin
  using its own replacement time, production buildings and share
  trainable. All twelve soldiers left behind must qualify.

This leaves the usual order intact when a force has guns, loses
its advantage by splitting or cannot provide a healthy guard.
The twelve remain in the ordinary pool. They can receive orders
immediately. There is no cooldown or additional training request.

## Comparison set on 1 January 2027

Compare `2037077d4b` with `cdfd58fd7c`. Use the same PGO engine,
Prehistoric starts, Low and High in pairs, random civilizations
and Classic permissions. On maps 64401–64424 play a mirror of the
previous version and then change each seat independently.

For the first changed push check orders, selected size and
replacement margin. Count army and citizen deaths, enemy worker
kills, survivors and military exchange at ten and twenty minutes.
Also inspect raids or pushes that reuse the soldiers sooner. Count
no change in incidence. For the whole policy compare wins, losses,
open games, worker and army strength, resources used, raw and
economy-adjusted exchange across all maps. Pair seats per map
before computing the mean, median and sensitivity to dropping a
single map. Keep the historical incident and variations of its
random stream separate.

## The return trip on 62419 P1

Replay the [step campaign](CLASSIC_RAID_WITHDRAWAL.md) policy
`6c4e5e7d48` in the first seat against its original opponent.
Apply the same withdrawal in both arms. The clean reserve port
is `95132eb1d4`. The withdrawal began at 5,068,898 ms. The
next push left at 5,126,354 ms. All comparisons below start at
the **push**, 57.456 seconds after the withdrawal.

There were 39 candidates. The original push sent 32, leaving
seven. The smaller push sent 27 and kept twelve. Power fell from
151,965 to 130,657 against 15,635 in troops and 81,024 in
buildings. The new force had 135% of that resistance. Four
production buildings could replace all 27 in an estimated 180
seconds. Both rosters cleared the 125% requirement.

On the original stream the large force got 18 soldiers back.
A raid of 16 followed two seconds later. Two more raids went
out within seven minutes of the push. With the smaller departure,
a home alarm recalled another column. The push got 22 back and
the next raid went out almost twelve minutes after departure.
The order of subsequent fights changed too.

### How much depended on the next roll?

Play the same comparison with zero through six extra calls to
`ai.random(0, 65535)` in the tested player's strategy step, once,
on the first step after 5,126,354 ms. Both sides of every pair
matched 6,013 simulation checks and 6,609 command and sample
records before the push. All six padded pairs drew the same
values in both arms at 5,127,380 ms. They also matched the
corresponding unpadded policy up to that intervention.

These are seven versions of **one battle**. Include the whole
town in each, including later orders and losses. Totals across
the seven pairs illustrate the timing.

| Minutes after the push | Military deaths | Worker combat deaths | Soldiers present | Land workers | Military exchange |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 2 | 98 → 29 | 0 → 21 | 462 → 462 | 1,225 → 1,204 | −3,605 → +310 |
| 5 | 334 → 119 | 0 → 52 | 217 → 399 | 1,217 → 1,174 | −16,875 → +6,950 |
| 10 | 422 → 196 | 11 → 74 | 235 → 358 | 1,193 → 1,149 | −19,145 → +10,765 |
| 20 | 983 → 633 | 388 → 225 | 102 → 275 | 821 → 996 | −42,515 → −2,555 |

At five minutes worker deaths rose in every pair. Of those 52
deaths, 42 workers had been farming, nine mining gold and one
mining iron. The game recorded 46 moving and six idle. Fifty
died at least 20 tiles out. The same three tiles around (51,59)
accounted for 21 deaths. A force kept near the town is a long
way from those workers. This is a reason to examine the outer
farms and the timing of help.

At twenty minutes the mean and median changes per pair were
+25 and +30 soldiers, +25 and +30 workers, −50 and −63 military
deaths, −23 and −30 citizen deaths, +5,709 and +4,955 military
exchange. Exchange adjusted for resources used improved by
10,406 on average and 10,329 at the median. The military
exchange improved in all seven pairs. Worker deaths fell in
five, tied in one and rose in one. The town still had a
negative military exchange in aggregate.

The five additional defenders survived the first two minutes
in all seven variations. By twenty minutes 34 of those 35
soldier observations ended in death. The larger saving was
among the 27 who marched in both arms, with 189 → 153 deaths.
The reserve changed how the town fought the following battles.
It did not keep those five out of combat indefinitely.

### Other attacks against towers

Across 167 historical seats, 68 pushes without siege had less
than twice the estimated resistance and used a reduced power
margin. Those rosters killed 832 workers and had a cumulative
+3,695 military exchange. The evidence supports retaining this
attack option.

For replays, select departures through minute 108 with 26–47
soldiers where subtracting five average soldiers would still
clear the old margin. This selects 15 orders in 14 seats. The
game uses the actual roster and remaining defenders. In the
first exploratory version, splitting when only one of twelve
was ready at home cost 73 enemy worker kills in twenty minutes on 62424 P1. The
healthy guard requirement leaves its original orders intact.

Twelve of fourteen replays kept all the same commands and
samples through the common endpoint. On 62426 P2 the other
six defenders reduced the order from 26 to 20. On 62208 P2
the other two reduced it from 42 to 40. Both towns had just
recovered a raid without losing a soldier in it.

Repeat those two fights with zero through three extra draws
on the first strategy step after each changed order. Check
each pair up to the order and against the unpadded policy up
to the draw. Keep them separate from 62419.

| Twenty minutes across four plays per map | 62426 P2 | 62208 P2 |
| --- | ---: | ---: |
| Military deaths | 149 → 106 | 237 → 183 |
| Own workers killed | 6 → 9 | 28 → 19 |
| Enemy workers killed | 218 → 147 | 99 → 74 |
| Land workers | 647 → 670 | 827 → 822 |
| Army | 261 → 306 | 266 → 344 |
| Resources used | 68,225 → 74,606 | 102,280 → 105,312 |
| Military exchange | +2,315 → +6,395 | +1,150 → +2,115 |
| Exchange adjusted for spending | +7,262 → +10,650 | +8,559 → +5,619 |

**The opportunity cost is real.** Both towns had more soldiers
at twenty minutes. Both killed fewer workers. On 62426 raw
exchange rose by 1,020 on average and 935 at the median. On
62208 it rose by 241 on average and fell by 358 at the median.
Compared with the opponent, the latter town fell another nine
workers behind on average despite gaining 20.5 soldiers. Its
relative spending fell by 2,364 on average.

Use the guard by default for this narrow class of orders.
The smaller army still had the required advantage and preserved
more troops at twenty minutes in all three fights in aggregate.
This is a tactical judgment with a real cost to pressure. Keep
the independent comparison open. One replay on 62426 killed
37 fewer workers at twenty minutes and 38 more at the common
endpoint. A single final result would miss that change in timing.

### Reading the records

The pilot controls on 62419 also match a separate replay
with the released withdrawal logic on all seven streams. The
release replay of the smaller force matches the original pilot
on the unpadded stream. Durations in the tables are measured
from the first changed order. In the CSV files, 300 selects
the earlier of the two finishes or test limits. Military
exchange subtracts the value of own military losses from
enemy losses. The adjusted measure uses resources spent on
each side. Worker casualties remain separate.

[First differences on 62419](results/classic_pace_reserve_push_comparison.csv) ·
[Pilot and release checks](results/classic_pace_reserve_push_replay.csv) ·
[Random draw checks](results/classic_pace_reserve_push_draws.csv) ·
[Rosters and margins](results/classic_pace_reserve_push_strength.csv) ·
[Soldier IDs](results/classic_pace_reserve_push_rosters.csv) ·
[Soldier outcomes](results/classic_pace_reserve_push_tracking.csv) ·
[Opening worker losses](results/classic_pace_reserve_push_early_losses.csv) ·
[Town windows](results/classic_pace_reserve_push_town.csv) ·
[Earlier pushes](results/classic_pace_reserve_push_archive.csv) ·
[Fourteen replays](results/classic_pace_reserve_push_selected.csv) ·
[Additional cases](results/classic_pace_reserve_push_more_checks.csv) ·
[Random draw checks for the other battles](results/classic_pace_reserve_push_more_draws.csv) ·
[Orders in both battles](results/classic_pace_reserve_push_more_orders.csv) ·
[Soldier IDs for the two pushes](results/classic_pace_reserve_push_more_members.csv) ·
[Soldier outcomes for the two pushes](results/classic_pace_reserve_push_more_soldiers.csv) ·
[Town windows in both battles](results/classic_pace_reserve_push_more_town.csv)
