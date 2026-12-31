# Classic with defended mines, war rafts and upgraded artillery

## Frozen comparison

On 31 December 2026, before the first run, choose 32 fresh starts,
61701–61732, and keep the five games per map from the
[previous comparison](CLASSIC_RELEASE_COLUMNS.md). Use the
same paid PGO executable, data stamps, Classic permissions, random
civilizations, Prehistoric start and alternating pairs of Low and
High resources. The paid baseline remains fixed. Compare these
revisions together on this panel.

| Role | Revision |
| --- | --- |
| Current | `a2c3e6b0c6` |
| Previous | `3098eb7f38` |
| Fixed | `a42fb5d22b` |

Run a previous mirror, a substitution of each seat against the
previous opponent and both seats against the fixed opponent. End
on defeat or 300 game minutes. Keep all results, including ties,
early endings and towns that never use any new feature. Preserve
interrupted games and identify those maps separately.

The primary comparison uses wins minus losses from the two games
against the previous policy per map at minute 300. A draw or an
unfinished game contributes zero. Report win, loss and open
counts at minutes 150, 210 and 300, map signs, mean, median,
sensitivity to removing each map, a two-sided sign test and a
descriptive bootstrap interval over maps. Report the fixed opponent
and resource splits separately.

Compare each changed seat with the same seat in the previous
mirror through their last common sample. Average both seat
differences before summarizing maps. Show worker deaths, workers,
military strength and army size, metal, receipts by resource,
unspent wood, spending, raw exchange and exchange adjusted for
income. Review the worst losses and age transitions.

Use the following measures to interpret the result. They are
secondary and overlap.

* Compare fishing receipts and enemy kills of fishing boats
  through minute 90. Count [priority purchases](CLASSIC_WAR_RAFT.md)
  and actual launches on the current side.
* Check assignments at [covered mines](CLASSIC_GUARDED_METAL.md),
  new tools and metal receipts. Standard permissions still grant
  garrison credit. The [paid crew comparison](CLASSIC_MINE_CREWS.md)
  studies the setting without grants separately.
* Count batteries, live conversions to [Trebuchets](CLASSIC_TREBUCHETS.md),
  escort upgrades and holds for the [Middle Age](CLASSIC_MARCH_TIMING.md).
  Measure tower losses, buildings destroyed and own troop losses
  over complete ten-minute intervals from departure. Include
  towns with no departures when counting how often armies launch.
* Check whether the new policy keeps the game running without
  interruptions. Show the original errors and any corrected runs
  separately.

This measures the whole release, including the other changes since
`3098eb7f38` in the [release ledger](CLASSIC_RELEASES.md).
Use the individual studies to isolate decisions.
