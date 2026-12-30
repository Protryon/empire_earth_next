# Classic since the Game 7 review

## Direct comparison registered before the games

The [Game 7 review](CLASSIC_GAME_7.md) used `5303cb261f` for
its diagnostic rematch. The original playtest log does not contain
an exact revision. Use the rematch policy as the reference. Compare
it directly with the shipped policy at `3e3e92b977`, including
the [outpost guard](CLASSIC_STAFFED_OUTPOSTS.md) and
[first fishing boat](CLASSIC_FIRST_BOAT.md) decisions.

Run the reference on both sides of 24 fresh maps, 56901–56924.
Then replace one seat at a time with the new version, leaving
its opponent on the reference. The map is Small Continental,
Standard, Prehistoric, random civilizations, Medium difficulty,
balanced personality. Use High resources on seeds with remainder
0 or 3 modulo 4 and Low on the rest. Hold the PGO simulation
executable `aa654b35d77b`, data `a278a638706f95e4` and
language `78dadc79d9427c8b` constant. Use ordinary random draws,
no scripted interference and the deposits and spending logs.
Keep all seats, including unchanged trajectories.

Score a victory as +1, defeat as −1 and a draw or unfinished game
as zero. Primary measure is the average across maps of the mean
of their two replacement seats at 300 minutes. Report wins, losses
and unfinished games at 150, 210 and 300. Include paired map
uncertainty, median, sign test, sensitivity to leaving out any one
map and weakest quarter. Report the individual outcome reversals.

Check Copper, Bronze, workers, army, deposits, gold and iron, held
wood, spending, citizen deaths, raw military exchange and exchange
adjusted for usable income. Compare the same seat through the earlier
end of each pair. Separately examine the towns at 60, 75, 90 and
100 game minutes, keeping track of how many pairs reach each mark.
Check how often an opening actually stalls. Inspect the binding
resource and local circumstances of the biggest reversals before
choosing another experiment.

This comparison measures the combined policy against a fixed reference.
It cannot isolate any one rule, establish the result on other map
types or reproduce the player's original three-way game.
