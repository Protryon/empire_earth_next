# What can a town pay for when its army is gone?

In the [High game with a single hospital](CLASSIC_HOME_HOSPITALS.md#the-high-playtest-map)
Rome had four idle producers and 41 requests for Arquebusiers
at 12,600,251 ms. It held 9,355 food, 10,183 wood, 1,179 gold
and 1,234 iron. The next age wanted 4,620 food and 2,244 of
each metal. One Arquebusier cost 40 food and 40 iron.

The [emergency rule](CLASSIC_DEFENDER_INCOME.md) already tried
one fighter from a free producer if the ordinary budget failed.
Two things prevented that here.

* The AI counted two paid military orders. Both were frigates at
  dock 33554491. One was in production and one was waiting.
* The last income period delivered 38 iron. This would not cover
  twice the price of a soldier. Even with better income, making
  up the whole iron shortage in one period was a much higher bar.

From minute 200 through 225, 75 of 98 recorded checks had fewer
than eight troops facing stronger opposition. All 75 had paid
military training. In 61 checks the only orders were frigates.
The [queue reader](results/classic_pressure_romequeues.csv) found five
of those 61 checks met the existing price test, plus 28 that
could meet a less restrictive test. These are repeated checks,
and technology, citizen food and orders can still change before
the AI tries to buy a unit.

## The two trials

* `lastfour` leaves the normal budget and current emergency
  rule first. Only if both fail, try a last pass from Bronze
  with fewer than four troops. Keep the same checks for a
  stronger threat, population room, worker recovery, paid
  training, a free producer, an existing request and a distant
  age target. Keep food for at least two citizens. Every resource
  spent below its age target must have delivered at least twice
  its price in the last income period. That price no longer
  includes the whole age shortfall. A charge can touch the slowest
  resource. There is a risk of repeated purchases delaying the age.
* `dockfour` adds one change to that rule. From Bronze, sea
  orders no longer count as replacements for an emergency land
  fighter in either emergency pass. All other callers still
  count ships.

An `urgent.train` message records a successful extra purchase
in the last pass. The [reader](../../tools/classic_ai/pilots/recovery/budget_alarms.py)
requires a matching successful single training receipt, checks
the price and army size and compares the first changed tick
with the first purchase. The pre-existing pass still records
`relief.train`.

## Eight Low games with repeated danger

We selected the eight [raid study](CLASSIC_RAID_EXITS.md) seats
with at least ten `next.view` reports from Bronze, at least
twelve citizens, fewer than eight troops and higher threat than
army strength after minute 60. We observed production about
every fifteen seconds when the script budget allowed it.
An initial diagnostic paired an old militia script with the
observer and failed the tick comparison. We discarded it.
The [replacement](results/classic_pressure_forcelines.csv) changes
only the army observer. All eight repeated the control ticks
from the saved game through minute 150.

Of 1,855 checks with up to 24 troops from Bronze, 666 saw a
stronger threat against fewer than eight troops. Of those,
342 had no paid military training, 326 protected the entire
age reserve and 309 had at least one request which a producer
could fill at the current stock but the budget refused. None
passed the original emergency price test at the sampled instant.
The new pass found 126 potential opportunities. Ordinary
purchases between samples remain possible.

| Eight towns after minute 60 | Current | `lastfour` |
| --- | ---: | ---: |
| Citizen combat deaths | 618 | 533 |
| Soldiers lost | 1,364 | 1,398 |
| Buildings lost | 550 | 536 |
| Workers left | 706 | 774 |
| Soldiers left | 111 | 94 |
| Enemy workers left | 1,376 | 1,375 |
| Enemy soldiers left | 680 | 715 |
| Deposits | 537,499 | 553,928 |
| Military exchange | +18,425 | +16,420 |

Seven games bought [76 extra fighters](results/classic_pressure_lastfourorders.csv).
On 1173 there was no purchase and every tick matched. In the
ten minutes after the first order, the 119 army samples had
69 observations of zero troops before and ten after. Citizen
deaths in these short windows fell from 68 to 59. The
[full results](results/classic_pressure_lastfourtowns.csv) include
42 more workers on 1182 alone.

In the three most exposed towns, [excluding ships](results/classic_pressure_dockfourtowns.csv)
changed the orders on 1176, which had 23 matched checks with
only sea production. Compared with `lastfour` it bought five
more [fighters](results/classic_pressure_dockfourorders.csv) and reached
one more age. The town lost eleven extra citizens. Both versions
had identical tick histories on 1180 and 1182. We report
unmatched queue readings separately because orders can change
during a single update.

## Sixteen additional Prehistoric starts

The [same sixteen controls](CLASSIC_HOME_HOSPITALS.md)
from 1185 to 1200 played `lastfour` through minute 150.
Only 1198 changed. The [six orders](results/classic_pressure_guardfinal_orders.csv)
started at 106:56. It finished with 29 more workers, five fewer
soldiers, three fewer citizens killed and 42 extra soldiers lost.
[Deposits](results/classic_pressure_guardfinal.csv) rose 4,617 and
military exchange worsened by 4,930. [Purchases](results/classic_pressure_guardfinal_spend.csv)
include all military spending. Both versions won one game,
lost two and left thirteen unfinished. The eight selected
positions overstate how often the rule matters.

## Returning to Rome

We repeated each [High game](CLASSIC_HOME_HOSPITALS.md#the-high-playtest-map)
with the production observer. All 16,860 recorded lines per
game matched. We verified saves at 165 and 200 minutes, then
compared the last 75 minutes from the first save. Only Rome
changes. A second observer logged the producer, slot, class and
domain of the paid military orders. Both queue replays also
matched their original histories. All games ran to the limit.

| Rome from 165 to 240 | Current | `lastfour` | `dockfour` | One hospital | With `lastfour` | With `dockfour` |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Extra orders | 0 | 4 | 4 | 0 | 0 | 8 |
| Citizen combat deaths | 218 | 194 | 188 | 225 | 225 | 167 |
| Soldiers lost | 100 | 96 | 81 | 142 | 142 | 163 |
| Workers left | 99 | 100 | 131 | 64 | 64 | 82 |
| Soldiers left | 32 | 64 | 77 | 5 | 5 | 16 |
| P1 soldiers left | 117 | 59 | 65 | 210 | 210 | 182 |
| Deposits | 42,941 | 37,087 | 40,333 | 45,700 | 45,700 | 44,466 |
| P1 deposits | 62,814 | 93,345 | 86,363 | 72,617 | 72,617 | 72,975 |
| Military exchange | +2,120 | −95 | +150 | −960 | −960 | +2,975 |

With a single hospital, the first extra order at 201:01 was
an Arquebusier costing 40 iron after an income period of 142
iron. In the next ten minutes, deaths of citizens fell from
30 to seven, and samples with no land troops from 19 of 20
to zero. Rome still had a large military deficit at four hours.
With the original hospital plan, Rome kept more troops but P1
also deposited much more. This is one map under two different
construction plans.

| Starting position | Both trials | Extra orders | Also exclude ships |
| --- | --- | --- | --- |
| Original | [Scores](results/classic_pressure_quarters.csv) | [Receipts](results/classic_pressure_quarters_lastfour.csv) | [Receipts](results/classic_pressure_quarters_dockfour.csv) |
| One hospital | [Scores](results/classic_pressure_workshop.csv) | [Receipts](results/classic_pressure_workshop_lastfour.csv) | [Receipts](results/classic_pressure_workshop_dockfour.csv) |

## Reproduction

Use the [hospital verification](CLASSIC_HOME_HOSPITALS.md#reproduction)
including the `wardsun` and `finals` games, the `march` control
saves, the pinned runner and simulator and the
[alert_branch](CLASSIC_EARLY_RESPONSE.md#reproduction) helper.
Prepare the overlays from this revision. Run from the repository
root in Bash. The output names omit the `classic_pressure_` prefix.

```bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
exe=$bin/ee-sim-21cd0102dd
export EE_AI_EXP=deposits,spending
group_base a0f71d8ec4
for pair in '1176 1' '1182 2' '1180 2' '1183 2' '1181 1' '1175 2' '1179 1' '1173 1';do
    read -r n seat <<<"$pair"
    tags=(linewatch lastfour)
    case $n in 1176|1182|1180) tags+=(paidtypes dockfour) ;; esac
    for tag in "${tags[@]}";do
        alert_branch "$work/march/selfplan/$n" "$work/orders/$tag/$n" "$tag" "$seat" 3600000 9000
    done
done
for n in {1185..1200};do
    play_pressure "$work/finals" lastfour "$n" "$((1+(n%4)/2))" 9000
done
group_base 6f249e5364
n=1323416794
for pair in 'benchincome quarters' 'benchsolo workshop';do
    read -r old g <<<"$pair"
    policy=${old}line
    cp -r "$work/scripts/$old" "$work/scripts/$policy"
    src=$work/wardsun/$policy/$n
    control=$work/scripts/$policy/classic_lua
    cp "$work/scripts/linewatch/classic_lua/army.lua" "$control/"
    mkdir -p "$(dirname "$src")"
    python3 -I "$runner/tools/classic_ai/local_duel.py" "$src" --exe "$exe" --seed "$n" \
        --seconds 14400 --incumbent "$base" --candidate "$control" --candidate-seat 2 \
        --resources high --opponent-civ "Byzantine Rome" --local-player-limits \
        --verify-save-at-ms 9900000 12000000
    for tag in lastfour dockfour paidtypes; do
        mkdir -p "$work/$g/$tag"
        python3 -I "$runner/tools/classic_ai/local_trial.py" "$work/$g/$tag/$n" --exe "$exe" \
            --incumbent "$base" --control "$control" --source "$src" --candidate-seat 2 \
            --at-ms 9900000 --until-seconds 14400 --candidate "$work/scripts/$tag/classic_lua"
    done
done
d="$work/orders"
python3 -I - "$p" "$d" >"$work/forcelines.csv" <<'PY'
from pathlib import Path
import sys
sys.path.insert(0,sys.argv[1])
import guard_queues as q,window_pairs
d=Path(sys.argv[2])
rows=[]
for n in [1176,1182,1180,1183,1181,1175,1179,1173]:
    obs=d/'linewatch'/str(n)
    paid=d/'paidtypes'/str(n) if n in (1176,1182,1180) else None
    if paid:window_pairs.check(obs,paid,["army.lua","units.lua"])
    rows.append(q.row("linewatch",*q.replay(obs,"army.lua"),obs,paid))
window_pairs.write(sys.stdout,rows)
PY
out="$work/lastfourtowns"
args=()
for n in 1176 1182 1180 1183 1181 1175 1179 1173;do
    for t in lastfour;do
        f="$work/orders/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${args[@]}" >"$out.csv"
python3 -I "$p/budget_alarms.py" --urgent --saved "$work/orders/lastfour/1176" "$work/orders/lastfour/1182" "$work/orders/lastfour/1180" "$work/orders/lastfour/1183" "$work/orders/lastfour/1181" "$work/orders/lastfour/1175" "$work/orders/lastfour/1179" "$work/orders/lastfour/1173" > "$work/lastfourorders.csv"
out="$work/dockfourtowns"
args=()
for n in 1176 1182 1180;do
    for t in dockfour;do
        f="$work/orders/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${args[@]}" >"$out.csv"
python3 -I "$p/budget_alarms.py" --urgent --saved "$work/orders/dockfour/1176" "$work/orders/dockfour/1182" "$work/orders/dockfour/1180" > "$work/dockfourorders.csv"
d="$work"
python3 -I - "$p" "$d" >"$work/romequeues.csv" <<'PY'
from pathlib import Path
import sys
sys.path.insert(0,sys.argv[1])
import guard_queues as q,window_pairs
d=Path(sys.argv[2])
rows=[]
n=1323416794
for g,tag in [("quarters","benchincome"),("workshop","benchsolo")]:
    base=d/"wardsun"/tag/str(n)
    watch=d/"wardsun"/(tag+"line")/str(n)
    q.verify(base,watch,2,"army.lua")
    assert (base/"ticks").read_bytes() == (watch/"ticks").read_bytes()
    paid=d/g/"paidtypes"/str(n)
    assert Path(q.arrivals.source(paid)[0]["source"]).resolve()==watch.resolve()
    seed,seat,start,end=q.replay(paid,"units.lua")
    rows.append(q.row(tag,n,2,start,end,watch,paid))
    rows.append(q.row(tag,n,2,12000000,13500000,watch,paid))
window_pairs.write(sys.stdout,rows)
PY
d="$work"
for g in quarters workshop; do
    args=()
    for tag in lastfour dockfour; do
        f="$d/$g/$tag/1323416794"
        args+=(--trial "$tag" "$f")
        python3 -I "$p/budget_alarms.py" --urgent --saved "$f" > "$work/${g}_${tag}.csv"
    done
    python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${args[@]}" > "$work/${g}.csv"
done
out="$work/guardfinal"
positions=()
for n in 1185 1186 1187 1188 1189 1190 1191 1192 1193 1194 1195 1196 1197 1198 1199 1200; do positions+=(--pair "$work/finals/selfplan/$n" "$work/finals/lastfour/$n");done
args=(--label lastfour --module units.lua "${positions[@]}")
python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$out.csv"
python3 -I "$p/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
wc -l "$out.csv" "${out}_spend.csv"
python3 -I "$p/budget_alarms.py" --urgent --games "$out.csv" "$work/finals/selfplan" "$work/finals/lastfour" >"${out}_orders.csv"
```
