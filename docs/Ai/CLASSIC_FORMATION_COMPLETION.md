# Finishing an army before sending another raid

## Why compare the two uses of a reserve?

In the [Copper trial](CLASSIC_COLUMN_READINESS.md), 68 stalled land
requests still had at least 12 soldiers when released. A raid departed
during 49 of those waits. A new raid takes the free soldiers before
the regular formation gets a turn. A town may therefore have enough
troops to send an effective army while repeatedly dividing them.

In `b5145cea73` change that decision at the point where a raid has
a target and enough healthy troops. From Bronze through Industrial,
look for an existing land attack still waiting for recruits. The army
must already have its minimum. Use only the soldiers needed to bring
it up to marching strength. The pool must retain a full guard, including
extra cover ordered after a withdrawal. Count armed soldiers, including
artillery, within 20 tiles of town and at half health or better.
Exclude garrisons and passengers. Do not move defenders under a
home alarm. Do not start a partial transfer.

Assembly still checks for a battery, a usable roster and danger at
home. The ordinary recruitment pass cancels remaining unpaid requests
when the group is released. A transfer can therefore lead to a longer
wait or a defensive recall instead of a march.

## Test specified before 55401–55424

Start all 24 maps in Prehistoric. Compare to `b87d3327f3` in both seats
with the same mirror opponent through 300 minutes. Check the first
actual command change against the transfer log. Require unchanged
orders before the first eligible decision. Check transfers, home cover,
time waiting on guns, marches, cancellations, size and artillery.
Distinguish army appearances from unique soldiers. Follow each roster
for ten minutes where observed, reporting costs, citizen kills, tower
kills, deaths to towers and lost guns. Check total raids as well.

Report wins and timeouts at 150, 210 and 300 minutes. Average
opposite seat deltas within map before calculating the mean, median,
direction counts and sensitivity to removing either extreme. Check
workers, army, citizen deaths, deposits by resource, used resources,
raw military exchange and exchange adjusted for production after
storage. Also compare sustained changes of [mine crew](CLASSIC_MINE_CONTROL.md).
More launches at the price of a defenseless town would miss the goal.

## Decision after the games

Keep the ordinary recruitment rule for now. The transfer does finish
real attacks. Too often a separate raid then takes the soldiers meant
to stay behind. Keeping a full guard throughout the mission also cost
the army good engagements. The next question is when to release that
guard.

### Selected games and follow-ups

Start on eight seats with substantial forces still waiting in the
[Copper games](CLASSIC_COLUMN_READINESS.md). Use `67653402f0` as
the control against the same earlier opponent. In the first test, use
the minimum formation size as the guard. In the fresh trial below also
respect the existing cover order after a withdrawal.

* The first version made 26 transfers of 210 soldiers. Sixteen
  formations marched and ten were recalled for defense. All ten had
  waited for a pair of guns. Across all formations, departures rose from
  28 to 45 and losses credited to towers in ten minutes fell from 184
  to 92. Median deliveries of iron and gold rose by 4,696. The one win
  became an unfinished game.
* On 55207 seat 1, formation 23 had 22 ready. Eight joined and twelve
  remained. At minute 82.9 it marched with 31. In ten minutes the group
  destroyed two towers and eight farms, killed twelve citizens and
  traded up 375 at unit prices. It lost fifteen soldiers and kept its guns.
* Pausing further escort demand while waiting on guns yielded 55
  departures on the same seats. The median town lost 24 workers and
  6,933 in military exchange relative to ordinary recruitment.
* Holding soldiers even **before** a full transfer was possible helped
  ten-minute exchange in six of seven changed comparisons. Combined
  exchange rose from −200 to +3,065. Own citizen deaths went from 16
  to 31. The median final difference was −29 workers and +80.5 citizen
  deaths relative to the first transfer version.
* For the guard tests, select eight fresh-panel seats with repeated
  low pools after transfers. Keep the transfer in the control. Protect
  a guard during assembly and while the army is attacking at or above
  its minimum. In the first twenty minutes after the change, own
  civilian deaths fell from 140 to 87 and enemy civilian deaths rose
  from 97 to 204. Own military deaths rose from 560 to 664. Raw
  military exchange went from +7,670 to −7,730. The median final
  difference was −18.5 workers and −6,530 in military exchange.

The pilot tables distinguish `pilot`, `guns`, `reserve` and `guard`.
Each has a separate reference horizon. Read [seats](results/classic_pace_muster_pilots.csv),
[job casualties](results/classic_pace_muster_worker_pilots.csv),
[orders](results/classic_pace_muster_pilot_orders.csv),
[marches](results/classic_pace_muster_pilot_marches.csv) and
[guard windows](results/classic_pace_muster_guard_windows.csv).

### All 24 fresh maps

One seat on 55418 reached the instruction limit. Replay the entire
triple with the [port correction](CLASSIC_PORT_CREWS.md) on both
sides. Count the corrected defeat. The other 23 maps use the
registered comparison. The [versions](results/classic_pace_muster_versions.csv)
identify each triple. On each map the only policy difference between
sides is in strategy. Each seat is paired with the same seat in its
mirror until the last shared sample. The corrected map has the
same opponent correction throughout.

[First transfers](results/classic_pace_muster_transfers.csv) preceded
or coincided with the first changed command on all 34 affected seats
on 21 maps. All but one of those changes occurred in the same tick.
On 55402 seat 2 the next order changed 5.13 seconds later. The other
14 seats had neither a transfer nor a change.

Across 78 transfers, 529 soldiers joined 77 formations. One group
received help twice. Count 60 launches, 16 recalls for home and one
stalled request. The median interval from first transfer to march
among those sent was 14.4 seconds. Of 26 assisted formations waiting
for a gun, 13 marched. The median time from logged gun wait to march
or cancellation was 117 seconds. Of the other 51, 47 marched.

| Through the common sample | Reference | Transfer |
| --- | ---: | ---: |
| Requests | 437 | 414 |
| Stalled / recalled / open | 141 / 95 / 15 | 118 / 92 / 9 |
| Departures | 186 | 195 |
| Seats with a departure | 36 | 41 |
| Median soldiers per departure | 30 | 30 |
| Median minutes from request to departure | 5.16 | 6.14 |
| Departures with at least two guns | 109 | 140 |
| Soldier appearances including artillery | 5,257 | 5,786 |
| Distinct soldiers after recorded upgrades | 5,014 | 5,352 |
| Gun appearances | 332 | 409 |
| Distinct guns after recorded upgrades | 295 | 363 |
| Raids sent | 894 | 736 |

Count unique IDs within each game and seat, joining logged replacements
through `army.swap`, `party.swap` and `push.swap`. An unreported change
of ID could inflate this count. The [order reader](../../tools/classic_ai/pilots/recovery/column_orders.py)
agrees with the roster reconstruction on all 851 requests and 381
departures. See [orders](results/classic_pace_muster_groups.csv),
[waiting](results/classic_pace_muster_waiting.csv),
[seat counts](results/classic_pace_muster_seats.csv),
[membership](results/classic_pace_muster_membership.csv) and
[departures](results/classic_pace_muster_departures.csv).

In the [ten-minute follow-up](results/classic_pace_muster_marches.csv),
174 and 180 full observation windows contained 4,971 and 5,506 soldier
appearances respectively. Attribution follows the departing soldiers
through upgrades. It can include the same battle more than once when
windows overlap. Tower kills rose from 150 to 168 and losses to towers
fell from 749 to 613. Gun losses rose from 148 to 223. Citizen kills
fell from 2,072 to 1,712 and own military deaths rose from 3,170 to
3,773. Raw exchange for these rosters rose from −27,890 to −2,785.

### Who stayed behind?

The first transfer left at least twelve eligible soldiers nearby in all
77 cases. On 45 occasions a raid left within six seconds of a transfer,
before any cancellation. In 41 cases the raid reported only two soldiers
still free. Only nine of the 45 formations had already departed. Nine
raids were followed by a home alarm within two minutes. The [free pool](results/classic_pace_muster_cover.csv)
excludes defenders already attached to other groups.

On 55402 seat 1 at minute 207.7, six soldiers joined formation 66. The
town still had 24 nearby. A raid took 22 of them 5.13 seconds later.
A home alarm followed 6.16 seconds after the raid. The formation never
marched. In twenty minutes across the map the town lost 101 citizens
versus 33 in the reference. Protecting the full guard reduced that to
55 in this case.

[Compare at the first changed order](results/classic_pace_muster_first_orders.csv)
rather than selecting successful departures. At ten minutes across 34
pairs, enemy towers destroyed went from 10 to 35, enemy civilian deaths
from 428 to 496 and own civilian deaths from 193 to 182. Military deaths
rose from 1,020 to 1,368. At twenty minutes for the 33 complete pairs,
own civilian deaths rose from 361 to 457, of which only 0 → 9 occurred
within ten tiles of home. Deaths away from the center need attention too.

### Outcomes and economy

| Minute | Wins / losses / open | Better / tied / worse maps |
| --- | ---: | ---: |
| 150 | 8 / 6 / 34 | 2 / 22 / 0 |
| 210 | 13 / 11 / 24 | 4 / 18 / 2 |
| 300 | 16 / 16 / 16 | 3 / 18 / 3 |

| Map change | Mean | Median | Without lowest / highest |
| --- | ---: | ---: | ---: |
| Workers | −6.5 | +0.75 | −10.2 / −3.9 |
| Army | −4.5 | 0 | −7.0 / −2.5 |
| Military exchange | +265 | +79 | −212 / +697 |
| Exchange adjusted for production after storage | −688 | 0 | −1,637 / +201 |
| Gold and iron delivered | −634 | +62 | −1,151 / +5 |
| Resources used | −2,384 | 0 | −3,793 / −920 |

Across paired seats, deaths from enemy action fell from 10,875 to
10,143. Woodcutter deaths alone fell by 855. Idle deaths rose by 363
and miner deaths by 19. Sustained takeovers of enemy metal sites rose
from 37 to 38, losses fell from 48 to 42. For the income adjustment,
deduct increases in each stock up to deliveries. This also excludes
unspent wood. There is no extra production credit for using opening
stocks.

[Games](results/classic_pace_muster_games.csv),
[paired seats](results/classic_pace_muster_effects.csv),
[map summaries](results/classic_pace_muster_summary.csv),
[outcomes](results/classic_pace_muster_outcomes.csv),
[casualties](results/classic_pace_muster_casualties.csv),
[crew counts](results/classic_pace_muster_crew.csv)
and [changes of control](results/classic_pace_muster_mines.csv)
include the unchanged seats.

### Waiting for a visible threat

On the same eight seats as the full guard test, require two visible
armed land enemies within 25 tiles of town before holding the guard.
Existing home alarms already block new raids. The [conditional rule](results/classic_pace_muster_warning.csv)
changed **zero** command streams. On these seats that condition gave no
useful advance warning of the cases where help was needed. This test
does not measure the value of retaining a guard once that condition is met.
