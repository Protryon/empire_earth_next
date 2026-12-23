# How many raiders are attacking the workers?

Classic has two ways to assess an attack. It can see individual
targets. When its manifest already allows `sees_all`, the
[existing force query](../../crates/ee_sim/src/ai/units_bind.rs) can
also tell it how many armed land units the attacker has within ten
tiles, along with their health and attack. Classic used the second
source for the odds but only the first to decide whether at most
two raiders were present. That could turn a battle against a whole
army into an order to send most of a town's workers into combat.

## Checking actual orders

The [first eight replays](results/classic_pressure_rallyfire.csv) logged
decisions involving one or two visible raiders from Copper onward.
The observer matched 42,168 simulation samples. In 95 calls Classic
sent at least one citizen. There were 565 selections, including repeat
orders, and 64 of those citizens died to the opponent within one minute.
The [reader](../../tools/classic_ai/pilots/recovery/militia_decisions.py)
checks the commands against the reported roster and credits each death
to the last recorded selection. A selection does not prove what caused
the death. A few observations end before the full minute.

I added the army count to [four of those replays and four more](results/classic_pressure_rallyforces.csv).
The observer matched 45,255 samples. There were 105 mobilizations
with 859 citizen selections and 97 deaths within a minute. In 28 of
the mobilizations the odds already included more than two attackers.
These accounted for 402 selections and 48 deaths. Four of the 28 had
less than a full minute of follow-up.

On 1010 at 76m52s, Classic saw one Horseman but counted nine enemies
with 1,421 hit points and 158 attack. It sent one soldier and 28 of
the 30 local citizens. On 1030 at 109m27s, it sent 34 citizens
against a force of 21 with one visible target.

## Using the existing count

On a hit from Copper onward outside Deathmatch, use the larger of the
two counts when deciding whether citizens can fight and towers can
contribute to the odds. With three or more enemies, leave combat to
the soldiers. Keep the original list of visible targets for orders,
cover, range checks and partial withdrawals. This adds no query.
When `sees_all` is disabled or the report is missing, the visible
count still decides. With no visible attacker there is no new order.

The [first changed order](results/classic_pressure_rallychosen.csv) matched
the first changed simulation sample within a second in seven games.
The eighth game, 1015, stayed identical. On 1010 the one soldier
covered the retreat, four exposed citizens withdrew and the other
26 received no attack order. On 1030 eight withdrew. Following the
same citizens who originally got the attack order, four still died
within the minute on 1010 and one on 1030. Across all seven rosters
the change was nine deaths to eight. Fewer attack orders did little
on their own for someone already surrounded.

Across the [first four positions](results/classic_pressure_rallysize.csv)
and [four others](results/classic_pressure_fortcall.csv), citizen combat
deaths fell from 910 to 865. The towns had 16 more workers and six
fewer soldiers, lost 64 more soldiers, deposited 3,257 more resources
and improved their military exchange by 2,770. Most of the reduction
in citizen deaths came later. Four maps had higher losses, three
had lower losses and one stayed the same.

Using the same count to [hold the next raid at home](results/classic_pressure_rallyhome.csv)
produced identical ticks to the count change alone in all eight games.
I also tried [partial withdrawals below 20 nearby workers](results/classic_pressure_rallyfocus.csv)
when the two counts disagreed across the cutoff. On the same four
maps, the count change alone saved 80 citizens against the original,
while that extra rule saved 29. It lost 3,902 deposits against the
original. I left both extra rules off.

## Complete games

I then played [16 new maps from Prehistoric](results/classic_pressure_rallycount.csv)
with the same Classic opponent, civilization and seat in each pair.
Both sides used the new Granary placement. The army upgrade experiment
was separate. The count correction alone changed six games.

The [first calls](results/classic_pressure_rallyfirst.csv) sent 57 workers
to attack in the original games. In the new games 41 workers received
retreat orders. These sets can differ. Instead of assuming the difference
measures lives saved, I followed the original attack roster by unit ID
in both histories. Eight died in the next minute before the change and
five after it. On 1049 an order for 28 citizens to fight became a
withdrawal of three. On 1051 ten would have fought and 14 withdrew.

| Across all 16 at common cutoffs | Before | Count correction |
|---|---:|---:|
| Citizen combat deaths | 595 | 589 |
| Workers | 2,344 | 2,397 |
| Soldiers | 935 | 1,008 |
| Soldiers lost | 2,880 | 2,918 |
| Military exchange by replacement price | −19,455 | −13,450 |
| All deposits | 1,819,260 | 1,817,208 |
| Food deposited | 763,576 | 767,433 |
| [Spending on soldiers](results/classic_pressure_rallycount_spend.csv) | 388,567 | 399,912 |

The AI lost 24 fewer citizens within 12 tiles of home and 18 more
farther away. Four of the six changed games had more combat deaths.
On 1041 it lost 34 fewer by the common cutoff and survived 31 minutes
longer but still lost. On 1049 it lost 17 more and ended one age
behind its previous run. Both versions had one win, one loss, 14
games at the time limit and 15 Bronze arrivals. Opponents deposited
19,920 fewer resources in total.

Use the corrected count. It keeps workers out of fights that the
existing rule already assigns to the army. The first orders and the
larger remaining forces support the change. The six fewer deaths
overall depend on a single town. The logs still show deaths during
withdrawals and weaker results away from home.

## Reproduction

Use [the same controls and Bash functions](CLASSIC_ARMY_PRICES.md#reproduction).
Prepare the overlays from this revision. The `rallyfirewatch` observer
counts only fights involving one or two visible enemies and either
at least one selected worker or no soldiers. It includes empty fighting
groups, mostly against ships. `rallysizewatch` adds the land force.
The final `rallycount` includes the decision and a game log message.
On identical simulation samples the militia audit permits the message
and reduced reported odds at that instant. It still requires identical
commands, assignments, spending and other decisions.

```bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
export EE_AI_EXP=deposits,spending
exe=$bin/ee-sim-21cd0102dd
group_base eff284910c
branch45 "$cohort" rallyfire rallyfirewatch '1010 1 101' '1022 2 93' '1013 2 115' '1009 2 110' '1015 1 134' '1024 1 139' '1012 1 128' '1020 1 140'
python3 -I "$p/militia_decisions.py" "$work/rallyfire/rallyfirewatch/"{1010,1022,1013,1009,1015,1024,1012,1020} >"$work/rallyfire.csv"
left=('1010 1 101' '1013 2 115' '1015 1 134' '1024 1 139')
right=('1030 2 128' '1034 1 121' '1035 2 116' '1037 1 150')
branch45 "$cohort" rallysize 'rallysizewatch rallysize' "${left[@]}"
branch45 "$cohort" rallycover rallyhome "${left[@]}"
branch45 "$cohort" rallycover rallyfocus "${left[@]:0:2}"
group_base 87e1cd9885
branch45 "$forts" fortcall 'rallysizewatch rallysize' "${right[@]}"
branch45 "$forts" rallycover rallyhome "${right[@]}"
branch45 "$forts" rallycover rallyfocus "${right[1]}" "${right[3]}"
python3 -I "$p/militia_decisions.py" "$work/rallysize/rallysizewatch/"{1010,1013,1015,1024} \
    "$work/fortcall/rallysizewatch/"{1030,1034,1035,1037} >"$work/rallyforces.csv"
args=()
for n in 1010 1013 1015 1024 1030 1034 1035 1037; do
    d=$work/rallysize
    if ((n>1024)); then d=$work/fortcall; fi
    cmp "$d/rallysize/$n/ticks" "$work/rallycover/rallyhome/$n/ticks"
    args+=(--pair "$d/rallysizewatch/$n" "$d/rallysize/$n")
done
python3 -I "$p/militia_decisions.py" "${args[@]}" >"$work/rallychosen.csv"
field_score rallysize rallysize rallysize 1010 1013 1015 1024
field_score fortcall fortcall rallysize 1030 1034 1035 1037
field_score rallyhome rallycover rallyhome 1010 1013 1015 1024 1030 1034 1035 1037
field_score rallyfocus rallycover rallyfocus 1010 1013 1034 1037
towns=$work/towncall
for n in {1041..1056}; do
    seat=$((1 + (n % 4) / 2))
    play_pressure "$towns" selfplan "$n" "$seat" 9000 2700000
    play_pressure "$towns" rallycount "$n" "$seat" 9000
done
militia_score() {
    local dir=$1 tag=$2 modules=$3 n module
    shift 3
    local -a pairs=(--label "$tag" --audit-army militia)
    for module in $modules; do pairs+=(--module "$module.lua"); done
    for n in "$@"; do pairs+=(--pair "$dir/selfplan/$n" "$dir/$tag/$n"); done
    python3 -I "$p/granary_pairs.py" --balances "${pairs[@]}" --positions "$work/$tag.csv"
    python3 -I "$p/matched_spending.py" "${pairs[@]}" >"$work/${tag}_spend.csv"
}
militia_score "$towns" rallycount militia {1041..1056}
python3 -I "$p/militia_decisions.py" --direct "$work/rallycount.csv" "$towns/selfplan" "$towns/rallycount" >"$work/rallyfirst.csv"
for name in rallyfire rallyforces rallychosen rallysize fortcall rallyhome rallyfocus rallycount{,_spend} rallyfirst; do
    cmp "$work/$name.csv" "docs/Ai/results/classic_pressure_$name.csv"
done
python3 -I "$p/militia_decisions_tests.py"
lua "$p/militia_counts_tests.lua" "$work/scripts/rallycount/classic_lua/militia.lua"
```

## Can a tower fire at the attacker?

In the force observer, 12 mobilizations against at most two attackers
needed tower support for favorable odds despite incomplete coverage.
These accounted for 84 selections and 12 deaths within a minute.
I tried counting only towers that could hit at least one of those
attackers within current weapon range. This test keeps the
large-raid correction.

Across [three replays](results/classic_pressure_rallyreach.csv), requiring
coverage saved 20 citizens on 1015 but cost seven each on 1013 and
1030 compared with the correction alone. The towns had seven fewer
workers, nine fewer soldiers and 396 extra deposits in total. On
[four more](results/classic_pressure_reachcrew.csv) all simulation samples
matched the corrected rule without the coverage test. Keep this
extra check off. A target currently outside tower range can still
enter it when pursuing workers.

## Both changes together

On [16 further Prehistoric starts](results/classic_pressure_steelguard.csv)
the militia correction and [army upgrades](CLASSIC_ARMY_PRICES.md)
faced Classic from `87e1cd9885`. Only the chosen player's scripts
changed between games. Eleven games diverged, eight first at an
upgrade and three at a militia response. Later events can involve
both changes. All games reached the 150-minute limit on both sides.
Each version reached Bronze on 15 maps. This set tells us little
about winning.

| Across all 16 | Before | Both changes |
|---|---:|---:|
| Citizens killed in combat | 1,024 | 962 |
| Workers | 1,869 | 1,960 |
| Soldiers | 729 | 788 |
| Soldiers lost | 3,189 | 3,144 |
| Military exchange | −170 | +330 |
| Food deposited | 661,088 | 687,827 |
| All deposits | 1,677,101 | 1,702,043 |
| [Spending on improvements](results/classic_pressure_steelguard_spend.csv) | 10,189 | 14,586 |

On 1060 the first difference was an attack upgrade for 23 Bowmen
and another for 18 Spearmen at 62m35s. This town ended three ages
ahead of its previous game. It contributed 90 of the 91 extra workers
and 44,492 extra deposits. Without it the change was 19,550 fewer
deposits, 14 fewer citizen deaths, 48 more soldier deaths and 19 more
soldiers left. On 1057 alone the town deposited 19,649 less and
ended with 39 fewer soldiers. These swings warrant watching individual
towns as well as totals.

Run the following after the reproduction above. Use the `rallysize`
rows from the same three games for the comparison against
`rallyreach`. The only difference between `rallysize` and
`rallycount` is a comment and logging.

```bash
group_base eff284910c
branch45 "$cohort" rallyshots rallyreach '1013 2 115' '1015 1 134'
group_base 87e1cd9885
branch45 "$forts" rallyshots rallyreach '1030 2 128'
field_score rallyreach rallyshots rallyreach 1013 1015 1030
branch45 "$towns" reachcrew 'rallycount rallyreach' '1042 2 99' '1046 2 128' '1047 2 83' '1051 2 97'
field_score reachcrew reachcrew 'rallycount rallyreach' 1042 1046 1047 1051
for n in 1042 1046 1047 1051; do
    cmp "$work/reachcrew/"{rallycount,rallyreach}/"$n/ticks"
done
steel=$work/steel
for n in {1057..1072}; do
    seat=$((1 + (n % 4) / 2))
    play_pressure "$steel" selfplan "$n" "$seat" 9000 2700000
    play_pressure "$steel" steelguard "$n" "$seat" 9000
done
militia_score "$steel" steelguard 'army militia' {1057..1072}
for name in rallyreach reachcrew steelguard{,_spend}; do
    cmp "$work/$name.csv" "docs/Ai/results/classic_pressure_$name.csv"
done
lua "$p/militia_counts_tests.lua" "$work/scripts/rallyreach/classic_lua/militia.lua" reach
```
