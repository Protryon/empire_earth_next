# Can a wood crew escape a land raid and keep working?

On the [Game 6 map](CLASSIC_GAME_6_REMATCH.md), sending a new
worker to a tree near a fight repeatedly replaced a cutter who
had just died. In the 3-player control, Red lost 26 workers in
one stand to Yellow. Before the first hit Classic could already
see the column. A warning after damage arrived too late for much
of the crew.

## Which orders help?

Take six starts where the old defense lost many cutters. All
began in Prehistoric. Save ahead of the attack and verify the
unchanged continuation against the uninterrupted game. The
[censuses](results/classic_woodline_checkpoints.csv) cover the same 560
game seconds from each save. Counts below sum all six positions.
A worker killed by the opponent on the map counts once, including
when moving. The wood subset uses either the last job or the
current activity. A delivery is a logged resource credit. Workers
in these short censuses include boats.

| Policy | Civilian deaths | Wood subset | Deliveries | Excluding wood | Return orders to individuals |
| --- | ---: | ---: | ---: | ---: | ---: |
| Control | 380 | 216 | 29,548 | 21,073 | 0 |
| Block new jobs after a hit, `grovehold` | 388 | 214 | 29,479 | 21,004 | 0 |
| Also send a crew home after the hit, `grovehome` | 396 | 226 | 29,738 | 21,008 | 18 |
| Block new jobs before impact, `grovequiet` | 376 | 204 | 30,841 | 21,862 | 0 |
| Recall up to six early, `grovesweep` | 295 | 124 | 29,407 | 20,752 | 133 |
| Require a town alarm and skip the hit rule, `grovecore` | 280 | 122 | 29,469 | 20,717 | 166 |
| Leave new jobs open, `groveopen` | 343 | 177 | 29,108 | 20,884 | 222 |
| Limit to 12 per minute, `grovebudget` | 296 | 137 | 29,549 | 20,759 | 110 |
| Check trees and sidestep, `groveturn` | 296 | 131 | 29,412 | 20,742 | 108 |

The uncapped rule saved more workers here. In [six games started
from scratch](results/classic_woodline_pilot.csv), it recalled as
many as 49 people in a minute. The broader `grovesweep` reached 51.
With the limit, the same [first 35 workers](results/classic_woodline_pilot_crews.csv)
lost three to the opponent in ten minutes, down from nine. They
delivered 1,279 wood and 612 other resources, versus 1,560 and 270.
The [first twenty minutes](results/classic_woodline_pilot_windows.csv)
cost 71 civilians, down from 121. Both sides of the comparison
ended in five losses and a timeout. These were selected bad
positions. Look beyond them before drawing conclusions.

## First alarms across 41 starts

Change the tested seat only. In the 25 earlier starts Classic faces
the same frozen opponents as in [the reserve study](CLASSIC_RESERVE_ORDERS.md).
These include the six selected starts. In 16 later games both
players start on the control. Use the common census in each pair.
The 16 maps were already used to study guard orders. They were
new to the wood rule when these games ran.

| Capped return home, `grovebudget` | [Earlier 25](results/classic_woodline_earlier.csv) | [Later 16](results/classic_woodline_later.csv) |
| --- | ---: | ---: |
| Starts with an order change | 19 | 13 |
| First crews, individuals | [112](results/classic_woodline_earlier_crews.csv) | [69](results/classic_woodline_later_crews.csv) |
| First crew combat deaths, ten minutes | 15 → 5 | 15 → 5 |
| First crew deliveries, ten minutes | 6,855 → 6,107 | 4,185 → 3,354 |
| All civilian deaths, ten minutes | [138 → 89](results/classic_woodline_earlier_windows.csv) | [136 → 95](results/classic_woodline_later_windows.csv) |
| All civilian deaths, twenty minutes | 239 → 191 | 220 → 226 |
| Military exchange, twenty minutes | −5,110 → +4,405 | +4,650 → +7,495 |
| Wins / losses / timeouts | 6 / 9 / 10 → 5 / 10 / 10 | 2 / 6 / 8 → 3 / 6 / 7 |
| Workers, mean / median change | −7.3 / 0 | −14.5 / −0.5 |
| Soldiers | +9.2 / 0 | −2.5 / 0 |
| Military exchange | −16 / 0 | +234 / 0 |
| Income-adjusted exchange | −1,707 / 0 | −464 / 0 |
| Lead without wood | −6,091 / 0 | −3,615 / 0 |

The largest increase in civilian losses was 241 on 3947 at the common
census. Both games timed out. In that game Classic sent 243 recalls
to 162 people, at most six per person. On 3923 it sent 282 to 156.
The first 20 minutes there improved from six deaths to none but
the timeout eventually became a loss. On 3931 seat one a win became
a timeout. On 3938 a timeout became a win. Keep the difference
between an effective escape and the later response to pressure
visible in the results.

## The wrong side of the trees

On 3945 seat two at 3,772,353 ms the group at (88,51) could see
spearmen near (81,46). The destination (89,59) was farther from
the attackers. A row of trees at y=52 was directly in the way.
`ai.reach` tests connected land. The coarse `ai.route` returned
the town as the only waypoint. Four citizens walked northwest around
the trees to (85,49) and (84,50) and died in less than 20 seconds.
The two starting at (88,53) reached home. The `woodtrace` observer
reproduced every recorded tick in four short runs.

For [these replays](results/classic_woodline_routes.csv), follow the
original six even when the new order names fewer people. `woodrow`
skipped workers with three trees abreast in the first four tiles of
the walk. `woodshort` also gave a blocked crew a two-tile step away
from the closest visible soldier. The four at (88,51) went east to
(90,51). Keep the alarm at the original site.

| 3945 | Crew deaths at 3 / 10 / 20 minutes | All civilian deaths | Crew deliveries by 20 minutes |
| --- | ---: | ---: | ---: |
| Control | 1 / 1 / 1 | 7 / 17 / 17 | 630 |
| Send home | 4 / 5 / 5 | 4 / 15 / 44 | 90 |
| Step aside | 0 / 0 / 1 | 0 / 7 / 34 | 675 |

This fixes the immediate detour. The town still suffered in the
second ten minutes. Treat the longer attack as a separate defense
problem. On 3946, the twenty-minute civilian count fell from 32
to 19 with the step rule. On 3947 it rose from 15 to 20. On 3939
it fell from four to one. These four maps were chosen for follow-up
after reading their earlier outcomes.

## How long should the reserve wait?

The [second engagements](results/classic_woodline_reserve.csv)
combine `grovebudget` with the [guard variations](CLASSIC_RESERVE_ORDERS.md).
`woodscreen` adds `poststrength`. `woodmarch` adds `postland` instead.
`woodcall` lets guards engage normally if the militia reported
outnumbered workers near home during the last 24 seconds. This
uses the same alarm as the raid planner. Compare civilian deaths
over ten minutes.

| Start, seat | Decision ms | Control | Workers | Reserve | Both | Both with alarm |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 3931, 2 | 8,404,937 | 36 | 33 | 64 | 52 | 28 |
| 3886, 1 | 8,452,646 | 28 | 26 | 59 | 24 | 24 |
| 3925, 2 | 10,158,371 | 25 | 11 | 25 | 18 | 15 |
| 3927, 1 | 5,448,518 | 27 | 28 | 27 | 27 | 27 |

Starting later on 3886 matters. With the save at 8,499,101 ms
the first different order was at 8,500,868 ms. Ten-minute losses
were 21 in control, 57 for the worker rule, 51 with the reserve,
39 together, 45 with the alarm and 19 with `woodmarch`. In the
earlier start the cutters had already begun to move 48 seconds
before that decision. Never credit that earlier order to the
later reserve.


In [six full starts](results/classic_woodline_alarm.csv)
`woodcall` changed one win and one loss into timeouts. The
[first ten minutes](results/classic_woodline_alarm_windows.csv)
cost 32 civilians versus 35 and military exchange improved from
−670 to +2,390. At the common end census the mean change in the
lead excluding wood was −10,878 and the median was −8,068.
This comparison includes both the worker and the reserve change.

## Following the short step through full games

A cleaned up version `groveturn` batches tree lookups and logs
the destination and the kind of move. It matched all recorded
simulation samples of `woodshort` in the six heavy raids and the
four route replays. It skips individuals with a solid row of trees
on the initial walk. For a blocked crew it checks a local step away
from the closest visible attacker. At most six workers go at once.
They cannot move again under this rule for sixty seconds. Do not
assign fresh wood jobs within ten tiles for thirty seconds.

| Step on blocked paths | [Earlier 25](results/classic_woodline_step_early.csv) | [Later 16](results/classic_woodline_step_late.csv) |
| --- | ---: | ---: |
| Starts with an order change | 19 | 13 |
| First crews, individuals | [104](results/classic_woodline_step_early_crews.csv) | [62](results/classic_woodline_step_late_crews.csv) |
| First crew combat deaths, ten minutes | 11 → 7 | 13 → 2 |
| First crew deliveries, ten minutes | 6,525 → 5,831 | 3,728 → 2,983 |
| All civilian deaths, ten minutes | [138 → 103](results/classic_woodline_step_early_windows.csv) | [136 → 90](results/classic_woodline_step_late_windows.csv) |
| All civilian deaths, twenty minutes | 237 → 246 | 220 → 227 |
| Military exchange, twenty minutes | −2,855 → +640 | +4,650 → +2,955 |
| Wins / losses / timeouts | 6 / 9 / 10 → 6 / 12 / 7 | 2 / 6 / 8 → 3 / 8 / 5 |
| Workers, mean / median change | −13.6 / 0 | −23.8 / −9 |
| Soldiers | −0.2 / 0 | −6.3 / −1 |
| Military exchange | −978 / −540 | −1,043 / 0 |
| Income-adjusted exchange | −2,571 / −1,270 | −1,979 / 0 |
| Lead without wood | −7,240 / 0 | −5,131 / −328 |

The first orders can start at different times and include different
people. Each candidate has its own paired control for the same
people and window. One early worker went off map. The ten-minute
civilian gains disappear by twenty minutes. Across all the games
this version gave 3,661 instructions to individual cutters, including
one worker who received ten. A one-minute limit still allows a lot of
interruptions in a long battle. Keep these two broad rules as
experiments. A smaller intervention should preserve a safe short walk
without repeatedly emptying the woods.

## Do fewer calls solve the problem?

Test eight thresholds on [the same six heavy
attacks](results/classic_woodline_small.csv). Apply each patch to
`groveturn`. Count visible armed enemies around the exposed cutter
and friendly soldiers within eight tiles. Leave the crew in place
when the number of guards times the stated factor is at least the
enemy count. The limit counts individuals over a rolling minute.
When the trees block the route, either sidestep or skip the move.

| Policy | Enemies within tiles | Guard factor | Limit | Sidestep | Civilian deaths | Wood subset | Calls to individuals | Deposits excluding wood |
| --- | --- | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| Control | | | | | 380 | 216 | 0 | 21,073 |
| `woodfence` | 8 within 8 | 3 | 6 | No | 377 | 194 | 34 | 20,480 |
| `woodnook` | 6 within 8 | 3 | 6 | Yes | 369 | 185 | 44 | 20,779 |
| `woodcompact` | 8 within 10 | 3 | 12 | No | 375 | 214 | 67 | 21,818 |
| `woodsave` | 10 within 11 | 4 | 12 | Yes | 339 | 153 | 108 | 22,146 |
| `woodstill` | 10 within 11 | 4 | 12 | No | 368 | 195 | 95 | 21,672 |
| `leaflimit` | 10 within 11 | 4 | 6 | Yes | 351 | 183 | 68 | 21,565 |
| `leafpress` | 8 within 11 | 4 | 12 | Yes | 288 | 114 | 114 | 21,971 |
| `leaflight` | 6 within 11 | 3 | 6 | Yes | 299 | 144 | 91 | 21,928 |

Try the two thresholds with the same guard factor and a short
step on [four more saved starts](results/classic_woodline_thresholds.csv).
Track the original 24 people, including those left at work.
In ten minutes six died on the control, one with `woodsave` and
none with `leafpress`. The same workers delivered 1,680, 1,280 and
1,287 resources. Total civilian deaths fell from 47 to 31 and 18.
There were 19, 26 and 20 buildings lost. Use 3945 seat two, 3946
seat one, 3947 seat two and 3939 seat two. Request saves at
3,720,000, 5,200,000, 4,310,000 and 3,110,000 ms. Start counting
at the recorded `at_ms` on each map.

### The first wave and the next hour

Use `leafpress` in full games. The [earlier](results/classic_woodline_heavy_early_crews.csv)
and [later](results/classic_woodline_heavy_late_crews.csv) first
crews comprise 148 people over 30 starts. In ten minutes deaths
in the first crews fell from 31 to 15. The crews delivered
4,152 wood and 3,117 other resources, compared with 8,099 and
743. In the same ten minutes wood workers lost across the whole
town fell from 78 to 26. See the [Game 6
rematch](CLASSIC_DARK_BALANCE.md#back-on-the-playtest-map)
for Red's recovery and what happened after adding the gold rule.

| Full games | [Earlier 25](results/classic_woodline_heavy_early.csv) | [Later 16](results/classic_woodline_heavy_late.csv) |
| --- | ---: | ---: |
| Civilian deaths, ten minutes | [164 → 144](results/classic_woodline_heavy_early_windows.csv) | [135 → 67](results/classic_woodline_heavy_late_windows.csv) |
| Civilian deaths, twenty minutes | 348 → 303 | 212 → 173 |
| Military exchange, twenty minutes | −12,025 → −11,055 | +8,205 → −2,490 |
| Wins / losses / timeouts | 6 / 9 / 10 → 6 / 11 / 8 | 2 / 6 / 8 → 2 / 9 / 5 |
| Workers, mean / median change | −7.2 / 0 | −20.4 / −3.5 |
| Soldiers | +5.4 / 0 | −4 / −0.5 |
| Military exchange | −1,643 / 0 | −2,456 / −108 |
| Income-adjusted exchange | −3,054 / 0 | −5,349 / −906 |
| Lead without wood | −4,709 / 0 | −15,690 / −10,435 |

Follow [the same 25 pairs](results/classic_woodline_heavy_hour.csv)
with observations for an hour after the first call. Each row is
the change since just before the call on the trial minus the
corresponding change on the control. Use the latest census at
or before each boundary. Half an hour in, the towns together
had 91 more workers, 188 more soldiers and 7,571 more resources
delivered. Wood alone was up 10,439. By an hour the towns had
160 fewer workers, 21 fewer soldiers and 36,666 fewer resources,
including 23,759 less food. Attributing the whole later decline
to the initial recall would miss the change in battles.

Five timeouts became losses. On those starts the towns issued
between 87 and 278 recalls to individuals. Across all 41 the
total was 2,659. Keep `leafpress` experimental. The immediate
rescue works, but one worker still received ten recalls. A limit
per minute lets the same crew leave over and over during a siege.

### One or two crews per home alarm

Apply `leafone` or `leafwave` to `leafpress`. Reset the count only
when the dispatcher clears the alarm. Keep the limit per minute.
In [the original six fights](results/classic_woodline_per_alarm.csv)
one crew reduced calls from 114 to 31. It cost 326 civilian deaths
against 380 on the control and 288 without the per-alarm limit.
Two crews made 61 calls and cost 337 deaths. One crew had the
best total deposits at 32,128, with 21,991 excluding wood.

Use [the gold change](CLASSIC_DARK_BALANCE.md) in both scripts
for the next [six full games](results/classic_woodline_once.csv).
`mintfull` is the released control at `5fa4b0bfbd`. `leafbank` adds
the one-crew rule. Include the five timeouts lost by `leafpress`
and 3886, its busiest start. This is a test of known failures.
All [22 first crew members](results/classic_woodline_once_crews.csv)
would have survived the next ten minutes on the control. One died
after moving. Their deliveries fell from 1,560 to 1,062. For the
whole town, [civilian deaths](results/classic_woodline_once_windows.csv)
fell from 31 to 26 after ten minutes but rose from 56 to 71 after
twenty. There were still 299 calls, with up to five per person.
The control lost one and timed out in five. The trial lost three
and timed out in three. All six had fewer workers at the common
census. Reducing repeat calls still leaves an important decision
at the first alarm. Which cutters are actually at risk?

## Reproduce

Use the [PGO setup](CLASSIC_INLAND_WOOD.md) with simulator SHA-256
`486039842f89a740b761cbdb3b49504b10b1604477ed291a9664790f18651786`.
Use `EE_AI_EXP=deposits,spending`, the default local spear preset,
Prehistoric start and high resources for seeds congruent to 0 or 3
modulo 4, low otherwise. Start with the Lua at `095941365e` as
`midflight`. In the frozen stage each overlay supplied the three
artillery entries now present in `lib.tactics`. Keep the
[earlier panel](results/classic_woodline_earlier.csv) seat pairs.
The incumbent scripts through 3919, 3920–3927 and 3928–3935 match
`ec91d51c01`, `210bd193f0` and `1933a43cd4`, respectively.
For 3936–3951 use `midflight` on both sides as `mirrorhold` and
change seat one on even seeds or two on odd seeds. Run full games
through victory or 12,600 seconds. Include unchanged pairs when
calculating full-game means and medians.

For the six heavy raids use the following shorter games. Use
[local_duel.py](../../tools/classic_ai/local_duel.py) with the
incumbent and control overlays and verify the continuation before
changing one seat with [local_trial.py](../../tools/classic_ai/local_trial.py).
The first different order can come later than the save. Use time
on the simulation clock throughout.

| Seed | Seat | Requested save ms | End seconds |
| ---: | ---: | ---: | ---: |
| 3883 | 2 | 9270000 | 9841 |
| 3928 | 2 | 6250000 | 6821 |
| 3932 | 2 | 9190000 | 9761 |
| 3877 | 2 | 10830000 | 11401 |
| 3886 | 1 | 9000000 | 9571 |
| 3934 | 2 | 6430000 | 7001 |

For the four second engagements, the later start on 3886 and the
four route checks, use the following inputs in that order.

| Seed | Seat | Requested save ms | End seconds |
| ---: | ---: | ---: | ---: |
| 3886 | 1 | 8450000 | 9151 |
| 3931 | 2 | 8350000 | 9051 |
| 3925 | 2 | 10110000 | 10809 |
| 3927 | 1 | 5400000 | 6099 |
| 3886 | 1 | 8499000 | 9151 |
| 3945 | 2 | 3720000 | 5001 |
| 3947 | 2 | 4310000 | 5601 |
| 3946 | 1 | 5200000 | 6501 |
| 3939 | 2 | 3110000 | 4401 |

```sh
python3 tools/classic_ai/local_duel.py "$control" --data "$data" --exe "$exe" \
  --incumbent "$incumbent" --candidate "$midflight" --candidate-seat 2 \
  --seed 3928 --resources high --seconds 6821 --verify-save-at-ms 6250000
python3 tools/classic_ai/local_trial.py "$trial" --source "$control" \
  --exe "$exe" --data "$data" --incumbent "$incumbent" --control "$midflight" \
  --at-ms 6250000 --candidate-seat 2 --candidate "$groveturn"
```

The [campaign patches](../../tools/classic_ai/pilots/campaign/)
can be applied with `git apply` to disposable copies. Start
`grovebudget`, `groveturn` or `grovehold` directly from the
control. Use these chains to reconstruct the other variants.
Branches on the same line after the arrow are alternatives.

- `grovehold` → `grovehome`, `groveearly`
- `grovehome` → `groveback`, `grovefast`
- `groveearly` → `grovefar`, `grovesweep`
- `grovesweep` → `grovealert`, `groverest`, `grovewide`, `grovequiet`
- `groverest` → `grovecore`
- `grovecore` → `groveopen`, `grovetight`, `grovelimit`, `grove18`, `groveslow`
- `grove18` → `grove12`, `grovehalf`
- `grovebudget` → `groveextra`, `woodback`, `woodstep`, `woodtrace`
- `woodscreen` → `woodcall`, `woodcrew`, `woodreach`
- `woodstep` → `woodpath`
- `woodpath` → `woodrow`
- `woodrow` → `woodshort`, `woodstay`
- `woodshort` → `woodhop`

For `woodscreen` and `woodmarch` apply `grovebudget` over
`poststrength` or `postland` from [the reserve
study](CLASSIC_RESERVE_ORDERS.md). Use
[screened_guns.py](../../tools/classic_ai/pilots/recovery/screened_guns.py)
with `--changed dispatch.lua militia.lua` for the worker trials,
adding the changed group and army scripts for the joint trials.
On full games use [dispatch_panel.py](../../tools/classic_ai/dispatch_panel.py)
for common censuses. Pass the run directory, new output CSV and
paired panel CSVs to [woodline_alerts.py](../../tools/classic_ai/pilots/recovery/woodline_alerts.py)
and [defense_reach.py](../../tools/classic_ai/pilots/recovery/defense_reach.py).
The first checks accepted moves against the ordered selection
digest, destination, timing and crew size, and follows those same
IDs on both sides. The second measures the fight around the first
order change. Treat raw exchange as the tactical result. The
income adjustment discounts wood that remains in storage.

## A second crew at the same trees

A single stand can hold well over six cutters. In 64419 P2, 18 were
working within four tiles of the alarm. There were 42 enemies in the
report. The first six got orders to return home. Another six close
enough to be hit all died within 90 seconds.

Keep the existing trigger, local guard check, path check and per-worker
cooldown. For a clear trip home, take up to six **additional** woodcutters
from that same four-tile search. Each extra worker must be within two
tiles of an attacker's weapon range. If the direct path is blocked,
the short sidestep is still limited to six. This leaves other stands,
farms and mines alone.

### Follow the same people

Replay [26 selected seats](results/classic_pace_grove_starts.csv)
from Prehistoric, keeping the original opponent. The table records
the policy before adding the crew rule at each revision. Seven
command streams stayed the same. For the other 19, match the first
changed move to the earlier move at the same time, wood stand and
destination. Check the accepted receipt, selection digest, IDs and
count. All 114 original cutters still got the move. Another 75 joined.
[First crews and local outcomes](results/classic_pace_grove_crew.csv)
follow these exact IDs on both sides. Losses count land workers
killed by an opponent.

| After order | Additional cutters | First six | Within ten tiles | Whole town |
| --- | ---: | ---: | ---: | ---: |
| 30 s | 12 → 0 | 0 → 1 | 48 → 35 | 56 → 42 |
| 90 s | 19 → 0 | 0 → 2 | 84 → 63 | 116 → 78 |
| 3 min | 20 → 0 | 3 → 2 | 112 → 90 | 155 → 112 |
| 5 min | 21 → 4 | 3 → 7 | 144 → 113 | 194 → 150 |

The area and town include people outside either crew. Do not add the
columns. The extra people lost work time. In 90 seconds their wood
deposits fell from 570 to 110. By five minutes both crews together
had delivered 3,799 → 3,702 wood and 4,377 → 4,216 of all resources.
Workers with at least two deliveries rose from 99 to 112. A single
delivery can come from wood they already carried at the alarm.

### Keep the collapses in the report

In [town outcomes](results/classic_pace_grove_towns.csv) and the
[paired summary](results/classic_pace_grove_means.csv), fewer
workers died over ten minutes (302 → 242 in 19 pairs) and twenty
minutes (510 → 473 in 18). At the common end, the **median change
was one fewer death, the total was 308 more**. The 300 label here
means the earlier end of each replay, no later than minute 130.
It covers 19 to 66 minutes after the order. Raw military exchange
fell by 38,180 and adjusted exchange by 34,926 in total.

Two large losses explain the reversal. In 64419 P2, workers killed
in the first five minutes fell from 23 to 13. By the end, 174 more
had died. In 64505 P1 the figures were 5 to 3 initially and 195
extra deaths by the end. Keep both in the totals. A safer first
move does not make the subsequent defense reliable. The orders and
battles diverge after the first move, so the late outcomes do not
identify a cause on their own.

### Sixteen fresh maps

Ran seeds 65201–65216 from Prehistoric on Small Continental. Resource
settings alternate in blocks, with High on remainders zero and three
modulo four, Low otherwise. One Classic mirror and the trial in both
seats against the same predecessor gave [48 games](results/classic_pace_grove_games.csv).
No exclusions. The two scripts were `1a48628f5f` and `a4178e9b7b`
(the militia change from `adb2298451` alone on that predecessor).
Used the archived PGO simulator `ee-sim-quote274` with deposits and
spending traces, SHA-256
`aa654b35d77bbe72fb9b62eef90171a29b61251f625cd7cd2228f33f1eac9764`.

Eight of 32 [paired seats](results/classic_pace_grove_effects.csv)
changed. All eight first changed a move home from the trees. Tracking
the same people, deaths fell from 9 to 0 in a minute, 18 to 5 in five
minutes and 22 to 14 in ten. The five-minute cost was 315 wood
(1,320 → 1,005). Other deliveries rose from 151 to 219. Across those
[towns](results/classic_pace_grove_decisions.csv) the ten-minute total
was two fewer worker deaths, 563 more nonwood delivered and 6,145 less
military exchange.

| At minute | Wins | Losses | Still playing | Maps up / level / down |
| ---: | ---: | ---: | ---: | ---: |
| 150 | 7 | 7 | 18 | 1 / 14 / 1 |
| 210 | 11 | 10 | 11 | 2 / 13 / 1 |
| 300 | 13 | 13 | 6 | 0 / 16 / 0 |

[Outcomes](results/classic_pace_grove_outcomes.csv) tied on every
map by the cap. The [mean changes](results/classic_pace_grove_summary.csv)
included 20.1 fewer land worker deaths, 5.2 more workers, 3.5 more
soldiers, 683 more metal, 734 more resources used and 1,356 more
military exchange. Adjusting for the economy and discounting stored
resources gave +1,515. All these medians were zero. Keep the rescue
for its repeatable effect on the exposed workers. The wider defense
still needs work.

To reproduce the match counts, run `python3 tools/classic_ai/release_panel.py`
with `--read docs/Ai/results/classic_pace_grove_games.csv` and
`--effects docs/Ai/results/classic_pace_grove_effects.csv`.
