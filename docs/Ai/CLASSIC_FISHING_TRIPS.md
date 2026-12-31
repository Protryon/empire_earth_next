# Fishing trips under coastal pressure

Yellow won [game eight](CLASSIC_GAME_8.md) with a strong fishing
economy despite a costly loop. Ten boat IDs received **901 accepted
gather orders for one school** by 112:30. One received 246. Six sank
under Red's fire in the final few minutes. The human log records the
orders and deaths. It has no record of food delivered by individual
boats.

## How a boat loses a trip

Recreate the game-eight lobby with Classic in Blue's seat. Keep the
other scripts at `e01b328c62`. Enable the deposit trace. Checking
the schools and the boat's current task without changing orders
reproduced 9,491 state checksums, 18,990 commands and 810 samples
through minute 135.

* In the replay, four Yellow boats took 414 orders to school 431,
  returned zero food and were sunk by Red. Two others got 95 orders
  each and delivered 260 and 300. Orders alone cannot show which
  workers have stopped.
* Boat 50332317 kept going idle near (57,36). The school at (59,54)
  still had 234 food. It ranked well from the dock at (34,54).
  A second school at (60,40) was much closer to the boat.
* A moving boat can have an active gathering job even when its unit
  record shows movement without a target. On another map, 59319 P1,
  boat 16778366 took 80 orders alternating between 76 and 70 from
  90:02 to 103:33. It kept sailing between the two. Its lifetime
  food receipts stayed at 140 throughout.

## Keep a productive approach

`b20b17f295` changes two choices in the standard Classic opening.

1. Remember an accepted boat assignment for the next employment
   scan. If the boat is idle, the same school wins again and the
   amount there is unchanged, try a strictly closer eligible school
   with room. Measure from the boat. Keep the original option when
   no closer one exists.
2. When a boat reports movement, check its actual gather assignment.
   Keep the job only while the boat is closing on that school and
   the school remains stocked, safe and in the same sea. The existing
   job counts toward capacity. No extra reservation or command is
   needed. Recheck distance on every scan.

`fishing.retry` records the alternative offered. Check the command
result to see whether it took effect. `fishing.keep` records the
start of an uninterrupted approach. Boat launch, danger and ordinary
work can still interrupt the sequence.

## Replay with only Yellow changed

Idle diversion alone first changed an order at 56:35. With both
changes the first 462 commands matched. At 19:06 boat 50331744
continued toward 431 instead of taking a new order to 410.
That early change left over 90 minutes for the games to diverge.

| Yellow through 112:30 | Original | Divert idle | Also keep approach |
| --- | ---: | ---: | ---: |
| Orders to school 431 | 919 | 67 | 1 |
| Orders to fishing schools | 992 | 264 | 473 |
| Food deliveries by boat | 326 | 375 | 409 |
| Fishing food credited | 6,520 | 7,500 | 8,122 |
| Metal credited | 35,301 | 35,747 | 37,214 |
| All deposits less ending stock | 102,848 | 95,902 | 99,385 |
| Army | 103 | 55 | 102 |

By 134:30 the combined version had delivered 9,342 fishing food
against 7,580 and fielded 106 troops against 104. It lost 34 citizens
to enemy fire against 22. Enemy military losses less Yellow's rose
from 12,655 to 32,405 at base prices. The single replay establishes
what happened on this start. The opponent and the order of later
events both differ from the human game.

[Human orders](results/classic_pace_fishing_player.csv) ·
[One stalled boat](results/classic_pace_fishing_site.csv) ·
[Replay over time](results/classic_pace_fishing_lobby.csv) ·
[Boat receipts at 112:30](results/classic_pace_fishing_boats.csv) ·
[Yellow's accounts](results/classic_pace_fishing_ledger.csv)

In the accounts, stocks, totals, army and population are snapshots.
Casualties, accepted training and raid totals cover the interval
since the preceding row for the same policy.

## Eight selected starts on seven maps

Use PGO from Prehistoric with the other seat on `973d991d80`.
Compare `d07deaa3c7`, the idle diversion alone and both changes
applied to the same base. The combined patch has the same Git patch
ID as the gameplay change above. This isolates the fishing decision
from the other defaults that shipped meanwhile. Select four starts
with many orders to a single school, two with heavy boat losses
and two with little order traffic. Keep both seats on 59310. Use
the last common sample before 105 minutes, at 104:30 in all eight.

| Total | Original | Divert idle | Also keep approach |
| --- | ---: | ---: | ---: |
| Accepted fishing orders | 3,036 | 2,456 | 1,144 |
| Switches within 15 seconds | 744 | 554 | 129 |
| Rapid returns to the first of two schools | 326 | 182 | 28 |
| Fishing food credited | 47,439 | 48,439 | 50,964 |
| Boats killed by the opponent | 81 | 83 | 61 |
| Metal credited | 165,446 | 166,838 | 174,690 |
| Deposits less stock growth | 531,124 | 534,421 | 535,389 |
| Land citizens lost to combat | 303 | 230 | 183 |
| Army | 474 | 458 | 446 |
| Military exchange at base prices | +2,730 | −10,255 | −4,565 |

Per start, the combined change raised fishing food in five of
eight. The mean gain was 441 food and the median 415. On the first
boat whose approach was preserved in each game, the following ten
minutes produced 420 food against 460 with idle diversion alone.
It took nine orders against 24. The direct effect is fewer reversals.
The overall food gain depends on the rest of the fleet.

The median spending change was +2,855, the mean +533. The median
army change was +8.5, the mean −3.5. On 59303 P1 the army fell
from 116 to 40. On 59316 P2 the exchange deteriorated by 6,800.
Across all eight, five exchanges got worse and losses of military
capital increased in seven. Keep checking this cost.

For order counts, identify a fishing boat by delivery, loss or
a boat trace. Also include units ordered to a school identified
by a confirmed boat, excluding known land workers. As a cross-check,
[the trip reader](../../tools/classic_ai/pilots/recovery/fishing_trips.py)
requires direct evidence for each boat. It counted 3,016, 2,425 and
1,144 orders, respectively, and 326, 177 and 28 rapid returns. Both
methods agree on food and all deaths. A return is an overlapping
A–B–A series of accepted gathers with each gap at most 15 seconds.
A receipt between orders can make a switch legitimate. Only the
observer trace shows where the boat sailed.

[Selected games](results/classic_pace_fishing_selected.csv) ·
[Confirmed boats](results/classic_pace_fishing_receipts.csv) ·
[First preserved trips](results/classic_pace_fishing_first.csv) ·
[Long runs](results/classic_pace_fishing_runs.csv)

## Fresh comparison

Use the combined default on the evidence that the controller was
reversing active orders and issuing long strings of fruitless ones.
Test its broader effect on 59801–59824. Freeze `b20b17f295` against
`a6af792a9a`. Run a reference mirror and a substitution in each seat
on every map, with a 300-minute limit. Keep every map including
those with no boats. Compare at common times and report means and
medians over maps. Track first interventions, reversals, fish
credited, sunk boats, deposits, spending, civilians, army, military
exchange at base prices and relative to production, and outcomes.
Check the two difficult starts above separately from this panel.

## Results across all 24 maps

All 72 games were valid. The version with both fixes won
**22 games, lost 15 and had 11 open** at minute 300. Six maps
favored it across seats, two favored the old version and 16
were level. The two-sided sign test gives 0.289. The strongest
evidence for keeping it is how often the repeated orders disappeared.

| Through the common end in each of 48 pairs | Previous | Current | Mean change | Median change |
| --- | ---: | ---: | ---: | ---: |
| Accepted gathers | 21,002 | 11,607 | −195.7 | −110 |
| Rapid repeats to the same school | 10,510 | 2,191 | −173.3 | −84.3 |
| Rapid changes of school | 3,107 | 740 | −49.3 | −27 |
| Rapid A–B–A returns | 1,581 | 243 | −27.9 | −12.3 |
| Boats with ten or more consecutive orders to a school | 141 | 15 | −2.6 | −1.5 |
| Boats sunk by enemies | 718 | 751 | +0.7 | 0 |
| Loads delivered | 22,764 | 24,127 | +28.4 | +29.8 |
| Fishing food | 454,300 | 481,549 | +568 | +624 |

Before and after are totals. Changes average both seats on
each map first. Use the [trip reader](../../tools/classic_ai/pilots/recovery/fishing_trips.py)
and the same 15-second limits as above. An accepted order,
a delivery, a death or a fishing diagnostic can appear before
we learn a unit's class. Use the full history up to the common
end for boats identified by a delivery, loss or diagnostic.
The diagnostic can identify additional boats only on the new side.
Compare absolute receipts and deaths. Order reversals measure
changes of orders and do not prove that a boat sailed in both
directions. Switches fell on all 24 maps and A–B–A returns on 22.
Fishing receipts rose on 18. Twelve maps lost more boats and
twelve lost fewer.

### The first intervention

All 48 first order differences involved an old gather command.
They happened between minutes 19.8 and 69.4, median 34.5. Track
that same boat from that moment in each game. Of 40 preserved
approaches, 29 avoided a repeat and 11 avoided an immediate
switch. The eight other cases sent an idle boat to another school.
The first ten minutes show the limits of the effect.

| Original boat over ten minutes | Cases | Gathers | Fishing food | Deaths |
| --- | ---: | ---: | ---: | ---: |
| Suppress a repeat | 29 | 95 → 36 | 1,840 → 1,760 | 4 → 4 |
| Continue to the original school | 11 | 20 → 22 | 660 → 560 | 3 → 3 |
| Divert an idle boat | 8 | 32 → 23 | 660 → 680 | 0 → 0 |

In each version 42 of the 48 boats made at least one delivery in
those ten minutes. The first boats combined lost eight loads.
The whole fleet gained 55 loads in that period, with 59 boats
sunk before and 46 after. The fleet table includes the common
history up to the first change. Its paired differences subtract
that common prefix. Over the full game there is no convincing
reduction in boat deaths. Fleet protection remains a separate issue.

[First boats](results/classic_pace_creel_boats.csv) ·
[Fleets](results/classic_pace_creel_fleet.csv) ·
[Paired changes](results/classic_pace_creel_paired.csv) ·
[Map distributions](results/classic_pace_creel_metrics.csv)

### Whole game at matched times

Use the same [matched comparisons](CLASSIC_RELEASE_CLAIMS.md#all-maps-at-matched-times)
as the release. Positive and negative refer to the numerical
direction of the change, including deaths.

| Current less previous | Mean | Median | Positive / negative maps |
| --- | ---: | ---: | ---: |
| Land workers | +16.3 | +34.8 | 17 / 7 |
| Land workers killed in combat | −40.2 | −48.5 | 7 / 17 |
| Army size | +10.7 | +10.5 | 13 / 11 |
| Gold and iron | +2,836 | +2,328 | 18 / 6 |
| Deposits excluding wood | +7,318 | +5,399 | 18 / 6 |
| Total deposits | +10,462 | +7,600 | 17 / 7 |
| Stored wood | +1,547 | +1,334 | 12 / 12 |
| Deposits less positive stock growth | +3,317 | +3,355 | 16 / 8 |
| Raw military exchange | +4,624 | +2,185 | 18 / 6 |
| Exchange adjusted for receipts less stock | +7,744 | +3,756 | 17 / 7 |

The direct increase in fishing was much smaller than the wider
economic differences. Several later systems changed course with
the first few commands. Use these matches as a check on playing
strength. They cannot tell us how much of the additional army
came from fish.

[Games](results/classic_pace_creel_games.csv) ·
[Outcomes](results/classic_pace_creel_outcomes.csv) ·
[Common times](results/classic_pace_creel_effects.csv) ·
[Map results](results/classic_pace_creel_summary.csv)
