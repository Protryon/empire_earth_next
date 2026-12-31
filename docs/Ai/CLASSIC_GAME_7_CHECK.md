# Classic since the Game 7 review

## Direct comparison registered before the games

The [Game 7 review](CLASSIC_GAME_7.md) used `5303cb261f` for
its diagnostic rematch. The original playtest log does not contain
an exact revision. Use the rematch policy as the reference. Compare
it directly with the shipped policy at `3e3e92b977`, including
the [outpost guard](CLASSIC_STAFFED_OUTPOSTS.md) and
[first fishing boat](CLASSIC_FIRST_BOAT.md) decisions.

Run the reference on both sides of 24 fresh maps, 56901–56924.
Then replace one seat at a time with the new version, leaving
its opponent on the reference. The map is Small Continental,
Standard, Prehistoric, random civilizations, Medium difficulty,
balanced personality. Use High resources on seeds with remainder
0 or 3 modulo 4 and Low on the rest. Hold the PGO simulation
executable `aa654b35d77b`, data `a278a638706f95e4` and
language `78dadc79d9427c8b` constant. Use ordinary random draws,
no scripted interference and the deposits and spending logs.
Keep all seats, including unchanged trajectories.

Score a victory as +1, defeat as −1 and a draw or unfinished game
as zero. Primary measure is the average across maps of the mean
of their two replacement seats at 300 minutes. Report wins, losses
and unfinished games at 150, 210 and 300. Include paired map
uncertainty, median, sign test, sensitivity to leaving out any one
map and weakest quarter. Report the individual outcome reversals.

Check Copper, Bronze, workers, army, deposits, gold and iron, held
wood, spending, citizen deaths, raw military exchange and exchange
adjusted for usable income. Compare the same seat through the earlier
end of each pair. Separately examine the towns at 60, 75, 90 and
100 game minutes, keeping track of how many pairs reach each mark.
Check how often an opening actually stalls. Inspect the binding
resource and local circumstances of the biggest reversals before
choosing another experiment.

This comparison measures the combined policy against a fixed reference.
It cannot isolate any one rule, establish the result on other map
types or reproduce the player's original three-way game.

## Result

At minute 300, the newer Classic won **24** games against the reference
and lost **15**, with **9** unfinished. The reference against itself
split 17 wins and 17 losses, with 14 unfinished seats. The improvement
came mainly after Bronze. Keep the combined policy and investigate the
three seats that got worse.

| Game minute | Reference wins / losses / open | Newer wins / losses / open | Mean score change | Maps up / tied / down |
| --- | --- | --- | ---: | --- |
| 150 | 4 / 4 / 40 | 7 / 3 / 38 | +0.083 | 5 / 18 / 1 |
| 210 | 11 / 11 / 26 | 19 / 9 / 20 | +0.208 | 11 / 10 / 3 |
| 300 | 17 / 17 / 14 | 24 / 15 / 9 | +0.188 | 7 / 17 / 0 |

The two seats of each reference game cancel out in the map score.
At 300 minutes the median map change and mean of the weakest six maps
were both zero. The 95% interval from 10,000 resamples of the **24 maps**
was +0.063 to +0.333. The two-sided sign probability on the seven
non-tied maps was 0.015625. Omitting any one map gave +0.152 to +0.196.
Those estimates describe this one comparison. Many decisions went into
the newer version. The next rule needs its own comparison.

### Opening

Stone timing matched exactly in all 48 pairs. The first different order
came during Stone in 46 pairs and Copper in two. Every start reached
Copper, an average 44 seconds earlier with the newer version. The
median change was zero. Of the 47 pairs that reached Bronze on both
sides, the newer version arrived earlier in 18 and later in 29.
The mean difference was less than one second and the median was
**62 seconds later**. On 56904 seat 1, the reference took 87 minutes
to reach Copper and died at minute 114 before reaching Bronze. The
newer version reached Copper at 68 and Bronze at 97 and lost at 173.

The counts below include everyone who had reached the age or gone
further at the same clock. The last row excludes one pair whose game
had already ended. Each change is for the newer seat minus its reference,
using the latest sample at that clock. Metal is deposited gold plus iron.
Workers exclude boats.

| Minute | Pairs | Copper | Bronze | Dark | Mean workers | Mean army | Metal mean / median | Deposits less stores mean / median |
| --- | ---: | --- | --- | --- | ---: | ---: | ---: | ---: |
| 60 | 48 | 46 → 45 | 8 → 6 | 0 → 0 | +2.3 | +0.1 | +126 / +111 | +143 / −36 |
| 75 | 48 | 47 → 48 | 36 → 34 | 1 → 6 | +3.0 | +1.4 | +281 / +295 | −464 / −430 |
| 90 | 48 | 48 → 48 | 47 → 46 | 20 → 23 | +2.4 | +0.9 | +389 / +326 | +676 / +106 |
| 100 | 47 | 47 → 47 | 46 → 47 | 34 → 37 | +1.8 | +2.5 | +590 / +436 | +532 / −692 |

### Economy and fighting

At the last common sample of each seat pair, take the mean of the two
changes per map before computing the median or counting maps. Games
can have different lengths. A surviving army at the point its opponent
falls can account for a large share of an advantage.

| Measure | Mean change | Median change | Maps higher / lower |
| --- | ---: | ---: | --- |
| Land workers | +23.8 | +31.5 | 17 / 7 |
| Army | +20.2 | +12.8 | 17 / 7 |
| Enemy kills of our land citizens | +1.7 | −5.2 | 12 / 12 |
| Military exchange | +2,856 | +3,831 | 17 / 7 |
| Exchange adjusted for deposits less stores | +6,281 | +4,314 | 19 / 5 |
| Iron delivered | +2,052 | +1,720 | 17 / 7 |
| Gold delivered | +2,288 | +1,551 | 18 / 6 |
| Food delivered | +5,765 | +6,357 | 16 / 8 |
| Wood in storage | −9,301 | −8,026 | 5 / 19 |
| Deposits less stores | +10,707 | +12,017 | 18 / 6 |

Total deposits changed by +3,716 on average. Wood deliveries fell
by 7,049 while all other deliveries together rose by 10,765. Subtracting
both players' remaining stock from their respective deposits gives a
rough measure of what each economy put to use. It includes changes
in starting reserves. The [exchange calculation](../../tools/classic_ai/exchange.py)
values losses at replacement cost. Raw exchange subtracts our losses
from theirs. The adjusted version weights each cost by twice the
opponent's share of the combined resources put to use.

### Where games turned

[All 13 reversals](results/classic_pace_game7check_reversals.csv) show
the same pattern at the common finish. All ten improved seats had
more metal, more resources put to use and fewer citizen deaths. The
other three went the opposite way. **At minute 75** all ten improved
seats already had more metal. Two of the three worse seats had less.
In all, 32 of 48 had more metal by then. The link is worth testing
directly. An army that is already winning can also take more mines.

* **56910 seat 1** turned a loss into a win. By minute 95 it had four
  full gold sites and three iron sites. Its reported enemy gold sites
  fell to zero by minute 135. It gained 14,547 in metal and 22,120 in
  raw military exchange by the common finish.
* **56922** swapped winners in both seats. At 95, seat 1 reported three
  full gold sites, four enemy sites, no open site and 116 gold. Seat 2
  reported four full sites, three enemy sites, none open and 819 gold
  in its separate game. Test taking and keeping an enemy site, including
  the cost of the assault.
* **56913 seat 1** went from unfinished to a loss. At minute 95 it had
  12,576 food, 2,937 iron and only 429 gold, with two full gold sites
  and two enemy sites. Check the mix of units being requested while
  gold is limiting advancement.
* **56905 seat 2** also went from unfinished to a loss despite a small
  metal lead at 75. At 115 it had four gold in storage, three full gold
  sites, four enemy sites and no open site. Its army fell from 112 at
  95 to 30 at 135. Protecting workers during a collapse matters too.

The [site readings](results/classic_pace_game7check_supplies.csv) use
the newer AI's own classifications near each clock. A mine survey can
precede the stock reading by up to 31 seconds. A full or enemy site
describes the AI's assessment when it surveyed the mine.

### Workers caught between jobs

Enemy kills of land citizens totaled 7,584 → 7,665. Woodcutting fell
from 2,283 to 1,630 and farming from 1,182 to 1,114. The much larger
change was **606 → 1,736** deaths with no active goal at first recorded
contact. Only 47 occurred through minute 100 on each side. Of the newer
1,736, 882 were moving by death. The label alone cannot tell us how
long a worker had been waiting.

Deaths in groups of five or more rose from 260 to 903, counting each
idle-at-contact victim with at least four others within eight tiles and
one minute either side of death. These neighborhoods overlap. The home
count within 16 tiles rose from 330 to 1,081. There were still 800 newer
cases with at least 20 minutes left on the common clock, up from 272.
Extra idle-at-contact deaths accounted for 148 of the 221 extra deaths
on 56905 seat 2, 145 of 154 on 56913 seat 1 and 36 of 54 on 56922 seat 1.
Test how reserve citizens wait, where new hires appear and when an
exposed center should stop producing. Keep ordinary working crews on
their jobs.

### Replay and data checks

The reference did not print the site of an accepted guard tower. A
different tile can change the game even when the builder, time and
foundation ID all match. Replayed all 24 reference games with only
the [placement trace](../../data/ai/classic_lua/purchasing.lua) at `a8e946826c` added.
[The scorer](../../tools/classic_ai/release_panel.py) with
`--prior-only --tower-replays` checks exact tick bytes, every existing
event in order and a matching accepted build for each added site.
Across 371,833 tick records, 3,190,247 original lines, 668,117 commands
and 21,188 samples the only additions were 926 placement records.
The corrected first changes on 56903 seat 1 and 56914 seat 2 were each
a tower one tile away. All game outcomes and economic measures use the
original runs. Scoring the full set again reproduced all 72 game records
and all 96 paired observations.

* [Games](results/classic_pace_game7check_games.csv), [outcomes](results/classic_pace_game7check_outcomes.csv), [pairs](results/classic_pace_game7check_effects.csv) and [summary](results/classic_pace_game7check_summary.csv)
* [Age times](results/classic_pace_game7check_ages.csv), [equal clocks](results/classic_pace_game7check_clocks.csv) and [citizen deaths](results/classic_pace_game7check_losses.csv)
* [Replay counts](results/classic_pace_game7check_replays.csv) and [first different orders](results/classic_pace_game7check_orders.csv)
