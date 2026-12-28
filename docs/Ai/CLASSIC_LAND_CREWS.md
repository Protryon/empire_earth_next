# Saving a wood crew and replacing a workforce

Classic now pulls a small crew out of an imminent land raid and
keeps hiring through serious shortages. In 41 paired games the
towns won nine games instead of eight and lost 15 under both policies. The most
consistent benefits were fewer severe staffing gaps and more
soldiers. The economic lead remains uncertain.

## What to look for in a game

* **A raid reaches a woodline.** From Copper in a standard game,
  during a home alarm, check stands within 24 tiles of town and
  at least seven from its center. Leave crews alone unless there
  are at least four cutters within four tiles, eight armed enemy soldiers within
  eleven tiles and four within two tiles of firing range. A guard of
  one soldier within eight tiles per four attackers is enough
  to keep chopping.
* **One group leaves.** Up to six cutters head home over a
  reachable route that passes dispatch checks. If the first four
  steps would cross a solid row of trees, try a short step away
  from the nearest soldier on the same side. Only the closest
  workers join that step. A successful order pauses new wood
  assignments within ten tiles for 30 seconds and allows another
  recall after five minutes. Naval fire has first priority under
  the [coastal rule](CLASSIC_WOODLINE.md).
* **An understaffed town hires again.** Standard job-based hiring
  from Copper can request one citizen even when ordinary hiring
  is paused. Require a job survey, at least 500 food, a gap of 20
  against target including the 12 spare workers, a free population
  slot and no existing hire or request. An alarm also requires
  at least 16 soldiers. This leaves at least eight real vacancies
  before any exception. Fishing boats count on both sides.
* **A town is saving for an age.** When the only reason for
  refusing one citizen is reserved food, the same shortage and
  defense rules allow a single start at an idle center. Keep the
  reserve intact when two minutes of current food income would
  cover the remaining protected amount. Existing affordable
  batches keep their ordinary limits.

Look for `cutters.pull` and `dispatch.hold task=gather why=wood`.
`labor.priority` records a new request. Only `labor.refill` confirms
a paid hire from the reserve. The [hiring study](CLASSIC_LABOR_RECOVERY.md)
explains why both decisions matter. It also follows the same 53
cutters against guarded hiring alone. Sixteen died in the first
minute without the move and none with it.

## Paired games

Use the [same PGO simulator, maps, resources and opponents](CLASSIC_WOODLINE.md#reproduce)
as the [Dark Age comparison](CLASSIC_DARK_BALANCE.md#full-games-from-prehistoric).
There are 41 starts on 33 seeds. Nine difficult games helped
design the rules. The other 32 include all eight original wins.
These are selected tests and repeated seats, so a one-game gain
is weak evidence about the win rate in new games.

Compare the [release at `5fa4b0bfbd` and the combined trial](results/classic_land_recovery.csv)
on the same seed and seat. Use the last census reached by both
games for unit and economic measures. Follow each game to its own
result or 210 minutes. One loss and one timeout traded places
on 3943 seat two and 3936 seat one respectively. Seat one on
3940 converted a timeout to a win. Thirteen pairs had identical
play through the shared census. Every all-game median below is zero.

| Change per start | All 41 mean | Changed 28 mean | Changed median | All 41 mean after dropping best gain |
| --- | ---: | ---: | ---: | ---: |
| Land citizens | +3.0 | +4.4 | +3 | +0.8 |
| Soldiers | +6.5 | +9.5 | +3 | +2.7 |
| Own civilian deaths in combat | −2.7 | −4.0 | −17.5 | −0.2 |
| Military exchange | +787 | +1,152 | +1,640 | +426 |
| Exchange adjusted for income | +795 | +1,164 | +3,641 | +389 |
| Net lead excluding wood | +507 | +743 | −2,768 | −1,105 |
| Net lead excluding stored wood | +651 | +954 | −1,745 | −894 |

The last column removes the best pair separately for each row.
Military exchange prices destroyed units. Adjusted exchange
weights losses by relative deliveries after subtracting stored
wood. Net lead compares deliveries after charging military,
worker and support losses. On the 32 starts outside the original
nine, the army grew by 6.7 on average, exchange improved by 780,
and land staffing fell by one. At the shared census 36 towns
reached Bronze versus 35 and 30 reached Dark versus 31.

### What happened immediately?

The [first different command](results/classic_land_recovery_windows.csv)
was a move in 20 cases and training in eight. Count the next
ten or twenty minutes from that instant on both sides. All 28
pairs completed both windows.

| Across the 28 | Ten minutes, old → trial | Twenty minutes, old → trial |
| --- | ---: | ---: |
| Own civilians killed | 370 → 338 | 757 → 699 |
| Enemy civilians killed | 53 → 43 | 145 → 131 |
| Deliveries excluding wood | 167,432 → 170,495 | 344,710 → 351,692 |
| Military exchange | −5,460 → +5,215 | −2,280 → −5,985 |

In [2,510 minute reports per policy](results/classic_land_recovery_staff.csv)
from the first change through the common census, gaps of 20 or
more fell from 212 to 155. When the town also had at least 1,000
food and room for 20 new citizens they fell from 173 to 90.
The first ten minutes improved on both exchange and civilian
survival. Protecting a crew also left the enemy with more
workers. Track pressure after defense separately.

### Did those particular workers survive?

Restrict this comparison to the 20 games in which moving the
crew was the first change. Use [the first crew's actual IDs](results/classic_land_recovery_crews.csv)
in both logs, verify the tick histories before that order and
follow the same 94 people. Count enemy kills separately from
entering a building. Deaths in combat fell from 29 to nine
in one minute, 37 to 13 in five minutes, and 48 to 16 in ten.
At ten minutes, 12 crews had fewer deaths, six had the same
and two had more.

Only 44 workers delivered wood after the move versus 60 before.
Their wood deliveries fell from 2,859 to 1,920, but deliveries
to other jobs rose from 931 to 2,545. Across the towns during
those ten minutes, woodcutting deaths fell from 131 to 91.
Farm deaths rose from 61 to 75 and iron deaths from 14 to 20.
The next place to look is where the saved workers went and
which jobs were still exposed.

The longer games split by first change. Where recruitment
changed first, seven of eight towns had more workers and seven
had more soldiers at the shared census. The median change
in net lead excluding wood was +2,132. Where the crew moved
first, the median was −5,638 despite the immediate rescue.
These groups faced different attacks and can use both rules.
This split describes those towns. It cannot isolate the long-run
effect of either rule.

## Game 6

[Repeat the original start](results/classic_land_recovery_map.csv)
using the [same three civilizations](CLASSIC_GAME_6_REMATCH.md)
and a fixed Blue AI. Red and Yellow change together. Yellow
at 75 minutes had 112 citizens and 25 soldiers in Bronze, down
from 118 and 57. It had killed 35 Blue workers, up from 20.

At 186 minutes Red had 112 workers and 48 soldiers, up from 63
and 11. It launched five raids at Blue instead of zero. Red also
lost 221 workers instead of 147 and reached Dark about 50 minutes
later. Yellow lost 41 instead of 87. It launched 12 raids and
six town attacks at Blue, compared with 22 and five previously.
Red used four withdrawals, Yellow none. This single rematch
shows why survival, sustained pressure and the cost of
replacements should stay separate.

## Replay checks

The trial uses `shieldwork` with `reachrest` as in the hiring study.
The default scripts at `1d8dd883e0` simplify the five-minute timer
and use the existing idle producer check. Use
[private groups and tactics](CLASSIC_AI_CAMPAIGN.md#run-a-direct-comparison)
with a frozen runner. Its older tactics module lacked the Bombard,
Artillery and Colossus entries. Leaving it in the test seat changed
three of six late games. On 3935 two repeats of that setup matched
each other across all 27,920 commands.

With the current list the [six checks](results/classic_land_recovery_verify.csv)
matched the trial on all 79,043 recorded ticks and 144,216
commands. The three-way game matched on 13,117 ticks and 31,103
commands. On 3935 seat two, save at 5,370,000 and 5,821,000 ms
with the worker hold active, once after a full move and once after
a sidestep. Reloading matched all 890 and 363 remaining ticks
through 6,131,606 ms.

I then reran [all 41 starts with the shipped scripts](results/classic_land_recovery_full_verify.csv),
including the six above. The two batches named `crewtrue` and
`crewproof` used identical code. The staged code for both players matched the intended
versions. Two modules in the release differ from the tested files
only in comments. All 491,273 recorded ticks
and 807,189 commands matched the trial. Both economic reports
and all 28 staffing comparisons also matched.

There were 59 special labor requests and 210 hires using reserved
food. A hire can follow an ordinary request. There were 106 moves
home and 11 sidesteps, totalling 591 calls to individual workers
including repeat calls. Five sidesteps were the first change
from the old policy. Those crews lost eight of 19 cutters in one
minute, compared with one of 75 for the 15 direct returns. The
attacks differed. The [blocked route tests](CLASSIC_CREW_STEP.md)
compare moves from the same saved positions.
