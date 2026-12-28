# When a weakened attack still outnumbers the defenders

Classic normally brings an attack home when it falls below 60%
of its starting strength. [This trial](../../tools/classic_ai/pilots/campaign/pushpress.patch)
gave the survivors up to two extra minutes if the town had no
alarm and the column still had at least 12 soldiers, half its
original headcount, a third of its starting power and more than
twice the nearby enemy strength. The normal time limit and
checks for recent attrition, overwhelming opposition and peace
still applied.

## What a longer attack bought

In [seven selected games](results/classic_press_column.csv) the
control already won. All seven also won with the extension. Five
finished sooner. The mean saving was 5.6 minutes and the median
was 3.5. At the last shared sample, mean military exchange rose by
1,269 and median by 740. Exchange adjusted for income with stored
wood discounted rose by 1,882 and 1,428. The lead from deposits
less losses excluding wood gained 1,038 and 1,052.

The [same attackers](results/classic_press_roster.csv) paid for
that time under tower fire. Six attacks had a full two-minute
window after the first different withdrawal.

| In the next two minutes | Go home | Continue |
| --- | ---: | ---: |
| Soldiers lost by that column | 6 | 39 |
| Killed by towers | 5 | 35 |
| Enemy citizens killed by that column | 0 | 24 |
| Completed buildings destroyed | 0 | 16 |
| Of which towers | 0 | 3 |
| Military exchange | −510 | −1,760 |

At five minutes the extended columns had killed 45 citizens
against 16. The [entire army](results/classic_press_whole_army.csv)
had killed 80 against 85. Crediting an attack with its own kills
can miss the work another group would have done.

On [3875 with an early bow](results/classic_press_3875.csv), continuing
changed a timeout to a win at minute 189. Requiring a
[two-epoch lead](../../tools/classic_ai/pilots/campaign/bowlead.patch)
left the timeout. The first [affected groups](results/classic_press_3875_roster.csv)
were different. The restricted version waited until minute 206
and its troops destroyed 18 buildings without losses in two
minutes. Earlier fighting still mattered. Keep the broad extension
experimental and test tower exposure separately.

## Did the attacker have artillery?

In [five instrumented games](results/classic_gun_availability.csv),
18 large assaults faced a target with positive remembered tower
strength. Count each departure once, even if the report lists several
guns. Only one took guns along. Eleven had no guns in inventory.
On four, the guns were fighting for another attack. On two, they
were waiting with defenders. No additional guns were in production
at those departure times. The ownership and assignment rows explain
why simply moving guns up the candidate list would rarely help.

In [four of those games](results/classic_gun_bottleneck.csv), a
probe checked the current artillery class about every 30 seconds
between Bronze and Renaissance. Keep snapshots with a known fort,
at least 32 troops, zero local threat strength and no unit of that
class owned or paid for. Older guns may still exist. This is a
survey of prices and availability. It does not require the full
standing-army purchase rule to be active.

| First obstacle in the quote | Observations |
| --- | ---: |
| No finished production site | 72 |
| Fewer than three free population slots | 10 |
| Short of wood | 17 |
| Short of iron | 29 |
| Short of gold | 67 |
| Funds available but protected by policy | 121 |
| Ready | 4 |

All 121 policy observations had a full age reserve. In 89 of the 96
metal shortages, one minute of income could cover the gap before
other spending. Repeated observations of the same shortage are
correlated. This motivated [protecting a single metal](CLASSIC_GUN_BUDGET.md) for the next
purchase review, while keeping citizen and emergency orders first.

## Reproduce

Use [the two Classic schedules](CLASSIC_BOW_LINE.md) on
`7fff29b408`. Read seeds and seats from the tables. Apply
`pushpress` to the control for the seven wins. For the extra 3875
test, start on [bowfirst](../../tools/classic_ai/pilots/campaign/bowfirst.patch)
and try `pushpress` and `bowlead` separately. For each comparison
give the runs directory, output CSV and paired scores to
[push_windows](../../tools/classic_ai/pilots/recovery/push_windows.py).
It verifies the same original unit IDs, position and reported
strength at withdrawal. It follows upgrades. Use
[defense_reach](../../tools/classic_ai/pilots/recovery/defense_reach.py)
for army totals.

For the inventory, add [pushledger](../../tools/classic_ai/pilots/campaign/pushledger.patch)
to the control. For prices add
[gunquote](../../tools/classic_ai/pilots/campaign/gunquote.patch)
on top. Use the departure report's `stop_ms` as the final sample.
Cap the price observers at 9,480 seconds for 3873 and 3881 and
7,830 for 3922 and 3924. 3922 ended earlier. Each observer matched
the control ticks through its finish.

```sh
p=tools/classic_ai/pilots/recovery
python3 "$p/gun_bottleneck.py" departures runs availability.csv pressledger \
    3872/1-nearhull 3873/2-nearhull 3881/2-nearhull 3922/2-hullswap 3924/1-hullswap
python3 "$p/gun_bottleneck.py" quotes runs quotes.csv gunquote \
    3873/2-nearhull 3881/2-nearhull 3922/2-hullswap 3924/1-hullswap
```

## A siege condition on the extension

An [additional test on the later bow line](results/classic_press_guard.csv)
required a live breach unit whenever the column saw an armed
building within its twelve-tile assessment radius. Seven starts
had a withdrawal with enough survivors and strength to be
eligible. Three changed. Four kept the same scores. There were
six wins and one timeout under both rules. The three finishes
shifted by 1.8 minutes later, 1.1 earlier and 11.2 earlier.

Over the [next two minutes](results/classic_press_guard_roster.csv)
the three columns destroyed 19 completed buildings against zero,
killed nine citizens against one and lost six soldiers against
none. No one died to tower fire in that window. Raw exchange for
those units went from +110 to +150. The [whole army](results/classic_press_guard_windows.csv)
killed 48 enemy citizens against 34 in three minutes and gave
up 350 in exchange. Keep the sample separate from the seven
earlier wins.

Apply [archpress](../../tools/classic_ai/pilots/campaign/archpress.patch)
to `4140d84d2d`. Use the same schedules and reports as above.
