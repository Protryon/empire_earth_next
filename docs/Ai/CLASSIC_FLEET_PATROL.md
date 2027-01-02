# Give a fleet another patrol

On 61403, seat 2, three warships had finished a patrol at (87,31).
At minute 123 a galley fired on workers around (78,74). The three
ships were on that sea and none was firing. Group 23 had no new
destination for the rest of the game.

Counter groups use mission 3. On land they hold a defensive post.
At sea they can draw an ordinary random patrol. Classic set the next
review time, then skipped the review because the group was a counter.
In `8148bb39f4` the fleet reviews a random sea destination on its
existing schedule. It keeps moving while it is making progress,
finishes a fight and holds a fixed guard assignment. On arrival or
a stall it can choose another patrol, a known fishing ground or a
remembered enemy. The change covers ships and submarines. Spacecraft
keep their old behavior. It makes no purchases.

## How often ships waited

Use the 96 games with the changed seat in the
[factory](CLASSIC_FACTORY_WOOD.md) and [mine](CLASSIC_GUARDED_METAL.md)
comparisons. Follow that seat to its own game end. Count intervals
at the same random destination with the same group size, a defense
task and consecutive arrived samples no more than a minute apart.
A new task, movement, fighting or a change of size breaks the interval.
Measure first to last sample only. A ship-minute is one ship present
for a minute. A group can contribute several intervals.

| Groups | Groups on patrol | Games with a wait of at least five minutes | Such waits | Longest wait, whole minutes | Ship-minutes in such waits, rounded down |
| --- | ---: | ---: | ---: | ---: | ---: |
| Counter | 111 | 41 | 237 | 46 | 6,264 |
| Other | 589 | 2 | 5 | 11 | 228 |

[All games](results/classic_pace_resume_survey.csv) ·
[Intervals](results/classic_pace_resume_pauses.csv)

Counts of casualties during waits are game-wide overlaps. A ship
could be on another sea or too far away to help. The observation
alone says nothing about which deaths it could prevent.

## First two replays

Start with the seat with the most land workers killed by warships
in each study, 61403 and 61517, both seat 2. Logging alone matched
both originals through the last common tick. The reports count
hits on surviving workers with a visible attacker, at most once
per attacker per 15 seconds. They miss lethal hits and hidden ships.
Replay the same seats with the patrol fix on the original policies
in `b8d86bfcbf` and `da770e3c6b`. Each first difference in commands
or samples occurred on the first patrol review, after 7,627 and
6,069 matching state checks respectively.

| First ten minutes after review, totals | Previous | Resume patrol |
| --- | ---: | ---: |
| Ship-minutes waiting in the two original groups | 134.7 | 0 |
| New tasks in these groups | 0 | 5 |
| Land workers killed by enemy warships | 7 | 0 |
| Fishing boats killed by enemy warships | 7 | 2 |
| Armed ships lost | 5 | 3 |

Through the earlier end of each pair, land workers killed by ships
fell from 167 to 126 and fishing boats killed by ships rose from
44 to 62. Orders for new fishing boats rose from 20 to 38. These
are selected games with different amounts of fishing after orders
diverge. The evidence supports fixing the missed review. It does
not establish a better win rate or a general defense against raids.

[Logging checks](results/classic_pace_resume_controls.csv) ·
[Shore reports](results/classic_pace_resume_reports.csv) ·
[First differences](results/classic_pace_resume_proof.csv) ·
[Orders](results/classic_pace_resume_missions.csv) ·
[Waits](results/classic_pace_resume_stops.csv) ·
[Reviews](results/classic_pace_resume_restarts.csv) ·
[Ship outcomes](results/classic_pace_resume_ships.csv) ·
[Both economies and armies](results/classic_pace_resume_battles.csv)

## Fresh comparison

Freeze `8148bb39f4` against `dc1f3e6353` on 62701–62724.
Use the [paid PGO setup](CLASSIC_RELEASE_COLUMNS.md), Classic
against Classic, random civilizations, Low, Low, High, High from
Prehistoric to defeat or minute 300. Play the previous version
in both seats, then replace one seat at a time. Include all maps
and report any interruption. Compare at common times. Average the
two seat changes per map and give mean, median and signs. Count
unchanged maps and keep open games separate from wins and losses.

Measure waits of five minutes or longer, first reviews and later
ship orders. Check losses of workers and fishing boats to warships,
fish delivered, armed ships bought and lost, military exchange,
production after stores and exchange adjusted for that production.
Separate the first ten minutes after review from the rest of play.

[Results on 24 fresh maps](CLASSIC_THREE_RECHECKS.md#fleet-patrols)
