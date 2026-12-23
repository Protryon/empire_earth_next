# Pricing a visible enemy's weapons

Classic used the attack on **its own** version of a unit class to
estimate enemy strength. A player with better Horsemen could overrate
enemy Horsemen and delay an attack. The opposite error is possible too.

From Copper on in regular games, the [town attack](../../data/ai/classic_lua/army.lua)
now reads attack alongside hit points for the armed enemies it sees
during the battle. For the launch decision it checks the units in its
existing list of remembered enemy soldiers. A fresh attack value counts
only when the report still has the expected player and unit type.
The [unit API](../../crates/ee_sim/src/ai/units_bind.rs) checks visibility.
A missing record or a different type or owner leaves the old estimate
in place. Remembered buildings, the floor from previous sightings,
the home reserve and all decision thresholds stay the same.

## How often it changes a decision

We replayed [six positions](results/classic_pressure_gunsight.csv) and
[six others](results/classic_pressure_fieldguns.csv) from verified minute 45
saves. The observer checked both troops and buildings. Its simulation
trace matched the original for 55,110 samples. The same enemy can
appear in many checks.

| Check | Observations | Strength changed | Old too high | Old too low | Crossed a threshold |
|---|---:|---:|---:|---:|---:|
| Launch | 1,883 | 390 | 330 | 60 | 1 |
| Battle | 324 | 151 | 122 | 29 | 3 |

At launch the army at home must be worth at least twice the estimate.
In combat, retreat takes two consecutive readings above 150% of the
attacking group's strength, or a loss of at least 20% over five
intervals with enemy strength at least half of ours. Other reasons
for withdrawal can still apply. Two battle checks on 1045 crossed the
half-strength threshold and one on 1059 crossed 150%. None changed
the order. On 1059 attrition already called for withdrawal.

On 1062 at 81m39s, [seven visible Horsemen](results/classic_pressure_horsemen.csv)
had 1,150 HP between them. Each had 17 attack and Classic's Horsemen
had 21. The 4,600-point difference brought the enemy estimate from
28,614 to 24,014. The available 54,588 now cleared the threshold.
A [replay](results/classic_pressure_sightboth.csv) sent 23 soldiers. The
original sent 24 just 10.26 seconds later.

The [earlier attack](results/classic_pressure_sightboth_groups.csv) destroyed
ten finished buildings against zero but lost ten soldiers against five.
The [longer replay](results/classic_pressure_deepsight.csv) reached 150 minutes
both ways. The earlier attack's side finished with two more citizen
combat deaths, twelve fewer soldier deaths, six more workers, one
more soldier and 5,725 extra deposits. Military exchange improved by
2,230 resources. There was [only one town attack](results/classic_pressure_deepsight_groups.csv)
per side of this comparison. Other fights also contribute to the totals.

## Full games

With the [upgrade and militia rules](CLASSIC_MILITIA_COUNTS.md#both-changes-together)
in both versions, we ran [16 fresh Classic pairs](results/classic_pressure_seenguard.csv)
from Prehistoric. Twenty launch reports and three withdrawal reports
printed a different estimate. **All 16 simulation traces were identical**,
including three wins, four losses and nine time limits. Twelve reached
Bronze in each version. Both had 1,277 citizen combat deaths, 2,426
soldier losses, 1,526 workers, 583 soldiers, 1,294,473 deposits and
the [same spending](results/classic_pressure_seenguard_spend.csv).
We kept the correction because Classic has the information to make
this comparison accurately. The games give no evidence of more wins.

## Reproduction

Use the setup, Bash functions and `towncall` and `steel` controls in
[the militia study](CLASSIC_MILITIA_COUNTS.md#reproduction), including
its second set of 16 starts. Rebuild the overlays at this revision.
The [reader](../../tools/classic_ai/pilots/recovery/enemy_power.py)
checks the entire sampled replay against the source up to each cutoff.
The `weapons` audit for full games permits only the chosen seat's
printed enemy strength and the corresponding integer ratio to differ
on identical ticks. It checks the orders and all other fields too.

```bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
export EE_AI_EXP=deposits,spending
exe=$bin/ee-sim-21cd0102dd
group_base 87e1cd9885
towns=$work/towncall
steel=$work/steel
branch45 "$towns" shots enemywatch '1045 1 99' '1053 2 82' '1051 2 140' '1056 1 150' '1043 2 150' '1046 1 144'
branch45 "$steel" steelshots enemywatch '1057 1 71' '1059 2 117' '1065 2 74' '1062 2 93' '1069 2 82' '1072 2 122'
branch45 "$steel" sightfix sightunitwatch '1062 2 83'
python3 -I "$p/enemy_power.py" sight "$work/shots/enemywatch/"{1045,1053,1051,1056,1043,1046} >"$work/gunsight.csv"
python3 -I "$p/enemy_power.py" sight "$work/steelshots/enemywatch/"{1057,1059,1065,1062,1069,1072} >"$work/fieldguns.csv"
python3 -I "$p/enemy_power.py" weapons "$work/sightfix/sightunitwatch/1062" >"$work/horsemen.csv"
branch45 "$towns" sightfix sightboth '1045 1 99'
branch45 "$steel" sightfix sightboth '1059 2 117' '1062 2 93'
branch45 "$steel" deepeye sightboth '1062 2 150'
town_score() {
    local label=$1 dir=$2 tag=$3 n
    shift 3
    local -a cases=()
    for n in "$@"; do cases+=(--trial "$tag" "$work/$dir/$tag/$n"); done
    python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${cases[@]}" >"$work/$label.csv"
    python3 -I "$p/raid_parties.py" --pushes --returns "${cases[@]}" >"$work/${label}_groups.csv"
}
town_score sightboth sightfix sightboth 1045 1059 1062
town_score deepsight deepeye sightboth 1062
group_base 258c8fd9c8
blades=$work/blades
pairs=(--label seenguard --audit-army weapons --module army.lua)
for n in {1073..1088}; do
    seat=$((1 + (n % 4) / 2))
    play_pressure "$blades" selfplan "$n" "$seat" 9000 3600000
    play_pressure "$blades" seenguard "$n" "$seat" 9000
    cmp "$blades/"{selfplan,seenguard}/"$n/ticks"
    pairs+=(--pair "$blades/selfplan/$n" "$blades/seenguard/$n")
done
python3 -I "$p/granary_pairs.py" --balances "${pairs[@]}" --positions "$work/seenguard.csv"
python3 -I "$p/matched_spending.py" "${pairs[@]}" >"$work/seenguard_spend.csv"
for name in gunsight fieldguns horsemen sightboth{,_groups} deepsight{,_groups} seenguard{,_spend}; do
    cmp "$work/$name.csv" "docs/Ai/results/classic_pressure_$name.csv"
done
python3 -I "$p/enemy_power_tests.py"
lua "$p/enemy_power_tests.lua" "$work/scripts/seenguard/classic_lua/army.lua"
```
