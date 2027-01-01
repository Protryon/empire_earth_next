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

## Result on the frozen maps

All 160 games ran to the agreed stop with no errors or reported
drift. Keep the tactical changes. The package did **not** establish
a win rate gain over its predecessor. Several hundred fewer soldiers
died to towers in the measured assaults, yet military replacement
cost rose across the whole game. More work is needed on defense
between assaults and the transition out of Bronze.

The three numbers in each result are wins, losses and open games.
There were no draws. The signs count maps ahead, tied and behind
after both seat orders. The last column gives a descriptive 95%
interval from 10,000 resamples of whole maps.

| Opponent | Minute | Games | Map signs | Mean | Median | Interval |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Previous | 150 | 9 / 8 / 47 | 2 / 29 / 1 | +0.016 | 0.00 | −0.031 to +0.063 |
| Previous | 210 | 17 / 18 / 29 | 2 / 27 / 3 | −0.016 | 0.00 | −0.078 to +0.047 |
| Previous | 300 | 23 / 26 / 15 | 1 / 28 / 3 | −0.047 | 0.00 | −0.141 to +0.016 |
| Fixed | 150 | 18 / 5 / 41 | 14 / 17 / 1 | +0.203 | 0.00 | +0.109 to +0.297 |
| Fixed | 210 | 32 / 9 / 23 | 20 / 10 / 2 | +0.359 | +0.50 | +0.219 to +0.500 |
| Fixed | 300 | 41 / 13 / 10 | 18 / 13 / 1 | +0.438 | +0.50 | +0.281 to +0.594 |

Against the previous release the two-sided sign test gives
*p* = 0.625 on only four nonzero maps. Removing any one map leaves
a mean from −0.065 to −0.016. At minute 300 the Low results were
12 / 13 / 7 and High 11 / 13 / 8. Against the fixed paid reference
the corresponding records were 20 / 4 / 8 and 21 / 9 / 2.
The sign test gives *p* = 0.000076 and the range on removing a
map is +0.419 to +0.468. That comparison includes all the earlier
changes since the fixed reference.

[All games](results/classic_pace_fields_games.csv) ·
[Resource splits and uncertainty](results/classic_pace_fields_result.csv) ·
[Map results](results/classic_pace_fields_maps.csv) ·
[Open positions](results/classic_pace_fields_open.csv)

### The cost of fighting

Match each seat to its own run in the previous mirror. The first
two columns average 64 seats at the last common sample. Fourteen
seats issued the same orders through the comparison. For the change columns
average each map's two seat differences first. Each row's low quarter
is the mean of its eight lowest map changes. For deaths and own losses,
lower is better. Each figure is rounded independently.

| Measure | Previous | Current | Mean change | Median change | Higher / lower | Low quarter |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Land workers | 100.4 | 105.4 | +5.0 | 0.0 | 15 / 11 | −46.6 |
| Army | 62.1 | 58.6 | −3.5 | 0.0 | 15 / 13 | −43.2 |
| Strength | 5,199,373 | 4,657,629 | −541,743 | −33,185 | 11 / 18 | −3,271,105 |
| Worker combat deaths | 171.6 | 167.4 | −4.2 | −1.5 | 13 / 17 | −100.1 |
| Food | 89,143 | 86,483 | −2,660 | 0 | 15 / 15 | −21,220 |
| Wood | 44,116 | 44,729 | +613 | +1,199 | 20 / 10 | −4,900 |
| Stone | 13,719 | 13,735 | +16 | +82 | 19 / 11 | −2,265 |
| Iron | 28,100 | 27,988 | −112 | +76 | 17 / 12 | −3,262 |
| Gold | 26,851 | 26,565 | −287 | +21 | 16 / 13 | −4,165 |
| Combined metal | 54,952 | 54,553 | −399 | +134 | 17 / 12 | −7,231 |
| Receipts excluding wood | 157,814 | 154,771 | −3,043 | +509 | 17 / 13 | −29,445 |
| Total receipts | 201,930 | 199,499 | −2,430 | +1,068 | 18 / 12 | −31,845 |
| Stock growth | 53,420 | 51,000 | −2,419 | +1,027 | 18 / 12 | −21,823 |
| Wood stock growth | 13,546 | 13,503 | −43 | +489 | 19 / 11 | −6,194 |
| Receipts less stock growth | 148,510 | 148,499 | −11 | +144 | 16 / 14 | −13,566 |
| Own military losses | 39,373 | 42,038 | +2,665 | +188 | 19 / 11 | −3,768 |
| Enemy military losses | 39,517 | 40,787 | +1,270 | −20 | 14 / 16 | −6,563 |
| Raw exchange | 144 | −1,251 | −1,394 | −308 | 12 / 18 | −10,827 |
| Exchange relative to receipts | 142 | −2,148 | −2,290 | −276 | 14 / 16 | −18,058 |
| Relative excluding wood stock growth | 159 | −2,350 | −2,509 | −468 | 12 / 18 | −18,138 |
| Relative excluding stock growth | 21 | −1,750 | −1,771 | −200 | 13 / 17 | −14,685 |
| Net lead excluding stock growth | −18 | −2,641 | −2,623 | +127 | 16 / 14 | −29,429 |

Estimate the amount spent from new income by subtracting positive
stock growth, capped at receipts of each resource. Spending down
opening reserves earns no extra credit. A typical map gained metal and spent a little
more. The mean fell for both. Stored wood barely changed on average.
Food accounts for most of the reduction in receipts.

Raw exchange subtracts own replacement costs from enemy costs.
The relative measure scales each side's losses to a common income
using both economies. Repeat the calculation first after discounting
wood stock growth and then after discounting growth across all five
resources. Net lead compares both players’ remaining receipts less
worker, military and support losses. The mean
change in raw exchange stayed negative even when omitting one map
at a time, from −1,934 to −543.

[Common samples](results/classic_pace_fields_samples.csv) ·
[Seat differences](results/classic_pace_fields_seats.csv) ·
[Map estimates](results/classic_pace_fields_effect.csv)

[Stock adjustments by seat](results/classic_pace_fields_bank.csv) ·
[Sensitivity to stock accounting](results/classic_pace_fields_bank_summary.csv)

### Fields and age progression

The University renewed a Granary reservation 20 times across 18
towns. In those same 18 seats at minute 60, Granary starts rose
from 54 to 55 and staffed fields from 296 to 300. At minute 90,
starts fell from 173 to 166 and staffed fields from 956 to 882.
All 18 reached Bronze in both versions. The mean gain was 11 seconds
and the median zero. This subgroup is selected by an event in the
candidate. It cannot isolate the effect of the reservation.

Across all 64 seats, the latest field counts at minute 90 totaled
3,386 and 3,308. Every seat had reported by then. At minute 60
seven per version had yet to report and count as zero. Staffing
measures live orders. A start is an accepted construction order.
The earlier budget correction helps a queued building compete for
wood, but these maps give no evidence of a sustained increase in
food or spending. In maps with both seats still observable, spending
changed by +96 per seat at 75 minutes on 32 maps, −173 at 90 on
31 maps and −233 at 120 on 26 maps. These time series use receipts minus the
whole balance at that minute. The opening balance cancels within a pair.

Cap each age time at 150 minutes or the earlier game end. For a
missing arrival use that limit. Count actual arrivals in the first
two columns. Positive seconds mean earlier. A zero median includes
maps where neither policy reached the age.

| Age | Previous | Current | Mean seconds | Median seconds | Earlier / later |
| --- | ---: | ---: | ---: | ---: | ---: |
| Stone | 64 | 64 | 0 | 0 | 0 / 0 |
| Copper | 64 | 64 | 0 | 0 | 0 / 0 |
| Bronze | 61 | 61 | +2 | 0 | 7 / 6 |
| Dark | 54 | 55 | +56 | 0 | 9 / 5 |
| Middle | 49 | 48 | −56 | 0 | 7 / 11 |
| Renaissance | 42 | 39 | −34 | 0 | 10 / 11 |
| Imperial | 24 | 23 | +2 | 0 | 5 / 10 |
| Industrial | 10 | 11 | +30 | 0 | 4 / 3 |
| WWI | 2 | 2 | 0 | 0 | 0 / 0 |

[Age estimates](results/classic_pace_fields_timing.csv) ·
[Arrival times](results/classic_pace_fields_arrivals.csv) ·
[Common time series](results/classic_pace_fields_progress.csv) ·
[Changes by minute](results/classic_pace_fields_gains.csv)


### Who left town and who reached the walls?

Count a land assault request once, including cancellations and
orders still open at the matched cutoff. Count artillery on the
first departure roster. The two, five and ten minute measures
follow those units, including upgrades. A unit may serve in another
attack later. Use the town counts below to measure overall pressure.

| Assaults | Previous | Current |
| --- | ---: | ---: |
| Requested | 540 | 524 |
| Stalled | 124 | 125 |
| Canceled for home defense | 107 | 80 |
| Other or still waiting | 8 | 14 |
| Departed | 301 | 305 |
| Departed with zero guns | 45 | 35 |
| With one gun | 29 | 27 |
| With two or more | 227 | 243 |
| Full ten minutes available | 287 | 290 |
| Troops in these columns | 8,842 | 8,915 |
| Guns / guns that hit a target | 725 / 662 | 743 / 694 |
| Completed enemy buildings destroyed | 1,678 | 1,644 |
| Guard towers destroyed | 273 | 287 |
| Guard towers destroyed by guns | 245 | 274 |
| Troops killed by towers | 1,277 | 995 |
| All column deaths | 5,794 | 5,644 |
| Guns lost | 451 | 447 |
| Raw military exchange | −42,135 | −15,775 |

The share departing without guns fell from 15.0% to 11.5%.
Tower kills per full column rose from 0.95 to 0.99, and deaths
to towers fell from 4.45 to 3.43. The columns still lost more
military value than they destroyed. A tower death requires a
completed structure and a last hit by a column member.

[All requests](results/classic_pace_fields_orders.csv) ·
[Departure rosters and combat windows](results/classic_pace_fields_combat.csv)

### Pressure and shelter

Stop each pair at minute 150 or the last common sample, whichever
comes first. Both versions have 46 full seats and 18 shorter
observations. Include all 64. The only seat without a recorded
land attack in either version was player one on 62408, still in
Copper at the matched stop around minute 88.5. Thirteen seats in
each policy sent no assault column.

| Through 150 minutes | Previous | Current |
| --- | ---: | ---: |
| Land raids | 945 | 901 |
| Land assault departures | 179 | 166 |
| Completed enemy buildings destroyed | 2,413 | 2,532 |
| Guard towers destroyed | 282 | 300 |
| Enemy workers killed | 5,545 | 5,621 |
| Own workers killed | 5,757 | 5,532 |
| Copper / Bronze / Dark | 3 / 7 / 5 | 3 / 6 / 7 |
| Middle / Renaissance / Imperial | 7 / 18 / 14 | 9 / 16 / 12 |
| Industrial / WWI | 8 / 2 | 9 / 2 |

These building counts include all friendly sources with a credited
last hit. Worker deaths require an enemy killer. The direct comparison
shows fewer attacks but slightly more damage by minute 150. The
age mix and the full-game exchange give little reason to assume
later pressure will hold.

Eleven confirmed withdrawals under artillery fire moved 39 distinct
workers in ten towns. Two of these miners died within a minute and
nine within five minutes. Twenty-one delivered something within five
minutes. The same five-minute windows saw 223 town-wide worker deaths
including these crews. Windows can overlap. Both branches had
already been allowed to develop differently, so those remaining
workers alone cannot estimate lives saved. See the
[same-crew comparison](CLASSIC_MINE_SHELTER.md).

[Seat snapshots](results/classic_pace_fields_pressure.csv) ·
[Map changes](results/classic_pace_fields_activity.csv) ·
[Age counts and inactive seats](results/classic_pace_fields_territory.csv) ·
[Exposed crews](results/classic_pace_fields_shelter.csv)

### Matches to revisit

* 62423 was the only double loss to the predecessor. In seat one
  the first different command was near minute 59. By minute 90
  Classic had 126 workers and 12 troops against 167 and 32 in the
  mirror. It was still in Bronze when its counterpart reached Dark.
  At minute 150 worker combat deaths were 126 against 57.
* On 62406 the new version lost one and left the other game open.
  It had 71 and 70 fewer workers in the two seats at matched stops.
  On 62422 it also lost one and left one open. Military exchange fell
  by 27,970 and 27,635 and seat two used 73,685 fewer resources.
* 62425 favored the candidate with an open game and a win. The
  winning seat had 161 more workers but a 9,175 worse military
  exchange. Replacing losses and keeping the economy alive matter
  separately from the efficiency of a particular assault.

The [next release comparison](CLASSIC_RELEASE_GUARD.md) measures the
subsequent guard, construction recovery and miner changes together.
