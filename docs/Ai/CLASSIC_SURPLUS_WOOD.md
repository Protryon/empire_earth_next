# Stop adding surplus wood trips once there is a full crew

## The assignment that hiring did not cover

In a test on 55507, seat 1 counted 15 wood jobs for hiring. At
minute 195 it had 44 woodcutters and 34,017 wood. Two versions of
the same town lost more than 100 woodcutters apiece in the 40 minutes
after an order for a second tower. The hiring plan already allowed
for builders and replacements. The [idle assignment pass](../../data/ai/classic_lua/econ.lua)
kept trying the forest when nearby mining or farm jobs were unavailable.
This could give another tree order to a cutter just released from an
overstaffed crew.

From Bronze, on Standard land with the Prehistoric opening, stop
offering **extra** wood trips with at least 10,000 wood and a crew
large enough for both the normal wood jobs and current wood demand.
Keep explicit demand, existing gathering orders and other idle jobs.
Do not substitute a scouting trip when the idle pass skipped the
forest. Falling below the stock or crew requirement reopens those
trips. The [tests](../../tools/classic_ai/shore_watch_tests.lua)
cover both thresholds, a higher requested crew, other work and the
opening and island exclusions.

## Test registered before 55701–55724

Compared with `1d64fab972`, the only gameplay change is
`062e96701a`. Start in Prehistoric and play both seats against
the same Classic mirror, through 300 minutes or the end of the game.
Use the first changed order and the first eligible pause to check
that the opening still matches. Count all 24 maps, including
unchanged games. The pilot selected heavy losses. This panel does
not select maps by the amount of timber or the outcome.

Measure the crew sizes, idle workers, lowest wood reserves, metal,
food, wood and net spending. Count citizen deaths on every job,
including idle citizens, as well as deaths while moving. Compare
5, 10, 20, 40 and 80 minutes after the pause and through the common
sample. Use pairs with full follow-up for the fixed windows.

Check army strength, surviving workers, deliveries by resource, raw
and income-adjusted military exchange, and wins at 150, 210 and 300
minutes. Average the two seat changes per map before comparing map
means and medians. Show the result with each extreme removed. A
drop in total deliveries can be acceptable if it comes from stored
wood and the town has converted the saved labor into a stronger
economy or army. Check for real wood shortages, stalled purchases
and the danger of collecting idle workers in an exposed location.

## Two pilots on exposed crews

I ranked the [earlier 48 seats](results/classic_pace_wood_selection.csv)
by enemy kills of woodcutters from Bronze onward while the seat had
at least 10,000 wood and the last sampled crew exceeded planned wood
jobs. I used the top eight from distinct maps. The crew estimate uses
the last jobs report or 15 before the first report. The assignment
itself checks current orders, including immediate demand.

Both pilots played the selected seat against the same opponent on
`67653402f0`. Each comparison ends at its own last common sample, so
the control can have a different number of deaths in the two rows.

| Stop offering extra wood at | Woodcutter deaths | Idle deaths | All citizen deaths | Median change in workers | Median change in army | Median change in iron + gold |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 10,000 | 1,985 → 886 | 503 → 682 | 3,950 → 3,075 | +17.5 | +11.5 | +4,348 |
| 3,000 | 1,434 → 671 | 273 → 939 | 2,835 → 2,864 | −55.5 | −4.5 | −1,740.5 |

With the 10,000 rule the median town delivered 12,561 less wood
and finished with 11,463 less in store. Median net spending changed
by −305. After the first pause the lowest of 2,182 observed wood
balances was 636. At 3,000 it fell to 25 and 48 of 2,126 samples were
below 500. We kept the more conservative threshold for the fresh maps.

Leaving people idle has a cost. In seat 1 on 55212, 28 idle citizens
died within eight tiles and two minutes of one another in the 10,000
pilot. Inspect the [idle samples](results/classic_pace_wood_pilot_idle.csv)
along with [the local windows](results/classic_pace_wood_pilot_windows.csv),
[losses on every job](results/classic_pace_wood_pilot_jobs.csv) and
[paired outcomes](results/classic_pace_wood_pilot.csv). Even in these
selected games, fewer losses in the forest did not guarantee higher
spending or a stronger town.

## Decision on 55701–55724

Ship the **10,000** rule. It saved trips into danger and almost
all the forgone wood would otherwise have stayed in the bank.
Keep treating idle workers as a separate problem. Do not claim an
improvement in victory rate.

The [72 games](results/classic_pace_wood_games.csv) used Classic
on both sides, both seat assignments against the prior version and
one prior mirror per seed. The frozen trial was `62ff1ba484`.
The same code lands in `7b859b91ac` after other work on attacks and
logging. These results isolate the assignment change on the frozen
base. The [Copper times](results/classic_pace_wood_copper.csv)
and [Bronze times](results/classic_pace_wood_ages.csv) matched for
all 48 pairs. The [first pause](results/classic_pace_wood_gates.csv)
was at minute 113.0 in the median affected seat. All 39 changed
seats on 22 maps first changed commands on or after that pause.
On 55709 seat 2 the first different command came 102.6 seconds
later. Everywhere else that changed it was immediate.

These are [map averages](results/classic_pace_wood_summary.csv)
of [paired seat differences](results/classic_pace_wood_effects.csv),
including all unchanged seats. The last column shows the range of
means after omitting one extreme map at a time.

| At the last common sample | Previous | Current | Mean change | Median change | Omit one extreme |
| --- | ---: | ---: | ---: | ---: | ---: |
| Citizen deaths | 234.8 | 171.7 | −63.1 | −8.8 | −69.1 to −43.8 |
| Workers | 99.8 | 105.7 | +5.9 | −0.5 | +2.8 to +8.8 |
| Army | 57.4 | 59.5 | +2.2 | −0.5 | −1.4 to +6.5 |
| Wood delivered | 54,966 | 42,934 | −12,032 | −11,003 | −12,555 to −11,242 |
| Wood stored from deliveries | 23,557 | 11,681 | −11,876 | −10,438 | −12,392 to −11,022 |
| Food delivered | 99,614 | 105,889 | +6,276 | +373 | +3,955 to +7,072 |
| Iron and gold delivered | 56,227 | 57,540 | +1,313 | +19 | +677 to +1,845 |
| Net spending estimate | 153,707 | 154,697 | +990 | +437 | +418 to +2,023 |
| Military exchange | +246 | −3 | −249 | +540 | −560 to +552 |
| Exchange adjusted for income and stored wood | +303 | +361 | +58 | 0 | −392 to +763 |

[Recorded citizen losses](results/classic_pace_wood_jobs.csv)
fell from 11,269 to 8,242. Woodcutters fell from 4,561 to 1,636,
miners from 1,407 to 1,298, and farmers from 1,349 to 1,286. Idle
deaths rose from 1,598 to 2,298. Deaths while moving fell from
4,785 to 3,512. Movement overlaps the job counts. Among deaths on
wood with 10,000 already in stock from Bronze onward, the
[subset with a recently oversized crew](results/classic_pace_wood_crews.csv)
fell from 3,272 to 266. The log records the occupation at first
contact when available and otherwise uses the current occupation.
The separate movement field describes the action at death.
One cannot infer that every person in that subset had just received
a fallback assignment.

### Where the workers went

[Local windows](results/classic_pace_wood_windows.csv) start at the
first pause, using the same times on both sides. Crew sizes are
averages within the window. Deaths and deliveries accumulate.
The last row uses every pair with a pause to its common sample.

| Minutes | Seats | Cutters | Idle | Food workers | Miners | Wood deaths | Idle deaths | All citizen deaths |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 5 | 39 | −9.8 | +8.8 | +0.3 | −0.1 | −0.3 | +1.0 | +1.0 |
| 10 | 38 | −14.2 | +13.4 | +0.1 | −0.4 | −0.4 | +2.0 | +2.4 |
| 20 | 36 | −17.4 | +15.1 | +0.8 | +0.2 | −5.6 | +3.9 | −2.6 |
| 40 | 33 | −20.1 | +16.7 | +1.2 | −0.1 | −11.8 | +10.8 | −3.5 |
| 80 | 21 | −20.0 | +17.7 | +0.9 | +0.6 | −41.8 | +16.4 | −33.1 |
| Through common sample | 39 | −16.9 | +15.2 | +3.6 | +0.7 | −75.0 | +17.9 | −77.6 |

Across [7,559 samples per side after the pause](results/classic_pace_wood_idle.csv),
the lowest wood stock under the rule was 6,677. No explicit rejection
or dropped building for a wood shortage appeared in this interval.
The samples cannot rule out a brief shortage or a purchase that never
reached the order log. In the first forty minutes estimated spending
fell by 2,067 on average on the 33 pairs with that much follow-up.
Over longer windows the economy often found other jobs for some
of the workers.

The mean idle count rose from 3.5 to 18.7. Even after subtracting
all boats and the planned spare workers from each sample, the mean
excess rose from 1.1 to 6.0. In samples with a farm report in the
last minute, vacant plots could absorb at most 2.8 on average, before
checking safety or walking distance. On 55704 seat 1, 34 idle workers died in one two-minute
window within eight tiles of the first victim. Check where the surplus
can safely wait, whether to slow hiring and which jobs are actually
reachable before sending anyone farther away.

### Pressure and finishes

There were [152 → 163 regular departures](results/classic_pace_wood_departures.csv)
with 4,464 → 5,147 soldiers and 327 → 334 siege weapons.
For groups with ten minutes to observe, the paired runs had
136 → 149 such departures. Changes in participation limit what
we can infer about combat quality from total losses.

| Game minute | Wins | Losses | Open | Maps better / tied / worse |
| --- | ---: | ---: | ---: | ---: |
| 150 | 6 | 7 | 35 | 0 / 23 / 1 |
| 210 | 15 | 13 | 20 | 4 / 18 / 2 |
| 300 | 18 | 19 | 11 | 2 / 19 / 3 |

[Finishes](results/classic_pace_wood_outcomes.csv) are counted
separately from the common samples. The 300-minute sign test on
the five changed maps gives p = 1.0. The map bootstrap interval on
the mean result runs from −0.104 to +0.063. Larger crews and better
raw resource totals alone do not resolve which policy wins more.
