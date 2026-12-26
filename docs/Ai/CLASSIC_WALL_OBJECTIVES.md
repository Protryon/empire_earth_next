# Is a wall a good destination for siege?

**Keep the current orders.** A wall can be worth breaking when that
opens the way into town. Picking a different destination often changed
which part of town the army reached, including several places where
the guns never threatened a tower or a group of workers.

The [escort trials](CLASSIC_RAID_REINFORCEMENTS.md) found a raid that
stopped killing workers when we sent it to help two Catapults. The
Catapults spent most of their damage on a wall. Could we take both
the raid and the guns past that wall?

## The same 22 soldiers on map 2774

At 5,130,458 ms the raid was ready. We crossed two decisions. Eleven
raiders could leave independently or [join the guns](../../tools/classic_ai/pilots/recovery/early_escort.patch).
The [destination change](../../tools/classic_ai/pilots/recovery/town_goal.patch)
let land armies pass over known wall and gate tiles when picking a
territory target if another land building was known. The walls still
contributed to local strength, could physically bar the way and could
be attacked in the field.

We followed the [same 22 people and guns](results/classic_wall_party.csv)
for 30 game minutes from the raid decision, including the raiders who
left separately. Each row sums four repeats with 0, 1, 5 and 10 extra
random draws at the same decision.

| Orders | Gun damage to known barriers | Barriers destroyed | Towers | Farms | Other buildings | Workers killed | Own dead | Guns lost | Military trade |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Separate, usual target | 83,512 | 14 | 4 | 26 | 6 | 175 | 52 | 8 | +1,630 |
| Separate, skip walls | 0 | 0 | 0 | 3 | 5 | 163 | 53 | 8 | −270 |
| Together, usual target | 214,276 | 12 | 3 | 15 | 7 | 101 | 88 | 8 | −65 |
| Together, skip walls | 40,704 | 12 | 7 | 54 | 22 | 147 | 70 | 6 | −2,045 |

With the larger escort the change helped the guns get through. Some
of the apparent jump from 50 to 95 buildings destroyed against normal
play came from farms. Leaving the two groups separate still killed
more workers, preserved more troops and traded better.

## Did it travel?

* [First contacts](results/classic_wall_contacts.csv) on the original
  16 Low maps changed the orders on ten. In the following 30 minutes
  all 129 members of those columns died either way. The change cut
  confirmed gun damage to barriers from 40,648 to 17,940. Buildings
  destroyed fell from 47 to 18. Barriers accounted for 16 → 1,
  towers 6 → 4, farms 18 → 5 and other buildings 7 → 8. Worker kills
  barely moved, 51 → 53.
* [Repeat the departure](results/classic_wall_draws.csv) on three more
  maps with guns, 2764, 2765 and 2773. With four draws per map, the
  same 212 troops lost 19 of 20 guns before and all 20 after. Wall
  damage fell from 62,233 to 18,164, barrier kills 19 → 0, towers
  12 → 9, farms 5 → 16 and other buildings 5 → 12. Worker kills fell
  71 → 34, mostly on 2773. Whole-game military trade gained 529 on
  average but lost 247 at the median. The deposit lead rose by 3,023
  on average and 3,646 at the median. These are three openings with
  repeated draws, including the original draw.
* Two further tests without guns on 2766 and the High start from
  game five lost all 64 and all 48 soldiers respectively either way.
  Across all eight pairs the new orders killed one extra worker.

### Whole games

The [unperturbed starts](results/classic_wall_starts.csv) include
unchanged orders. The later scripts add the granary tower change.
Each comparison uses the same scripts on both sides except for the
candidate. Longer games reuse maps and add exposure, so keep them
separate. A cap is an unfinished game.

| Classic scripts | Seconds | Pairs | Changed | Wins / losses before → after | Military trade mean / median | Deposit lead mean / median |
| --- | ---: | ---: | ---: | --- | ---: | ---: |
| df1f25e161 Low | 9,000 | 16 | 10 | 3 / 2 → 3 / 2 | +141 / 0 | −3,901 / 0 |
| 51c995230d mixed | 9,000 | 4 | 2 | 1 / 0 → 2 / 0 | −1,141 / 0 | +2,551 / +604 |
| 51c995230d mixed | 12,000 | 6 | 5 | 0 / 1 → 0 / 2 | +4,015 / +165 | +2,697 / −5,969 |

The first bank also includes the High game for inspection. Its
results stay separate from the 16 Low games above.

## Recheck a decision

[Compare orders](../../tools/classic_ai/pilots/recovery/copper_counterfire.py)
first. The [column check](../../tools/classic_ai/pilots/recovery/battery_objectives.py)
requires the same ordered roster and a different destination at the
same time. For the reassignment on 2771 it checks survivors and
upgrades from the previous march. For 2774 it checks both handoffs
and the draw sequences. The column clock starts when each attack
departs. Use the party clock above for comparisons between different
departure times.

Building totals use completed structures whose last damaging unit
belongs to the roster. Gun damage to barriers is a lower bound.
It requires the same target ID in a recorded volley at a wall or
gate in that window. Military trade is enemy military cost killed
less own cost lost. A positive deposit lead means our workers have
delivered more than theirs.

With the original paired run directories and a Lua runner that
accepts script arguments, run the following from the repository root.

```bash
p=tools/classic_ai/pilots/recovery
patch -F0 -o "$work/goal.lua" "$original/army.lua" < "$p/town_goal.patch"
lua "$p/town_goal_tests.lua" "$work/goal.lua"
python3 -IB "$p/battery_objectives.py" "$bank" 2774 1 5130458 --whole-party
python3 -IB "$p/battery_objectives.py" "$bank" 2764 1 5077106 --departure
```

For the next test, distinguish an opening our infantry can use from
an intact wall. A gun should switch targets when the passage is open
and there is a reachable target worth protecting it for.
