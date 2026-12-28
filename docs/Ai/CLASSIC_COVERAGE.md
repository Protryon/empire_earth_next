# Classic coverage check

The [method review](CLASSIC_METHOD_REVIEW.md) asked what happens
outside two-player Small Continental. This is a short safety and
activity check. It cannot rank releases by strength.

## December 28 plan

Use the [same simulator and two most recent releases](CLASSIC_RELEASE_2026_12_28.md).
For each start play twice, once with all seats on `350e18bf74` and
once with all seats on `3287277b25`. Keep map, civilizations, teams,
difficulty and starting resources fixed. Use normal privileges with
no additional cheats. Stop at the first result or the time below.
Save every failure and the first affected callback and time if known.
Do not tune the scripts, retry a gameplay failure on another seed or
combine these scores with release wins.

| Seed | Size and map | Players | Difficulty | Start | Resources | Minutes |
| --- | --- | --- | --- | --- | --- | ---: |
| 48101 | Medium Continental | 3 free for all | Medium | Prehistoric | High | 90 |
| 48102 | Large Continental | 2 vs 2 | Hard | Bronze | High | 75 |
| 48103 | Medium Small Islands | 2 | Hard | Prehistoric | Low | 90 |
| 48104 | Small Large Islands | 2 | Medium | Industrial | High | 60 |
| 48105 | Medium Continental | 2 | Hard | Renaissance | High | 60 |
| 48106 | Small Small Islands | 2 | Hard | World War II | Deathmatch | 30 |
| 48107 | Medium Continental | 3 free for all | Hard | Digital | Deathmatch | 30 |
| 48108 | Small Planets Earth | 2 | Hard | Space | Deathmatch | 30 |

The primary result is crashes, missing or invalid games and script
errors including instruction overruns. Report actual outcomes and
inspect a live town going ten minutes without an accepted order or
a delivery. Treat these as warnings. A town at the population limit
can reasonably have nothing to buy, for example. Show peak naval
and air units where relevant. Check whether anyone builds a combat
spacecraft on Planets. No single map can establish coverage of an
entire mode.

For a separate estimate of instruction use, repeat with `ai.used()`
immediately after each callback in a temporary script. Keep the
original games as the safety test. Check simulation samples and orders
against those games. Flag divergent profiles separately. The meter
has 1,000-instruction granularity for Lua, includes charged host calls
and can itself perturb the outcome.

## Space Age follow-up registered before the new games

In the Earth game on 48108, four completed docks per player produced
no observed fleet by minute 30. A diagnostic run exposed ten waiting
corvettes per player by minute one. The first samples with a finished
dock showed just 85 and zero gold, below the price of 200 gold and
200 iron. All 775 checks and 957 commands through minute 11 matched
the original. In a pilot holding enough metal for one ship, combat
ships appeared at minutes six and nine. The existing [production
test](../../tools/classic_ai/space.py) on seeds 2 and 5 across five
planets improved from 19 to 20 players with a combat ship. Keep these
as development cases.

Freeze the release at `3287277b25` against the same release with only
`purchasing.lua` replaced (SHA-256
`b89ff2d730111cb18971ccda730c385efefedacca506f8a45540118c3dc01008`).
Hold one requested hull's price in Space Age Deathmatch on space maps
when a space dock exists or is queued. Stop protecting it when a hull
is being trained or alive.

Play both versions on 48201 and 48202 with the production test's
unchanged settings and all five planets. Then play both versions on
48203–48206 using the two active seats from 48108 and a 20-minute
limit. Score each setting separately. The primary question is whether
each player fields at least one corvette, fighter or capital ship by
minute 20. Report carrier-only fleets separately. Compare the same
players at five and twenty minutes for accepted ground training
(non-flying soldiers that move on land), citizen training and errors.
Inspect every new failure. These are production checks. A ship
leaving a dock cannot establish that the AI knows how to win with it.
