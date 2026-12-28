# Protect the metal for one gun

[The assault survey](CLASSIC_ASSAULT_GUNS.md) found repeated shortfalls
of one metal while a full army lacked artillery. This experiment leaves
workers, urgent defense, siege orders and the age reserve alone. It
defers routine and raid requests drawing on the missing metal until
the next standing-army review, at most five seconds later.

The rule requires a known fortification, a full field target with at
least 32 soldiers present, three free population slots, enough workers
to clear recovery, a working idle producer and no home alarm. Count
previous generations and paid artillery before reserving anything.
Hold the first gun's metal only if there is enough wood and one
minute of income could close the gap. Recheck alerts and orders
before using a prior review's decision.

## Four cases with little pressure on the home town

[Seventeen pilot comparisons](results/classic_gun_budget_pilots.csv)
share four controls. Every control won. The [actual use](results/classic_gun_budget_pilot_use.csv)
report starts at the earlier of the first different accepted order
and the first different tick. Some comparisons never changed play.

* [Room alone](../../tools/classic_ai/pilots/campaign/roomgun.patch)
  added a gun on 3881. It never hit a fort before the shared clock ended.
* [Protecting room and metal](../../tools/classic_ai/pilots/campaign/savegun.patch)
  and [protecting metal alone](../../tools/classic_ai/pilots/campaign/metalgun.patch)
  produced identical ticks on all four maps. Protecting
  [a second gun](../../tools/classic_ai/pilots/campaign/savepair.patch)
  as well gave fewer fort hits on both 3922 and 3924.
* On 3922, [keeping the age date fixed](../../tools/classic_ai/pilots/campaign/matchgun.patch)
  gave identical ticks to the control. Giving the
  [first gun](../../tools/classic_ai/pilots/campaign/quickgun.patch)
  30 seconds of slack reduced hits on forts from 33 to eight. Allowing
  [two guns](../../tools/classic_ai/pilots/campaign/bridgepair.patch)
  changed the first decision and thus the comparison clock.

[Metal alone](results/classic_gun_budget_four.csv) raised military
exchange in all four games, mean +5,275 and median +4,535. The lead
excluding wood rose by 5,119 on average with median +5,742.
In [the next 20 minutes](results/classic_gun_budget_four_use.csv)
four of six departures included artillery, up from one of six.
Confirmed hits on forts went from five to 113 and towers destroyed
by all units rose from three to nine.

## Protecting the first gun from Bronze

The [expanded comparison](results/classic_gun_budget_early.csv)
uses the shipped [bow line and age check](CLASSIC_BOW_LINE.md).
The broader set includes towns still fighting for survival. Wins
fell from 12 to 10. Losses stayed at 11 and timeouts rose from
nine to 11.

| At the last matched sample | Mean change | Median | Higher / same / lower |
| --- | ---: | ---: | ---: |
| Workers | −3.1 | 0 | 8 / 15 / 9 |
| Army | −4.3 | 0 | 8 / 15 / 9 |
| Civilian combat deaths | −0.2 | 0 | 8 / 18 / 6 |
| Military exchange | −1,060 | 0 | 10 / 15 / 7 |
| Exchange adjusted for income less stored wood | −2,353 | 0 | 9 / 15 / 8 |
| Lead excluding wood | −5,724 | 0 | 11 / 15 / 6 |

On the [18 starts with a changed order](results/classic_gun_budget_early_orders.csv),
[the first 20 minutes](results/classic_gun_budget_early_use.csv)
had 50 gun orders against 44, 16 armed assaults against 12 and
259 confirmed hits against 146. Artillery destroyed 25 buildings
against 13. Tower losses to all attackers only rose from 29 to 30.
Civilian combat deaths fell from 183 to 160. Military exchange
fell by 4,350 in total. Across the full matching period, artillery
went on 54 assaults against 44, but tower kills fell from 141 to
113.

The era at the first different order suggested a timing problem.
On ten starts with a first change in Bronze or Dark, wins fell from
six to three and the mean lead excluding wood fell by 25,702.
On eight later starts wins rose from four to five and that lead rose
by 9,231 on average, median 3,554. This split was chosen after
seeing the outcomes. Starting the rule later can still change the
games in the first group.

## Was the worst outcome repeatable?

On 3923 seat one, the first change at 4,923,206 ms delayed an
ordinary bow order. The next paid gun actually took longer to
arrive in the queue, 532 seconds against 504. The control had
107 workers left and the trial had none. Both games hit the time
limit.

| [Extra draws](results/classic_gun_budget_rolls.csv) | Workers, control and trial | Military exchange change | Change in lead excluding wood |
| --- | --- | ---: | ---: |
| 0 | 107 and 0 | −8,955 | −73,255 |
| 1 | 73 and 85 | +6,495 | −8,577 |
| 5 | 99 and 119 | −7,810 | +36,393 |
| 10 | 125 and 102 | −22,665 | −59,708 |

The collapse did not recur. Both measures still fell in three
of four comparisons. [Confirmed hits](results/classic_gun_budget_roll_use.csv)
also fell in three of four. These are four branches on one map.

## Waiting until Middle Ages

[Running the whole panel again](results/classic_gun_budget_middle.csv)
changed 12 first orders and 11 sets of end scores. Both versions won
12 games, lost 11 and reached the time limit in nine. On 3920 seat
two, a timeout turned into a win at minute 193. On 3925 seat one,
a win at minute 202 became a timeout.

| At the last matched sample | Mean across 32 | Median among 11 changed scores | Higher / same / lower across 32 |
| --- | ---: | ---: | ---: |
| Workers | −1.5 | 0 | 5 / 22 / 5 |
| Army | +4.4 | +20 | 8 / 21 / 3 |
| Civilian combat deaths | −2.5 | 0 | 3 / 25 / 4 |
| Military exchange | +887 | +1,980 | 9 / 21 / 2 |
| Exchange adjusted for income less stored wood | +940 | +1,954 | 7 / 21 / 4 |
| Lead excluding wood | +1,629 | +3,106 | 9 / 21 / 2 |

All six medians across 32 were zero. Removing the biggest gain
in each column still leaves means of +557 in military exchange,
+387 adjusted and +428 in the lead excluding wood. Discounting
only the stored portion of wood makes that last measure more
sensitive to 3920. Its mean gain of 1,284 falls to about zero
without its largest gain.

The [first different order](results/classic_gun_budget_middle_orders.csv)
usually postponed another unit. Over the next ten minutes the
[artillery report](results/classic_gun_budget_middle_use.csv)
shows 13 gun payments against 21 with the new rule. Three of 11
attacks had a gun in the original games and eight of 11 with
the reserve. Military exchange improved by 4,370 in total while
enemy civilian kills fell from 315 to 250.

Across the rest of the common clocks on those 12 maps, total gun
orders fell from 65 to 60. Gun support rose from 18 of 33 attacks
to 25 of 35. Confirmed hits on forts rose from 537 to 806.
Kills of completed towers by all units rose from 98 to 105.
In the 11 complete 20-minute windows, total military exchange
improved by 7,455 but the median change was zero. Gains in fire
support and casualties are more convincing than a change in win
rate on this sample.

## Replaying the two changed results

Repeat both starts with one, five or ten extra draws immediately
before the different purchase on both policies. Each pair had the
same pre-decision ticks and draw values. The control and trial
both timed out in all [six replays](results/classic_gun_budget_middle_rolls.csv).

| Map and seat | Draws | Workers, control and trial | Civilian deaths after the decision | Raw exchange change | Income-adjusted change less stored wood | Lead change excluding wood |
| --- | ---: | --- | --- | ---: | ---: | ---: |
| 3920 seat two | 1 | 144 and 142 | 15 and 73 | +4,815 | +3,888 | −9,059 |
| 3920 seat two | 5 | 145 and 142 | 68 and 73 | +245 | +356 | −1,679 |
| 3920 seat two | 10 | 145 and 154 | 39 and 20 | +8,930 | +9,846 | +14,129 |
| 3925 seat one | 1 | 143 and 140 | 11 and 15 | +11,260 | +10,561 | +11,360 |
| 3925 seat one | 5 | 143 and 148 | 27 and 24 | +4,270 | +2,836 | −3,145 |
| 3925 seat one | 10 | 124 and 124 | 18 and 31 | +285 | −1,247 | −4,306 |

The [assault records](results/classic_gun_budget_middle_roll_use.csv)
show 19 of 31 departures with guns in the controls and 28 of 33
with the reserve. Gun hits on forts rose from 346 to 457. Guns
finished 14 forts against 25. Across these pairs the median gain in
raw exchange was 4,543, with a median loss of 2,412 in the lead
excluding wood.

There are only two maps here. In particular, on 3920 the one-draw
and five-draw trials had identical recorded ticks. Their logs
differed on the random draws and two army diagnostics. The controls
differed substantially. The one-draw pair accounts for the entire
net increase of 58 in civilian combat deaths. Of 73 in its trial,
44 were farming and 23 cutting wood. For the same pair enemy
civilian kills fell from 174 to 71. Retaining the first gun more
often helped the military exchange but gave no dependable result
for the economy or winner.

## Reproduce

The pilots use the [assault survey](CLASSIC_ASSAULT_GUNS.md)
opponents and the patches linked above, applied separately.
For the full comparison start from `4140d84d2d` with
[the same Prehistoric schedules](CLASSIC_BOW_LINE.md),
[metalarch](../../tools/classic_ai/pilots/campaign/metalarch.patch)
for the early version and [midsteel](../../tools/classic_ai/pilots/campaign/midsteel.patch)
on top for the later start. The only additional change is the
minimum era for the new reserve. Use the candidate's actual seat,
including the return game on the second panel.

Give the runs directory, output file and paired scores to
[artillery_supply](../../tools/classic_ai/pilots/recovery/artillery_supply.py)
and [defense_reach](../../tools/classic_ai/pilots/recovery/defense_reach.py).
Split repeated starts into separate paired inputs. Count towers,
gates and walls as forts. For the additional draws use the
[standing purchase hook](../../tools/classic_ai/pilots/recovery/decision_rolls.py)
at `branch_ms` with the indicated draw counts on both sides.
Check both branches against their original ticks before the hook
and match the draws across policies.
