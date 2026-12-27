# Defending a mine and keeping its crew at work

The main loss is at an established job. In the earlier runs, 575 of
727 miners killed by the opponent had been on their last order for
over two minutes. Reinforcements matter too. A third of the new
orders to a recently raided site ended in a switch before the
worker delivered any of that metal.

## How the losses were counted

Use [mine_casualties.py](../../tools/classic_ai/pilots/recovery/mine_casualties.py)
on the fixed-opponent matches with `guardbronze` (025a419b87) in
seat one on even seeds and two on odd seeds. The
[deaths](results/classic_mine_casualties.csv) and
[follow-up orders](results/classic_mine_reorders.csv) cover 64 starts.
The first and last 16 ran up to three hours. The middle 32 ran up to
80 minutes. These are counts of events over unequal exposures, so
they cannot estimate a death rate per minute of work.

```sh
python3 -B tools/classic_ai/pilots/recovery/mine_casualties.py \
    runs losses.csv guardbronze {3592..3639} {3648..3663} --returns orders.csv
```

The simulator records the worker's job on the first hit of a series
and the action at death separately. A gap of over 30 seconds between
hits starts a new series. Match the first job to the last accepted
solo gather **before** that hit. Taking the last order before death
incorrectly blamed six trees and a food site in seven replays. The
corrected attribution matched all 171 site types against the ledger
in those games. The game can still retarget a unit on its own. A
delivery is credit to that worker for the right mineral during the
order, and may include cargo already in hand.

| Distance at death | Killed | Army below six | No soldier within ten tiles | No soldier nearby despite army of six or more |
| --- | ---: | ---: | ---: | ---: |
| At most 16 | 279 | 143 | 97 | 13 |
| 17–25 | 199 | 34 | 105 | 73 |
| Over 25 | 249 | 5 | 188 | 185 |

Distances use the rounded-down town distance in the trace. Nearby
soldiers are counted at death regardless of assignment. Army size
comes from the preceding sample. In Stone, 99 of 166 fatalities
occurred with fewer than six troops anywhere. For distant outposts
the striking problem is location. Only five losses occurred with
such a small army. Towers are recorded separately.

## What was the replacement worth?

Follow each accepted solo gather on that site within ten minutes of
the most recent loss. Stop at a different gather order, death or ten
minutes. Of 1,489 records, 27 repeated the same assignment and 61
ended before the observation was complete. One had both flags.

* Of 1,402 fresh orders with a known outcome, 762 delivered at
  least once. Median wait for that first delivery was 187 seconds.
  Of 271 sent in the first minute after the loss, 170 paid. This
  argues against closing every attacked mine on a fixed timer.
* Opponents killed 253 replacements, 143 before their first
  delivery. Separately, 73 of the original 727 victims had been
  assigned within ten minutes of a previous loss and died within
  two minutes of the order. None had delivered that metal.
* 645 orders ended in a different gather order. In 492 switches
  involving 421 worker and game combinations there was no prior
  delivery of that metal.

The [assignment trace](results/classic_mine_transfers.csv) covers
three short and four long games chosen for diagnosis. Logging
matched all 67,496 simulation ticks. Of 225 switches before a
delivery, 99 were to wood, 43 to stone, 37 to food and 46 to a metal.
74 started cutting with at least 1,000 wood already in stock.
Rebalancing released 125 of the 225 from the same site, 107 in the
same update. Of the 74 large-stock wood orders, 28 followed such
a release and 21 were in the same update. A change to the rebalancer
alone can only address part of the problem.

```sh
python3 -B tools/classic_ai/pilots/recovery/mine_casualties.py \
    runs audit.csv guardbronze 3657 3599 3606 3604 3611 3622 3627 \
    --ledger mineledger --transfers transfers.csv
```

## Moving the defense

[Eight pairs](results/classic_mine_guard_posts.csv) tried moving an
available home defense group 70% of the way toward a mine 8–16
tiles from town. Require three assigned workers present, at least
two nearby land attackers and six defenders who at least match the
enemy count. Keep the position outside known water and tower fire.

| Seed | First order in ms | Civilian deaths in next ten minutes | Raw exchange | Lead without wood |
| --- | ---: | ---: | ---: | ---: |
| 3606 | 3868885 | 1 → 3 | −1,470 → −570 | −1,771 → −1,008 |
| 3599 | 8241803 | 15 → 8 | −4,010 → −1,180 | −5,390 → −2,364 |
| 3603 | 7129619 | 1 → 1 | −1,030 → +250 | −5,839 → −4,839 |

Only these three changed. The immediate exchange improved in all
three. The same towns ended with 181 fewer, nine more and 21 more
civilian deaths respectively. On 3603 the timeout became a loss.
The small immediate sample warrants another defense test using
spare troops. A separate attempt to redirect terrain patrols to
mines 16–36 tiles out changed none of four games. There were too
few suitable patrol orders to rely on them.

## Paying the Stone garrison

The [six and twelve defender trials](results/classic_stone_alarm_end.csv)
extended the Copper spending exception to Stone. First use spare
income without delaying advancement. Only breach the reserve when
fewer than six troops including those in production are available.
The alarm still requires a home attack, stronger enemy force and a
fully reserved advance. The first eight starts had high Stone miner
losses. The second eight did not use that filter. Only one of those
additional starts changed, with the higher ceiling.

The [orders](results/classic_stone_alarm_orders.csv) compare the
ten minutes from the first different payment. Counts of a missing
or outmatched army are 30-second samples. Each comparison uses its
own first divergence and may cover different attacks.

| Ceiling | Pairs changed of 16 | Empty army | Outmatched | Civilians lost | Raw exchange | Lead without wood |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Six | 4 | 51 → 2 | 41 → 21 | 33 → 40 | −600 → −430 | −5,615 → −4,817 |
| Twelve | 5 | 48 → 2 | 42 → 20 | 46 → 39 | −290 → −510 | −10,838 → −10,127 |

At the common cutoff both records stayed one win, one loss and
14 timeouts. All medians were zero. With twelve, mean lead improved
1,169 excluding added wood in stock and 1,159 excluding all wood.
Mean raw exchange fell 183 and income-adjusted exchange fell 113.
On 3610 both rules brought Copper forward 599 seconds and reached
Bronze. On 3622 the larger garrison cost 50 more citizen lives by
minute 80 and the town missed Copper. A [spare income only
version](results/classic_stone_spare_end.csv) still cost 42 more
lives there. In the [five changed starts](results/classic_stone_spare_orders.csv)
it cut empty army samples from 48 to 9 but increased ten-minute
deaths from 38 to 45. Buying individual defenders can restore the
headcount while failing to protect anyone. Keep testing how they
form up.

## Holding the last miner longer

[Three short pairs per rule and four patrol checks](results/classic_mine_dispatch_end.csv)
also test keeping the last gold and iron assignment away from
rebalancing for up to 210 seconds while moving or gathering. Require
some demand for the metal and at least twelve food workers. With
400 wood in hand the change in lead without any wood was +1,181,
−4,578 and −1,517. Lowering the wood threshold to 150 gave +1,181,
−8,043 and −7,167. On 3622 that wider rule added 73 civilian deaths.
A hold can block other transfers from the same list including
necessary food jobs. Both remain experiments.

## How many workers should a single vacancy displace?

[Paired scores](results/classic_transfer_ends.csv) and
[first stops](results/classic_transfer_stops.csv) compare two
rules from Stone when the town has at least 1,000 wood. The seven
diagnostic maps above were selected for a reason. Separate the first
effects on that cohort from tests on other maps.

* `woodlimit` caps forced transfers at the total number of open jobs
  on other resources. It still allows a worker with no better task
  to take a wood job.
* `woodonly` stops forced transfers only when the shortage is
  entirely on wood. It changed two games. The leads excluding wood
  fell 953 and 559.

For [transfer_stops.py](../../tools/classic_ai/pilots/recovery/transfer_stops.py),
the first difference must drop the last accepted stop orders for
individual workers and preserve the preceding orders and simulation
ticks. Follow the same IDs through deaths and reassignment. The ten
workers retained in the six changed games on `woodlimit` received 16
stops including the first decision over ten minutes, down from 30.
All ten delivered on both sides. Metal deliveries rose from 150 to
161, wood from 165 to 210 and everything except wood from 300 to
386. One died on each side. The towns lost 29 civilians versus 38,
raw exchange improved from +300 to +720 and the lead excluding
wood improved from −7,002 to −5,146.

By contrast, holding just the last miner with 400 wood in stock
raised stops for the first five workers from 7 to 14 and cut metal
from 180 to 60. At 150 wood the four retained workers received 17
stops versus six and delivered 60 metal versus 135.

| Whole-game change for the seven pairs on `woodlimit` | Mean | Median |
| --- | ---: | ---: |
| Workers | +14.3 | 0 |
| Army | −12 | 0 |
| Civilian combat deaths | +3 | 0 |
| Raw exchange | −3,024 | −1,575 |
| Income-adjusted exchange excluding stored wood | −3,081 | −849 |
| Lead excluding growth in stored wood | −2,086 | +1,475 |
| Lead without any wood | −893 | +2,758 |

All seven pairs timed out. Five improved excluding wood, one tied
and 3657 lost 47,828 of lead. At minute 120 on that seed the trial
had 172 workers and 46 soldiers to the control's 136 and 65. Both
were at epoch index four. An hour later the trial was still there
with 7 soldiers and 15,217 wood. Control reached index seven with
60 soldiers and 8,735 wood. A modest initial improvement at the
same job does not by itself solve an army collapse.

### Eight more starts

The same cap without the extra assignment logging is
`limitedjobs` on `guardbronze`. On eight further 80-minute starts
[three changed](results/classic_transfer_more_ends.csv). Lead
excluding all wood fell 4,088 and 1,393 and rose 1,118. The
[original five workers](results/classic_transfer_more_orders.csv)
received five stops versus 15 in the next ten minutes, but
delivered zero metal versus 94, and 75 wood versus 15. All five
returned something on both sides. Town civilian deaths fell from
eleven to five, raw exchange fell from 2,300 to 1,500 and non-wood
deliveries fell from 17,542 to 17,525. Keep this as an experiment.
Reducing stops did not consistently protect production of metal.

## Replay variants

Use the [campaign patches](../../tools/classic_ai/pilots/campaign)
on 025a419b87. Each row begins with a clean copy of the indicated
parent. The opponent uses the original scripts in every pair.

| Parent | Apply separately |
| --- | --- |
| `guardbronze` | `minepost`, `patrolore`, `stonealarm`, `mineledger`, `limitedjobs` |
| `stonealarm` | `stonebank` |
| `stonebank` | `stonesafe` |
| `mineledger` | `minewait`, `woodlimit` |
| `woodlimit` | `woodonly` |
| `minewait` | `minewide` |

Use [stone_profile.py](../../tools/classic_ai/pilots/recovery/stone_profile.py)
and [copper_alarms.py](../../tools/classic_ai/pilots/recovery/copper_alarms.py)
on paired dispatch scores. All runs here used the same frozen
profile-guided engine from before the Lua death-position fix.
