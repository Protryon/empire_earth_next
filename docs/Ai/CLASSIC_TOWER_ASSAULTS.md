# Can Classic take the nearest tower first?

When Classic finds a town, it prices the whole army it remembers
plus all known armed buildings within 30 tiles of the destination.
The first tower may be far from most of those defenses. We tried
taking it with a superior army and checked which siege weapons
could actually take part. All changes here remain experiments.

## Deciding to attack

From Bronze on, we looked at job-based economies with a lead of
at least two epochs, a known enemy town and no reported local
threat. The existing check had held the army back despite having
at least twice the strength of the remembered enemy troops. The
usual citizen and home reserve conditions still applied.

The [observer](../../tools/classic_ai/pilots/recovery/fronttowerwatch.patch)
took the nearest known tower on our side of the enemy town,
checked reachability and counted any other armed buildings covering
its position within their range plus two tiles. We used the actual
HP times attack of the 20 to 48 soldiers who could leave. We kept
the original estimate for troops and the quarter weight for armed
buildings. The tower became the initial destination. The group could
still change targets and attack other buildings along the way.

| Across [six maps](results/classic_pressure_outerguns.csv) and [four more](results/classic_pressure_steeldoors.csv) | Checks |
|---|---:|
| Valid initial targets | 737 |
| No raid out, uncovered tower, at least twice the local opposition | 35 |
| No raid out, up to two other defenses covering it, at least triple the local opposition | 132 |
| Proposed party included a Samson or a class marked siege or artillery | 0 |

These were repeated looks at the same positions. The two sets of
observer traces matched 40,608 and 29,434 simulation samples.
The first attack rule kept the usual zero limit for coverage of
later targets. The second allowed the same number of overlapping
defenses as at the original tower. Neither ordered a unit to focus
the tower itself.

## Results

Each entry below compares a changed seat to its original replay
through the earlier cutoff. The soldier and worker counts are totals
at that time. Military exchange values only the resources spent on
the soldiers lost by both sides. It excludes economic damage.

| Saved positions | Citizen combat deaths | Workers | Soldiers | Soldiers lost | Deposits | Enemy deposits | Military exchange |
|---|---:|---:|---:|---:|---:|---:|---:|
| [Uncovered, two maps](results/classic_pressure_frontsolo.csv) | +4 | +5 | +1 | −13 | −113 | −1,804 | +705 |
| [Triple strength, four](results/classic_pressure_frontstrong.csv) | −3 | +6 | −27 | +46 | +1,581 | −577 | −3,690 |
| [Triple strength, three others](results/classic_pressure_frontmore.csv) | +1 | 0 | −27 | −23 | +1,131 | +3,795 | +1,265 |
| [Withdraw sooner, four](results/classic_pressure_frontwary.csv) | +2 | −3 | +47 | +13 | +2,048 | +2,486 | +4,190 |
| [Triple strength with newer Classic, three](results/classic_pressure_guardfront.csv) | −1 | −6 | +30 | −49 | −936 | −11,427 | +1,535 |

On 1061, [five town attacks](results/classic_pressure_frontmore_groups.csv)
took down 59 finished buildings. The original sent one party and
took down eight. Yet the opponent ended with 49 workers compared
with nine. On 1046, the [first extra attack](results/classic_pressure_frontstrong_groups.csv)
took down 21 finished buildings and lost 17 soldiers. Losses after
withdrawal are separate in these reports. Other tables follow the
[uncovered targets](results/classic_pressure_frontsolo_groups.csv),
[early withdrawals](results/classic_pressure_frontwary_groups.csv) and
[newer Classic](results/classic_pressure_guardfront_groups.csv).

We extended the first four triple-strength tests to
[210 minutes from Prehistoric](results/classic_pressure_stronglong.csv).
Two original wins became three. On 1046 the new attack won after
195 minutes where the opponent otherwise survived. On 1043 it
won almost 14 minutes earlier, on 1041 over 15 minutes later.
At matched times, the army lost 118 more soldiers and seven fewer
citizens and military exchange fell by 9,680. See the
[spending](results/classic_pressure_stronglong_spend.csv),
[raids](results/classic_pressure_stronglong_raid_parties.csv) and
[town attacks](results/classic_pressure_stronglong_returns.csv).

The [earlier withdrawal](results/classic_pressure_warylong.csv) used 80%
remaining group strength in place of 60% for these extra attacks.
Over 210 minutes it failed to win 1046, delayed the win on 1041
by nearly 24 minutes and [cost](results/classic_pressure_warylong_spend.csv)
61 extra soldier losses over three games against the original.

After the upgrade and militia changes, [three complete games](results/classic_pressure_guardgame.csv)
cut off at 150 minutes gave two faster wins and a timeout where
Classic had won 1073 at 137 minutes. The enemy on that map still
had nine workers and no soldiers at the limit. The
[spending records](results/classic_pressure_guardgame_spend.csv) cover
only the matched window. These are selected opportunities, including
three maps the original won. They do not estimate the general win rate.

## Getting siege weapons to the fight

In [91 samples on four maps](results/classic_pressure_foundries.csv) Classic
had no siege or artillery units. It had idle factories 78 times
and outstanding requests for such units alongside idle factories
25 times. In [134 other samples](results/classic_pressure_steelshops.csv)
it had at least one siege or artillery unit 53 times and a ranged
siege piece 47 times. None reached the proposed assault rosters.

We checked [108 quoted prices](results/classic_pressure_gunbills.csv) for
ranged siege classes in the first four maps. At 94 checks a producer
had an empty queue. The stock at the start of that planning step
covered 60 of those quotes, but only nine left the normal age reserve
intact. This is price arithmetic. The queue, actual cash after other
orders, exceptions to reserving and the final training decision are
separate.

Asking for [one affordable ranged piece per age](results/classic_pressure_frontgun.csv)
with an idle factory and no existing or pending piece changed only
1051. Orders for a Catapult and a Basilisk Cannon both succeeded.
The Catapult died to a Phalanx while moving. The army missed
[both town attacks](results/classic_pressure_frontgun_groups.csv) by the
cutoff at 141 minutes. The exchange fell by 7,695 while the
opponent deposited 6,412 less.

### Ranged fire

The existing [siege tactic](../../data/ai/lib/tactics.lua) handles
groups with the `attack` task when enabled. Town attacks use
`push`. In a pilot we passed the town group to this tactic using
a temporary attack record, only while the group had a ranged
weapon at launch. We kept recruitment unchanged.

In five [matched replays](results/classic_pressure_shelling.csv),
[two of ten parties](results/classic_pressure_shelling_groups.csv)
launched with a ranged weapon. On 1082, one Catapult in a group of
21 selected four guard towers. The [target log](results/classic_pressure_shelltargets.csv)
pairs completed towers with the same ID, type and tile across replays.
All four fell on both sides of the comparison. The last fell 22.629
seconds sooner with the tactic. The same attacker delivered the last
hit on all four in the trial. On 1051, one of three owned pieces
joined the last attack. The first targeted tower fell 8.151 seconds
sooner and the second was still unconfirmed at the cutoff. These
tests support getting siege weapons to a suitable firing position
when present. They give little information on building larger armies
or finishing a town.

## Reproduction

Use the [visible weapon study setup and functions](CLASSIC_VISIBLE_WEAPONS.md#reproduction)
with the original `towncall`, `steel` and `blades` controls. The first
two sets use the Classic from `87e1cd9885`. The third uses `258c8fd9c8`.
The same Classic opponent and civilizations play both sides of a pair.
Build all overlays from this revision.

```bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
export EE_AI_EXP=deposits,spending
exe=$bin/ee-sim-21cd0102dd
towns=$work/towncall
steel=$work/steel
blades=$work/blades
group_base 87e1cd9885
front=('1056 1 150' '1051 2 141' '1046 1 144' '1043 2 150' '1041 2 115' '1054 2 148')
late=('1058 2 150' '1061 2 149' '1063 1 150' '1067 2 150')
branch45 "$towns" fronts fronttowerwatch "${front[@]}"
branch45 "$towns" fronts 'frontshopwatch frontbillwatch frontgun' "${front[@]:0:4}"
branch45 "$towns" fronts frontsolo "${front[@]:4:2}"
branch45 "$towns" fronts frontstrong "${front[@]:1:5}"
branch45 "$towns" fronts frontwary "${front[1]}" "${front[2]}" "${front[4]}"
branch45 "$steel" steelposts frontshopwatch "${late[@]}"
branch45 "$steel" steelposts frontstrong "${late[@]:1:2}"
branch45 "$steel" steelposts frontwary "${late[1]}"
python3 -I "$p/enemy_power.py" edge "$work/fronts/fronttowerwatch/"{1056,1051,1046,1043,1041,1054} >"$work/outerguns.csv"
python3 -I "$p/enemy_power.py" stock "$work/fronts/frontshopwatch/"{1056,1051,1046,1043} >"$work/foundries.csv"
python3 -I "$p/enemy_power.py" prices "$work/fronts/frontbillwatch/"{1056,1051,1046,1043} >"$work/gunbills.csv"
python3 -I "$p/enemy_power.py" edge "$work/steelposts/frontshopwatch/"{1058,1061,1063,1067} >"$work/steeldoors.csv"
python3 -I "$p/enemy_power.py" stock "$work/steelposts/frontshopwatch/"{1058,1061,1063,1067} >"$work/steelshops.csv"
town_score frontsolo fronts frontsolo 1041 1054
town_score frontstrong fronts frontstrong 1051 1046 1043 1041
town_score frontgun fronts frontgun 1056 1051 1046 1043
assault_score() {
    local label=$1 folder tag n item
    shift
    local -a cases=()
    for item in "$@"; do
        read -r folder tag n <<<"$item"
        cases+=(--trial "$tag" "$work/$folder/$tag/$n")
    done
    python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${cases[@]}" >"$work/$label.csv"
    python3 -I "$p/raid_parties.py" --pushes --returns "${cases[@]}" >"$work/${label}_groups.csv"
}
assault_score frontmore 'fronts frontstrong 1054' 'steelposts frontstrong 1061' 'steelposts frontstrong 1063'
assault_score frontwary 'fronts frontwary 1051' 'fronts frontwary 1046' 'fronts frontwary 1041' 'steelposts frontwary 1061'
long=$work/siege210
for n in 1051 1046 1043 1041; do
    seat=2
    if ((n == 1046)); then seat=1; fi
    for tag in selfplan frontstrong frontwary; do
        if [[ $n == 1043 && $tag == frontwary ]]; then continue; fi
        play_pressure "$long" "$tag" "$n" "$seat" 12600
    done
done
sea_score stronglong frontstrong "$long/selfplan" "$long/frontstrong" army "" 1051 1046 1043 1041
sea_score warylong frontwary "$long/selfplan" "$long/frontwary" army "" 1051 1046 1041
python3 -I "$p/raid_parties.py" --scores "$work/stronglong.csv" "$long/selfplan" "$long/frontstrong" >"$work/stronglong_raid_parties.csv"
python3 -I "$p/raid_parties.py" --pushes --returns --scores "$work/stronglong.csv" "$long/selfplan" "$long/frontstrong" >"$work/stronglong_returns.csv"
branch45 "$towns" shells pushguns '1051 2 150'
branch45 "$steel" shells pushguns '1061 2 150'
group_base 258c8fd9c8
branch60() {
    local from=$1 group=$2 tags=$3 tag spec n seat stop
    shift 3
    for spec in "$@"; do
        read -r n seat stop <<<"$spec"
        for tag in $tags; do
            alert_branch "$from/selfplan/$n" "$work/$group/$tag/$n" "$tag" "$seat" 3600000 "$((stop*60))"
        done
    done
}
branch60 "$blades" bladedoor guardfront '1073 1 136' '1079 2 121' '1087 2 145'
town_score guardfront bladedoor guardfront 1073 1079 1087
for n in 1073 1079 1087; do play_pressure "$blades" guardfront "$n" "$((1+(n%4)/2))" 9000; done
sea_score guardgame guardfront "$blades/selfplan" "$blades/guardfront" army "" 1073 1079 1087
branch60 "$blades" shells bladeguns '1073 1 136' '1082 1 115' '1084 2 140'
assault_score shelling 'shells pushguns 1051' 'shells pushguns 1061' 'shells bladeguns 1073' 'shells bladeguns 1082' 'shells bladeguns 1084'
python3 -I "$p/siege_targets.py" "$work/shells/pushguns/"{1051,1061} "$work/shells/bladeguns/"{1073,1082,1084} >"$work/shelltargets.csv"
for name in outerguns steeldoors foundries steelshops gunbills front{solo,strong,more,wary,gun}{,_groups} \
    stronglong{,_spend,_raid_parties,_returns} warylong{,_spend} guardfront{,_groups} guardgame{,_spend} shelling{,_groups} shelltargets; do
    cmp "$work/$name.csv" "docs/Ai/results/classic_pressure_$name.csv"
done
python3 -I "$p/enemy_power_tests.py"
python3 -I "$p/siege_targets_tests.py"
```
