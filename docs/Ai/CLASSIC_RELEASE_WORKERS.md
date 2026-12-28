# Classic after the construction and worker changes

## Registration

Use **`0d2064827f`** as the current script set. Compare this
release with **`dfc83bc86f`** from the
[previous benchmark](CLASSIC_RELEASE_COVERAGE.md), and separately
with the December 19 **`7901a983cd`** anchor. Keep PGO simulator
`9ec10009657fe2480e35bc7dfdbc11a486d7883c516a81bf476b7cc54330019b`
throughout. In this round load each version's own groups, tactics
and navy library. Keep the engine, game data, AI settings, ordinary
random draws and Classic manifest privileges the same for everyone.

The differences include the fix for rejected building sites, hunter
assignments, naval scouting, landing sites and the [automatic field builder](CLASSIC_SPACE_FARMS.md).
The land changes under review are the [small farm withdrawal](CLASSIC_FIELD_SHELTER.md)
and [one extra settlement at a busy Copper mine](CLASSIC_MINE_TOWNS.md).
The second uses the usual Classic garrison grant. Both opponents
keep their original code and the same manifest privileges.

This is the long check for the combination. The short mine trial
measures the additional bonus directly. In this panel, check whether
more metal and earlier upgrades persist against the same predecessor.
For the promotion, require more credited metal and a positive
mean and median bonus difference at minute 90. Check for a
repeated loss of workers in transit or a block on further hiring.
If the mean margin at 300 minutes is still negative after dropping
the worst map, test removal of the promotion before accepting it.
The [plot rescue](CLASSIC_FIELD_SHELTER.md) has a different
question. If the first different order moves farmers, report
their casualties and those in the rest of town over the same
window. Later withdrawals do not have a matched starting point.
Test its removal if end results suggest a repeated cost.

Give the 90-minute metal totals both with and without drop-off
bonuses. Use the same seat in the mirror and only games observed
to that point for the timing comparison. Report earlier finishes
separately. Compare both seats as a map in the main analysis.
For the whole-game economy, align the last common sample and
discount positive stock growth up to observed deliveries of
each resource. This conservative estimate can discount useful
savings for the next age as well.

Play 51001–51032 from Prehistoric on Small Continental, Medium
difficulty, balanced, Standard High on remainders zero and three
modulo four and Low otherwise. Run the previous mirror once, then
change each seat separately against the previous release and play
both seats against December 19. Verify the two civilizations,
starting bonuses, sample settings and script hashes before scoring
each map. Stop at a win or minute 300. Retain interrupted games and
report exclusions by opponent. Keep all valid maps including those
with no changed orders. Report failures without replacing maps.
Compare command and simulation histories up to the first change.

The primary measure is wins less losses, divided by two per map
against the previous release at 300 minutes. Use [the same
reporting rules](CLASSIC_RELEASE_2026_12_28.md#decisions-and-reporting).
Report the mean, median, sign test on non-tied maps, sensitivity to
removing one map, open games at 150, 210 and 300, the number of
distinct games, and which maps actually changed. Use the historical
opponent to check for larger regressions. Keep its result separate.
A gain against one release cannot measure the strength of an
individual rule.

Check workers and military at 60 and 75 minutes, Bronze by minute
90 and metal credited to the tested seat, including drop-off bonus.
Compare army exchange at face value and with income on both sides,
including a sensitivity check without positive stock growth. Look
for workers dying near farms and repeated losses to naval fire.
Record any side still alive at minute 300 with no buildings and
no land workers for at least 30 minutes, including naval survivors.
Keep these secondary even if the primary comparison is flat.
