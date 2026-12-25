# When should a raid come home?

A raid can run out of destinations just outside the other player's
town. Classic releases the survivors to other jobs there. The
soldiers can still fight. On 1850, the 38 members of raid 41
killed 41 citizens and destroyed two completed buildings in the
next three minutes. Giving them a forced route home saved 18
soldiers. They killed no citizens and took no buildings during
that window. Classic won both games, 14 minutes and 46 seconds
later in the game with the return order.

Keep the decision to come home experimental. Forcing a return
whenever a raid runs out of destinations reduced pressure on
workers. Recalling only the wounded helped the selected soldiers
and left more of the others exposed.

## Follow the living party

Start from the [survey of returned raiders](CLASSIC_TOWER_VISIBILITY.md).
Take one paired game per map with a release of the relevant
kind. Pick the fewest extra random draws at Copper, breaking ties
in favor of seat one on odd seeds and seat two on even seeds.
All games begin in Prehistoric with Classic on both sides. The
same player uses [the siege purchase](CLASSIC_SIEGE_RELEASE.md)
in both games. No test changes its opponent. Keep games with no
change when reporting strategy effects.

* **Home** starts a retreat when a raid far from home runs out of
  destinations. Use the usual escape plan and give it a movement
  order immediately.
* **Exposed** requires at least one member within range plus
  three tiles of a known defense. The whole party returns.
* **Timeout** instead starts the retreat when the raid runs out
  of time. Leave the extension for an active bombardment in place.
* **Wounded** lets the raid dissolve and orders just the wounded
  survivors exposed to a known defense toward home, provided they
  can reach it. These soldiers are still available for reassignment.

Each matched battle must agree through the moment Classic first
changes the return decision. Compare the common event prefix, the launch group,
its substitutions, deaths and the ordered selection fingerprint
from the accepted move. For Wounded, match the entire selected
subset against both living rosters. A shared release message on
the same tick gives the reason. Measure deaths in the original
party until the earlier of three minutes or the common cutoff, even
if another party recruits a survivor. Also count results **before
each soldier joins another raid**. These use the same final-hit
checks as the [party report](../../tools/classic_ai/pilots/recovery/raid_parties.py).
Short observations stay in the tables with their actual durations.

## The next three minutes

Count deaths in the same original party, including all causes
reported as `unit.death`. Tower deaths are a subset of the
three-minute losses. Citizen and building kills end at reassignment
to another raid. Compare the two entries in each cell from left to
right. Each row uses its own affected games.

| Decision | Pairs | Soldiers | Dead in 60s | Dead in 180s | To towers | Enemy citizens killed | Enemy buildings destroyed |
|---|---:|---:|---:|---:|---:|---:|---:|
| [Home](results/classic_return_party_units.csv) | 16 | 401 | 26 → 2 | 71 → 19 | 54 → 8 | 63 → 8 | 14 → 1 |
| [Exposed](results/classic_return_exposed_units.csv) | 10 | 295 | 26 → 3 | 61 → 11 | 54 → 7 | 62 → 8 | 13 → 1 |
| [Timeout](results/classic_return_timer_units.csv) | 15 | 345 | 27 → 4 | 75 → 28 | 52 → 17 | 58 → 9 | 36 → 4 |
| [Wounded](results/classic_return_wounded_units.csv) | 7 | 206 | 26 → 24 | 57 → 60 | 52 → 55 | 60 → 49 | 12 → 11 |

The Wounded trial recalled 28 of 206 soldiers. The number of
recalled soldiers killed in the first minute fell from ten to three
and in three minutes from 16 to six. The remaining 178 suffered
41 → 54 deaths in three minutes. Saving a targeted soldier can
leave the next one under fire.

On 1850 Wounded fired 2.052 seconds after Home would have,
when the group was released. A Barbarian killed a citizen in the
gap, so the reference in that window counts 40 citizen kills.
Recalling seven people saved six of them and the party still
killed 38 citizens. But 22 other members died, ten more than
the 12 lost among the same 31 in the reference game.

Home covers 401 soldiers. The observation for 18 on 1841 lasts
14.364 seconds, the others have the full three minutes. Before
each soldier's next draft, the value of casualties fell by 3,820
resources while the value of military kills fell by 590. At 50
food per replacement the 55 fewer citizen kills alone account for
2,750. That still leaves lost production time and buildings out of
the comparison.

## Where the whole game ended up

Use the last common sample, up to 150 game minutes. Totals
are changes summed across games for deaths and remaining army
size. The last two columns give **mean and median changes per map**.
Military exchange is the cost of the opponent's military losses
less ours. The lead compares deposits after military, worker and
support losses. Count enemy-caused land citizen deaths directly.
Worker replacement costs also include boats and citizens consumed
by upgrades.

| Decision | Maps | Own citizens killed | Enemy citizens killed | Army left | Military exchange | Deposit lead after losses |
|---|---:|---:|---:|---:|---:|---:|
| [Home](results/classic_return_party.csv) | 16 | 16 | −163 | 135 | 219.69 / 752.5 | −1,510.62 / −529.5 |
| [Exposed](results/classic_return_exposed.csv) | 16 | 6 | −197 | 137 | −187.81 / 0 | −1,524.06 / 0 |
| [Timeout](results/classic_return_timer.csv) | 15 | −33 | −292 | 112 | 1,063.33 / 500 | 332.67 / −575 |
| [Wounded](results/classic_return_wounded.csv) | 16 | −5 | 19 | 45 | −162.81 / 0 | −151.12 / 0 |

The time limit shows why a second attack and a full game both
matter. Raids launched after the first change killed 306 → 481
citizens. All units together killed 2,316 → 2,024. On 1844 at
ten draws, later raids gained six kills while the whole army lost
220. In another direction, 1842 at one draw accounted for 104 of
the 175 extra kills by later raids. The military gain survives
dropping any one map. The economic gain vanishes without 1842.

For Home and Exposed the economic loss remains even after
dropping the single worst map for each policy. A useful local
effect is still clear. Exposed saved 50 of 295 party members over
three minutes despite withdrawing only when an enemy defense
covered part of the formation.

## Reproduce

Use the [paired Prehistoric runs](CLASSIC_SIEGE_RELEASE.md#how-to-verify-the-comparison)
and the profile-guided executable. Keep the two players' shared
scripts at `9f9899cd14`, with the siege purchase for the measured
player in both games. For the coordinates in each linked table,
add one patch from [the trials](../../tools/classic_ai/pilots/recovery/escort_trials/)
to the measured player only.

| Label | Patch name and trial policy | Additional module |
|---|---|---|
| Home | `homeLeg` | `lib/groups.lua` |
| Exposed | `narrowLeg` | `lib/groups.lua` |
| Timeout | `clockLeg` | `army.lua` |
| Wounded | `woundReturn` | `army.lua` |

Each games file lists the reference first and then the trial.
For example, to reconstruct the Wounded tables from the runs
in seat directories `$bank1` and `$bank2`, use the following
commands.

```bash
p=tools/classic_ai/pilots/recovery
awk -F, 'BEGIN{print "seed,seat,offset"} NR%2==0 {print $1","$2","$4}' \
  docs/Ai/results/classic_return_wounded.csv > "$out/pairs.csv"
python3 -IB "$p/copper_counterfire.py" "$bank1" "$bank2" \
  "$out/pairs.csv" "$out/games.csv" --baseline livegun --trial woundReturn --modules army.lua
python3 -IB "$p/copper_raid_return.py" "$bank1" "$bank2" \
  "$out/games.csv" "$out/party.csv"
```

`interim_*` follows original members until each one's next raid
or three minutes. `later_*` instead measures subsequent raids
through the common cutoff. `selected_*` covers just the IDs in
the partial recall. The two party rows in a pair use the same
IDs and order timestamp. A party can have a different release
time and reason on the two sides.
