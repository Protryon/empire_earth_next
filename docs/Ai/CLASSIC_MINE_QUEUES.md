# Where the gold goes after a mine evacuation

**Keep the existing queue policy.** The town on 1140 initially
saved 450 gold by delaying Temple orders. Within a minute it
spent 10 more gold than before. Soldiers arrived earlier and
citizen losses fell, but neither town that changed in the full
replays reached Bronze any sooner. Treat the army shortage and
the loss of mining income as separate problems.

## The first receipts

Our [prior queue study](CLASSIC_BRONZE_QUEUES.md) found that
limiting one producer could redirect spending to others. This
test limits only orders that cost the missing metal itself.
When an age is fully reserved, a shortage with no gatherer can
[release those savings](CLASSIC_RESERVES.md). A check is not a
payment. The [reader](../../tools/classic_ai/pilots/recovery/ore_backlogs.py)
uses consecutive stock balances in the same player's update
after `reserve.release` and counts only successful training
commands that actually spent that metal.

For [80 Low games](results/classic_pressure_releasedore.csv), seeds
1073–1152, check both sides from minute 60. The controls come
from successive revisions of Classic. These are observations
of the problem across the campaign. The same player can appear
in both rows and repeatedly in consecutive updates.

| Metal | Seats charged | Updates with payment | Spent | Further orders at same producer | Temple |
| --- | ---: | ---: | ---: | ---: | ---: |
| Gold | 11 | 54 | 14,480 | 7,200 | 9,300 |
| Iron | 10 | 57 | 7,500 | 3,545 | 0 |

Further orders count a second or later individual receipt at a
building already paid this metal that step. They exclude 120
gold billed in multi-unit commands where we cannot tell how
the units were distributed. This is a lower bound on prepayment.
A first order can itself be behind an existing one.

## Let each free building start one unit

Use the job-based economy while saving for an ordered advance
from Copper with the full reserve and `claim_needed`. When gold
or iron is below the goal and has no assigned miners, limit
production costing that metal to currently idle buildings.
Leave the rest of the unpaid request in place. Citizen training
is unchanged. Four [first positions](results/classic_pressure_quickmetal.csv)
and [four more](results/classic_pressure_moremetal.csv) start from verified
minute-60 checkpoints. The observer matched every original tick.

At the [first affected order](results/classic_pressure_metalorders.csv)
the gold bills totaled 3,650 → 1,360 on five maps and iron bills
1,965 → 680 on three. Repeated charges at the same producer
fell to zero on those updates. On 1078 the town spent 1,005
of 1,024 gold on three Priests, three Prophets and a Bowman.
With the limit it paid 215 for a Priest, a Bowman and a Horseman.
On 1110 the first iron bill fell from 815 to 185.

Across eight windows the limit cost **103 extra citizen deaths**,
80 fewer workers and 13,303 fewer deposits. It saved 30 soldiers,
improved military exchange by 7,780 and left seven more troops.
Two towns were an age ahead. Five maps saved citizens but 1117
and 1122 alone cost 148 more. A [half-full reserve condition](results/classic_pressure_halfmetal.csv)
changed just 1110 out of three and cost 1,931 deposits.

### Which queue mattered?

[Split the orders](results/classic_pressure_metalclass.csv) into Temple
units and everything else. [Three more maps](results/classic_pressure_otherclass.csv)
test both limits. Changes are relative to the same original
controls at matching cutoffs. Military exchange is enemy military
replacement cost lost less our own.

| Limit on five maps | Citizen deaths | Soldiers lost | Workers | Army | Deposits | Exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Priests, Prophets and Emissaries | −78 | +35 | +5 | +29 | +5,279 | −4,955 |
| Other recruits including ships | −75 | −2 | +50 | −9 | +1,336 | +3,295 |

[Add the emergency defender](results/classic_pressure_metalhelp.csv)
and compare against that same rule in [five gold cases](results/classic_pressure_metalgap.csv).
Here `payline` is the new baseline. Subtract its values from
`mintgate` to see the effect of the Temple limit. It saved 60
citizens, cost 37 soldiers and gained 3,397 deposits, but lost
5,130 in military exchange. Requiring the original order to at
least double the shortfall (`mintgap`) saved 19 citizens and
cost 31 soldiers. These runs share maps with the tests above.

## Starting from Prehistoric

Run the [same five maps](results/classic_pressure_templeplans.csv) to
150 minutes with the new defender rule in both seats. Change
only Temple prepayment in the selected seat. The [spending
records](results/classic_pressure_templeplans_spend.csv) and
[initial bills](results/classic_pressure_templebills.csv) separate the
price of the first order from what happens later. Only two
games changed. In each, a release still made other orders
affordable. Both games on 1140 reached the cap, and 1117
was a defeat at 139:28 → 136:01. Across all five games each
version reached Bronze once, with one defeat and four unfinished.

| Same seat | 1140 | 1117 |
| --- | ---: | ---: |
| First gold payment total | 510 → 60 | 425 → 355 |
| Temple gold within one minute | 850 → 200 | 300 → 200 |
| All training gold on release steps within one minute | 1,120 → 1,130 | 425 → 420 |
| Empty army reports in first ten minutes | 7/20 → 1/20 | 6/19 → 3/19 |
| Citizen combat deaths in first ten minutes | 26 → 13 | 2 → 1 |
| Deposits in first ten minutes | 7,765 → 6,846 | 4,241 → 3,579 |
| Change in citizen deaths at common cutoff | −180 | +16 |
| Change in military deaths | +82 | −7 |
| Change in workers | +51 | −7 |
| Change in deposits | +15,863 | −11,269 |
| Change in military exchange | −9,090 | −1,255 |

Both versions reported a gold worker again after roughly 66
seconds on 1140 and 64 seconds on 1117. These are sampled
assignments, not times of first gold delivery. On 1140 the
last army report inside the first minute had only ten gold
in the control and none with the limit. The better survival
there may reflect the different mix of troops. It cannot be
attributed to keeping enough money for Bronze.

In [16 fresh self-play games](results/classic_pressure_templefresh.csv)
neither side logged a metal release in any game. Eight seats
paid for 12 emergency defenders. These controls measure how
often the issue comes up, without claiming a head-to-head
result for the Temple rule. All 16 replayed from minute 60.

## Reproduction

Use the [defender comparison](CLASSIC_DEFENDER_INCOME.md#reproduction)
and its setup, including the five control directories, the
`earned/payline` branches, the current overlays and the same
simulator. From the repository root in Bash run the following.

```bash
set -eo pipefail
export EE_AI_EXP=deposits,spending
p=tools/classic_ai/pilots/recovery
exe=$bin/ee-sim-21cd0102dd
group_base f08cefafd3
branch60 "$work/foam" coining 'mintwatch mintline' '1122 1 102'
group_base 53d0f81f6d
branch60 "$work/shade" coining 'mintwatch mintline' '1110 1 118' '1117 2 117'
group_base e3ad66656c
branch60 "$work/canopy" coining 'mintwatch mintline' '1092 2 107'
group_base 258c8fd9c8
branch60 "$work/blades" coining 'mintwatch mintline' '1078 2 116' '1087 1 119' '1084 1 134'
group_base 9f1c0f53a4
branch60 "$work/entry" coining 'mintwatch mintline' '1140 2 106'
group_base 53d0f81f6d
branch60 "$work/shade" coining 'mintclergy mintarms' '1117 2 117'
group_base e3ad66656c
branch60 "$work/canopy" coining 'mintclergy mintarms' '1092 2 107'
group_base 258c8fd9c8
branch60 "$work/blades" coining 'mintclergy mintarms' '1078 2 116' '1087 1 119'
group_base 9f1c0f53a4
branch60 "$work/entry" coining 'mintclergy mintarms' '1140 2 106'
group_base f08cefafd3
branch60 "$work/foam" coining 'minthalf' '1122 1 102'
group_base 53d0f81f6d
branch60 "$work/shade" coining 'minthalf' '1110 1 118' '1117 2 117'
group_base f08cefafd3
branch60 "$work/foam" earned 'mintgate' '1122 1 115' '1132 1 122'
group_base 258c8fd9c8
branch60 "$work/blades" earned 'mintgate' '1078 2 121'
group_base 53d0f81f6d
branch60 "$work/shade" earned 'payline mintgate' '1117 2 117'
group_base e3ad66656c
branch60 "$work/canopy" earned 'payline mintgate' '1092 2 107'
group_base 258c8fd9c8
branch60 "$work/blades" earned 'payline mintgate' '1087 1 119'
group_base 9f1c0f53a4
branch60 "$work/entry" earned 'payline mintgate' '1140 2 106'
group_base 53d0f81f6d
branch60 "$work/shade" earned 'mintgap' '1117 2 117'
group_base e3ad66656c
branch60 "$work/canopy" earned 'mintgap' '1092 2 107'
group_base 258c8fd9c8
branch60 "$work/blades" earned 'mintgap' '1078 2 121' '1087 1 119'
group_base 9f1c0f53a4
branch60 "$work/entry" earned 'mintgap' '1140 2 106'
group_base a0f71d8ec4
for tag in selfplan mintgate;do
    play_pressure "$work/savings" "$tag" 1078 2 9000
    play_pressure "$work/savings" "$tag" 1140 2 9000
    play_pressure "$work/savings" "$tag" 1087 1 9000
    play_pressure "$work/savings" "$tag" 1092 2 9000
    play_pressure "$work/savings" "$tag" 1117 2 9000
done
for n in {1153..1168};do
    play_pressure "$work/earn" selfplan "$n" "$((1+(n%4)/2))" 9000 3600000
    test -s "$work/earn/selfplan/$n/resume-3600000/verified.json"
done
d="$work"
python3 -I "$p/ore_backlogs.py" --controls "$d/blades/selfplan/"{1073..1088} "$d/canopy/selfplan/"{1089..1104} "$d/shade/selfplan/"{1105..1120} "$d/foam/selfplan/"{1121..1136} "$d/entry/selfplan/"{1137..1152} >"$work/releasedore.csv"
out="$work/quickmetal"
args=()
for n in 1078 1110 1122 1140;do
    for t in mintline;do
        f="$work/coining/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${args[@]}" >"$out.csv"
out="$work/moremetal"
args=()
for n in 1087 1092 1117 1084;do
    for t in mintline;do
        f="$work/coining/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${args[@]}" >"$out.csv"
d="$work/coining"
args=()
for n in 1078 1110 1122 1140 1087 1092 1117 1084;do
    for t in mintline;do
        args+=(--pair "$d/mintwatch/$n" "$d/$t/$n")
    done
done
python3 -I "$p/ore_backlogs.py" "${args[@]}" >"$work/metalorders.csv"
out="$work/metalclass"
args=()
for n in 1078 1140;do
    for t in mintclergy mintarms;do
        f="$work/coining/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${args[@]}" >"$out.csv"
out="$work/otherclass"
args=()
for n in 1087 1092 1117;do
    for t in mintclergy mintarms;do
        f="$work/coining/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${args[@]}" >"$out.csv"
out="$work/halfmetal"
args=()
for n in 1110 1122 1117;do
    for t in minthalf;do
        f="$work/coining/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${args[@]}" >"$out.csv"
out="$work/metalhelp"
args=()
for n in 1078 1122 1132 1140;do
    for t in payline mintgate;do
        f="$work/earned/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${args[@]}" >"$out.csv"
out="$work/metalgap"
args=()
for n in 1078 1140 1087 1092 1117;do
    for t in payline mintgate mintgap;do
        f="$work/earned/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${args[@]}" >"$out.csv"
out="$work/templeplans"
positions=()
for n in 1078 1140 1087 1092 1117; do positions+=(--pair "$work/savings/selfplan/$n" "$work/savings/mintgate/$n");done
args=(--label mintgate --module units.lua "${positions[@]}")
python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$out.csv"
python3 -I "$p/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
wc -l "$out.csv" "${out}_spend.csv"
d="$work/savings"
python3 -I "$p/ore_backlogs.py" --games "$work/templeplans.csv" "$d/selfplan" "$d/mintgate" >"$work/templebills.csv"
d="$work/earn/selfplan"
python3 -I "$p/ore_backlogs.py" --coverage "$d"/{1153..1168} >"$work/templefresh.csv"
python3 -I "$p/ore_backlogs_tests.py"
lua "$p/ore_backlogs_tests.lua" "$work/scripts/mintgate/classic_lua/units.lua"
for label in releasedore quickmetal moremetal metalorders metalclass otherclass halfmetal metalhelp metalgap templeplans templeplans_spend templebills templefresh;do
    cmp "$work/$label.csv" "docs/Ai/results/classic_pressure_$label.csv"
done
```
