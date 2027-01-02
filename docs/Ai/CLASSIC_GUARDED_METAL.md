# Staffing a mine under a friendly tower

The warning that closes a mine to new workers can come from a
distant enemy in the same region. At home that can leave a mine
empty while its tower has no one to shoot. This is separate from
[bringing spare workers to a drop-off](CLASSIC_MINE_CREWS.md).

## Decision

From Copper through Industrial, allow a regional warning to yield
to a local check at an **active gold or iron mine**. Keep the
exception within 18 tiles of town in the regular land strategy
that hires for specific jobs. Require a completed armed tower
whose actual range covers the mine. Keep it closed after a
recent strike or a known hostile tower loss. Reject an armed
contact within ten tiles or within its estimated range plus two,
whichever is farther. Use the same contact reports as dispatch.

Apply the decision to resource demand, job openings and the target
search. Check the walk from the individual worker as before.
`metal.resume` logs the worker, patch and covering tower on an
accepted order. It does not claim the worker arrived. The
[dispatch tests](../../tools/classic_ai/dispatch_tests.lua) cover
the boundaries and a safe mine with a dangerous approach.

## Fresh comparison

Freeze `17fbd6a950` against `a171b22889` for 61501–61524. Start
both players in Prehistoric with ordinary Classic permissions.
Repeat Low, Low, High, High from the first seed. Play the
previous policy against itself and replace one seat at a time.
Stop at defeat or minute 300. Publish interrupted maps separately.
Use the last common sample per seat, then average the two seat
changes per map. Keep mean and median, signs, wins and unfinished
games. Count paid metal, wood left in stock, surviving workers,
army size, citizen deaths by job, raw and income-adjusted
military exchange. Follow the workers in the order log through
their first deliveries and deaths.

The main question is whether more metal reaches the bank in
ordinary games without a recurring loss of home workers.
Compare miner deaths separately even if total worker losses fall.

## Selecting twelve tests

Use the substitutions from the
[recall](CLASSIC_ALARM_RECALL.md),
[combined release](CLASSIC_RELEASE_COLUMNS.md) and
[mining tool](CLASSIC_BRONZE_TOOLS.md) comparisons available
when selecting cases. Inspect the mine reports between minutes
50 and 135. Require a gold or iron mine within 18 tiles of
town, zero workers, the enemy warning and a covering tower.
In the same half-minute require the opponent to report zero
workers and no tower coverage at that patch. The last check is
only for selecting logs. The player never receives it.

Take the four seat substitutions with the most qualifying reports
in each comparison. This selects long interruptions, including
towns already losing badly. Do not treat the three sets as a
random sample of starts.

| Starts | Reference | First test | With accepted order logging |
| --- | --- | --- | --- |
| 60901, 60908, 60909, 60912 | `844b774adb` | `825a1e2797` | `3ead602162` |
| 61002, 61007, 61016, 61020 | `3098eb7f38` | `825a1e2797` | `3ead602162` |
| 61102, 61104, 61107, 61111 | `c0416bb97a` | `397724083b` | `a75cb14616` |

The first two references have identical playing scripts, with
different opponents. Keep the opponent and player seat fixed
within each pair. The [logging replays](results/classic_pace_guarded_replays.csv)
matched all 109,720 state checks and 161,694 commands and samples
from the first tests. The extra logging separates asking about
capacity from actually assigning a worker.

[Eligible starts](results/classic_pace_guarded_selection.csv) ·
[First differences](results/classic_pace_guarded_checks.csv) ·
[Local checks](results/classic_pace_guarded_triggers.csv)

## Where the metal came from

From the sample before the first changed command or sample until
the last shared sample at or before minute 135, credited metal
increased by 44,459. The 57 mines considered for the exception
accounted for 36,680 of that increase. Using only loads after
the first of an uninterrupted mining assignment gives a similar
increase. The first load can include material already carried. These are
receipts by all crews at those sites, including workers already
there when the test started.

| Measure | Total before | Total with exception | Median change | Higher / lower |
| --- | ---: | ---: | ---: | ---: |
| Metal at the 57 sites | 142,031 | 178,711 | +2,304.5 | 10 / 2 |
| All metal | 182,664 | 227,123 | +3,643 | 10 / 2 |
| Income across all resources | 804,375 | 929,676 | +6,140 | 8 / 4 |
| Wood stock growth | 77,046 | 94,005 | −183 | 5 / 7 |
| Spending including existing stock | 591,208 | 672,603 | +4,850.5 | 9 / 3 |
| Own military losses at list price | 230,545 | 252,590 | +3,562.5 | 7 / 5 |
| Raw military exchange | −77,200 | −88,005 | +22.5 | 6 / 6 |
| Exchange adjusted for income | −194,792 | −181,799 | +1,708 | 7 / 5 |

Use the [exchange calculation](../../tools/classic_ai/exchange.py)
for both players over the same interval. Here spending is deposits
minus the change in stock, which includes consuming earlier
savings. The primary result is the change in actual metal
delivered. Much of the aggregate income increase came from
60908 and 60909. Even after dropping both, ten games gained
23,487 metal in total and eight gained individually.

[Receipts by mine](results/classic_pace_guarded_mine.csv) ·
[Matched games](results/classic_pace_guarded_jobs.csv) ·
[All distributions](results/classic_pace_guarded_measures.csv) ·
[First 30 minutes](results/classic_pace_guarded_windows.csv) ·
[Both economies and forces](results/classic_pace_guarded_effects.csv)

## Who died

Count enemy kills of land workers between the first difference
and the common cutoff. Exclude garrison transfers and deliberate
deletions. Count the reported job at the hit. Track actual
positions separately, since a worker can change jobs or come
under attack on the road.

| Workers lost | Before | With exception |
| --- | ---: | ---: |
| Gold and iron | 200 | 258 |
| Wood | 726 | 507 |
| Farm | 434 | 398 |
| All jobs | 2,125 | 1,681 |
| Within five tiles of any of the 57 sites | 745 | 471 |
| Within five tiles of a site they were ordered to work after the change | 187 | 159 |
| Within a minute of their first assignment at one of these sites | 12 | 18 |

The last three rows overlap. The drop of 444 deaths includes a
reduction of 368 on 60908 and 60909 alone. Eight games improved.
The increase in metal worker deaths is real even as overall
worker losses fell.

* On 61102, deaths rose by 85. Farm losses rose by 43, wood by
  15 and mining by 24. Of the workers ordered to one of the four
  sites after the first difference, two died close to that site
  in each version. Both first assignments under the exception
  with five minutes of follow-up delivered metal and survived
  those five minutes.
* On 61104, deaths rose by 31. Thirteen of 17 new workers
  delivered and all survived at least five minutes. The affected
  mines earned 25 less, against a loss of 2,235 metal overall.
* On 61107 the local danger was immediate. Eight of 16 new
  workers died within five minutes. Six died close to the mine.
  At 104:35 the AI sent ten workers to two sites in one review.
  The defense log showed an active home alarm. The nearest sample
  showed a single soldier, 14 fishing boats and only 22 food. The towers were still armed.

### First accepted orders

Count each worker once at the first order explicitly logged under
the exception. Of 161 workers, 152 had five minutes of follow-up.
Of these 152, 77 delivered at that mine, 24 made deliveries after a first load
and 30 died. Twenty-eight died without delivering at that mine.
Thirteen died within five tiles of it. Sending an order is a poor
proxy for a productive job. On 61016 all seven were told to stop
within 31 seconds and none delivered there during those five minutes.

[Positions and jobs](results/classic_pace_guarded_hits.csv) ·
[Individual assignments](results/classic_pace_guarded_delivery.csv) ·
[Worker outcomes](results/classic_pace_guarded_workers.csv)

The `300` rows in the pilot tables denote the available end,
which was at most 135 minutes. The worker follow-up uses the trial's
own log. Its five-minute cases all end by the paired cutoff.

## Check the defenders as well as the tower

**Default** from `c0f2ec216e` together with `17fbd6a950`.
During a home alarm, count armed land enemies within 16 tiles of
the mine. If there are at least two and they outnumber the
healthy soldiers there, keep the warning in force. Count only
armed soldiers outside buildings with at least half health.
The check decides whether to make the mine available again.
Demand can change and the labor review can still stop a crew.
A lone rider within ten tiles
or an enemy already in range still closes it.

The [orders after each assignment](results/classic_pace_guarded_orders.csv)
explain why this matters. In the broad test, 75 workers delivered
nothing at their assigned site in five minutes. For 39 the next
change was a stop, for 15 a repair, for eight another gathering
job, for one a move and for one construction. Ten died before
another order and one had neither a new order nor a recorded death.
Of all first assignments, 73 delivered before changing jobs.
Four more returned to deliver at the same mine later.

On 61107 the group at 104:35 already had an active alarm.
Within 16 tiles, three land enemies faced one defender at the
gold mine. Four faced one at the iron mine. The closest land
enemies were just outside ten tiles at both. The ten workers
all received stop orders between 10.26 and 61.56 seconds later.
Eight died within three minutes. A tower should give a local
force time to respond. It is risky to count on the tower alone
when the defending force is already gone.

### How often the warning picked out a dangerous trip

Log nearby strength at the accepted order. Replay the 12 earlier
games with the broader rule unchanged. All 109,720 state checks
and 161,694 commands and samples matched a second time.

| Local conditions at assignment | Workers | Stopped first | Delivered before another order | Died in five minutes | Died without delivering first |
| --- | ---: | ---: | ---: | ---: | ---: |
| Alarm and outnumbered against two or more | 39 | 28 | 12 | 16 | 16 |
| Other assignments | 113 | 22 | 61 | 14 | 12 |

The warning identified 39 of 152 workers and 16 of the 28
deaths without an earlier delivery. Outside 61107 it still
identified eight such deaths in 23 orders. It would also have
delayed 12 workers who delivered 342 metal. These observations
come from four towns. Several workers traveled together, so
each worker is not an independent trial.

[Strength at the mine](results/classic_pace_guarded_exposure.csv) ·
[Exact replay checks](results/classic_pace_guarded_traces.csv) ·
[Counts and receipts](results/classic_pace_guarded_danger.csv)

### Repeat with the alarm check

On the same 12 starts, add only the alarm check to the
instrumented rule above (`8e8d6424f3` and `15ebd2bccf`).
Seven games changed. Across those seven, a median of 22 fewer
citizens died. Median metal was 178 lower. Three gained metal
and four lost some. In total the seven gained 4,156 metal and
lost 93 fewer workers. The 115 first orders with five minutes
to follow yielded 62 deliveries before the next job and 19
deaths. The earlier rule had 73 and 30 respectively across
152 orders. These are different sets of workers.

[Alarm observations](results/classic_pace_guarded_alarms.csv) ·
[Changes from the first test](results/classic_pace_guarded_alarm_checks.csv) ·
[Effects of the alarm check](results/classic_pace_guarded_alarm_effects.csv) ·
[Workers on the revised rule](results/classic_pace_guarded_final_orders.csv)

### Compare the combined rule to original play

Recompute the [first changed decision and common cutoff](results/classic_pace_guarded_final_checks.csv)
against the original references. A different decision can change
both endpoints. Use those matched intervals instead of subtracting
the two previous sets of totals.

| Measure | Earlier policy | New policy | Mean change | Median change | Higher / lower |
| --- | ---: | ---: | ---: | ---: | ---: |
| Credited metal | 181,585 | 229,972 | +4,032 | +3,672 | 12 / 0 |
| Spending including existing stock | 588,317 | 676,999 | +7,390 | +5,469 | 12 / 0 |
| Wood stock growth | 77,069 | 97,245 | +1,681 | −46 | 6 / 6 |
| Citizens killed by the enemy | 2,115 | 1,591 | −44 | −14 | 4 / 8 |
| Surviving troops | 164 | 287 | +10 | +1 | 6 / 3 |
| Raw military exchange | −76,080 | −86,910 | −903 | +30 | 6 / 6 |
| Income-adjusted exchange | −190,601 | −175,137 | +1,289 | +2,049 | 7 / 5 |

The first ten minutes were close. Only five of 12 gained metal
and the median change was −19. At 30 minutes nine had gained,
with a median of +1,340. At the common ends even the smallest
metal gain was 159. On 61102 the gain came with 63 more worker
deaths. Treat the resource result as evidence on selected maps
with this problem. It cannot establish how often it matters or
whether the AI wins more games. The 24-map comparison at the
top was frozen before the alarm check and measures only the
broader rule.

[Matched samples](results/classic_pace_guarded_final_effects.csv) ·
[Means and medians for both comparisons](results/classic_pace_guarded_final_measures.csv)

## Results across 24 fresh maps

All 72 games completed without errors or replay drift. The broader
rule changed play in 40 of 48 substitutions across all 24 maps.
At minute 300 Classic had **18 wins, 17 losses and 13 games still
open**. Adding both seats per map gave two positive, one negative
and 21 tied. Low starts went 9–9 with six open and High starts
9–8 with seven open. The win count is inconclusive.

Keep the option to work a covered home mine and retain the later
alarm check. Metal income improved on 17 of 24 maps. The eight
unchanged seats count as zero. The metal gain still averaged
1,844 per map after omitting the strongest map. Less wood was left
in reserve on average.

| Change per map at matched samples | Mean | Median |
| --- | ---: | ---: |
| Gold plus iron delivered | +2,156 | +1,501 |
| Wood left in stock | −88 | +83 |
| All deliveries less stores | +3,708 | +4,712 |
| Workers alive | +6.0 | +7.5 |
| Army alive | +0.9 | −1 |
| Citizen combat deaths | −21.8 | −7.25 |
| Gold and iron worker deaths | +2.33 | +1.25 |
| Military exchange | −1,530 | −1,531 |
| Exchange adjusted for usable income | −929 | −266 |
| Net advantage after stores | +2,292 | +3,601 |

### The military loss came later

The increase in military losses was real. Our troops cost an
extra 1,582 per game to replace and the opponent lost only 52
more. In the first ten minutes after the first changed command,
our replacement bill rose by 370 across **all** matched games
and the opponent's rose by 275. In the remaining time to each
common sample those increases were 75,585 and 2,235. Late combat
accounts for 73,350 of the total 73,445 deterioration. This
comparison cannot say whether sending more troops was a mistake.
The income adjustment reduces the difference and the net result
after stores improved on 17 maps.

Citizen deaths to enemy action fell from 8,145 to 7,099, improving
on 13 maps. Deaths during gold and iron work rose from 1,131 to
1,243. Of that increase, 19 came in the first ten minutes. Idle
deaths fell from 2,415 to 1,846, woodcutters from 1,902 to 1,647
and fighters among the workers from 422 to 196. The job is the
one reported at the loss, regardless of whether it happened on the
walk or at the mine. The cost table separates workers and troops,
then groups the same losses by victim or killer. Use one grouping
at a time. The loss checks agree with the campaign scorer for both
armies and all land worker deaths. Off-map worker removals are
excluded.

### Which workers actually got paid

In 13 affected seats the change removed a stop from the first
review for 28 identifiable workers. None received a replacement
task on that tick. In five minutes they delivered 718 metal instead
of 224 and 861 total resources instead of 517. One died instead
of none. At ten minutes their metal receipts were 1,523 against
623 and deaths were four against one.

In 38 seats, 574 accepted orders explicitly cited the tower
exception. Keep the first such order per worker in the seat.
Of 504 workers, 496 had a full five minutes of follow-up.
Of these, 261 delivered metal anywhere, 251 made at least one
delivery attributable to the named patch and 120 made multiple
deliveries there. Another 103 died without a delivery from that
site. The trace associates a load with the worker's active order
and checks that the metal kind matches. An initial load may have
been carried from a previous job.

| First five minutes | Workers | Paid at patch | Multiple loads there | Died |
| --- | ---: | ---: | ---: | ---: |
| Stop within 12 seconds | 69 | 4 | 0 | 28 |
| No stop within 12 seconds | 427 | 247 | 120 | 87 |

The 12 seconds cover the next ordinary assignment pass. Some
workers stopped under attack, so these groups cannot measure the
benefit of cancelling fewer orders. Follow those stops back to
the actual reason. The [earlier handoff test](CLASSIC_MINER_HANDOFF.md)
found that keeping every spare miner busy could cost food.

The progress table contains intervals from the first difference
in the 40 changed seats. The first worker and trip tables track
individuals through their own deadlines. The main scores and job
totals use the last shared sample. All 48 comparisons, including
the eight identical ones, are in the check table.

[All games](results/classic_pace_home_metal_games.csv) ·
[Scores](results/classic_pace_home_metal_result.csv) ·
[Maps](results/classic_pace_home_metal_maps.csv) ·
[Open games](results/classic_pace_home_metal_open.csv) ·
[Effects](results/classic_pace_home_metal_effect.csv) ·
[Seat changes](results/classic_pace_home_metal_seats.csv) ·
[Samples](results/classic_pace_home_metal_samples.csv) ·
[First differences](results/classic_pace_home_metal_change.csv) ·
[Replay checks](results/classic_pace_home_metal_check.csv) ·
[Matched workers](results/classic_pace_home_metal_first.csv) ·
[First orders and deliveries](results/classic_pace_home_metal_trips.csv) ·
[Reassignments](results/classic_pace_home_metal_stops.csv) ·
[Two to thirty minutes](results/classic_pace_home_metal_progress.csv) ·
[Loss checks](results/classic_pace_home_metal_loss.csv) ·
[Civilian jobs](results/classic_pace_home_metal_jobs.csv) ·
[Costs by unit and killer](results/classic_pace_home_metal_cost.csv)

## Extend cover to actual outposts

In game eight follow-up tests the Low-resource opening left a
large difference in metal income. Use the 96 challenge seats on
65301–16, 65401–16 and 65501–16. Each town played `8b98ac7243`
against either `cccb322ebd` or `e01b328c62`. Compare the two
players in the same game here. One Low win, 65502 P2, ended at
minute 54 and cannot enter the 90-minute comparison.

| Start and eventual outcome | Games reaching 90 | Behind in metal at 30 | At 60 | At 90 | Mean miners at 60, ours / theirs |
| --- | ---: | ---: | ---: | ---: | ---: |
| Low win | 21 | 4 | 3 | 1 | 42.0 / 32.5 |
| Low loss | 20 | 14 | 16 | 19 | 31.4 / 40.2 |
| Low open | 6 | 3 | 2 | 4 | 38.0 / 36.3 |
| High win | 25 | 12 | 4 | 3 | 40.1 / 34.1 |
| High loss | 14 | 9 | 12 | 13 | 33.9 / 41.6 |
| High open | 9 | 3 | 5 | 4 | 37.7 / 37.9 |

Each [metal comparison](results/classic_pace_ring_income.csv) is
gold and iron credited during the preceding ten minutes. Count
gatherers from the 60-minute sample. Across the 20 Low losses the
mean land workforce was 106.7 against 112.4 at that time. Over
minutes 40 to 90 those towns lost 31.7 citizens on average to enemy
attacks against 10.1 for the opponent. Losing land can both reduce
income and predict a loss. These figures alone cannot tell us how
much more metal would have saved a town.

### Decision

The guard check used to end 18 tiles from town. A broad regional
enemy warning could close a working mine even when no weapon
threatened its tower. From `16ba1be388` check tower cover through
the existing 40-tile mine search distance for iron and gold.
Keep the 18-tile boundary for quarries.

Require a complete, armed tower that covers the mine. Keep the
recent damage, hostile tower, contact and worker route checks.
Reject an enemy inside ten tiles or weapon range plus two, whichever
is greater. Two or more land threats within 16 tiles of an outpost
now require at least as many fit defenders nearby even without a
town alarm. Hiring, demand and actual orders share the test. An
available slot never guarantees a safe route for a specific worker.

### Selected starts

Match mine and guard reports with the same player and timestamp.
In the first 120 minutes, 54 of the 96 seats had an enemy warning
at a covered mine between 18 and 40 tiles. Reports can repeat for
the same site. Select six starts to test the rule. Replay each through
minute 100 with and without the dispatch change on `8b98ac7243`.
Match beginning commands and checksums. Include 65506 P2, which
never changed. Measure both players from the first command change.

| Change across the five affected games | 10 minutes | 20 minutes | Last paired sample |
| --- | ---: | ---: | ---: |
| Metal deposited | +1,161 | +2,548 | +8,476 |
| Median metal change | +209 | +249 | +629 |
| Spending | −344 | +12,177 | +24,663 |
| Citizens lost | −8 | −22 | −60 |
| Workers alive | +31 | +26 | +62 |
| Army alive | −23 | −4 | −16 |
| Military exchange | +1,500 | +1,655 | −6,465 |
| Adjusted exchange | +2,011 | +3,480 | −474 |

All five gained metal at each checkpoint. The late gains were
concentrated on 65311 P1 and 65515 P1. Both finished a full epoch
ahead of the corresponding controls. In 65515 the town had 46
fewer troops and lost 2,195 in raw exchange relative to its control.
In 65414 it lost nine more citizens. Treat military follow-through
as a separate concern.

Use the first `metal.resume` per worker with five minutes of follow-up
and the nearest report for the same patch ID. Of 46 such orders, 21
went beyond 18 tiles. Nineteen of those workers delivered metal
before another assignment, a total of 437. None died within five
minutes. This is a direct check that the rule can produce useful
trips. Some orders would also have happened later or nearer town.
It cannot directly explain every additional deposit in the table.

The fresh check uses 65701–65716, the same resources and conditions
as the [game eight comparisons](CLASSIC_GAME_8_REMATCHES.md).
Mirror `860e5e41f8` then play each seat once with `16ba1be388`,
keeping the other player fixed. Follow all 48 games to defeat or
minute 300. Keep the Low and High splits alongside the overall result.

[Mine reports by seat](results/classic_pace_ring_opportunities.csv) ·
[First orders](results/classic_pace_ring_checks.csv) ·
[Reopened jobs](results/classic_pace_ring_orders.csv) ·
[Worker trips](results/classic_pace_ring_trips.csv) ·
[Matched outcomes](results/classic_pace_ring_effects.csv) ·
[Dispatch checks](../../tools/classic_ai/dispatch_tests.lua)

## A second look at the first crews

**A working tower can miss a raid.** In the fresh panel, the same 27
citizens lost four lives in the original games and 15 after allowing
an outlying tower to reopen a job. Five whole crews survived and five
whole crews died. The original six-start pilot missed this cost.

### Results on fresh maps

There were 17 wins, 14 losses and one unfinished game in the 32
challenger games. Low went 9–7. High went 8–7 with one at the limit.
Two maps favored the change, one favored the original, and thirteen
tied. Orders changed in 25 seats. Do not infer a win rate improvement
from three maps.

These differences use the last common sample. Average the two seats
on a map before taking the mean and median across the 16 maps. Metal
is iron plus gold. Spending removes growth in unspent stock.

| Change | Mean | Median |
| --- | ---: | ---: |
| Workers on land | −9.7 | −4 |
| Army | −4.1 | 0 |
| Citizens killed on land | +10.9 | +5.8 |
| Metal deposits | +159 | +328 |
| Spent | +335 | −22 |
| Military exchange | −1,324 | +261 |
| Exchange adjusted for economic strength | −873 | +513 |

[Games](results/classic_pace_outpost_guard_games.csv),
[first changes](results/classic_pace_outpost_guard_orders.csv),
[paired samples](results/classic_pace_outpost_guard_cases.csv),
[measurements](results/classic_pace_outpost_guard_measures.csv)
and [overall score](results/classic_pace_outpost_guard_score.csv)
include the seven unchanged seats.

The early cost is easier to see in the [matched windows](results/classic_pace_outpost_guard_effects.csv).
Count from the first different command. At five minutes, the 25 changed
seats had gained 329 metal in total but lost 73 more citizens and used
1,850 fewer resources. At ten minutes the 24 pairs still observable
had 112 fewer workers and 58 fewer troops. The median differences
were −3.5 workers and −0.5 troops. Hiring and the list of available
jobs can change before the first trip. A [job receipt](results/classic_pace_outpost_guard_orders_at_change.csv)
may also refer to an earlier home mine.

### Follow the individual workers

To audit a new log with command and deposit tracing, run

```sh
python3 tools/classic_ai/mine_deliveries.py "$HOME/game-8.log" --player 2 --crews
```

The [reader](../../tools/classic_ai/mine_deliveries.py) selects the
first accepted `metal.resume` per worker in the game. Use `complete=1`
for five minutes of follow-up. The nearest supply report by time gives
the town origin. A renewed gather command for the same target keeps
the job open. A different accepted order closes the delivery window.
First loads may include cargo already carried. `later_credited` counts
repeat loads. A worker can die after changing jobs, so check
`change_ms` and `death_distance_sq` before attributing a death to
mining. Garrison exits are separate. Missing deposit traces or patch
locations leave the corresponding values blank.

| First return | Orders | Delivered | Delivered twice | Metal | Repeat metal | Died | Within six tiles |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| At most 18 tiles from town | 333 | 184 | 101 | 5,436 | 1,957 | 89 | 60 |
| Beyond 18 tiles | 230 | 118 | 63 | 3,371 | 1,214 | 74 | 54 |

In the table, the two columns after orders count workers. Among the
74 outpost deaths, 33 had already received another order. Of the 54
deaths near the deposit, 37 came before any change of job. Nineteen
of the 74 deaths were to ships. Only two of the 74 workers had
delivered a repeat load on the resumed job. These [563 records](results/classic_pace_outpost_guard_workers.csv)
measure exposure after dispatch. The numbers include deaths that
would have happened anyway.

### Compare the same people in the same starting position

Use the first two seconds after the first different command, allowing
one extra AI update (2,048 ms in total). On ten starts that finds
27 outpost workers with five minutes of follow-up. Check their IDs
on the other run, including workers sent to unrelated jobs. Only
one of the four deaths in the original games happened within six
tiles of the mine. In the new games eleven of the 15 deaths did.
The workers delivered 292 metal before and 387 after across all
their jobs. Total deliveries including other resources fell from
412 to 387. The [matched workers](results/classic_pace_outpost_guard_same.csv)
and [instrumented replays](results/classic_pace_outpost_guard_probes.csv)
retain exact command and simulation comparisons.

The [views at dispatch](results/classic_pace_outpost_guard_assignment.csv)
show different failures.

* On 65705 seat two the crew had just lost five iron miners to an
  Imperial Battleship at (34,40). Five seconds later, the dispatch
  check saw a full health tower, no nearby land contact and no local
  defenders. Five replacements walked 22–24 tiles and all died under
  fire from that ship class in 43–81 seconds.
* On 65709 seat two, two visible soldiers were just over ten tiles
  from the deposit. The tower had 4,036 of 4,687 health. Thirteen
  soldiers met the defender check, but only one was idle or on
  patrol. Six replacements died. There was no recent loss of a crew
  at this patch. A rule based on earlier deaths cannot solve this.
* On 65713 seat one four workers survived with three defenders nearby.
  None was idle. Requiring a standing patrol at every site would also
  close useful jobs.

The [pressure survey](results/classic_pace_outpost_guard_pressure.csv)
groups accepted returns by seat, time and patch, through the common
game end. The 274 groups may include the same worker more than once.
It uses the job reported at death and a six-tile radius to find earlier
losses. Among orders within 90 seconds of a pair of mining deaths no
more than a minute apart, 46 of 94 assignments ended with the worker
dead within five minutes or by the end of the log. Keep the useful routes open and test a local
pause after a crew is hit. In a separate test, check whether defenders
actually stay at a contested mine.

The [next two trials](CLASSIC_CREW_SAFETY.md) blocked several
returns. A fixed pause cost metal without reducing losses among
the workers we tracked. Counting only troops on station coincided
with lower losses over twenty minutes. The first affected workers
all survived either way.
