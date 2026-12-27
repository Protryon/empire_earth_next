# Classic army composition

## A full army can lack a way through a tower

On [32 Continental starts](results/classic_artillery_maps.csv) the
ordinary Classic policy made [41 large pushes](results/classic_artillery_departures.csv).
Restricting these to Bronze through Industrial and a positive
estimate of enemy tower strength leaves 32 departures with 1,410
troops. **Only two columns brought ranged artillery**, four guns
in total. These are the explicit `army.push sent` orders. Other
attack groups, small raids and home defense have their own orders.

A [second recording](results/classic_artillery_locations.csv)
on the eleven relevant maps put a location and job against
each gun at departure. Every recorded simulation tick matched
the original. Group rows by seed and departure time before counting.
Of the 30 columns that left without artillery,

* 16 had no gun in the army or in production.
* One had one or more in production and none in the field.
* 13 had at least one elsewhere in the army. In one of those
  cases the factory was also producing another.

The standing order stopped once the army plus paid land training
reached its total allowance. Its calculation for how much infantry,
cavalry and artillery that income could replace never ran in this
case. Other jobs could still order siege.

## Keep a pair available

Classic now checks for missing ranged guns even at that limit.
This applies to Bronze through Industrial on normal land starts
using job-based hiring. It needs 32 fielded troops, at least
12 workers, three open population slots, no immediate threat
strength and a remembered enemy guard tower, wall or gate.
The same memory check serves the attack planner for a specific enemy.

Keep at most **two** through this extra rule. The ordinary income
calculation can reduce that to one or zero. Count older guns, the
active trainee and all paid orders. No rams count toward this pair.
Check that the next cost fits the age reserve and leaves food for
two citizens. Pay for one gun at an idle producer, after worker
and defense requests. An accepted order fills one matching
outstanding request when present. No full-army exception for
routine infantry or cavalry. The battle plan can still order a larger battery.

## What changed in game

The [paired scores](results/classic_artillery_panel.csv) compare
`freshbase` at `4c400bc082` with `fullbattery` in one seat. The
eight selected starts (through seed 3687) are the pilot. Seeds
3688–3703 were held out for confirmation. All games start in
Prehistoric with a 180-minute limit, even seeds in seat one and
odd seeds in seat two. The new panel has eight high and eight low
resource starts. High starts use seeds with remainder 0 or 3 when divided
by four. The eight pilot settings are in the survey above.

Use each pair's common observation time for scores and the actual
ending for results. Lead means own deposits less enemy deposits,
plus the price of enemy military losses less our military losses.
The strict column strips out every wood deposit. The stored-wood
check discounts growth in unspent wood up to the amount delivered.
Raw exchange remains the tactical measure. Relative exchange
adjusts for both sides' production after the stored-wood deduction.

| Change per game | Pilot mean / median | Fresh mean / median |
| --- | --- | --- |
| Lead excluding all wood | +5,270 / +6,250 | +2,430 / 0 |
| Lead excluding stored wood | +5,587 / +6,989 | +2,879 / 0 |
| Raw military exchange | +389 / 0 | +979 / 0 |
| Relative exchange | +1,281 / +395 | +1,203 / 0 |
| Land civilian combat deaths | −0.6 / 0 | −1.9 / 0 |

Pilot wins rose from two to four with no losses. The worst
result on lead was −22,263 on 3675. In confirmation, four wins,
three losses and nine timeouts became **five wins, three losses
and eight timeouts**. Nine games were unchanged throughout.
All seven changed maps gained outside wood, mean +5,555 and median
+5,366. Removing the single best result still gives +1,790 across
the remaining fifteen. 3695 converted a timeout to a win at
minute 177. This small panel supports the narrow change. It does
not establish a win rate for the whole map pool.

### Did the guns fight?

[Windows from the first supplemental payment](results/classic_artillery_windows.csv)
match the accepted tech, producer, time and post-order stock.
The seven affected confirmation games had 42 → 45 total new gun
orders after the decision, including twelve supplemental purchases.
Several replaced purchases that would have happened later.

| From payment to the common end, summed over the same seven pairs | Before | Pair rule |
| --- | --- | --- |
| Attack columns with artillery | 11 | 13 |
| Distinct guns on those rosters, summed per game | 22 | 28 |
| Identified gun hits against known fortifications | 171 | 249 |
| Completed enemy towers destroyed by this player | 33 | 41 |
| Completed defenses with an identified gun landing the final blow | 13 | 25 |
| Land civilian combat deaths | 109 | 78 |

Only identify a gun from a typed departure or an observed siege
volley before the hit. The last-hit count can miss an unobserved
gun. It includes any confirmed gun on the team. There is no
permanent link between a factory payment and the resulting unit ID.
Completed defenses include walls and gates. The very first ten
minutes gave more hits (7 → 31) but poorer aggregate raw exchange
(+7,570 → +3,825) on the same seven maps. Keep both clocks.

On pilot 3671 the first two catapults were bought around minutes
65 and 66. Both departed with group 25 at minute 75. The group
targeted one tower and then another. Both fell by minute 82.
The player won in 111 minutes. The original timed out.

## Other ways to supply the attack

[Attachment tests](results/classic_artillery_attachment.csv)
reuse the corresponding baseline. Allowing the wall purchase
to react to a tower changed just one of four games. That game's
lead excluding wood fell 4,503. Adding available guns from nearby
waiting groups to an already approved assault gave +90, −47,354
and −51,769 on three selected maps.

On 3600 the escort lost sight of the first tower. One second later
the original attack move replaced the gun's firing approach. The
column came back intact without hitting it. Letting the existing
approach finish for up to 18 seconds, without acquiring a hidden
target, let both guns engage. The tower fell 50 seconds after first
contact. Lead improved 36,732 against attachment alone but remained
10,622 below ordinary play. On 3656 the guns never acquired a
volley. Keep those experiments separate from the purchase change.

## Replacement priorities under test

These [pilots](results/classic_artillery_alternatives.csv) each
start from the two-gun policy. Their maps overlap. They are
diagnostics and should not be pooled as independent games.

* `escortsix` scaled to two through six guns by the current
  infantry escort. On eight starts, the change outside wood had
  mean −360, median +802, with four wins in both branches.
  3668 won 33 minutes earlier and 3671 won 47 minutes later.
  Land civilian combat deaths rose 4.6 per game.
* `lineorder` diverted one routine favorite-unit order every
  30 seconds when affordable and needed. It gave one win versus
  two, mean −9,315 and median −9,316 outside wood over four
  starts. It could divert orders even with a very large army.
* `roles` prioritized the least complete affordable role when
  replacing a depleted force. It counted paid training and
  earlier generations, preserved a small infantry screen and
  left the emergency order alone. In the first four, only two
  changed. Four further starts had frequent replacements. Over
  eight the mean was +7,157 and median +4,630 outside wood,
  unchanged wins, raw exchange +1,014 and civilian deaths −4.5.
  3689 contributed +45,320. Removing it leaves +1,705 per game.
  Verify against the new policy in both seats on fresh starts.

## Reproduction

Use the split PGO simulator and the campaign's deposit and spending
traces, with no handicap. Use the same executable on both sides.
The [patches](../../tools/classic_ai/pilots/campaign/) are archived
against the sources below. Apply in sequence to the tested seat
only. Keep the common opponent at the original version for these
pilots.

| Source | Patches applied singly |
| --- | --- |
| `4c400bc082` | `pushledger`, `pushbattery`, `towerbattery`, `foggun`, `fullbattery` |
| `pushbattery` | `pushscope`, `joinfog` |
| `fullbattery` | `roles`, `escortsix`, `lineorder` |

Use [dispatch_panel.py](../../tools/classic_ai/dispatch_panel.py) for paired
scores. For [push_inventory.py](../../tools/classic_ai/pilots/recovery/push_inventory.py)
pass the runs root, the survey filtered to rows with an observer,
`pushledger` and a new output file. For
[artillery_windows.py](../../tools/classic_ai/pilots/recovery/artillery_windows.py)
pass the same root, an output file and the paired artillery scores.
When there is no intervention, the full tick streams must
match. When there is a purchase, both recordings must match up to it. A blank window has no intervention or
insufficient shared observation time.
