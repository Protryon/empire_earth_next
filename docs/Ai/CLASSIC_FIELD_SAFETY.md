# Which Granaries will actually receive food?

Classic scores sites by the number of farms that fit. When a worker
chooses a field, [the economy](../../data/ai/classic_lua/resource.lua)
also checks recent losses and enemy influence. On 988 P2
[after the fishing change](CLASSIC_FISHING_SEAS.md), Classic paid
for a Granary at (50,66) at 71:10 and planted eight fields.
[Through minute 110](results/classic_pressure_netbase_stores.csv) nobody
delivered any food there.

## Checking the fields before building

The [observer](../../tools/classic_ai/pilots/recovery/netlook.patch)
checks the eight possible positions at offsets of two tiles, matching
[the farm slots](../../crates/ee_sim/src/units/searches/uu_tiles.rs). It reports
recent danger first, then enemy influence. On a small site some
of these positions will never become farms. Counting all eight is
a conservative way to test whether any position can be used now.

The [reader](../../tools/classic_ai/pilots/recovery/field_safety.py) pairs
a normal placement and a foundation by time, coordinates and seat. It
checks the observer against the original simulation at every recorded
tick. It counts deposits at the resulting building. A Granary receiving
no food can still have workers who carry food elsewhere. A later building
also has less time to receive food.

We picked six other positions with large Granaries that received no
food for at least 15 minutes. On [these seven maps](results/classic_pressure_fieldchecks.csv)
the 24,820 simulation checks matched. All 59 placements had foundations.

| At the decision | Sites | Zero food through cutoff | Zero in first five minutes / sites with five minutes |
|---|---:|---:|---:|
| All eight positions show enemy influence, none marked recent | 16 | 11 | 13 / 16 |
| Enemy influence at center, other cases | 10 | 7 | 7 / 7 |
| No enemy influence at center | 33 | 3 | 5 / 31 |

The seven replays were selected for trouble. These proportions should
not be used to estimate the chance of a failed Granary on a random map.

## Same town, different placement

From minute 65 on 988 P2, rejecting a center under enemy influence
chose (63,93) with five fields instead. It received [1,680 food](results/classic_pressure_netsafe_stores.csv)
through minute 110. Giving the builder a second search in five-tile bands
when the ordinary search failed picked the same site. It received
[1,815 food](results/classic_pressure_netring_stores.csv) in that game.

| [Change through minute 110](results/classic_pressure_netfocus.csv) | Food deposited | All deposits | Citizen combat deaths | Workers left | Soldiers left |
|---|---:|---:|---:|---:|---:|
| Check center | +831 | −3,423 | −2 | +20 | +6 |
| Also search bands | +8,115 | +5,601 | 0 | +38 | +22 |

### Six other replays

Start at minute 45. The ends were minute 93 on 982 P2, 95 on
994 P1, 98 on 995 P1, 105 on 1000 P2, 103 on 1002 P2 and 99
on 1003 P1. Each comparison stops at the last shared sample.
These are changes from the same controls. A higher military
exchange means more enemy military replacement cost relative to
our own. The food and deposit columns count deliveries.

| Rule | Food | All deposits | Citizen combat deaths | Workers left | Soldiers left | Military exchange |
|---|---:|---:|---:|---:|---:|---:|
| [Check center](results/classic_pressure_plotflow.csv) | +8,057 | +4,540 | +37 | −36 | 0 | −8,025 |
| Also search bands | +13,825 | +7,882 | +81 | +29 | −30 | +145 |
| [Check center and all eight positions, search bands](results/classic_pressure_plotnext.csv) | +14,270 | +12,234 | −4 | +72 | −19 | −3,085 |
| Check center, search tighter near town first | +13,087 | +12,961 | +34 | +110 | +31 | −6,050 |
| [Check all positions and search near town first](results/classic_pressure_plotboth.csv) | +10,475 | +5,509 | +33 | +71 | −36 | −6,460 |
| [All positions, extra searches only after an actual rejection](results/classic_pressure_plotclear.csv) | +14,270 | +12,234 | −4 | +72 | −19 | −3,085 |

The last rule respects the shared site search budget and keeps the
existing rule for emergency Granaries. It checks enemy influence
independently of any recent loss. A field marked recent by the observer
can also be inside enemy influence.

## Complete games from Prehistoric

In each pair the tested player started with the [fishing fix](CLASSIC_FISHING_SEAS.md)
on top of the relevant control. The other seat kept its original script. Only the tested builder changed between runs.
The games use Low resources, random civilizations and a 150 minute limit.

| Rule | Change in wins / losses | Food | All deposits | Citizen combat deaths | Workers left | Soldiers left | Military exchange |
|---|---:|---:|---:|---:|---:|---:|---:|
| [Four starts, check all eight](results/classic_pressure_netshelter.csv) | +1 / 0 | +12,913 | +26,752 | −35 | +72 | +118 | +10,770 |
| [Four starts, search near town first](results/classic_pressure_nethome.csv) | 0 / 0 | +33,675 | +51,973 | −18 | +124 | +41 | −2,730 |
| [Sixteen starts, limit extra searches](results/classic_pressure_fieldsreef.csv) | 0 / 0 | +9,909 | −1,995 | +217 | −43 | +31 | +1,115 |

The four were 988 P2, 987 P2, 979 P1 and 982 P1. The new win was
on 982. The sixteen were 993 through 1008 with the assigned seats
from [the large raid study](CLASSIC_LARGE_RAIDS.md). Seven changed.
On 1002 a loss became a draw at the limit and on 997 a draw at the
limit became a loss. The sixteen have different shared end times
from those in the earlier fishing comparison.

The extra citizen losses on 997 alone were 228. The other 15 saved
11 combined. At 49:26.901 the new rule changed the order of two
buildings. In the original, Classic picked (23,53) then (35,71).
Both sites still went up six seconds apart. Later the changed town
lost its miners, while food and wood kept coming in. At minute 100
it had 8,738 food, 3,645 wood, 16 gold, 21 iron and six soldiers.
This does not establish that the extra farming killed those citizens.

### Home and outposts

On 997 keeping the first three placements still changed the fourth
at 56:45. The first two tests used the same six replays through
minute 90 on 997 P1, 95 on 1005 P1, 103 on 1002 P2, 101 on 1001 P1,
98 on 995 P1 and 99 on 1003 P1. The third ran through minute 118
on 997 P1, 112 on 1005 P1 and 1001 P1, 125 on 1007 P2, 121 on 1008 P1
and 108 on 993 P1.

| Exception to the eight-position check | Food | Citizen combat deaths | Workers left | Soldiers left |
|---|---:|---:|---:|---:|
| [Within 12 tiles of town](results/classic_pressure_corefields.csv) | +6,009 | +173 | −130 | +4 |
| Until the first finished Granary | +4,844 | +135 | −95 | +3 |
| [While the town itself is under enemy influence](results/classic_pressure_cityfields.csv) | −1,708 | +171 | −46 | −32 |

## Buildings and moving armies

Classic's ordinary [influence check](../../crates/ee_sim/src/ai/units_world.rs)
can flag an enemy the player has never seen. Separately we checked
the armed enemies in the AI's own memory in the nine regions around
the center on these maps. A remembered building may have been destroyed
outside view. A mobile unit can move away before the fields open.
These are clues about how long the site may stay closed.
The table counts 107 foundations. One more decision on 1008 had
no matching Granary in the log.

| [Thirteen observers](results/classic_pressure_fieldthreats.csv), 48,588 matching simulation checks | Sites | Received no food |
|---|---:|---:|
| No influence at center | 60 | 5 |
| Influence and a remembered armed building | 9 | 8 |
| Influence and remembered armed units without such a building | 33 | 15 |
| Influence without a matching remembered enemy | 5 | 3 |

The 988 site had one known armed building in that area. On 997 the
first and fourth sites had 14 and 32 remembered armed units, respectively,
with no such building. This suggests checking for a fixed threat
before moving a Granary away from its original site.

## Default rule

Try another site when **all three conditions** hold.

1. Enemy influence covers the center.
2. Classic remembers an armed building in the center's region or
   one of the eight neighboring regions.
3. Enemy influence also covers all eight possible farm positions.

When a rejection leaves the builder with no site after the ordinary
search, look in five-tile bands inside the claim. Stop at seven or
more fields or when the shared search budget runs out. Keep the
existing worker safety rules and the separate emergency site search.
The builder cannot know how the battle will turn out. It uses the
same influence checks as the rest of the economy plus its own memory.
The regional test uses nine-tile cells. The fixed building need not be
the source of the current influence.

In [six replays](results/classic_pressure_fieldfixed.csv) this added 3,940 food
and cost three citizen deaths. The 997 replay preserved the original
fight. In [a complete game on 988](results/classic_pressure_netfixed.csv)
the new town deposited 7,008 more food and lost 14 fewer citizens.
On [five more starts](results/classic_pressure_staticreef.csv) it saved
63 citizens. We also repeated [994 and 995 as P1](results/classic_pressure_staticsecond.csv)
because the original assigned player on each was P2. Those towns
lost 60 extra citizens. On 994 the old town reached Bronze at 86:20
and the new one stayed in Copper. All eight hit the time limit.
Together they gained 12,326 in deposits, lost 17 fewer citizens
and ended with 26 fewer workers and 32 more soldiers. They lost
140 more soldiers and the exchange worsened by 13,740.

### Final check on 16 different maps

Use the shipped fishing and defence policies on **both sides**.
The [controls and candidates](results/classic_pressure_staticfull.csv) start
in Prehistoric on 1009 through 1024. Select P1 on remainders 0
and 1 modulo four, P2 otherwise. The builder alone changes on that
side. All 107,258 checks after the 16 control saves matched.
The [spending report](results/classic_pressure_staticfull_spend.csv) and
[site report](results/classic_pressure_staticfull_sites.csv) use the shared
window for each pair. Count large Granaries as at least seven farms.
For the no-delivery measure require at least 15 minutes from the
placement to the common cutoff and count all deliveries until then.

| Metric | Original | Fixed threat check |
|---|---:|---:|
| Wins / losses / time limits | 0 / 4 / 12 | 0 / 3 / 13 |
| Reached Bronze | 11 | 12 |
| Granaries with at least 15 minutes | 139 | 132 |
| Of these, never received food | 18 | 11 |
| Of these, large and never received food | 7 | 2 |
| Food deposited | 624,553 | 625,945 |
| All deposits | 1,489,230 | 1,506,365 |
| Citizen combat deaths | 1,518 | 1,480 |
| Soldier deaths | 2,972 | 2,983 |
| Workers left | 1,612 | 1,681 |
| Soldiers left | 832 | 802 |
| Military exchange | −7,975 | −5,560 |

Three games changed. On 1024 P1 the original town lost at minute 140.
The new one reached Bronze at minute 112 and lasted to the limit.
At their shared cutoff it had 51 workers and seven soldiers, up from
two workers and no soldiers. This one game accounts for all the net
survival gain. On 1015 the army shrank from 78 to 42 and the enemy
deposited 17,587 more. On 1016 the town had 27 more workers and
advanced an extra age. The evidence for moving sites near armed
buildings is stronger than the evidence for a general combat benefit.

Keep the fixed threat check. The broader rule also cut the number
of [unused large sites](results/classic_pressure_fieldsreef_sites.csv) from
15 to two on the earlier 16, but it moved sites in the middle of
transient raids. The more selective rule directly addresses the bad
placements while keeping the town's preferred building order in
those fights.

The [Lua checks](../../tools/classic_ai/pilots/recovery/field_safety_tests.lua)
cover threat memory with and without current influence, the edge of a
region, partial coverage, old site responses and the shared search
limit. Pass the builder path followed by `fixed` for the default
or `all` for the earlier `plotclear` test.

## Reproduction

Use Bash with the [frozen runner and helpers](CLASSIC_EARLY_RESPONSE.md#reproduction).
Keep the [original games](CLASSIC_LARGE_RAIDS.md#reproduction) in `firs`
and `reef`, and the [fishing games and sea_score](CLASSIC_FISHING_SEAS.md#reproduction).
Prepare the overlays at the revision containing these trials. The local
runner checks a save against the uninterrupted game. The field observers
also require the instrumented game to match the original after the save.

```bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
export EE_AI_EXP=deposits,spending
field_starts() {
    local group=$1 tags=$2 tag n seat spec stop src
    shift 2
    for spec in "$@"; do
        read -r n seat stop <<<"$spec"
        if (( n == 982 )); then
            group_base 17d6711a3e
            exe=$bin/ee-sim-013c27381a
            src=$firs
        else
            group_base 47154a0c78
            exe=$bin/ee-sim-47154a0c78
            src=$reef
        fi
        for tag in $tags; do
            alert_branch "$src/selfplan/$n" "$work/$group/$tag/$n" "$tag" "$seat" 2700000 "$((stop*60))"
        done
    done
}
field_score() {
    local label=$1 group=$2 tags=$3 tag n
    shift 3
    local -a trials=()
    if [[ $label == fieldfixed ]]; then trials+=(--trial netfixed "$work/netfields/netfixed/988"); fi
    for n in "$@"; do
        for tag in $tags; do trials+=(--trial "$tag" "$work/$group/$tag/$n"); done
    done
    python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing \
        "${trials[@]}" >"$work/$label.csv"
}
group_base 17d6711a3e
exe=$bin/ee-sim-013c27381a
play_pressure "$work/netsave" fishsea 988 2 9000 3900000
for tag in netlook netwatch netsafe netring netfixed; do
    stop=6600
    if [[ $tag == netlook || $tag == netwatch ]]; then stop=5700; fi
    out=$work/netfields/$tag/988
    mkdir -p "$(dirname "$out")"
    python3 -I "$runner/tools/classic_ai/local_trial.py" "$out" --exe "$exe" \
        --source "$work/netsave/fishsea/988" --candidate-seat 2 --incumbent "$base" \
        --control "$work/scripts/fishsea/classic_lua" --candidate "$work/scripts/$tag/classic_lua" \
        --at-ms 3900000 --until-seconds "$stop"
done
field_score netfocus netfields 'netsafe netring' 988
for tag in netbase netsafe netring; do
    d=$work/netfields/$tag/988
    if [[ $tag == netbase ]]; then d=$work/netsave/fishsea/988/resume-3900000; fi
    python3 -I tools/classic_ai/supply.py "$d/game.log" --stores --player 2 \
        --through-ms 6600146 >"$work/${tag}_stores.csv"
done
runs=$work/fishplay
for tag in netshelter nethome; do
    for n in 988 987 979 982; do
        seat=1
        if (( n >= 987 )); then seat=2; fi
        play_pressure "$runs" "$tag" "$n" "$seat" 9000
    done
    sea_score "$tag" "$tag" "$runs/fishsea" "$runs/$tag" build "${tag}_sites" 988 987 979 982
done
play_pressure "$runs" netfixed 988 2 9000
sea_score netfixed netfixed "$runs/fishsea" "$runs/netfixed" build netfixed_sites 988
field_starts gateplot 'plotwatch plotsafe plotring plotclosed plotinner plotboth plotclear' \
    '982 2 93' '994 1 95' '995 1 98' '1000 2 105' '1002 2 103' '1003 1 99'
field_starts homefields 'plotcore plotfirst' \
    '997 1 90' '1005 1 95' '1002 2 103' '1001 1 101' '995 1 98' '1003 1 99'
field_starts townfields 'centerwatch plotquiet' \
    '997 1 118' '1005 1 112' '1001 1 112' '1007 2 125' '1008 1 121' '993 1 108'
field_starts fieldwhat fieldwatch \
    '982 2 93' '994 1 95' '995 1 98' '1000 2 105' '1002 2 103' '1003 1 99' \
    '997 1 95' '1001 1 101' '1005 1 95' '1007 2 112' '993 1 100' '1008 1 105'
field_starts fixedplots plotfixed '994 1 95' '995 1 98' '997 1 95' '1001 1 101' '1007 2 112'
maps=(982 994 995 1000 1002 1003)
field_score plotflow gateplot 'plotsafe plotring' "${maps[@]}"
field_score plotnext gateplot 'plotclosed plotinner' "${maps[@]}"
field_score plotboth gateplot plotboth "${maps[@]}"
field_score plotclear gateplot plotclear "${maps[@]}"
field_score corefields homefields 'plotcore plotfirst' 997 1005 1002 1001 995 1003
field_score cityfields townfields plotquiet 997 1005 1001 1007 1008 993
field_score fieldfixed fixedplots plotfixed 994 995 997 1001 1007
python3 -I "$p/field_safety.py" "$work/netfields/netlook/988" \
    "$work/gateplot/plotwatch/"{982,994,995,1000,1002,1003} >"$work/fieldchecks.csv"
python3 -I "$p/field_safety.py" --threats "$work/netfields/netwatch/988" \
    "$work/fieldwhat/fieldwatch/"{982,994,995,1000,1002,1003,997,1001,1005,1007,993,1008} >"$work/fieldthreats.csv"
group_base 47154a0c78
exe=$bin/ee-sim-47154a0c78
for n in {993..1008}; do play_pressure "$reef" netclear "$n" "$((1 + (n % 4) / 2))" 9000; done
sea_score fieldsreef netclear "$reef/fishsea" "$reef/netclear" build fieldsreef_sites {993..1008}
for n in 993 994 995 1001 1007; do play_pressure "$reef" netfixed "$n" "$((1 + (n % 4) / 2))" 9000; done
sea_score staticreef netfixed "$reef/fishsea" "$reef/netfixed" build staticreef_sites 993 994 995 1001 1007
for n in 994 995; do
    for tag in fishsea netfixed; do play_pressure "$work/plotother" "$tag" "$n" 1 9000; done
done
sea_score staticsecond netfixed "$work/plotother/fishsea" "$work/plotother/netfixed" build staticsecond_sites 994 995
group_base eff284910c
exe=$bin/ee-sim-21cd0102dd
cohort=$work/cohort
for n in {1009..1024}; do
    seat=$((1 + (n % 4) / 2))
    play_pressure "$cohort" selfplan "$n" "$seat" 9000 2700000
    play_pressure "$cohort" plotfixed "$n" "$seat" 9000
done
sea_score staticfull plotfixed "$cohort/selfplan" "$cohort/plotfixed" build staticfull_sites {1009..1024}
for name in fieldchecks netfocus {netbase,netsafe,netring}_stores plotflow plotnext plotboth plotclear \
    corefields cityfields fieldthreats fieldfixed \
    {netshelter,nethome,fieldsreef,netfixed,staticreef,staticsecond,staticfull}{,_sites,_spend}; do
    cmp "$work/$name.csv" "docs/Ai/results/classic_pressure_$name.csv"
done
python3 -I "$p/field_safety_tests.py"
```
