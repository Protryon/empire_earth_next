# Opening mines and food security

## Decision recorded before confirmation

Compare `0b66fb7915` with `01a29fa3f5` on fresh maps 51701–51716.
Each map gets a control mirror and two games changing one seat at a
time. Play Standard Prehistoric, Medium Classic, random civilizations,
Small Continental, balanced Low and High resources, to victory or 300
game minutes. Keep the simulator, assets and the other seat fixed.
The 514xx development maps are excluded.

The primary outcome is the change in match points per map, averaging
both seats with a half point for a game still running at the limit.
Report wins, losses, unresolved games, median, signs, weakest quarter
and the range after omitting any one map. Look for a positive lead
that survives each omission. Distinguish promising evidence from a
decisive win. An inconclusive result needs a separate decision about
its component changes.

Check iron, gold, food, non-wood income, staffed mines, land workers,
army, worker losses and age reach through minutes 60, 75 and 90.
Inspect military losses both raw and in terms of replacement income.
The main risks are exhausting the food supply in Stone, losing the
army while saving for farms, and exposing extra workers on the road.
Investigate early failures and any repeatable Stone stall before release.

## Second decision recorded before confirmation

The first version finished 14–15 with three games unresolved. It
collected 596 more iron per seat by minute 90 in 30 complete pairs.
485 of that difference remained in stock. Two towns still had not
reached Copper. That version stays experimental.

Test the same opening with two changes in `116d4d1b97`. An idle
producer may hire one citizen for an actual vacancy if food will
refill at least one minute before the limiting resource. A Stone
town under attack can use Copper's emergency defender selection.
On 51401–51416 the pair of changes and the earlier plan together
gave a median 28 more workers and 1,482 more metal by minute 90.
The failed map 51702 is now a diagnostic only.

Use 51801–51824 against the same fixed `01a29fa3f5` with the same
settings and scoring, including all mirrors. The primary outcome
is the mean map margin at 300 minutes, with ±1 for a win or loss
and zero for a game still running, averaged over both seats. A
positive margin that survives dropping any single map supports
release. Check whether the new orders rescue the early army and
keep the extra workers alive without starving the age payment.
Report any stalled towns, stored iron and relative exchange. This
is a second attempt on fresh maps, with no pooling of the first
attempt. Use the sign test to describe uncertainty.

## What changed in the opening

This applies to the Standard Prehistoric land opening with a Capitol
and trainable Spearmen. It needs no civilization bonus. The ordinary
job and route checks still apply. A patch beyond the town's claim or
across an unsafe approach is not free income.

* From Stone through Bronze, consider another known mine even when
  the town already has one. Fill up to a quarter of gatherer slots on
  iron and a fifth on gold, subject to the capacity of safe sites.
  These are minimum allocations when workers are available. Keep any
  higher ordinary demand. Use unallocated workers, then stone above
  three and timber above eight. Leave food crews alone.
* A fully worked mine can earn the third Town Center in Stone under
  the existing safe garrison rule. The same restriction to one extra
  promotion remains in force.
* Request an age when the town can pay, is behind a rival, has few
  food jobs, or has built the workforce and guard for the transition.
  For Medium, the ordinary thresholds are 22 land workers for Stone,
  54 and ten troops for Copper, then 85 and 22 troops for Bronze.
  Only demand a crew of six for a metal if that part of the payment
  is still missing. A Stone town with at most twelve food workers can
  start at 32 residents. Upper limits of 72 and 115 keep larger towns
  from waiting forever for a crew or a guard. Later ages keep their
  existing rules. Look for `epoch.ready` and `epoch.advance` in the
  game log.
* A Stone town with at least four minutes left to save can pay for
  one replacement at a time up to 80 land workers or 18 soldiers.
  For each scarce resource the extra permission ends after receipts
  equal one Copper price since the request. Ordinary hiring and the
  actual research payment still have their own checks.

### Development runs

[Opening screens](results/classic_pace_opening_trials.csv) compare
one changed player with the same seat in a fixed mirror. The first
four or eight maps use the corresponding prefix of these 16 seats.

```text
51401-1 51402-1 51403-1 51404-1 51405-2 51406-1 51407-2 51408-1
51409-1 51410-2 51411-1 51412-2 51413-2 51414-1 51415-2 51416-1
```

These are development games against `1088815175`. The fixed opponent
in the fresh comparisons is `01a29fa3f5`. Use the same settings as
[the producer observation](CLASSIC_OPENING_BUDGET.md). Count only
paired snapshots at a given minute. Age indicators are cumulative
shares reaching an age, with timing capped at the snapshot for
unfinished ages. A positive timing change means a later advance.
`killed` counts land citizens killed by the opponent. `net` compares
a player with its opponent in the same game before differencing.
The resource totals use credited deliveries. `less_wood_stock_growth`
deducts only growth in stored wood. Use the effects tables to inspect
growth across all stores.

| Run | Question |
| --- | --- |
| forage122, food123, wood125 | Would an earlier hiring stop or moving workers to food improve the Prehistoric start? |
| ready124, mineready127 | Would forecasting age demand earlier help by itself or together with early mining? |
| iron126, mixed128 | Should a metal floor cover only iron or also protect gold? |
| mineTC129, oreTC131 | Does the extra Town Center help alone or with both metal floors? |
| state130, stateTC132 | What happens if those mining plans use state to request the next age? |
| floor133, floorTC134 | Can an advancing town fund a first guard and keep filling jobs? |
| flow135, flowTC136, foodguard137 | Should the extra spending stop after one price of new deliveries or when food crews thin out? |
| sealed138 | Recheck the first combined implementation after cleanup and tracing. |
| alarm140 | Try emergency defenders in the two failing seats on 51702, compared with their original mirror. |
| jobs144, sync145 | Allow a hire before the slowest payment, first on its own and then in the combined plan. |

The main development tradeoff was visible by minute 45. The iron-only
plan raised iron by about a fifth but cost gold. Protecting both metals
raised both. An uncapped replacement allowance left 51414 in Stone at
minute 90. The capped version reached Copper there at 62.84 minutes.
The second plan inherited this limit.

### First confirmation

The [48 games](results/classic_pace_growth_games.csv) used PGO
simulator `9ec10009657f` with the usual database `a278a638706f95e4`.
All completed with matching setup and no callback failure. The 16
map margins averaged −0.031 on the signed win scale, equivalent to
−0.016 match points relative to the mirror. The median was zero.
Two maps improved, four declined and ten tied (two-sided sign
probability 0.688). The weakest four averaged −0.625. Dropping one
map at a time gave means from −0.100 to +0.033.

| Matched seats | Previous | Trial |
| --- | ---: | ---: |
| Army at 60, 32 pairs | 1,265 | 906 |
| Army at 75, 30 pairs | 1,427 | 1,286 |
| Army at 90, 30 pairs | 1,743 | 1,630 |
| Reached Copper by 90, 30 pairs | 30 | 28 |
| Reached Bronze by 90, 30 pairs | 24 | 24 |
| Metal by 90, 30 pairs | 344,018 | 377,206 |
| Land combat deaths at common cutoff, 32 pairs | 2,873 | 2,693 |
| Raw military exchange | +38,530 | +20,575 |
| Exchange adjusted for income and new stock | +83,105 | +56,743 |

The [opening summaries](results/classic_pace_growth_rollup.csv)
and [full effects](results/classic_pace_growth_effects.csv) tell
different parts of the story. The [mine traces](results/classic_pace_growth_iron.csv)
show 17.31 → 18.42 live iron orders in Copper and 20.92 → 20.39
in Bronze. Average within an age for each seat first, then average
seats with samples on both sides before minute 90. A live order
includes the walk and is not proof of a delivery. The trace shows up
to eight deposits and marks any additional sites as omitted.

The [iron receipts](results/classic_pace_growth_budget.csv) show
only 119 additional iron spent per seat by minute 90, of which 91
went to soldiers. The [15-minute windows](results/classic_pace_growth_phases.csv)
also show more deaths. From minutes 45–60 the changed player averaged
7.6 extra military losses for 5.2 extra enemy losses. The order count
was nearly unchanged. `units` counts accepted training outside
citizens and fishing boats. `raiders` counts dispatched places and can
count a returning soldier again. Resource columns 2, 5 and 6 are
food, gold and iron.

On 51702 seat two the near iron sites at (34,57) and (39,67)
were exposed by minute 30. Replaying with `R.supply` enabled from
Stone reproduced all 5,281 checks through minute 75 on each seat of
51702 and on 51707 seat one. At minute 45 only one troop remained.
There were no new combat orders for training from minute 45 to 60.
The emergency alternative first spent wood and gold on a Slinger at
45.05. It cut worker losses through 90 from 156 to 120 and left
30 workers instead of 13. The town was still in Stone. That replay
only measures the rescue of a particular failing position.

### Second confirmation

**Make the combined opening the default.** Keep the limits on hiring
and on reaching new mines. In Stone under attack the AI can now choose
a defender it can actually afford. A Stone or Copper producer can also
fill a real vacancy while saving for an age if the food will be back
a minute before the last resource. Under attack that permission needs
at least 16 troops. Ordinary emergency spending is separate.

[All 72 games](results/classic_pace_earn_games.csv) completed with
the same PGO executable, setup and logging as the first confirmation.
For each map the two games against the previous AI produced **23 wins,
20 losses and 5 unresolved** in total. The 24 map margins averaged
+0.0625, equivalent to +0.03125 match points. Three improved, one
declined and 20 tied. The median was zero, the weakest six averaged
−0.083 and dropping one map left +0.022 to +0.087. The sign test
gives 0.625 and the bootstrap interval spans −0.021 to +0.188.
The result clears the predeclared release threshold. Four nonzero
map results give little precision on the true win rate.

| Opening measure | Previous | New |
| --- | ---: | ---: |
| Reached Copper by 45 | 5/48 | 12/48 |
| Army at 60, total | 1,654 | 1,446 |
| Army at 75, total | 1,861 | 2,119 |
| Reached Bronze by 75 | 22/48 | 31/48 |
| Reached Bronze by 90 | 41/45 | 41/45 |
| Army at 90, total | 2,503 | 2,406 |
| Land workers at 90, mean | 148.6 | 146.0 |
| Citizens killed by rivals by 90, mean | 29.3 | 24.0 |
| Food delivered by 90, mean | 21,538 | 20,492 |
| Gold delivered by 90, mean | 5,562 | 6,071 |
| Iron delivered by 90, mean | 6,314 | 6,838 |
| All receipts excluding wood by 90, mean | 36,341 | 36,189 |

[Opening measures](results/classic_pace_earn_rollup.csv) compare
the same seats when both games reached the boundary. All 48 pairs
made minute 75, then 45 made minute 90. Iron rose in 43 of 48
seats by minute 45 and 28 of 45 by minute 90. The median gain at
90 was 307 iron and 659 gold. [Live orders](results/classic_pace_earn_iron.csv)
rose from 17.95 to 18.17 per seat in Copper and 19.42 to 19.70 in
Bronze. Fully staffed sites in Bronze rose from 3.09 to 3.16.
Much of the gain came from starting sooner.

[Purchases](results/classic_pace_earn_budget.csv) explain the timing.
At minute 75 the AI had spent 445 more iron per seat, including
270 more on troops and 175 more on ages. At 90 the difference was
264, with 275 more on ages and 14 less on troops. Stocks were up
363 by then. Spending reports are periodic, so retain the residual
in the ledger. The [15-minute windows](results/classic_pace_earn_phases.csv)
show 7.1 extra units ordered from 60 to 75, then 13.8 fewer in
the next window. The early military dip and the drop in food
remain important weaknesses.

| At the common endpoint of each pair, totals across 48 seats | Previous | New |
| --- | ---: | ---: |
| Workers | 5,039 | 5,702 |
| Army | 3,364 | 4,246 |
| Land combat deaths | 5,999 | 5,374 |
| Military exchange | −6,230 | +70,220 |
| Exchange adjusted for income | −49,131 | +84,294 |
| Exchange adjusted for income excluding stock growth | −51,635 | +60,807 |
| Net resources excluding stock growth | −156,055 | +211,534 |

[Paired effects](results/classic_pace_earn_effects.csv) compare each
game with its mirror through the earlier finish. Median gains were
nine workers, two troops and 2,210 in adjusted exchange after removing
stock growth. Gains at that point can include the effects of winning.
The raw exchange remains useful for comparing fights.

On 51817 seat two both openings were still in Stone at the common
cutoff near minute 78. On 51809 seat two the new AI requested Copper
at 51.93, with 62 workers, three troops and 45 food. Between then
and 90 it spent 2,750 food on citizens and 1,080 on soldiers. The
previous opening spent 1,450 and 1,080 respectively and paid 1,584
food for Copper. The new town lost 90 citizens by 90, had only
eight food left and died in Stone. Both versions lost. The next
food test should distinguish a collapsing town that needs immediate
defenders from a town that can still save enough to unlock farms.

To reproduce the scores use the [opening budget instructions](CLASSIC_OPENING_BUDGET.md)
with 51801–51824, the previous scripts at `01a29fa3f5` and the new
scripts at `e149047b46`. The two confirmations use independent maps.
