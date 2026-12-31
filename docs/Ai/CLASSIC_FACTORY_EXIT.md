# A working exit for the siege factory

On [the 31 clean release maps](CLASSIC_RELEASE_COLUMNS.md#which-soldiers-had-artillery-support),
82 of 171 soldiers who died to towers before their guns landed a
hit came from one side of one game. **That side won**. This is
a repair to a specific failure with a large tactical cost. The
match result alone would have given no reason to investigate.

## What happened on 61027

Use player one, `3098eb7f38` against `2b8e411853`, with the
same map and civilizations as the release run. A factory went
up beside a shoreline at 19,50. Three open tiles to its north
connected to the rest of town through 21,48 and 21,49. During a
rush of building orders, the first local hospital took those
two tiles. Units already leaving on the other side were unaffected.

The [local buildings](results/classic_pace_factory_exit_buildings.csv)
and [tile readings](results/classic_pace_factory_exit_tiles.csv)
are from just after ordering the factory and at the departure of
group 32. Each row of readings covers x = 13 through 27. The dots
pass the town connectivity test. F marks factory, B other buildings,
X a failed terrain connection, ~ no land and g gold. The engine
can report connectivity through a building. Overlay the footprints
before deciding whether units can get out.

| y | At 88:30 | At 109:59 |
| --- | --- | --- |
| 48 | `XXXXXXX...BB.BB` | `XXXXXXX.BBBB.BB` |
| 49 | `XXXXXX....BB.BB` | `XXXXXX..BBBB.BB` |
| 50 | `XXXXX.FF.......` | `XXXXX.FF.......` |
| 51 | `XXXX..FF.BBBBBB` | `XXXXBBFF.BBBBBB` |

The first gun stayed at 20,49 in all 141 observations with that
group. In the same 141 observations the second moved from 19,49
to 20,48. The game kept accepting commands. After the upgrade,
trebuchets in later groups still occupied this strip. The
[gun positions](results/classic_pace_factory_exit_positions.csv)
include the group's centre, the gun's order and the actual tile
at each observation.

## Decision

Keep preferring a site with a margin. In a crowded town, a hospital
can also fit beside existing buildings. If there is a siege factory
within six tiles, mark the nearby buildings and check the edges of
the proposed footprint. Use the same bounded flood fill as
[tower placement](CLASSIC_TOWER_EXITS.md). Reject a closed area of up
to 12 tiles only when it touches a factory exit and there is also
an open side. Continue the existing search. A separate small pocket
is insufficient, and a single open route is enough to keep a site.

This changes no spending priorities, unit speed, pathfinder, combat
orders or production targets. The [site tests](../../tools/classic_ai/production_site_tests.lua)
cover the closed strip, a reopened route and an unrelated pocket
next to a different building. Tight hospital sites are the only
new checks. Other buildings could still seal a factory.

## Same start with the placement rule

The first changed command came at 6,399,620 ms. The first
hospital started at 6,451,946 ms, 52.326 seconds later. The next
attack in both runs departed at 6,598,664 ms with 45 troops,
including two catapults. Different destinations and later
encounters are part of the result. These are the first ten
minutes of that attack.

| Roster outcome | Previous | With exit |
| --- | ---: | ---: |
| Guns that dealt damage | 0 | 2 |
| Seconds to first gun damage | — | 104.538 |
| Damage from guns | 0 | 14,076 |
| Total damage | 5,907 | 15,643 |
| Deaths to towers | 41 | 7 |
| Buildings destroyed | 2 | 4 |
| Towers destroyed | 1 | 1 |
| Enemy workers killed | 4 | 9 |
| Military exchange | −2,730 | −465 |

[Orders](results/classic_pace_factory_exit_orders.csv) ·
[Departures](results/classic_pace_factory_exit_departures.csv) ·
[Combat at two, five and ten minutes](results/classic_pace_factory_exit_combat.csv) ·
[Both economies](results/classic_pace_factory_exit_effects.csv)

Between the sample before the change and minute 150, exchange
improved by 5,785 and worker combat deaths fell from 18 to one.
There were 12 more land workers and **20 fewer troops** at the
end. Deliveries rose by 2,045 while deliveries less stock growth
fell by 5,288. The release had already won this seat and the map
was selected for a severe failure. Keep the tactical result
separate from estimates of overall strength.

## Replay checks

The [checks](results/classic_pace_factory_exit_checks.csv) cover
the common prefix of each run. Times are game milliseconds.
The positions-only build matched the release through minute 150
on three seats with 31,632 checks and 45,152 records. With local
tile readings added, 61027 P1 still matched through minute 112.
The first trial rejected any pocket near a factory. The narrower
rule detected the actual three-tile strip at the same time and
matched that trial through minute 150.

Run the placement rule without the extra tracing on top of the
frozen release, leaving the opponent alone. The ordinary build
matched all 10,544 checks and 14,090 records of the narrow trial
through minute 150. Keep the [two natural ends](results/classic_pace_factory_exit_ends.csv).
The earlier policy won at 243:32, the changed one at 195:35.
The clock difference includes the changed target, later attacks
and the rest of the economy. Treat it as a single example.

Use `0e9c1517e3` for the change on the active line and
`3098eb7f38` plus that change for the reproduction. The two-minute,
five-minute and ten-minute combat rows follow each soldier on the
departure roster through upgrades and reassignments. The economy
table uses the half-minute sample before the first different
command, and 300 indicates the common end at minute 150.
The order history includes all training sites, hospital starts
and exit decisions. Task and departure records are restricted
to the first 30 minutes after the changed order.

The other four selected seats had attacks with casualties before
their guns hit. They match the unmodified release through minute 150
on all 42,176 checks and 56,492 records. These checks cover 61004 P2,
61014 P1, 61021 P2 and 61024 P2. The site change left their different
tactical problems intact.
