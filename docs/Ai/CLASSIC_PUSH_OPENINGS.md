# Keep a town push moving through its breach

**Classic now keeps a fresh opening when a push changes its target
across the same wall.** In 156 staged assaults, the barracks fell
sooner in 109, at the same time or beyond the cutoff in 47 and later
in none. The force lost 460 units on either order, including 27 guns.
In one full game the attacking force paid for the extra time in town
with nine more deaths. Its five-minute haul rose from 12 to 45 workers
and from two wall sections to 19 buildings.

## What went wrong

On map 2852 a 48-unit push opened a wall at (53,44). Its center
already reached (51,48) on the town side. The first target was
(52,39). At 152m33.404s the push changed to (44,35). There were
41 troops left. The change of destination immediately disqualified
the opening. The Trebuchet started on (53,45), one tile away. The
escort went back to cover the gun. The next opening was recognized
294 seconds later and the army went home on its 15-minute timer.

[The siege controller](../../data/ai/classic_lua/siege.lua) remembers
where the guns fired from when the volley began. Here they were at
(56,48). Both targets were across a north–south wall from the guns.
The new order requires all of the following.

* The same push has a breach in a completed wall or gate less than
  three game minutes old. Its center is within 12 tiles of the gap.
* The tile is in sight and still open. A visible wall or gate
  foundation closes it. An adjacent straight section must establish
  the direction of the wall. A corner or an isolated gap is ambiguous.
* Both the old and new goals are on the far side from the guns.
  The approach must cross the wall.

The controller updates the point just beyond the opening. It keeps
the original age, waiting period and advance timer. A second line
of walls, a tower or an enemy sortie can still interrupt the attack.
Raids and ordinary marching armies keep their own rules. No change
to the 15-minute recall timer is included.

Search the playtest log for `fort.passage` followed by `fort.reuse`
with the same group. The latter gives the firing position, gap,
wall axis and both goals. A `fort.volley` names the next bombardment.
[The Lua tests](../../tools/classic_ai/siege_tests.lua) also cover
fog, reconstruction, an expired gap and a change of assignment.

## Matched assaults

The [battle driver](../../tools/classic_ai/battles/wall_retarget.py)
gives both siege controllers a push and moves its destination sideways
by five tiles on the first update at least 12 seconds after the first
opening. This deliberately creates a tactical problem that is rare
in whole games. The normal target chooser can move the objective again.
The test matches the simulation, starting units, arena, site, first
breach and logged history through the change. The outcome is time
to destroy the barracks behind eleven wall sections. A surviving
barracks is scored at the seven-minute cutoff. Matched failures tie.

| Starts | Pairs | Changed goal | Reused gap | Faster | Slower | Mean seconds saved | Median |
|---|---:|---:|---:|---:|---:|---:|---:|
| [First Bronze attacks](results/classic_push_gap_small.csv) | 12 | 12 | 12 | 12 | 0 | 77.66 | 65.05 |
| [Bronze and Middle Ages](results/classic_push_gap_forts.csv) | 96 | 74 | 69 | 69 | 0 | 44.59 | 41.79 |
| [New layouts, reverse approach](results/classic_push_gap_reverse.csv) | 48 | 32 | 28 | 28 | 0 | 24.13 | 30.91 |
| All | 156 | 118 | 109 | 109 | 0 | 40.84 | 39.91 |

The attackers fielded 12 infantry with two guns, 30 with four, or
40 with six. The defenses included infantry, towers, archers and
riders sent to catch the siege weapons. Both seats played each
deployment. In the first version the two goals only had to agree
with each other. Four of 96 attacks slowed down. All four involved
six Bronze catapults and a tower in front of the wall. Checking the
firing position removed those four failures. The last 48 assaults
used fresh seeds and the opposite direction after this correction.

Barracks destroyed rose from 129 to 130. Both sides of the comparison
took 164 towers. The attacker's net destruction score fell by 2,635
resources. The score rewards breaking extra wall sections. Classic
broke 391 instead of 677 and dealt 2.82 million less siege damage
to walls. For this decision, reaching the objective earlier with the
same casualties is the better measure.

## From a Prehistoric start

These [four Classic mirrors](results/classic_push_gap_games.csv) use
normal resources, random civilizations and a 200-minute cutoff.
Maps 2852, 2855, 2837 and 2761 were selected for known wall attacks
under this or an earlier strategy. Only 2852 changed an order. The
other games don't provide three independent confirmations. The
comparison went from two wins and two timeouts to three wins and a
timeout. The changed game ended at 191m27s. An
[extended control](results/classic_sight_extended.csv) from the
[tower sight study](CLASSIC_TOWER_SIGHT.md) won at 202m33s after
the same first 200 minutes. This is evidence for a faster finish.

We repeated the first different command at 9,153,404 ms on that
map with zero, one, five and ten extra random draws on the same
update. Each comparison checks the run history, the draw sequence
and the changed order. The [push tracker](../../tools/classic_ai/pilots/recovery/breach_retarget.py)
follows the members from the original dispatch, including changes
of unit ID on upgrade. It requires the same destroyed wall, gun order
and surviving roster. The first new volley targeted a guard tower at
(39,51) instead of the adjacent wall.

### What group 53 accomplished in five minutes

These are [kills and losses of the original members](results/classic_push_gap_push.csv).
Totals span four repeats of the same situation. The changes are
per pair. Net exchange is the replacement cost of enemy troops
killed minus that of our own troops lost. Buildings and citizens have
their own columns in the attached table.

| Measure | Old | New | Mean change | Median change |
|---|---:|---:|---:|---:|
| Deaths in the push | 3 | 35 | +8 | +8.5 |
| Cost of those troops | 490 | 3,760 | +817.5 | +900 |
| Enemy military losses | 8,545 | 8,560 | +3.75 | +20 |
| Military exchange | +8,055 | +4,800 | −813.75 | −912.5 |
| Enemy workers killed | 50 | 180 | +32.5 | +33 |
| Completed buildings destroyed | 4 | 74 | +17.5 | +17.5 |
| Walls or gates | 4 | 0 | −1 | −1 |
| Guard towers | 0 | 4 | +1 | +1 |
| Farms | 0 | 53 | +13.25 | +13.5 |

### What changed elsewhere

Across [all fights in those five minutes](results/classic_push_gap_orders.csv),
enemy worker losses went from 62 to 188. Neither side of the comparison
lost a friendly worker. The enemy deposited 20,717 resources under
the old orders and 16,954 under the new, down in all four pairs.
Friendly deposits rose from 27,722 to 28,096. These figures already
include group 53's effects.

At the last shared sample of each pair, the new version had lost
five more workers and killed 334 more enemy workers in total. Its
military exchange was 1,520 lower. Its lead in resources delivered
grew by 42,145. It won three times versus one win before.
The draws share the same map and history up to the changed order.
They test stability after this one decision.

An earlier experiment allowed five more minutes for a strong push
that had recently opened a wall. That helped when the guns had
already spent most of the attack breaking a second hole. After the
targeting fix, the first push withdrew because of losses before
reaching the time limit. Keep the existing casualty and timing checks.

An exploratory run combining the early breach rule with
[short rescue trips](CLASSIC_BATTERY_RESCUE.md) on 2852 lost a win
to the time limit. In a separate earlier game on 2837 the early
rule delayed a win. Those games had different troops or openings.
Recheck the trade when a more expensive escort is present.

## Reproduce

Run at the commit publishing this study. Use Bash, Python 3, the
[PGO simulator](CLASSIC_WEAPON_FACTORS.md) as `exe` and a fresh absolute
directory as `bank`. The battles use the same fixed deployment rules
as [the rescue tests](CLASSIC_BATTERY_RESCUE.md). Both arms get the
same test wrapper, including the order to change destinations. The
live games use the tower sighting release on **both** sides. Only
the trial seat gets the new siege module.

```bash
set -euo pipefail
b=tools/classic_ai/battles
p=tools/classic_ai/pilots/recovery
tables=docs/Ai/results
mkdir -p "$bank/arena/build" "$bank/live/build" "$bank/arms/rng"{home,throughGap}00
git archive e252cb0753 data/ai data/db data/lang | tar -xf - -C "$bank/arena"
git archive HEAD tools | tar -xf - -C "$bank/arena"
git archive 18f64f9007 data/ai data/db data/lang tools | tar -xf - -C "$bank/live"
ln -s "$PWD/build/data-root" "$bank/arena/build/"
ln -s "$PWD/build/data-root" "$bank/live/build/"
d="$bank/scenarios"
siege=data/ai/classic_lua/siege.lua
make_trials=(python3 -IB "$b/wall_retarget.py" "$bank/arena/$siege" "$siege" "$d")
"${make_trials[@]}"
for panel in small forts reverse; do
    for name in home live; do
        (cd "$bank/arena" && python3 -IB "$b/run.py" "$d/$name-$panel" --exe "$exe" \
            --jobs 1 --seconds 420 --replay "$d/$panel.json" --trial-siege "$d/$name.lua")
    done
    "${make_trials[@]}" --score "$panel"
    cmp "$d/$panel.csv" "$tables/classic_push_gap_$panel.csv"
done

export EE_AI_EXP=deposits,spending
python3 -IB "$p/copper_roll.py" "$bank/live/data/ai/classic_lua/main.lua" "$bank/arms/rnghome00/main.lua" 0
cp "$bank/arms/rnghome00/main.lua" "$siege" "$bank/arms/rngthroughGap00/"
duel() {
    local seed=$1 seat=$2 policy=$3 out
    out="$bank/games$seat/rng${policy}00/$seed"
    mkdir -p "$(dirname "$out")"
    (cd "$bank/live" && python3 -IB tools/classic_ai/local_duel.py "$out" --exe "$exe" \
        --seed "$seed" --seconds 12000 --random-civ --candidate "$bank/arms/rng${policy}00" --candidate-seat "$seat")
}
echo seed,seat,offset > "$bank/panel.csv"
for seed in 2852 2855 2837 2761; do
    seat=$((1+seed%2))
    echo "$seed,$seat,0" >> "$bank/panel.csv"
    for name in home throughGap; do duel "$seed" "$seat" "$name"; done
done
python3 -IB "$p/copper_counterfire.py" "$bank/games"{1,2} "$bank/panel.csv" "$bank/games.csv" \
    --seconds 12000 --baseline home --trial throughGap --modules siege.lua
cmp "$bank/games.csv" "$tables/classic_push_gap_games.csv"
repeat=(python3 -IB "$p/tower_orders.py" "$bank/games" "$bank/games.csv" --policies home throughGap)
"${repeat[@]}" --counts 0 1 5 10 --prepare "$bank/arms"
for n in 1 5 10; do
    for name in home throughGap; do duel 2852 1 "${name}At9153404R$n"; done
done
"${repeat[@]}" --counts 0 1 5 10 > "$bank/orders.csv"
python3 -IB "$p/breach_retarget.py" "$bank/games" "$bank/games.csv" --counts 0 1 5 10 > "$bank/push.csv"
for table in orders push; do cmp "$bank/$table.csv" "$tables/classic_push_gap_$table.csv"; done
```
