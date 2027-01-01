# Classic with paid field expansion and protected siege orders

## Comparison frozen on 1 January 2027

Use 32 fresh starts on 62401–62432. Freeze the candidate at
`6c4e5e7d48`, the [previous release](CLASSIC_RELEASE_BATTERIES.md)
at `a2c3e6b0c6` and the long-running paid reference at `a42fb5d22b`.
Use the same PGO executable and data stamps, ordinary Classic
permissions, random civilizations, Prehistoric starts and alternating
pairs of Low and High. Give each policy its own Lua files, including
the shared modules that the runner loads for that seat.

Play five games on each map. Use the previous mirror, one change in
each starting seat against the previous policy and both seat orders
against the fixed policy. Run to defeat or 300 game minutes. Keep
unfinished games, draws, unchanged starts and positions that never
encounter any of the new rules. Report errors and interrupted maps
separately. Exclude the entire affected map from the paired estimate.

The primary outcome is the per-map mean of the candidate's results
against the previous version at minute 300. Count a win as +1, a loss
as −1 and an open game or draw as zero. Show each horizon at 150, 210
and 300 against both opponents. Include the resource split, signs,
mean, median, a two-sided sign test on nonzero maps, a descriptive
bootstrap interval over maps and the range obtained by omitting each
map in turn.

For the previous comparison, match each seat to its own mirror
through the last common sample. Average the seat differences on each
map first. Report worker and army size, losses, military strength,
age, metal, receipts, stored wood and actual use across all resources.
Keep raw military exchange for tactics and show exchange relative
to economic strength and a version adjusted for stock growth. Check
the weakest quarter as well as the mean and median.

### Questions for this release

* Do [Granary budgets](CLASSIC_GAME_8_FOOD.md#give-the-queued-granary-another-chance-at-wood)
  translate into staffed fields, spending and earlier Bronze?
  Check the exposed workers at a [shelled mine](CLASSIC_MINE_SHELTER.md)
  separately from the number lost town-wide.
* How often does a [waiting column](CLASSIC_BATTERY_RELEASE.md)
  set out with no artillery? Keep canceled orders in the denominator.
  Report guns, completed buildings destroyed, tower deaths and
  troop losses through ten full minutes after departure.
* How much pressure does the release sustain through minute 150?
  Compare land attacks, completed enemy buildings lost, worker
  casualties and the age distribution. Count towns with no attack.

The release also includes [separate gun withdrawals](CLASSIC_PAIRED_GUNS.md),
[standing bow purchases](CLASSIC_HOME_ARCHERS.md),
[quarry access](CLASSIC_HOME_QUARRY.md), siege factory clearance
and a coastal search budget. See the [ledger](CLASSIC_RELEASES.md)
for the individual tests. The release comparison measures the
combination. The tower targeting pilots remain outside the release.
