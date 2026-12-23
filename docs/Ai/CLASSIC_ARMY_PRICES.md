# When to buy attack or hit points

Classic already tries to improve the unit classes it selects for a group.
The engine can quote zero for an attribute the class cannot improve. If
the purchase fails on its first try, the planner used to leave that choice
empty. Classic now gives a sufficiently large force one more chance to get
a first level of attack or hit points. Original purchases, including any
free levels the engine accepts, have priority.

## What the army actually buys

I replayed five games from minute 45 and logged every successful purchase
from Copper on. The [14 receipts](results/classic_pressure_gearprices.csv) cost
1,994 in total. Each spent at least one resource that ended below the
requested age reserve. On 1014, seat 2 at 81m46s, three Spearmen got
one level of attack and two of hit points. That cost 240 food and 240
iron. The last charge left 721 iron against a target of 1,320.

I tried protecting the full advance reserve on every purchase, then
only for classes with fewer than four troops. Both got 1014 to Bronze
at 89m59s, where it previously stayed in Copper through minute 107.
Both also lost 13 more citizens there and ended with 16 fewer soldiers.
On 1013 an advance at 110m12s disappeared in both replays.

The next [six games](results/classic_pressure_gearoffers.csv) included failed
orders. Of 30 refusals, 26 carried a zero price. The 24 approvals
cost 3,176 and all drew on an advance resource. In [six more](results/classic_pressure_gearfield.csv),
39 of 51 refusals carried a zero price. The other 11 orders succeeded.
These observers matched 23,557 and 23,416 saved simulation samples
respectively. A price on the request alone cannot tell us what was bought.

## Small comparisons

Each row sums changes from the same saved position to the same cutoff
for each game. Deaths count citizens killed in combat. Workers and
soldiers are the numbers still in play. Exchange is enemy military
losses minus our military losses at replacement prices.

| Purchase rule | Games | Deaths | Workers | Soldiers | Deposits | Exchange |
|---|---:|---:|---:|---:|---:|---:|
| [Hold the full age reserve](results/classic_pressure_gearspend.csv) | 5 | −8 | +14 | −36 | +1,423 | −2,095 |
| [Hold for classes smaller than four](results/classic_pressure_gearspend.csv) | 5 | −28 | +11 | −32 | +2,634 | −360 |
| [Replace an empty choice at eight troops](results/classic_pressure_gearchoice.csv) | 6 | −13 | +64 | +68 | +6,153 | +7,495 |
| [Same at four troops](results/classic_pressure_gearchoice.csv) | 6 | −14 | +63 | +53 | +4,558 | +6,760 |
| [Eight troops on six other maps](results/classic_pressure_geartrial.csv) | 6 | −4 | −11 | −127 | −1,235 | −2,315 |
| [Limit the price to 15% of the force](results/classic_pressure_gearyield.csv) | 7 | −6 | +48 | +17 | +10,469 | +10,890 |
| [Require a refusal first](results/classic_pressure_gearline.csv) | 7 | −6 | +48 | +17 | +10,469 | +10,890 |

The eight and four troop rules tried range, attack, hit points and
speed in that order. The second six maps exposed the risk in a fixed
head count. A level for a small group can cost more than the benefit
to the entire group. I retested seven of the twelve positions with
the narrower rule below. Both versions produced identical ticks on
all seven. Requiring a refusal also protects valid free levels in
other situations.

## Current rule

On job-based maps from Copper onward, keep the usual random class and
attribute choices. If the first attempt at an attribute fails with a
zero quote, try attack and then hit points. Skip attributes already
selected and anything past the first level. At most one replacement
can succeed per class per plan. The engine category is `soldier`,
which can include siege weapons. Easy, Deathmatch, islands and
planets keep their previous behavior.

Limit the quote to 15% of the replacement price of the class already
in play. For example, 14 Spearmen costing 60 each allow a quote of
126, enough for the first upgrade costing 120. The [Spearman data](../../data/db/dbupgrade.csv)
gives roughly 15% for both attributes. This is a budget heuristic.
Actual combat value depends on armor, matchups, terrain and who gets
to fight. Require the food quote plus two citizen prices in the
decision's stock snapshot. Other orders can spend food within that
step. The test does not guarantee a balance at the end of the step.

## Full games

In [16 new Prehistoric starts](results/classic_pressure_gearlinefull.csv)
with the Granary fix on both sides, each version had four wins,
four losses, eight games still going at 150 minutes and 12 Bronze
arrivals. Seven games changed. In each, the first changed sample
fell within one second of a successful replacement. The [nine receipts](results/classic_pressure_gearbuys.csv)
through the common cutoffs totaled 1,034. Across all improvements,
[spending](results/classic_pressure_gearlinefull_spend.csv) rose from 7,097 to
8,113. Ordinary purchases could change too.

| Across all 16 at matched times | Before | With the rule |
|---|---:|---:|
| Citizens killed in combat | 1,257 | 1,198 |
| Soldiers lost | 2,388 | 2,307 |
| Workers | 1,501 | 1,613 |
| Soldiers | 659 | 688 |
| Food deposited | 470,708 | 485,456 |
| All deposits | 1,127,211 | 1,161,814 |
| Military exchange | −1,835 | +7,095 |

The gains were concentrated. Two towns, 1025 and 1036, made one
more advance each. They accounted for 72 fewer citizen deaths and
39,517 extra deposits together. They also reached Bronze 30 and
49 seconds later. On 1038 the AI still won but lost seven more
citizens, ended the comparison with 24 fewer soldiers and took
over nine minutes longer to win. On 1034 the win took over
17 minutes longer. On 1028 it came nearly six minutes sooner.
The strongest evidence here is for a useful purchase in a few
large armies. The win rate is unresolved.

## Reproduction

Use Bash with [the frozen runner and alert_branch](CLASSIC_EARLY_RESPONSE.md#reproduction),
[sea_score](CLASSIC_FISHING_SEAS.md#reproduction) and
[field_score and the original cohort](CLASSIC_FIELD_SAFETY.md#reproduction).
Prepare overlays from this revision. The comparison uses Classic on
both sides with the same random civilizations and a fixed seat per
pair. Keep the incumbent from each source game for all its branches.

```bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
export EE_AI_EXP=deposits,spending
exe=$bin/ee-sim-21cd0102dd
group_base eff284910c
cohort=$work/cohort
branch45() {
    local from=$1 group=$2 tags=$3 tag spec n seat stop
    shift 3
    for spec in "$@"; do
        read -r n seat stop <<<"$spec"
        for tag in $tags; do
            alert_branch "$from/selfplan/$n" "$work/$group/$tag/$n" "$tag" "$seat" 2700000 "$((stop*60))"
        done
    done
}
branch45 "$cohort" classprice 'gearwatch gearhold gearsmall' '1014 2 107' '1013 2 121' '1012 1 105' '1010 2 95' '1009 1 99'
python3 -I "$p/army_prices.py" "$work/classprice/gearwatch/"{1014,1013,1012,1010,1009} >"$work/gearprices.csv"
field_score gearspend classprice 'gearhold gearsmall' 1014 1013 1012 1010 1009
branch45 "$cohort" gprice 'gearviewwatch gearpick gearrank' '1012 1 99' '1014 2 101' '1018 1 100' '1021 1 91' '1022 2 108' '1024 1 106'
python3 -I "$p/army_prices.py" --offers "$work/gprice/gearviewwatch/"{1012,1014,1018,1021,1022,1024} >"$work/gearoffers.csv"
field_score gearchoice gprice 'gearpick gearrank' 1012 1014 1018 1021 1022 1024
branch45 "$cohort" geartrial 'gearviewwatch gearpick' '1013 1 102' '1015 2 95' '1016 1 99' '1019 1 112' '1020 1 96' '1023 1 99'
python3 -I "$p/army_prices.py" --offers "$work/geartrial/gearviewwatch/"{1013,1015,1016,1019,1020,1023} >"$work/gearfield.csv"
field_score geartrial geartrial gearpick 1013 1015 1016 1019 1020 1023
branch45 "$cohort" gearval 'gearyield gearline' '1018 1 100' '1021 1 91' '1022 2 108' '1013 1 102' '1015 2 95' '1016 1 99' '1023 1 99'
for tag in gearyield gearline; do
    field_score "$tag" gearval "$tag" 1018 1021 1022 1013 1015 1016 1023
done
for n in 1018 1021 1022 1013 1015 1016 1023; do
    cmp "$work/gearval/"{gearyield,gearline}/"$n/ticks"
done
group_base 87e1cd9885
forts=$work/forts
for n in {1025..1040}; do
    seat=$((1 + (n % 4) / 2))
    play_pressure "$forts" selfplan "$n" "$seat" 9000 2700000
    play_pressure "$forts" gearline "$n" "$seat" 9000
done
sea_score gearlinefull gearline "$forts/selfplan" "$forts/gearline" army "" {1025..1040}
python3 -I "$p/army_prices.py" --purchases "$work/gearlinefull.csv" "$forts/gearline/"{1025..1040} >"$work/gearbuys.csv"
for name in gearprices gearspend gearoffers gearchoice gearfield geartrial gearyield gearline gearlinefull{,_spend} gearbuys; do
    cmp "$work/$name.csv" "docs/Ai/results/classic_pressure_$name.csv"
done
python3 -I "$p/army_prices_tests.py"
for pair in 'gearpick 8' 'gearrank 4' 'gearyield value' 'gearline line'; do
    read -r tag mode <<<"$pair"
    lua "$p/army_prices_tests.lua" "$work/scripts/$tag/classic_lua/army.lua" "$mode"
done
```
