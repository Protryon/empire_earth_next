# Checking safety after the first crew is lost

Three Continental experiments changed orders on 15 of 96 challenge
seats. The first two tried to prevent repeated losses at exposed
deposits. The last tried to replace a lost army while saving for Bronze.
These are experiments. None is the shipped policy.

Use the [ground rules](CLASSIC_GAME_8_REMATCHES.md#after-game-eight-on-fresh-continental-maps)
for the same costs, difficulty, two seat orders and mirror on each map.
The fixed runner was `1265e05f22` with the same PGO build. All 144
games passed the start and trace checks. Count map outcomes at
300 minutes. The remaining windows start at the first different order
in that seat, with the same town in the appropriate mirror for comparison.

| Test | Comparison | Seeds | Seats changed | Wins / losses / open | Maps up / even / down |
| --- | --- | --- | ---: | ---: | ---: |
| Pause | `a3cdc5b910` vs `58c549a4ac` | 66301–16 | 6 | 13 / 13 / 6 | 1 / 14 / 1 |
| Posted defenders | `efd3e74b9d` vs `a3cdc5b910` | 66401–16 | 5 | 13 / 13 / 6 | 0 / 16 / 0 |
| Replace to twelve | `c8ea279eaa` vs `76fceeb7ea` | 66601–16 | 4 | 13 / 14 / 5 | 0 / 15 / 1 |

## Check the same workers

In the [earlier outpost study](CLASSIC_GUARDED_METAL.md) a tower
could look safe while its crew was dying. The first trial stops
using the tower exception for 90 seconds after two losses no more
than a minute apart within six tiles of the assigned metal patch.
The second also requires two nearby troops idle or on patrol
when at least two hostiles approach a distant mine. It tests this
extra restriction on top of the pause.

At the first different order, identify the workers sent back under
the old exception. Follow those IDs in both runs for five minutes.
Count their deliveries on all assignments and deaths to the opponent.

| Test | Same workers | Return orders | Metal | All receipts | Killed |
| --- | ---: | ---: | ---: | ---: | ---: |
| Pause | 18 | 18 → 5 | 380 → 182 | 410 → 287 | 2 → 3 |
| Posted defenders | 4 | 4 → 0 | 95 → 0 | 95 → 135 | 0 → 0 |

Neither change saved these crews. The standing patrol rule still
has a useful result worth testing separately. Twenty minutes after
the change worker deaths were 34 lower across the five seats,
with four improvements. Those armies had 77 more units and their
combined exchange improved by 5,895. At five minutes worker deaths
were level. We cannot attribute the later change to the original
four miners. Try reserving a real escort for the trip and separate
the patrol rule from the fixed pause before adopting either.

## The Copper reserve

When at least three minutes of production were still needed for
Bronze, allow the existing replacement purchase up to twelve fielded
and paid units instead of six. Keep its affordability check and the
limit of half a minute of extra production. Count the existing home
alarm orders separately. All four first changes were accepted
`relief.alternate` orders with `rebuild=1`.

Two minutes later these towns had **nine more** army units in total.
That became one more at five minutes, eight fewer at ten and
40 fewer at twenty. At ten minutes, raw exchange was worse in
all four by a total of 4,400 resources. Worker deaths were eight
higher and ten more buildings were lost. Bronze changed by +594,
+206, +73 and −60 seconds. An affordable recruit can still delay
the next purchase that matters.

One unfinished game had a large effect on the resource comparison.
Seat two on 66603 accounted for a 14,418 metal drop, larger than
the entire 13,000 drop. The early exchange problem persists when
excluding it. Next examine how the replacement force fights and
how the group rebuilds, before raising the target again.

[Starts](results/classic_pace_crew_safety_games.csv) ·
[First change](results/classic_pace_crew_safety_orders.csv) ·
[Triggers](results/classic_pace_crew_safety_start.csv) ·
[Events](results/classic_pace_crew_safety_events.csv) ·
[First orders](results/classic_pace_crew_safety_orders_at_change.csv) ·
[Worker IDs](results/classic_pace_crew_safety_crew.csv) ·
[Five-minute losses](results/classic_pace_crew_safety_deaths.csv) ·
[Window totals](results/classic_pace_crew_safety_timing.csv) ·
[Paired endpoints](results/classic_pace_crew_safety_cases.csv) ·
[Summary](results/classic_pace_crew_safety_measures.csv) ·
[Outcomes](results/classic_pace_crew_safety_score.csv)
