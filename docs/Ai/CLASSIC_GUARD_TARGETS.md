# Should a guard switch to a soldier already in reach?

Leave the normal targeting rule in place. The new rule made
guards hurt the nearest attackers more often. Those guards
still died quickly. In four extended games a loss took 25 more
minutes and a win took 32 more minutes. Both other games reached
the limit, with a much weaker army and economy on one map.

## What a guard is actually attacking

The group remembers a target. The simulator can already be
attacking someone else. On 1107 at 3,713,106 ms spearman
33555043 had an order against bowman 16777771. It was already
attacking bowman 16777769 on the adjacent diagonal. Rewriting
the group order in that situation can change subsequent choices
without putting another weapon to work.

We [logged eight saved games](results/classic_pressure_nearchecks.csv)
from minute 60. Across 1,043 checks a defending soldier had an
assigned target more than two tiles beyond weapon range and an
armed ground soldier in reach. We allowed adjacent diagonals
for melee. In 67 checks the soldier was already attacking that
nearer unit. Each check represents one decision, so the same
soldier can appear many times.

We tested only land guards on army or pool defense from Copper,
outside Deathmatch. We excluded groups with a tether or their own
damage filter and kept current commitments. The final trial also
checked whether the guard's weapon could hurt the new target.
It switched only from a target that the group did not classify
as a soldier. In the four changed saved games the first previous
targets were all citizens. The rule also allows switching away
from a building or boat.

| Change from the same saved position | Citizen deaths | Military deaths | Workers left | Army left | Deposits | Military exchange |
|---|---:|---:|---:|---:|---:|---:|
| [Nearest soldier, four](results/classic_pressure_guardnear.csv) | +101 | −44 | −63 | +15 | −30,085 | +5,535 |
| [Melee only, four](results/classic_pressure_guardnear.csv) | +123 | −34 | −93 | −2 | −30,765 | +2,705 |
| [Keep a different live attack, four](results/classic_pressure_nearlive.csv) | +13 | −41 | −31 | 0 | −13,855 | +2,045 |
| [While moving, two](results/classic_pressure_nearlive.csv) | −15 | −21 | −12 | +20 | −2,515 | +3,255 |
| [Leave soldier targets alone, ten](results/classic_pressure_postguard.csv) | −45 | +6 | +34 | +29 | +4,284 | +3,340 |

For the last row we used two of the original positions and
[four more](results/classic_pressure_nearguard.csv), then [four on an earlier
Classic](results/classic_pressure_otherguard.csv). Only four changed.
We reran those with the final trial and verified every recorded
tick against the experimental rule. The six unchanged games add
zero to each difference. Exchange is enemy military cost lost
less our own.

## Direct results in the two sets

The [reader](../../tools/classic_ai/pilots/recovery/guard_switches.py)
checks a successful attack batch for the target and enough
recipients. Army receipts do not always include individual members.
The IDs in the first change let us count actual hits by the same
guards in both arms over the next minute. We include hits on
other enemies. The last two columns below measure the whole
player's next ten minutes, shortened to 116.451 seconds on 1128.

| First affected guards | Hits | On new target | Damage | Guards lost | Citizen deaths | Deposits |
|---|---:|---:|---:|---:|---:|---:|
| [Seven in saved games](results/classic_pressure_closefirst.csv) | 27 → 41 | 6 → 21 | 605 → 861 | 7 → 7 | 30 → 38 | 38,615 → 38,741 |
| [Seven in fresh games](results/classic_pressure_guardswitch.csv) | 30 → 41 | 2 → 16 | 210 → 508 | 6 → 7 | 17 → 23 | 51,306 → 52,001 |

## Prehistoric starts

Both Classics used `f08cefafd3`. On [16 fresh maps](results/classic_pressure_guardfoam.csv)
one seat changed guard behavior. Seven games changed. We score
both seats at the last shared sample in each pair. See the
[spending records](results/classic_pressure_guardfoam_spend.csv).

| Through minute 150 or game end | Normal | New targets |
|---|---:|---:|
| Wins / losses / unfinished | 5 / 1 / 10 | 5 / 0 / 11 |
| Reached Bronze | 15 | 16 |
| Land citizen combat deaths | 657 | 649 |
| Soldiers lost | 3,039 | 3,059 |
| Workers / soldiers left | 2,513 / 898 | 2,574 / 880 |
| Food deposits | 707,177 | 714,534 |
| All deposits | 1,657,407 | 1,654,570 |
| Military exchange | −45,740 | −48,390 |

The eight fewer citizen losses include 65 fewer on 1132. We
[extended four games](results/classic_pressure_guardend.csv) to minute
210 and verified their original tick histories. On 1132 the
defeat moved from 147:11 to 172:14. On 1135 the win moved from
168:20 to 200:19. On 1126 the guard trial ended three ages,
49 workers and 82 soldiers behind its control. On 1133 it lost
111 more citizens. Both reached the time limit. Across all
four there were 73 more citizen combat deaths, 62,951 fewer
deposits and **13,540 better** military exchange. The
[orders paid for](results/classic_pressure_guardend_spend.csv) and
extra damage matter, but the defense needed to keep workers
alive. These four selected extensions are a check on the early
interpretation. They do not replace the 16-game result.

## Reproduction

Use [branch60 and blades](CLASSIC_TOWER_ASSAULTS.md#reproduction),
[shade](CLASSIC_BACKUP_DEFENDERS.md#reproduction),
[field_score](CLASSIC_FIELD_SAFETY.md#reproduction) and
[sea_score](CLASSIC_FISHING_SEAS.md#reproduction).
Prepare the overlays from this revision.

```bash
set -eo pipefail
export EE_AI_EXP=deposits,spending
p=tools/classic_ai/pilots/recovery
exe=$bin/ee-sim-21cd0102dd
group_base 53d0f81f6d
branch60 "$work/shade" localfight 'nearwatch guardnear nearspear liveseenwatch nearlive' '1112 1 126' '1114 2 113' '1115 2 117' '1107 2 123'
branch60 "$work/shade" localfight 'nearwalk nearciv' '1112 1 126' '1115 2 117'
branch60 "$work/shade" localfight nearciv '1108 1 136' '1116 1 138' '1118 2 146' '1119 2 128'
branch60 "$work/shade" newfight postguard '1112 1 126' '1115 2 117' '1108 1 136'
group_base 258c8fd9c8
branch60 "$work/blades" flank 'liveseenwatch nearciv' '1087 1 143' '1084 1 143' '1078 2 129' '1075 1 133'
branch60 "$work/blades" newfight postguard '1078 2 129'
field_score guardnear localfight 'guardnear nearspear' 1112 1114 1115 1107
out="$work/nearlive"
args=()
for n in 1112 1114 1115 1107;do
    for t in nearlive;do
        f="$work/localfight/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
for n in 1112 1115;do
    for t in nearwalk nearciv;do
        f="$work/localfight/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${args[@]}" >"$out.csv"
field_score nearguard localfight nearciv 1108 1116 1118 1119
field_score otherguard flank nearciv 1087 1084 1078 1075
field_score postguard newfight postguard 1078 1112 1115 1108
d="$work"
q=()
for n in 1112 1114 1115 1107;do q+=("$d/localfight/liveseenwatch/$n");done
for n in 1087 1084 1078 1075;do q+=("$d/flank/liveseenwatch/$n");done
python3 -I "$p/guard_switches.py" --observe "${q[@]}" >"$work/nearchecks.csv"
q=()
for n in 1078 1112 1115 1108;do
    kind=localfight
    if [[ $n = 1078 ]];then kind=flank;fi
    cmp "$d/$kind/nearciv/$n/ticks" "$d/newfight/postguard/$n/ticks"
    q+=("$d/newfight/postguard/$n")
done
python3 -I "$p/guard_switches.py" --saved "${q[@]}" >"$work/closefirst.csv"
group_base f08cefafd3
foam=$work/foam
for n in {1121..1136};do
    seat=$((1+(n%4)/2))
    play_pressure "$foam" selfplan "$n" "$seat" 9000 3600000
    play_pressure "$foam" postguard "$n" "$seat" 9000
done
sea_score guardfoam postguard "$foam/selfplan" "$foam/postguard" trial_groups "" {1121..1136}
python3 -I "$p/guard_switches.py" --games "$work/guardfoam.csv" "$foam/selfplan" "$foam/postguard" >"$work/guardswitch.csv"
for n in 1132 1126 1133 1135;do
    for tag in selfplan postguard;do
        play_pressure "$work/watch210" "$tag" "$n" "$((1+(n%4)/2))" 12600
    done
done
for n in 1132 1126 1133 1135;do
    for tag in selfplan postguard;do
        f="$work/foam/$tag/$n/ticks"
        test -s "$f"
        cmp -n "$(wc -c <"$f")" "$f" "$work/watch210/$tag/$n/ticks"
    done
done
sea_score guardend postguard "$work/watch210/selfplan" "$work/watch210/postguard" trial_groups "" 1132 1126 1133 1135
for name in guardnear nearlive nearguard otherguard postguard nearchecks closefirst guardfoam{,_spend} guardswitch guardend{,_spend};do
    cmp "$work/$name.csv" "docs/Ai/results/classic_pressure_$name.csv"
done
python3 -I "$p/guard_switches_tests.py"
lua "$p/guard_switches_tests.lua" "$work/scripts/postguard/classic_lua/lib/groups.lua"
```
