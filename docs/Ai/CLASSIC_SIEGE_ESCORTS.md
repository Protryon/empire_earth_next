# Getting the siege escort out of town

**Let the army borrow enough soldiers to leave, and update the bill
when the affordable infantry changes.** In the [Game 8 AI rematch](CLASSIC_GAME_8_COLUMNS.md)
the same three catapults that had waited at home could leave with 20
escorts. The combined changes led to two assaults, seven enemy towers
destroyed and a working claim on Yellow's mines. Yellow still led.

The two changes fix different failures. Neither buys the army for free.
The second one risks real losses. Watch replacement cost as well as
damage to the target.

## Where it happens

Take both seats of 67 Classic duels against the previous version, from
Prehistoric. The [survey](results/classic_pace_escorts_survey.csv)
records both AI revisions for each match. There are 32 maps starting
at 62401, 18 at 63201 and 17 at 64001. Each seat gets a separate game
with the candidate in that seat. These are 67 maps for generalization.

* By minute 110, 125 of 134 seats had ordered a Bronze, Dark or Middle
  Ages land assault. The log recorded 364 orders. In 61 seats, at
  least one order was eventually cancelled as stalled, 78 in total.
* In 38 seats the army changed its favorite within the first three
  minutes of an open order and by minute 110. This covers 42 orders.
  Some had the new unit already, or were busy fighting.
* In five seats at least three gunless raids turned back from the same
  opponent and town while a formation was waiting. Their reported enemy
  strength was identical. The most was six at 64015, seat 2.

Use land orders with kind 0 and mission 2. Count the wait through
release, cancellation or march. Associate a change of favorite and
a returning raid with the latest open order. Require a matching raid
group ID, Bronze or later and a return by minute 120. The waiting army
can have a different target. Equal strength in the log does not tell
us whether the same defenders were present.

[Orders with a switch, stall or repeated flight](results/classic_pace_escorts_orders.csv) ·
[Repeated retreats](results/classic_pace_escorts_returns.csv)

## How the two changes work

**Price** applies at the existing Bronze through Middle Ages decision
to switch from a gold unit to an iron line. The next age would have
to be at least 15 seconds earlier in the four-recruit forecast.
The city still needs the resources and a producer for the new unit.

* [Army selection](../../data/ai/classic_lua/army.lua) marks positions
  that came from the favorite. An explicit counter can have exactly
  the same name. A siege weapon can also replace a line position.
* [Purchasing](../../data/ai/classic_lua/purchasing.lua) preserves
  positions for recruits already in production. It reprices only the
  unpaid line positions of a waiting, understrength land force meant
  to breach a known fortification. Leave groups in combat and towns
  under attack alone. Existing units stay in place. The usual spending
  review handles the changed requests. Look for `column.reprice`.

**Ready** applies to the [strategy review](../../data/ai/classic_lua/strategy.lua)
of a waiting land assault from Bronze through Industrial. A pair of
guns can take enough soldiers to meet the original departure size.
With three or more guns a smaller formation can leave with at least
20 escorts. Take as many eligible volunteers as fit up to the original
size. A loan still needs at least one available volunteer.

Only take non-siege soldiers from the free pool within 20 tiles with
an attack value, at least half health and no current attack order.
Keep the local guard, normally 12 here, twice that with another
substantial force deployed. Do not lend during a home attack, with
an armed enemy within 12 tiles, while upgrades are being reconciled
or from a fighting pool. The ordinary release, defense and cancellation
rules still apply. Look for `column.escort` and `column.spare`.

See the [slot](../../tools/classic_ai/counter_slots_tests.lua),
[production](../../tools/classic_ai/land_recruit_tests.lua) and
[guard](../../tools/classic_ai/strategy_tests.lua) tests.

## Separate the two effects

Change one seat only. Keep its archived opponent fixed. Start from
Prehistoric and compare command and sample records. Report simulator
checks through the shared prefix. Keep exact matches in the list.
Use the first different command or sample as the start of follow-up.
All games use normal prices. Results after the first change can include
unrelated changes in combat, enemy decisions and random draws.

* **Price** took the first 12 seats in the 62401 series with a switch
  during an open request, up to minute 120. Nine changed. This early
  version allowed any waiting land formation to switch unpaid
  non-counter requests matching the former favorite. The release
  narrows this to the cases above.
* **Ready** took all 15 seats in the survey with a Bronze through
  Middle Ages order that stalled before minute 116 with 2–11 members
  after a raid went out during its wait. Play to minute 135 or the
  common end. Six changed. One first differed at 129:44 and lacks a
  full 20 minutes of follow-up.

Count assaults leaving in the next 20 minutes. Follow each departing
roster for ten minutes from departure, even when this runs past minute
20. Track upgrades and kills credited to each member. Count completed
buildings only. These are measures of what those soldiers did. A
soldier serving on two marches can appear twice. Use the whole-town
numbers below for the cost of war.

| Trial | Pairs with 20 min | Marches | Stalls | Guns dealing damage | Towers destroyed | All buildings | Farms included | Enemy citizens killed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Price | 9 | 3 → 6 | 7 → 4 | 12 → 21 | 7 → 8 | 34 → 28 | 21 → 10 | 57 → 38 |
| Ready | 5 | 4 → 10 | 4 → 2 | 6 → 34 | 1 → 11 | 4 → 37 | 0 → 16 | 7 → 80 |

In Ready the departing soldiers lost 23,410 in military value versus
4,250 previously. They destroyed 11,685 in enemy military value versus
2,690. The median extra cost was 3,715. Knocking down a settlement or
killing a farmer is separate from military exchange.

### What the whole town paid

Each cell shows the sum of paired changes and the median change per
affected seat over 20 minutes. Positive exchange means more enemy
military value lost relative to our losses. The adjusted measure uses
each town's deposits less the growth of its stocks, floored at zero,
for economic weight. This includes drawing down reserves. Read the
metal column alongside it.

| Trial | Our citizen deaths | Our workers | Our army | Metal delivered | Net use | Military exchange | Adjusted exchange | Enemy workers |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Price | −5 / +1 | +16 / −1 | +35 / +4 | +2,337 / +133 | −12,806 / −1,278 | +1,200 / +765 | +3,047 / +346 | −77 / 0 |
| Ready | −116 / −9 | +93 / −5 | +12 / −11 | +1,293 / −38 | +3,466 / +1,204 | −5,825 / −1,375 | −12,094 / −2,917 | +2 / −5 |

One Ready game, 62407 seat 1, accounts for 105 fewer citizen deaths
and 103 extra workers. Excluding it leaves 11 fewer citizen deaths
and ten fewer workers. Ready makes a breach possible. It can also
leave the town trying to replace an expensive force after the first
breach. A stronger attack and a better exchange are separate goals.

The two samples overlap. Neither estimates win rate. In these files
`minutes=300` means the shared end of that pair. Follow-up length
varies. The summary keeps the total, mean, median, range and count
in each direction for each metric.

[Paired checks](results/classic_pace_escorts_pairs.csv) ·
[Interventions](results/classic_pace_escorts_signals.csv) ·
[Departures and stalls](results/classic_pace_escorts_march.csv) ·
[Ten minutes per roster](results/classic_pace_escorts_fights.csv) ·
[Whole towns](results/classic_pace_escorts_town.csv) ·
[Paired summaries](results/classic_pace_escorts_summary.csv)

## Testing both changes together

Take the first eight qualifying seats per series in the survey, sorted
by seed and seat. Require a Bronze through Middle Ages request opened by
minute 110. Either the favorite changed in the first three minutes and
by 110, or at least two raids turned back and the request stalled with
three or more members. The development scripts are `e0a3be5bc4` on
62401–62407, `57242ec398` on 63201–63211 and `8443279a63` on
64001–64011. Substitute one seat and follow the same opponent through
minute 130 or the common end. This version marks line slots. The
release also checks the pool's combat state and handles the paid queue
within the waiting group. These are development games, with overlap
with the separate tests above.

Of 24 comparisons, seven reproduced exactly and 17 changed. There were
nine repricings and 21 loans. Fourteen pairs have 20 minutes from the
first different order. In that interval the old measure counted ten
departures against 18, with 25 towers versus 38 destroyed. But several
groups were recalled and **the same soldier could leave twice**.

### Stop the count when the assignment ends

Track each departure in the same window with at least ten minutes of log
available. Stop at release, home recall, return, a different mission,
ten minutes or the end, whichever comes first. Follow upgrades, require
a member to land a hit to count contact and keep departures without a hit.
A repeated soldier is allowed only in non-overlapping intervals. The
114 assignments across the three studies had no overlap within a run.
The earlier fixed windows above are retained for comparison.

| First 20 minutes | Departures | Made contact | Guns firing | Towers destroyed | All buildings | Of which farms | Enemy citizens killed | Our military lost | Enemy military lost |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Price, 9 pairs | 3 → 6 | 3 → 4 | 12 → 13 | 7 → 6 | 34 → 20 | 21 → 10 | 57 → 26 | 7,105 → 9,905 | 6,655 → 11,695 |
| Ready, 5 pairs | 4 → 10 | 2 → 9 | 4 → 30 | 1 → 9 | 4 → 34 | 0 → 15 | 7 → 71 | 3,605 → 21,205 | 2,000 → 10,760 |
| Both, 14 pairs | 10 → 18 | 10 → 13 | 38 → 50 | 25 → 35 | 119 → 98 | 57 → 25 | 181 → 171 | 14,380 → 19,300 | 22,840 → 30,785 |

Five of the 18 departures under Both came home before contact. The
marching forces improved their military exchange by 3,025. They
destroyed ten more towers but 32 fewer farms. The extra assaults
did not consistently turn into more damage to the other economy.

The **whole town** in those 14 pairs gained 45 army units in total
(median +8), three workers (+1) and 1,824 metal (+84.5). Citizen deaths
fell by seven (−0.5). Military exchange fell by 1,930 (median +115)
and adjusted exchange by 5,636 (−284). At the shared end of all 17
changed games, 12 exchanges were worse, four better and one tied.
The median fell by 2,670 and the total by 40,525. The towns lost 280
workers relative to control, median −10. Just 62407 seat 1 and 64010
seat 1 account for 209 of the extra 272 citizen deaths. The military
losses were more widespread. Compare the fresh release games separately
and trace the attacks that left the city unable to defend itself.

[Individual assignments](results/classic_pace_escorts_contact.csv) ·
[Assault totals by pair](results/classic_pace_escorts_active.csv)

### Should an expensive escort stay home?

In the six changed Ready games, quote the cost of replacing the whole
departing force from **current production**. Take the longest resource
wait, rounded up to seconds. Count training sites separately. The
seven proposed marches needed 261 to 569 seconds, median 379. Gold
limited every one. Recording the quote reproduced all checks, orders
and samples in all six controls.

Test declining the loan if it takes over six minutes to replace the
force. Four of six games changed. After five minutes those four towns
had 27 fewer army units in total (median −6) and exchange fell 3,990
(−995). Three pairs had 20 minutes. Those had 41 fewer workers, 54
fewer army units and 56 more citizen deaths. A delayed loan can change
when a force meets the enemy and which units subsequently go to battle.
The six-minute limit stays out. Keep the quote as a diagnostic.

[Replacement estimates](results/classic_pace_escorts_quotes.csv) ·
[Unchanged controls](results/classic_pace_escorts_controls.csv) ·
[Timing of the limit](results/classic_pace_escorts_delay.csv) ·
[Town effects](results/classic_pace_escorts_waiting.csv)
