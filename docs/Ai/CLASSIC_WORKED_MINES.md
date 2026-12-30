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

## Development games

The [trial means and medians](results/classic_pace_town_trials.csv)
use the [same 16 seats](CLASSIC_OPENING_MINES.md#development-runs) as
the opening study on maps 51401–51416. Each control is now the
`fd6c0f33b7` opening playing itself. The columns below are changes in
the mean at minute 90 with one side replaced.

| Trial | Rule | Metal | Drop-off bonus within metal | Food | Workers on land | Army | Citizens killed by enemy |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| protect154 | Reserve food after the initial allowance | −1 | −10 | −12 | −1.7 | +1.9 | −0.7 |
| full159 | Let every fully staffed mine qualify | +363 | +252 | −196 | −3.4 | +10.4 | −2.3 |
| queue160 | Allow promotion while hiring | +499 | +294 | +737 | +14.9 | +7.8 | −5.4 |
| staff163 | Hiring and reserve | +481 | +301 | +1,032 | +17.6 | +10.4 | −3.4 |
| fuse162 | All three rules | +1,506 | +1,497 | +245 | −0.6 | +5.4 | −4.4 |
| window164 | All three plus a one-minute review | +2,437 | +2,169 | +260 | +10.4 | +17.9 | −9.2 |

The two promotion changes interact. An ordinary citizen request can
sit in any age queue, and hiring can continue for much of the opening.
Removing the cap does little for a town that still skips its turn
whenever a request exists. Eligible sites also need a timely review.
The regular review was five minutes apart. Keep the original review
interval after Copper. The exception to the hiring veto lasts through
Bronze and still requires a full crew, including in Bronze.

The selected version improved combined metal on 16 of 16 seats,
including iron on 14 and gold on 16. It took an extra 6.6 identifiable
residents per seat for garrisons. The [development ledger](results/classic_pace_town_pilot_budget.csv)
accounts for the extra 1,080 iron as 766 in purchases, 302 in stock
and 12 residual. The spending included 413 on ages and 298 on troops.
Compare the full distributions on fresh maps before estimating the
size of the gain.

### Copper during a raid

The [rescue cases](results/classic_pace_town_rescue.csv) are selected
diagnostics. On 51809 seat two, narrowing the food exemption reached
Copper at 87.78 and cut citizen deaths to 70 from 90 by minute 90.
On 51817 seat two both attempts collapsed. Two other seats on that
set were unchanged at minute 90. These games kept the previous
`01a29fa3f5` opponent.

For the 517xx rows use the seven seats still in Stone or with at
least 28 citizen deaths by minute 60 of the first mine trial.
Replay each with the shipped opening, then with the food exemption
narrowed, against that same older opponent. Both variants in six
pairs reached minute 90. Copper reach rose from four to six, citizen
losses fell from 416 to 326, and army size fell from 127 to 105.
A further trial allowing ten emergency defenders instead of six
while saving for an age lost one of the two Copper rescues. On
51716 seat two it left 16 land workers in Stone instead of 46 in
Copper. Keep the previous emergency limit. In the CSV `to2` and
`ask2` are capped at the comparison time. Check `epoch` for actual
reach.

### Two alternatives for the first raid

[First-raid comparisons](results/classic_pace_town_raids.csv)
measure both sides of the whole map from the earlier departure,
including fighting at home. The 3, 5, 10 and 15 minute columns are
changes from the same clock in the control. A missing window means
the games did not cover it. `exchange` values enemy losses less own
losses at list price, and `denial` uses that sign for citizen deaths.

On the opening before `fd6c0f33b7`, counting ordered replacements
toward the reserve brought the first raid forward on 14 of 16 maps
(fast150). Of those, 13 supplied five minutes of observations.
The changed towns saved seven citizens but killed five fewer and
improved the sum of exchanges by 920. Looking for three visible
miners changed no opening in eight. Using recent sightings instead
changed the choice in four (scout151). Those four lost another
480 in exchange and killed five fewer workers in ten minutes.
On the shipped opening the faster departure changed six of the
first eight games (guard153). They killed nine more workers in ten
minutes but seven fewer by fifteen, and the fifteen-minute exchange
fell by 1,160. Keep the current departure and targeting rules.

## Results on fresh maps

Adopt the combined opening. The [72 games](results/classic_pace_town_games.csv)
completed without a setup or callback failure. The previous policy
playing itself produced 10 first-seat wins, 9 losses and 5 games
at the limit. Replacing one seat at a time gave **23 wins, 17 losses
and 8 at the limit** for the new policy. Mean signed margin per map
was +0.125, median zero. Six maps improved, two worsened and 16 tied.
Dropping any one map left +0.087 to +0.152. The weakest six averaged
−0.167. The paired map bootstrap interval (95%) was −0.021 to +0.271,
with two-sided sign p = 0.289. The direction and direct effects support
release, with uncertainty about the size of the win advantage.

| Metric at minute 90 | Previous | New | Median paired change |
| --- | ---: | ---: | ---: |
| Iron delivered | 6,490 | 7,604 | +1,145 |
| Gold delivered | 5,878 | 6,973 | +924 |
| Food delivered | 20,081 | 20,058 | −110 |
| Workers on land | 137.5 | 137.7 | −2 |
| Army | 45.3 | 60.5 | +13.5 |
| Citizens killed by the opponent | 37.1 | 27.3 | −4 |

Read the [opening comparisons](results/classic_pace_town_rollup.csv)
and [15 minute windows](results/classic_pace_town_phases.csv) as 48
seat comparisons on 24 maps. At minutes 60, 75 and 90, Copper or
later went from 39, 45, 46 to 43, 45, 45. Bronze or later went from
4, 28, 40 to 4, 30, 44. At 90 the three remaining Stone towns were
51902 seat 2 and 51917 seat 1 (149 and 111 citizens killed, both
lost before minute 103), and 51913 seat 2 (25 killed, later reached
Bronze). The last town also stalled in the control. Two of the 48
new towns still ended the matched observation in Stone, as before.

### Where the extra iron went

The [budget](results/classic_pace_town_budget.csv) attributes 52,565
of 53,468 extra iron by minute 90 to the difference between credited
and carried quantities. For gold the split was 52,131 of 52,535.
The combined bonus grew on all 48 comparisons. [Mining orders](results/classic_pace_town_iron.csv)
averaged 18.35 in Copper against 17.73, and 19.51 in Bronze against
19.59, conditional on both games reaching the measurement. These
gains mainly reflect better drop-offs at existing crews. There is
still a separate question of how to secure more mines.

Mean recorded iron payments went up 996 per game, including 642
on troops and 351 on age changes. Stored iron rose 195. The mean
unexplained balance changed by −77, so these are observed payments,
not an exact accounting identity. Distinct sites with accepted
garrison orders rose from 3.29 to 9.10. The trace can identify the
first citizen on each group order. It matched 10.12 off-map removals
per game to those orders, up from 3.90. Other removals including
unmatched group members rose from 0.58 to 0.73. Keep these separate
from enemy kills. See the [budget method](CLASSIC_OPENING_BUDGET.md).

Across [matched endpoints](results/classic_pace_town_effects.csv)
raw military exchange summed to +23,930, up from −3,020. Exchange
adjusted for income after removing new stock rose from +4,571 to
+70,143. Net deposits after stock changes rose by 306,645. One
remaining failure was 51905 seat 2. Between minutes 210 and 225
it lost 105 soldiers, including 73 musketeers, while killing 15.
A replay matched 15,808 checksums to minute 225. The town had
waited about 29 minutes while behind with age requirements
outstanding. Check how those requirements are authorized.

### Stone raid trace

The separate trace change `79021d00c4` now records the members of
Stone parties as well. Replaying the 16 development seats to minute
90 matched all 101,344 checksums. Fifteen of the first 16 parties
scored a hit. Of 119 sent, 99 struck an enemy. The parties killed
21 citizens, including nine at or recently working metal. These are
roster observations, distinct from the map-wide comparisons above.
