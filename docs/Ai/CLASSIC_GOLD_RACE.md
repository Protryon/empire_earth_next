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
