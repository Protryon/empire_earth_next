# When only the first dock fits

On 60924 the [recalled army](CLASSIC_ALARM_RECALL.md) stayed
together through the home alarm. Much later it attacked a better
equipped army. The first thing to fix was in purchasing.

## One of two credits

The player reached Renaissance at 8,489,753 ms. At 8,532,674
Classic found a site for a Dock and ordered two. It paid for the
first. The second could no longer fit. There were 95 reports of
that order waiting without a plot. Reports are sampled about thirty
seconds apart, so the same order can appear many times.

At 8,592,182 the engine still showed one credit of two for Imperial.
The planner recorded the whole request as handled. The opponent
reached Imperial at 9,227,390. At the next sample the town had 171
military units, 39,424 food, 179 gold and 31 iron. It could have
started saving the metals much sooner if it had met the requirement.

Two diagnostic runs kept the original commands, samples and tick
checks through minutes 205 and 191 respectively. Forcing a choice
on land in a third trial ordered two Fortresses. That moved the
Imperial request ahead by 19 minutes 40 seconds but still relied on
a single successful search for both orders.

## Let the planner try again

In `831ccdc078`, `fd37289399` and `871d0abc1b` each building ordered to
meet an age requirement carries the target age and its technology
ID. This applies from Copper in the opening that makes advancement
decisions from town conditions.

* If builders are available and two construction searches both fail
  to find a site, release the unstarted order and its cost. Keep
  orders when the site budget ran out or the turn is over 78% used.
* Reopen a slot when construction discards such an order for another
  reason, including a surplus Temple or an obsolete building.
* At the next ordinary building review for a ready town, start
  after the failed candidate. Skip a Temple that construction would
  discard again. Replace at most the number lost, bounded by the
  engine's live shortfall. Leave the other paid work in place.
* Only the engine gives credit. The town still needs a producer and
  pays the full price of the advance. Ordinary orders, existing
  foundations, the two opening ages and other start modes keep
  their original rules.
* Track the actual foundation by ID. Stop tracking on completion or
  age change. Keep the age and technology on a replacement order if
  a stalled builder abandons the site. If the work disappears before
  completion, reopen that credit without charging the ledger twice.

The [construction tests](../../tools/classic_ai/epoch_site_tests.lua)
exercise the purchase ledger, a partial search, a stale age,
a missing builder, the Temple rule, two lost orders and a credit
earned elsewhere before the retry. They also exercise accepted,
destroyed, stalled and completed foundations.

## The first repair on the same town

| Event on 60924, seat 1 | Previous | Replace the failed order |
| --- | ---: | ---: |
| Start the first Dock, ms | 8,535,752 | 8,535,752 |
| Request Imperial, ms | 10,826,810 | 8,685,548 |
| Reach Imperial, ms | 11,633,873 | 9,485,429 |
| Time behind the other player at Imperial | 40m 06s | 2m 45s |
| Military units at minute 213 | 54 | 114 |
| Own worker deaths after the failed order | 29 | 26 |
| Enemy worker deaths | 60 | 40 |
| Military exchange | −28,445 | −2,915 |
| Gold and iron delivered | 30,740 | 31,958 |

The replacement was a Fortress. It started at 8,637,326. The request
moved ahead by 35 minutes 41 seconds and the actual transition by
35 minutes 48 seconds. The opponent's timing also changed. No
individual engagement or late outcome is a direct measure of the
building fix.

## Selected comparisons


The table above uses the first repair on the older alarm build.
Each replay kept the same map, civilizations and opponent and
changed one Classic seat. The first diagnostic covered 12 seats from five earlier
comparisons chosen for slow advances or multiple building orders.
It handled missing plots. Orders changed on eight seats, always after the first
replacement. Four matched all common records.
Of 13 replacements, ten were Docks. The others were a Siege
Factory, a Fortress and a Stable. The first affected advance was
requested sooner three times, later three times and at the same
instant twice. On 62602 the new request was 4m 01s earlier. On
60910 it was 1m 03s later. Some games ended before the town advanced.

| First repair, eight affected seats | Previous | Trial | Mean change | Median change |
| --- | ---: | ---: | ---: | ---: |
| Worker deaths by ten minutes | 60 | 60 | 0 | 0 |
| Worker deaths by thirty minutes | 333 | 419 | +10.75 | +2.5 |
| Military deaths by thirty minutes | 961 | 926 | −4.38 | −7.5 |
| Military exchange by thirty minutes | −31,245 | −22,940 | +1,038 | +318 |
| Income excluding added stores by thirty minutes | 160,069 | 176,683 | +2,077 | +2,280 |
| Workers at the common end | 473 | 286 | −23.38 | −3.5 |
| Metal delivered to that point | 219,425 | 206,737 | −1,586 | −614 |
| Worker deaths to that point | 1,413 | 1,836 | +52.88 | +54.5 |

The extra worker deaths at thirty minutes include 88 on 60910
alone. At the common end six of eight seats lost more workers.
On 62309 the town reached Renaissance 3m 41s later and ended
the matched window with 108 fewer workers. On 61514 it reached
Renaissance at the same time, reached Imperial sooner, then lost
a game that the reference still had open at the pilot cutoff.
Treat those losses as real costs of the selected runs. The issue
is whether an unstarted order should permanently satisfy a missing
requirement. A different answer to that question can change the
next battle in either direction.

Replaying the three 609 cases with the broader queue removal
handling matched all common checks through the original limits.
Adding the surplus Temple filter changed the search on 60924.
The second Dock was released at 8,538,830. The next search ran
out of probes, the next complete one ordered a Fortress, and
construction began at 8,572,688. The town requested Imperial
at 8,616,806 and reached it at 9,496,715. This cut the gap
to 4m 20s. At the old defeat near minute 286 it still had 122
workers and was one age ahead of the previous result. That run
was open at minute 300.

A separate search for tighter plots also got a request in 8m 51s
sooner on 60910. It failed to reach Imperial before defeat and
lost another 42 workers at the common end. Leave that search
out of this change.

## One credit through a cancellation

On 61714, at 8,633,222 ms, two Dock requests produced three
`build.start` messages in ten seconds. The log explains why.

| Time in ms | Action | Foundation |
| ---: | --- | ---: |
| 8,634,248 | Start at 45,24 | 16781889 |
| 8,640,404 | Cancel at one hit point and retry | 16781889 |
| 8,640,404 | Start at 45,24 | 16781893 |
| 8,643,482 | Cancel at one hit point and retry | 16781893 |
| 8,643,482 | Start on the new order | 16781894 |

The queue paid for a replacement but had lost its connection to the
age. Carry that request through the cancellation. A canceled site
and its successor represent one credit. Waiting through two empty
searches also lets a temporary obstruction clear on the next pass.
On 60924 the two-search replay reproduced the first repair's Fortress
start and Imperial timing.

The extra tables separate the one-search trials with the Temple
filter (`expanded`), the second search (`recheck`) and foundation
tracking (`lifecycle`). They reuse earlier seats. Each row compares
the trial to the original policy on that map. The earlier 61714
trace above is in the `recheck` comparison. The first draft of
foundation tracking failed the cancellation test because it read
the wrong ID. Two runs had already started on that draft. Both finished.
The tables for the corrected behavior use separate replays.

Times are simulated milliseconds. Compare at the common samples
relative to the first reported replacement. A window of 300 means
the last common sample, including shorter runs. Worker deaths here
are citizens killed by the opposing player. Military costs use
the unit price list. Net income counts deposits plus opening stores
less closing stores, including any refunds and other stock changes.

## Follow the actual foundation

On 61714 the corrected replay found an earlier failure. At
6,495,038 ms the build command accepted Dock 16779250 at 45,24.
It disappeared 114 ms later with one hit point and no attacker
in the loss record. At 6,498,116 the planner reopened its slot.
The town requested Middle 10m 43s sooner and got there 7m 38s
sooner. It lost 40 workers in the first half hour instead of 11.
Both runs ended in defeat.

On the 12 original seats with the final rule, 15 replacements
followed failed searches, nine followed lost foundations and one
followed a dropped order with no builder. Thirteen of the 25 were
Docks. Two seats matched every common check and recorded command.
One of those reopened a slot but never changed an order.

Of the ten changed seats, six requested the first affected age
earlier, two later and two at the same time. Both sides completed
that age in five comparisons. Three were earlier with the change,
one was even and one was 18 seconds later. Only the trial got
there on 61506 and 62602. Only the reference got there on 60910.
Neither did on 62601. All these counts use common time.

| Corrected replay, ten changed seats | Previous | Repair | Mean change | Median change |
| --- | ---: | ---: | ---: | ---: |
| Worker deaths in ten minutes | 86 | 75 | −1.1 | −0.5 |
| Soldiers at ten minutes | 1,036 | 895 | −14.1 | −1.5 |
| Worker deaths in thirty minutes | 307 | 381 | +7.4 | +2.5 |
| Soldiers at thirty minutes | 799 | 646 | −15.3 | −7.5 |
| Metal delivered in thirty minutes | 108,276 | 108,455 | +17.9 | +150 |
| Income less added stores in thirty minutes | 210,091 | 233,424 | +2,333 | +2,240 |
| Military exchange in thirty minutes | −34,645 | −29,095 | +555 | +1,083 |
| Worker deaths at the common end | 1,727 | 1,992 | +26.5 | +8.5 |
| Military exchange at the common end | −126,280 | −51,370 | +7,491 | +7,688 |

On 60924 the final replay reproduced the 35m 48s Imperial gain.
At minute 221 the two armies numbered 52 and 128, with an exchange
of −29,190 and +1,330. The trial ended at its time limit. The
reference lost later at minute 286. On 61514 the trial lost while
the reference was still open.

**Keep the construction repair and test the cost of saving earlier.**
Three maps account for 137 of the 141 missing soldiers at ten
minutes. On 60924 the new town held 1,314 gold and 1,963 iron
instead of 49 and 13. On 61506 it held 1,001 and 2,211 instead
of 31 and 111. On 60910 it held 619 and 395 instead of 100 and
90. All three had started saving sooner. On 60910, by thirty
minutes, 101 extra military deaths and 35 extra worker deaths
left that town almost defenseless. Check the home guard during
the reserve separately from whether the building can be placed.

## Evidence

[Control replays](results/classic_pace_qualification_trace.csv) ·
[Queue visits](results/classic_pace_qualification_queue.csv) ·
[Credit samples](results/classic_pace_qualification_credit.csv) ·
[Dock and inland timing](results/classic_pace_qualification_land.csv) ·
[Build log](results/classic_pace_qualification_order.csv) ·
[Selected seats](results/classic_pace_qualification_games.csv) ·
[Orders around the first failure](results/classic_pace_qualification_orders.csv) ·
[Dropped orders](results/classic_pace_qualification_changes.csv) ·
[All stages](results/classic_pace_qualification_ages.csv) ·
[Request and completion changes](results/classic_pace_qualification_timing.csv) ·
[Matched windows](results/classic_pace_qualification_effects.csv) ·
[Paired summaries](results/classic_pace_qualification_summary.csv) ·
[Additional replays](results/classic_pace_qualification_repeat.csv) ·
[Common prefix](results/classic_pace_qualification_matched.csv) ·
[Extended windows](results/classic_pace_qualification_longer.csv) ·
[Tighter sites](results/classic_pace_qualification_tight_games.csv) ·
[Plots and replacements](results/classic_pace_qualification_tight_changes.csv) ·
[Age timing](results/classic_pace_qualification_tight_ages.csv) ·
[Matched effects](results/classic_pace_qualification_tight_effects.csv) ·
[Single search with Temple filter](results/classic_pace_qualification_final_games.csv) ·
[Filtered orders](results/classic_pace_qualification_final_orders.csv) ·
[Replacements](results/classic_pace_qualification_final_changes.csv) ·
[Transitions](results/classic_pace_qualification_final_ages.csv) ·
[Imperial timing](results/classic_pace_qualification_final_timing.csv) ·
[Matched windows](results/classic_pace_qualification_final_effects.csv) ·
[Additional comparisons](results/classic_pace_qualification_more_games.csv) ·
[Reported failures](results/classic_pace_qualification_more_changes.csv) ·
[Complete age history](results/classic_pace_qualification_more_ages.csv) ·
[Times to advance](results/classic_pace_qualification_more_timing.csv) ·
[Short and long effects](results/classic_pace_qualification_more_effects.csv) ·
[Foundations and cancellations](results/classic_pace_qualification_more_foundations.csv) ·
[Corrected paired summaries](results/classic_pace_qualification_lifecycle.csv)

## Fresh comparison

Freeze `871d0abc1b` against `8e95d00ee7` on 62901–62924.
Follow the [paid Classic protocol](CLASSIC_RELEASE_COLUMNS.md)
with PGO, random civilizations, Low, Low, High, High in order.
Play the reference in both seats and then change each seat in turn.
Start in Prehistoric and run through defeat or minute 300. Include
unchanged games, report interruptions, and separate open games.
At matched samples average the two seat changes per map. Report
means, medians, signs and the largest reversals.

Count failed orders by reason, new orders, their starts and lost
foundations. Compare first requests and completed ages. Report
ages reached in only one arm separately. Track worker losses,
military losses, army, metal, net income, raw military exchange and
exchange adjusted for relative production after changes in stores.
