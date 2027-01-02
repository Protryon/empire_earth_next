# Artillery for island assaults

The [long island games](CLASSIC_ISLAND_REMATCHES.md) sent over
1,500 troops ashore with only one identified ranged artillery piece.
Buying a gun did little on its own. The attack planner also needs to
put the gun in a group that will actually board.

## What ships

From Bronze onward a regular land attack can use the existing battery
plan on Standard islands. [Army formation](../../data/ai/classic_lua/army.lua)
looks for at least twelve land troops and either a siege request or
a known fortification. It uses existing siege slots first, then
replaces some fighter requests to reach about one gun in six, up to
six. Explicit rosters, naval formations, Deathmatch and Planets keep
their previous rules.

[Purchasing](../../data/ai/classic_lua/purchasing.lua) can pay for
an outstanding request with non-food resources set aside for an
epoch change. This still needs available resources, room, a legal
unit, a working economy and a force of at least twelve. It funds
one at a time. The first pair can draw from that reserve. Guns
three and four need a waiting group. From Renaissance through
Industrial the limit falls to two, with at least 32 troops, a waiting
force and no immediate threat at home. Ordinary spending still works.

## Compare formation and purchase rules

Use the same four Prehistoric lobbies, eleven players and PGO binary
as the [fishing study](CLASSIC_ISLAND_FISHING.md). Compare each
player at 120 minutes. These are development games. Both sides
change in each pair, so the results identify a delivery problem
and give a limited check on the costs. They cannot establish an
advantage against a fixed opponent.

The first purchase pilot (`gun`) buys a standing pair at 24 troops or
four guns at 48 while respecting reserves, with no formation change.
`trim` adds just the formation request to the prior. `mix` uses those
formations with the pending-request funding rule described above.
The first pilot uses a different payment rule, so only the
`trim` to `mix` comparison isolates access to the reserve.

| Policy | Trained | First landings | Troops | Guns landed | Observed | Lost | To towers | Enemies killed | Buildings destroyed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Before return fire, shoal | 0 | 14 | 165 | 0 | 140 | 106 | 46 | 24 | 9 |
| Purchase alone, gun | 14 | 13 | 150 | 0 | 136 | 100 | 44 | 28 | 9 |
| Formation alone, trim | 2 | 11 | 102 | 0 | 102 | 71 | 27 | 14 | 7 |
| Both, mix | 38 | 15 | 191 | 12 | 172 | 115 | 53 | 63 | 11 |
| After return fire, wet | 0 | 19 | 197 | 0 | 135 | 104 | 52 | 43 | 10 |
| Both on return fire, beams | 36 | 13 | 147 | 17 | 93 | 66 | 19 | 30 | 10 |

Use [seats](results/classic_pace_island_guns_seats.csv) and
[arrivals](results/classic_pace_island_guns_arrivals.csv).
`debarks`, `sent` and `guns` count the first landing of each group
at that objective. `waves`, `troops` and `gun_landed` are the original
event counters. Repeated visits can reuse a roster. Combat columns
follow those first arrivals for five full minutes. A late landing
contributes to troop counts only. Guns are identified by class.
A building kill is credited to the landing party.

With return fire, the new groups landed 50 fewer troops across
eleven players. The mean change was −4.5 and the median was zero.
Metal gathered fell 1.5% (−313 mean, −209 median), and metal spent
fell 7.1% (−1,465 mean, −417 median). The army at the cutoff grew
by 170 (median +12). Six of ten observed parties were wiped out,
against eleven of sixteen previously. Keep watching for troops
waiting at home, especially where a guarded shore blocks landing.

## Change one player at a time

On 67004 and 67024 change each side in turn against the return-fire
opponent. Select `seat == changed` in the
[four comparisons](results/classic_pace_island_guns_single.csv).
The [changed games](results/classic_pace_island_guns_single_arrivals.csv)
include the other side's crossings.

| Through minute 120 | Before | With batteries |
| --- | ---: | ---: |
| Guns trained and landed | 0 / 0 | 10 / 4 |
| Troops landed | 68 | 66 |
| Observed for five minutes | 51 | 66 |
| Lost in five minutes | 42 | 42 |
| Enemy units killed | 4 | 15 |
| Enemy buildings destroyed | 1 | 6 |
| Metal gathered | 76,232 | 75,645 |
| Metal spent | 74,379 | 67,154 |

All four guns came ashore for player one on 67004. That force
accounted for twelve of the fifteen unit kills. Keep the change for
its ability to deliver the first guns, with no claim of a consistent
combat gain. The next test is whether the navy actually covers a
landing and how the infantry responds when cavalry rushes the guns.
