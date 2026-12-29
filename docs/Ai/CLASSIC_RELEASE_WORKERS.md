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

## Results of the long check

**Accept the additional Copper Town Center for its metal bonus.**
The bonus rose on 30 of 31 maps observed at minute 90. The
candidate won four more games than it lost against the previous
release. That margin survives removing any one map, but the
median is zero and a win rate improvement is uncertain. Several
other changes are in this comparison. Use the
[separate test](CLASSIC_MINE_TOWNS.md) for the effect of the
extra upgrade alone.

The game scripts in these starts are the frozen versions above.
The later [Standard Space ship budget](CLASSIC_COVERAGE.md#standard-ship-results)
is also present in the integrated release. It is limited to Space
maps and does not apply on these Continental starts.

### Results by opponent

Wins and losses are from the candidate's seat. Open at 150 and
210 includes games still running. At 300 it means the time cap.
The two opponents have different denominators.

| Opponent | Game minutes | Maps | Wins | Losses | Open |
| --- | ---: | ---: | ---: | ---: | ---: |
| Previous | 150 | 32 | 9 | 8 | 47 |
| Previous | 210 | 32 | 23 | 19 | 22 |
| Previous | 300 | 32 | 29 | 25 | 10 |
| December 19 | 150 | 26 | 38 | 0 | 14 |
| December 19 | 210 | 26 | 47 | 1 | 4 |
| December 19 | 300 | 26 | 49 | 2 | 1 |

* Against the previous release, mean map margin at 300 minutes
  was +0.0625, median zero. Five maps favored the candidate, 25
  tied and two favored the opponent. The two-sided sign probability
  is 0.453. Dropping each map in turn gives +0.032 to +0.081.
  The central 95% bootstrap interval is −0.031 to +0.156. Only
  51018 gave the candidate both wins.
* Against December 19, the mean was +0.904 and the median +1.
  The candidate was ahead on 24 maps and tied on two. The
  weakest mean after dropping one was +0.90. This is a comparison
  with an older player that also struggles with the current
  instruction limit.
* Six games hit the older opponent's 300,000 instruction limit
  during its fast response. Exclude both seats against that
  opponent on 51006, 51013, 51020, 51024, 51026 and 51032.
  Retain all previous-release games. The mirror, the previous
  release and the candidate had no callback failures.
* There were 150 distinct simulation recordings in 154 valid
  games. Four seats reproduced the mirror, 51003 player one,
  51005 player one, 51022 player two and 51025 player two.
  Every map had at least one changed seat. No time-capped game
  ended with a side missing both land workers and buildings
  for 30 minutes.

### Workers, economic activity and combat

The seat in the mirror is the baseline. For each measure,
calculate the difference for each seat and average those two
differences on a map. Totals below sum seats. The mean and median
refer to those map averages. Keep only fully observed maps for
that measure. On 51005, player two won at 73:55 in the mirror
and 72:36 when playing the candidate. Player one lost at 73:55
in both. Keep these results and the minute 60 readings. Omit
this map at 75 and 90.

| Measure | Maps | Previous | Candidate | Mean change | Median change | Up / same / down |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Workers at 60 | 32 | 6,373 | 6,352 | -0.33 | 0 | 8 / 13 / 11 |
| Army at 60 | 32 | 1,987 | 1,879 | -1.69 | 0 | 8 / 14 / 10 |
| Armed land troops at 60 | 32 | 1,937 | 1,825 | -1.75 | 0 | 9 / 13 / 10 |
| Land strength at 60 | 32 | 2,648,407 | 2,477,510 | -2,670.27 | 0 | 12 / 11 / 9 |
| Workers at 75 | 31 | 7,426 | 7,456 | +0.48 | -0.50 | 13 / 2 / 16 |
| Army at 75 | 31 | 2,431 | 2,361 | -1.13 | -2.50 | 10 / 2 / 19 |
| Workers at 90 | 31 | 8,548 | 8,698 | +2.42 | -1.00 | 13 / 1 / 17 |
| Army at 90 | 31 | 2,937 | 3,011 | +1.19 | +2.00 | 18 / 1 / 12 |
| Armed land troops at 90 | 31 | 2,832 | 2,899 | +1.08 | +1.00 | 18 / 2 / 11 |
| Land strength at 90 | 31 | 9,364,398 | 9,458,423 | +1,516.53 | -2,214.50 | 13 / 0 / 18 |
| Credited metal at 90 | 31 | 691,995 | 711,145 | +308.87 | +214.50 | 25 / 0 / 6 |
| Carried metal at 90 | 31 | 675,819 | 680,614 | +77.34 | +41.50 | 19 / 0 / 12 |
| Bonus metal at 90 | 31 | 16,176 | 30,531 | +231.53 | +214.50 | 30 / 1 / 0 |
| Bronze by 90 | 31 | 49 | 53 | +0.06 | 0 | 4 / 27 / 0 |
| Civilian combat deaths | 32 | 8,848 | 8,685 | -2.55 | -1.00 | 15 / 1 / 16 |
| Of these, naval kills | 32 | 683 | 669 | -0.22 | -0.25 | 14 / 2 / 16 |
| Deliveries excluding wood | 32 | 7,066,227 | 7,335,883 | +4,213.38 | +2,802.00 | 23 / 0 / 9 |
| Military exchange | 32 | -24,445 | -46,775 | -348.91 | +783.75 | 19 / 0 / 13 |
| Adjusted for income | 32 | 993 | 31,436 | +475.67 | +684.12 | 20 / 0 / 12 |
| Adjusted after storage | 32 | 7,538 | 44,568 | +578.59 | +733.92 | 19 / 0 / 13 |
| Net lead after storage | 32 | 60,929 | 284,716 | +3,496.67 | +1,630.00 | 18 / 0 / 14 |

A worker is a land citizen. The game census calls a broader group
an army, including ships and support units. The two rows for
armed land troops and their strength come from each player's
own view within a second of the target time. At minute 75 this
report is missing for **every** second seat. Keep only the census
at that time. The last eight rows use the last common census per
seat. The exchange adjustment weights each side's losses by the
opponent's share of deliveries, doubled so it equals the ordinary
exchange at equal incomes. The net lead deducts worker, support
and military losses from each economy.

Of the extra 19,150 credited metal, 14,355 came from bonuses
and 4,795 from extra loads. At minute 90 the increase was
7,395 on Low and 11,755 on High. A map gained 215 bonus
resources per seat at the median, with a mean of 232. Dropping
one map leaves a mean increase between 212 and 239. The
corresponding range for total receipts is 265 to 339. One
additional Low seat and three additional High seats reached
Bronze by that reading.

At the last common census, wood deliveries fell by 21,861.
Positive growth in stored wood, capped at wood delivered, fell
by 41,007. The extra deliveries were mainly food (+162,755),
gold (+47,848) and iron (+46,837). Discounting growth in **all**
stocks, the net advantage after losses rose from 60,929 to
284,716, with a positive mean after removing any one map.

The military numbers tell different parts of the story. At list
prices the AI lost 52,240 more military value and killed 29,910
more. The raw exchange got worse by 22,330. The median map
improved, and removing 51013 alone reverses the average.
Accounting for the two incomes while discounting stock growth
gives a gain of 37,030, but this mean also changes sign on
removing one map. Retain both views. Neither establishes a
general improvement in fighting.

Two of the most expensive starts, 51026 and 51027, each turned
a timeout for one seat into a loss. Together those two maps added
559 civilian deaths across their four seats. Overall civilian
combat deaths fell by 163. An apparently better total can still
include towns that lost most of their population.

### The early army gap

At minute 60 the candidate had 108 fewer units in the army
census. In the 22 seats where the first changed order was an
early Copper garrison, the difference was −112. The 37 seats
without a changed order yet had exactly the same numbers.
The other five seats contributed +4. By minute 75, 36 observed
seats had changed first at that garrison, with 91 fewer units.
At minute 90 this group had 43 observed seats and 160 **more**
units. Its membership changes at each reading.

On 51015 player two, the garrison at minute 45 took just one
real worker. The town ordered 17 other units instead of 15 in
the next ten minutes, yet lost 14 workers instead of one. Its
army at 60 was smaller by 35. It lost in both versions. On
51012 player two the first garrison at minute 55 took five
workers. Both versions then ordered 18 other units and lost
no workers in ten minutes. Army at 75 was smaller by 45.
Both versions won. Look at battle losses and the timing of
advances before attributing these gaps to the cost of a hire.

### Hiring, grants and the farmers

Of 64 seats, 44 first changed a Copper garrison order, eleven
withdrew farmers, four changed construction and one changed
a gather order on 51026 player one. Four had no change.
The [first orders](results/classic_worker_release_first.csv)
split the five entries marked `other` in the effects table.
All first-order windows below compare the same start and
the same clock against the previous mirror.

* Fifty seats selected the extra Copper site. In the next
  two minutes 48 used the Classic garrison grant. In 38 cases
  the town sent one worker and got four places filled. The
  total ordered was 77, with 180 places filled by grant.
  Group orders reveal only the first ID. Of the 55 known
  workers, 52 moved off map, **none died in combat**, and no
  selected site logged a wait for the promotion. This does
  not establish what happened to the other 22 orders.
* All 44 towns that changed a garrison first paid for another
  citizen before the end of the common observation. The median
  delay increased from 35 to 52 seconds. They ordered 104
  citizens each way in the first minute. In the next table
  orders count units, including each member of a batch. Other
  orders include boats and support. The counts precede any
  cancellations.
* The first farm withdrawals involved 31 workers. At one
  minute, deaths among those workers fell from 12 to two.
  Fewer were killed on the plots in five minutes across town,
  but the rest of town still needs defending. Keep checking
  whether returning to a plot exposes a survivor.

| First change | Window | Citizen orders | Other orders | Total worker combat deaths | Deaths in original farm crew |
| --- | ---: | ---: | ---: | ---: | ---: |
| Copper garrison | 5 min | 575 → 624 | 793 → 719 | 129 → 129 | — |
| Copper garrison | 10 min | 940 → 1,043 | 1,198 → 1,056 | 209 → 238 | — |
| Farm withdrawal | 5 min | 92 → 93 | 132 → 119 | 114 → 101 | 13 → 2 |
| Farm withdrawal | 10 min | 181 → 191 | 267 → 232 | 162 → 179 | 13 → 5 |

Ten minutes after the first changed garrison order, the towns
had received 94,389 metal instead of 90,942. The bonus rose
from 1,289 to 5,939, more than the increase in receipts.

On 51018 player two the town ordered 42 fewer other units
and **20 fewer** citizens in those ten minutes. It started
the garrison about 12 seconds before both sides of the
comparison reached Bronze. It saved for Dark earlier, got
there about seven minutes sooner and had an army of 41
instead of 59 at minute 90, then 59 instead of 35 at minute
110. It won either way. This was the only map where the
candidate won in both seats.

### When did purchases actually stop?

The [pauses](results/classic_worker_release_pauses.csv) begin
in Bronze or later. Require at least four purchase reports in
the same epoch covering 119 seconds or more, no gap over 61.1
seconds, and ten or more reserve deferrals per report. The
same request can count many times. Require no paid training
of units other than citizens after the first report through
the last. Start and end times are in milliseconds. Limit
observation to the shorter game in each seat comparison.

| First qualifying pause per seat | Previous | Candidate |
| --- | ---: | ---: |
| Seats with a pause, out of 64 | 50 | 57 |
| Median length in seconds | 299 | 240 |
| No citizen purchases during that pause | 31 | 33 |
| Ten more minutes observed | 49 | 55 |
| Other training resumed within those ten minutes | 49 | 55 |
| Reached a later age by then | 26 | 26 |
| Recovered the original census army size by then | 21 | 32 |

Looking across all pauses, five candidate seats on four maps
began one with fewer than 24 armed land troops after losing
at least three civilians to enemy action in three minutes.
Take the first such occurrence per seat. In three the enemy
threat exceeded the reported land strength. These were player
two on 51002, 51013 and 51026. The first is the clearest armed
collapse. On 51026 the town also stopped replacing citizens
despite ample food. The [replays and hiring records](CLASSIC_LATE_ALARMS.md#six-land-defenders-through-industrial)
separate that hiring gap from the decision to save for an age.

### Can the last ten minutes of metal replace the result?

In games against the previous release still running at minute
90, the leader in credited gold and iron over the preceding
ten minutes won 50 of the 52 games that finished. Ten more
ended at the cap. At minute 120 it got 45 of 47 and at minute
150 it got 37 of 37. This is informative about the stronger
town in an existing game. At minute 90 it flagged three
changes of leader between the mirror and the trial where
both winners were known. **Only one** was a change in winner.
At minute 120 it missed a change and predicted one that never
happened. Keep playing to the result.

### Reproduce the comparisons

Use [game summaries](results/classic_worker_release_games.csv)
and [same-seat effects](results/classic_worker_release_effects.csv)
together. In the games table, `metal_90` is a ten-minute lead
over the opponent. In the effects table it is cumulative
credited metal for one player. Empty fields mean unavailable.

```sh
python3 -IB tools/classic_ai/release_panel.py \
    --read docs/Ai/results/classic_worker_release_games.csv \
    --effects docs/Ai/results/classic_worker_release_effects.csv
```

The 160 game records and 128 effects were also checked against
separate scores from the individual maps. Both use the same
recordings. The individual scores add no independent games.
