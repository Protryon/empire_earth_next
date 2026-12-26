# When to pull a small army out of tower fire

**Keep the march. Reconsider it when a soldier takes a shot.**
[Posting incomplete armies at home](CLASSIC_SMALL_ARMIES.md) gave
up pressure even when the path was open. A building hitting a member
of an unsupported column is much stronger evidence. Even then the
enemy may have many workers within reach.

## What changes in the field

The [army controller](../../data/ai/classic_lua/army.lua) applies this
rule to territory attacks in ordinary land games, Copper through
Industrial. The group must be on its attack task, more than 12 tiles
from the home town, with at most 16 members. It must have a report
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
