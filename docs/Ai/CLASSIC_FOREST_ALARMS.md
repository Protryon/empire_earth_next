# Can a few cutters escape a raid?

On 3073, during a home alarm, 70 citizens were cutting wood against
a target of 15, with 4,103 wood in stock. Losing one of them costs
food and training time even if the extra wood has little value.
Test a local withdrawal before changing everyone's work assignments.

## What happened to the same workers?

In [12 paired games](results/classic_forest_alarm.csv), 11 saw a
withdrawal. At the first one on each map, follow the exact worker IDs
in both games for five minutes. The orders moved at most four cutters
within four tiles of the person under attack. Workers outside the
cluster kept their jobs. The [observer](../../tools/classic_ai/pilots/recovery/cutter_cover.py)
checks the command receipt and identical simulation ticks up to the
intervention. It checks the entire run if the order never fired.

| First 40 workers, totals | Usual response | Move to town |
| --- | ---: | ---: |
| Died in the next five minutes | 9 | 2 |
| Wood delivered | 952 | 675 |
| Other resources delivered | 19 | 162 |

Five groups saw fewer deaths. On the other six maps everyone in the
group survived either way. The crews on 3065, 3073 and 3569 escaped
without a death, where the first deaths had come within 14–19
seconds. On 3567 the first worker died after 627 ms either way,
but two more survived. The clock in `first_death_ms` and
`last_first_gather_ms` starts at the move.

## How often did it fire?

The first moves looked useful. The rule also allowed a move every
twelve seconds. Across the common windows there were 101 such orders
affecting 312 worker trips and 261 distinct workers. One map alone
had 92 trips for 65 people. This changes staffing, idle time and
all the decisions that follow. The first group comparison cannot
tell us the effect of every later move.

| Three-hour change, 12 pairs | Mean | Median |
| --- | ---: | ---: |
| Net lead less stored wood | −6,114 | −9,702 |
| Net lead without any wood | −4,406 | −8,786 |
| Raw military exchange | −2,510 | −850 |
| Income-adjusted exchange less stored wood | −2,873 | −955 |
| Citizen deaths in land combat | +6.3 | 0 |
| Workers alive | −10.2 | −5 |
| Army alive | −18 | −9 |

Both policies lost two games. A win on 3571 became unfinished,
leaving ten timeouts. Removing every unit of wood from income
still leaves a deficit. Keep the effect on the first crew separate
from the later cost.

[Only moving the worker hit](results/classic_forest_damage.csv)
produced 16 single-person moves across three games. Of the three
people selected first, two died within five minutes with either
policy. On 3569 one survived 213 seconds instead of 14. On 3566
the first death took less than two seconds either way. Waiting
for the hit can give the army extra time, but offers little margin.

## Replay

* Use `8630744d23` or the equivalent `renewline` trial from
  [replacement timing](CLASSIC_REPLACEMENT_WAIT.md). The opponent
  is `a45d2e32fc`. Set the tested player to seat one on even seeds,
  seat two on odd seeds. Start in Prehistoric and play 10,800
  seconds with the same settings as the replacement tests.
* Apply [limbercrew](../../tools/classic_ai/pilots/campaign/limbercrew.patch)
  to the tested player. Use High on 3085, 3564, 3567, 3568, 3571
  and 3575. Use Low on 3065, 3073, 3565, 3566, 3569 and 3573.
  Require Bronze or later, a land start, a home alarm with at least
  five visible attackers outnumbering local defenders, at least
  eight surplus cutters and at least 1,000 wood. Use the regular
  homeward movement checks.
* Separately apply [cutshot](../../tools/classic_ai/pilots/campaign/cutshot.patch)
  on Low 3073, 3569 and 3566. Require a damaging hit on that cutter
  within twelve seconds of the alarm.
* Use the paired scores from `tools/classic_ai/dispatch_panel.py` for
  the same settings on both sides of each pair.

```sh
python3 -IB tools/classic_ai/pilots/recovery/cutter_cover.py "$runs" output.csv "$scores"
```

## Limit the response to the attacked patch

Apply [cutpatch](../../tools/classic_ai/pilots/campaign/cutpatch.patch)
alone at `8630744d23` with the same opponent and scoring. The
victim must be actively cutting. Use a two-tile radius and wait a
minute before moving another group.

The [four selected Low starts](results/classic_forest_local.csv)
had 4, 9, 9 and 0 individual moves on 3569, 3065, 3073 and 3566.
At the first alarm that qualified, five-minute losses for the
same workers went from one to zero, zero to zero and one to one.
3566 had no order. This protects one more worker locally. Across
the entire games, civilian losses rose 7.2 on average. The change
in net lead after excluding stored wood averaged −1,922 with a
median of −504. Excluding all wood gave −2,312 and −1,566.
The short cooldown and the longer one both remain experiments.
