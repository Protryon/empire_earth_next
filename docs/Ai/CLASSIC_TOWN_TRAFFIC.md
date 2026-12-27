# Keeping the route out of town open

A two-tile wall on map 2953 cost Classic access to its own workplaces.
Classic ordered it across (64,32)–(65,32) at 3,905,148 ms and tried both
tiles for a gate at 3,936,815 ms. Both attempts returned `cannot_place`.
Idle citizens climbed from zero at minute 66 to 28 at minute 80.
At minute 120 the economy listed 30 iron miners. Ten had iron orders,
19 were idle and one was building. The roster alone hid the problem.

A gate needs five consecutive level wall pieces. The planner checked
this on its first choice. A fallback could ignore both the length and
slope tests. [Purchasing](../../data/ai/classic_lua/purchasing.lua)
now checks the survey's level flag and tile count on every candidate,
including cached alternatives, before buying a wall or committing workers.
That reserves space for a gate. The wall still needs to finish and the
pieces must survive for gate placement to succeed.

## The crossing on 2953

When only the minimum length was enforced, no wall went up across the
crossing. The [economy and losses](results/classic_town_crossing.csv)
and [worker traffic](results/classic_town_crossing_traffic.csv) cover
the same 180 minutes in both games. Both ran to the limit. The full
gate rule and the combined changes below reproduced all 12,650 checks
of the length-only run on this map.

| Measure | Previous | Crossing kept open |
|---|---:|---:|
| Average idle citizens, minutes 80–160 | 41.0 | 0.2 |
| Average gold / iron orders, same window | 16.7 / 11.1 | 23.7 / 18.0 |
| Income credited by the game | 114,362 | 167,430 |
| Recorded deposits | 114,362 | 167,330 |
| Garrison commands / workers selected, including repeats | 768 / 1,233 | 22 / 22 |
| Epoch index / surviving soldiers | 5 / 108 | 7 / 198 |
| Enemy epoch index / surviving soldiers | 6 / 73 | 4 / 22 |
| Raw military exchange | +3,940 | +7,025 |
| Exchange adjusted for deposits | +2,470 | +17,699 |
| Buildings lost / raids sent | 43 / 32 | 13 / 18 |
| Our / enemy land citizens killed in combat | 31 / 84 | 144 / 218 |

The extra deaths deserve separate attention. The last accepted order
for 119 of the 144 citizens killed was `explore`. Enemy towers killed
72 of those 119. The existing fallback can send idle workers without a
job into enemy territory. Closing the route also kept them away from
danger. That makes the effect of the two changes worth measuring separately.

## Six short walls

Of 40 maps from the [Copper study](CLASSIC_COPPER_TIMING.md), six
had an accepted wall order shorter than five tiles. The gate rule alone
was tested on those six. These are failure cases selected after watching
the controls. They measure the response to this problem and cannot
estimate a general win rate.

[Game scores](results/classic_town_gate_check.csv) and
[order counts](results/classic_town_gate_traffic.csv) compare the
same seat and scoring time within each pair. There were two wins
and four time limits on both sides. Wins on 2965 and 2967 came 3.0
and 12.8 minutes earlier. Short walls fell from six to zero. Failed
gate orders fell from nine to zero. One gate was completed.

| Trial minus previous | Mean | Median |
|---|---:|---:|
| Deposits | +11,850 | +1,567 |
| Net resource advantage from deposits and losses | +15,576 | +8,011 |
| Raw military exchange | −64 | +293 |
| Exchange adjusted for deposits | +2,101 | +264 |
| Land citizens killed | +18.5 | −0.5 |
| Enemy land citizens killed | +33.2 | +40.5 |
| Workers / soldiers alive | +14.3 / +33.0 | +11 / +1.5 |

Five pairs improved on net resources and the sixth was flat.
Excluding 2953 leaves a mean improvement of 5,362. In contrast,
2953 accounts for all of the increase in our citizen deaths.

## Counting arrivals

A citizen on the way to a settlement reserves a seat. Previously the
[retry timer](CLASSIC_UPGRADE_TRIPS.md) could interpret that reservation
or a lost order as a change in occupancy. The timer now uses physical
vacancies. The number sent still subtracts those on the way.

On [six games with repeated trips](results/classic_town_arrivals.csv),
the [traffic counts](results/classic_town_arrivals_traffic.csv) show
2,163 → 1,343 orders and 3,840 → 2,682 worker selections. Three
games were unchanged. Net advantage fell by 3,413, 1,335 and 2,189
in the other three. The same five games timed out and the same game
was lost. The fix restores the intended timeout. It cannot clear a
blocked entrance. On 2953 the first pause came at minute 104 instead
of 116, but 242 orders remained. With both corrections the
[combined comparison](results/classic_town_combined.csv) and
[its traffic](results/classic_town_combined_traffic.csv) show just
22 orders on 2953. The other five games matched the timing-only runs.

## Reproducing the comparison

Use the frozen PGO simulator, seat allocation, opponent, 10,800-second
limit and deposit and spending traces from the Copper study. Map 2973
also starts with low resources in seat two. Score through the last common
sample using `tools/classic_ai/dispatch_panel.py --report-only`. Pass the
runs directory, panel CSV and a new output filename to
[town_traffic.py](../../tools/classic_ai/pilots/recovery/town_traffic.py).
It counts accepted commands, with multiple workers in one selection
counted separately. It takes half-minute snapshots in the specified
intervals, includes idle counts of zero and leaves incomplete intervals blank.
For the 80–160 case above, average the 160 samples from minute 80 inclusive
to 160 exclusive. Total income includes credited sources beyond deposits.

| Label | Classic policy |
|---|---|
| `clockfull` | Copper schedule at `2522330964` |
| `vacancies` | Settlement fix at `abfc6338ce` |
| `gatefloor` | Baseline with mine totals and the five-tile minimum |
| `gatelevel` | Live totals and gate check, without the settlement change |
| `gateactual` | Both changes at `7a4ffa8308` |

For the [supply report](CLASSIC_SUPPLY.md), two 160-minute replays
on 2953 and 2958 matched all 22,492 simulation checks. From minute
66:40 all 728 gold and iron totals matched fresh engine counts.
A check with the planner's cached counts was off by one miner after a
stop order. The report samples live orders after dispatch, without
changing how the planner makes assignments.
