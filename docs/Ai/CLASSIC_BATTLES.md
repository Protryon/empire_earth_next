# Classic battles in the simulator

The [battle runner](../../tools/classic_ai/battles/run.py) starts two
armies within seconds. EE-SIM handles targeting, attacks, projectiles,
visibility, walking, collision and deaths. The same Lua group controller
that commands armies in a match issues orders. A short fight can tell
us if a tactic worked. A full game tells us if the town could afford
that army, if it assembled and what went wrong elsewhere.

The [gun infantry comparisons](CLASSIC_GUN_COUNTERS.md) count cavalry
losses on the approach and measure how many riders can break a line.
The [Imperial gun mix](CLASSIC_BATTERY_MIX.md) compares range, rate
of fire and escorts at equal cost.
The [Bronze purchase tests](CLASSIC_BATTERY_UPGRADES.md) compare
paid range and Phalanx attack against more guns or more escorts.
The [counterbattery trials](CLASSIC_COUNTERBATTERY.md) give both
armies Catapults and verify the range each side paid for before the fight.
The [town comparisons](CLASSIC_TOWN_BATTERIES.md) follow the escort
and the objective behind the defenses through Industrial. The
[cavalry trials](CLASSIC_CAVALRY_FLANK.md) vary the troops behind
the attacking front to test false alarms as well as real threats.
The [departure trials](CLASSIC_FIELD_COLUMNS.md) use the rosters
from full games and check splash damage to friendly troops.
The [counterattack trials](CLASSIC_COUNTERATTACKS.md) vary how
many riders are ready when the attack starts and follow the same
soldiers from the rally to their first hit.
The [mine raids](CLASSIC_MINER_DEFENSE.md) time pursuit of a miner.
The [tower trials](CLASSIC_TOWER_DODGE.md) also measure how much work
the crew gets done when a tower kills a raider before the first hit.
The [militia trials](CLASSIC_WORKER_PURSUIT.md) reverse the chase
and test how far citizens follow raiders away from work.

## Open one passage

Two surviving guns can now keep firing at one wall when fewer than
three escorts remain nearby. They still need a visible wall on their
route, within a usable direction of travel. A visible armed tower or
soldier near the guns prevents this exception. The usual rules for
committed units, obscured targets, failed approaches and open
passages still apply. The change affects groups on offense.

In [112 matched starts](results/classic_battle_breach.csv) Classic
fought 22 guards and three towers, with a wall nine segments wide
and a Barracks behind it. The time limit was six game minutes.
Each pair had the same rosters, tiles, map, simulator and seat order.

| Objective | Old orders | Focus fire | Improved pairs | Worse pairs |
|---|---:|---:|---:|---:|
| Destroy all towers and mobile guards | 61 | 74 | 13 | 0 |
| Break a wall segment | 45 | 73 | 28 | 0 |
| Observe an attacker beyond the wall line | 31 | 66 | 35 | 0 |
| Hit the rear Barracks | 31 | 72 | 41 | 0 |
| Destroy the rear Barracks | 21 | 61 | 40 | 0 |
| Catapults lost | 319 | 319 | 0 | 0 |

The two sides lost exactly the same military value under both policies
in every pair. Including destroyed structures, the mean change was
+100.94 resources and the median was zero. The [breakdown by gun
count](results/classic_battle_breach_guns.csv) puts all 40 extra
Barracks kills in the four to six Catapult formations. In the 3,000
resource formations, one more Catapult costs five Phalanxes. We also
held the escort at 20 with four and five guns. This gives four and five
guns twice as many starts as the other sizes. Compare within a
formation before selecting a production target.

A successful passage and a destroyed objective are separate. A finite
wall can be rounded and a gun can fire over it. The five-second position
samples count unique attackers spotted beyond the original wall line
during combat. They cannot prove which tile the attacker used.

### What happened in actual towns

Five [full-game pairs](results/classic_battle_games.csv) came from
earlier Classic games where a battery of at least two guns fired on
a wall or gate. Three repeated exactly. In 1876, first seat, five extra
draws, group 44 opened its passage 1.026 seconds later. In 1873,
first seat, ten extra draws, group 29 opened the same wall 38.588
seconds sooner. At 7,012,142 ms the old orders diverted a gun away
from wall 33555623. The five members from the departure roster dealt
10,925 versus 12,653 logged damage in the next three minutes and
none died during those minutes. Both guns were lost within eight
minutes in each run.

The faster breach still ended with 124 workers versus 156. During the
first 12 minutes from the changed order, on-map citizen losses went
from four to two. Later in the game they went from three to 56.
Ballistae killed 52 in under two minutes, beginning at 8,646,902 ms
near a gold deposit. This is a reason to test the defense separately.
It does not establish that the targeting change caused the collapse.
The five positions are a selected check of live use, with no estimate
of the overall win rate.

## Other controls

* In [96 starts against towers](results/classic_battle_siege.csv),
  regular siege orders cleared the mobile guards and towers 70 times
  versus 51 for the rush. The attackers lost 205 versus 294 Catapults.
  Against the stronger walled defense the mean military exchange
  improved by 1,211.25, the median by 1,020. The
  [rear objective controls](results/classic_battle_wall.csv) also show
  how quickly the eight and ten gun formations lost their guns.
* At [840 resources per side](results/classic_battle_field.csv) each
  Phalanx formation won all eight starts against each type of cavalry.
  Javelins beat Phalanxes in eight of eight. Bowmen beat Phalanxes in seven of eight.
  These are small screens. The family percentage comes from the
  defender's family and the attacker's ammunition. The counter weight
  sums the AI's ranked preferences. Neither measure includes the full
  fight. In particular the Javelin has no weight against the Phalanx.
* At [1,680 per side](results/classic_battle_mixed.csv), 24 Javelins
  cleared 14 Phalanxes plus 14 Short Swordsmen in all 12 starts, and
  14 Phalanxes plus seven Horsemen in all 12. They lost all 12 against
  14 Phalanxes and 12 Bowmen. Recruit against the observed mix.
* In [36 starts per defense](results/classic_battle_flank.csv), 14
  riders and two towers faced five guns with an escort. Six riders
  sent directly at a visible battery destroyed 90 of 180 guns.
  Sending the outer six around opposite sides early destroyed 107.
  The usual militia response destroyed 46. All 504 riders died under
  each policy. In the [better supported defenses](results/classic_battle_relief.csv),
  a single early wing was stronger. With equal total budgets it
  destroyed 120 of 120 guns, lost 86 of 168 riders and held the
  defense in 24 of 24 fights. The standard response destroyed 84,
  lost 166 riders and held 14 times. These maneuvers are experiments.
  These fights all had visible or approaching siege weapons.

See [which escorts kept their guns alive](CLASSIC_BATTLE_COUNTERS.md)
for a wider field test, smaller mounted detachments and surprise matchups.

## Run and replay

Use a [profile-guided simulator](CLASSIC_GUIDED_BUILDS.md) and set
`sim` to the absolute path to `ee-sim`. Use new output directories.
The default is one worker with a private stage and batches of up to
48 cases. Every worker keeps its own host. A replay uses the saved
case and horizon with the binary and AI installed for that run.

```bash
set -eo pipefail
b=tools/classic_ai/battles
out=$(mktemp -d)
python3 -IB -m unittest discover -s "$b" -p '*_tests.py'
lua5.4 "$b"/wings_tests.lua
python3 -IB "$b"/run.py "$out/smoke" --exe "$sim" --both-seats --seeds 1843 1858
python3 -IB "$b"/run.py "$out/replay" --exe "$sim" --replay "$out/smoke/00000/case.json"
python3 -IB "$b"/run.py "$out/fuzz" --exe "$sim" --suite fuzz --both-seats \
    --seeds 1874 1884 1894 1904 --seconds 180 --draws 12 --jobs 2
python3 -IB "$b"/report.py "$out/fuzz" --orders rush classic --metrics clear guns_lost total_net
```

`cases.json` is the complete input. Edit a copy to reduce a failing
case and pass it to `--replay`. `--trial-siege FILE` pairs Classic
with a trusted local replacement for `siege.lua` on the attacking
side. Use `--trial-groups FILE` to try a change in the attacking
`lib/groups.lua` with the regular siege controller and its reservations.
Compare that pair with `--orders classic groups`. Each run changes one
controller. `--trial-militia FILE` does the same for `militia.lua` on the
defending side in a suite with a `hunt` response. The runner records
the module bytes. Supply the module again when replaying a trial.
Keep the original executable, AI checkout and data for a literal
reproduction. `setup.json` stores hashes of the controller, executable,
AI, database, civilization and private map scripts.

Use `--suite reinforcements`, `stable`, `mixed-relief` or `town-relief`
for timed arrivals. The fixture spawns only the defenders due by each
tick. Keep the same starting positions and entry lanes for both arms.
If arriving soldiers are displaced on a crowded map the check fails.
Set `--arrival-spacing 2` on a fresh schedule and rerun both arms.
Replays already specify the spacing. The [scorer](../../tools/classic_ai/battles/reinforcements.py)
checks every arrival and separates accepted attack orders from hits.

The stage uses a level Small Plains map. It privately replaces
hard-linked scripts before play, removing resources, forests, wildlife
and initial citizens. Size-specific rings and the common herd definitions
are independent. Earlier test runs without both removals were discarded
after a tiger and an elephant killed participants. The scorer requires
exactly two capitals before deployment. An outside hit or kill during
the engagement invalidates the case. Deployment uses test-only spawn
and town lookups. After release the controllers use normal vision and
ordinary movement and attack commands. The runner checks every initial
unit, starting coordinate, HP, attack and range, then checks live IDs,
casualties, script events and periodic simulation hashes.

Each game retains the trace, judgments and simulation report. Run
`score.py DIR` to reconstruct `engagements.csv` and the directional
table `matchups.csv`. A clear means all armed defenders died and
the attacker survived. A mutual loss, timeout, breach and destroyed
objective are distinct. Exchange is opposing losses less own losses
from the attacker's perspective, at list prices. Damage totals are
logged hit values. Counts such as `hit_first` require actual hits,
not proximity or a successful command. Seats alter which army commands
first. Changing facing reverses the deployment. A flipped perspective
can describe the very same combat, so never treat every row as an
independent map. Repeats and redundant frontage must reproduce and
get only one vote in a report.

## Reproduce the tables

For the original comparison use `d6b35bdef1` for the AI and tables,
the current battle tools and the candidate siege module saved before
switching AI versions. The executable SHA-256 began `c43b19697b56`.
The test uses fixed civilization choices, normal costs and no cheats.
Run from the repository root with `out`, `sim`, `b` and `candidate`
set. Keep the data unchanged throughout.

```bash
python3 -IB "$b"/run.py "$out/opening" --exe "$sim" --suite breach --seconds 360 \
    --seeds 1843 1858 1860 1874 1884 1894 1904 --both-seats --trial-siege "$candidate"
python3 -IB "$b"/report.py "$out/opening" --orders classic pilot
python3 -IB "$b"/report.py "$out/opening" --orders classic pilot --by guns \
    --metrics breached beyond_wall rear_kill guns_lost total_net
for i in field:150 mixed:180 siege:300 breach:360 flank:240 relief:300; do
    suite=${i%:*}
    seeds=(1843 1858 1860)
    if [[ $suite == field ]]; then seeds+=(1863); fi
    python3 -IB "$b"/run.py "$out/$suite" --suite "$suite" --exe "$sim" \
        --seeds "${seeds[@]}" --both-seats --seconds "${i#*:}"
done
python3 -IB "$b"/report.py "$out/field" --overview --by unit opposing weight percent --metrics clear lost_fight military_net
python3 -IB "$b"/report.py "$out/mixed" --overview --by escort guard --metrics clear lost_fight military_net
python3 -IB "$b"/report.py "$out/siege" --orders rush classic --by label \
    --metrics clear guns_lost towers_down breached tower_to_escort military_net total_net
python3 -IB "$b"/report.py "$out/breach" --overview --by order start escort \
    --metrics clear guns_lost rear_kill breached beyond_wall total_net
for suite in flank relief; do
    groups=(response)
    if [[ $suite == relief ]]; then groups=(defense response); fi
    python3 -IB "$b"/report.py "$out/$suite" --overview --by "${groups[@]}" \
        --metrics clear guns_lost towers_down riders_hit hit_first rider_losses military_net
done
```

The [full games](results/classic_battle_games.csv) use the same
[older game banks](CLASSIC_SIEGE_RELIEF.md#reproduce-the-comparisons)
as the emergency defense test, at `9f9899cd14` with both incumbent
files. Prepare `holeField` beside the same Copper marker, adding
only `siege.lua` with the [one passage patch](../../tools/classic_ai/pilots/recovery/escort_trials/oneHole.patch)
applied to the old source. The five coordinates are listed once
per arm. Put a single copy of each `seed,seat,offset` under that
header in `positions.csv`.

```bash
p=tools/classic_ai/pilots/recovery
python3 -IB "$p"/copper_counterfire.py "$root"/rng_field{1,2} "$out"/positions.csv \
    "$out"/games.csv --baseline home --trial holeField --modules siege.lua
```

For the wall times, compare `fort.passage` on the same group and
target in the two `game.log` files. For the three-minute comparison,
join the `army.roster` IDs for group 29 to `combat hit source`,
filter to the opposing owner and sum `hp`. For the citizen count
use first-seat `next.death` events with on-map coordinates and
split at 7,732,142 ms.

## Defenders arriving during an attack

[Return fire during an assault](CLASSIC_RELIEF_COLUMNS.md) adds paired
barracks attacks, explosive mechs and anti-air screens. The generator
varies arrival times, formation width and seat with fixed starting forces.
