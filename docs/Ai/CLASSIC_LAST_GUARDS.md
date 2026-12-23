# How many soldiers should stay behind?

On [997](CLASSIC_LARGE_RAIDS.md#how-the-town-fell-on-997)
the early response to a large raid sent every available
soldier after one raider over nine seconds. By minute 75
the army was gone. We asked whether sending fewer men
would protect the next group of workers. Changing that
first order altered the rest of the game.

## Holding a reserve

Each rule starts with `earlysevere`. From Copper, at least
six visible raiders near home can trigger a call if a
raider is close to three citizens without a nearby guard.
The script looks at up to twelve enemies. The pool counts
eligible local soldiers before the reachability check,
including soldiers already on the move. It excludes siege
weapons and soldiers already fighting. A call must still
send at least three and at most eight.

* `earlyhalf` sends at most half the pool, rounded down.
* `earlykeep` leaves at least three in the pool. This does
  not guarantee that those three stay in town.
* `earlyfair` requires at least as many in the pool as
  visible enemies counted. It can still send fewer.

We restored minute 45 on three maps and played to 86.
The same incumbent faced each version. The [first
windows](results/classic_pressure_draw.csv) cover only those
41 minutes. During this time all four variants saved
nine citizens on 993. On 1007 the smaller responses
showed no gains in citizen deaths, deposits or troops
left. The difference on 997 was much larger.

| On 997 through minute 86 | Citizen combat deaths | Soldiers lost | Workers left | Soldiers left | Deposits |
|---|---:|---:|---:|---:|---:|
| Current | 22 | 89 | 123 | 18 | 27,186 |
| Full response | 112 | 79 | 35 | 3 | 19,508 |
| At most half | 12 | 69 | 104 | 0 | 23,761 |
| Leave three | 14 | 77 | 115 | 2 | 30,495 |
| Match the visible count | 15 | 80 | 109 | 2 | 28,597 |

Leaving three reached Bronze during the window. The
control was still in Copper. Even the strongest short
result left only two soldiers where the control had 18.
On the [longer replay](results/classic_pressure_keeptrial.csv)
the town lost at 131:03 with one worker, no army and
310 citizen combat deaths since the save. At the last
common sample the control had 142 workers, 57 soldiers
and 30 citizen combat deaths.

## Four games to the end

Each version restarted at minute 45 with the same verified
state on 980 P2, 983 P1, 997 P1 and 1007 P2. We kept
the opponent unchanged. Each pair stops counting at the
last full sample before the earlier finish. Compare each
row below with its own controls. The [other two
rules](results/classic_pressure_keepmore.csv) lost at different
times so the same control appears at multiple times on 997.

| Change | Citizen combat deaths | Soldiers lost | Workers left | Soldiers left | Deposits | Military exchange |
|---|---:|---:|---:|---:|---:|---:|
| Leave three | +107 | +87 | −134 | −49 | −18,746 | −8,105 |
| At most half | −32 | +20 | −154 | −28 | −19,555 | −3,720 |
| Match the visible count | +161 | +51 | −159 | −23 | −31,317 | −12,170 |

All three turned a surviving town into a defeat on 997.
The other three maps reached the time limit. On 983
sending half saved 128 citizens, increased deposits by
34,510 and left 26 additional soldiers. On 1007 it
saved 41 citizens but ended with 42 fewer workers.
The loss on 997 and the weakness of the final economies
keep these orders experimental.

## A full warehouse and no defenders

We [sampled production](CLASSIC_ALTERNATIVE_TROOPS.md)
for the same player through minute 116. In both branches
the observer matched all 4,990 simulation checks. The
observer samples small armies at most every 15 game
seconds, subject to the script budget.

| Observations | [Current](results/classic_pressure_camp997.csv) | [Leave three](results/classic_pressure_keep997.csv) |
|---|---:|---:|
| All | 227 | 244 |
| No troops training | 112 | 82 |
| No training and enemy stronger | 6 | 36 |
| No training and a requested unit ready at the stock price | 111 | 67 |
| Of those, affordable after current spending rules | 0 | 0 |
| Another affordable unit available when requests were blocked | 0 | 0 |

At 95:45 the town that held three had 8,155 food, 4,106 wood,
467 gold and 1,106 iron. Dark required 3,168 food, 1,650 gold
and 1,650 iron. The town had no land soldiers in this sample.
At two free Barracks it could pay for Short Swords from
stock. It requested 26 at 30 food and 30 iron each. The
next age had the whole iron stock reserved. Phalanxes
were available at the same price and faced the same limit.

We tried two narrower [funding rules](CLASSIC_DEFENSE_FUNDING.md),
only from Bronze and at most eight extra orders per age.
Both require idle producers, current requests, a stronger
threat, fewer than twelve troops including those training,
and food left for a citizen.

* `lastpush` checks that the latest 60 steps of receipts
  cover the cost in every resource drawn from the reserve.
* `lastpay` estimates which resource would arrive last at
  current rates. It leaves that shortage alone, also
  protects the first limiting resource during the age
  and requires the others to catch up two income periods
  before the slowest. Any shortage with no income blocks
  the purchase.

On their own, neither rule sent any extra orders on 997.
With `earlykeep`, [both bought eight defenders](results/classic_pressure_defense997.csv).
The forecast version (`keeppay`) bought six horsemen and
two javelin troops. It lost at 135:02. The receipt version
(`keeppush`) bought three horsemen and five Short Swords.
It lasted to minute 150 but had only 21 workers, no army
and 296 combat deaths among citizens. Current Classic
had 139 workers, 45 soldiers and 30 combat deaths among
citizens since the save. The [comparison](results/classic_pressure_draw997.csv)
includes a separate control row at each cutoff. A timeout
alone would overstate the value of the intervention.

## Reproduction

Use [the two sets of controls](CLASSIC_LARGE_RAIDS.md#reproduction)
and [the replay functions](CLASSIC_EARLY_RESPONSE.md#reproduction).
Keep `firs` for 980 and 983, `reef` for the other maps and
prepare the pilots from this revision in `$work/scripts`.

```bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
export EE_AI_EXP=deposits,spending
guard_trials() {
    local folder=$1 end=$2 slot n seat tag src target
    guard_args=()
    for slot in "${places[@]}"; do
        read -r n seat <<<"$slot"
        if (( n < 993 )); then
            group_base 17d6711a3e
            src=$firs
            exe=$bin/ee-sim-013c27381a
        else
            group_base 47154a0c78
            src=$reef
            exe=$bin/ee-sim-47154a0c78
        fi
        for tag in "${orders[@]}"; do
            target=$work/$folder/$tag/$n
            alert_branch "$src/selfplan/$n" "$target" "$tag" "$seat" 2700000 "$end"
            guard_args+=(--trial "$tag" "$target")
        done
    done
}
guard_scores() {
    python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing \
        "${guard_args[@]}" >"$work/$1.csv"
}
places=('997 1' '1007 2' '993 1')
orders=(earlysevere earlyhalf earlyfair earlykeep)
guard_trials draw 5160
guard_scores draw
places=('997 1' '1007 2' '983 1' '980 2')
orders=(earlykeep)
guard_trials placed 9000
guard_scores keeptrial
orders=(earlyhalf earlyfair)
guard_trials placed 9000
guard_scores keepmore
places=('997 1')
orders=(campwatch keepwatch)
guard_trials guardera 6960
python3 -I "$p/force_supply.py" --group "$work/guardera/campwatch/997" >"$work/camp997.csv"
python3 -I "$p/force_supply.py" --group "$work/guardera/keepwatch/997" \
    --against "$work/placed/earlykeep/997" >"$work/keep997.csv"
orders=(lastpay lastpush keeppay keeppush)
guard_trials pressure997 9000
guard_scores draw997
python3 -I "$p/defense_funding.py" "${guard_args[@]}" >"$work/defense997.csv"
for name in draw keeptrial keepmore camp997 keep997 draw997 defense997; do
    cmp "$work/$name.csv" "docs/Ai/results/classic_pressure_$name.csv"
done
```

## How often should a moving guard receive its attack order?

In four games we [traced the guard's previous target](../../tools/classic_ai/pilots/recovery/aimwatch.patch)
when it still selected the same enemy. The trace was limited to land
army and reserve groups on defence with the full post search enabled.
All four observers matched the original replay through their cutoff.

| Seed and seat | From minute 45 to | Moving | Attacking a different target | Idle |
|---|---:|---:|---:|---:|
| 997 P1 | 91 | 1,012 | 318 | 3 |
| 1005 P1 | 98 | 1,373 | 237 | 27 |
| 1002 P2 | 104 | 113 | 29 | 2 |
| 1007 P2 | 98 | 1,285 | 550 | 0 |

These are decisions. A single soldier can account for many of them.
All 3,783 moves reported a target of `-1`. A moving soldier could
be pursuing an old command or walking for another reason. Trusting the
group's chosen enemy during the walk makes a difference to the fight.

| [Change from normal](results/classic_pressure_guardapproach.csv) | Citizen combat deaths | Workers left | Soldiers left | Soldier deaths | Deposits | Military exchange |
|---|---:|---:|---:|---:|---:|---:|
| Skip the order only when the move shows the chosen enemy | 0 | 0 | 0 | 0 | 0 | 0 |
| Repeat while moving only during every third game second | +82 | −115 | −16 | −46 | −9,835 | −1,230 |
| Repeat while moving only within weapon range plus two tiles | +34 | −82 | −18 | −31 | −11,492 | +1,570 |

The latter two saved 36 citizens on 1002 each. On 997 they lost
87 and 59 extra citizens respectively. Both left smaller armies.
Keep the live orders. A better test would examine **which enemy**
pulls a guard away from a threatened worker.

To repeat, use the same `reef` controls and `alert_branch` as above.

```bash
group_base 47154a0c78
exe=$bin/ee-sim-47154a0c78
args=()
for spec in '997 1 91' '1005 1 98' '1002 2 104' '1007 2 98'; do
    read -r n seat stop <<<"$spec"
    for tag in aimwatch aimorder aimpace aimclose; do
        out=$work/aim/$tag/$n
        alert_branch "$reef/selfplan/$n" "$out" "$tag" "$seat" 2700000 "$((stop*60))"
        if [[ $tag == aimwatch ]]; then
            cmp -n "$(wc -c <"$out/ticks")" "$out/ticks" "$reef/selfplan/$n/resume-2700000/ticks"
            awk '/guard.repeat / {for(i=1;i<=NF;i++)if($i~/^action=/)a[$i]++}
                 /guard.repeat .*action=move/ && !/target=-1 / {exit 1}
                 END {for(k in a)print k,a[k]}' "$out/game.log"
        else
            args+=(--trial "$tag" "$out")
        fi
    done
done
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing \
    "${args[@]}" >"$work/guardapproach.csv"
cmp "$work/guardapproach.csv" docs/Ai/results/classic_pressure_guardapproach.csv
```
