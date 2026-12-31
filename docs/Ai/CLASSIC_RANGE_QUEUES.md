# Share a long archery queue

In [game eight](CLASSIC_GAME_8.md), Yellow ordered **41 archers at
one range** between 82:02 and 90:08. It started five more ranges
between 95:36 and 101:12. None received an order before the
concession at 112:35. Its first 30 soldiers left at 102:08, more
than 20 minutes after the order to assemble.

The first site was busy. The cost of paying early was that no other
range could share those orders. Construction looked at how many
soldiers were alive, which can still be a lot after the last order
has already been paid.

## Decision for 59101–59124

Test `4af58c84e0` against `0a7198ab75`. Keep the
[earlier tower on a vacant claim](CLASSIC_FRONTIER_TOWERS.md)
on both sides. Use a reference mirror and both candidate seats per
map, the [same PGO simulator and rules](CLASSIC_PRESSURE_FINISH.md),
Prehistoric starts, and a 300-minute end. Keep unchanged games and
cluster both seat changes by map.

When the only completed range would have more than four orders,
ask for a second one first. Keep paying up to four orders there.
Leave further demand in the ordinary purchase queue until a slot
opens or another range is ready. Continue even if the second building
never finishes. Apply this from Bronze through Middle with the
standard workforce policy. Exempt home alarms and immediate calls
for an idle trainer. Keep later construction unchanged.

Check how often the new request happens, when a second site
actually takes an order and whether the first large land attack
leaves sooner. Report the peak list time ordered at one range
within two minutes, with the same observation time per pair.
Include empty sites, army in the field, military exchange before
and after accounting for income, deaths of citizens, metal, net
spending and results at 150, 210 and 300 minutes. A shorter queue
alone doesn't establish a stronger player.

## Six starts on five previously studied maps

These are selected examples. On the 24 reference mirrors from
58601–58624, through minute 150 or the end, 47 of 48 players used
a range. All 47 ordered five or more units at one site within
two minutes. In 32 cases that peak batch represented over six
minutes of list training time. In 29 of those only one range had
appeared. Of 241 range sites observed for at least ten minutes
after construction started, 84 never received an order. A lost
or incomplete building also counts here.

Choose three peaks per seat in those mirrors. Compare the same
opponent (`e01b328c62`) through minute 120 with the original
buyer (`fae956812a`), an early second range (`981cccca5c`)
and that change plus a check on later construction (`28ba2f3ca0`).
The latter requires more outstanding work and at least two orders
at every existing range. Each comparison uses the earlier end of
its two games. Five seats changed. Both experiments kept the five
open games and one loss.

| Measure | Original | Early second | Also limit later sites |
| --- | ---: | ---: | ---: |
| Peak seconds of orders per site, summed over six starts | 4,294 | 3,306 | 3,306 |
| Range sites started | 33 | 35 | 20 |
| Sites taking at least one order | 26 | 23 | 16 |
| Empty after at least ten minutes | 7 | 11 | 4 |

Mean and median differences from the original include the unchanged seat.

| Paired change | Early second | Also limit later sites |
| --- | ---: | ---: |
| Workers | +6.5 / +3 | +6.8 / +6.5 |
| Army | +17.5 / +8 | +1.0 / 0 |
| Civilian combat deaths | −4.7 / −3 | −3.7 / −1.5 |
| Metal collected | −601 / −429 | −342 / −187 |
| Resources used | −1,694 / −669 | −1,653 / −1,623 |
| Military exchange | +828 / +885 | −1,280 / −1,660 |
| Exchange adjusted for resources used | +1,152 / +207 | −1,603 / −2,022 |

The stricter rule eliminated ten productive sites along with three
empty ones. Leave that limit off the fresh maps. Check the extra
empty sites under the simpler rule as a potential cost.

## Put the change in Blue's seat

Use the [game eight replacement](CLASSIC_GAME_8.md#replacing-blue-with-classic)
with the ordinary player restrictions for Blue. Change only Blue's
purchase planner. Keep the other two players on `e01b328c62`.
Before the first different order at 87:18.188, the trial and
reference have identical sequences of 6,144 checksums, 9,053
commands and 525 samples. A preliminary setup that inadvertently
changed the common scripts is excluded. All three runs here use
the original game data and matching opponents.

Blue still buys the same 47 Javelins and six Slingers in that rush.
It now splits the work 28 to 25 across two ranges.

| Blue | Original | Early second | Also limit later sites |
| --- | ---: | ---: | ---: |
| First 30 depart | 108:38 | 99:45 | 99:45 |
| Troops in next large attack | 25 | 43 | 47 |
| Ranges with no training order by 135 | 5 | 4 | 1 |
| Land workers at 135 | 136 | 206 | 204 |
| Army at 135 | 43 | 35 | 65 |
| Metal collected by 135 | 27,084 | 32,789 | 33,057 |
| Resources used by 135 | 89,838 | 99,819 | 109,935 |
| Citizens lost to Yellow, minutes 87–135 | 86 | 51 | 54 |
| Yellow citizens killed by Blue | 14 | 36 | 32 |
| Military exchange with Yellow | −3,450 | −7,630 | −10,595 |
| Adjusted for resources used in the same window | −5,391 | −7,619 | −8,929 |

Each game ended with Yellow two ages ahead of Blue. Only the
stricter rule sent a third large attack before the end. Blue's
economy did better here than the selected two-player games would
suggest. Its armies also lost much more capital. Consider both when
comparing with the [mounted reserve study](CLASSIC_COLUMN_DEFENSE.md).

## Evidence

The [second range](../../tools/classic_ai/pilots/recovery/range-second.patch)
and [combined demand rule](../../tools/classic_ai/pilots/recovery/range-demand.patch)
are alternatives. Apply one with `git apply -p0` to the chosen
base. The selected matches use the same fixed simulator as the
fresh panel. Sum the listed build seconds of accepted training
commands at each individual site in a rolling 120-second window.
Actual production speed, refunds and site losses can change how
long those orders take to complete.

* The reference [peaks](results/classic_pace_archery_peaks.csv)
  and [sites](results/classic_pace_archery_sites.csv) include
  barracks, stables and siege factories for comparison.
* The [workload](results/classic_pace_archery_work.csv),
  [seat results](results/classic_pace_archery_seats.csv) and
  [citizen losses](results/classic_pace_archery_deaths.csv) pair
  each trial with its own observation of the original. In the
  workload file, waves count departures after the first changed order
  with a recorded release of 20 or more and a military purchase
  during formation.
* Blue's [ranges](results/classic_pace_archery_builds.csv),
  [departures](results/classic_pace_archery_departures.csv),
  [economies](results/classic_pace_archery_census.csv) and
  [exchanges](results/classic_pace_archery_exchange.csv) cover
  the three-player rematch through 135. The last table records
  each pair once per interval from the lower seat's perspective.

## The second range opened earlier on new maps

There were 25 new range requests. The trial changed 28 of the 48
seats. The cap on paid orders also applies when another range is
already requested or being built. Those three other changed seats
have no new request.

| Through the earlier end in each pair | Original | Trial |
| --- | ---: | ---: |
| Average peak seconds of orders at one site in two minutes | 460 | 380 |
| Seats with at least two productive ranges | 45 | 46 |
| Ranges observed at least ten minutes without any orders | 65 of 249 | 71 of 258 |
| Seats sending at least one land army of 20 or more | 37 | 37 |
| Land armies of at least 20 starting an attack | 154 | 138 |
| Soldiers in those armies at first attack | 4,945 | 4,469 |
| Smaller armies starting an attack | 21 | 24 |

In the 22 pairs with a new request and at least two productive
ranges on both sides of the comparison, a second site took its
first order a median **12:43 earlier**. In the 21 pairs with a
request and a large army leaving in both games, the first large
attack came a median **five seconds earlier**. Across all 36
matched departures the mean improvement was 3:33 and the median
was zero. The first departure counts the roster at the first
attack task, even if the group had already defended home. A
soldier can serve in several armies. Raiding parties and sea
crossings have separate orders.

The army size and spending results from the six selected starts
did not carry over. Average the seat differences within each map.
Values below include all 24 maps and use the common cutoff.

| Change | Mean | Median |
| --- | ---: | ---: |
| Workers | −6.7 | −0.2 |
| Military | −6.4 | −1.8 |
| Civilian combat deaths | +23.7 | 0 |
| Metal deposited | −1,678 | 0 |
| Resources used | −2,499 | −432 |
| Military exchange | +169 | −654 |
| Exchange adjusted for resources used | −683 | 0 |

At 150 minutes the trial had three wins, four losses and 41 open.
At 210 it had 15, 18 and 15. At 300 it had **18 wins, 22 losses
and eight open**, with one map better, 19 tied and four worse.
Removing any one map still gives a decline in resources used and
in military size. Keep the existing payment policy. To separate
the request from the payment limit, try requesting the second
site while continuing to fund units at the first on the original
six starts.

[Work and departure times](results/classic_pace_second_range_work.csv)
include both the narrower formation measure used in the pilot
and all first attack rosters (`any_march`, `major`,
`troops_sent`, `minor`, `other_sent`). Distinct sites are
identified by the training building, including replacements.
[Games](results/classic_pace_second_range_games.csv) ·
[Seat comparisons](results/classic_pace_second_range_effects.csv) ·
[Map statistics](results/classic_pace_second_range_summary.csv) ·
[Outcomes](results/classic_pace_second_range_outcomes.csv)

## Keep paying while the second range is requested

Tried removing the four-order restriction on the same six diagnostic
starts through 120 minutes. Keep the second range request. This
makes it possible to pay for as many archers as before at the first
range. Hold the opening and the opponent fixed.

The sum of the six peak loads fell only from 4,294 to 4,180 listed
seconds. Across these games the AI had 37 sites instead of 33, but
only 24 took an order, down from 26. Ten were unused over the
measured exposure window, up from seven. Range orders fell from
389 to 375. The army grew on two starts, shrank on two and tied on
two. The two declines were large, 72 on 58601 P1 and 38 on 58619 P2.
Deposits used fell a median 2,407.5 and mean 3,488 per seat.
Civilian combat deaths fell a median 0.5 and mean 3.8.
The five unfinished pairs and one pair of losses give no evidence
of a better finish. Leave the normal training rule in place. Check
when the new building can actually take the next paid order before
adding construction to the queue.

[Training sites](results/classic_pace_pay_range_orders.csv) ·
[Matched games](results/classic_pace_pay_range_games.csv)
