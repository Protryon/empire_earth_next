# Staying with a winning fight

[Yellow's final push in game eight](CLASSIC_GAME_8.md) turned home
with almost five times the visible local strength of its opponents.
The thought behind the retreat is sound. An army hurt on the approach
may still need to break a fresh defense when it arrives. An army that
already broke through can face a very different choice at the same
level of damage.

## Decision for the next 24 maps

Compare `e8c99b4595` to `d47b0fff12` on **58701–58724**. Use the
same PGO runner and game data as the
[frontier tower study](CLASSIC_FRONTIER_TOWERS.md). Both policies
use the current worker response, gun screen and guard assignment.
Keep the experimental mine, recruitment and army composition rules
off. Use 24 reference mirrors and both trial seats against a reference
opponent, from the standard Prehistoric opening to minute 300.
Keep the mirror paired with the same seat on its own map. Cluster
the two seat differences by seed.

For a land push in Bronze through Industrial on a standard map,
allow the group to continue below 60% of its departure strength
while **all** of these hold.

* The home alert is clear and the town reports zero threat.
* At least 12 soldiers and half the original roster remain, with
  at least 40% of departure power.
* The group has more than twice the visible local opposition's
  strength. With zero opposition it can still see a unit of its
  target player within the 12-tile assessment radius.

Check these conditions again on the next judgment. Keep the normal
time limit, peace, attrition and superior enemy withdrawals. No
extra time allowance is granted. Purchases, raids, siege groups and
the choice to launch are unchanged.

Identify the first decision before reading the outcomes. Match the
retreat order with the trial's continuation on the same game tick.
Measure damage and losses with the original roster for two minutes,
following upgrades, including hits after release. Also measure the
entire side for two and ten minutes, including any cost at home.
Keep games that end too soon for a full window visible. Use the
common end for those instead of padding missing time.

For strategy, report all outcomes and paired time to finish capped
at 300, including maps without a changed order. Distinguish ending
a win sooner from losing sooner. Give worker deaths, remaining army,
military exchange, exchange adjusted for income, metal, use and the
distribution across maps. Compare mean and median and check for
single maps driving a result. Previous
[assault trials](CLASSIC_ASSAULT_GUNS.md) won time while taking
extra fire. Look for the same trade here.

## Why run this again

On seven seats from 57901–57924 the original AI retreated under
conditions close to those above. The new rule turned the one open
game into a win at 211 minutes and ended all six wins earlier.
These seats were **selected for an opportunity** to keep pressing.
We do not expect that rate of changes on fresh maps.

## What happened on the fresh maps

Only **3 of 48** seats issued a different order. In all three
the original party did more damage in two minutes. It killed four
opposing units in total against one with the standard retreat.
This was expensive. Its own deaths rose from 10 to 17 at a
replacement cost of 1,310 against 600. Six of those 17 losses were
to tower fire, against seven on retreat.

| Minutes after the order | Metric over those three seats | Retreat | Stay | Median change per seat |
| --- | --- | ---: | ---: | ---: |
| 2 | Original party damage | 607 | 10,563 | +4,324 |
| 2 | Side military exchange | −300 | −1,660 | −560 |
| 2 | Enemy civilian deaths | 4 | 12 | +3 |
| 10 | Side military exchange | +1,830 | +2,615 | −130 |
| 10 | Friendly civilian deaths | 3 | 17 | +1 |
| 10 | Enemy civilian deaths | 80 | 93 | −5 |
| 10 | Army remaining | 248 | 213 | −20 |

The ten-minute totals tell a different story from the typical fight.
On 58724 P2, enemy civilian deaths went from 44 to 69. The other two
seats killed fewer civilians. On 58714 P1 the army turned back just
24 seconds later. That side lost 16 citizens in ten minutes instead of
two, then won 36.6 minutes earlier. On 58715 P1 the party dealt 4,600
damage and lost two units against 276 damage and seven losses on
retreat. The match still went from open to a loss at 269.3 minutes,
with 189 additional citizen deaths by the paired end. Only one extra
citizen died in the first ten minutes.

At 150, 210 and 300 minutes, wins, losses and open games were 7/7/34,
12/11/25 and 15/16/17. The last two differ by one earlier win, then
one extra loss respectively. The two existing wins changed by −36.6
and +3.6 minutes. Counting the new loss as a faster finish would
reward the wrong outcome. Across all maps the paired end means moved
by +0.25 army, −0.98 workers, +3.85 civilian deaths, −138 metal, −284
spent, −16 military exchange and −120 exchange adjusted for income
excluding additions to stores. All these medians were zero.

Keep retreat as the default pending the contact check below.
The opening against a depleted enemy is real. We still need to
distinguish a valuable breakthrough from an expensive chase.

[Orders and endings](results/classic_pace_push_finish_ends.csv) ·
[Party damage](results/classic_pace_push_finish_members.csv) ·
[Both armies](results/classic_pace_push_finish_armies.csv) ·
[Outcomes](results/classic_pace_push_finish_outcomes.csv) ·
[Games](results/classic_pace_push_finish_games.csv) ·
[Map differences](results/classic_pace_push_finish_effects.csv) ·
[Summary](results/classic_pace_push_finish_summary.csv)

## A sensitivity check after first contact

Apply the [continuation rule](../../tools/classic_ai/pilots/recovery/press-opportunity.patch)
on `d47b0fff12` with `git apply -p0` before generating either variant.

On the independent maps three orders changed. Test those same
three starts, 58714 P1, 58715 P1 and 58724 P2, again through minute
105. Keep the opponent and all earlier decisions fixed. At the first
eligible decision, after judging the same local fight, have each
policy consume 0, 1, 5 or 10 random draws. Compare the
[paired scripts](../../tools/classic_ai/pilots/recovery/press_draw.py)
with and without the retreat. Verify the zero-draw run against
the original. Require the same timestamp, party and final draw in
each pair. Keep the two-minute damage and cost of the original
party and ten-minute military exchange and civilian deaths for each
side. Average within each start first. These repeats test sensitivity
to later draws. The number of independent maps stays at three.

## What four sets of draws changed

All 12 choices produced more damage in the next two minutes. Which
target the party was already attacking made the difference between
spending more soldiers and saving them. Damage, cost and deaths below
come from the original roster. The ten-minute figures cover both
armies, including events elsewhere on the map.

| Initial target | Party attacking it | Extra damage | Extra cost | Extra deaths | Military exchange over ten minutes |
| --- | ---: | ---: | ---: | ---: | ---: |
| 58714 barracks | 21 of 22 | +761 | +60 | +1 | −328 |
| 58715 guard tower | 10 of 14 | +4,318 | −240 | −4 | −383 |
| 58724 two granaries | 13 each of 36 | +5,179 | +838 | +9.75 | +68 |

The barracks had 694 of 1,500 HP left. The force brought it down
in about 17 seconds on all four draws. The Bronze tower still had
1,070 of 1,750 HP. It fell after 20.52 seconds on all four draws.
Two of the fourteen died to tower fire each time. Three to seven
died turning back. At the granaries, the original party got the
last hit on one, one, two and zero completed buildings in two
minutes. Tower fire killed four to six each time.

| Change when staying | Mean of the three starts | Median |
| --- | ---: | ---: |
| Damage in two minutes | +3,419 | +4,318 |
| Replacement cost in two minutes | +219 | +60 |
| Ten-minute military exchange | −214 | −328 |
| Own civilian deaths | +1.42 | +0.25 |
| Enemy civilian deaths | +7.75 | +2 |
| Remaining army | −5.58 | −5.5 |
| Own buildings lost | +0.42 | −0.25 |
| Enemy buildings lost | +2.33 | +1.75 |

As an exploratory check, completed buildings lost to the other side
had mean listed costs of **424 more for the enemy and 58 less for
our side**. These costs omit repairs, downtime and position. We
keep them separate from the military balance.

The zero-draw replays matched the original commands and samples
through minute 105. All four offset pairs matched through the
decision and consumed the same last draw per pair. A second pass
that read each soldier's current target reproduced those commands
and samples on all three starts. It also matched the earlier seven
through minute 165. Only 57914 P2 already had a majority on a
damaged building at the first opportunity in those seven.

[Matched decisions](results/classic_pace_push_repeat_checked.csv) ·
[Visible targets](results/classic_pace_push_repeat_target.csv) ·
[Each continuation](results/classic_pace_push_repeat_draws.csv) ·
[Changes per start](results/classic_pace_push_repeat_starts.csv) ·
[Completed buildings](results/classic_pace_push_repeat_losses.csv)

## Try finishing one building

Keep the same strength, headcount and home defense tests. Also
require over half the surviving party to be targeting the same
visible, damaged building. Recheck on every push decision. If it
falls, disappears or loses the majority, take the ordinary retreat.
Do not carry permission over to another target. Check the two
qualifying starts at all four draw counts and the earlier seven
starts at zero. This is a refinement chosen after seeing the
targets. A separate set of games is needed for strategy outcomes.

## Fresh check for the narrower rule

Compare `02a8ed41b6` to `973d991d80` on 59401–59424, before
combining any changes to worker exits or Copper defense. Use the
same runner, three games per map, 300 minute limit and permissions
as above. Include every unchanged seat. At the first changed order
match the original retreat decision and verify the roster. Check
whether that building falls to this party within two minutes. Report
the party's damage, cost and deaths to towers. Also give two and
ten minute results for both sides, including home losses. Retain
the end results and flag narrow or rare effects rather than
extrapolating a win rate from a few towers.

## Finishing one building in the same fights

Across the eight paired replays on **two maps**, the original
party finished its building every time and then turned for home.
The order to retreat came 20.52 seconds after the original decision
in all eight. In the split granary fight, all orders stayed the same
through minute 105. On the seven earlier starts, only 57914 P2
changed through minute 165. The tower there fell in 3.135 seconds.
The party withdrew after 4.104 seconds with no additional loss.

| Totals on 58714 and 58715, four draws each | Leave | Finish one |
| --- | ---: | ---: |
| Original party damage in two minutes | 2,085 | 9,168 |
| Original party losses | 28 | 16 |
| Listed cost of those losses | 1,680 | 960 |
| Whole side military exchange in two minutes | −2,770 | −590 |
| Civilian deaths, ours / theirs, two minutes | 0 / 12 | 0 / 36 |
| Whole side military exchange in ten minutes | +2,800 | +785 |
| Civilian deaths, ours / theirs, ten minutes | 16 / 96 | 59 / 125 |

The immediate gain came mainly from stopping tower fire on
58715. The barracks cost an extra soldier in every replay.
Keep the longer results in view. On both starts the first
civilian death came after the original party had returned.
That timing leaves open an indirect effect of the change.

* On 58714 the survivors took 115–127 seconds to get back, up
  from 94–98. The first citizen death in the trial came at
  133–142 seconds. Civilian losses rose from 16 to 31 in total.
* On 58715 the trial force was home **earlier** in all four.
  Its opponent marched 30 soldiers after 257 seconds on both
  sides of each comparison. The first civilian loss came after
  412–471 seconds in the trials. In total, 23 of the 28 civilian
  deaths were farmers and 26 had at least twelve enemies nearby.
  All four immediate-retreat replays had zero civilian deaths.
  On draw one a 20-unit patrol left its rally for the workers
  and went back 1.026 seconds later during the same alarm.

The evidence supports a specific tactical benefit and identifies a
defensive risk. It does not settle the overall strategic trade.
The prior and revised orders matched before the decision, including
the final draw on the perturbed runs. The party tables count losses
only for the original members over two minutes. In the home table
the release is the first recorded completion of the corresponding
push. Garrison entries are excluded even if a prior attacker was
recorded.

[Orders and costs](results/classic_pace_finish_one_results.csv) ·
[Confirmed building losses](results/classic_pace_finish_one_losses.csv) ·
[Offset checks](results/classic_pace_finish_one_offsets.csv) ·
[Earlier starts](results/classic_pace_finish_one_earlier.csv) ·
[Home response](results/classic_pace_finish_one_home.csv) ·
[Civilian losses](results/classic_pace_finish_one_deaths.csv) ·
[Relief orders](results/classic_pace_finish_one_relief.csv)

## What happened on 59401–59424

Seven of 48 assignments changed an order. All seven first differed
at the decision to keep fighting. A second replay recorded the target
and how many survivors were aiming at it. The replay's commands and
population samples matched the trial through the earlier of game end
and minute 195.

The party delivered the last hit on four of its seven targets within
two minutes, up from zero on immediate recall. **Both town centers
also fell on immediate recall**, 191 and 176 seconds later. Getting
the centers earlier and removing two towers are the main benefits.
Compare the costs before assuming the new attack won the battle.

| Map | Building | Aiming / alive | Health at decision | Time to finish | Party lost in two minutes | Change in party loss cost |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 59403 | Town center | 11 / 20 | 3,966 / 6,000 | 54.9 s | 4 | +240 |
| 59405 | Granary | 20 / 20 | 1,812 / 4,000 | Other group | 1 | +80 |
| 59407 | Tower | 14 / 15 | 1,264 / 3,125 | Survived | 6 | +400 |
| 59410 | Town center | 11 / 17 | 2,816 / 6,000 | Survived | 3 | +60 |
| 59418 | Tower | 16 / 31 | 488 / 3,125 | 5.2 s | 0 | 0 |
| 59419 | Tower | 15 / 26 | 1,324 / 1,750 | 25.9 s | 9 | +560 |
| 59421 | Town center | 21 / 22 | 2,975 / 6,000 | 27.2 s | 3 | +320 |

On 59407 the attrition rule called the party back after eight
seconds. On 59419 it lost nine soldiers while taking a tower and
a farm. The two buildings cost 225 in total at base prices. A tower
worth 175 can protect a lot more than 175 in income. The target
table records the extra time the enemy retained or lost each
building so that this value can be investigated separately.

| Total | Recall | Stay |
| --- | ---: | ---: |
| Party damage over two minutes | 178 | 14,773 |
| Party losses by count / by price | 3 / 260 | 26 / 1,920 |
| Party deaths to towers | 1 | 9 |
| Side military exchange over two minutes | +2,510 | +1,115 |
| Civilian losses, ours / theirs, two minutes | 4 / 32 | 6 / 47 |
| Side military exchange over ten full minutes | +14,455 | +11,660 |
| Civilian losses, ours / theirs, ten full minutes | 10 / 254 | 11 / 229 |
| Building losses, ours / theirs, ten full minutes | 1 / 141 | 2 / 102 |

All seven had two full minutes. The ten-minute rows cover six.
Only 305 seconds were available on 59405, where another party
took the granary in both games.

At the last common sample across all 24 maps, mean raw military
exchange improved by 335 and exchange relative to production less
stock growth by 435. The adjusted measure rose on six maps and fell
on one. Both medians were zero. Average spending fell 44, the army
was 1.94 smaller and civilian losses increased 0.33. No result
changed at 150, 210 or 300. The final margin was 22 wins, 22 losses
and four unfinished games.

Keep this version available for comparison. A shared target alone
still accepts multi-unit losses under tower fire. For the next test
check the time needed to finish against the losses while closing.
59418 and 59419 are particularly useful together. Both destroyed
the tower, with very different costs.

[First orders](results/classic_pace_press_maps_orders.csv) ·
[Parties and windows](results/classic_pace_press_maps_party.csv) ·
[Target health](results/classic_pace_press_maps_targets.csv) ·
[Building losses](results/classic_pace_press_maps_losses.csv) ·
[Games](results/classic_pace_press_maps_games.csv) ·
[Matched seats](results/classic_pace_press_maps_effects.csv) ·
[Outcomes](results/classic_pace_press_maps_outcomes.csv) ·
[Map changes](results/classic_pace_press_maps_summary.csv)

### How much fire can a retreat avoid

Compare the original attackers' incoming damage for 20.52 seconds
before recall with the next two minutes in each branch. Check the
source ID against the shared target. There is a useful difference
between trying to break an isolated tower and attacking into crossfire.

* On 58715 the tower alone dealt the 508 damage in the lead-up.
  On retreat it went on to deal 1,043, killing seven. On staying
  it dealt 281, killing two.
* On 59407 the tower dealt 541 of 2,344. Retreat took the group
  away from the ships. On staying they lost four troops to a
  battleship and another to a frigate.
* On 59419 a second attacker was involved before the decision.
  The tower accounted for 351 of 403. Afterward a chariot archer
  killed five of the nine soldiers lost by staying.

Test a shorter exception (`feadf1f8be`). Require the same visible
building and a majority targeting it on two consecutive assessments.
Compare its remaining health to twice the health actually lost
since the previous assessment. Recheck while continuing. The
[damage records](results/classic_pace_press_maps_fire.csv) suggest
this would save the quick finish on 59418 but would miss the
opportunity on 58715. Check isolated towers separately. Hits in the
record measure gross damage, while the proposed rule measures net
health change including repairs.

## Check an isolated tower and a fast finish separately

Freeze `839fabaad1` against `d590fc1589` for 60001–60024. Run the
ordinary 24 maps from Prehistoric through minute 300. Use the mirror
and both seat changes with the PGO simulator. Keep the 150, 210 and
300 outcomes and the matched economic and military summaries. Use
each map once.

At the first different decision, compare the next two minutes of
the original attack. Count completed objectives and the losses and
damage of the original party. Check costs at listed prices and
civilian losses in both armies over the next two and ten minutes.
Inspect the shooters in the worst losses. A general increase in damage
does not by itself justify staying. Keep the distinction between a
fast finish and taking fire only from the tower under attack.

### Start measuring before the majority arrives

On 59418 the earlier estimate used information from the next
assessment. At recall time the damaged tower had just become the
target of a majority. There was no prior majority measurement.
The quick-finish experiment therefore missed the opportunity.
Keep measuring the leading building already targeted by the group.
Still require a majority to stay. Compare net health changes,
including repairs, across consecutive assessments.

| Time from recall | Tower health | Aiming | Survivors |
| ---: | ---: | ---: | ---: |
| −8.208 s | 1,267 | 14 | 32 |
| −4.104 s | 868 | 16 | 32 |
| Decision | 488 | 16 | 31 |
| +4.104 s | 127 | 16 | 31 |

In the replay (`696d08403e`) the preceding loss of 380 health
justified staying. The tower fell in 5.187 seconds. No one in the
party died over the next two minutes. On 59419 the preceding loss
was 166 with 1,324 still to go. The force was also taking fire
from a second attacker. The group went home and lost nobody in
that window, compared with nine when staying.

Of seven previously affected assignments on 59401–59424 only
59418 now stayed. The new order and sample histories matched the
preferred branch in each case through the shorter available horizon,
up to ten minutes after recall. This includes pulling back on 59403
and 59421, where the town centers also fell later on recall. The
experiment has not tested a separate price for finishing town centers.

### A tower firing alone

For a guard tower, also test continuing while health is falling and
only the tower has recently hit the column. Require at least one hit
from it. Any other source or a hit with unknown attacker blocks the
exception. Keep the strength, home alert, live count and attrition
checks and stop on loss of the original target. The recent fire
window covers the last five assessments.

Before the earlier measurement change, repeat the decision with the
isolated tower check on older histories. On 57914 P2 the party
continued with just 220 health left on a tower that lost 272 at the
previous step. In 58715 P1 the drop was only 154 with 1,070 remaining.
The isolated shooter check kept the attack there. On the same map,
draw 0, 1, 5 and 10 random values just before deciding. Immediate
recall lost 7, 7, 7 and 3 attackers in two minutes. Each continuation
lost two. On 58714 P1 all four cases withdrew. Count the four draws
as sensitivity checks on each fight, never as independent maps.

[Visible health](results/classic_pace_aim_health.csv) ·
[Checks against both earlier branches](results/classic_pace_aim_decisions.csv)

The decision rows use `quick_finish` for `feadf1f8be`,
`single_shooter` for `bf06a7929e` and the earlier-base replays, and
`watch_early` for `696d08403e`. The `_records` fields count equal
orders and samples until a difference or the common cutoff. A blank
change time indicates agreement through the cutoff. The large new
test removes only the temporary health print from the last rule
and uses the current worker and defense policy.

## Fresh results for the isolated shooter and fast finish

Keep this rule off. **It changed no orders on the 23 usable maps.**
All three runs on 60007 hit the same step budget at 225:48.788.
Keep the failure visible and exclude the map. The
[budget correction](CLASSIC_TURN_BUDGET.md) has a separate test.

| Minute | Wins | Losses | Unfinished | Tied maps |
| --- | ---: | ---: | ---: | ---: |
| 150 | 3 | 3 | 40 | 23 |
| 210 | 14 | 14 | 18 | 23 |
| 300 | 17 | 17 | 12 | 23 |

All 46 seat comparisons kept the same observed commands and
trajectory through the common endpoint. There is no changed fight
for the two-minute comparison. This answers how often the rule
matters on these maps. It leaves the value of pressing an isolated
tower open.

### What the pushes actually fought

Count each mirror once. Of 59 pushes, 30 recorded a recall.
Two recalled for losing, 13 for recent attrition and 15 for
falling below the original strength threshold. Only the last reason
can enter this rule. Three of those fifteen were outside its ages.
Twelve passed the age, size and strength conditions.

Look at the last 20.52 seconds before each of the twelve recalls.
Follow the original push including reported upgrades. In eleven
cases two or more different enemy weapons damaged the group.
In the twelfth, 60017 P1 at 72:49, one Spearman dealt 124 damage.
The push was hitting **two Town Centers**, dealing 306 and 394.
Eight members had damaged each building in the interval. They can
change targets. Those counts alone cannot tell us which building
a majority was targeting at the decision.

The hit window uses recorded damage, including fire from sources
that may no longer be visible. It cannot reconstruct exact targeting,
current building health after repairs, home alarms or the sources
known to the AI at a specific assessment. In particular it cannot
show a fast finish simply by adding damage across the interval.
Investigate the choice of objective and how to keep fire on it
before making the army stay longer.

[Panel](results/classic_pace_press_watch_panel.csv) ·
[Games including errors](results/classic_pace_press_watch_games.csv) ·
[Outcomes](results/classic_pace_press_watch_outcomes.csv) ·
[Map pairs](results/classic_pace_press_watch_maps.csv) ·
[Order checks](results/classic_pace_press_watch_orders.csv) ·
[Seat comparisons](results/classic_pace_press_watch_matched.csv) ·
[Estimates](results/classic_pace_press_watch_measures.csv)

[Pushes](results/classic_pace_press_watch_pushes.csv) ·
[Objects involved in the last exchanges](results/classic_pace_press_watch_targets.csv)

Times are milliseconds. Join the object table on seed, seat and
launch. `damage` is damage to the named object, `received` is
damage from it to the push and `attackers` counts distinct members
who hit it. A blank class means the replay did not identify it.
