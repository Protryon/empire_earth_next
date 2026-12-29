# Paying for Copper and upgrading worked mines

## Decision recorded before confirmation

A Standard Prehistoric land town can spend its finite food replacing
workers even after ordering Copper. Meanwhile a citizen request can
block promotion of every mining settlement. Test a combined change
against the immediately preceding release, `fd6c0f33b7`.

* Preserve the opening workforce of 32 residents on land when
  saving for Copper. Above that, use the existing single replacement
  allowance, ordinary reserve and emergency checks. The old blanket
  exemption extended to 75 residents including boats.
* In the opening, let each safe settlement beside a full crew
  qualify even beyond the normal Town Center count. A pending hire
  can coexist with that promotion from Stone through Bronze once 44
  residents remain on land. The town must be free of a home alarm.
  Use only the standard garrison grant path for these exceptions.
* Check for promotions at least once a minute in Stone and Copper
  with the grant. Keep shorter intervals, including the first town.

Freeze scripts at `150453bbfa`. Use 51901–51924, excluding all the
development and rescue games. Run one previous mirror and both
seat changes per map from Standard Prehistoric to victory or minute
300. Use Medium Classic, random civilizations, Small Continental and
balanced Low and High resources. Keep the same PGO simulator, assets,
logging and scoring as the [opening confirmation](CLASSIC_OPENING_MINES.md#second-confirmation).

The primary measure is the signed win margin per map. Give a win
+1, a loss −1 and a game at the limit zero, then average the two
changed seats. Report the median, signs, sign test, weakest quarter
and range after dropping any one map. A positive mean that survives
every omission supports a strength improvement. A tie or small lead
needs a separate decision on the direct improvements, with no
claim of a win-rate gain.

To check the mechanism, separate carried metal from drop-off bonuses
and compare stocks and paid iron. Check civilians consumed by
garrisoning separately from enemy kills. At 60, 75 and 90 minutes
look for stalled Copper, early army weakness and food loss. At the
common endpoint compare raw and income-adjusted combat losses and
net resources after removing new stock. A material increase in stalls
or a pattern of defenseless towns warrants a revision even on a higher
average. Report any setup or callback failure.
