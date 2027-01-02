# The first crew on a contested mine

A well placed early crew can keep a rival off a mine for most of the
opening. On 83 maps there were 115 known iron or gold deposits more
than 18 and at most 40 tiles from **both** town origins. By minute 75,
106 of those deposits had supplied just one player with repeat loads.
The side that sent miners first led on 102 of the 110 producing sites.

Proximity explains much of this. The closer town led on 90. Among
the 96 producing sites in games with a winner, the winner led on 63.
The same game can contribute several mines. Use that association to choose
earlier claims for testing. It cannot tell us how many wins to expect.

## Count deliveries on both sides

From the repository root run

```sh
python3 tools/classic_ai/mine_control.py "$HOME/game-8.log" --claims --players 1 2 --through-ms 4500000
```

The [reader](../../tools/classic_ai/mine_control.py) gets deposit
locations from either player's supply reports. Orders must belong to
the measured player. A later report can identify a worker's earlier
target even if that seat never included it in a supply report.
`reported_ms` marks the first report from that player naming the
deposit. Only a separate scout trace can tell when Classic noticed it.

Use `ordered_ms` for the first accepted gather assignment, `first_ms`
for the first attributed deposit and `repeat_ms` for the first repeat
load. A first load could have been on the worker already. The conservative
amount `later_credited` drops the first load of each assignment.
A missing deposit trace gives blank quantities. A traced seat without
a delivery gets zero. The reader uses the first reported town positions
as origins. It cannot measure unreported mines or observe a worker's
entire path.

## How long did the first crew hold the site?

Use only unchanged Classic mirrors from blocks 65301 through 65916,
seeds 01–16 in each hundred. These are seven different panels on the
same simulator. Each game has the same AI on both sides. Keep reports
through minute 90. Discard 65502 because one seat lacked a town report.
The remaining 111 games named 203 deposits on 89 maps within 40 tiles
of both towns. The narrower table below also excludes deposits within
18 tiles of either town. Distance is straight line. Travel, visibility
and safety still determine whether either player can work a site.

| Minute | Neither | One | Both | First to order leads | Nearest leads |
| --- | ---: | ---: | ---: | ---: | ---: |
| 35 | 77 | 38 | 0 | 38/38 | 36/38 |
| 45 | 40 | 74 | 1 | 73/75 | 66/75 |
| 60 | 11 | 103 | 1 | 100/104 | 87/104 |
| 75 | 5 | 106 | 4 | 102/110 | 90/110 |
| 90 | 3 | 101 | 11 | 100/112 | 90/112 |

[Minute 75 by seat and revision](results/classic_pace_gold_race_claims.csv)
and [all checkpoints](results/classic_pace_gold_race_windows.csv)
include the home deposits too. The checkpoint columns named `loads`
give **amounts** in repeat loads. In the minute 75 file `loads` is a
count and `later_credited` is the corresponding amount. `guard` in the
checkpoints is the first report of an armed tower within six tiles.
Verify its weapon range separately.

## Look at the job before changing scouting

In 65815 the second player had seen gold deposit 31 at 15:36.
It was 32 tiles from town. At Stone the claim covered 30 tiles.
The usual dispatch rules allowed a safe 40-tile walk but the economic
search for an extra mine stopped at the claim. Merely opening the job
sent workers at 31:24. Rushing a crew out at Stone without a tower
exposed them. The most promising version directed an already funded
tower to the mine at 20:13. The first gather order followed at 20:18.
The opponent previously ordered that mine at 33:25.

Repeat deliveries from deposits 29 and 31 at minute 50 went from
0–485 to 562–0. The same seat had 735 more total gold and the opponent
had 801 less. But the claiming army had only 11 soldiers against 37.
In the original game it had 36 against 31. Holding the mine, spending
its revenue and fielding a force are separate tests.

## Eight selected starts

Select the losing side of an outer mine race on eight 658xx maps.
Keep Classic `60c0da32a3` in the other seat. Run each overlay to
minute 51 and measure both sides at minute 50. All map and deposit
selection happens in analysis. The player only has its own explored
resources, positions and threats.

* **Trace** records discovery without changing play.
* **Jobs** opens safe iron and gold work through 40 tiles from Stone
  through Bronze, even with an existing mine.
* **Priority** also fills forward Stone gold first. Rank explored
  sites toward the centre of the map. Avoid the home area.
* **Post** adds to Jobs by placing an unassigned Stone tower at
  forward gold when another tower already exists. Keep explicit
  requests, the normal builder and price checks, and home defense.
* **Both** adds the tower to unconditional forward priority.
* **Posted** only promotes a mine with a tower or foundation within
  four tiles. An unfinished tower cannot grant protection. Ordinary
  travel and danger checks still apply.

These are sums of paired changes. Shared metal includes home sites
within 40 tiles of both towns. Spent subtracts unused stock growth.

| Test | Changed | Shared | Rival shared | All metal | Rival metal | Soldiers | Spent | Citizen deaths | Rival deaths |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Trace | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Jobs | 3 | +465 | −546 | +462 | −939 | +1 | +1,772 | +5 | +8 |
| Priority | 4 | +329 | −1,104 | −811 | −139 | −15 | −920 | +18 | −6 |
| Post | 3 | +746 | −774 | +819 | −1,214 | −11 | −300 | +6 | +6 |
| Both | 4 | +1,152 | −1,092 | +869 | −370 | −18 | −685 | +8 | −7 |
| Posted | 3 | +1,027 | −774 | +1,295 | −1,583 | −24 | −975 | +7 | +7 |

[First differences](results/classic_pace_gold_race_checks.csv),
[outer deposits](results/classic_pace_gold_race_sites.csv),
[seat measurements](results/classic_pace_gold_race_jobs.csv)
and [paired changes](results/classic_pace_gold_race_diff.csv) retain
the individual starts. The production candidate `6291d541e9` reproduces
Posted across all eight starts with [28,728 simulation checks and
22,131 commands and samples](results/classic_pace_gold_race_replay.csv).
This removes the diagnostic prints and shares the site ranking across
tower placement and worker dispatch.

Take Posted to both seats on fresh 66101–66116 against `8de01719e9`.
Compare it with the simpler Jobs option if the first crews sacrifice
military readiness. The pilot deliberately chose seats that lost a
race. Only three changed. Treat a claim advantage as a local effect.

## First independent test of posted mines

On maps 66101–66116, Classic with the Stone post won 17 games, lost
12 and reached the five-hour limit in three. The strongest result
was control of the mine. The win count alone is inconclusive.

Use one `8de01719e9` mirror and play both seats with `6291d541e9`
against the unchanged policy. Alternate Low and High initial
resources. All 48 games passed the checks for starting state, commands
and simulation agreement before the first different order. Use the
placement reader in `c56977063b`. The old runner missed cases where
the same builder placed the same foundation ID on a different tile.
Match the time, player and foundation ID to both tower receipts before
comparing coordinates. Keep all 32 seat comparisons. Orders changed
in 23 seats across 14 maps.

### Did the towers secure gold?

In 21 starts the player put at least one tower at forward gold before
Copper. Five placed two. All 26 towers finished. Twenty-four hit an
enemy and ten fell by minute 90. Every one of the 26 mines paid out
repeat deliveries while its tower stood. Opponents made no repeat
delivery from any of them in those windows.

For a matched comparison, use only the **first** such order per seat.
Take the same deposit in the mirror. Count subsequent deliveries
during each worker's assignment. The first may include metal carried
from an earlier job. All 21 deposits were identifiable on both sides
of both games. Fourteen were within 40 tiles of both town origins.

| Repeat gold credited at the first site | Earlier policy | Posted |
| --- | ---: | ---: |
| Our income through minute 60 | 8,375 | 16,657 |
| Rival income through minute 60 | 1,577 | 0 |
| Our income while the tower stood | 22,923 | 35,417 |
| Rival income while the tower stood | 4,806 | 0 |
| Our income after the tower fell | 2,846 | 858 |
| Rival income after the tower fell | 1,282 | 915 |

Use the candidate's completion and loss times for both sides, stopping
at minute 90. Of the first 21, nine towers fell. Even these nine
lasted a median 45 minutes after completion. Their mines delivered
10,854 repeat gold while covered against 5,976 over the same intervals
in the mirrors. One original builder died before completion and
another worker finished the job. Windows after destruction are shorter
where the tower lasted longer. These measurements describe control of
a site rather than the isolated value of its tower.

### Economy and military readiness

Each cell shows the mean change in our lead over the other player,
followed by its median. Take the difference between games for each
seat, then average both seats on the map before comparing maps.
Positive casualty numbers mean we lost more relative to the opponent.

| Lead | Minute 60 | Minute 90 |
| --- | ---: | ---: |
| Gold deposited | +386 / +438 | +946 / +1,069 |
| Iron deposited | +85 / 0 | +309 / 0 |
| Deposits less stock on hand | +526 / +124 | +3,312 / +3,829 |
| Land workers | +7.8 / +7.3 | +11.0 / +6.5 |
| Land citizen deaths | −3.3 / −2.5 | −5.8 / 0 |
| Army count | +0.1 / +0.3 | +4.5 / −2.3 |
| Military losses at listed cost | −57 / −108 | −533 / −411 |

By minute 90 the gold lead had grown on 12 maps and shrunk on two.
Omit any one map and the mean gain ranges from 858 to 1,026.
The balance of military losses improved on ten maps and worsened on
four. Army size is a concern. At 60 minutes we had 100 fewer soldiers
in total, while our opponents had 102 fewer. Spending on our soldiers
was up 416 in total, with an extra 10,560 spent on ages. At 90 our
army lead was worse on nine maps, although the lead in current hit
points times attack improved on nine. Review towns that stopped at six
defenders while waiting for Bronze.

At the earlier finish in each pair, mean and median changes were
+7.6 and +3.3 soldiers, −7.5 and −4 citizen deaths, +3,517 and
+664 raw military exchange. Adjusting exchange for income after
stock growth gave +4,721 and +1,588. The win record moved from 5–5
at minute 150 to 13–11 at 210 and 17–12 at 300. At the limit five
maps favored the change, two went against it and nine tied. The
two-sided sign test gives 0.45. Check the interaction with the newer
opening and woodcutter rules over 66501–66516. Test the Game 8
three-player map separately.

### Records

* [Games](results/classic_pace_posted_gold_games.csv),
  [first orders](results/classic_pace_posted_gold_orders.csv),
  [score](results/classic_pace_posted_gold_score.csv) and
  [time limits](results/classic_pace_posted_gold_outcomes.csv)
* [Matched positions](results/classic_pace_posted_gold_cases.csv),
  [endpoint measures](results/classic_pace_posted_gold_measures.csv),
  [timings](results/classic_pace_posted_gold_early.csv) and
  [deposits](results/classic_pace_posted_gold_sites.csv)
* [All posts](results/classic_pace_posted_gold_posts.csv),
  [first towers](results/classic_pace_posted_gold_first.csv) and
  [same deposit in both games](results/classic_pace_posted_gold_mine.csv)
* [Map results](results/classic_pace_posted_gold_balance.csv) and
  [changes by seat](results/classic_pace_posted_gold_changes.csv).
  `lost` counts land citizens killed by the enemy. `dead` counts
  military losses with a listed cost. `paid` counts orders from
  barracks, archery ranges, stables and siege factories. It excludes
  ships and cannot be used as a count of every military unit produced.

To check one game, run
`python3 tools/classic_ai/mine_control.py game.log --posts --through-ms 5400000`.
Use `--players 1 3` to compare two particular seats in a larger match.
Enable deposit tracing. Blank income means the record lacks a working
tower or a delivery trace. Keep a separate row for each collector.
Do not sum overlapping tower windows. The reader follows upgraded
tower IDs and reproduces both collectors for all 21 first posts.

## Second test with the newer opening

Use `76fceeb7ea` against `c56977063b` on 66501–66516, again with
one mirror and both seat substitutions. Nineteen of 32 order
sequences changed. Keep the other 13 in the comparison. The score
at 150, 210 and 300 minutes was 7–5, 9–11 and **14–13 with five at
the limit**. Four maps improved, two worsened and ten tied. The
paired sign test gives 0.69. Across the two blocks the count is
31–25 with eight at the limit against their respective controls.
There is still no clear win-rate result.

All 20 early posts were built. Nineteen fired and six fell. All
20 deposits produced repeat gold under cover. For the first post
in each of 16 affected starts, hold the tile and time interval
fixed in the mirror. Repeat receipts rose from **17,936 to 30,839**
while rival receipts fell from 2,349 to zero. On the five first
towers that fell, receipts before the loss rose from 3,251 to 8,706.
These are selected locations and intervals. The economy of the
whole town matters too.

| Change in our lead, map mean / median | Minute 60 | Minute 90 |
| --- | ---: | ---: |
| Gold delivered | +227 / +195 | +359 / +390 |
| Iron delivered | +10 / −2 | −352 / −326 |
| Deposits less stock | −210 / +8 | +2,157 / +4,098 |
| Land workers | +3.6 / +1.8 | +0.5 / +5.8 |
| Land citizen deaths | 0.0 / −1.8 | +5.9 / +1.3 |
| Army count | −6.3 / −6.3 | −5.2 / 0 |
| Military losses at listed cost | +121 / +83 | +120 / −128 |

At 90 minutes our towns deposited 5,795 more gold in total and
the opponents 5,678 less. The gold lead improved on 12 maps again.
Omit any map and the mean gain stays between 189 and 593.
The loss of iron offset most of that gain in combined metal at
this point. The median army deficit at minute 60 disappeared but
the mean deficit persisted.

At each pair's earlier finish our own metal rose by a mean 840 and
median 1,243. Our army changed by −1.1 / +0.3, workers by −3.6 / −0.8
and land citizen deaths by **+15.6 / +1.8**. Raw military exchange
improved by +1,015 / +175 and exchange adjusted for income after
stock growth by +1,558 / +883. The civilian risk is real. The
decision to adopt the rule rests on repeatable gold control,
including gold denied, and the gain in resources put to use.

Keep the first Stone tower for home. With a spare tower, try a
reachable known gold patch toward the center within dispatch
distance. Retain route safety and threat checks. This uses the
mainland job rules. It does not send a builder across water.

[Games](results/classic_pace_posted_opening_games.csv),
[orders](results/classic_pace_posted_opening_orders.csv),
[seats](results/classic_pace_posted_opening_cases.csv),
[summary](results/classic_pace_posted_opening_score.csv),
[measures](results/classic_pace_posted_opening_measures.csv),
[outcomes](results/classic_pace_posted_opening_outcomes.csv),
[early ages](results/classic_pace_posted_opening_early.csv),
[sites](results/classic_pace_posted_opening_sites.csv),
[posts](results/classic_pace_posted_opening_posts.csv),
[first posts](results/classic_pace_posted_opening_first.csv),
[deliveries](results/classic_pace_posted_opening_mine.csv),
[leads](results/classic_pace_posted_opening_balance.csv) and
[seat changes](results/classic_pace_posted_opening_changes.csv).

## Should a town stop at one forward tower?

On the Game 8 map (1370106640), replace the human with Classic
and retain the original civilizations and opponents. Blue has
ordinary sight and needs real garrison occupants. In the first group only
Red and Yellow keep the usual Classic permissions. In the second
group all three have ordinary sight and need real garrison occupants. This
exercises the same start. Human orders are absent.

| Policy in Blue / opponents | Blue land workers / army at 135 with Classic opponents | All with ordinary sight |
| --- | ---: | ---: |
| Previous / previous | 165 / 63 | 222 / 57 |
| Posted / previous | 0 / 0 | 225 / 174 |
| Posted / posted | 155 / 38 | 0 / 0 |
| One forward post / previous | 258 / 64 | 139 / 32 |
| One forward post / one forward post | 258 / 64 | 209 / 95 |

In the first collapse Blue posted both (91,93) and (56,95) and
reached Copper 6m06s sooner. Both towers fell around minute 85.
Of 161 land citizens killed from minutes 75 to 110, 105 died
to trebuchets and 18 to catapults. The same expansion with the
other opponents produced a very different result. Treat an army
with siege approaching a mine as a defense problem as well as a
staffing problem.

Test `093306a87a`'s limit of one forward post on the five
original starts that ordered a second. Apply just the limit to
the first block's posted policy and keep its opponents. Thirty
minutes after the first different command, the capped towns had
26 more soldiers and 13 fewer citizen deaths combined. By minute
90 they had 80 fewer workers, 72 fewer soldiers and four more
citizen deaths. Keep the second post possible. Investigate home
reserves during the Bronze advance.

[Policy and permission key](results/classic_pace_posted_blue_test.csv),
[town samples](results/classic_pace_posted_blue_samples.csv),
[posts and deliveries](results/classic_pace_posted_blue_posts.csv),
[Blue casualties](results/classic_pace_posted_blue_casualties.csv),
[buildings lost](results/classic_pace_posted_blue_lost.csv),
[checks on the selected five](results/classic_pace_posted_blue_single_proof.csv),
[first different orders](results/classic_pace_posted_blue_single_orders.csv),
[ages](results/classic_pace_posted_blue_single_phase.csv) and
[follow-up](results/classic_pace_posted_blue_single_from.csv).
The 300-minute request in this last table is clipped to the actual
90-minute pilot end. Use the time in milliseconds.
