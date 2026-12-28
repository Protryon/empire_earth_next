# Classic release comparison after the coverage fixes

The [first release check](CLASSIC_RELEASE_2026_12_28.md) established
a baseline and exposed stalled games. The [coverage work](CLASSIC_COVERAGE.md)
led to fixes for ships, scouts, aircraft and farms. Does that bundle
change the outcome of a normal game starting in Prehistoric? Do the
opponents still survive long after losing all buildings and workers?

## Registration

Freeze **`dfc83bc86f`** against the previous tested release
**`3287277b25`** and the fixed December 19 anchor **`7901a983cd`**.
Use PGO simulator SHA-256
`9ec10009657fe2480e35bc7dfdbc11a486d7883c516a81bf476b7cc54330019b`
for every seat. This simulator allows eligible parked aircraft to
depart on orders for **all** versions. The test compares Classic
scripts on one runtime. It cannot isolate the effect of the Rust
change. Use the [flight trials](CLASSIC_AIRCRAFT.md) for that.

Use 49001 through 49032, with the [same design](CLASSIC_RELEASE_2026_12_28.md#frozen-games).
Each map gets five games, 160 in all. Use Small Continental, Medium,
Prehistoric, normal draws, random civilizations fixed to seats,
balanced personality and High resources on remainders zero and three
modulo four, Low otherwise. Keep the previous mirror for both single
seat comparisons. Play both seats against each opponent until a win or
300 minutes. Verify class and map settings, actual scripts, starting
state, tick histories and first changed commands. Preserve all errors
and exclude failed pairs as before. Count every complete map including
those with no changes. Keep a separate account of the maps on which a
command changed. Do not adjust the rule or replace a seed mid-test.

Use the [same primary endpoint and uncertainty estimates](CLASSIC_RELEASE_2026_12_28.md#decisions-and-reporting).
Score wins less losses divided by two per map against the previous
release at 300 minutes. Record open games separately at 150, 210 and
300 minutes, give each map equal weight, report both opponents
separately and keep recent metal as a diagnostic only. Compare the
surviving populations at minutes 60 and 75 and inspect any collapsed
or stranded sides at the cap. In the paired comparison, describe
the initial order and the effect on income, combat and town survival.
Report duplicated games, especially where an unchanged seat can make
a release look more precise than the data support.

The specific endgame check is whether a side with no buildings and
no land workers remains at the **300-minute cap** for at least 30
consecutive game minutes in that state. Include naval survivors.
This can expose failure to close. It cannot tell us whether the enemy
knew where to look. The old release, the anchor and the current
scripts can all be the stranded side. Use traces before proposing
a search change. Keep this measure secondary regardless of sign.
