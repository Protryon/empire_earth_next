# How much warning does a woodcutter get?

Enemy soldiers can be fighting the guard, a building or another
work crew. The enemy's current target is unavailable to Classic.
It can see positions, actions and weapon ranges. Could those
tell the [home defense](CLASSIC_WOODLINE.md) when a crew
is likely to die?

## Measure the danger before moving anyone

Use [landwatch](../../tools/classic_ai/pilots/campaign/landwatch.patch)
on top of `leafbank`. It reports the first eligible crew in a scan.
Issue no commands and record no recall in memory. Check that the
whole tick stream matches the live control. All 78,741 samples
in the [first six games](results/classic_cutter_warning.csv) and
80,102 in the [second six](results/classic_cutter_warning_next.csv)
matched exactly.

Start in Copper during a home alert. Look at a working cutter
7–24 tiles from town with at least three other cutters within four
tiles. Require eight visible armed enemy soldiers within eleven
tiles and less than one friendly armed soldier per four attackers
within eight tiles. Check the route home and select up to six people. The
observer reports this first site even if none of the enemy can
yet hit it. A live rule can continue looking at other sites.

A soldier is **close** if it can hit the selected cutter's tile
from its current position or within two tiles of movement. For
each rule count the first qualifying observation of a worker
and then ignore that worker for one minute. Exclude incomplete
minutes. Count each worker killed by the enemy on the map once. Count warnings per worker. One worker can receive
another warning after the minute has passed.

| Close soldiers | First six, deaths / warnings | Six seconds or more to react | Second six, deaths / warnings | Six seconds or more to react |
| --- | ---: | ---: | ---: | ---: |
| Any number | 133 / 779 (17%) | 117 | 93 / 865 (11%) | 85 |
| At least two | 106 / 274 (39%) | 90 | 78 / 425 (18%) | 69 |
| At least four | 92 / 202 (46%) | 72 | 67 / 295 (23%) | 60 |
| At least six | 76 / 164 (46%) | 57 | 53 / 194 (27%) | 46 |
| At least eight | 70 / 108 (65%) | 51 | 40 / 132 (30%) | 35 |
| Four plus 18 total | 68 / 112 (61%) | 56 | 40 / 134 (30%) | 34 |

The nearest soldier's action was a poor guide. In the first set,
17% of workers died after seeing it attack and 14% after seeing
it move. The second set reversed that ordering at 9% and 17%.
Waiting for eight soldiers in range would miss many more deaths.
The percentages describe these selected games. Warnings on one
front can involve the same people and the same attack.

## Issue the order

Use [the six saved heavy raids](results/classic_cutter_range.csv)
for 560 seconds each. The four candidates change only the check
for proximity in `leafpress`. The last also raises the total
enemy count from eight to 18. Count each control once.

| Policy | Close | Workers | Army | Civilian deaths | Wood deaths | Wood delivered | Other deliveries |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Control | | 290 | 47 | 380 | 216 | 8,475 | 21,073 |
| `leafnear` | 2 | 306 | 61 | 355 | 165 | 8,580 | 21,059 |
| `leafreach` | 4 | 304 | 57 | 357 | 166 | 8,775 | 20,915 |
| `leafdanger` | 8 | 292 | 52 | 379 | 189 | 8,400 | 20,877 |
| `leafraid` | 4 of 18+ | 290 | 57 | 380 | 186 | 8,730 | 20,770 |

On [four more saves](results/classic_cutter_range_next.csv)
start at the first crew identified by `grovebudget`. Follow its
members through the next ten minutes, whether this version would
call them back or leave them alone. Two of the four games issued
no recalls at all. In 3946 five of the original crew died. The
two-soldier rule saved four of them. The four-soldier rule
saved all five. Town civilian losses fell from 23 to ten. That
rule also reduced these workers' wood deliveries from 465 to
165. A different crew may be recalled before the original one.

## Do saved workers get back to work?

Start the same twelve duels in Prehistoric. Add `leafreach`
to the current gold budget as `reachbank`. Compare [the first
crews](results/classic_cutter_reach_crews.csv) in the two
versions from their first accepted move. Check their original
IDs through death, removal into a building or return to work.

| Time | Original 65 workers killed | Their wood | Their other deliveries | Wood deaths in the whole town | Farm deaths |
| --- | ---: | ---: | ---: | ---: | ---: |
| One minute | 22 → 5 | 240 → 60 | 0 → 0 | 38 → 13 | 11 → 10 |
| Three minutes | 23 → 5 | 690 → 630 | 0 → 0 | 44 → 16 | 11 → 10 |
| Five minutes | 27 → 5 | 1,095 → 1,125 | 124 → 324 | 61 → 24 | 13 → 15 |
| Ten minutes | 36 → 9 | 2,025 → 2,355 | 485 → 1,226 | 81 → 33 | 30 → 49 |

In the [twenty minutes after the first different
order](results/classic_cutter_reach_windows.csv) civilian deaths
fell from 379 to 282 while the enemy lost 32, down from 70.
Military exchange went from −4,110 to −7,900. On the later
[common census](results/classic_cutter_reach.csv) the change in
workers averaged −23.7 with median −14.5. Nine of twelve towns
had fewer workers and nine had a smaller army. Raw exchange fell
by 3,010 on average and 545 on the median map. With relative
production and stored wood discounted, it fell by 6,255 and
4,526. One timeout became a loss.

There were 154 accepted crew moves, 719 individual recalls and
561 distinct workers across the twelve games. The increase in
civilian deaths averaged 20.6 with a median of three. On 3946
alone there were 258 extra deaths. The other eleven together
saved eleven. This outlier changes the conclusion for cumulative
deaths. It does little to explain how many towns ended up with
fewer workers.


## Separate missing jobs from missing workers

Use the [staffing reports](results/classic_cutter_reach_staff.csv)
from the first changed crew order to the last shared census in
each pair. Count each worker requested once per minute. The
denominator includes up to twelve spare citizens. Fishing boats
use the same population budget and have separate job counts.

| Across 1,005 reports on each side | Control | Range check |
| --- | ---: | ---: |
| Sum of desired land workers | 114,915 | 106,906 |
| Farm jobs | 39,688 | 34,294 |
| Patch jobs | 44,944 | 41,672 |
| Wood jobs | 18,223 | 18,880 |
| Reports below target | 409 | 461 |
| Short at least 20 workers with 20 population slots and 1,000 food | 50 | 73 |
| Citizen orders less cancellations since the move | 1,608 | 1,565 |

Towns wanted eight fewer citizens per report, mostly because
farm and patch jobs disappeared. They also fell short more
often. The two effects can occur during the same attack.
For example, in 3929 seat 1, desired staffing fell by 1,114
worker-minutes. There were 96 fewer net hires and 28 fewer
losses. That town ended the comparison 69 workers behind.

Across all twelve pairs, 235 extra citizens disappeared from
the map, including people who entered buildings. There were
43 fewer net orders and 284 fewer workers at the census.
Orders measure accepted purchases. A citizen still training
does not appear on the map. In 3946 alone the AI paid for
166 extra recruits and lost 257 extra citizens. Paying for
replacements addressed only part of that town's problem.

## Give the town five minutes between calls

`reachrest` starts a five-minute timer after a successful move.
It carries over when the alarm clears. Compare each version
to its own control at the same clock time. Later censuses differ
between versions because the first defeat can end a pair early.

| Original 65 workers and their towns | Control | Range check | Five minutes |
| --- | ---: | ---: | ---: |
| Crew moves over the full comparison | 0 | 154 | 53 |
| Individual moves / distinct workers | 0 | 719 / 561 | 293 / 261 |
| Original crew deaths in ten minutes | 36 | 9 | 11 |
| Their wood | 2,025 | 2,355 | 1,710 |
| Their other deliveries | 485 | 1,226 | 1,488 |
| Town wood deaths | 81 | 33 | 53 |
| Town farm deaths | 30 | 49 | 28 |

In the [first ten minutes](results/classic_cutter_rest_windows.csv)
the towns lost 143 civilians versus 177 and killed 33 versus 34.
Raw military exchange improved from +2,340 to +4,775. Twenty
minutes after the first different order they had saved 81
civilians, 61 in the first six and 20 in the next six.
Opponents lost 67 versus 70. Military exchange fell from
−4,110 to −4,985 and the lead excluding wood improved from
−53,055 to −47,906.

By the [common census](results/classic_cutter_rest.csv), workers
were down 0.9 on average and four at the median. Armies were up
1.3 on average and down one at the median. Civilian deaths fell
by 2.4 on average but rose by six at the median. Raw exchange
fell by 2,154 on average and 1,010 at the median. Adjusting for
production and stored wood gave −3,366 and −1,882. The lead
excluding wood fell on nine maps, by 5,161 on average and
10,427 at the median across all twelve. Both sides had five
losses and seven timeouts. [Staffing](results/classic_cutter_rest_staff.csv)
was much closer. Over 1,070 reports the total demand dropped
by 1,660 and the number of large shortfalls with food and
population space fell from 58 to 49.

The first withdrawal works even in the second group.
Keep the [five-minute version](results/classic_cutter_rest_crews.csv)
as a candidate for a joint test with replacement hiring. Avoid
drawing a win-rate conclusion from twelve towns chosen for
heavy raids. The existing rules for moving inland under naval
fire are independent of these land tests.

## Reproduce

Use the [woodline procedure](CLASSIC_WOODLINE.md) and the
[patches](../../tools/classic_ai/pilots/campaign) in order.
With the same purchasing policy as the opponent test in the
earlier study, apply `groveturn`, then `leafpress`, then one
of the four range variants to the tested seat. For the six
saves use the earlier `midflight` control. In the four mirrored
games use `mirrorhold` and score the original crew using
`cutter_cover.outcomes` and `woodline_alerts.recalls`. Use
the save and start clocks in the tables.

For the full starts and observer use `mintfull` at
`5fa4b0bfbd`. Apply `groveturn` and `leafpress`, then either
`leafone` and `landwatch` for observation, or `leafreach`
for the live experiment. Add `reachrest` to the live experiment
for the longer delay. Check the observer with
[cutter_warning.py](../../tools/classic_ai/pilots/recovery/cutter_warning.py).
The example assumes the launcher's run directories and a new
output directory. Use the same steps for the second set of six
and for each full comparison.

```sh
p=tools/classic_ai/pilots/recovery
python3 -IB "$p/cutter_warning.py" "$runs" "$out/warnings.csv" \
  3883/2 3886/1 3929/1 3929/2 3949/2 3951/2
python3 -IB "$p/woodline_alerts.py" "$runs" "$out/crews.csv" "$panel"
python3 -IB "$p/defense_reach.py" "$runs" "$out/windows.csv" "$panel"
python3 -IB "$p/workforce_balance.py" "$runs" "$panel" "$out/crews.csv" "$out/staff.csv"
```
