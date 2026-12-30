# Which approaches can Classic wall?

Keep a separate search for each town and known enemy. Recheck crossings
before spending. The [wall planner](../../data/ai/classic_lua/walls.lua)
now keeps valid alternatives, orders them consistently and connects the
survey where a segment search ended early. The central purchaser still
checks price, builder availability, civilian safety and military cover.
These changes correct the survey. The selected games below make a case
for improving how long the army holds a site.

## What went wrong

* If another town requested a wall in the middle of a survey, it could
  inherit a different width and list of crossings. Each request now
  retains its own progress. A better crossing that is unsafe to work
  no longer erases a usable alternative. At the final check the same
  opening must still be present and level.
* A comparison used to prefer the shorter crossing when squared
  distances were close, and the nearer one otherwise. That can rank A
  before B, B before C and C before A. Now sort by distance bands from
  the nearest candidate, then length, then endpoint coordinates.
* The engine searches each segment backwards from the far waypoint.
  A bounded search can return a usable path beginning well short of
  the previous waypoint. At 6,418,601 ms in a selected trace, the
  previous segment ended at (44,64), the waypoint was (43,65) and
  the next segment began at (42,72). Draw the missing part of the
  survey starting at the waypoint and keep the usable path. This
  changes the line used to find a crossing. Workers still have to
  pass ordinary dispatch checks.

The [regression tests](../../tools/classic_ai/wall_plan_tests.lua)
include both route sources, the three-way ranking cycle, a protected
alternative to a threatened line and a building added during a survey.

### Diagnostic check

Compare three recorded approaches through minute 147 with and without
the partial path fix, both with independent survey state. A gap here
is a pair of successive survey tiles more than one tile apart on
either axis. The maximum squared step went from 116 to two.

| Seed and seat | Surveys each way | Surveys with gaps before | Gaps before | Gaps after |
| --- | ---: | ---: | ---: | ---: |
| 56001 P2 | 24 | 8 | 10 | 0 |
| 56012 P2 | 57 | 2 | 2 | 0 |
| 56023 P2 | 24 | 6 | 6 | 0 |

The [survey records](results/classic_pace_wall_survey_shapes.csv)
use `way777` before and `pieces786` after. The diagnostics are
additional prints in the experiment builds.

## What the games showed

The [48 earlier seats](results/classic_pace_wall_survey_screen.csv)
at `dfd97227e5` made 2,246 route surveys, started 13 walls and
finished six gates. Six plans lost cover and one stalled. Select
56001 P2, 56012 P2, 56018 P1 and 56023 P2 for wall attempts. Rerun
each from Prehistoric with the same opponent. Count orders to the
earlier finish or 300 minutes separately for each pair. Read wins at
each game's own end. These seats are biased toward successful
starts by the earlier version.

| Change from the earlier policy | Accepted plans | Gates | Plans retired | Builder recalls | Wins |
| --- | ---: | ---: | ---: | ---: | ---: |
| Independent surveys and ranking | 8 → 5 | 3 → 0 | 5 → 5 | 13 → 5 | 2 → 1 |
| Same with only resting or patrolling troops to start | 6 → 4 | 2 → 0 | 4 → 4 | 11 → 9 | 2 → 2 |
| Independent surveys, ranking and connected paths | 8 → 6 | 3 → 0 | 5 → 6 | 13 → 9 | 2 → 1 |

The remaining games ran to the limit. Only the last row ships.
One example of the timing problem is 56001 P2. The earlier AI
ordered (64,50) to (68,50) at 252.55 minutes and opened its gate
at 255.10. The corrected survey found those same endpoints at
87.40, when the crew could not finish. On 56018 P1 both tried
the same wall at 270.80 and lost cover. Only the earlier AI built
it again at 278.87 and obtained a gate at 281.95.

The stricter guard experiment looked at 328 candidate lines. All
extended outside the core. On 266, at least one tile outside lacked
both an armed tower in range and two nearby troops. Requiring troops
to be idle or patrolling on the first check still let passing forces
leave mid-build. Keep the existing safety checks. A useful next
decision is whether a force can stay until construction finishes,
especially near a mine it already protects.

See [seat totals](results/classic_pace_wall_survey_seats.csv),
[orders](results/classic_pace_wall_survey_orders.csv),
[paired games](results/classic_pace_wall_survey_effects.csv),
[coverage](results/classic_pace_wall_survey_coverage.csv) and
[repeat checks](results/classic_pace_wall_survey_repeats.csv).
The three rows are `survey`, `still_guards` and `patched` in that order.

## Game 7 map

With a script playing Blue's recorded orders, the control
(`home715`), independent surveys (`pass716`) and coverage trace
(`watch722`) had the same 20,021 commands and 903 player samples.
Red started at (91,64) to (96,64) at 56.28 minutes. Four tiles
were inside the core. At the first construction check, even the
less protected outside tile had 24 soldiers within ten tiles,
but neither outside tile had two stationary guards. Within 19
seconds one tile had just one soldier. Red called back builders
nine times and abandoned four unstarted pieces at 60.35 minutes.
Blue stalled in Copper. The script cannot reproduce a human's
adaptation to these moves.

With Classic as Blue, Red got the same gate at (101,63)
on both runs. Yellow started the same crossing about 31 seconds
later with independent surveys and abandoned it under both policies.
Blue used `fa18467cc0`; the comparison changes Red and Yellow from
`4ef513be3e` (`same724`) to `efe7eca598` (`paths724`).
These runs precede the partial segment fix.

See [map totals](results/classic_pace_wall_survey_map_totals.csv),
[orders](results/classic_pace_wall_survey_map_events.csv)
and [guard checks](results/classic_pace_wall_survey_map_coverage.csv).
