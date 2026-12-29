# When can Classic replace missing citizens?

On 3951 in Copper at 68:00.846, the town needed 34 workers,
had 1,234 food and two idle training sites. Five orders were
waiting without payment. It was protecting 2,640 food for Bronze.
On 3883 in Dark at 137:00.257 it had 10,751 food, ten idle
centers, and 25 open places. Hiring was disabled.

These are different decisions. A worker request normally needs
a place in the personality's purchasing plan. An imminent or
overdue attack can stop the next batch from being requested,
even while defense keeps the army home. An accepted request
still has to fit the advance budget. Only sufficiently small
workforces have an automatic exemption. See the
[earlier pressure tests](CLASSIC_CAMPAIGN_BUDGET.md) and
[budget for land jobs](CLASSIC_WORKFORCE.md).

## Diagnose the delay

Start with the released scripts at `5fa4b0bfbd` (`mintfull`).
Use the 41 Classic starts from the [Dark Age study](CLASSIC_DARK_BALANCE.md).
These are Continental duels with the same opposing script, start,
seat and bonuses on both sides of each comparison. They include
difficult positions selected for previous experiments.

Count active citizens against available land jobs and the reserve
of up to twelve. Use the smaller of this target and the room left
under the worker ceiling after counting fishing boats. Three seats never reached Copper. In the
[minute reports](results/classic_labor_survey.csv) from Copper
onward, 310 of 4,634 observations showed
a shortfall of at least 20. In 223 there were also 20 free
population slots and 1,000 food. In 193 of those the player had
ordered fewer than three citizens during the preceding minute.

Replay [five games](results/classic_labor_pay.csv) and
[six saved positions](results/classic_labor_pay_saves.csv) with
the `laborseen` observer. It samples the worker budget every
30 seconds while the target exceeds the workforce by ten or
more. Verify the complete tick stream and every command. The
observer can ask about jobs earlier in the same step. This can
change when the diagnostic for a blocked gather route is printed
and the stock shown beside a job report. All job counts and
other log records have to agree.

| Short at least 20, room for 20 after paid production, food at least 1,000 | Five games | Six saves |
| --- | ---: | ---: |
| Half-minute observations | 96 | 102 |
| Food held for an advance | 32 | 43 |
| Hiring disabled, no pending order or paid hire, idle site | 58 | 48 |
| Any paid hire already in progress | 5 | 19 |

A paid hire can overlap a refusal. The observations can repeat
during a single long delay. A report that includes a partial
purchase can show the reason the rest of the order was deferred.

## Separate the two changes

Each [candidate](../../tools/classic_ai/pilots/campaign) uses
the same job-based land economy from Copper onward. Retain the
usual population, promotion, pending-order and production
checks. In the first group, consider an exception only when
the gap reaches 20 and there is 500 food in stock.

* `repairwork` lets an existing worker order use the food reserve
  to start one hire at an idle site. Keep the last two minutes
  of food income before the protected target intact.
* `jobfirst` can request the usual batch when the hiring rule is
  off. All purchases still face the ordinary reserve check.
* `workpair` applies both. `workwide` raises the first exception
  to three idle sites and removes the two-minute margin.

In the [first trial](results/classic_labor_pilot.csv) use the
six saved positions above. Start the clock at the actual
checkpoint, including time before a different order. Over 15
minutes the combined policy cut minute reports with a large
gap from 41 to 11. Deliveries excluding wood rose from 44,737
to 46,737. At 25 minutes they reached 80,669 versus 77,815.
The armies totaled 146 versus 98 soldiers but civilian losses
rose from 212 to 277. Three of these towns paid for another
age versus two. On 3951 payment was 79 seconds later.

Next test four limits on `workpair`. For `evenwork`, suspend
both exceptions during a home alarm if enemy strength exceeds
our army's. For `settlework`, suspend both during any home
alarm. `steadywork` requests a single worker when the usual
hiring rule is disabled. `shieldwork` adds a floor of 16
soldiers during an alarm to both exceptions in `steadywork`.

The earliest defeat was on 3932 with `steadywork`, 1,263
seconds after the save. Use [twenty minutes](results/classic_labor_short.csv)
for all eight policies. Count the control once. There are 119
minute reports for each version.

| Policy | Hires | Gaps of 20+ | Workers | Army | Civilian deaths, own / enemy | Military exchange | Deliveries excluding wood |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Control | 189 | 51 | 626 | 100 | 144 / 29 | −14,455 | 61,578 |
| `repairwork` | 229 | 29 | 661 | 129 | 149 / 34 | −14,260 | 63,792 |
| `jobfirst` | 210 | 33 | 639 | 91 | 165 / 29 | −16,705 | 61,461 |
| `workpair` | 250 | 12 | 662 | 127 | 172 / 34 | −14,230 | 64,003 |
| `workwide` | 232 | 11 | 636 | 107 | 187 / 26 | −14,915 | 63,767 |
| `evenwork` | 242 | 17 | 649 | 133 | 162 / 35 | −11,380 | 63,270 |
| `settlework` | 210 | 36 | 610 | 124 | 180 / 36 | −12,265 | 61,540 |
| `steadywork` | 216 | 12 | 595 | 121 | 202 / 31 | −14,980 | 59,991 |
| `shieldwork` | 234 | 20 | 653 | 136 | 151 / 37 | −13,170 | 64,243 |

## Where did the extra recruits go?

Use the [center observer](CLASSIC_HIRING_CENTERS.md) and
check every original log line and tick again. Start at the
first changed command. Count people observed from then onward,
including orders already paid before that point. Check actual
deliveries and enemy kills before the shared cutoff. A worker
can have delivered many times and still die.

Over the [six saves](results/classic_labor_arrivals.csv) to
minute 25, 224 of 290 arriving workers delivered something with
`workpair`, up from 153 of 201. They delivered 12,592 resources
versus 7,197, including wood. New arrivals killed rose from 17
to 61, while losses among earlier workers went from 92 to 113.
On 3883 the new rule paid for 20 hires while the old rule
ordered none after the change. Nine new workers appeared near
a visible armed enemy. Eleven died and none made a delivery
in the remaining 4.4 minutes.

In [nine other Prehistoric starts](results/classic_labor_pair.csv)
`workpair` saved one town from defeat at the time limit.
However, deaths rose in eight games, by 58.8 on average and
39 at the median. Even excluding 3935, the mean increase was
33.4. At each common census there were eight fewer workers
on average and 13 fewer at the median. The lead excluding
wood declined by 6,676 on average and 2,974 at the median.
The [first twenty minutes](results/classic_labor_pair_windows.csv)
of the seven complete windows showed better exchange by 1,525
and a better lead excluding wood by 9,933 despite 82 extra
civilian deaths. Compare [net orders with jobs and losses](results/classic_labor_pair_staff.csv).

Trace four [individual cases](results/classic_labor_full_arrivals.csv)
from the first different order to the paired census. In the
table count only citizens first seen during this period. Exposure
at purchase means a visible armed enemy within eight tiles of
the selected building. The job column uses the activity at first
hit, falling back to the current action if no prior hit is on
record. It can describe a worker already moving to safety when
killed.

| Seat | Orders to exposed centers | First sightings | Delivered | Killed | Killed within one minute | Killed after a hit on wood duty |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 3886/1 | 6 → 57 | 153 → 189 | 131 → 108 | 106 → 174 | 1 → 37 | 61 → 102 |
| 3929/1 | 0 → 30 | 191 → 220 | 147 → 112 | 97 → 183 | 6 → 37 | 41 → 82 |
| 3935/2 | 1 → 0 | 211 → 440 | 203 → 385 | 108 → 347 | 0 → 4 | 15 → 167 |
| 3943/2 | 0 → 0 | 56 → 126 | 55 → 123 | 51 → 51 | 0 → 0 | 19 → 19 |

On 3935, 150 of the 167 wood deaths happened with at least
eight hostile combatants, towers or armed ships within ten tiles.
This is post-game information. Classic has to make its choices
using units it can see. On 3943, doubling the number of arrivals
who delivered turned a defeat into a timeout with 106 workers
and 48 soldiers at the common census.

## Can defenders support the extra hires?

The [five-game reserve-only check](results/classic_labor_food.csv)
changed orders in three games. In their [first ten minutes](results/classic_labor_food_windows.csv),
civilian deaths fell from 59 to 38. At the [last shared census](results/classic_labor_food_staff.csv),
the same three lost a combined 97 more civilians. Defeats
stayed at three of five.

With [guarded hiring](results/classic_labor_guard.csv) eight of
nine games changed. In [seven complete twenty-minute windows](results/classic_labor_guard_windows.csv)
the towns lost 187 civilians versus 221, killed 30 versus
24, and improved military exchange from +1,505 to +4,730.
The lead excluding wood improved by 11,800. At the later
[common census](results/classic_labor_guard_staff.csv) the
median change in losses was zero and the mean was +22.7.
Removing the largest increase, 262 in 3935, gives −7.2.
The worker count still fell by 23 at the median. Raw
exchange fell by 222 on average and 160 at the median.
With income and stored wood taken into account it fell
by 393 and 2,537 respectively. One loss became a timeout.

## Add a local withdrawal

Try guarded hiring with the [five-minute crew rule](CLASSIC_CUTTER_WARNING.md)
on the same nine difficult maps. In five games the first
change was a move. In four it was a hire. To isolate the move,
compare the same guarded hiring policy on both sides, and stop
at the earlier of their two shared censuses with the released
version. Require all simulation ticks to agree before the
first crew moves.

The [first 53 workers](results/classic_labor_cover_crews.csv)
lost 16 people in one minute under the ordinary work orders and
none with the withdrawal. Five-minute losses were 24 versus
three. At ten minutes they had lost 26 versus eight. Those
people delivered 1,684 wood and 335 other resources in the
control, 1,592 and 1,172 after the move. Town-wide wood deaths
fell from 76 to 58. Farm deaths rose from 27 to 30.

Compare [the two changes together](results/classic_labor_cover.csv)
against the release. In the [first ten minutes](results/classic_labor_cover_windows.csv)
after the first change, the towns lost 101 civilians versus
113 and killed eight versus eleven. Exchange improved from
+1,535 to +9,005. At twenty minutes it improved from +3,475
to +7,795. Towns lost 240 civilians versus 242. Deliveries
excluding wood increased by 2,439. At the [shared census](results/classic_labor_cover_staff.csv)
severe shortages with room and food fell from 75 to 22 across
699 observations per side.

| At the shared census | Mean change | Median change |
| --- | ---: | ---: |
| Land workers | +17.2 | +3 |
| Soldiers | +5.8 | +1 |
| Civilian deaths | −8.8 | −14 |
| Military exchange | +813 | −1,545 |
| Income-adjusted exchange discounting stored wood | +1,137 | +58 |
| Net lead excluding wood | +1,376 | −4,915 |

Four defeats and five timeouts on both sides hide two different
results. The town in 3943 survived with 93 workers. In 3936
the AI lost before the time limit. The control had five workers
and two soldiers left at that census. On 3935 the combined rules
saved 36 civilians versus the release. Guarded hiring alone had
lost 262 extra. The two comparisons include the rest of the game
after the first different command, so attribute the immediate
rescue to the move and judge the later economy separately.
The [full comparison](CLASSIC_LAND_CREWS.md) adds 32 more starts
and describes the combined rule now enabled in Classic.

## Can a hire pay back its food before the last resource arrives?

Estimate when the slowest resource will be ready for the next age
from current stocks and income, capped at ten minutes. Test the cost
of **one citizen** against that deadline. Keep the ordinary order
and affordability checks. Allow a hire at an idle center when the
only refusal is reserved food, the full advance is protected and
the town is short at least 20 workers. During an alarm require
at least 16 soldiers.

The `flowsafe` trial requires a minute of slack and enough food
income to pay twice the price per minute. `flowfast` uses the whole
time until the payment. `flowmany` lowers the worker gap to 13.
`flowrest` also reopens disabled recruitment for one person when
the town has 1,000 food and no alarm. `flowcrew` reopens it at
1,000 food when the army matches the threat. Each variant changes
one condition relative to `flowsafe`.

Count the [first 25 minutes after six saves](results/classic_labor_deadline_short.csv).
Each policy has 146 minute reports. The gap column counts reports
short by at least 20. Hires and age payments count accepted orders.
The last column compares deliveries excluding wood, plus the value
of enemy soldiers killed less our own military losses.

| Policy | Hires | Gaps | Workers | Army | Civilian deaths, own / enemy | Age payments | Lead excluding wood |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Control | 246 | 57 | 625 | 98 | 212 / 31 | 2 | −86,280 |
| `flowsafe` | 253 | 31 | 638 | 122 | 205 / 41 | 3 | −87,154 |
| `flowfast` | 286 | 38 | 645 | 89 | 226 / 36 | 2 | −86,206 |
| `flowmany` | 309 | 40 | 622 | 117 | 262 / 49 | 1 | −84,735 |
| `flowrest` | 279 | 32 | 632 | 134 | 237 / 41 | 3 | −85,547 |
| `flowcrew` | 262 | 26 | 648 | 133 | 202 / 41 | 3 | −88,337 |

On 3951, `flowsafe` cut the gap count from 14 to five and paid
for Bronze 10.26 seconds later. On 3945 the town managed an extra
age payment. In [nine other starts](results/classic_labor_deadline_full.csv)
only three games changed by the shared census. Charge worker and support losses as well as military losses at
the common census. The lead excluding wood rose 49,484 on 3935 and fell 24,035 on 3943 and 3,983 on 3949.
That gives a mean of +2,385 and a median of zero. Dropping the best
game gives −3,502. Both policies lost four games and reached the
limit in five. Keep this as an experiment. It can help while a
town is waiting on metal, but a slow food recovery or disabled
hiring can still leave empty jobs.

## Reproduce

The [patches](../../tools/classic_ai/pilots/campaign) apply
separately to the released `purchasing.lua` on the test seat.
For `shelterwork` add the `reachrest` chain from the warning
study alongside `shieldwork`. Leave the opposing script
and bonuses the same within a pair. Use verified continuations
from [local_trial.py](../../tools/classic_ai/local_trial.py) with
the requested save time rounded down to the minute from the
actual `save_ms` in the table. Trials use a single checkpoint
per seed and seat. Time limits are 1,531 seconds from the
requested save time and 12,600 seconds for full games.

Use [labor_recovery.py](../../tools/classic_ai/pilots/recovery/labor_recovery.py)
on a new output directory. For instance, `$original` is the
verified unmodified continuation, `$watch` is the same replay
with `laborseen`, and `$trial` contains the trial directories.
The last example uses 3945 with `workpair` and its observer.

```sh
p=tools/classic_ai/pilots/recovery
python3 -IB "$p/labor_recovery.py" "$out/survey.csv" survey "$runs"/*/*-mintfull
python3 -IB "$p/labor_recovery.py" "$out/pay.csv" observe "$original" "$watch"
python3 -IB "$p/labor_recovery.py" "$out/budget.csv" window "$trial"/*/*-workpair --seconds 300 900 1200
python3 -IB "$p/labor_recovery.py" "$out/arrivals.csv" exits "$trial/3945/2-workpair" "$trial/3945/2-gateopen" 4292729 5580109
```

For `gatebase` and `gateopen` use
[center_exits.observe](../../tools/classic_ai/pilots/recovery/center_exits.py)
on the control or `workpair` purchasing module. A first sighting
can come from a prior paid order. Count new arrivals, purchases
and deaths independently. Read both citizen classes. A worker
entering a building becomes unavailable but is excluded from
combat deaths. For full starts use the common census from
[dispatch_panel.py](../../tools/classic_ai/dispatch_panel.py).
Feed the resulting panel and [defense_reach.py](../../tools/classic_ai/pilots/recovery/defense_reach.py)
windows to [workforce_balance.py](../../tools/classic_ai/pilots/recovery/workforce_balance.py).
It omits unchanged pairs from the post-order counts. Later totals
across policies can differ because the shared cutoff and first
change are specific to the pair.

## December 28 removal tests

Use the [release panel](CLASSIC_RELEASE_2026_12_28.md) as development
data now that its original games have started. This follow-up responds
to an unexpected delay on 48006. It cannot serve as fresh confirmation.

On one seat at a time switch off either the extra request during a
recruitment pause (`labor.priority`) or permission to pay with reserved
food (`labor.refill`). Leave the other rule, crew withdrawal and the
previous-release opponent unchanged. For each rule separately, take
the first eight distinct seeds in numerical order with the corresponding
message on the current seat and ten more minutes of recorded play.
Prefer seat one if both qualify. Keep cases where no command changes.

Start at the first such message. Verify both seats' commands and the
simulation history up to the intervention. Report a changed command
before the message separately. Use half-open ten-minute windows from
the original trigger. The main measure is **land worker minutes**,
estimated from 20 half-minute samples of surviving workers. Also count
paid orders, cancellations, staffing gaps, age purchases, combat
deaths, military exchange and deliveries excluding wood. Keep the
earlier terminal result if a player falls during the window and report
the incomplete window separately. This checks the mechanism on the
starts that used it. An eight-map diagnostic cannot establish a win
rate or justify a new default by itself.

### Removal results

All [16 replays](results/classic_release_20261228_hiring.csv)
completed the ten minutes. None changed an order before its
registered trigger. Totals are **exception disabled → enabled**.
A staffing gap counts one minute sample with at least 20 missing
workers. Shortfall sums the positive shortages across all samples.

| Ten minutes on eight starts per column | Allow the request | Allow payment |
| --- | ---: | ---: |
| Land worker minutes | 3,824.5 → 3,871 | 6,958.5 → 7,378 |
| Mean / median gain | +5.81 / −6.75 | +52.44 / +37.75 |
| More / same / fewer worker minutes | 2 / 2 / 4 | 6 / 0 / 2 |
| Mean gain after omitting one | −9.14 to +12.36 | +34.29 to +61.00 |
| Workers ordered in first minute | 25 → 32 | 0 → 34 |
| Workers ordered in ten minutes | 135 → 143 | 141 → 167 |
| Cancelled | 0 → 0 | 6 → 1 |
| Large staffing gaps | 32 → 33 of 76 | 36 → 22 of 77 |
| Shortfall | 1,187 → 1,198 | 1,486 → 1,229 |
| Civilian deaths, own / enemy | 183 / 7 → 163 / 6 | 60 / 36 → 72 / 45 |
| Military exchange | −6,400 → −3,000 | +305 → −1,105 |
| Nonwood deliveries | 24,573 → 24,538 | 36,370 → 39,111 |
| Age purchases | 1 → 1 | 3 → 2 |

**Payment has the clearer benefit.** It enabled an immediate purchase
in all eight cases, reduced shortfall in all eight and increased
deliveries on seven. Nine of the twelve extra deaths came on 48008.
Seat two on 48006 missed an age purchase within the window. Retain
the exception and watch for sustained losses and delayed ages.

Reopening requests led to five immediate purchases. Two starts had
no payment or command change. On 48006 seat one both versions paid
after 108,756 ms. The first order change came later, when the version
without the extra request bought a larger batch earlier. The typical
effect on staffing is uncertain. Keep the current rule for now. Check
batch size and the subsequent delay before broadening it.

To reproduce, follow the [release run](CLASSIC_RELEASE_2026_12_28.md#reproduce).
For each `kind`, copy `current` to its own candidate directory. Append
` and false` once to the corresponding condition in `purchasing.lua`
shown in [knockout](../../tools/classic_ai/release_panel.py). Keep
the previous opponent. Use the seat and seed from each pair of rows,
ending at `ceil((at_ms + 600000) / 1000) + 2` seconds. Run
`release_panel.knockout(original, trial, seat, kind, release_panel.bank.exchange.prices())`
on the original and removal game directories as Python paths. It
verifies the exact edit, the opponent, settings and shared history.

## Hiring while the army stays home

In the worker benchmark reported in `edab2a8d34`,
five seats had a purchase pause with recent civilian losses
and fewer than 24 armed troops. One town went about 29 game
minutes without paying for a citizen. Its attack timer had
expired, but dispatch kept the army home. Normal hiring waits
for a later attack timer. In that time it never had **both**
the twenty missing workers and the sixteen land units needed
for the [existing exception](#december-28-removal-tests).

Try one citizen at a time on top of `0d2064827f`. Require Bronze
or later, land jobs, a home alarm and an attack overdue by at
least a minute. Keep the shortfall of twenty, minimum 500 food,
ordinary affordability checks and the requirement that nobody
is training or waiting for a citizen. When the town has fewer
than sixteen armed land units, require an idle center with no
visible armed enemy within eight tiles of its center. Use
the ordinary choice among the clear ones. Discard an unpaid
request immediately. Leave the reserve release rule unchanged.

Use the same engine, scripts and opponent as that benchmark.
Replay player two on 51002, 51013, 51026 and 51031 to minute
146, 195, 276 and 247 respectively. Also play 51026 seat one
through minute 216. Check 51018 seat two through minute 110
as a comparison. Repeat with metering. Require unchanged
checks and commands before the first difference. Keep quiet
cases and check if the first change is a paid hire. Within
five and ten minutes, follow new recruits, deliveries, losses
and strength. At twenty minutes compare remaining workers,
civilian losses and army. Credit a recovery when actual hires
lead to more working citizens and deliveries. Check whether
the new hires die before making any delivery. These starts
are deliberately hard. Require a useful effect on multiple
maps before testing more widely.

### Try a short round at several centers

In the single-hire trial on 51013 seat two, the first extra
order came at 11,025,341 ms. The original alarm cleared for
eleven seconds just over a minute later. The trial's alarm
stayed active. In ten minutes the original paid for 108 new
citizens. The trial paid for 24, including three from the
new exception. Its other 21 purchases used the one-at-a-time
recovery rule even after the army passed sixteen. A town
with many idle centers could work much faster.

Replay the same six cases against the same baseline. Keep the
same safety, employment, budget and population checks. When
the alarm keeps an attack overdue and normal hiring is off,
allow up to four idle centers to accept one worker each, even
if the town already has sixteen or more troops. Each center
in this round needs a clear exit. Drop unpaid places, including
the rest of a round after a refused order. Keep the previous
reserve exception for individual hires. Never spend a reserve
on a batch.

Check the first additional orders and the same five, ten and
twenty minute windows as before. Show the original single-hire
clock too if the first difference moves. Follow soldiers as
well as workers and check individual outcomes before using
the results to select a policy. These are still development
games.

### Retain the existing hire during a promotion

The first four-center attempt (superseded) had a queue error.
On 51013 player two, at 4,818,041 ms, a Town Center promotion
was delaying the ordinary recovery request. The new rule
withdrew the whole batch. The original kept one place and paid
for it at 4,837,535 ms. That missing order was the first change,
over 90 minutes before the trial's first paid batch. Keep the
failed case separate and repeat the six comparisons. A unit
test now requires the original place and its 50 food on the
ledger until it can train. Check a refusal as well as a
promotion. A request that exists only because of the new rule
must still expire if it could not be paid immediately.

### Check the corrected round on fresh games

Freeze the [four-center trial](../../tools/classic_ai/pilots/recovery/sheltered_crew.patch) against `1088815175`. The sole script
difference is the purchasing change. The development runs
already show that a clear exit does not guarantee a safe job.
In one town the round kept many more people working. Another
hired 86 workers during twenty minutes of fighting and suffered
50 more civilian deaths. Check whether the replacement labor
pays for itself before making the change standard.

Use maps 51401–51424, Prehistoric on Small Continental at Medium,
balanced, random civilizations. Use Standard High on remainders
zero and three modulo four, Standard Low otherwise. Run the
released mirror and change each seat separately against the same
release. Use PGO simulator `9ec10009657f`, the [release
settings](CLASSIC_RELEASE_WORKERS.md) and ordinary random draws.
Check scripts, opening bonuses, command prefixes and ticks. Keep
all games through victory or minute 300. Report errors separately
and keep unchanged starts in the overall count.

The primary measure is the mean of the two seat results on each
map, scoring a win as +1, a loss as −1 and an unresolved game as
zero. Show counts, median, mean, sensitivity to any one map,
and the bottom quarter. Inspect whether a delay in defeat leaves
a functioning town. At five, ten and twenty minutes from the
first different order, compare hired citizens, surviving workers,
military strength, civilian losses, nonwood deliveries, military
exchange and other spending. Count a window only if both games
reached it. Also report early finishes. Treat a decline in the
army or a surge of hires into lethal jobs without added production
as a reason to refine the rule. Look for recovery in several
towns and a favorable match result before adopting it.

### What the replacement citizens did

In the six development games, [one hire](results/classic_quiet_hires_single.csv)
helped 51026 seat two go from twelve to 36 workers in the twenty-minute
comparison, with 1,556 additional resources delivered excluding wood.
It was too slow on 51013. The [corrected round](results/classic_quiet_hires_recovery.csv)
changed four of the six games, each first at a paid worker order.
Only three pairs lasted twenty minutes beyond it.

| Map and seat | Workers | Armed land units | Combat deaths of workers | Deposits excluding wood |
| --- | ---: | ---: | ---: | ---: |
| 51013 p2 | 85 → 127 | 14 → 38 | 109 → 27 | 11,951 → 14,082 |
| 51026 p2 | 12 → 46 | 1 → 16 | 12 → 62 | 2,831 → 5,298 |
| 51026 p1 | 55 → 56 | 9 → 20 | 26 → 42 | 5,157 → 5,974 |

The 51013 comparison starts with the first additional purchase at
10,285,595 ms. The trial kept the ordinary place and paid three more.
On 51002 p2 the same single order as in the first trial brought defeat
108 seconds closer. Neither 51031 p2 nor 51018 p2 changed.

The [orders](results/classic_quiet_hires_offers.csv) covered 156 paid
places. We matched 155 to nearby [births](results/classic_quiet_hires_people.csv)
within a minute and before the next order. Shared queues mean the
cohort can include ordinary hires. On 51026 p2, 80 matched workers
had five minutes of follow-up. Of these, 53 delivered something and
24 died to enemy fire, including 22 before any delivery. All 22
started clear of visible threats at the exit. One cutter sent to a
tree near (71, 45) from (88, 44) actually went through (76, 52)
into tanks. A safe exit says little about the journey to the job.

### Results on 24 independent maps

The [72 games](results/classic_quiet_hires_games.csv) completed without
a script or budget failure. Both seats of the released mirror give 21
wins, 21 losses and six time limits. With one seat changed at a time,
the trial had 21 wins, 23 losses and four time limits. The [map comparison](results/classic_quiet_hires_effects.csv)
had zero gains, 23 ties and one loss. Mean change was −0.042,
median zero, bottom six mean −0.167, range after leaving out one map
−0.043 to zero. Both former time limits on 51401 turned into losses.
At 150 minutes the trial had four wins and four losses. At 210 it
had nineteen of each. The final difference came later.

In sixteen seats the first changed command hired a worker. Thirty-two
matched throughout. Here are sums across the [paired windows](results/classic_quiet_hires_windows.csv)
that both games reached after that order. Each row has a different
population. Eleven pairs ended before twenty minutes of follow-up.

| Minutes | Pairs | Workers | Armed land | Hires | Worker deaths | Nonwood deliveries | Raw exchange | Army spending |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 5 | 14 | 508 → 613 | 82 → 105 | 196 → 296 | 194 → 201 | 16,589 → 16,427 | −1,140 → +1,955 | 20,935 → 21,325 |
| 10 | 11 | 384 → 481 | 69 → 79 | 236 → 349 | 298 → 314 | 26,093 → 27,630 | −2,855 → −7,995 | 27,685 → 39,770 |
| 20 | 5 | 405 → 336 | 49 → 44 | 487 → 350 | 374 → 314 | 40,386 → 42,314 | −5,550 → −9,065 | 34,290 → 36,720 |

Keep this as a trial. The five-minute population increase is repeatable
but the extra workers often cannot reach useful jobs. The only map
that moved the final score explains the whole match difference.
The twenty-minute median was ten fewer workers and 330 fewer nonwood
deliveries despite the positive delivery total. A better recovery
needs a reachable workplace, especially after losing the perimeter.
