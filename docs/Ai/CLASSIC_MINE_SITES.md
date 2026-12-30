# Covering a metal patch with no close tower site

In game 7 the enemy was able to take workers from settled deposits
without first dealing with a tower. One obstacle occurs even with a
tower order, stone, builders and a safe route. In a replay of 55502
seat 2, gold 206 was first in line 968 times and all eight placement
checks failed. The first failure was at minute 39.9. Eleven failures
preceded the first miner deaths at minute 80.7.

When the top unprotected mine has storage and workers, try twelve
additional tiles if the first eight fail. Use the same enemy-facing
order. Check that the actual tower can shoot four tiles and the engine
accepts its footprint. On this outer ring allow it to border a tree or
cliff. Keep spacing from other towers, the danger and reachability
checks, the need for a prior home tower and the actual construction
cost. Do not widen placement for a second tower, a lower-ranked mine,
an empty patch or a different building.

## Registration for 56101–56124

Compare `46098f4291` with `80236ec3a8` from Prehistoric, both seats
and a reference mirror. Count first changes and verify the location
of each order against the protected deposit. Track the first deposit
from the first changed order through its last common sample, and at
5, 10, 20, 40 and 80 minutes for pairs with complete windows.

Check builder survival, completion, firing including after upgrades,
civilian deaths, assigned crews and actual deliveries from the patch.
Check the whole economy for relocation of losses, other tower orders,
military exchange before and after allowing for relative income,
resources used, workers and army. Keep unchanged seats and report
map means, medians and sensitivity to removing each extreme. Report
wins and losses at 150, 210 and 300 minutes. Separate a problem
rebuilding a destroyed tower under siege from a problem locating
the first one.

## Decision

Use the extra sites for the first guard of the highest ranked worked
metal patch. The deposits supplied more metal and lost fewer workers.
The change also improved the exchange at army replacement prices and
after allowing for income. The final score alone is inconclusive.

### Where the order changed

Across [72 games](results/classic_pace_outer_games.csv), 31 of the
48 [paired seats](results/classic_pace_outer_effects.csv) on 22 maps
changed a command. Every first change was a successful foundation
order for an outpost with zero existing towers in range. Check each
[site](results/classic_pace_outer_sites.csv) against the raw order's
foundation ID. Seventeen were iron and 14 gold. Twenty were three
tiles across and two over from the deposit, eleven exactly four
tiles away. The first changes occurred between minutes 20.72 and
230.30, with a median of 59.11.

* Ten orders changed in Stone, sixteen in Copper and five later.
  [Age events](results/classic_pace_outer_ages.csv) show identical
  Stone times. Both versions reached Copper in 46 seats. Bronze
  went from 44 to 45. Median time changes were zero for both ages
  among seats reaching the age in both games.
* Twenty-nine first towers finished. Median construction time was
  2.46 minutes. No builder died before its completed guard opened.
  Both failed foundations fell before the builder was killed.
  Twenty-one towers dealt damage. Of 460 hits, 293 came after
  the tower changed ID on an upgrade. Ten towers were lost over
  the shared clock, including the two uncompleted ones.
* On 56117 seat one, the recorded crew was zero immediately after
  ordering the tower. The last miner, 16777767, had been gathering
  at gold 36 and took the construction job. The order log counts
  workers after releasing the builder.
* Two deposits were absent from the tested player's ordinary
  survey. Confirm the coordinates from the opposing seat in
  both the mirror and trial. Gold 36 on 56117 was at (53,42).
  Iron 116 on 56120 was at (55,37). This is an offline join only.
  No opposing observations are given to the AI. These sites have
  delivery and casualty records but no owner survey samples.

### Does the town keep the resource?

Start both clocks at the first different order. Count enemy-caused
land citizen deaths within eight tiles of the deposit. The miner
column includes gold and iron workers in that area. Match metal to
the deposit by worker, accepted gather order and subsequent credit
using the [delivery reader](../../tools/classic_ai/mine_deliveries.py).
Nearby deposits can share a drop. Keep the assignment even if the
worker started before the observation window. The last two columns
show the two players' credited metal from this particular deposit.

| Window | Matched seats | Nearby deaths | Miner deaths | Own metal | Enemy metal |
| --- | ---: | ---: | ---: | ---: | ---: |
| 5 min | 31 | 43 → 38 | 15 → 14 | 5,456 → 5,089 | 0 → 0 |
| 10 min | 30 | 53 → 33 | 26 → 13 | 10,914 → 11,316 | 0 → 0 |
| 20 min | 30 | 84 → 61 | 43 → 28 | 23,847 → 24,711 | 15 → 0 |
| 40 min | 27 | 193 → 109 | 69 → 31 | 41,944 → 46,386 | 737 → 0 |
| 80 min | 18 | 164 → 75 | 59 → 21 | 66,828 → 71,887 | 403 → 1,188 |
| Common finish | 31 | 677 → 328 | 152 → 78 | 121,252 → 138,483 | 6,233 → 1,497 |

Use only complete [windows](results/classic_pace_outer_window.csv)
for each duration. Different rows cover different seats. At the
last common sample, own credited metal rose in 23 seats and fell
in eight. The median was +232. Excluding the first delivery after
assignment still gave 115,627 → 132,731. The margin over the opponent
rose in 22 seats and fell in nine, totaling +21,967, or +16,613
without 56119 seat two, the largest gain. Teams delivered more
loads with fewer assignments, 6,338 → 7,223 loads and 621 → 593
orders. Total tower orders from those times fell from 345 to 334.

### Town results

Average the two changes on each map, including seats with no command
change. The last column in this [summary](results/classic_pace_outer_summary.csv)
shows the range of means obtained by removing one map. Positive
exchange values favor the candidate. Spending is deposits less
closing stocks, differenced against equal opening stocks.

| Change | Mean | Median | Up / down | Leave one map out |
| --- | ---: | ---: | ---: | ---: |
| Workers alive | +14.3 | +11 | 15 / 5 | +11.5 to +17.8 |
| Land worker combat deaths | −27.7 | −33.25 | 7 / 15 | −32.7 to −24.5 |
| Army | +3.1 | 0 | 10 / 11 | +1.2 to +4.3 |
| Gold and iron | +1,732 | +976 | 15 / 7 | +1,260 to +1,887 |
| Food | +563 | −697 | 8 / 14 | −736 to +1,761 |
| Spending | +2,946 | +975 | 14 / 8 | +1,796 to +3,663 |
| Military exchange | +1,661 | +648 | 17 / 5 | +1,320 to +2,193 |
| Exchange adjusted for production and stored wood | +2,526 | +1,725 | 16 / 6 | +1,958 to +3,181 |

[Land worker losses](results/classic_pace_outer_losses.csv) fell from
7,981 to 6,652. Of these, deaths within sixteen tiles of home fell
from 4,218 to 3,212. Idle workers lost fell by 723, woodcutters by
306 and metal miners by 116. These are overlapping breakdowns.
A changed tower can alter the whole game. Crediting every saved
worker to the tower's shots would overstate the case.

[Military departures](results/classic_pace_outer_parties.csv)
show 879 → 957 raids and 68 → 57 large pushes. The smaller number
of pushes and lower median food are worth following. Do not infer
that assault preparation improved from the exchange alone.

| [Outcome](results/classic_pace_outer_outcomes.csv) | Wins | Losses | Unfinished | Maps better / tied / worse |
| --- | ---: | ---: | ---: | ---: |
| 150 min | 6 | 7 | 35 | 2 / 19 / 3 |
| 210 min | 18 | 17 | 13 | 2 / 21 / 1 |
| 300 min | 23 | 21 | 4 | 2 / 21 / 1 |

At 300 minutes the previous side had 22 wins and 22 losses.
Seat two improved on 56108 (unfinished to win) and 56118 (loss to
win), and went from winning to unfinished on 56115.

### Why relax the spacing from terrain?

The [selected pilots](results/classic_pace_outer_pilot.csv) used
earlier versions and overlapping maps. Keep them separate from
the fresh results. Compare [first sites](results/classic_pace_outer_pilot_sites.csv)
and [delivery windows](results/classic_pace_outer_pilot_windows.csv).

* `clearance` (`f1e07584bb`) kept the extra margin on the outer
  ring. Two of eight orders changed. Those sites supplied 15,680
  → 12,032 metal. Nearby miner deaths went from 27 to 80.
* `exact` (`29998b9daa`) tried the same eight seats without the
  extra margin. Three changed. Metal went from 30,614 to 33,436
  and nearby miner deaths from 39 to 16. The enemy also collected
  more, 255 → 1,883. One site repeatedly lost new towers to guns.
  A site that fits can still need military relief.
* `settled` (`4fc5ddff35`) repeated this on four selected seats
  with the empty mine rule. On 55910 seat two, iron 110 went
  from 30 nearby miner deaths to 12. On 55906 seat two, fewer
  miners died near gold 26 but the town lost control. At equal time
  the mine contributed only 2,090 after the order, down from 3,686.

In the [placement tests](../../tools/classic_ai/field_tower_tests.lua)
the near ring still wins if possible. The extra sites are conditional
on tower reach, ranking and no existing cover. The normal exact
footprint check remains mandatory.
