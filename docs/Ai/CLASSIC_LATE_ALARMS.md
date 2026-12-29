# Spending the next age reserve under attack

Keep the [Copper response](CLASSIC_COPPER_ALARMS.md) and the ordinary
standing army. Extending the emergency override through Industrial
bought time in some losing positions. It also emptied the treasury
in fights that a few extra soldiers could not reverse.

## What changes

When an enemy is attacking home and stronger than the army,
[the trial](../../tools/classic_ai/pilots/campaign/latealarm.patch)
allows the Copper relief order in later ages through Industrial.
The rule applies to the jobs economy with at least twelve workers,
a full reserve for the next age and fewer than 24 troops including
paid land recruits. It first tries an existing request whose cost
can be replaced by the time the limiting resource is ready. Then
it considers a substitute. Below six, an existing request can draw
on the scarce resource. Each intervention uses one idle producer
and protects enough food for two citizens.

On 3886, at minute 140, the army had 14 soldiers instead of five.
Ten minutes later both gold and iron were unstaffed and the army
was gone. On 3885 a loss became a time limit. The last regular
samples showed zero land workers and one soldier in **both**
versions. The enemy finished with 204 and 206 workers respectively.

## Did the defense hold?

[Main comparisons](results/classic_late_alarms.csv) have separate
fields for each player's last regular sample. The `finish_` and
`enemy_finish_` values can come after the paired cutoff. Keep all
economic and casualty comparisons at the earlier shared sample.

| Change per start | First 16 | Both seats on eight further maps | All 32 |
| --- | ---: | ---: | ---: |
| Civilian combat deaths | −3.6 | +2.9 | −0.3 |
| Workers | +2.1 | +1.7 | +1.9 |
| Army | −0.2 | −1.6 | −0.9 |
| Military exchange | −43 | −111 | −77 |
| Exchange adjusted for income less stored wood | +70 | −633 | −281 |
| Lead excluding stored wood | +1,641 | −1,262 | +189 |
| Lead excluding wood | +1,193 | −629 | +282 |

All pooled medians were zero. Seventeen games had no change.
Excluding the largest gain in lead without wood leaves an average
of −243. The only change of result was on 3885. Eleven wins,
twelve losses and nine time limits became eleven of each decisive
result and ten limits.

[Ten minutes after the first difference](results/classic_late_alarm_windows.csv)
in the eight affected games on the first panel, military exchange
had improved by 1,900, with 17 more civilian deaths. In the seven
affected fresh seats it fell by 4,110 and civilian deaths rose by
two. Both effects include the rest of the battlefield.

Of the 15 affected starts, nine never reached another age in
either version. The first sample in the next age came four minutes
later on 3884, one minute later on 3926 seat one and 10½ minutes
later on 3927 seat one. On 3927 seat two only the control made
it. The change accelerated 3920 seat one by 15 minutes and 3925
seat two by four minutes. The latter lost 157 more civilians.

Raising the last resort to twelve soldiers when pressure exceeds
twice army strength and the next age is at least two minutes away
did little. In [four replays](results/classic_late_alarm_spending.csv)
the mean change in raw exchange against the original went from
+128 to −469. The [first ten minutes](results/classic_late_alarm_spending_windows.csv)
cost one more civilian and 110 more in exchange than the six-soldier
version.

## Reproduce

Use both [town pressure schedules](CLASSIC_RELIEF_POSTS.md) with
the same opponents and the control at `7fff29b408`. Apply
`latealarm` as the trial (`alarmswap` on the second panel).
Apply [alarmbridge](../../tools/classic_ai/pilots/campaign/alarmbridge.patch)
on top for the four replays on 3877, 3883, 3885 and 3886.
The [distance report](../../tools/classic_ai/pilots/recovery/defense_reach.py)
sets the time windows. Compare the first subsequent 30-second
economy sample above `sampled_epoch` in the same seat.

## Six land defenders through Industrial

In the [worker comparison](CLASSIC_RELEASE_WORKERS.md#when-did-purchases-actually-stop), the first reserve pause on 51002
player two with ten recent losses began at 123 minutes. The census
listed eight units besides workers and buildings. The AI saw only
**one armed land unit**, with strength 3,870 against 193,180
near town. During the next two minutes the town paid for citizens
while a full age reserve held up other orders. In the ten minutes
after that pause the town lost 85 workers. A link between the
pause and the collapse needs a replay. The enemy already had
longswords and trebuchets against a Bronze town.

Test `5223479f19` against `0d2064827f` in the same seat with
the same opponent as the worker comparison. Keep Copper as it is.
From Bronze through Industrial, require an active advance, the full
reserve, a home alarm, higher threat strength than land strength
and fewer than six armed land troops plus paid trainees. Leave
two citizens' food and use a free producer. First try the existing
relief. Only an existing **defense** request may use the new
exception. Reuse the emergency payment and accounting path.

Use 51002 seat two as a development case through minute 146.
Also check 51013 seat two through minute 195, where a long pause
began with 23 land units, and 51018 seat two through minute 110,
where the town went to Dark earlier. Include unchanged games.
Keep the PGO executable, map, civilizations, grants and all other
script files fixed. Check every earlier command and every
simulation check before the changed order. Repeat with callback
metering and require identical checks, commands and outcomes.
Look for a paid land defender before the collapse. Count the
price, military strength, worker deaths, actual hiring and age
progress over the next five, ten and twenty minutes when the
recordings last that long. Check the original collapse interval
even if an earlier order changed. This small selected test
cannot establish a win rate or justify a default by itself.

### What happened on 51002

The town needed more help than six defenders could provide.
Keep the ordinary reserve policy. On this one start the trial
bought defenders sooner and preserved more workers for ten
minutes. It could not prevent the loss of the workforce. Neither
version got past Bronze during observation.

The first difference came at 6,923,393 ms, about 7.6 minutes
before the original pause. The AI placed an accepted order
for a phalanx costing 30 food and 30 iron. Through minute 146
the exception funded four phalanxes and two spear cavalry at
a total list price of 480. Three were ordered before the
original pause. The other three came after the next ten minutes
of fighting. No other request on the two control starts used
this exception.

| Clock and outcome | Ordinary reserve | Six defenders |
| --- | ---: | ---: |
| First five minutes after the order, worker deaths | 24 | 19 |
| First ten minutes, worker deaths | 33 | 27 |
| First twenty minutes, worker deaths | 121 | 135 |
| End of the original pause, armed land units | 4 | 9 |
| End of the pause, land workers | 63 | 62 |
| Ten minutes after the pause, armed land units | 0 | 1 |
| Ten minutes after the pause, land workers | 22 | 21 |
| Combat deaths of workers in those ten minutes | 85 | 106 |
| Civilian training orders in units | 50 | 71 |
| Deliveries excluding wood | 2,614 | 2,055 |
| Military exchange at list prices | +200 | +1,190 |
| Twenty minutes after the pause, land workers | 2 | 3 |

The two sets of windows overlap. The second clock starts at
7,500,005 ms in **both** games, regardless of the trial's
purchase history. The apparent gain in military exchange did
little for the town. Of the 106 workers killed by enemies, 78
died within a recorded distance of ten from town and 78 were
killed by longswords. These counts overlap.

#### Training at threatened centers

An [observer](../../tools/classic_ai/pilots/recovery/worker_exits.patch)
recorded all producers at purchase time and the actual creation
events. The observer reads both the fast callback and the fresh
events collected by strategy. Reading only the first missed
eight recruits killed in the trial during the collapse. Rerunning
both policies with the observer reproduced all 10,264 checks
per game and the 15,834 and 17,511 commands respectively.
Only the player under study was instrumented.

| From minute 125 through 135 | Ordinary reserve | Six defenders |
| --- | ---: | ---: |
| Hires ordered near a visible armed enemy | 36 of 50 | 63 of 71 |
| Hires ordered with all centers exposed | 29 | 40 |
| Maximum extra hires that could switch centers in the last partial round | 1 | 2 |
| New recruits observed | 43 | 65 |
| Recruits killed by the end of this interval | 37 | 51 |
| Of those, killed before a delivery | 33 | 51 |
| New recruits with an armed enemy nearby at first observation | 28 | 55 |
| Of those, killed within a minute of creation | 21 | 36 |
| First seen clear, then killed within a minute | 3 of 15 | 1 of 10 |
| All new recruits killed within five minutes, before a delivery | 33 | 52 |
| New recruits making a delivery within five minutes | 5 | 10 |
| Resources delivered within five minutes of creation | 105 | 201 |

The first rows count places in paid orders. Completed training
can cross either end of the observation interval. The final
five rows follow each actual recruit for a fixed time from
creation, even when that goes past minute 135. All have five
minutes of observation. The three off-map removals in the trial
are excluded from combat deaths. A recruit who delivers just
before entering a building gets credit for that delivery.

[Orders](results/classic_worker_release_batches.csv) list
producers, queue lengths and counts of visible armed enemies
within eight tiles of each center, in the order considered.
The same radius applies at the worker's first observed position
in [the recruit table](results/classic_worker_release_births.csv).
The `died` and `paid` fields end with the common interval.
Suffixes `_1` and `_5` use time since creation. The
`died_before_first` field uses five minutes.

The [current check](CLASSIC_HIRING_CENTERS.md) already prefers
an unexposed spare idle building for a small order. Many of
these orders were for ten. A quiet building in a full round
is already training workers. Even allowing a swap at equal speed
for the final incomplete round moves very few orders. Moving
all ten to the same exit would create a long queue. A better
question is how to keep one production area defended while
the town can still field a force.

See the [trial patch](../../tools/classic_ai/pilots/recovery/last_guard.patch)
and [paired windows](results/classic_worker_release_alarms.csv).
Prefix `a` denotes the original and `b` the trial. The events
`order`, `pause` and `after` start at the first changed purchase,
the start of the original pause and its end respectively. Zero
minutes gives a snapshot. Armed land counts use the latest AI
report no more than 61 seconds old. The worker census excludes
fishing boats. Monetary totals are resource units.

### Follow-up during the longer games

The remaining worker starts include another town that had an
active alert with fewer than six land units on starting a pause.
On 51026 seat two at 15,150,887 ms, five troops had strength
74,945 facing 280,492, after 35 recent worker losses. Replay
the same reserve trial through minute 276. Look at this one
separately from the first three starts. Use the same trace checks,
first order, original pause and recovery windows. Keep a quiet
result if there is no eligible request. Also check why this town
paid for no citizens during the pause despite more than 7,000
food.

### Why hiring stopped on 51026

The reserve exception made no change on 51026, just as on
51013 and 51018. All four replays reproduced their simulation
checks (51,089) and commands (79,228) under metering. The largest
strategy and fast callbacks used 1,185,692 and 128,840
instructions respectively. The only first difference was the
paid phalanx on 51002 after 11,263 identical commands.

The last citizen purchase on 51026 before the long gap came at
14,675,849 ms. The next one came at 16,434,413 ms. This was
29 minutes and 19 seconds without buying a citizen. The town
could still afford to train them.

* Dispatch kept the army at home and the planned attack overdue.
  The ordinary purchasing rule checks how much time remains
  before the next attack. Ordinary hires were disabled in 346
  of the 351 [observations](results/classic_worker_release_idle.csv)
  during that interval.
* In 248 observations the town lacked at least twenty workers.
  In every one of those samples the land army was below sixteen.
  The [emergency rule](CLASSIC_LABOR_RECOVERY.md) kept the food
  for defense. Food never fell below 6,843 and there were at
  least four idle centers clear of visible armed enemies within
  eight tiles at every reading.
* At 16,434,413 ms the defense alarm cleared with only two troops.
  The town logged `labor.priority gap=72 army=2` and paid for one
  citizen on that same tick. That timing makes the interaction
  between the attack clock and the defense minimum worth testing
  separately from age savings.

To reproduce, repeat the worker comparison's 51026 player two
through minute 276. Apply [the hiring observer](../../tools/classic_ai/pilots/recovery/hiring_gap.patch)
to `0d2064827f`. For the creation events, also use only the
`main.lua` and `strategy.lua` sections of the
[exit observer](../../tools/classic_ai/pilots/recovery/worker_exits.patch)
with the start time changed from 6,750,000 to 14,300,000 ms.
The recording matched all 19,386 simulation checks and 30,954
orders. Observations are about five seconds apart. A negative
`pause` means the planned attack is overdue, in milliseconds.
`workers` and `target` both include fishing boats. `paid` counts
workers in training, `slots` is the remaining population space
after allowing for all training, and `clear` counts idle
centers with no armed enemy seen in that radius.
