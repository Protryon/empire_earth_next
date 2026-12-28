# Raids called back to defend home

In 41 [Classic duels](CLASSIC_DARK_BALANCE.md), 35 seats
launched [550 recorded raids](results/classic_raid_recalls.csv).
From Bronze onward 82 of 482 parties registered no hit in
either direction. **Dispatch called 66 of those 82 back home.**
Only four ended with a stalled order.

The final state of the group hides this distinction. Of 103
parties recalled home, 79 were eventually marked as having
fled, 22 defended and two disappeared. The
[reader](../../tools/classic_ai/pilots/recovery/raid_recalls.py)
pairs the roster with the actual release of its assignment.
Here a recall means a release with reason `home`. A group
can fight on its way back. Three-minute civilian loss counts
for overlapping launches can include the same death.

## When is a second attack likely?

Look at the 202 Bronze and later launches in the first
minute after the town's alarm cleared.

| Duration of preceding alarm | Launched | Called home | No hits either way | No hits and called home |
| --- | ---: | ---: | ---: | ---: |
| Under a minute | 127 | 24 | 18 | 16 |
| At least a minute | 75 | 37 | 24 | 22 |

Of 71 launches that sent fewer than 20 and left fewer than
six in the pool, 23 were called back. Fourteen of the 15
that saw no fighting were recalled. Check whether keeping
reserves ready helps. All variants apply from Bronze in
regular games and leave town assaults unchanged. The
planner uses the musterable soldiers available before the
order. The log records everyone still in the pool afterwards.

## Give small parties time to regroup

On [six saved starts](results/classic_raid_recalls_short.csv),
hold a party if it would send fewer than 20 and leave fewer
than six available. The number in each policy is the wait in
seconds after the last alarm. For `quietguard`, keep six back
for a minute and require at least 14 to go. Time runs from
the control's first qualifying launch, including any delay
in the tested policy. Count each control once.

| Ten minutes | Raids / recalled | Own / enemy civilians killed | Buildings lost | Soldiers left | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: |
| Control | 12 / 7 | 104 / 40 | 48 | 352 | −5,845 |
| `quiet15` | 9 / 3 | 91 / 20 | 40 | 349 | +490 |
| `quiet30` | 10 / 3 | 82 / 21 | 42 | 321 | −595 |
| `quiet60` | 9 / 3 | 72 / 32 | 34 | 316 | −3,685 |
| `quietguard` | 9 / 2 | 88 / 28 | 39 | 340 | −2,710 |

In [nine other Prehistoric starts](results/classic_raid_recalls_wait.csv),
`quiet60` cut [Bronze and later launches](results/classic_raid_recalls_wait_parties.csv)
from 147 to 124 and recalls from 33 to 25. In the first
[five minutes](results/classic_raid_recalls_wait_windows.csv)
after the order changed, own civilian deaths fell from 34 to
15 while enemy losses went from five to 32. Raw exchange rose
from −315 to +1,950. At ten minutes it was −7,750 versus
−680. At twenty minutes the towns had lost 149 civilians
versus 147.

At each pair's last common census, the army was down 11.9
on average and 14 at the median. Workers were down 23.8
and 24. Exchange fell by 8,866 on average and 4,665 at the
median. Adjusting for relative production and saved wood
gave −11,873 and −8,479. The lead excluding wood fell by
19,849 and 4,850. Both versions won twice. Losses rose
from one to three. The early advantage was real and brief.

## Keep a guard after a sustained attack

Only intervene after an alarm lasting at least one minute.
Protect a reserve when the party would send fewer than 30
and leave fewer than six. `stillnear` adds a requirement for
positive visible threat during the minute. `stillguard`
lets a smaller party go with the same six held back and
14-person departure floor as above.

| [Six new saves](results/classic_raid_recalls_long.csv), ten minutes | Raids / recalled | Own / enemy civilians killed | Buildings lost | Soldiers left | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: |
| Control | 16 / 5 | 86 / 38 | 32 | 245 | −1,010 |
| `still30` | 17 / 4 | 87 / 56 | 33 | 198 | −8,100 |
| `still60` | 15 / 5 | 71 / 28 | 28 | 234 | −2,600 |
| `stillnear` | 16 / 3 | 84 / 36 | 31 | 241 | −1,810 |
| `stillguard` | 16 / 5 | 46 / 37 | 26 | 232 | −6,675 |

In [nine full games](results/classic_raid_recalls_guard.csv),
`stillguard` reduced [launches](results/classic_raid_recalls_guard_parties.csv)
from 134 to 117 and recalls from 33 to 31. At
[ten minutes](results/classic_raid_recalls_guard_windows.csv)
the towns had lost 77 civilians versus 95 and killed 28 versus
22. Exchange fell from −9,730 to −13,295. Eight pairs reached
twenty minutes. On those exchange rose from −28,100 to
−19,890 but enemy civilian losses fell from 59 to 43.

At the common census seven of nine saved civilians. The median
town saved 22, while the average town lost 0.6 more. In 3882
alone the guard version lost 206 more. The median change in raw
exchange was +935 and the mean was −2,721. After accounting
for income and stored wood the changes were −76 and −5,527.
The lead excluding wood changed by +194 at the median and
−12,318 on average. Two losses became timeouts and two
timeouts became losses.

A fixed wait can protect the town through the next few volleys
and still leave it weaker at the next attack. Keep the existing
launch rule for now. Test the next wave against the size of
the enemy force still able to return and the replacements
actually on the way. The two panels use different seats, with
some overlap. Compare each candidate to its own control.

## Reproduce

Use `mintfull` at `5fa4b0bfbd` with the same frozen opponents
as [the gold budget study](CLASSIC_DARK_BALANCE.md). Each
[patch](../../tools/classic_ai/pilots/campaign) applies directly to
the control. Give both players their recorded civilization bonuses.
For complete games run `raid_recalls.py OUTPUT GAME...`. Folders
end in `SEED/SEAT-POLICY`. Seats without a launch have no rows.

For the short comparisons verify each saved continuation first.
Use the `save_ms` and `start_ms` fields in the respective tables.
Run with the same opponent and change only `dispatch.lua` and
`strategy.lua` in the tested seat. For example, for 3877 call

```sh
p=tools/classic_ai/pilots/recovery
python3 -IB "$p/raid_recalls.py" "$out/3877.csv" "$trial"/3877/2-quiet* \
  --at-ms 11097161 --seconds 180 600
```

For full starts use [dispatch_panel.py](../../tools/classic_ai/dispatch_panel.py)
for the shared census, then [defense_reach.py](../../tools/classic_ai/pilots/recovery/defense_reach.py)
for the first order change. A row with a missing twenty-minute
window means the game ended before that observation.
