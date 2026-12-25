# When to lend infantry to a siege gun

A few melee troops broke an undefended wall about a minute sooner
in a controlled assault. In full games most of the extra deaths to
towers came much later and away from that wall. Keep the faster
breach as a candidate. Test the escort's response to the next
tower before adopting it.

## Isolated attacks

The `chip` policy allows up to six melee soldiers to hit a wall or
gate alongside a single gun. The slot count leaves at least four
escorts. It skips the order with a visible military threat, known
tower coverage plus three tiles, or a fresh hit on the group.
Current attackers keep their assignment and new orders have a
six-second grace period. The gun handles defended approaches.

The [540-second exercises](results/classic_wall_drills.csv) use
three seeds and four approaches against upgraded towers. Nine
have a single Catapult. Three have three guns against two towers.
Each group starts with 14 foot soldiers. The cover case includes
four enemy Horsemen. The range column uses the separate
[upgrade trial](CLASSIC_CATAPULT_RANGE.md) without wall helpers.

| Across 12 starts per policy | Control | Help at wall | Buy range |
|---|---:|---:|---:|
| Towers destroyed | 15 | 15 | 15 |
| Games with a breach | 3 | 10 | 4 |
| Foot soldiers reaching the far side of the opening in depth | 41 | 102 | 42 |
| Rear settlements destroyed | 3 | 3 | 3 |
| Dead foot soldiers / guns | 6 / 1 | 6 / 1 | 5 / 1 |

Extend the nine one-gun cases to [810 seconds](results/classic_wall_extensions.csv).
The shorter logs matched byte for byte through the original
cutoffs and 17,118 recorded ticks matched across 27 extensions.
Each policy broke the wall and destroyed the settlement eight
times. In those eight matched successes, helpers advanced the
first breach by a median 67.408 seconds and settlement destruction
by 70.448 seconds. Every success was faster. The minimum gain
at the settlement was 9.658 seconds. The range purchase advanced
the settlement kill by a median 4.744 seconds.

## The first wall in a full game

Select one control game per eligible map with one gun and at least
eight escorts at a wall or gate. Use the [nine selected cases](results/classic_wall_help.csv)
for exact seats and draw counts. Six changed. Start the window
at the first accepted help order in each changed pair. Follow the
same wall, gun and individual helpers in both histories.

For the [crew table](results/classic_wall_crew.csv) I replayed
each of the six changed games with just the helper IDs added to
the existing order trace. All 63,264 recorded ticks matched.
All 458,748 events matched after removing those lists. The audit
checks the list size, first ID, uniqueness and exclusion of the gun.
The same 34 soldiers can now be followed even on the control side
where they never received the order.

| First 360 seconds | Control | Help at wall |
|---|---:|---:|
| Helpers hitting the chosen wall | 0 | 26 |
| Helper damage | 0 | 9,198 |
| Named gun damage to that wall | 30,634 | 46,779 |
| All damage to that wall | 31,572 | 56,471 |
| Target walls lost / passages announced | 1 / 1 | 2 / 2 |
| Named guns lost | 2 | 2 |
| Helpers killed by anyone / by towers | 14 / 2 | 17 / 0 |
| All deaths to guard towers | 19 | 20 |

The gun itself accounts for most of the increase. Two walls fell
only with help and one only without. These are six encounters.
They do not establish a reliable increase in the chance of a breach.

## Why did total tower deaths rise?

From first order to cutoff the original crews lost 24 versus 23
members, four versus three to towers. Across the entire force,
tower deaths over the same interval rose from 114 to 174.
Deaths within 12 tiles of the selected wall stayed at 28. The
extra 60 were farther away. With helpers, just four tower deaths
were within 90 seconds after destruction of the chosen wall.
That window can start later than six minutes and includes deaths
anywhere on the map. The original group need not be present.

| Map | Most costly tower in the trial | Control deaths credited to it | Trial deaths credited to it |
|---|---:|---:|---:|
| 1843 | 33562159 | 9 | 21 |
| 1844 | 33555846 | 12 | 31 |

In 1843 the battery ordered fire on a different tower, 33562157.
In 1844 the group attacked 33555846, but the tower kept killing
until shortly before it fell at 8,105 seconds. The two IDs account
for 31 additional deaths. The comparison can locate losses.
It cannot attribute a late death to an order issued minutes earlier.

Across all nine games, tower deaths rose from 526 to 586, gun
losses from 12 to 15 and completed towers destroyed from 13 to 15.
Our army at the common cutoff gained 50 units in total. Military
exchange fell by 5,670 and the delivery lead fell by 6,801.
Median change per game was zero on both economic measures.
The extra deaths warrant investigating how the next approach
is defended, especially for groups split from their gun.

## Reproduce

Use the same profile-guided executable, [historical scripts and seat setup](CLASSIC_CATAPULT_RANGE.md#reproduce-the-full-games).
Copy the historical group and siege scripts into a private testing
tree. Apply `escort_trials/chip.patch` to that tree with
`patch -p1 -F0` from its `data/ai` directory. For the observer
add `escort_trials/namedCrew.patch` to a copy of `chip`. For the
independent range test apply `escort_trials/catSight.patch` to a
fresh copy. All patch names are relative to `$p`.

The drill command for the short controls is

```bash
python3 -IB "$p/breach_probe.py" "$out/control" --exe "$exe" --data "$data" \
  --siege --seeds 1811 1812 1815 --cases range_one range_axis range_two range_cover \
  --seconds 540 --jobs 1
```

Give the other policies separate output directories and append
`--siege-script FILE --reference "$out/control"`. For the extension,
drop `range_two`, use 810 seconds, new directories, the longer
control as reference and `--earlier SHORT_DIRECTORY` for the
corresponding short run. Combine the resulting `lanes.csv` files
with an `arm` column set to `control`, `catSight` or `chip`.

For the full games, use the nine `livegun` cases and the same
`copper_counterfire.py` command as the range pilot with `--trial chip`.
Replay the six changed cases with `namedCrew`, then run

```bash
python3 -IB "$p/copper_assist.py" "$bank1" "$bank2" "$out/games.csv" \
  "$out/crew.csv" --observer namedCrew
```

`breach` records wall destruction by the shared cutoff. `follow`
requires the original group to announce a passage. `wall_lost` and
`passage` use only the first six minutes. `first_losses` counts
early deaths among all named helpers. `crew_early` restricts
those to tower deaths. `after_90` counts tower deaths anywhere
in the first 90 seconds starting at the breach.
