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
danger. The [scouting follow-up](CLASSIC_SCOUT_LOSSES.md) compares
six ways to prevent those losses after opening the route.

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

## All 40 maps

The [full scores](results/classic_town_full.csv) compare the combined
changes with `clockfull` on the same 40 starts as the Copper study.
Each side finished with 11 wins, three losses and 26 time limits.
No outcome changed. The same two wins finished sooner as in the
six-map wall test. A time limit leaves the result unresolved.

| Change per map at the last common sample | Mean | Median |
|---|---:|---:|
| Our deposits | +1,783 | 0 |
| Opponent deposits | −385 | 0 |
| Net resource lead after losses | +2,255 | 0 |
| Military exchange, raw / income-adjusted | −109 / +207 | 0 / 0 |
| Land citizens killed, ours / theirs | +2.78 / +5.13 | 0 / 0 |
| Living workers / soldiers | +2.20 / +3.43 | 0 / 0 |

Net resources improved on five maps, fell on two and stayed level
on 33. Of the total gain of 90,212, map 2953 contributed 66,642.
Omitting it leaves a mean of +604 and two fewer citizen deaths in
total. This is a repair to an occasional but serious failure.
It has little effect on most towns.

[Orders at the matched cutoffs](results/classic_town_full_traffic.csv)
show six short walls falling to zero, gate placement failures
falling from ten to one, and accepted gates increasing from one to
two. Settlement orders fell from 2,852 to 2,019, with 4,434 → 3,134
worker selections including repeats. On 2958 there were still 557
orders. The failed gate on 2964 was unchanged.

The [order audit](results/classic_town_full_exploration.csv) checks
each of the 3,115 land citizen deaths in combat against the new
player's score. It found an accepted order before contact in 3,107
cases. Exploration was the last such order for 163, including 121
on 2953 and 13 on 2948. Towers killed 86 of those 163. Counting the
last command before death instead gives 194 explorers, since workers
can get new orders during a fight. The command before contact is the
better evidence about how they came under fire.

## From before dispatch to the latest town changes

The [48-map follow-up](CLASSIC_FRESH_STRATEGY.md) keeps these 32
pairs, adds 16 fresh starts and extends the unfinished fresh games.

Use the [direct comparison](results/classic_town_since_dispatch.csv)
with Classic at `a45d2e32fc` for the cumulative result. It covers
32 maps, 2932–2963. The earlier AI played both seats in the baseline.
The new AI took one seat against that same opponent. This includes
all the policy changes together with the new architecture.
Do not add the gains from successive studies. The paired cutoff
depends on when the first game in each pair ended.

| Change per map | Mean | Median | Maps higher |
|---|---:|---:|---:|
| Net resource lead | +10,513 | +1,679 | 16 |
| Our deposits | +4,792 | +398 | 16 |
| Opponent deposits | +1,303 | +5,571 | 18 |
| Military exchange at list price | +3,853 | +3,490 | 22 |
| Exchange adjusted for both incomes | +3,878 | +2,164 | 19 |
| Our citizen combat deaths | −42.2 | −12 | 12 |
| Our building losses | −19.6 | −10 | 13 |
| Enemy building losses | +20.0 | +6.5 | 21 |
| Surviving workers | +8.2 | −7.5 | 12 |
| Surviving soldiers | +17.2 | +14.5 | 20 |

The record went from 6 wins, 4 losses and 22 time limits to 7 wins,
2 losses and 23 limits. The first 16 maps gained 5,301 net resources
on average with a median of −116. The next 16 gained 15,726 with a
median of +16,208. Across all 32, excluding the largest gain leaves
a mean of +6,220. Half of the maps lost ground. These maps helped
diagnose the problems and choose the fixes.

### When the worker gap opens

The [opening samples](results/classic_town_opening.csv) include all
32 pairs throughout. Each cell shows the mean and median of paired
changes. Income here is the game counter for resources gathered.
The exchange and net resource tables above use deposits.

| Minute | Gathered | Workers | Soldiers | Enemy soldiers |
|---|---:|---:|---:|---:|
| 30 | +76 / +100 | +0.8 / +1 | +0.9 / +0.5 | +0.5 / +0.5 |
| 45 | −15 / −185 | −2.2 / −3.5 | +2.0 / +2.5 | −3.8 / −4.5 |
| 60 | +550 / +812 | +4.1 / +0.5 | +4.6 / +2 | −0.6 / +2.5 |
| 80 | +2,378 / +2,421 | +5.6 / +6 | +5.5 / +6 | −2.2 / −5.5 |

By minute 80 all 32 new towns and 31 old ones reached Copper.
25 new towns and 24 old ones reached Bronze. The late deficit in the
median worker count appears after this recovery. A change to the
opening alone would miss it.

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

For the 40-map order audit, run
[worker_exploration.py](../../tools/classic_ai/pilots/recovery/worker_exploration.py)
with the same three arguments as the traffic report. Keep the
`gateactual` rows. This restricts even the last few seconds of a
finished game to the common scoring timestamp. A death after that
timestamp cannot appear in the totals. For the opening, read
`economy.csv` for each seed, pairing the rows at 1,800, 2,700,
3,600 and 4,800 seconds. Select `local` on even seeds and
`opponent` on odd ones. Require equal game milliseconds.
