# What did Classic know when the tower fired?

Avoiding the first shot matters. In 71 of 288 deaths credited to
guard towers, the first hit from the fatal tower in the study
window killed the unit. Another 56 soldiers survived that shot
but the game withheld the attacker's ID. Improving the response
to an identified tower reaches only part of this problem.

## Follow the shot through the game

Start at the first wall order in the [six paired assaults](CLASSIC_WALL_HELP.md).
Track the same time in the unassisted controls. Each of these
12 games runs from Prehistoric to the original 150-minute cutoff.
Study the trial seat in each. For each death to an enemy guard
tower, use the tower credited with the final hit and look back at
the same unit and tower. Damage from other sources can make the
first hit from that tower lethal.

| What the first notice said | First hit killed the unit | Unit survived that hit | Total |
|---|---:|---:|---:|
| Tower identified | 48 | 156 | 204 |
| Attacker ID unavailable | 23 | 56 | 79 |
| Another source on the notice | 0 | 1 | 1 |
| No exact notice match | 0 | 4 | 4 |
| All | 71 | 217 | 288 |

The [contacts](results/classic_tower_contacts.csv) join combat to
the affected player's damage notices by victim ID and exact hit
time. A notice can combine multiple hits. Keep ambiguous cases
separate. Withheld IDs mean the player did not see the attacker
at impact. The engine makes that decision in
[units_events.rs](../../crates/ee_sim/src/ai/units_events.rs)
and only supplies a nonzero ID to Lua in
[units_bind.rs](../../crates/ee_sim/src/ai/units_bind.rs).
All timestamp and source matching used the logs after the game.
The player never receives the opponent's combat log.

### A Phalanx at the Bronze wall

On 1844 seat one, tower 33555846 at (38,59) shot Phalanx 16777933.
The first 75 damage at 6,119,294 ms reached Classic 228 ms later
with no source ID. The unit had 77 HP. The second 75 damage at
6,123,398 ms produced a visible tower at 6,123,626 ms. The unit
had 2 HP and died 3.249 seconds later. Its own group had no gun.
The nearest available Catapult was 27 tiles from that tower and
had a wall as its target. Two tests follow from this case.

* When the player has a record of a nearby hostile tower, check if
  its remembered position can explain a hidden hit. Use that to
  move exposed infantry clear. Measure how often the inference is
  wrong against the later combat audit.
* When the player actually sees the tower and has supporting siege,
  hold vulnerable troops outside its range before they lose HP.

## Did the group miss its turn?

The [replay checks](results/classic_tower_observers.csv) compare
three observations for each game. The battery probe adds
`fort.exposure` after the group evaluates its siege orders.
The scheduling probe adds `fort.rotation` to that same replay,
including groups beyond the limit for a step. A separate
`fort.notice` probe on the original scripts records the damage
event the player received. Require every tick and every event to
match after removing only the extra records for that comparison.
This includes the other player's orders. Each set of 12 checks
matched 126,528 recorded ticks. The battery and damage probes
each matched 927,656 original events. The rotation probe matched
929,621 events including the battery trace.

Across the entire games, four of 2,091 hit notices associated
with groups missed the turn limit. Both pairs of misses came from
map 1854 before the first wall order. There were zero misses
among 1,241 group notices in the study windows. This does not
support changing the eight-group budget.

Of the 288 deaths, 165 had a prior observation from the group
controller on that unit and tower. Of the other 123, 71 were
killed on the first shot and 52 had taken more than one hit.
In 31 of those 52 cases the army had already received a notice
identifying that tower while its victim was still alive. Five
were retreating. For 26 we saw no matching notice attached to
a current group. The log cannot tell us that every one was
available for a new command.

| Support at first group observation | Fatal contacts |
|---|---:|
| Gun in the same group within 15 tiles of tower | 14 |
| Only another group's gun within 15 | 6 |
| Nearest eligible weapon farther away | 72 |
| No eligible weapon | 73 |

Here an eligible weapon belongs to this player, is outside a
transport or building, is free of prior tactical commitments,
can damage the tower and outranges it by more than half a tile.
Distance is straight line. The observation does not prove the
gun has a safe route. Group tasks on these 165 first observations
were attack 55, raid 50, defend 34 and push 26.

## A raid can be over while its members are still in enemy territory

On the assisted side of 1843, tower 33562159 killed 21. Eighteen
units in this tower's engagement had a first group observation,
including ten of the deaths. All 18 were already assigned to
defense after a raid ran out of targets. They first appeared in
the tower response between 16.416 and 164.160 seconds after
release. A home defense assignment is weak evidence that the
unit actually got home.

Check the [post-release histories](results/classic_released_raids.csv)
on all 128 [purchase controls](CLASSIC_SIEGE_RELEASE.md). These
1,125 completed raids have logged rosters. `nowhere` means the raid
reached its destination and the target search supplied no new one.
Ordinary release stops the survivors and returns control to the
engine. Another group can take them. Follow the original roster
with logged ID replacements, including upgrades, for a full minute
after release. Exclude deaths after a subsequent raid draft in
the last column.

| Reason | All releases | With a full minute | Soldiers lost in that minute | To towers | To towers before a new raid |
|---|---:|---:|---:|---:|---:|
| No target | 102 | 99 | 200 | 162 | 162 |
| Timer | 46 | 45 | 77 | 65 | 65 |
| Fled | 962 | 955 | 517 | 73 | 64 |
| Too few survivors | 15 | 14 | 64 | 13 | 13 |

`back` is the group's reported size at release. `available` is
the launch roster adjusted for substitutions and recorded deaths.
The two differ on 48 releases. Restricting to full-minute cases
where they agree leaves 162 tower deaths on 98 no-target releases
and 57 on 44 timeouts. The release conditions select different
battles. Use the same parties in paired games to test the effect
of ordering a return.

## Reproduce

Follow the [wall exercise setup](CLASSIC_WALL_HELP.md#reproduce).
Use the full-game `livegun` and `chip` arms at each coordinate
in the crew table. From private copies apply the following patches
under `$p/escort_trials` with `patch -p1 -F0` from `data/ai`.

| Probe | From `livegun` | From `chip` | Added patch |
|---|---|---|---|
| Group observations | `traceGuard` | `traceChip` | `traceHits.patch` |
| Scheduler | `originalTurn` | `chipTurn` | `traceTurns.patch` **on top of group observations** |
| Damage events | `hotBase` | `hotChip` | `noticeFire.patch` on original arm |

Only the trial seat uses the private scripts. For the schedule
probe use the existing private `lib/groups.lua` mechanism.
With `bank1` and `bank2` the seat directories, run

```bash
python3 -IB "$p/copper_tower_hits.py" "$bank1" "$bank2" \
  docs/Ai/results/classic_wall_crew.csv "$out/contacts.csv" \
  --rotations --notices --checks "$out/checks.csv"
python3 -IB "$p/copper_raid_return.py" "$bank1" "$bank2" \
  docs/Ai/results/classic_battery_games.csv "$out/releases.csv" --survey livegun
```

The contact table has one row per observed tower and victim,
including fatal hits with no prior observation. A victim can
meet more than one tower. Filter by `fatal` for loss counts.
`ms` is the first battery observation, `first_shot` the first
corresponding combat hit, `first_notice` the damage callback,
and `identified` the first matched callback naming the tower
with the victim still alive. `order` describes whether the
battery took over. Ordinary combat decisions can follow it.
