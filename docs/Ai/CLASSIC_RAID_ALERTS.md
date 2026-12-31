# When is it safe to send the guard out?

The time since the last home alarm tells us much more about
**which town is under pressure** than about when it should raid.
Check the soldiers' current fight and the defenses on their
route before changing the raid interval.

## Compare departures from the same seat in the same age

Use two existing samples of Classic duels from Prehistoric. Take
all the observed land parties through defeat or minute 300.

* `mirror21` uses both players in 21 mirror games on 60101–60121
  with `d590fc1589`. This is a fixed subset of the
  [archer comparison](CLASSIC_HOME_ARCHERS.md).
* `columns31` uses the two separate substitutions of `3098eb7f38`
  against `2b8e411853` on 61001–61032. Omit 61010 as in the
  [release comparison](CLASSIC_RELEASE_COLUMNS.md). Each of these
  62 games contributes one seat.

A recent departure is within two minutes of an all-clear.
An alarm is the next transition into home defense within two
minutes of the departure. Use simulation time in both directions.
Keep only departures with two minutes of follow-up in this table.

| Sample | After a recent all-clear | Other departures | Raw difference | Difference within seat and age |
| --- | ---: | ---: | ---: | ---: |
| Mirror | 146/313 (46.6%) | 72/489 (14.7%) | +31.9 points | +0.9 points |
| Columns | 161/382 (42.1%) | 103/727 (14.2%) | +28.0 points | +0.3 points |

For each map, player and exact epoch with both kinds of
departure, subtract the second rate from the first. Weight that
difference by `recent × other / (recent + other)`, using the counts
of departures. There were 104 such groups in the first sample and
139 in the second. Giving each group the same weight yields −3.8
and −0.8 points. Restricting the weighted comparison to Bronze
through Middle gives −6.1 and −8.2 points. Some of the busiest
fronts have very few departures after a long quiet stretch.

Use the epoch on the party roster. The preceding half-minute
sample gives a different age on 16 departures. Keep the nine
departures with shorter follow-up in the files and in the
counts below. One incursion can affect several parties and the
same unit can go on several raids. The comparisons describe
what happened. They cannot predict the effect of holding the
army home.

## What the soldiers did

| Land raids | Mirror | Columns |
| --- | ---: | ---: |
| Total | 805 | 1,115 |
| Sent during an active alarm | 0 | 0 |
| Immediately ordered to retreat on the launch step | 4 | 4 |
| Told to retreat for enemy strength in the first two minutes, including immediate orders | 354 | 530 |
| Of these, no recorded hit on an enemy before retreat | 61 | 137 |
| Bronze through Middle, any duration | 271 | 401 |
| Of these, carrying at least one gun | 29 | 36 |

A rapid retreat can follow an effective raid. Count live party
members' hits on the enemy until the first strength retreat or
release. Follow unit IDs through upgrades. Among the quick retreats,
the median party had already landed 20 hits for 268 damage in
the first sample and 11 for 154 in the second. A separate `firing`
column counts how many members had hit an enemy in the ten seconds
leading up to dispatch. A projectile can land after a change of
orders.

On 61032 seat two, groups 38 through 43 left between 103:30 and
114:15. Five of the six retreats reported exactly 437,500 enemy
strength. The enemy town coordinates printed by the planner
changed, but the group reports show repeated moves toward 73,67.
The town field in the data refers to the planner's known town.
A raid can select a different worksite while moving.

[All departures](results/classic_pace_raid_alerts_cases.csv) ·
[Alarm counts](results/classic_pace_raid_alerts_rates.csv) ·
[Within-seat comparisons](results/classic_pace_raid_alerts_matched.csv) ·
[Weighting](results/classic_pace_raid_alerts_within.csv)

Times in the files are milliseconds. `since` and `next` are
intervals relative to the departure. `first_flee` records the
group's strength test. `why` records how the controller eventually
released the group. Returning there only means the controller
handed the soldiers off. It does not establish that they arrived.

## Should the guard keep fighting instead?

Try three changes to the final decision to send a land party.
All leave the existing defense orders in place when they stop
a raid. Keep all three off. On the cases where they intervene,
the raid order can save lives by **getting the soldiers out**.

| Test | When it applies | Checks | Checks that altered the plan | Starts that changed |
| --- | --- | ---: | ---: | ---: |
| Reserve | Bronze through Industrial, leave one guard for each visible attacker on the approaches if at least three are present | 97 | 5 | 1/14 |
| Strength | Stone through Industrial, enemy strength within ten tiles of the prospective party center exceeds 1.5 times its own | 158 | 17 | 6/10 |
| Busy | The pool is fighting and at least one third of the selected units are attacking | 38 | 37 | 3/6 |

Count repeat checks, including retries following a hold. The
reserve can also shrink a party. On 61029 there were 19 available
and 15 enemies nearby. A party of four was below the minimum.
For strength, sum current HP times attack over soldiers and
buildings. The experiment attempted to exempt siege by category.
The game classifies the gun on 61008 as a soldier. Include it
here. Use the siege type table for any further exclusions.

Track the same members as the first party affected in the
control, including soldiers who never leave in the variant.
The table gives totals of variant minus control over changed
seats. Exchange is the cost of military units they killed less
their own losses at list prices. The last column covers friendly
land citizens killed **anywhere** in the same interval.

| Rule | Minutes | Damage dealt | Soldiers lost | Deaths to towers | Military exchange | Citizen deaths |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Reserve | 2 | +549 | +3 | 0 | +60 | 0 |
| Reserve | 10 | +563 | +3 | 0 | −190 | +2 |
| Strength | 2 | +9,651 | +38 | +12 | −870 | −1 |
| Strength | 10 | −280 | +4 | 0 | +1,730 | +21 |
| Busy | 2 | +3,257 | +19 | +3 | −1,060 | 0 |
| Busy | 10 | +3,422 | +3 | −3 | +1,500 | +9 |

A later improvement in exchange is worth preserving as a lead.
The ten-minute median exchange changed by +155 for strength
and +760 for busy. However, for strength the median increase in
friendly citizen deaths was three. Across the same six starts,
33 fewer enemy citizens died. At the common end the friendly
death total flips to 182 fewer. Two starts illustrate the risk
of choosing a rule from that total alone. In seat two on 60115,
the town that lost around minute 115 kept playing through 140
and had 117 more workers at the matched sample. On 60105 it had
15 fewer. A hold affects both sides' later spending and battles.

### Replays and selection

Use the same Prehistoric settings as the comparison each
control came from. Compare each new run only with the same
map, player and opponent. These are deliberately difficult
situations. Some are used by more than one experiment.

* Take six seats from the [archer pilot](CLASSIC_HOME_ARCHERS.md)
  at `857fd99973` versus `3098eb7f38` through minute 140. Test
  reserve (`hold2219`, `4d1399dc5f`), strength (`now2226`,
  `ab5aadc651`) and busy (`stand2232`, `5402ae1c2c`).
* Repeat reserve on eight seats from Columns with repeated
  alarms around Bronze through Middle departures before minute
  130. Run to 150 (`front2223`, `a48d230478`). Repeat strength
  on all four seats with immediate retreats through 155
  (`keep2232`, `3f03b2ad80`).

[All paired checks](results/classic_pace_raid_alerts_replays.csv) ·
[Reviews](results/classic_pace_raid_alerts_reviews.csv) ·
[First changed decisions](results/classic_pace_raid_alerts_first.csv) ·
[Original soldiers](results/classic_pace_raid_alerts_parties.csv) ·
[Both economies and armies](results/classic_pace_raid_alerts_results.csv)

`seen` counts nearby land threats, enemy soldiers or the pool's
own attacking members, respectively. `mark` and `alarm` in the
result files both refer to the first observed departure change.
Count battle events from that time and use the closest common
half-minute samples at or before the endpoints for the economy.
A window labeled 300 ends at the earlier game's cutoff. In the
party file `citizens` counts enemy victims of that group. In the
economy file it counts the player's own losses. `net_income`
subtracts the change in stockpiles from receipts. The adjusted
exchange columns in that file use each side's income over the
window. A brief window with no receipts can be unrepresentative.
