# Spending the next age reserve under attack

Keep the [Copper response](CLASSIC_COPPER_ALARMS.md) and the ordinary
standing army. Extending the emergency override through Industrial
bought time in some losing positions. It also emptied the treasury
in fights that a few extra soldiers could not reverse.

## What changes

When an enemy is attacking home and stronger than the army,
[the trial](../../tools/classic_ai/pilots/campaign/latealarm.patch)
allows the Copper relief order in later ages through Industrial.
The rule applies to the jobs economy with at least twelve workers,
a full reserve for the next age and fewer than 24 troops including
paid land recruits. It first tries an existing request whose cost
can be replaced by the time the limiting resource is ready. Then
it considers a substitute. Below six, an existing request can draw
on the scarce resource. Each intervention uses one idle producer
and protects enough food for two citizens.

On 3886, at minute 140, the army had 14 soldiers instead of five.
Ten minutes later both gold and iron were unstaffed and the army
was gone. On 3885 a loss became a time limit. The last regular
samples showed zero land workers and one soldier in **both**
versions. The enemy finished with 204 and 206 workers respectively.

## Did the defense hold?

[Main comparisons](results/classic_late_alarms.csv) have separate
fields for each player's last regular sample. The `finish_` and
`enemy_finish_` values can come after the paired cutoff. Keep all
economic and casualty comparisons at the earlier shared sample.

| Change per start | First 16 | Both seats on eight further maps | All 32 |
| --- | ---: | ---: | ---: |
| Civilian combat deaths | −3.6 | +2.9 | −0.3 |
| Workers | +2.1 | +1.7 | +1.9 |
| Army | −0.2 | −1.6 | −0.9 |
| Military exchange | −43 | −111 | −77 |
| Exchange adjusted for income less stored wood | +70 | −633 | −281 |
| Lead excluding stored wood | +1,641 | −1,262 | +189 |
| Lead excluding wood | +1,193 | −629 | +282 |

All pooled medians were zero. Seventeen games had no change.
Excluding the largest gain in lead without wood leaves an average
of −243. The only change of result was on 3885. Eleven wins,
twelve losses and nine time limits became eleven of each decisive
result and ten limits.

[Ten minutes after the first difference](results/classic_late_alarm_windows.csv)
in the eight affected games on the first panel, military exchange
had improved by 1,900, with 17 more civilian deaths. In the seven
affected fresh seats it fell by 4,110 and civilian deaths rose by
two. Both effects include the rest of the battlefield.

Of the 15 affected starts, nine never reached another age in
either version. The first sample in the next age came four minutes
later on 3884, one minute later on 3926 seat one and 10½ minutes
later on 3927 seat one. On 3927 seat two only the control made
it. The change accelerated 3920 seat one by 15 minutes and 3925
seat two by four minutes. The latter lost 157 more civilians.

Raising the last resort to twelve soldiers when pressure exceeds
twice army strength and the next age is at least two minutes away
did little. In [four replays](results/classic_late_alarm_spending.csv)
the mean change in raw exchange against the original went from
+128 to −469. The [first ten minutes](results/classic_late_alarm_spending_windows.csv)
cost one more civilian and 110 more in exchange than the six-soldier
version.

## Reproduce

Use both [town pressure schedules](CLASSIC_RELIEF_POSTS.md) with
the same opponents and the control at `7fff29b408`. Apply
`latealarm` as the trial (`alarmswap` on the second panel).
Apply [alarmbridge](../../tools/classic_ai/pilots/campaign/alarmbridge.patch)
on top for the four replays on 3877, 3883, 3885 and 3886.
The [distance report](../../tools/classic_ai/pilots/recovery/defense_reach.py)
sets the time windows. Compare the first subsequent 30-second
economy sample above `sampled_epoch` in the same seat.
