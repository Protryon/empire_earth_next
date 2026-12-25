# How long should the escort stay back?

In attacks where an escort had already come under tower fire,
protecting the **gun's current attack** gave the best combination
of gun survival and tower kills. Leaving every fighter on its
current target and extending the withdrawal timer both had costs.
These are pilots on a deliberately selected set of difficult fights.

## What changed

The reference uses the [first siege purchase](CLASSIC_SIEGE_RELEASE.md)
and [Step](CLASSIC_SIEGE_RETURNS.md). When a sortie interrupts a
bombardment, Step pulls a soldier struck by a guard tower behind
a nearby gun for eight seconds. The rest of the group can still
fight. Classic can issue a group move when a soldier has no target.
A soldier already moving to cover can trigger that check.

One consequence is particularly costly. In the [unit binding](../../crates/ee_sim/src/ai/units_bind.rs)
the default move has `queue=false`. For a normal ground soldier
the [formation planner](../../crates/ee_sim/src/units/groups/ag/mod.rs)
clears existing goals and sets the new location goal, including
when `forced=false`. In the same step that Classic picks an enemy
to attack it can replace the gun's order with a move toward that
enemy. The earlier [order count](CLASSIC_GROUP_ORDERS.md) measures
only selections with the same first ID, size and hash. It misses
a gun in two partially overlapping selections.

Each trial changes one part of Step.

* **Hold attacks** skips the group move when an escort is committed
  to cover. The other soldiers keep the targets just chosen for them.
* **Hold gun** lets other escorts advance. If the gun has a target,
  keep it out of the group move while a struck escort withdraws.
  The gun can target a soldier defending the tower.
* **Return fire** orders the gun to attack the triggering tower
  when it is already in range and clear of that tower's own reach.
  Leave the gun alone when it has taken a hit.
* **Wait on target** extends the eight-second wait up to 30 seconds
  while the gun is attacking the same visible tower.
* **Wait 22 seconds** extends the minimum wait regardless of the
  gun's target. An assignment change or the loss of the gun can
  still end the wait early.

## Comparison

Use eight games with an observed withdrawal on seven maps. Seed
1842 occurs twice, in the second seat with five and ten extra draws
at Copper. These are the same games as in the [group retreat
study](CLASSIC_SIEGE_SORTIES.md#what-happens-without-the-scripted-retry).
The scripts started in Prehistoric. Each arm has the same eight
reference games and cutoff times. One vote per game here.
The first row gives the reference totals. The others show changes
across all eight games, including unchanged ones.

| Order | Changed | Deaths to towers | Guns lost | Damage by named guns to assigned towers | Towers destroyed | Army at cutoff | Citizens lost / enemy |
|---|---:|---:|---:|---:|---:|---:|---:|
| Step | – | 681 | 18 | 69,905 | 48 | 865 | 110 / 992 |
| [Hold attacks](results/classic_decision_party.csv) | 8 | −27 | 0 | −2,542 | −3 | −92 | +8 / +1 |
| [Hold gun](results/classic_decision_gun.csv) | 8 | −38 | −3 | +9,005 | +9 | +59 | +22 / −26 |
| [Return fire](results/classic_decision_answer.csv) | 7 | 0 | +3 | +13,725 | −2 | +16 | −1 / +103 |
| [Wait on target](results/classic_decision_target.csv) | 4 | −13 | 0 | −3,487 | −3 | +5 | +5 / −34 |
| [Wait 22 seconds](results/classic_decision_fixed.csv) | 6 | −47 | +6 | +4,199 | +5 | −17 | +11 / +12 |

The gun damage column follows only the first gun named by each
volley order. The other totals include the whole map through the
last shared sample. Towers destroyed includes only completed enemy
guard towers credited to this player. Counts of deaths to towers
include citizens. The citizen columns count enemy-caused deaths of
land workers. Positive values on the left mean we lost more.

| Order | Military exchange, total | Median per game | Delivery lead, total | Median per game |
|---|---:|---:|---:|---:|
| Hold attacks | −8,435 | −585 | +6,574 | −230.5 |
| Hold gun | +4,630 | +852.5 | +17,050 | +1,410.5 |
| Return fire | −430 | +65 | +14,855 | +2,772.5 |
| Wait on target | −2,920 | 0 | −4,269 | 0 |
| Wait 22 seconds | +7,895 | 0 | +5,887 | 0 |

Exchange is the cost of enemy military losses less ours. Delivery
lead compares each side's deposits after subtracting the cost of lost
workers, troops and support. Increasing tower damage alone can
be misleading. In seed 1843, ordering return fire cost seven tower
kills. In 1842 it gained three at five draws and changed none at ten.

The 22-second wait gained 10,345 in military exchange in 1842 at
ten draws. At five draws the same map lost 4,695. Hold gun's
tower gains also depended on a handful of fights. Its nine extra
towers include six on 1843. The cost in worker lives is a reason to
check that result across both seats and all draws before making any
change to the game.

## Reproduction

Use the [two-seat purchase games](CLASSIC_SIEGE_RELEASE.md) with
the original AI from `9f9899cd14`. Apply `roll-step-back.patch` to
the trial seat's `siege.lua` to make `safeplant`. For each pilot
start with that same tree. Use the following patches in
[recovery](../../tools/classic_ai/pilots/recovery). The group
patches go on the trial seat's private copy of `lib/groups.lua`.
The other three go on the existing private `siege.lua`.

| Trial | Patch |
|---|---|
| `guardMove` | `roll-guard-fight.patch` |
| `gunAnchor` | `roll-guard-gun.patch` |
| `answer` | `escort_trials/answer.patch` |
| `linger` | `escort_trials/linger.patch` |
| `longer` | `escort_trials/longer.patch` |

With `bank1` and `bank2` the seat directories of 9,000-second games,
`p` the recovery directory and `out` a new working directory, run

```bash
cat >"$out/cases.csv" <<'CASES'
seed,seat,offset
1844,1,0
1853,1,0
1854,1,0
1847,2,0
1843,1,5
1842,2,5
1842,2,10
1841,2,5
CASES
for arm in guardMove gunAnchor answer linger longer
do
    args=(--modules lib/groups.lua)
    case "$arm" in
        answer|linger|longer) args=(--modules siege.lua --replace-siege) ;;
    esac
    python3 -IB "$p/copper_counterfire.py" "$bank1" "$bank2" "$out/cases.csv" "$out/$arm.csv" \
        --baseline safeplant --trial "$arm" "${args[@]}"
done
```
