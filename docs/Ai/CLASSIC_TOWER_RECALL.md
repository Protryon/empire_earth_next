# When to pull an army out of tower fire

**Keep the march. Reconsider it when a soldier takes a shot.**
[Posting incomplete armies at home](CLASSIC_SMALL_ARMIES.md) gave
up pressure even when the path was open. A building hitting a member
of an unsupported column is much stronger evidence. Even then the
enemy may have many workers within reach.

## What changes in the field

The [army controller](../../data/ai/classic_lua/army.lua) applies this
rule to territory attacks in ordinary land games, Copper through
Industrial. The group must be on its attack task, more than 12 tiles
from the home town. The limit is 16 members unless the formation
[just lost its tower guns](#after-the-last-gun-falls). It must have a report
of an armed building hitting one of those members. A hit on a nearby
group cannot send this group home. A single active friendly Sampson,
ram, ranged siege weapon or other siege or artillery unit in the
group keeps the attack going. The [Sampsons study](CLASSIC_SAMPSONS.md)
explains the exception.

The return uses the existing retreat orders. At three game minutes
the controller can order a direct walk to the town. On arrival the
survivors are released. At five minutes a stranded group is released
with its move still active. Only a return to defense sets a reserve.
For the next ten game minutes, a new raid leaves at least as many
available soldiers as came back in the last group, with the usual
minimum of two defenders. The raid still requires 14 soldiers.
The reserve is a count. A returning soldier can go on the next raid
if someone else is available to cover the town.

Player logs show `army.recall` with the group, size, victim, attacker
and position. `army.returned` includes the remaining head count and
elapsed milliseconds. `home=1` records the group's change to defense.
That is a group arrival test. Individual stragglers can still be walking.

## How the returning soldiers performed

On eight map openings Classic fought itself four times per policy.
In each pair the candidate withdrew while the reference kept fighting.
The [combat records](results/classic_tower_recall.csv) start at the
first changed order. Every number below counts only the soldiers alive
at that point, including later upgrades and reassignments. Deaths by
towers are a subset of military deaths. Exchange is the base resource
cost of enemy military killed minus the cost of these soldiers lost.
Buildings and citizens are tracked separately.

| Time from recall | Pairs | Soldiers lost, stay → return | Killed by towers | Enemy workers killed | Exchange change, mean / median | Better / tied / worse |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 5 min | 32 | 293 → 49 | 212 → 20 | 48 → 12 | +533 / +450 | 32 / 0 / 0 |
| 15 min | 28 | 268 → 120 | 192 → 19 | 48 → 31 | +441 / +420 | 25 / 3 / 0 |
| 30 min | 28 | 268 → 178 | 192 → 30 | 48 → 50 | +465 / +355 | 25 / 3 / 0 |

The eight seeds represent eight situations. Extra draws measure
sensitivity within each one. Seed 2782 had only 668 seconds left
after the order, so all four repeats drop out of the longer windows.

Of 296 soldiers, 272 made it to group release. The median time was
about a minute. By 30 minutes, 182 of the 268 soldiers eligible for
that window had joined at least one raid. The reference lost all 268.
The returning side destroyed 14 buildings in that interval, seven
of them farms. Neither side's tracked soldiers destroyed a tower.
At five minutes the reference had destroyed eight farms and the
returning side had destroyed one other building.

## Whole games

The same 32 pairs ended with five wins, four losses and 23 time limits
for the reference, six wins, four losses and 22 time limits for the
return. All-army exchange fell by 432 resources on average and 155 at
the median. Seed 2785 contributed a total of −18,895 across four
pairs, even as two more games ended in wins. It remains in the totals.

| Change for the withdrawing player | Mean | Median |
| --- | ---: | ---: |
| Deposited resources | +883 | +1,304 |
| Deposits minus opponent deposits | +2,612 | +1,864 |
| Workers alive | +11.5 | +10 |
| Military alive | +11 | +5.5 |
| Own land worker combat deaths | +4.1 | −1.5 |
| Enemy land worker combat deaths | −5.3 | +0.5 |

The [game-five configuration](CLASSIC_GAME_5.md) is a warning about
defense. Without extra draws the candidate lost 363 workers in combat
against 200 for the reference. Both reached the time limit. In the
other repeats the difference was +26, +60 and −132. The first five
minutes were better for the returning army in all four. Later work
assignments during the enemy invasion still need attention.

## Check on new maps

[Eight new openings](results/classic_tower_recall_games.csv), 2800
through 2807, include the unchanged game on 2805. Both sides recorded
four wins, one loss and three time limits as the tested player. The
whole army's exchange improved by 2,387 on average and 1,195 at the
median. Deposits rose by 2,832 on average and fell by 93 at the median.
Own worker deaths increased by 18 across the eight games. Enemy worker
deaths rose by 244 overall but fell by 17.5 at the median.

Of the seven groups that came under fire, the reference lost all
87 soldiers in five minutes. The withdrawing side lost 20, six of
them to towers. The corresponding tower death count for the reference
was 47. Exchange improved on six maps, by 794 on average and 850 at
the median. The reference killed **43 enemy workers against six**.
On 2801 and 2804 alone the counts were 33 against three. At 30 minutes
the six comparable groups had lost 71 soldiers against 43 and killed
43 workers against 15. Keeping soldiers alive can give up an
opportunity to disrupt production.

## Should the group stay a few seconds to kill workers?

Keep the immediate order for now. The [delay trials](results/classic_tower_recall_delay.csv)
start with the same roster at the same hit. Classic tried to stay
for 20 seconds if it saw at least four enemy workers within eight
tiles of the group center. Having fewer than two in sight ended the
grace period. The player can see workers it cannot reach.

* `workBack` checked again on the next building hit. On eleven
  openings it gained 12 worker kills and lost 31 extra soldiers
  in five minutes relative to returning right away. A pause between
  hits could leave the group exposed for 50 seconds or longer.
* `timeBack` checked on each update. Across six selected openings
  it gained eight worker kills and lost 15 extra soldiers in five
  minutes. At 30 minutes it had gained four worker kills and lost
  ten extra soldiers. Exchange was 1,230 resources worse and the
  returning groups had destroyed six buildings against one.

The strict deadline is a separate comparison on 2774, 2784, 2801,
2802, 2804 and 2806. On 2804 the attackers initially saw just one
worker, so even the delayed rule brought them straight back. The
reference went on to kill 16 workers. On 2801 the attackers already
saw at least 16. The original group killed 17, the delayed group
five and the immediately returning group three. A count of workers
close to the formation cannot identify both opportunities.

## What is paired

Use Prehistoric starts, random civilizations on standard maps, seat
one on even seeds and seat two on odd seeds. The exception is the
high-resource game-five setup on seed 336257649, seat two. This is a
Classic mirror using the playtest's setup, with no human commands.

* `prior` covers three selected situations, 2766, 2774 and 336257649,
  at 9,000 seconds. `repeat` covers the five affected openings of
  2780 through 2787 at 12,000 seconds. Both use the Linux PGO simulator
  based on `6ae821827a` with payment and deposit tracing. The first
  experiments preceded the [tree assignment fix](CLASSIC_TREE_JOBS.md).
  The second set includes it.
* The draw counts are zero, one, five and ten immediately before the
  decision, using the same stream on both sides. The
  [scorer](../../tools/classic_ai/pilots/recovery/army_recalls.py)
  verifies the scripts, history, draw sequence, original formation,
  surviving roster, recent hit and exact move receipt. A unit can be
  upgraded and killed before the group learns its new ID. For that
  case the last complete ordered roster and the move selection must
  agree. Only the common observation interval counts.
* `recheck` uses 2766, 2774, 2784 and 336257649 at 9,000 seconds
  with the [weapon query](CLASSIC_WEAPON_FACTORS.md) and the scripts
  from `f09b5551f6` plus this rule. All four repeated the five and
  15 minute combat results without extra draws. The 30 minute
  results differed on 2774. These four are validation runs, excluded
  from the 32 pairs. `new` uses the same build at 12,000 seconds
  with no extra draws.

Given paired `copper_counterfire.py` opening scores, a bank prefix
before the resource and seat suffixes, and the completed draw variants,
rescore a 12,000-second bank from the repository root with

```bash
p=tools/classic_ai/pilots/recovery
python3 -IB "$p/army_recalls.py" "$bank" "$scores" \
  --seconds 12000 --trial coverBack --counts 0 1 5 10 > "$out"
```

Use only count zero for the rechecks and the new maps. The
[Lua tests](../../tools/classic_ai/army_recall_tests.lua) exercise
the mission filters, support, walk home, timeouts and reserve size.

## After the last gun falls

Extend the recall to a larger escort only when its own battery
had a tower attack on the same objective within the last 25
seconds. Keep the other checks, including a fresh hit on the
formation and no remaining breach unit. A hit from a neighboring
tower counts. An old order, a different destination, a wall
target or a hit on the next formation does not. An army that
arrived without guns still gets the original size limit.

Use the existing 25-second siege window. The siege controller
records an accepted attack or approach. It need not have dealt
damage yet. `army.last_gun` logs the group, gun, target and
elapsed milliseconds with the recall. That time measures the
last active siege assignment. The gun can die after that order.

Repeat the [20 assaults on overlapping towers](CLASSIC_TOWER_FOCUS.md#twenty-repeated-attacks)
through victory or minute 135 with the tower targeting fix on
both sides of the comparison. These are 19 maps selected for
a different problem in the same situation. Use `2f43a0a2d4`
against `0757413707` on eleven seats and `c2f0aef460` against
`b1c58ad14c` on nine. The rule changed four of 20 games and
the rest matched. Check the first withdrawal in each changed
game against the departure roster after upgrades and losses,
a hit from the reported building and the actual move receipt.
Track the same 111 surviving soldiers after they change jobs.

| After the decision | Lost before / now | Killed by towers | Released on return | Sent on a later raid | Change in raw exchange, mean / median |
| --- | ---: | ---: | ---: | ---: | ---: |
| One minute | 64 / 5 | 35 / 2 | 0 / 85 | 0 / 0 | +483 / +625 |
| Two minutes | 66 / 11 | 36 / 2 | 13 / 101 | 0 / 0 | +410 / +620 |
| Five minutes | 70 / 14 | 40 / 2 | 41 / 101 | 0 / 22 | +685 / +655 |
| Ten minutes | 74 / 21 | 40 / 6 | 41 / 101 | 12 / 26 | +708 / +490 |
| Fifteen minutes | 77 / 35 | 40 / 11 | 41 / 101 | 17 / 34 | +586 / +353 |

Return and later raid counts are cumulative. A soldier can die
later in the same interval. At ten minutes all four formations
lost fewer soldiers, and three had a better exchange. On 61025
bringing home all 21 soldiers gave up 410 of exchange. On 61730
the whole group of 25 had died. Sixteen got home and 15 fought
on a new raid. On 61028 the earlier policy eventually saved 15
at four minutes. This one saved 27 in 46 seconds.

The earlier groups dealt 18,738 damage in ten minutes against
7,171 after withdrawal. They killed one worker against none.
Across both fronts the AI killed 32 enemy workers before and
57 now, but also lost five of its own before and 13 now. Its
whole-army exchange went from −2,020 to +1,330 in those ten
minutes. By the final common samples it had 240 troops against
the previous 317 and its forces had killed 128 enemy workers
since the change against 190 before. Four selected returns say
little about the long-run strength of the whole army. Keep the
improvement to the specific fight. Watch what the recovered
soldiers do next.

### Verification and independent maps

Repeat all four affected games with the exact gameplay patch from
`06fedef598`, applied as `95fd7e2915` on the earlier column maps
and `ac30bb1fdb` on the later artillery maps. All 37,968 checks
and 55,527 records matched the pilots. In the new log the tower
assignment was active 8.2 to 17.4 seconds before withdrawal.
The volley column in the check table is the start of an
assignment, which may be much earlier. In the crew table
`return_order` is reconstructed from the return report and stays
blank until the group arrives. In the battle table, `300` means
the final common observation, no later than game minute 135.

[All 20 decisions](results/classic_pace_last_gun_proof.csv) ·
[Follow the soldiers](results/classic_pace_last_gun_crews.csv) ·
[Both towns](results/classic_pace_last_gun_battles.csv) ·
[Production replays](results/classic_pace_last_gun_verification.csv) ·
[Means and medians](results/classic_pace_last_gun_measures.csv)

Freeze `06fedef598` against `d7bb822e04` for 62601–62624.
Use the same paid PGO setup, ordinary Classic permissions, random
civilizations and Low, Low, High, High schedule as the
[release comparison](CLASSIC_RELEASE_COLUMNS.md). Start in
Prehistoric and stop at defeat or minute 300. Run the previous
version in both seats, then change one seat at a time. Count all
maps, including unchanged ones, and report interruptions. Use
the map average of both seat changes at the last common samples,
with mean, median and signs. Score wins and losses separately
from still-open games. Measure the first qualifying hit, two-
and ten-minute losses and raw exchange for its escort, return
counts, later raids, whole-army exchange, exchange adjusted for
income after stores, citizen deaths and production. Flag any
case where the roster cannot be reconciled with the order.

## Three independent comparisons

**Keep the short recall.** There was no opportunity to exercise it
on the new 24-map set. Saving an assignment beyond 25 seconds gave
mixed results. An assault that has already reached the enemy's farms
can do considerable damage even after losing the guns.

Each map uses one previous-against-previous game and two substitutions,
one per side. Play Classic from Prehistoric with paid technology,
alternating pairs of Low and High resource starts, on the fixed PGO
runner through defeat or minute 300. The three rows test different
changes on independent maps. The two sides share a map. Count both
when measuring the change in outcome per map.

| Test | Compared versions | Seeds | Different orders | Wins | Losses | Open | Maps better / tied / worse |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| [Finish the current target](CLASSIC_TOWER_FOCUS.md#independent-games-with-overlapping-fire) | `9808cbdb9a` against `ebd7415ea5` | 62501–62524 | 17 / 48 | 20 | 16 | 12 | 5 / 18 / 1 |
| Recall after a recent volley | `06fedef598` against `d7bb822e04` | 62601–62624 | 0 / 48 | 23 | 23 | 2 | 0 / 24 / 0 |
| Keep the position of the last battery | `f83224f08f` against `3cbaa00e23` | 66001–66016 | 2 / 32 | 13 | 13 | 6 | 0 / 16 / 0 |

The scores include unchanged seats. A pair without a different order
provides no observation on the success of a retreat. Two earlier
experiments can produce different activation rates because the rules
used in their controls differ. In the first set the control also
lacks the recent-volley recall.

[192 games](results/classic_pace_rear_guard_games.csv) ·
[First changes](results/classic_pace_rear_guard_orders.csv) ·
[Last common samples](results/classic_pace_rear_guard_cases.csv) ·
[Map measures](results/classic_pace_rear_guard_measures.csv) ·
[Scores](results/classic_pace_rear_guard_score.csv)

## When the firing assignment has expired

The extended rule remembers the tower position after the battery
stops firing. It still requires the same attack and objective, the
group centre within 14 tiles of the tower, loss of the last breach
unit and a fresh hit on a soldier in the group. A wall assignment
does not qualify.

In the [two affected seats](results/classic_pace_rear_guard_fresh.csv)
the firing assignments were 34.9 and 88.2 seconds old. Both groups
would have come home anyway, once reduced to 16. On 66004 seat two
the [earlier order](results/classic_pace_rear_guard_fresh_orders.csv)
brought 16 home instead of 13. On 66014 seat one it brought 12 home
instead of eight. The first seat still won and the second still lost.

| Minutes from the change | Deaths before / after | Killed by towers | Enemy workers killed | Military exchange |
| --- | ---: | ---: | ---: | ---: |
| 2 | 22 / 21 | 6 / 5 | 0 / 0 | −590 / −900 |
| 5 | 25 / 21 | 6 / 5 | 2 / 0 | −110 / +540 |
| 10 | 35 / 35 | 8 / 5 | 3 / 0 | +150 / +710 |

Follow the [original soldiers](results/classic_pace_rear_guard_fresh_roster.csv)
even if they rejoin another group. The [two towns](results/classic_pace_rear_guard_fresh_towns.csv)
also have very different outcomes. The losing seat fell about 74
minutes earlier. At the last common sample it had lost 114 additional
workers, despite improving its military exchange by 7,305. That
explains much of the difference in the long comparison. It cannot
identify which earlier decision lost the economy.

## Does the group still have useful targets?

Select ten historical assaults for losses around the time the guns
fell. Reuse each original opponent. Nine games changed with the
extended rule. Compare those nine again, this time cancelling the
extended recall while anyone is attacking a visible enemy citizen
or at least one quarter of the group is attacking enemy soldiers.
Check the group again on the next hit. Keep the short recall and
the existing rule for small groups.

| Policy at two minutes | Own losses | Killed by towers | Enemy workers killed | Enemy buildings down | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original on each map | 135 | 82 | 69 | 10 | −5,115 |
| Recall on the next hit | 11 | 3 | 1 | 0 | −805 |
| Stay while engaged | 96 | 58 | 64 | 4 | −2,455 |

The selected controls use `9808cbdb9a` on 62522, `06fedef598` on
62601, 62603 and 62609, `8b98ac7243` on 65402, 65403 and 65408,
and `4bce5c817c` on 65609, 65613 and 65616. On 65402 the extension
never changed play. The engagement check changed three of the other
nine games. It bought enough time on 62522 to kill the same 20 workers
and save five soldiers. On 62609 it saved 11 without giving up a
worker or building kill. On 65408 it saved 23 but gave up five workers
and six farms. That last trade is why both target value and formation
survival belong in a test of this decision.

[Selection](results/classic_pace_rear_guard_selected.csv) ·
[Orders](results/classic_pace_rear_guard_orders_at_recall.csv) ·
[Original and extended rosters](results/classic_pace_rear_guard_roster.csv) ·
[Individual losses](results/classic_pace_rear_guard_attackers.csv) ·
[Conditional replays](results/classic_pace_rear_guard_contact.csv) ·
[Live targets](results/classic_pace_rear_guard_targets.csv) ·
[Decisions](results/classic_pace_rear_guard_decisions.csv) ·
[Conditional rosters](results/classic_pace_rear_guard_engaged.csv)

Time in roster files is seconds since the first change of the
extended version. Time in the town windows is in minutes, with
300 marking the earlier endpoint. Complete the window on both
sides to include it. In the conditional test nine pairs reach two
minutes, eight reach five and seven reach ten.
