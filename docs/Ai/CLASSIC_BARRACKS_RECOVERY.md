# Replacing the last barracks

Classic now asks to rebuild a lost barracks even if it cannot yet pay
for another soldier. Construction could spend the wood while the town waited
for a recruitment request. This was especially costly after saving a fishing fleet
[only to lose the army](CLASSIC_GAME_8_FLEETS.md).

[Strategy](../../data/ai/classic_lua/strategy.lua) remembers a loss.
[Purchasing](../../data/ai/classic_lua/purchasing.lua) checks for a
surviving barracks or foundation before adding one request. A second
barracks elsewhere ends the emergency. This applies to the mainland
jobs economy from Stone on, during a home defense or with fewer than
eight troops. It does not alter the opening.

Protect the wood for one payment if current income can cover it
within four minutes. Give the current irrigation and emergency food
orders precedence. With at least fifteen citizens' worth of food
banked, an extra plot or granary can wait. No age, training, or
technology is granted. Failed placement releases the wood for the
remaining construction pass. The ordinary site, builder, threat and
resource checks still apply.

## Three selected losses

Both fishery replays face `82d0246caf`. The third faces the game 8
policy `e01b328c62`. Keep the map, seat, PGO executable and opponent
fixed within each pair. Compare `37c00e4e82` against the rebuild
rule on that base. Replaying the final implementation `d33dddb9c9`
on the newer island release reproduced the candidate's checks and
orders on all three maps. All games ended in a loss. These are
diagnostics selected for the loss of the last barracks.

| Map and seat | Before | After | End of game before → after |
| --- | --- | --- | --- |
| 64021 / 1 | No start in 412 s | Same orders | 101:48 → 101:48 |
| 64022 / 1 | No start in 2,985 s | Foundation after 118 s | 102:36 → 107:37 |
| 65413 / 2 | Foundation after 295 s | Foundation after 150 s | 107:31 → 108:32 |

On 64022 the old queue trained 106 citizens between the destruction
and the end of the game. It requested a replacement after 419 s.
The new request came after 511 ms. On 65413 the first two new
granaries started **after** the replacement instead of taking its
wood. That barracks was itself destroyed near the end.

Across the two changed games, from the last common sample preceding
the first different order to the last common sample, the revised AI
spent 4,424 more, received 3,319 more metal and lost 20 fewer
citizens. The military exchange fell by 3,700 at list prices and
5,745 relative to income. Keeping a town producing can expose a weak
counterattack. The decision here is to restore the ability to recruit.
Improving the subsequent fight remains open.

[Matched checks](results/classic_pace_rebuild_checks.csv) ·
[Orders](results/classic_pace_rebuild_events.csv) ·
[Loss to first foundation or game end](results/classic_pace_rebuild_intervals.csv) ·
[Follow-up](results/classic_pace_rebuild_followup.csv) ·
[Purchasing tests](../../tools/classic_ai/barracks_tests.lua)

All times in the tables are simulation time. In the follow-up file
`minutes=300` denotes the end of the common observation, even in
shorter games. The interval file continues to each game's own end.
An empty queue time means no new order was logged during that
interval. `started=0` marks a censored wait.
