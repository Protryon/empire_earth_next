# What happened to the raiders who came back?

On 3931 the raid killed twelve citizens and reported 37 of its
38 soldiers back. The home reserve then sent 40 soldiers after
a pikeman almost 25 tiles from town. All 37 survivors were in
that order. Within three game minutes the reserve lost 35 of
the 40, including 33 of the 37 raiders.

The raid report counts survivors when the mission ends.
Checking its roster against the next order is a separate step.
A reserve can reach home and still be lost in the next fight.

## Follow the actual soldiers

Use the [observer patch](../../tools/classic_ai/pilots/campaign/rostertrace.patch)
to record the ordered IDs before a home reserve attack. Each
chunk contains at most 14 IDs to stay inside the print limit.
[reserve_pursuit.py](../../tools/classic_ai/pilots/recovery/reserve_pursuit.py)
checks the chunks against an accepted attack in the same tick
with the same first ID, selection size, ordered digest and target.
It joins that selection to the most recent completed raid, then
follows the original reservists in both games even if the new
orders select different soldiers. Track ID changes on replacement.
Count on-map deaths to the opponent. Later deaths can follow a
new order. The `attacking_dead` column uses the goal at death.

| Seed and seat | 3931, two | 3928, two |
| --- | ---: | ---: |
| Raid launched ms | 8,121,761 | 7,993,511 |
| Released ms | 8,296,181 | 8,075,591 |
| Sent / reported back | 38 / 37 | 24 / 20 |
| First large reserve attack ms | 8,348,507 | 8,134,073 |
| Reserve center | 39,34 | 25,48 |
| Home post | 38,38 | 26,50 |
| Target | Pikeman at 54,57 | Musketeer at 49,41 |
| Reserve size / from that raid | 40 / 37 | 22 / 16 |
| Killed within three minutes / from that raid | 35 / 33 | 22 / 16 |

Both posts could search up to 25 tiles. Each had just one eligible
target when it sent the attack. On 3928 there were ten eligible
targets on the list five seconds later. By 8,162,801 ms there
were 37. The column included longbows and cavalry archers.
A rule that ignores a lone attacker can still release the whole
reserve as soon as the rest come into sight.

## Holding the edge of town

Keep any shot in range using the existing [tower
protection](CLASSIC_RESERVE_ORDERS.md). From Bronze, limit new
pursuits by the land reserve with a post within three tiles of
town. Leave other armies on their assigned missions. The
[range trials](results/classic_reserve_range.csv) start counting
at each save, including time before any order changes. The
[rosters](results/classic_reserve_raiders.csv) start at the chosen
reserve attack in the two cases above. On 3931 ignoring soldiers
beyond 20 tiles (`postring`) cut the reserve losses from 35 to
eight at three minutes. None of the eleven versions saved any
of the original 22 on 3928 by that time.

Try rallying at towers as well. The existing rule waits when
there are more than two visible shooters per supporting soldier.
With at least two armed buildings within twelve tiles, `fortseat`
waits when local support falls below twice the shooter count,
provided the front is outside twelve tiles. Reuse the current
weapon ranges and position checks. Let guards approach a
tower even if it is already fighting. Let them close when they
are within 1.8 tiles of firing, or if a soldier threatens the
inner town. On 3928 at 8,148,437 ms, 23 guards facing twelve
shooters went to the tower at (33,46).

The [following windows](results/classic_reserve_towers.csv)
start at the reserve attack. Follow the [same original
soldiers](results/classic_reserve_tower_crews.csv) for three
minutes and the whole town for ten. Exchange counts the enemy's
military cost lost minus ours.

| Policy | Original reservists killed, 3931 / 3928 | Civilian deaths | Buildings lost | Combined exchange |
| --- | ---: | ---: | ---: | ---: |
| Control | 35 / 22 | 17 / 63 | 24 / 39 | −12,550 |
| `fortseat` | 22 / 10 | 51 / 108 | 26 / 33 | −5,220 |
| `closeseat` | 23 / 4 | 50 / 68 | 34 / 46 | −9,590 |
| `homesquad` | 26 / 22 | 9 / 43 | 20 / 27 | −6,280 |
| `fortgap` | 26 / 4 | 9 / 72 | 20 / 37 | −6,065 |

On 3928 the rally in `fortseat` saved soldiers but left farmers
exposed. In ten minutes the count of civilians who died farming
rose from 31 to 53. The other side's musketeers killed 94 civilians
in all, up from 47. Even on the same battlefield, preserving a
particular group and protecting its economy can give different
answers.

## What carried over to games from Prehistoric?

With no other changes, shorten a pursuit against a distant
soldier in the following circumstances. Preserve the shots
already in range in each case.

* [`postring`](results/classic_reserve_twenty.csv) limits the
  home reserve to pursuing soldiers within 20 tiles of town.
* [`homelure20`](results/classic_reserve_workers.csv) only
  limits pursuit when there are four or fewer eligible targets
  and no friendly citizen within seven tiles of the soldier.
* [`homeclose`](results/classic_reserve_close.csv) keeps the
  four-target limit and checks that the reserve's center is still
  within twelve tiles of its post. Remove the citizen exception.
* [`homesquad`](results/classic_reserve_squad.csv) also requires
  at least twelve defenders. Check the [next eight
  games](results/classic_reserve_squad_next.csv) separately.
* [`fortgap`](results/classic_reserve_gap.csv) restricts pursuit
  as above and uses the tower position against a player at least
  two ages ahead. The tower check can apply against larger groups.

Count military deaths 17–25 tiles from town and civilian combat
deaths anywhere in the ten minutes after the first order change.
Include games that never changed in the full-game comparison
at the last common census. A positive exchange change favors the
new orders. For the income adjustment, discount wood still in
storage. Report mean / median changes per game.

| Candidate and windows | Games changed / tried | Military deaths 17–25 | Civilian deaths | Exchange change at census | Adjusted change | Workers |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [Twenty tiles](results/classic_reserve_twenty_windows.csv) | 4 / 4 | 97 → 67 | 88 → 80 | +5,771 / +6,923 | +4,466 / +2,981 | +12.5 / +14.5 |
| [Check for workers](results/classic_reserve_workers_windows.csv) | 9 / 10 | 178 → 107 | 102 → 107 | +492 / +1,740 | −1,434 / +1,449 | −0.7 / −13.5 |
| [Close to post](results/classic_reserve_close_windows.csv) | 9 / 10 | 149 → 118 | 137 → 111 | −1,427 / +1,025 | −4,430 / −1,541 | +2.8 / −3 |
| [Twelve defenders](results/classic_reserve_squad_windows.csv) | 8 / 10 | 231 → 155 | 118 → 77 | +2,311 / +775 | +386 / 0 | −10.7 / −3 |
| [Same rule, next eight](results/classic_reserve_squad_next_windows.csv) | 8 / 8 | 102 → 127 | 35 → 54 | −5,331 / −5,268 | −9,501 / −8,982 | −20.6 / −5.5 |
| [Two ages behind](results/classic_reserve_gap_windows.csv) | 4 / 4 | 104 → 80 | 87 → 93 | +4,044 / +4,400 | +2,203 / +1,635 | +6.5 / +15 |

The first four starts were selected losses. In those games
`postring` improved exchange four times and avoided one defeat
by the time limit, but three towns lost more civilians. Average
civilian losses rose by 38.5. With `fortgap` all four lost more
civilians despite the stronger exchange. No win resulted.
In the first ten games `homeclose` turned one win into a timeout.
On 3931 seat one, the first change involved just four guards
and a lone scout.

For `homesquad`, all 18 Copper and Bronze times matched the
control. In the 16 games with different orders the initial
reduction of 22 civilian losses at ten minutes fell to one by
twenty minutes. The enemy lost 105 civilians in that time, down
from 127. By the common census the mean and median changes were
−15.1 and −3.5 workers, −12.3 and −1 soldiers, and −12,497 and
−5,682 net lead without wood. Exchange improved in six, tied in
two and fell in ten. One timeout on 3923 became a loss. Both
versions won four. This was more than a single bad game. Even
in the first ten minutes the extra eight starts lost 19 more
civilians. Leave the existing defense in place.

## Only against a more advanced opponent

Require a lead of at least one age for the visible enemy
(`homeera`), without changing the tower response. In the
[first ten](results/classic_reserve_era.csv), seven games changed
orders. The [first ten minutes](results/classic_reserve_era_windows.csv)
cut civilian deaths from 116 to 74, but at twenty minutes the
towns had lost 241 civilians against 227. On 3936 a timeout
became a loss. On 3943 a loss became a timeout.

In the [next eight](results/classic_reserve_era_next.csv), six
changed and all six lost more in military exchange by the common
census. At [ten minutes](results/classic_reserve_era_next_windows.csv)
military deaths in the 17–25 tile band fell from 150 to 109
while civilian deaths climbed from 46 to 68. Across both sets
the totals at twenty minutes were 480 military losses in the
band against 537, and 394 civilian losses against 307. At the
common census raw exchange fell by 1,422 on average and 920 on
the median map. The income-adjusted losses were 3,411 and 710.

Waiting to pursue can protect a formation while it leaves
workers in reach of enemy archers. Count both, and check what
the other side is doing to the town after the first contact.
None of these restrictions is enabled in the game.

## Reproduce

Use the [woodline schedule and PGO
runner](CLASSIC_WOODLINE.md#reproduce) through 12,600 seconds
or victory. Set the tested seat to the Lua at `5fa4b0bfbd`
(`mintfull`). In 3936–3951 keep the opposite seat at
`095941365e`. For the other seeds keep the earlier frozen
opponents. Use [dispatch_panel.py](../../tools/classic_ai/dispatch_panel.py)
to pair each tested script with `mintfull`, separating reversed
seats with `--reverse-seats`. Use
[defense_reach.py](../../tools/classic_ai/pilots/recovery/defense_reach.py)
for the windows. The first four games used seed and seat 3924/2,
3928/2, 3931/2 and 3945/2. Add 3886/1, 3925/2, 3931/1, 3936/1,
3943/2 and 3948/1 for ten games. The extra eight used 3920/1,
3923/1, 3927/1, 3932/1, 3937/2, 3939/2, 3942/1 and 3947/2.

For short continuations use seat two with high resources on
3931 and 3928. Verify each save against uninterrupted ticks
before changing one side. The following times use the requested
save to set the time limit. The CSVs have the actual load times.

| Seed | Through seconds | Request checkpoints at ms | Range trial starts |
| ---: | ---: | --- | --- |
| 3931 | 10381 | 8320000, 9050000, 9230000, 9680000 | First and third |
| 3928 | 9491 | 7730000, 7930000, 8090000 | First and third |

End the range trials 920 seconds after the first request
(`edge32`) or 1,090 seconds after the third (`later32`).
For each seed use the save immediately before the selected
reserve order for the roster and tower checks, the first on
3931 and the third on 3928. The `rostertrace` runs matched
1,076 and 1,275 ticks, respectively, plus their load records.
The shorter `fortmap` observations matched 468 ticks each.
The tower trials ended 665 seconds after each request.

Use [screened_guns.py](../../tools/classic_ai/pilots/recovery/screened_guns.py)
with its default `trial_groups.lua` change. Measure 180, 420,
600 and 900 seconds from the range saves. For towers start at
the order with `--at-ms` and measure 180, 420 and 600 seconds.
For the two crew tables, pass the output path, the corresponding
`rostertrace` trial and the list of comparison trials to
`reserve_pursuit.py`. Add `--at-ms 8348507` or `--at-ms 8134073`
and `--seconds 60 120 180 300 420`. The script requires the
same initial position through the chosen attack in both games.

Each [campaign patch](../../tools/classic_ai/pilots/campaign/)
starts at the control, except the five beginning with `close`
which start with `homeclose`.

* `homefarm20` and `homelure20` use the worker exception.
  `homeonly` limits the target count to four, `homefirst`
  to one and `homewide` uses four with a 22-tile radius.
  `homeward` exempts workers in the soldier's range plus two.
  `homesally` requires proximity to the post. `homeclose`
  combines it with the four-target rule.
* `homebait` requires 24 defenders and at most three targets.
  `homecrew` requires 16 and exempts at least three workers
  within seven tiles. `homesite` adds the worker exception
  to `homesquad`.
* `fortstand` and `closestand` ask for one supporter per shooter.
  `fortloose` and `closeline` test the enemy's reach plus one.
  `fortrear`, `closerear` and `closeearly` require a safe tower.
  The last uses 16 tiles for the inner area. `closeseat` uses
  the same tower rules as `fortseat`. `homeera` requires a
  one-age lead for the enemy before limiting a pursuit.
  `fortera` adds the tower response against the advanced enemy.
* Three extra checks on 3931 illustrate the influence of the
  starting point. From the selected order through 420 seconds,
  `homecore16` kept 46 soldiers and `homecollect` kept 53,
  against 26 originally. Both exempt workers. The former uses
  16 tiles and the latter requires 24 defenders. `homebulk`
  removes that exception. In an earlier run through 10,481 seconds,
  request the save at 7,860,000 ms. At 1,260 seconds after the
  early save the army was 48 against 42, with 17 civilian losses
  against 22. The first order changed at 7,911,431 ms, well
  before the selected reserve attack. These exploratory checks
  are separate from the tables above.
