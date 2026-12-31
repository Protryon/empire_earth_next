# Answer the gun that is shooting the workers

## The limit in the existing order

Classic notices a citizen hit out to 25 tiles from the town.
It searches for siege targets out to 22. A trebuchet can fire
on a nearby work crew for several minutes without ever entering
that search. The [return fire study](CLASSIC_WORKER_FIRE.md)
traces repeated kills to the same gun.

At `48920076ec`, [dispatch](../../data/ai/classic_lua/dispatch.lua)
remembers the attacker on the current alarm if it was a worker
who was hit or killed. A later alarm replaces the report.
[Defense](../../data/ai/classic_lua/militia.lua) checks the
ordinary local guns first. From Bronze it can also select the
reported gun if still armed, visible near the worker and on
reachable terrain. Keep the same escort check, limit on responders,
and pause for shots that cannot connect. On the trial branch,
the tests at `143690a479` cover damaged and dead workers, a
different gun, line of sight, local priorities, expiration,
transports and unreachable terrain. See the
[comparison tool](../../tools/classic_ai/worker_batteries.py)
for the command and damage checks.

## Selected replays

Use the reference scripts of 57401–57424 and 56601–56624. Repeat
57404 P2, 57406 P2 and 57407 P1 with `a3f6e78eda` recording the
shooter's location on the next player step. Repeat 56604 P2 with
`058a222cee`. Verify both players' order histories, samples and
ticks. Compare `e727654c4f` and `5ab798a06b` on their respective
references to 160 minutes. These starts were chosen for repeated
losses. Follow the named gun through the first decision, along
with other attackers that take its place. An alarm or a target
selection can precede any issued attack by several minutes.

## Fresh test on 58001–58024

Compare against `e9e7a40b6a` on the fixed PGO simulator, with
deposits and spending enabled. Play Small Continental, balanced,
Medium, random civilizations, Standard Prehistoric with alternating
pairs of Low and High starts. Play one reference mirror and both
single-seat replacements per map to victory or minute 300.
Keep this test separate from the guard destinations.

* For a first changed order against the reported gun, verify
  the corresponding attacker in the unchanged replay. Count
  citizen deaths to that gun and to all enemies, including losses
  within ten tiles of the alarm in the following five minutes.
  Measure the time to the first actual damage returned to that
  gun. Keep orders with no damage and reports without orders.
* For every changed game report the first twenty minutes and
  the shared finish. Check all citizen losses and deaths to
  artillery, military replacement cost, military exchange,
  army size, metal, income after stores and workers. Distinguish
  held crews from losses displaced to a second attack.
* Report wins and losses at the standard horizons, then combine
  both seats of each map for means, medians and sensitivity to
  any single map. Keep all 24 maps in the overall comparison.

## What happened on the four selected replays

The [instrumented replays](results/classic_pace_battery_confirmed.csv)
reproduced 43,667 ticks, 71,031 commands and 2,486 samples from
both players through the common prefix. Of 76 [starts of a
sequence](results/classic_pace_battery_positions.csv) in which
a ranged artillery unit killed a worker from Copper onward, the
defending player could see and reach all 76 shooters at the next
step. Of those, 37 were outside the normal search. These counts
include later losses in the reference game even if a replay
ends in the middle of the five-minute window. Use the positions
to audit the search and the paired games below to audit outcomes.

| Start | Outside / observed | First new order at minute | Time to damage the reported gun before / after | All citizen deaths in five minutes before / after |
| --- | ---: | ---: | ---: | ---: |
| 57404 P2 | 9 / 13 | 116.88 | 28.5 s / 27.1 s | 19 / 6 |
| 57406 P2 | 4 / 37 | 100.36 | 58.5 s / 242.0 s | 43 / 59 |
| 57407 P1 | 8 / 8 | 151.50 | over five minutes / 23.8 s | 18 / 7 |
| 56604 P2 | 16 / 18 | 120.16 | over five minutes / 21.9 s | 39 / 39 |

[The reader](../../tools/classic_ai/worker_batteries.py) checked
the first changed order against the actual attack receipt and the
[alarm](results/classic_pace_battery_alarms.csv). All four matched
the same incoming hit in both games, down to the worker, shooter,
time and tile. Count losses after the order tick. Across the four
games there were 46 reports and 28 immediate orders. A player
can see an escorted battery and still withhold a charge.

| [Window](results/classic_pace_battery_losses.csv) | Pairs | Reported gun | All ranged artillery | All within ten tiles | All citizen combat deaths |
| --- | ---: | ---: | ---: | ---: | ---: |
| Five minutes | 4 | 25 → 14 | 86 → 73 | 78 → 53 | 119 → 111 |
| Twenty minutes | 3 | 26 → 12 | 142 → 153 | 110 → 85 | 261 → 304 |
| Shared finish | 4 | 89 → 14 | 318 → 256 | 144 → 122 | 630 → 631 |

The twenty-minute comparison excludes 57407, which has fewer
than nine minutes left. On 57404 the first new order targeted
16780523. The second gun 16780354 was the bigger danger. It
killed 18 workers in five minutes from its first victim in the
reference and six with the change. On 56604 one gun 16781984
had 73 matched kills after the first alarm in the reference
and six with the change. Cavalry and other guns took over.

At 57406 a lone chariot archer was already receiving orders against
another gun. The trial sent it toward 16779293 and switched to
16779294 three seconds later. It died to the first gun. The same
archer died to a tower eight seconds later in the reference.
Check support and target continuity separately.

| [Matched outcome](results/classic_pace_battery_selected.csv) | Mean change | Median | Increased / decreased |
| --- | ---: | ---: | ---: |
| Workers | +12 | +7.5 | 3 / 1 |
| Army | −7 | −9 | 2 / 2 |
| Deposits less stores | +1,635 | +1,964 | 3 / 1 |
| Wood in store | +1,425 | +526 | 3 / 1 |
| Own military lost at list price | −419 | +335 | 2 / 2 |
| Enemy military lost at list price | +4,351 | +3,220 | 4 / 0 |
| Military exchange | +4,770 | +4,333 | 3 / 1 |
| Exchange adjusted for income less stores | +4,955 | +3,289 | 4 / 0 |

Three pairs reached the time limit. Both versions lost 57406.
The new version lasted to minute 154.2 instead of 141.4. At
matched time it had lost 63 more citizens but had 12 more
workers and 22 more troops. Keep the direct counter result
separate from whether a town had enough reserves to survive.

The full trial uses scripts from `d0fa5f122f`, verified identical
under `data/ai` to the registered candidate `143690a479`. This
keeps the original benchmark database and language files after an
upstream multiplayer change. The pilot scripts above predate it.

## What changed on the 24 fresh maps

**Keep the normal search for now.** Responding to a confirmed gun
saved workers in the first minute. By the fifth minute both sides
had lost about the same number near the alarm, while more workers
had died elsewhere. Check the attackers that take over after a
defender leaves its post. The narrow search still misses guns.

Of 48 candidate seats, 22 had a [gun report](results/classic_pace_battery_reports.csv).
All 22 had the same source and victim on the earlier hit in both
games. In 12 the first changed command attacked that exact gun.
In four others the first difference came later on a move or training
order. Six never issued a different order. Use the first 12 for the
immediate response and keep all 16 changed games for total effects.

| [From the first order](results/classic_pace_battery_windows.csv) | Gun hit in reply, pairs out of 12 | Killed by that gun | By any ranged artillery | Within ten tiles | All citizen combat deaths |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 minute | 3 → 8 | 9 → 6 | 32 → 21 | 40 → 23 | 41 → 25 |
| 2 minutes | 7 → 8 | 16 → 11 | 51 → 56 | 61 → 67 | 75 → 80 |
| 5 minutes | 11 → 10 | 23 → 25 | 103 → 97 | 111 → 110 | 165 → 194 |
| 10 minutes | 11 → 12 | 35 → 48 | 172 → 149 | 159 → 143 | 375 → 346 |
| 20 minutes | 11 → 12 | 41 → 51 | 232 → 185 | 205 → 170 | 598 → 578 |
| Common finish | 12 → 12 | 42 → 52 | 577 → 596 | 949 → 790 | 3,075 → 3,337 |

The columns overlap. Only a matched last hit identifies an individual
gun. All 12 pairs have the entire 20 minutes. Seven lost fewer workers
nearby at one minute and one lost more. At five minutes three lost
fewer workers anywhere and eight lost more. The median change in all
deaths at five minutes was +2.5. No single map explains the reversal.

Across the [16 changed seats](results/classic_pace_battery_turn.csv),
20-minute citizen deaths fell from 855 to 799, including 299 to 245
from ranged artillery. The other side lost 100 then 147. The army
lost 115,205 then 127,495 in list prices and inflicted 93,985 then
98,715. Workers at the 20-minute sample totaled 1,833 then 1,825.
Troops fell from 708 to 651. Metal rose from 98,959 to 100,175,
while deposits less stores fell from 307,898 to 305,501. At the
common finish, the 16 changed seats had lost 239 more citizens.
[Job counts](results/classic_pace_battery_jobs.csv) across all 48
include 269 more idle deaths and 250 more cutting wood. Other jobs
fell. These totals cannot tell which defenders would have prevented
the later attacks.

| [Paired change](results/classic_pace_battery_summary.csv) | Mean per seat | Median map | Maps up / down | Mean range leaving one map out |
| --- | ---: | ---: | ---: | ---: |
| Workers | −1.2 | 0 | 6 / 6 | −3.0 to +1.2 |
| Army | −0.5 | 0 | 5 / 5 | −2.0 to +1.4 |
| Citizen combat deaths | +5.0 | 0 | 7 / 6 | −1.8 to +8.9 |
| Deposits less stores | −312 | 0 | 7 / 6 | −726 to −39 |
| Metal | −340 | 0 | 6 / 7 | −538 to −46 |
| Own military cost lost | +1,517 | 0 | 10 / 3 | +1,102 to +1,673 |
| Military exchange | −558 | 0 | 4 / 9 | −1,084 to +115 |
| Exchange adjusted for income less stores | −1,367 | 0 | 4 / 9 | −1,911 to −518 |

Average the two [seat differences](results/classic_pace_battery_effects.csv)
within a map first. Only 13 maps changed. The [72 games](results/classic_pace_battery_games.csv)
gave the same [scores](results/classic_pace_battery_outcomes.csv)
at minutes 150 and 210, 8 wins and 8 losses then 14 each. At the
limit the reference had 18 wins, 18 losses and 12 unfinished.
The trial had 17 wins, 17 losses and 14 unfinished. Two wins and
one loss became unfinished, and one unfinished game became a win.
