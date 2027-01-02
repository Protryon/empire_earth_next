# Fighter survival and support for a landing

On eight island maps, testing the new orders in each seat, the number
of fighters lost to shore batteries fell from 20 to three. The
fighters also got fewer kills, 9 against 15. **Of 87 troops that
made it ashore, 86 died within five minutes.** Keep the change in
flight orders. Landing survival is still an open problem.

## When a fighter turns back

In `e177306c61` and `7ff3a5739b` the ordinary attack controller
checks known armed enemy buildings that can damage that aircraft.
The test applies to fighters on fuel-limited flights that can
engage an F-15. It leaves defensive assignments, dedicated landing
patrols, bombers, fuel-free helicopters and space groups alone.

Check the destination, a pursued contact and the plane's current
position. Allow nine tiles beyond the weapon's listed range for
the turn, including the usual allowances for a footprint and
upgrades. A grounded pilot holds. An exposed pilot can immediately
return toward its own base, or town if the base is gone. Skip the
move if that point is covered. The first recall overrides any
remaining delay on ordinary movement. A plane stays out until
the next mission review or until there are no such guns in memory.
If the entire group had to turn back, choose another task at the
normal review. This check does not plan a safe path around a gun.

## Island tests

Use [the Large Islands setup](CLASSIC_LANDINGS.md), two Classic
players, Hard, Modern Deathmatch, 45 minutes and the PGO simulator
with digest starting `99086226702a0fc`. On each map run a mirror
of `a2acd7f42d`, then change one seat at a time. Apply only the
two Lua modules for flight orders and battery ranges. Use
`army.lua` and `coast.lua` from the first commit for **break**,
then the second for **turn** and **fresh**. Seeds 48517, 48525,
48528 and 48532 were development maps. The fresh maps were
48536, 48537, 48540 and 48541. Count the mirror once per seat
for comparison. The two development rows reuse the same mirror.

| Test | Orders accepted for fighters | Lost | To a building | Kills | Aircraft kills | New withdrawals |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Break on contact | 44 → 51 | 20 → 5 | 17 → 3 | 9 → 4 | 7 → 3 | 178 |
| Finish the turn | 44 → 54 | 20 → 4 | 17 → 2 | 9 → 5 | 7 → 4 | 72 |
| Finish the turn, fresh maps | 20 → 18 | 8 → 4 | 3 → 1 | 6 → 4 | 5 → 4 | 35 |

The main count uses the ordinary and carrier fighter lines.
Including ground attack and strafing variants as well, losses to buildings on the two final rows were 29 → 11 and all deaths were
41 → 20. The order column counts paid quantities. Withdrawals
count transitions into a blocked flight, logged as `air.screen`
and called `sweeps` in the table. They do not count every plane
or repeated move. On each of the three rows two seats were
identical. In the other six the first differing command or sample
matched the first withdrawal. Keeping a plane out until the next
review reduced repeated re-entry. The extra fighters kept alive
have yet to prove useful in offensive patrols.

### Troops ashore

Follow each confirmed landing roster through upgrades and count
at most five minutes of losses and last-hit credits. In the
development games the final rule went from 24 to 47 landed,
24 to 47 dead, nine to 16 credited enemy units and zero to four
completed buildings. On the new maps the corresponding totals
were 44 → 40, 44 → 39, 11 → 6 and 11 → 5. On 48537 P1 the
recording ended before five minutes for one previous and two new
groups. All three were wiped out before the recording stopped.
Blank five-minute columns retain that distinction. Do not infer
that the flight order caused every subsequent landing to change.

On 48532 P1 two sea landings put 31 troops ashore between them.
Digital towers killed 14 and Thor guns killed eleven. Both attacks
had sea escorts. On 48541 P1 the helicopter landing lost ten
troops under both rules. Safe passage says little about being
able to take the town.

[Matching checks](results/classic_pace_beach_screen_fighter_pairs.csv),
[aircraft by seat](results/classic_pace_beach_screen_fighters.csv),
[all crossings](results/classic_pace_beach_screen_arrivals.csv)
and [landing reader](../../tools/classic_ai/crossings.py)

## How much ground air defense?

Use the [relief battle](CLASSIC_RELIEF_COLUMNS.md#reproduce)
with `--panel air --seeds 4824 --width 7 --times 16 36`.
Each of 156 starting positions has an original and a return-fire
run with identical initial state. The table below uses return
fire in both seats and both arrival timings. The attackers start
with 16 Marines and five Leopards in the standard force. Adjust
their numbers to stay within one Marine of the same cost when
adding Skywatchers. These battles omit production and the crossing.

| Defenders | Skywatchers | Attacker deaths | Defenders killed | Barracks taken |
| --- | ---: | ---: | ---: | ---: |
| Four Spectres | 0 | 84/84 | 0/16 | 0/4 |
| Four Spectres | 2 | 34/88 | 16/16 | 4/4 |
| Four Spectres | 6 | 9/72 | 16/16 | 4/4 |
| Six Leopards | 0 | 38/84 | 24/24 | 4/4 |
| Six Leopards | 2 | 55/88 | 22/24 | 3/4 |
| Six Leopards | 6 | 58/72 | 14/24 | 0/4 |
| Mixed | 0 | 84/84 | 10/44 | 0/4 |
| Mixed | 2 | 88/88 | 18/44 | 0/4 |
| Mixed | 6 | 72/72 | 22/44 | 0/4 |

The mixed force has four Leopards, four Spectres, two Thors and
one Furies. In a separate trial on 48517 P2 two paid Skywatchers
joined nine Thors on the second landing. All eleven died within
40 seconds, four to Spectres. Hold the automatic addition. A
sighting of gunships makes air defense valuable. A mixed defense
also needs a way to break up the defenders before unloading.

[312 outcomes](results/classic_pace_beach_screen_encounters.csv)
and [force comparisons](results/classic_pace_beach_screen_summary.csv)
