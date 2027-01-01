# Getting an army to the mines in Game 8

Blue had three catapults and kept sending other soldiers to a tower
without them. In a rematch with two changes to the escort, Blue sent
two combined armies instead. The second knocked down Yellow's tower
and Town Center. Blue took the gold and iron behind them and delivered
540 metal to a new settlement by the end of the run.

This was an AI rematch of the [player's map](CLASSIC_GAME_8.md).
**Yellow still led at the end.** The case gives us a way to check the
whole sequence from an unpaid order through a working claim. We use
separate maps to decide which changes to keep.

## The opponents matter

Repeat [the three starting positions](CLASSIC_GAME_8_REMATCHES.md)
from Prehistoric for 135 game minutes. Blue always keeps the player's
civilization, ordinary vision and real garrisons. Red and Yellow keep
their playtest vision and garrison permissions except in the two rows
marked ordinary. The lobby has cheats off and all three pay full prices.
Compare at 112:30, the last sample before the player conceded.

| Controller versions | Blue land workers | Boats | Army | Metal delivered by Blue | Red | Yellow |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Player vs original | 119 | 2 | 46 | 24,434 | 16,023 | 35,724 |
| Original in all seats | 178 | 15 | 73 | 21,327 | 16,123 | 35,301 |
| Previous in all seats | 124 | 16 | 42 | 15,694 | 20,323 | 33,859 |
| Previous, ordinary | 104 | 18 | 32 | 15,459 | 15,956 | 28,345 |
| Bow update vs original | 176 | 12 | 67 | 18,918 | 18,255 | 39,348 |
| New vs original | 174 | 14 | 81 | 23,885 | 14,622 | 38,316 |
| Original vs new | 129 | 9 | 43 | 18,274 | 25,283 | 34,790 |
| New in all seats | 146 | 19 | 48 | 14,181 | 28,773 | 36,954 |
| New, ordinary | 176 | 14 | 38 | 16,394 | 22,294 | 23,634 |

Original is `e01b328c62`, previous is `9dd62fbcf9`, the bow update is
`22944dd305`, and new is `e134c167a4` through the dock change. The
files label the rows `playtest`, `first`, `previous`, `normal`, `bows`,
`blue`, `opponents`, `current` and `ordinary`. Metal is cumulative
gold plus iron delivered. Army includes ships. Net use subtracts stock
growth from deposits. Crew samples count assignments, including travel.

Against the original opposition the newer Blue came within 549 metal
of the player and used 23,620 metal vs the player's 16,293. With the
opponents updated too, Blue had 18 metal workers to Red's 54. Below we
keep those opponents fixed and try to understand that particular game.

[All three seats](results/classic_pace_return_town.csv) ·
[Age timings](results/classic_pace_return_ages.csv) ·
[Losses and net use](results/classic_pace_return_losses.csv) ·
[Resource breakdown](results/classic_pace_return_amounts.csv) ·
[Mine reports for the newer comparisons](results/classic_pace_return_mines.csv)

In the mine reports, `mixhbytown1305`, `mixhbyrivals1305`,
`mixhbychange1305` and `mixhbyboth1305` correspond to the last four rows
in order. Home is distance from Blue and rival is distance from the
nearer of Red and Yellow. Use the last site report within 35 seconds
of the sample. Missing reports stay blank.

## What stopped the attack

* **55:10**. Red ordered a tower at (91, 90) for four iron miners at
  deposit 461. The tower finished at 57:29. At 60:01 it killed a Blue
  gold miner at (92, 94). Blue reported the same tower against gold
  deposit 381. Within four seconds a second Blue citizen died to it.
  Both deposits are closer to Blue by straight-line distance. At 112:30
  Red reported six workers at each, plus six each on 379 and 459.
* **76:08**. Blue started saving for Dark. At 76:40 it ordered a land
  attack against Red with 43 chariot archers and six catapults. The
  army needed 30 present to depart. At 77:20 purchasing changed its
  preferred line to phalanxes. The formation still wanted 43 archers.
  Nine phalanxes were already in the free pool at the first check.
  The age reserve kept blocking payment for the archers.
* **92:35**. Blue canceled the order with three catapults and no other
  soldiers. The second order asked for 49 phalanxes. This time the
  reserve held the iron. At 102:42 the same three catapults were again
  the entire formation. The minimum of 12 used to reject a depleted
  force was also a prerequisite for borrowing escorts. Blue could
  never get there with the guns alone.
* **99:37 to 111:45**. Seven raids without siege, each with 14 to 22 soldiers,
  listed Yellow at (57, 90). All seven turned around at the same
  enemy strength reading, 437,500. Three fewer soldiers came back
  across 133 departures. The same soldiers could go more than once.
  The trace records the selected enemy's town and strength checks.
  The exact point of each engagement can vary.

An instrumented rerun matched all 9,492 simulator records and all
20,953 command and sample records. In `column.roster`, each job lists
class, slots, waiting requests and paid production. The audit separates
the whole reserve, the free pool and the waiting army. It counts guns,
other units and healthy nearby fighters without attack orders.

[Red's tower and the two citizens](results/classic_pace_column8_front.csv) ·
[Orders and formation checks](results/classic_pace_column8_events.csv) ·
[Raids, retreats and surviving members](results/classic_pace_column8_raids.csv)

## Five ways to finish the formation

Change Blue alone. The Blue hashes in the tables identify local pilots. Each row uses the same map and random seed. After
the first different command, later events and random draws can change.
Count departures, raids and enemy buildings lost to Blue from minute 54.
Use the last hitter for buildings, and match IDs to the marching roster
where possible. A unit that changes ID can lose this attribution.

* **Price** changes still-open positions for the former favorite when
  the normal four-recruit forecast switches to a cheaper line. It
  leaves paid recruits, siege orders and marked counters alone.
* **Ready** lets a waiting battery take healthy local reserves. Keep
  the normal home guard. Two guns require the full formation. With at
  least three, allow a smaller force with at least 20 other troops if
  the full formation is larger. This trial needs at least one spare
  soldier to complete the transfer.
* **Advance** pays one eligible escort at an idle producer when the
  current rate would replace the reserved metal at least a minute
  before the forecast bottleneck. It can repeat on later orders.
* **Finance** combines Price and Advance. **Together** combines Price
  and Ready. None changes unit prices, map knowledge or combat orders.

| Trial | First march | Marches by 112:30 | Enemy towers down by 112:30 | All completed enemy buildings down by 135 | Blue workers / army at 135 | Metal delivered by 135 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Control | — | 0 | 0 | 0 | 114 / 19 | 17,783 |
| Price | 97:16 | 1 | 5 | 6 | 90 / 25 | 20,261 |
| Ready | 101:40 | 1 | 1 | 2 | 131 / 37 | 19,462 |
| Advance | 92:32 | 1 | 4 | 11 | 88 / 29 | 18,237 |
| Finance | 89:13 | 3 | 6 | 12 | 93 / 23 | 21,168 |
| Together | 95:45 | 1 | 4 | 20 | 135 / 50 | 21,257 |

Two initial spending prototypes exceeded Lua's chunk limit. Both runs
were stopped and excluded. The corrected versions passed the load check
and completed with active controllers.

The **Ready** case got 20 escorts for three guns and left 17 local
fighters. In **Price** the first attempt still stalled with 25 present.
The next marched with 26 escorts and four catapults. Each of the five
towers lost before 112:30 fell to one of those four. The result came
at a price. From minute 70 through 135 Blue lost 78 workers in Price
and 90 in Advance, against 53 in the control. Even Finance, with a
much faster attack, lost 68. Keep those approaches separate in further
tests.

[First differences and counts](results/classic_pace_column8_compare.csv) ·
[Marching rosters](results/classic_pace_column8_marches.csv) ·
[Completed buildings lost](results/classic_pace_column8_structures.csv) ·
[Age times](results/classic_pace_column8_ages.csv) ·
[Three-seat samples](results/classic_pace_column8_town.csv) ·
[Production and net use](results/classic_pace_column8_amounts.csv) ·
[Losses by interval](results/classic_pace_column8_losses.csv)

## Did Blue actually get the metal?

Together sent 26 soldiers against Red and then 24 against Yellow. Each
force included four catapults and left 12 local fighters. At 112:30
Yellow still reported six miners each at (56, 95) and (59, 90). The
second force destroyed the tower at (61, 92) at 116:45 and the Town
Center at (57, 90) at 120:15. Blue ordered a settlement for the gold at
126:56 and a tower at 126:59. The tower finished at 129:59.

Five workers delivered 285 gold and another six delivered 255 iron
to that new settlement, ID 16779076, in 32 payments. All eleven had
received a gather order at one of the two sites. At the last report
Blue still had six workers assigned on iron and five on gold. The
gold was already marked threatened.

This is a successful local capture. At minute 135, Red had still
collected 35,131 metal and Yellow 47,135 to Blue's 21,257. Yellow was
two ages ahead. The next checks are whether the two escort rules work
on other maps and how to defend the acquired mines.

[Assignments by seat and location](results/classic_pace_column8_crews.csv) ·
[Gather orders, construction and deliveries](results/classic_pace_column8_receipts.csv)

The [release test on other maps](CLASSIC_SIEGE_ESCORTS.md) separates
switching the unpaid orders from borrowing an escort. With the final
rules applied to the same Blue version here, all 9,492 simulator
checks and 19,430 command and sample records matched Together to
minute 135.
