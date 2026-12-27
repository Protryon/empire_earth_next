# What the first army costs Classic

The opening fell behind in Stone. Keeping the ordinary Copper timer
changed the 40-game record from 9 wins, 6 losses and 25 time limits
to 11 wins, 3 losses and 26 time limits. Across the 22 games that
changed, the new player had more soldiers at the common cutoff every
time. See the [paired results](#the-default-decision-over-40-full-games-per-policy)
and [extended games](#checking-the-changed-outcomes).

The old rule was vulnerable just after the first fight. A newly trained party could signal
that the army was big enough to start saving for Copper. If that party
died, the town kept saving even when it could no longer defend its workers.
The same rule also changed which resources the workers pursued. In the
worst examples the army disappeared before the town could pay for Copper.

[Emergency defense in Stone](CLASSIC_STONE_RELIEF.md) measures
how the remaining weak openings respond to extra defenders while
the economy saves for Copper.

## What changed in the first hour

Compare the shared dispatcher with its earlier purchases (`9fcd65dd19`,
dispatch) to the centralized player with relief purchases (`938dd2cb70`,
reliefwave). Both faced the same Classic opponent on the same 16 maps.
The [timeline](results/classic_opening_timeline.csv) starts at game launch.
The deployment count includes members of all departing raid parties, counting
a soldier again on each subsequent raid. Deaths count land citizens killed in combat.

| Minute | Workers | Soldiers alive | Soldiers sent | Our deaths | Enemy deaths |
|---|---:|---:|---:|---:|---:|
| 30 | 50.1 → 50.8 | 10.8 → 11.0 | 5.7 → 4.4 | 1.8 → 1.3 | 1.4 → 0.9 |
| 45 | 88.6 → 79.7 | 17.3 → 12.8 | 22.4 → 13.3 | 4.3 → 6.6 | 12.0 → 7.2 |
| 60 | 97.9 → 96.0 | 35.6 → 35.7 | 60.6 → 42.9 | 12.3 → 17.4 | 24.2 → 12.2 |
| 80 | 130.2 → 129.0 | 38.9 → 42.7 | 99.3 → 74.0 | 20.6 → 27.9 | 39.1 → 27.3 |

Between minutes 30 and 45, reported spending per town fell by 311
on citizens, 368 on troops and 141 on buildings. Spending on advances
rose by 409. That last figure comes from two additional payments in
the window. Reserving resources can prevent a purchase long before
the epoch payment appears in the spending log.

The armies caught up in size by minute 60. The enemy had already
benefited from fewer attacks and had an extra eight workers and five
soldiers by minute 80. An end-of-game military count misses this cost.

### Why it happens

The [first different purchase](CLASSIC_ARCHITECTURE_RESULTS.md#separating-the-opening-from-later-decisions)
was the same settlement or tower about six seconds sooner. That changes
subsequent orders and the shared random sequence. At 30 minutes there
is little evidence of a systematic loss. The more useful decision to
test is when the AI commits to saving.

* The army shortcut predates shared purchasing. Five minutes after
  reaching Stone, a town with at least one soldier per four workers
  could request Copper ahead of schedule. The worker count includes
  fishing boats. Both policies used the shortcut frequently. It fired
  in 11 dispatch games and 12 reliefwave games. The [observed orders](results/classic_opening_triggers.csv)
  reproduced the original ticks through the request in all 32 games.
* A request sets `advancing` and reserves the full cost. A drop in the
  army by itself does not reopen ordinary spending. Exceptions include
  early worker growth up to the Stone threshold of 75 and emergency
  purchases. An unaffordable order and a paid advance are different events.
* On 2961 reliefwave requested Copper at 31:34 with 16 soldiers,
  64 workers including boats, nine food and zero iron. At minute 43 it
  had 80 workers and zero soldiers. Waiting for the normal schedule
  left 94 workers and 16 soldiers at that minute. The town lost no
  buildings by minute 60, down from ten. It paid for Copper 8.3 minutes
  later.
* On 2952 the shortcut fired at 28:17 with 11 soldiers and 41 workers,
  42 food and 29 iron. At 29:04 the target was 14 food gatherers
  and 12 iron miners. Waiting changed the targets to 25 and two.
  At minute 40 food deposited rose from 4,055 to 4,634 and the army
  from one to 18. Copper was paid at 54:40 instead of 59:36. At minute
  80 the seat had 119 workers in Bronze, up from 74 in Copper.

## Separating the opening and the follow-up

Each game branches at the game time when dispatch reached Copper.
At that time the other opening can still be in Stone or already in
Copper. The [original saves](results/classic_architecture_copper_verification.csv)
and the [reverse saves](results/classic_opening_verification.csv)
reproduced all 128,003 and 127,324 checked continuation ticks respectively.
Switching the script inherits the town, assignments, memory and random
state produced by that opening. The opponent keeps its policy.

| Opening | After the switch | Wins | Losses | Time limits |
|---|---|---:|---:|---:|
| dispatch | dispatch | 2 | 2 | 12 |
| dispatch | reliefwave | 4 | 3 | 9 |
| reliefwave | dispatch | 1 | 2 | 13 |
| reliefwave | reliefwave | 2 | 4 | 10 |

For each map, compare the two openings under each follow-up and average
those two differences. Then reverse the roles to estimate the effect
of changing the later policy. The [four games](results/classic_opening_crossover.csv)
share the last available sample before any ends. Outcomes use each game's
own end. The net resource lead is deposits less military, worker and
support losses on our side, minus the same balance for the opponent.

| Change | Mean net lead | Median net lead | Higher / lower |
|---|---:|---:|---:|
| Opening | −11,047 | −2,710 | 8 / 8 |
| Follow-up | −4,142 | −5,613 | 7 / 9 |

On five maps the newer opening did better under both follow-ups.
On eight it did worse under both. Removing the single largest opening
loss still leaves a mean of −6,464. Our own deposits fell by only 369
on average. The opponent deposited 6,275 more and lost 34.3 fewer
citizens. We lost 7.4 more. The earlier [two-game comparison](CLASSIC_ARCHITECTURE_RESULTS.md#where-the-results-changed)
used a later cutoff on some maps, which explains the difference
between −21,193 there and −15,189 here.

We grouped the maps by when each opening requested Copper after
examining the results. The groups identify cases to test. Other decisions
and the random sequence change too.

| Reliefwave request vs dispatch | Maps | Mean opening effect | Median | Higher / lower |
|---|---:|---:|---:|---:|
| More than one minute earlier | 7 | −38,979 | −45,264 | 1 / 6 |
| Within a minute | 3 | +19,894 | +9,741 | 3 / 0 |
| More than one minute later | 6 | +6,070 | +2,423 | 4 / 2 |

## Changing the decision

The [purchase rule](../../data/ai/classic_lua/purchasing.lua) in
`e16bb62c85` keeps the ordinary Copper timetable for Classic's
Prehistoric land opening. Having a first army no longer brings that
one request forward. Enemy catch-up still works. Stone starts,
Deathmatch, other openings and the Bronze and later rules stay as before.
The [focused test](../../tools/classic_ai/copper_timing_tests.lua)
checks the actual scheduling pass, including an outstanding request
and a missing producer.

Another pilot permitted the shortcut when recent income could cover
the shortfall in eight minutes. That version and the ordinary timetable
gave identical tick records through 80 minutes on the seven selected
and eight previously unseen maps. We used the simpler rule for longer
games.

The [budget record](results/classic_opening_budget.csv) measures time
from the first request to the first accepted payment. Time below eight
soldiers uses the same 60 half-minute samples starting at minute 30
on each side. All times in this table are means in game minutes.

| Seat tested | Request | Payment | Saving | Below eight |
|---|---:|---:|---:|---:|
| Earlier requests, reliefwave, 7 | 29.4 → 37.3 | 46.4 → 48.9 | 17.0 → 11.5 | 9.6 → 2.4 |
| Opposite group, dispatch, 6 | 32.4 → 38.7 | 46.5 → 49.0 | 14.1 → 10.4 | 8.4 → 8.4 |
| New maps, returnfire, 8 | 32.7 → 36.2 | 45.4 → 47.4 | 12.7 → 11.2 | 2.9 → 1.4 |

The [selected seven](results/classic_opening_selected_45.csv) gained
9.3 workers and 6.9 troops by minute 45 and [eight troops](results/classic_opening_selected_60.csv)
by minute 60. Six of seven reached Bronze by minute 80 either way.
The [other six](results/classic_opening_older_45.csv) test the older
purchase code where it requested Copper earlier than reliefwave.
The [eight new maps at 45](results/classic_opening_unseen_45.csv)
and [60 minutes](results/classic_opening_unseen_60.csv) use
`36a6b7776c` (returnfire), including the improved response to recalls.

| 80 minutes | Net mean / median | Without best | Raw / relative trade | Our / enemy citizen deaths |
|---|---:|---:|---:|---:|
| [Seven](results/classic_opening_selected_80.csv) | +4,495 / +3,238 | +3,143 | −79 / +348 | −10.1 / +7.9 |
| [Six](results/classic_opening_older_80.csv) | +1,080 / 0 | −1,563 | +1,362 / +1,408 | −8.2 / +8.8 |
| [Eight](results/classic_opening_unseen_80.csv) | +3,114 / 0 | +1,405 | −789 / −359 | −1.3 / +17.3 |

The last two columns give mean changes. The older player won 2956
inside the time limit after the change, despite losing 6,323 in net
lead. On the eight new maps four games changed. All four traded worse
in raw military value. Two killed 58 and 86 more enemy workers.
Six towns reached Bronze by minute 80 before the change and five
after. These samples overlap the full trials below.

## The default decision over 40 full games per policy

We tested `36a6b7776c` against `e16bb62c85`, each in the same seat
against the earlier Classic. The [40 pairs](results/classic_opening_default_40.csv)
include the diagnostic maps. The eight new maps had never been used
to choose this rule. The first 80 minutes of both full runs on each
new map matched the shorter tests across all 90,112 checked ticks.

| Maps | Wins / losses / limits | Mean net lead change | Median | Omit best | Raw / adjusted exchange |
|---|---|---:|---:|---:|---:|
| 2932–2947 | 4/2/10 → 3/1/12 | −626 | 0 | −3,332 | +1,732 / +1,141 |
| 2948–2963, diagnostic | 1/3/12 → 4/1/11 | +26,122 | +6,456 | +19,804 | +5,226 / +8,284 |
| 2964–2971, new | 4/1/3 → 4/1/3 | +9,775 | +1,018 | +4,042 | −1,320 / −109 |
| All | 9/6/25 → 11/3/26 | +12,153 | 0 | +9,365 | +2,519 / +3,748 |

Eighteen pairs had identical tick records. In the 22 pairs that changed,
16 gained net resources and six lost them. The median across those 22
was +11,852. All four changed games on new maps gained net resources.
Wins on 2966 and 2967 came 64.8 and 21.8 minutes sooner. The new group
still traded worse on average and lost half a citizen more per game.

| Across 40 pairs | Old mean | New mean | Change |
|---|---:|---:|---:|
| Our land citizen deaths | 92.70 | 71.53 | −21.18 |
| Enemy land citizen deaths | 141.55 | 162.75 | +21.20 |
| Living workers | 121.18 | 135.50 | +14.33 |
| Soldiers | 80.38 | 114.10 | +33.73 |
| Raids launched | 16.03 | 17.90 | +1.88 |

The new player had a larger army at the last common sample in every
changed pair. That advantage took time. It was also launching more
raids on average. Our total military losses fell by 1,000 in list
prices and enemy losses rose by 1,520. Our deposits rose by 2,801
and the opponent's fell by 4,525. The change cost 0.1 more citizen
deaths by minute 45, then saved 1.4 by minute 80 and 21.2 by the
last common sample.

| When | Troops | Workers | Enemy troops | Enemy citizen deaths | Net lead | At least Copper | At least Bronze |
|---|---:|---:|---:|---:|---:|---:|---:|
| [45 min](results/classic_opening_default_45.csv) | +4.35 | +3.15 | −1.53 | +2.68 | +289 | 12 → 10 | 0 → 0 |
| [60 min](results/classic_opening_default_60.csv) | 0 | +0.10 | −4.30 | +5.10 | +887 | 37 → 38 | 0 → 0 |
| [80 min](results/classic_opening_default_80.csv) | +0.05 | −1.35 | −4.28 | +8.75 | +1,829 | 40 → 40 | 29 → 30 |

The [first-hour audit](results/classic_opening_default_budget.csv) shows
requests moving from minute 33.8 to 38.0, payments from 48.0 to 50.2,
and time below eight soldiers from 7.25 to 4.74 minutes on average.
Time with zero soldiers barely changed, from 0.41 to 0.45 minutes.
Four towns had fewer than eight soldiers at the last sample before
the regular Copper request. The problem of rebuilding under pressure
remains open.

### Checking the changed outcomes

Only seven pairs changed outcome at 180 minutes. We extended their
unfinished side to 240 minutes. Each extension repeated all 12,650
earlier checks. The [extended outcomes](results/classic_opening_extensions.csv)
address these seven cases only. We did not extend games where both
players timed out. Keep the original time limit for the main comparison.

| Map | Previous default | New timer |
|---|---|---|
| 2936 | Lost 132:08 | Lost 187:27 |
| 2944 | Won 149:49 | Won 181:33 |
| 2949 | Open at 240 | Won 138:48 |
| 2950 | Lost 161:41 | Won 226:36 |
| 2952 | Open at 240 | Won 152:18 |
| 2954 | Lost 152:15 | Lost 187:27 |
| 2959 | Won 210:38 | Won 113:45 |

The loss on 2950 became a win. Two losses were delayed, two wins
changed finishing time and two new wins remained open under the
older rule. The identical final times for 2936 and 2954 were checked
against separate logs. The last losses were a Town Center and a
Capitol, respectively.

On 2944 the enemy had four fishing boats, two soldiers and one
building left at minute 180. The game ended when a Royal Battleship
sank the last Bronze Frigate, with all four fishing boats still alive.
On 2959 the previous strategy already had 233 military units to 13
at minute 180. Allowing it to finish changes the interpretation from
an additional victory to a victory almost 97 minutes sooner.

## Varying the draw at the decision

We selected four maps where the order moved. In each repeat the two
policies drew the same number of random numbers immediately before the
first qualifying shortcut. We checked every tick before the marker
against the unmodified game. The marker and first early request had
the same time in each pair. The default scripts take no extra draws.

| Map | Matched checks per replay | Decision, ms | Net change at 80 with 0 / 1 / 5 / 10 draws |
|---|---:|---:|---:|
| 2952 | 1,990 | 1,697,319 | +13,122 / +9,745 / +6,538 / +8,259 |
| 2961 | 2,221 | 1,894,391 | +7,118 / −6,029 / +5,168 / −6,775 |
| 2967 | 1,661 | 1,416,299 | +8,584 / +6,778 / −2,147 / +3,648 |
| 2966 | 2,526 | 2,153,787 | +15,073 / +2,137 / +1,246 / +4,411 |

Across the [12 additional pairs](results/classic_opening_offsets_80.csv)
the net lead improved nine times, by 2,748 on average and 4,030 at
the median. Dropping the best result leaves +2,112. Raw exchange moved
by +67 and income-adjusted exchange by +132. Both gains disappear
without their respective best map and draw. Workers fell by 6.7 and
troops rose by 5.5. Our deposits changed by only +200. The opponent
deposited 1,924 less on average. These are repeated observations on
four selected maps.

In the [same half-hour](results/classic_opening_offsets_budget.csv),
time below eight soldiers fell from 10.8 to 5.0 minutes. On 2952 the
earlier policy never paid for Copper before minute 80 with five extra
draws. On 2961 all three repeats went from about 17 minutes below
eight troops to two, yet two lost ground in net resources. On 2967
each went from zero to nine minutes. Check the economy as well as
army coverage.

## Since shared strategy

All policies here faced the same earlier Classic opponent. Each
comparison uses the last simultaneous sample for its own pair, so
deltas from different tables cannot be added. The [oldest comparison](results/classic_opening_since_architecture.csv)
includes all changes since `a45d2e32fc`. On 32 maps the record went
from 6 wins, 4 losses and 22 time limits to 7, 2 and 23.

| Change since the earlier Classic | Mean | Median | Maps higher |
|---|---:|---:|---:|
| Net resource lead | +8,128 | −4,656 | 15 |
| Our deposits | +2,677 | −1,321 | 15 |
| Raw military exchange | +3,786 | +3,233 | 22 |
| Income-adjusted exchange | +3,468 | +2,122 | 19 |
| Our citizen deaths | −45.8 | −19 | 11 |
| Enemy citizen deaths | +10.1 | +2.5 | 16 |
| Our surviving workers | +7.3 | −8 | 12 |
| Our remaining troops | +13.3 | +11.5 | 20 |
| Enemy troops | −24.6 | −4 | 7 |
| Our lost buildings | −18.4 | −10 | 13 |

Protection and military trades improved more consistently than income.
Removing the largest net gain leaves a mean of +3,757, while 17 maps
still lost ground. On 2952 a loss became a win. On 2958 the net
lead fell by 123,358, including 72,465 fewer deposits on our side.
Both versions ran to the limit on that map.

A [separate comparison with dispatch](results/classic_opening_since_dispatch.csv)
on 2948–2963 went from 2/2/12 to 4/1/11. The mean net lead improved
by 15,370 with 44.4 fewer citizen deaths. The median was −2,346.
Eight maps gained and eight lost. This is the same group where
the investigation began.

## Reproduction

Use [the architecture setup and map lists](CLASSIC_ARCHITECTURE_RESULTS.md#repeat-the-comparison).
Run the eight additional maps with High starting stock on 2964, 2967,
2968 and 2971 and Low on 2965, 2966, 2969 and 2970. Use `returnfire`
as the control seat and `clockfull` for the new defaults. A report
at a fixed time measures the economy then. Its result column still
describes the whole game. Use the same simulator and data for each
pair. Keep the two groups of 16 and the group of eight identifiable.

* For the reverse trials use the [requested times](results/classic_opening_verification.csv)
  from dispatch on both opening policies. Keep each seat's other
  controller fixed. In the dispatch script tree keep the unused
  purchasing and strategy modules from `7066b0eb6e` to reproduce
  the files inherited in the original study. Check the [reverse
  branch alone](results/classic_opening_reversed.csv) with
  `checkpoint_exchange.py`. Run [opening_handoff.py](../../tools/classic_ai/pilots/recovery/opening_handoff.py)
  with an output CSV, `--labels dispatch reliefwave` and one
  `--pair DISPATCH_TO_RELIEFWAVE RELIEFWAVE_TO_DISPATCH` per map.
  Subtract the unchanged continuation from the continuous record to
  recover the opening's cumulative costs. Add them once to the new
  continuation. Use live unit counts from that continuation. Recompute
  both exchange measures from the combined costs.
* For [the pilots](../../tools/classic_ai/pilots/campaign/) use
  `git apply` in separate trees. Apply `watchdispatch` or
  `dispatchclock` to `9fcd65dd19`. Apply `orderwatch`, `fundcopper`
  or `clockcopper` independently to `938dd2cb70`. For the later
  trials `fundcopper` and `clockcopper` also apply to `36a6b7776c`.
  For the draw repeats apply `firstroll1` to that last policy and
  `clockroll1` to the version with `clockcopper`. Change the loop
  count and logged count together for the other offsets.
* Use `dispatch_panel.py --report-only` at 2,700, 3,600 and 4,800
  seconds and at game end. For a panel covering at least an hour
  run [copper_reserve.py](../../tools/classic_ai/pilots/recovery/copper_reserve.py)
  with the runs directory, scored CSV and a new output CSV. A blank
  saving duration means no payment was observed. Counts of deferrals
  are counts of purchase reports mentioning a reserve. A request can
  appear repeatedly. A single report can mention multiple resources.
  For the timeline, sum each reported spending category in
  `cp spend` after 1,800,000 ms through 2,700,000 ms. The Copper
  request is `epoch.advance from=1 to=2`. The successful research
  command with `a=2 b=1` marks payment. The epoch event marks arrival.
