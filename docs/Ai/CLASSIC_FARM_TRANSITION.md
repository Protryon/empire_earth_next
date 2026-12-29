# From coastal fish to a funded farm economy

## Test plan

Compare the changed scripts at `4287653c03` with `d2b068eebd`.
Use seeds 52101–52124 for 24 Standard Prehistoric starts on Small
Continental with random civilizations, Medium difficulty, and equal
numbers of Low and High starts. For each map run the previous scripts
against themselves, then change one seat at a time. Use the
[same build and tracing](CLASSIC_WORKED_MINES.md#results-on-fresh-maps)
for all 72 games, no RNG offsets and no early stopping. Check
settings, opening and simulation agreement up to the changed order.
Report script errors and broken pairs explicitly.

The hypothesis is that the town can fund extra workers and replace a
standing army if it secures the first farms before the initial food
runs out. Search for accessible mines close to home before risking
citizens on uncovered distant jobs. Use the same personal playtest
for diagnosis only. Do not pool it with these games.

The primary measure of strength is margin at victory or minute 300.
Score wins +1, losses −1 and open games zero. Average both seats for
each map. Show mean, median, positive/tied/negative maps, the weakest
quarter, a two-sided sign test, a 95% bootstrap interval by map and
the range dropping one map. Also show 150 and 210 minutes. Keep
outliers and show whether a single omission changes the conclusion.

Compare the same seat at the same time against the mirror. At 60,
75 and 90 minutes track staffed farms, paying boats, deposited food
and iron, metal bonus, land workers, citizen combat deaths, Bronze
and army. Separate deliveries from increases in wood stock. At the
common endpoint retain both military exchange measures and net income
after stock changes. A durable improvement to farm staffing and food
can justify adoption with inconclusive game outcomes if military
readiness, other resources and safety hold up. Investigate losses of
working mines, delayed ages and any weaker tail before deciding.

## Candidate

* The opening dog looks for unknown land within 40 tiles of town
  through Stone. Skip the last eight attempted destinations so a
  blocked target cannot keep the dog at one mine for the whole age.
  Fall back to ordinary exploration when no suitable target is found.
* A crew of five or more working iron within that radius can ask for
  adjacent storage even beyond the town building claim. Standard
  spacing, buildability and danger checks still apply where required.
* Through Bronze, beyond 40 tiles, once a full crew is assigned to
  that metal require an active tower in range or two healthy troops
  within ten tiles for further assignments. Use this rule for mining
  capacity, hiring and dispatch. The first crew can still seek metal.
  Existing threat and travel checks apply to every crew.
* Stone can request up to twelve early fishing boats with sufficient
  known fish, at most four per nearby shoal and three per order.
  Ordinary fishing demand can grow past twelve.
* From Copper reserve wood for one manual farm or granary at a time
  until there are 32 finished plots. Give the funded order a first
  attempt and let a blocked reservation expire after 90 seconds.
  Preserve the University and age payments. Further farms still
  respond to demand. The target is a production baseline, with no
  compulsory empty plots and no ceiling on expansion.

The new opening rules use the existing land strategy. Expansionism
can build Town Centers directly. Ordinary settlements still use their
own garrison rules. The trial changes no grants.

## Selecting the policy

Use the [development results](results/classic_pace_farm_trials.csv)
to see which rules worked together. Reuse the same seat on each
development map (51401–51408 or 51401–51416). These are changes from
the previous policy in the same seat, averaged up to the indicated
minute. Deposits here exclude refunds. These pilots overlap and
influenced selection. Keep them out of confirmation.

| Trial | Change | Minute | Food | Iron | Land workers | Army | Citizens killed |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| sweep175 | Local survey out to 30 tiles | 90 | +1,959 | −215 | +7 | +12 | −6 |
| post183 | Protect distant crews alone | 90 | −115 | +47 | 0 | −3 | −1 |
| green184 | Earlier first granary alone | 90 | −741 | −6 | −7 | −6 | +4 |
| boat187 | Larger fishing fleet alone | 75 | +482 | +330 | +5 | +6 | −6 |
| plots188 | Protect wood for 32 plots alone | 90 | +431 | +11 | +10 | −4 | +8 |
| income190 | Survey, protection, fleet and farms | 90 | +4,534 | −357 | +31 | +6 | −10 |
| fields192 | As income190 without the extra boats | 90 | +4,197 | −257 | +27 | +12 | −6 |
| fifth191 | As income190 with a 40-tile survey | 90 | +4,747 | +63 | +39 | +12 | −14 |
| skip193 | Skip recently attempted survey destinations | 90 | +4,307 | +39 | +40 | +11 | −14 |
| ring194 | Expire the farm hold and try the funded order first | 90 | +4,087 | +81 | +34 | +10 | −12 |
| tools195 | Also prioritize early economic tools | 90 | +5,109 | −47 | +29 | +1 | −5 |
| reach196 | As ring194 with storage at the edge of town | 90 | +4,087 | +81 | +34 | +10 | −12 |

Food improved on 15 of 16 maps with the early tools. Keep that
idea for a separate comparison because it gave back most of the army
gain. One dog kept trying to reach the same unseen mine for 27 minutes.
Repeating a command to a blocked destination is a failure even if some
subsequent games happen to turn out well. Keep the recent destination
check. The storage exception makes it possible to serve a working mine
at the edge of the survey. It made no measurable difference at minute
90 on these 16 maps.

## Blue in the player's seat

Repeat the [Game 6 setup](CLASSIC_GAME_6_REMATCH.md#reproduce-the-comparison)
for 9,000 seconds with `--lobby 187=1800`, changing only restricted
Blue. Red and Yellow
both use `d2b068eebd`. Blue has the player's eight upgrades including
Expansionism, local vision and no free garrisons. Check the players,
upgrades, initial world, RNG, opponent scripts and checksums before
the first changed Blue order (explore to move at 30,738 ms). The
original player's game is a reference for scale. Its opponents and
subsequent history differ. Match seed, age, stocks, difficulty, size,
upgrades for each player and opening population limits. Each
opponent's first `cp stats` must show `cap=540 limit=600`.

| Blue at 90 minutes | Age | Land workers | Boats | Staffed plots | Food | Iron | Army |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Player | Bronze | 179 | 9 | 38 | 25,417 | 13,053 | 91 |
| Previous | Copper | 145 | 3 | 20 | 14,562 | 8,863 | 91 |
| Candidate | Dark | 204 | 12 | 58 | 25,193 | 11,730 | 86 |

[The full censuses](results/classic_pace_farm_player.csv) use the
same 30-second resource credits for all three games. They can
include refunds. Only the replays have paired deposit traces. All
12 candidate boats delivered in the preceding five minutes. Five
stores paid a bonus of at least 25% on iron in that interval.
The candidate had 63 completed plots at 12 granaries. Counting the
58 staffed plots avoids treating every building as eight farmers.

The extra runs at 400 in the table of censuses reflect an initial
lobby mismatch. At the runner's original total of 1,200 with three
players, the candidate stopped at 162 workers including boats in 360
population space, despite unfilled jobs. The job-based branch of
`P.wanted_citizens_now` returns at 45% before the legacy personality
adjustment can raise it. With 600 per player, that ceiling was 243.
The 1v1 games already used 600 per player. Nothing in the candidate
changes the percentage or the population limit.

By minute 150 the candidate had received 165,754 resources against
106,301 previously and the player's 177,428. After subtracting positive
stock growth separately for each resource, these become 140,341,
95,439 and 122,865. Replacing casualties counts as a use of resources.
The candidate lost 105 citizens to enemies, down from 201. Exclude
garrison removals at the off-map coordinates even when a previous
attacker is still recorded.
The player recorded just five worker losses of all causes, including
boats. The human log lacks comparable killer detail.

Two gaps deserve a separate experiment. From minutes 75 to 90 the
candidate averaged 29.67 iron workers and received 2,945 iron. The
player averaged 30 and received 3,990. That is about 6.6 versus 8.9
per miner per minute. The player bought Hardened Chisel at minute
74. The candidate had yet to order it at minute 90. Check research
timing, walking and interruptions before asking for more workers.
Also, after Bronze the distant crew rule expires. Of 105 citizen
deaths, 85 were on mining jobs. The effect of extending cover needs
its own comparison.

## Results

**Adopt the farm transition.** All 72 [games](results/classic_pace_farm_games.csv)
completed without script errors or setup drift. All 48 switched seats
passed the opening checks and diverged first on a move. Both starts
favored the change. There were 14 wins, seven losses and three open
on Low, and 13 wins, seven losses and four open on High.

| Game minutes | Wins | Losses | Open |
| ---: | ---: | ---: | ---: |
| 150 | 9 | 4 | 35 |
| 210 | 21 | 10 | 17 |
| 300 | 27 | 14 | 7 |

Mean paired map margin was +0.271 and median zero. Eight maps were
positive, 16 tied and none negative. The weakest six averaged zero.
The two-sided sign test on the eight non-ties gives p = 0.0078. The
map bootstrap interval was +0.125 to +0.438, with estimates +0.239
to +0.283 omitting one map. The eight positive maps account for the
entire lead. A tied map can still include a bad loss in one seat.

### What the extra food bought

All 48 pairs reached 90 minutes. The [town censuses](results/classic_pace_farm_towns.csv)
measure staffing, land workers and distinct paying boats in the last
five minutes. A missing field line means no plots on this build.
The [opening totals](results/classic_pace_farm_rollup.csv) use actual
deposits through the specified minute. The census credit counters
can include refunds and the census can fall a fraction of a second
later. Read each cell as previous → current.

| Measure | 60 minutes | 75 minutes | 90 minutes |
| --- | ---: | ---: | ---: |
| Paid boats | 12.3 → 13.6 | 13.2 → 13.8 | 12.6 → 12.7 |
| Staffed plots | 9.1 → 16.0 | 25.2 → 36.5 | 39.6 → 52.2 |
| Food delivered | 10,490 → 11,308 | 14,564 → 16,637 | 20,250 → 23,954 |
| Iron delivered | 3,544 → 3,559 | 5,379 → 5,378 | 7,303 → 7,402 |
| Gold delivered | 3,240 → 3,228 | 5,238 → 5,176 | 7,364 → 7,397 |
| Metal bonus alone | 1,235 → 1,198 | 2,011 → 1,965 | 2,836 → 2,829 |
| Land workers | 99.9 → 110.8 | 123.3 → 143.4 | 141.6 → 162.4 |
| Army | 31.4 → 27.4 | 41.3 → 46.0 | 47.8 → 61.2 |
| Citizens killed | 15.1 → 13.9 | 20.7 → 19.8 | 28.7 → 27.9 |
| Copper or later | 44 → 46 | 47 → 48 | 47 → 48 |
| Bronze or later | 2 → 2 | 30 → 34 | 42 → 46 |

At 90 minutes 43 towns had 32 or more staffed plots, up from 33.
At least ten boats had paid in 39 towns, up from 33. At least three
boosted stores had received iron in 37, down from 39. Farm staffing
rose in 39 seats, median +12.5. Food rose in 36, median +3,329.
Iron rose in 27, median +386.5. Its [budget](results/classic_pace_farm_bonus.csv)
shows 440 less in stock on average despite 99 more in deliveries.
Iron spending on soldiers rose by 287 and on advances by 231. Keep
[crew occupancy](results/classic_pace_farm_iron.csv) separate from
how much they brought back.

At the common endpoint of each [seat pair](results/classic_pace_farm_effects.csv)
the new policy averaged 107.5 military units versus 75.1. Enemy
kills of citizens fell from 129.6 to 113.2 (median change −4).
Iron deliveries rose 7.4% and food rose 16.7%. Stock growth accounted
for 137,430 of the additional 178,918 wood across the pairs. Counting
all resources less stock growth still gave 5,644,756 versus 5,338,528.

| Advantage over the enemy at the shared endpoint | Previous mean | Current mean | Median paired change |
| --- | ---: | ---: | ---: |
| Raw military exchange at list price | −1,459 | +1,457 | +295 |
| Exchange adjusted for relative income | −1,457 | +6,224 | +4,775 |
| Same adjustment after removing stock growth | −972 | +3,966 | +4,643 |
| Deliveries less stock growth, net of opponent | −322 | +12,222 | +13,810 |

### What still fails

The [15-minute intervals](results/classic_pace_farm_phases.csv)
show 3.8 more military losses per seat in minutes 45–60 and 5.4 fewer
in 60–75. Investigate that early exposure. Two mirror wins became
losses and one open game became a loss. Eight seats had no workers
left at the shared endpoint, up from seven.

* 52116 seat one had 16 troops at 60 instead of 60. By the common
  endpoint it had lost 718 citizens to enemies. Of those, 266 were
  on wood and 171 on farms. Only one death was beyond 40 tiles.
* 52118 seat two had 20 troops at 60 instead of 59. It staffed more
  farms but received 2,091 less iron by 90 and lost 101 citizens
  by the shared endpoint, up from 24.
* 52123 seat one still had 73 troops at 90, then seven at 120.
  All 235 citizen combat deaths through the shared endpoint were
  within 40 tiles. Those included 96 woodcutters and 40 farmers.

Distant mine protection alone cannot fix these collapses. Test
military response and the 45–60 minute tradeoff on separate maps.
To reproduce the censuses use the [town reporting instructions](CLASSIC_PACE_PANEL.md#reproducing-the-town-counts).
The two scripts for the panel are the revisions in the test plan.
