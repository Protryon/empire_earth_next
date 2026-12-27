# When the army has guns and the raid has none

On 3066 Low at 5,956,388 ms, a 21-unit raid could set out without
artillery. Classic already owned five Catapults. They belonged to
group 30, which was waiting for 41 more recruits for an attack on
the same opponent. This is a dispatch decision. Buying more guns
would leave the two groups separate.

## Check the reason first

Match the [inventory at departure](results/classic_raid_capacity.csv)
to the actual roster. Seven selected games produced 81 raids with
at least 20 troops from Bronze through Industrial. In these games
each target town had a remembered armed building. The observation
patch left every recorded tick unchanged.

| First applicable condition | Departures |
| --- | ---: |
| At least one gun in the raid | 15 |
| Gun owned but absent from the party | 48 |
| Gun already in production | 4 |
| No completed producer | 8 |
| Short of a resource | 4 |
| Price would draw on the advance | 2 |
| No gun owned or paid for and an idle, affordable, unreserved opportunity | 0 |

Of the 70 launches with no current threat, 43 owned a gun elsewhere.
It could be fighting, guarding town, out of position or already in
a column. Simply counting guns or factories misses this distinction.
The additional `stockroles` trace on 3065, 3066, 3075 and 3085 also
preserved all simulation ticks.

### Moving a gun into the raid

* Swap only from the tail of the same ready pool. Keep the original
  party size and guard count. In [24 pairs](results/classic_reserve_guns.csv)
  six games changed and all six lost ground in both raw military
  exchange and net lead. Across 24 the mean net lead change was
  −1,087 less stored wood and −1,351 without wood, both medians zero.
  Both sides recorded five wins, two losses and 17 unfinished games.
* The [rosters](results/classic_reserve_guns_rosters.csv) contain
  every departure. Filter to phases 3–8 and at least 20 sent. Armed
  sorties rose from 29 of 216 to 36 of 219. All nine transferred
  guns fired, hitting 106 times and finishing two buildings including
  a tower. Enemy citizens killed fell from 701 to 633 and losses
  among the attackers rose from 740 to 771.
* `idleline` instead took ready guns out of waiting armies. Only one
  of six transferred guns hit anything. The net lead less stored
  wood changed by −43,897 on 3066 and −8,417 on 3085.

## Send the escort to the battery

Start with the normal raid checks, including the home alert, cooldown,
available troops and soldiers set aside for defense. Consider only a
regular raid of 20 or more in quiet conditions. A waiting land attack
on the same player needs at least two half-health or better guns
within 16 tiles of town and two minutes of waiting. Exclude fixed
targets and Wonders. Add at least six soldiers from the cleared raid,
capping the combined force at 24 with two ready guns, 34 with three
and 40 with more. Release only the unfilled requests. Preserve paid
training and leave the march and targets to the existing army.

In [eight paired games](results/classic_battery_decisions.csv) the
first such meeting occurred on 3063, 3066, 3069 and 3073. The other
four games had identical ticks. The following rows use the same four
meetings. Follow all 95 soldiers and engines from their first handoff
in each pair, even if they died before marching. In the control,
follow those same IDs in their separate groups. Attribute hits, kills
and losses through upgrades. Count completed structures on the final
hit. [The combat table](results/classic_battery_outcomes.csv) records
the 300 and 600 second windows independently.

| First ten minutes, totals | Separate | Combined | Also retreat | Also regroup |
| --- | ---: | ---: | ---: | ---: |
| Damage from guns | 4,291 | 37,582 | 39,922 | 38,352 |
| Buildings destroyed | 3 | 20 | 21 | 19 |
| Towers destroyed | 0 | 2 | 2 | 2 |
| Enemy citizens killed | 2 | 17 | 17 | 16 |
| Own troops lost | 67 | 92 | 59 | 44 |
| Of which guns | 5 | 11 | 9 | 8 |
| Raw military exchange | −2,740 | −4,595 | −2,810 | −2,140 |

The 19 buildings in the final column include 11 farms, two towers,
two walls or gates and four other buildings. In the first five
minutes the combined force with retreat and regrouping lost 23
troops and no guns, against 46 and two separately. The second five
minutes cost eight guns. Better target access did not solve the
problem of escaping a counterattack.

* `pairwatch` records the handoff in `pairline`. Sending the attack
  without a withdrawal rule left 45.5 fewer troops alive on average
  at three hours. The net lead less stored wood changed by −5,996
  mean and +646 median.
* `dodgecrew` compares the formation with visible mobile opponents
  within 12 tiles, away from the core. Retreat after two consecutive
  five-second checks above 1.5 times own strength or a loss of 20%
  over six checks against at least half own strength. On 3066 the
  order brought 12 soldiers home. Immediate reassignment got all 12
  killed by minute ten after departure.
* `restcrew` keeps the survivors defending within eight tiles of
  town for two minutes after arrival. On 3066 all 12 were still
  alive ten minutes after departure. At three hours all four pairs
  improved net lead less stored wood and income-adjusted military
  exchange. All eight games reached the cap.
* Applying the threat rule to every ordinary army without the joint
  dispatch (`safearmy`) gave two gains and two declines on 3063,
  3066, 3069 and 3085. Mean net lead less stored wood fell 9,040.

| Three-hour change with regrouping | Mean | Median |
| --- | ---: | ---: |
| Net lead less stored wood | +8,247 | +5,948 |
| Net lead without wood | +8,248 | +7,238 |
| Raw military exchange | +4,250 | +3,355 |
| Income-adjusted exchange less stored wood | +5,227 | +3,139 |
| Citizens killed in land combat | −8 | −6 |
| Workers alive | +11.8 | +9 |
| Army alive | −8 | −6 |

These comparisons are small and selected for the opportunity. Verify
the local fight as well as the full-game score when varying the rolls.
The same first fight may recur even after changing a random draw.

## Repeat the decision under different rolls

Replay each of the four openings against its own separate dispatch.
Inject zero, one or five draws immediately before the first joint
decision on **both** sides of each comparison. These are still four
maps. Several repetitions on 3066 had nearly identical fights.
The [eight additional pairs](results/classic_joint_battery_repeats.csv)
alone averaged −754 in net lead less stored wood, median −4,060.
The original four had all improved.

The [additional fights](results/classic_joint_battery_draws.csv)
record the actual draws. Including the original four meetings, the
same soldiers got to buildings more reliably, and lost fewer troops.
After five minutes the counterattack became expensive for the guns.

| Totals over 12 meetings | Separate at 5 min | Together at 5 min | Separate at 10 min | Together at 10 min |
| --- | ---: | ---: | ---: | ---: |
| Buildings destroyed | 6 | 29 | 9 | 48 |
| Towers destroyed | 0 | 6 | 0 | 7 |
| Enemy citizens killed | 6 | 40 | 6 | 49 |
| Troops lost | 137 | 84 | 195 | 141 |
| Guns lost | 8 | 4 | 19 | 26 |
| Raw military exchange | −6,125 | −2,930 | −10,620 | −7,080 |

| Full game change, all 12 pairs | Mean | Median |
| --- | ---: | ---: |
| Net lead less stored wood | +2,247 | +3,351 |
| Net lead without wood | +2,456 | +2,229 |
| Raw military exchange | +6,373 | +2,665 |
| Income-adjusted exchange less stored wood | +5,859 | +1,997 |
| Own citizen combat deaths | +22.6 | +6 |
| Army alive | −10.8 | −15.5 |

Eight pairs gained net lead less stored wood. Removing the largest
gain takes the mean to −1,206. The income-adjusted military result
stays positive at +3,449 by the same test. Across the three repeats
on 3073 there were 259 extra civilian deaths, out of 271 extra
across all maps. It also had the only defeat. The remaining games
on both sides reached the time limit. Check whether Classic is
prepared to fight that opponent before sending the town's reserves.

### Can the escorts protect the retreat?

On 3066 the five guns ran into siege and four horsemen. Three died
within five seconds of the retreat order. A separate response to
workers under attack could also draw units from this formation.
We tested two changes to `restcrew` individually.

* `judgecrew` discounted the guns when judging strength. On 3066
  the group retreated after 98 seconds and lost all 24 units by
  ten minutes. It destroyed one building.
* `covercrew` kept the group out of worker defense. It lost 14
  troops including all five guns, and destroyed six buildings.

On 3069 both trials lost two guns and destroyed six buildings.
[The local fights](results/classic_joint_battery_guard_fights.csv)
and [whole games](results/classic_joint_battery_guards.csv)
compare each with separate dispatch. Neither solved the retreat.
Keep these two variants for research.

### Repeating a handoff

Use the same replay as below with the separate and `restcrew`
policies. Add this immediately inside `M.raid(view, memory)` to
each script for that map. Set `at` in milliseconds to 7198361 on
3063, 5956388 on 3066, 6213401 on 3069 or 6167231 on 3073.
Set `count` to 1 or 5.

```lua
if view.time == at and not memory.test_draw then
    memory.test_draw = true
    local draws = {}
    for i = 1, count do draws[i] = ai.random(0,65535) end
    print("classic_lua decision.roll draws=" .. table.concat(draws,","))
end
```

Pass `--reference` with the original paired scores and `--draws`
with the count to `joined_fights.py`. It checks the original
handoff, tick prefix and draw values. Using the first matching time
from a list fired too early on 3063 and 3069. Keep [those four
comparisons](results/classic_joint_battery_early.csv) separate and
exclude them from all repeat totals above.

## Replay

Use [the frozen simulator and lobby](CLASSIC_FRESH_STRATEGY.md#replay)
against `a45d2e32fc` for 10,800 seconds. Seat one tests even seeds.
Seat two tests odd seeds. Keep every simulation trace on disk.

* The `reservekit` screen uses 3060–3075 and 3080–3087. High is
  3060–3063, 3068, 3071, 3072, 3075 and 3080–3087. The rest use Low.
  Start from the [Stone mix](CLASSIC_OPENING_STOCK.md). The control
  names record the script sets used to check that release. The trial
  applies `reservekit` over its released behavior.
* The remaining comparisons start from `5fe4077630`, named
  `latefood`. Reused `fullcorner` control recordings are from
  `072b251fca` on games where the delayed food search did not run.
  Use the same High and Low mapping. The inventory uses 3063, 3065,
  3066, 3069, 3072, 3075 and 3085 with `raidstock`. The joint screen
  substitutes 3073 and 3086 for 3072.
* Apply campaign patches in order, starting with `pairline` then
  `pairwatch`, then `dodgecrew`, then `restcrew`. Stop at the policy
  under test. Each trial compares against the ordinary control.
  `idleline` and `safearmy` each start directly from that control.

Use a paired dispatch panel for each comparison. The inventory script
requires identical ticks. The joint scoring script checks for a matching
departure, the roster at handoff, and identical ticks before that step.

```sh
p=tools/classic_ai/pilots/recovery
python3 -IB "$p/raid_transfers.py" "$runs" "$pool" pool-rosters.csv
python3 -IB "$p/raid_capacity.py" "$runs" "$inventory" capacity.csv
python3 -IB "$p/joined_fights.py" "$runs" "$combined" first-fights.csv
```

## Repeat after the replacement change

Start at `8630744d23` with the [replacement rule](CLASSIC_REPLACEMENT_WAIT.md).
Apply [jointline](../../tools/classic_ai/pilots/campaign/jointline.patch)
to the tested player only. Leave the other player at `a45d2e32fc`.
The reference label `renewline` was the replacement trial. Match
the seed, stock and seat from the tables. Allow 10,800 seconds and
use the same scoring commands as above.

* On [four familiar maps](results/classic_army_battery_four.csv),
  3063 had no meeting. The [other three](results/classic_army_battery_first.csv)
  destroyed nine buildings in five minutes against two separately,
  with 17 troops lost against 35. By ten minutes they had lost nine
  guns against five. On 3073 the army launched with 36 troops
  against 79, a whole age behind. Net lead less stored wood fell
  8,749 and civilian deaths rose 151.
* Apply [eraescort](../../tools/classic_ai/pilots/campaign/eraescort.patch)
  after `jointline` to enforce the age check already used for a
  large attack. Keep ordinary dispatch when behind. On the
  [three opportunities](results/classic_army_battery_epoch.csv)
  this kept the +14,906 and +9,787 changes on 3066 and 3069 and
  restored all 12,650 normal simulation checks on 3073.
* In [12 further pairs](results/classic_army_battery_field.csv)
  with `jointline` on 3560–3575 excluding 3562, 3563, 3564 and
  3566, four changed. All four gained raw exchange. Mean raw
  exchange was +1,531 across 12, income-adjusted exchange +693,
  net lead less stored wood +46 and net without wood +681.
  All four medians were zero. Two wins stayed wins and a third
  became unfinished. Neither policy lost a game.
* [Three meetings](results/classic_army_battery_field_fights.csv)
  had time for the five and ten minute checks. The fourth, 3574,
  came 293 seconds before the cap. On 3561 Classic had an army
  advantage at departure. At ten minutes the column had lost
  19 of 24 units, both guns included, against three separately.
  It destroyed one building against two. With the whole game
  counted, raw exchange improved by 12,085 while the victory
  slipped away. Inspect the threat response at the target even
  when the global army comparison looks good.

Keep these as experiments. An age check covers one failure.
It cannot by itself ensure a formation can close safely.

### Eight more maps with the age check

Run the same `jointline` and `eraescort` combination on 3576–3583.
Use High on 3576, 3579, 3580 and 3583, Low elsewhere. Six
[game pairs](results/classic_army_battery_fresh.csv) stayed
unchanged. In the two that joined forces, net lead less stored
wood changed by −5,460 and +11,772, and civilian deaths rose
25 and 54. All games hit the cap. Across eight pairs the lead
improved 789 on average and zero at the median. Excluding all
wood gave +148 and zero. Removing the best pair gave −780
even with just the stored wood correction.

The [two first engagements](results/classic_army_battery_fresh_fights.csv)
explain the mixed signal. In five minutes the original troops
destroyed nine buildings against three, at a cost of ten soldiers
against one. After ten minutes they had destroyed 11 buildings
against 13 and lost 14 troops against 18. They killed six citizens
against 20. The faster start did not sustain pressure.
