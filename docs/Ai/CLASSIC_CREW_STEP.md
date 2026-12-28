# When trees block the direct retreat

**Keep the short step for now.** Extending the move helped the
original crew in four difficult engagements. On fresh maps it
also changed which crew moved first. The longer move sometimes
bought time without solving the attack.

## What happened to the 19 cutters?

Start with the five games from the [land crew comparison](CLASSIC_LAND_CREWS.md)
in which a short step was the first change. Eight of the 19 workers
died within a minute. Replay from a verified save about 12 seconds
before each order. An observer recording the nearby troops and the
workers' positions reproduced 3,618 ticks and 7,830 commands.

On 3927 a worker took a repair order 10.26 seconds after the move
and died less than one second later. The crew had been at (71,47)
and the worker died at (70,46). The actual repair was at (63,24).
Two local construction options were rejected in the test that
blocked nearby work. Both that test and the observer repeated the
original game exactly. The repair destination did not account for
the death at the stand.

Keep the same first order to test follow-up decisions. Counts start
at that order. Check again every three seconds for up to 16 seconds
if at least four soldiers are still nearby. A second sidestep can
move an idle or moving cutter whose route home is still blocked.

| Follow-up | Crew deaths at one / ten minutes | Town deaths at ten minutes |
| --- | ---: | ---: |
| Shipped move | 8 / 8 | 67 |
| Hold exposed jobs near the stand for 20 seconds | 8 / 8 | 67 |
| Try the route home again | 7 / 10 | 68 |
| Also keep sidestepping | 7 / 7 | 70 |
| Repeat the steps and hold exposed jobs | 7 / 7 | 70 |

## Change the first move

Count from the save through one or ten minutes after the **original**
order on both sides. That adds three civilian deaths before the
order to the control. Keep the original workers in the comparison
even if a trial calls different workers. For example, on 3920 the
longer move swapped in a sixth worker who also died in the trial.
The town column includes everyone.

| First decision on the same five | Crew deaths at one / ten minutes | Town deaths at ten minutes |
| --- | ---: | ---: |
| Shipped move | 8 / 8 | 70 |
| Extend four tiles along one axis | 6 / 8 | 62 |
| Try four or six tiles | 2 / 6 | 71 |
| Require each intermediate tile to be free of trees | 5 / 5 | 52 |
| Favor endpoints closer to town | 2 / 5 | 66 |
| Start up to two tiles earlier against a blocked stand | 1 / 6 | 57 |
| Extend when a shooter is close to firing range | 2 / 5 | 68 |
| Extend within one tile of weapon reach | 2 / 4 | 68 |
| Extend within two tiles of a soldier | 2 / 4 | 68 |
| Require both a nearby soldier and a shooter | 2 / 3 | 65 |

The last rule used the short move unless a soldier was within two
tiles **and** an enemy with at least three tiles of range was within
two tiles of firing. Try four or six tiles along the main axis and
less along the other. Keep the stand, movement and dispatch checks.
The [candidate patch](../../tools/classic_ai/pilots/campaign/stepcover.patch)
checks the whole longer route for a row of trees and prints
`mode=run` separately. It repeated the pilot on every recorded tick
and command on the eleven saves below.

## The remaining six encounters

Two are later visits on the same maps. The new rule changed one
crew on 3949. Its five cutters lost two people in the first minute
with a short step and none after the longer move. Total town losses
in that minute rose from four to seven. A frigate killed three
other woodcutters. In the six cases combined, ten-minute deaths
among the original 13 workers were six with the short move, five
with the longer one, five when favoring home, seven with an
unobstructed lane, six with an earlier start and five with the
combined condition.

Across [the 11 saves](results/classic_crew_exit_windows.csv), there
were 32 positions in the crews. Four orders changed. All four named
the same people at the same instant on both sides. Seven encounters
repeated exactly. This is a sample of difficult fights. Repeated
visits to a map are not independent.

| Combined condition | Control | Trial |
| --- | ---: | ---: |
| Crew deaths after one / three / ten minutes | 12 / 13 / 14 | 4 / 4 / 8 |
| Crew members with a delivery by ten minutes | 19 | 27 |
| Crew wood / other deliveries by ten minutes | 401 / 687 | 896 / 582 |
| All civilian deaths in combat by ten minutes | 243 | 241 |
| Enemy civilian deaths by ten minutes | 49 | 58 |
| Military exchange at ten minutes | −8,970 | −11,490 |

On the four changed orders the mean and median change in crew
deaths were both −1.5 after ten minutes. The mean and median
change in military exchange were −630 and −770. Removing any
one case still leaves fewer crew deaths. Immediate survival and
the town's ability to fight are separate questions.

## Sixteen new games from Prehistoric

Use the release in both seats on 3952–3967. Repeat any seat that
actually received a sidestep with only its militia changed. Eight
seats on eight maps qualified. [Five repeated exactly](results/classic_crew_exit_starts.csv)
through 67,061 tick samples. In the other three the first different
command was a move. Follow those original 12 workers.

| Three changed starts | Short | Longer |
| --- | ---: | ---: |
| Crew deaths at one / three / ten minutes | 3 / 7 / 7 | 1 / 2 / 7 |
| Town deaths at one / three / ten minutes | 54 / 91 / 117 | 51 / 85 / 122 |
| Crew members with a delivery by ten minutes | 6 | 10 |
| Town deliveries excluding wood at ten minutes | 12,361 | 11,487 |
| Military exchange at ten minutes | +2,710 | +3,450 |

On 3957 all six cutters still died by ten minutes. On 3961 **five
different people** at (69,46) could now escape before the group at
(72,48) was considered. Both groups had five workers. All five
original workers lived either way. Of the five additional workers,
one died with a short move and none with a long move. The town lost
nine more civilians. Selecting which stand to protect deserves a
separate test from choosing where that crew goes. On 3963 the one
recalled worker died in both games. At 210 minutes the longer move
lost and the release was still open with one military unit left.

We extended the unmodified game on 3963 to 18,000 seconds with
the same High start and both seats on the release. The old prefix
matched all 14,755 simulation checks and 117,779 AI events, including
23,113 commands. The last Byzantine galley sank at (63,106) at
12,896,081 ms. The release lost at 214 minutes 56 seconds, with
four fishing boats still alive. The longer step lost at 190 minutes
40 seconds. The extra time therefore resolved one apparent difference
in outcomes. Both policies have seven losses and one unfinished game
on the eight eligible starts. Keep the 210-minute table intact.

## Replay

Use the [same frozen setup](CLASSIC_WOODLINE.md#reproduce) and
the Classic scripts from `3287277b25` including private groups
and tactics. The pilot staging differed only in comments. For a
saved encounter, read `first_ms` in the windows table, round down
to a second and save 12 seconds before that second. Use the fixed
opponent for that seed in the 41-game study. Stop 605 seconds
after the first order rounded up to a second. Run
`tools/classic_ai/local_trial.py` on the verified save with the
patch applied only to the named seat. Pass the trial directories
to [crew_step.py](../../tools/classic_ai/pilots/recovery/crew_step.py)
with `--from-save`. Without that option the auditor requires the
same first order and follows the original workers from that instant.
The 11 unmodified reloads matched 7,954 ticks. Comparing the pilot
and the candidate reproduced all 7,954 ticks and 18,489 commands.
