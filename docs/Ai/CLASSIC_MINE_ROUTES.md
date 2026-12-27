# Worker reassignments and raids on the way to a mine

Keep the existing defaults for now. Two experiments addressed real
problems in the worker logs. Reducing stops helped on the initial
maps, then hurt on fresh maps. Pausing replacements to a mine saved
workers immediately, yet one of the replacement jobs sent a worker
past the same archers. The [mine approach](#a-quiet-mine-can-have-a-lethal-approach)
and [individual worker traces](#follow-the-first-worker) show why.

All games start in Prehistoric with Classic on both sides, random
civilizations and a 12,000 second limit. A win, loss or time limit
is the result of that game. Other end comparisons use the last
economy sample reached by **both** games. Income measures the
increase in gathered resources. Deliveries use deposits. Military
exchange is the cost of enemy military losses minus the cost of our
own, so a higher value favors us. Death counts below refer to land
citizens killed in combat unless a row specifies otherwise. A clock
or an ID names a particular replay.

We use two controls because the
[worker handoff](CLASSIC_MINE_HANDOFF.md) and
[field change](CLASSIC_FIELD_ROUTES.md) landed while we were
testing. Each pair uses the same control revision in both games.
The early cohort has more seats selected for poor performance.
Do not use the win rate difference between cohorts as an estimate
of the effect of those two fixes.

## Let active gatherers finish a trip

From Copper onward, the [pilot](../../tools/classic_ai/pilots/recovery/flow_jobs.patch)
can offer a working gatherer another
job without first sending a stop. A gather order for the same target
lets work continue. An order for a different target still takes
effect immediately. A worker who gets no replacement order can keep
gathering. Waiting workers, builders and idle workers keep their old
rules. This leaves the opening and Deathmatch unchanged.

[Single-worker tests](CLASSIC_GATHER_RESETS.md) showed why a redundant
stop was expensive. We compared this change alone (`flowJobs`) with
80dd8bc83f on [16 maps](results/classic_gather_orders.csv), before
the farm and miner reassignment fixes. On six maps we deliberately
chose seats where the problem was frequent. We then ran ten others.

The [order counts](results/classic_gather_orders_repeats.csv) start
at the first Copper sample and stop at the last common economy
sample. Each repeat is a successful single-worker stop and gather on
the same turn, for the same target as the previous gather within
12 seconds. Group orders can hide intervening assignments.

| Measure | Control | Change | Pairs with fewer |
|---|---:|---:|---:|
| Single-unit stops | 11,826 | 3,130 | 16/16 |
| Stop then gather | 10,791 | 2,681 | 16/16 |
| Repeated stop on the same job | 4,090 | 774 | 15/16 |
| Fourth or later repeat in a row | 1,377 | 43 | 10/16 |
| Longest streak on any map | 42 | 7 | 11/16 |

Overall deliveries rose 8.5%. The ten follow-up maps alone delivered
52,952 more, averaging +5,295 with a median of +3,005.5. Five gained
and five lost. Those ten saved 177 citizens in total, but map 2852
accounted for 474 fewer deaths. The median change on the ten was
**38.5 more deaths**. Better production still leaves a defense problem.

| Across 16 maps | Control | Change | Mean difference | Median difference |
|---|---:|---:|---:|---:|
| Resources delivered | 2,050,864 | 2,226,115 | +10,953 | +11,402 |
| Own citizens killed | 3,546 | 3,210 | −21 | −9.5 |
| Enemy citizens killed | 1,312 | 2,054 | +46.4 | +20.5 |
| Military exchange | −99,455 | −37,720 | +3,858 | +4,105 |
| Army left | 714 | 1,118 | +25.3 | +9.5 |
| Wins / losses / time limits | 1 / 5 / 10 | 3 / 4 / 9 | | |

[Windows from the first changed order](results/classic_gather_orders_windows.csv)
show an early cost. After 15 minutes, deliveries rose on 12 maps.
Military exchange fell on 11. After 30 minutes, the 15 complete pairs
had 23 more citizens killed and +14,539 deliveries. Income is the
change between economy samples around the window. Combat counts
come from the event log.

| Game minutes | Pairs | Mean income change | Median | Own deaths, total | Exchange, median |
|---|---:|---:|---:|---:|---:|
| 5 | 16 | +19 | +16.5 | +3 | −5 |
| 15 | 16 | +209 | +166.5 | −26 | −335 |
| 30 | 15 | +969 | +855 | +23 | −605 |

## A quiet mine can have a lethal approach

In one game the iron mine at (43, 29) on 2869 still had work
available. Raiders could hit workers heading out from the town
at (31, 45) well before the patch. Looking only for enemies near
the destination missed the danger. Closing the mine after every
death would also interrupt people already working it.

The [mine pilot](../../tools/classic_ai/pilots/recovery/mine_routes.patch)
changes militia and resource management to use
the worker's accepted assignment at the time of a hit. The
[builder handoff](CLASSIC_MINE_HANDOFF.md) matters here. A worker
sent to build may have left the mine long ago.

* Record positive damage from a hostile player to a citizen with
  a gold, iron or stone assignment. The worker must be moving or
  gathering that resource, more than 12 tiles from it. A move has
  no reliable target. The last accepted order is an estimate.
* Count a death with a killer within 15 seconds of the hit. A
  conversion, class change or late death does not count. A lethal
  first hit can go unseen if the worker is gone before the callback.
* Two such deaths for one patch within 90 seconds stop new trips
  from more than ten tiles away for three minutes. Leave the crew
  in place. Workers nearby can take the job if ordinary checks
  for enemies and towers pass. The patch reopens automatically.
* The hiring calculation counts people already at the mine and
  excludes distant vacancies during the pause. The game log shows
  `route` in the town's `supply.mines` report and `resource.wait`
  on the first rejected trip. Looking at the job count alone does
  not use up the warning. The rule starts in Copper and excludes
  Deathmatch.

### Replay the actual decision

The [initial comparisons](results/classic_mine_routes_initial.csv)
exercise the two changes separately and together on 7bcb9e9a3b.
`home` is the default there. `mineRoad` adds only the route check,
`flowJobs` changes gatherer release and `mineFlow` combines them.
The three maps helped us diagnose both problems. Together the two
changes saved 75 citizens and delivered 38,078 more resources.
The 2869 loss reached the time limit and 2857 went from the time
limit to victory. On 2851 deaths rose by 11.

We [isolated the route check](results/classic_mine_routes_isolated.csv)
on top of the gatherer change. On 2869 it first removed a fifth
citizen order at 4,272,722 ms. At 4,294,268 ms it refused a long trip
to iron 316. On 2851 the first change was a new target for worker
33556067 at 5,679,881 ms, from gold 230 to resource 446. The third
map, 2857, did not change.

[Repeat each decision](results/classic_mine_routes_windows.csv)
with 0, 1, 5 and 10 extra random draws before the relevant AI
update. Both sides of a pair take the same draws. Reject a pair
unless the previous commands, first differing orders and turn
still match. These eight pairs represent two situations.

| Map | Time after decision | Citizen deaths | Income | Military exchange |
|---|---:|---:|---:|---:|
| 2869 | 5 min | 124 → 84 | 16,532 → 14,972 | 0 → 0 |
| 2869 | 30 min | 345 → 285 | 104,080 → 118,502 | −7,190 → −5,310 |
| 2851 | 5 min | 32 → 32 | 15,488 → 15,408 | +1,895 → −80 |
| 2851 | 30 min | 161 → 157 | 89,354 → 94,276 | +5,920 → +9,695 |

All eight initially gave up some production. All eight gained
income after half an hour. On 2869 fewer workers died over that
half hour in all four sequences. On 2851 two gained and two lost.
At the final common sample on 2851, one large improvement outweighed
three increases in deaths. The total fell by 40 but the median
increased by 20.5.

On the first eight new maps the guard changed three games on top
of `flowJobs`. Deliveries rose in all three, by 48,733 in total.
Deaths fell by 98 and military exchange fell by 3,765. A win on
2884 ran to the time limit while a timeout on 2890 became a win.

## Fresh maps

Keep both seats at 7bcb9e9a3b except for the tested changes. The first eight maps
are seeds 2884–2891, followed by 2892–2899. Odd seeds test seat two
and even seeds test seat one. We chose the seeds and seats before
seeing outcomes. The experiment starts in Prehistoric. Every map
reached Bronze on both policies.

The [broad gatherer change alone](results/classic_gather_orders_fresh.csv)
lost ground on the first eight. It delivered 31,431 fewer resources
and lost 245 more citizens in aggregate. The median differences were
−2,205.5 deliveries and −0.5 deaths. Its four wins, one loss and
three time limits compare with six wins, one loss and one time limit
in the control. This result is sensitive to one town's collapse.

[Combining the changes](results/classic_mine_routes.csv) reduced
[repeats](results/classic_gather_orders_repeats_fresh.csv) in every
pair. Repeats fell from 2,286 to 551 and streaks of four or more
from 723 to 32, counting the fourth and later repeats. At 30 minutes
after the first change, [14 pairs](results/classic_gather_orders_windows_fresh.csv)
still had both players. Eleven had higher military exchange. Eleven
also had lower income. In the first seven complete pairs, food
accounted for 3,524 of the 5,977 missing resources and there were
65 more troops across the seven towns.

| All 16 fresh maps | Control | Both changes | Mean difference | Median difference |
|---|---:|---:|---:|---:|
| Own citizens killed | 1,051 | 1,398 | +21.7 | 0 |
| Enemy citizens killed | 3,378 | 2,663 | −44.7 | −12 |
| Resources delivered | 1,774,907 | 1,769,156 | −359 | −518 |
| Delivery lead over opponent | 624,648 | 453,603 | −10,690 | −3,404 |
| Military exchange | +26,740 | +49,635 | +1,431 | +462.5 |
| Army left | 1,910 | 1,562 | −21.8 | −20 |
| Enemy towers destroyed | 99 | 74 | −1.6 | −0.5 |
| Wins / losses / time limits | 12 / 1 / 3 | 9 / 1 / 6 | | |

Bronze came 7.4 seconds sooner on average and 9.0 seconds sooner
at the median. Eleven of sixteen were faster. Thirteen controls and
twelve trials reached Dark. Among the eleven that both reached it,
the trial was 102 seconds slower on average and 103 seconds slower
at the median.

### Did one collapse decide the result?

On 2886 the first change released three workers at 3,119,104 ms.
Both policies sent them to gold 272. Dropping the extra stops also
affects workers leaving other jobs. The trial lost after 166 minutes.
At the time limit the original had only 28 workers and one soldier
left. The trial with the mine rule and the one without it produced
identical commands and ticks.

[Repeating the decision](results/classic_gather_orders_collapse.csv)
with the same four draw counts gives one control loss and two
trial losses. Half an hour after the change, exchange improved
in all four and income fell in three. At the final common sample,
deliveries fell in all four, with a median change of −14,754.5.
The original 338 additional citizen deaths fell to a median of
69.5 across the repeats. The large loss exaggerates the size of
the effect. The repeated production loss still deserves attention.

A useful next test is to distinguish a redundant restart from
a worker switching resources. Preserve the original stopping
behavior for real job changes.

## Mine rule with the shipped economy

On the three initial maps only 2869 changed orders with the mine
rule alone. At the control's defeat the trial had lost 268 fewer
citizens and delivered 16,638 more resources. Its military exchange
was 4,890 worse. It lasted to the time limit.

[Sixteen fresh maps](results/classic_mine_routes_default.csv)
gave 12 wins, one loss and three time limits with either policy.
Only 2887 changed orders. Both lost. The trial lasted another
329 seconds, lost 39 fewer citizens and delivered 3,306 fewer
resources, with an exchange 2,495 worse.

On 2896, the iron site report switched from `open` to `route`.
For one update the town reported one fewer patch job, one fewer
land worker needed and one fewer citizen wanted. All commands and
ticks matched. The replay check allows a lower forecast only with
a matching site warning on the same update. It still checks stocks,
population, other orders and the opponent.

### How many different games did the repeats produce?

The [history check](results/classic_mine_routes_histories.csv)
compares the entire tick stream, economy samples and game log with
AI print statements removed. That keeps orders, damage, deposits and
deaths for both players. `first_control`, `first_trial` and
`first_pair` give the first draw count producing the same history
for either side and for both together. `first_with_prints` also
requires identical diagnostic lines apart from the draw receipt.
The checks that establish matching opening histories and the first
changed order run before this comparison.

Of [eight paired repeats](results/classic_mine_routes_default_windows.csv)
on the two affected maps, **six produced different pairs**. On
2869 the 0, 1 and 5 draw runs played identically. Five draws changed
the timing of a few `army.task` messages. Ten draws
reversed the late result, with the control reaching the time limit
and the trial losing. On 2887 all four histories differed. The
earlier repeats with `flowJobs` and the four 2886 collapse repeats
all had different paired histories.

### Follow the first worker

On 2869 at 5,156,108 ms, worker 16777804 at (44, 45) received a
gather order for 622 instead of iron 316. In the control the worker
switched to another job before a horseman killed them while building
242 seconds later. In the trial they took no damage over 30 minutes
and delivered 225 food against 15. The original death was well away
from the mine. This trace cannot establish that the mine itself was
unsafe.

On 2887 at 6,100,541 ms, worker 33554454 at (57, 40) switched from
iron 303 to resource 432, then to a farm. The control worker died to
an archer near (63, 40) after 15.105 seconds. The trial worker died
near (64, 39) after 17.898 seconds. Neither delivered anything.
The [worker records](results/classic_mine_routes_workers.csv)
match across the four draws for each case. Times are milliseconds
after the changed order. Activity is the job at death.

### What the town gained and lost

Count each different pair once. These are six continuations of two
decisions. They do not represent six independent maps. The table
uses the [common economy samples](results/classic_mine_routes_income.csv)
and the combat events up to each time limit.

| Time | Measure | Control | Trial | Median change | Better pairs |
|---|---|---:|---:|---:|---:|
| 5 min | Own citizens killed | 96 | 72 | −2.5 | 6/6 |
| 5 min | Income | 25,279 | 26,125 | +148 | 5/6 |
| 5 min | Wood | 7,498 | 8,343 | +150 | 6/6 |
| 5 min | Military exchange | −950 | −2,400 | −375 | 2/6 |
| 30 min | Own citizens killed | 520 | 525 | −3.5 | 3/6 |
| 30 min | Income | 139,130 | 142,592 | −17.5 | 3/6 |
| 30 min | Iron | 11,756 | 11,808 | +144 | 5/6 |
| 30 min | Own military cost lost | 50,100 | 59,230 | +1,012.5 | 0/6 |
| 30 min | Military exchange | −12,775 | −24,305 | −1,310 | 0/6 |

Wood accounted for 845 of the 846 extra resources in five minutes.
Iron production held up in five of six cases over 30 minutes. Our
own military losses cost more in every case. The short-term civilian
gain warrants more work, particularly on the route of the next job
and on reinforcements at home. Avoiding the mine alone leaves the
same approach open for other orders.

## Reproduce

Use this report's revision at the repository root with the game
data in `build/data-root`. Set `exe` to the absolute path of the
[PGO simulator](CLASSIC_WEAPON_FACTORS.md) and `base` to a new
absolute directory. The Linux executable we used had SHA-256
`32ce3007918d06458291e8ccab3a4480b78eb9241668ef7cc1c445ef07f2c5d2`.
The commands below run the games serially. We ran independent
games in parallel. Each control also carries the zero-draw marker.
The checks compare all sixteen output tables.

```bash
set -euo pipefail
: "${exe:?Set exe to the simulator}" "${base:?Set base to a fresh directory}"
p=tools/classic_ai/pilots/recovery
tables=docs/Ai/results
export EE_AI_EXP=deposits,spending
duel() {
    local seed=$1 seat=$2 policy=$3 out
    out="$bank/games$seat/rng${policy}00/$seed"
    mkdir -p "$(dirname "$out")"
    (cd "$bank/live" && python3 -IB tools/classic_ai/local_duel.py "$out" --exe "$exe" \
        --seed "$seed" --seconds 12000 --random-civ --candidate "$bank/arms/rng${policy}00" --candidate-seat "$seat")
}
prepare() {
    bank="$base/$1"
    mkdir -p "$bank/live/build" "$bank/arms/rnghome00" "$bank/arms/rngflowJobs00"
    git archive "$2" data/ai data/db data/lang tools | tar -xf - -C "$bank/live"
    ln -s "$PWD/build/data-root" "$bank/live/build/"
    python3 -IB "$p/copper_roll.py" "$bank/live/data/ai/classic_lua/main.lua" "$bank/arms/rnghome00/main.lua" 0
    cp "$bank/arms/rnghome00/main.lua" "$bank/arms/rngflowJobs00/"
}
panel() {
    local csv=$1 baseline=$2 trial=$3
    shift 3
    python3 -IB "$p/copper_counterfire.py" "$bank/games"{1,2} "$bank/$csv.csv" "$bank/$trial-$csv.csv" \
        --seconds 12000 --baseline "$baseline" --trial "$trial" --modules "$@"
}
run() {
    local csv=$1 seed seat offset name
    shift
    while IFS=, read -r seed seat offset; do
        if [[ $seed != seed ]]; then
            for name in "$@"; do duel "$seed" "$seat" "$name"; done
        fi
    done < "$bank/$csv.csv"
}
# Apply the gather-only experiment to each control.
flow() {
    patch -s --fuzz=0 -o "$bank/arms/rngflowJobs00/econ.lua" \
        "$bank/live/data/ai/classic_lua/econ.lua" < "$p/flow_jobs.patch"
}
repeats() {
    python3 -IB - "$p" "$bank/games" "$1" > "$bank/interruptions.csv" <<'PY'
import csv, sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
from gather_resets import game_log, observe
out = None
with open(sys.argv[3]) as f:
    for row in csv.DictReader(f):
        seed, policy = row["seed"], row["policy"]
        path = Path(sys.argv[2]+row["seat"], "rng"+policy+"00", seed, "game.log")
        for counts in observe(game_log.path_lines(path), end=int(row["sample_ms"])):
            if str(counts["seat"]) == row["seat"]:
                entry = dict(seed=seed, policy=policy, **counts)
                if out is None:
                    out = csv.DictWriter(sys.stdout, entry, lineterminator="\n")
                    out.writeheader()
                out.writerow(entry)
                break
        else:
            raise ValueError(path)
PY
}

prepare old 80dd8bc83f
flow
printf '%s\n' seed,seat,offset 2851,2,0 2871,1,0 2869,1,0 2857,1,0 2853,2,0 2856,2,0 \
    2848,1,0 2850,1,0 2852,2,0 2858,1,0 2864,1,0 2865,2,0 2866,1,0 2867,2,0 2868,1,0 2870,1,0 > "$bank/old.csv"
run old home flowJobs
panel old home flowJobs econ.lua
python3 -IB "$p/tower_orders.py" "$bank/games" "$bank/flowJobs-old.csv" \
    --policies home flowJobs --decision allocation --counts 0 > "$bank/windows.csv"
repeats "$bank/flowJobs-old.csv"
cmp "$bank/flowJobs-old.csv" "$tables/classic_gather_orders.csv"
cmp "$bank/windows.csv" "$tables/classic_gather_orders_windows.csv"
cmp "$bank/interruptions.csv" "$tables/classic_gather_orders_repeats.csv"

prepare new 7bcb9e9a3b
for name in mineRoad mineFlow; do
    mkdir -p "$bank/arms/rng${name}00"
    cp "$bank/arms/rnghome00/main.lua" "$bank"/live/data/ai/classic_lua/{resource,militia}.lua "$bank/arms/rng${name}00/"
    patch -s -d "$bank/arms/rng${name}00" -p1 --fuzz=0 < "$p/mine_routes.patch"
done
flow
cp "$bank/arms/rngflowJobs00/econ.lua" "$bank/arms/rngmineFlow00/"
printf '%s\n' seed,seat,offset 2869,1,0 2851,2,0 2857,1,0 > "$bank/initial.csv"
for i in 0 1; do
    { echo seed,seat,offset
      for ((s=2884+8*i; s<2892+8*i; s++)); do echo "$s,$((1+s%2)),0"; done
    } > "$bank/group$i.csv"
done
run initial home flowJobs mineRoad mineFlow
run group0 home flowJobs mineRoad mineFlow
run group1 home mineRoad mineFlow
for group in initial group0 group1; do
    panel "$group" home mineRoad resource.lua militia.lua
    panel "$group" home mineFlow resource.lua militia.lua econ.lua
    if [[ $group != group1 ]]; then
        panel "$group" home flowJobs econ.lua
        cp "$bank/$group.csv" "$bank/$group-route.csv"
        panel "$group-route" flowJobs mineFlow resource.lua militia.lua
    fi
done
awk 'FNR==1 && NR>1 {next} {print}' "$bank"/{flowJobs-initial,mineRoad-initial,mineFlow-initial}.csv > "$bank/initial-all.csv"
awk 'FNR==1 && NR>1 {next} {print}' "$bank"/mineFlow-group{0,1}.csv > "$bank/both.csv"
awk 'FNR==1 && NR>1 {next} {print}' "$bank"/mineFlow-{initial,group0}-route.csv > "$bank/routes.csv"
cmp "$bank/initial-all.csv" "$tables/classic_mine_routes_initial.csv"
cmp "$bank/both.csv" "$tables/classic_mine_routes.csv"
cmp "$bank/routes.csv" "$tables/classic_mine_routes_isolated.csv"
cmp "$bank/flowJobs-group0.csv" "$tables/classic_gather_orders_fresh.csv"
awk 'FNR==1 && NR>1 {next} {print}' "$bank"/mineRoad-group{0,1}.csv > "$bank/default.csv"
cmp "$bank/default.csv" "$tables/classic_mine_routes_default.csv"

repeat_decision() {
    local seed=$1 kind=$2 source=$3 baseline=$4 trial=$5 at seat name count args
    awk -F, -v seed="$seed" 'NR==1 || $1==seed' "$bank/$source.csv" > "$bank/selected.csv"
    seat=$(awk -F, 'NR==3 {print $2}' "$bank/selected.csv")
    at=$(python3 -IB -c 'import csv,sys;print(list(csv.DictReader(open(sys.argv[1])))[1]["order_ms"])' "$bank/selected.csv")
    args=("$bank/games" "$bank/selected.csv" --policies "$baseline" "$trial" --decision "$kind" --counts 0 1 5 10)
    python3 -IB "$p/tower_orders.py" "${args[@]}" --prepare "$bank/arms"
    for name in "$baseline" "$trial"; do
        for count in 1 5 10; do duel "$seed" "$seat" "${name}At${at}R$count"; done
    done
    python3 -IB "$p/tower_orders.py" "${args[@]}" --histories "$bank/$trial-$seed-hist.csv" > "$bank/$trial-$seed-windows.csv"
}
repeat_decision 2869 hire routes flowJobs mineFlow
repeat_decision 2851 retarget routes flowJobs mineFlow
awk 'FNR==1 && NR>1 {next} {print}' "$bank"/mineFlow-{2869,2851}-windows.csv > "$bank/repeated.csv"
cmp "$bank/repeated.csv" "$tables/classic_mine_routes_windows.csv"
repeat_decision 2869 retarget mineRoad-initial home mineRoad
repeat_decision 2887 retarget default home mineRoad
awk 'FNR==1 && NR>1 {next} {print}' "$bank"/mineRoad-{2869,2887}-windows.csv > "$bank/default-windows.csv"
cmp "$bank/default-windows.csv" "$tables/classic_mine_routes_default_windows.csv"

python3 -IB "$p/tower_orders.py" "$bank/games" "$bank/both.csv" \
    --policies home mineFlow --decision allocation --counts 0 > "$bank/all-windows.csv"
cmp "$bank/all-windows.csv" "$tables/classic_gather_orders_windows_fresh.csv"
repeats "$bank/both.csv"
cmp "$bank/interruptions.csv" "$tables/classic_gather_orders_repeats_fresh.csv"
repeat_decision 2886 allocation both home mineFlow
cmp "$bank/mineFlow-2886-windows.csv" "$tables/classic_gather_orders_collapse.csv"
awk 'FNR==1 && NR>1 {next} {print}' "$bank"/{mineFlow-2869,mineFlow-2851,mineFlow-2886,mineRoad-2869,mineRoad-2887}-hist.csv \
    > "$bank/histories.csv"
cmp "$bank/histories.csv" "$tables/classic_mine_routes_histories.csv"

python3 -IB - "$bank/games" "$bank/default-windows.csv" > "$bank/default-workers.csv" <<'PY'
import csv, sys, re
from pathlib import Path
out = csv.writer(sys.stdout, lineterminator="\n")
out.writerow("seed seat count arm at worker target first_hit_ms death_ms activity amount".split())
with open(sys.argv[2]) as f:
    for row in csv.DictReader(f):
        if row["seconds"] != "1800":
            continue
        seat, seed, n, arm = (row[k] for k in ("seat", "seed", "count", "policy"))
        at = int(row["order_ms"])
        policy = arm if n == "0" else f"{arm}At{at}R{n}"
        log = Path(sys.argv[1]+seat, "rng"+policy+"00", seed, "game.log")
        order = row["before" if arm=="home" else "after"]
        worker = re.search(r" first=(\d+) ", order)[1]
        target = re.search(r" a=(\d+) ", order)[1]
        death = hit = work = ""
        amount = 0
        seen = False
        with log.open() as source:
            for line in source:
                if worker not in line or not line.startswith("EE-AI "):
                    continue
                when = int(line.split()[1]) - at
                if when < 0 or when > 1800000:
                    continue
                if not when and f" p{seat} next next.cmd {order} " in line:
                    seen = True
                if f" victim={worker} owner={seat} " in line and hit == "":
                    hit = when
                if f" p{seat} - deposit unit={worker} " in line:
                    amount += int(re.search(r" amount=(\d+) ", line)[1])
                if f" p{seat} next next.death unit=citizen " in line and f" id={worker} " in line:
                    death = when
                    work = re.search(r" now=(\S+)", line)[1]
                    break
        assert seen
        out.writerow([seed, seat, n, arm, at, worker, target, hit, death, work, amount])
PY
cmp "$bank/default-workers.csv" "$tables/classic_mine_routes_workers.csv"

python3 -IB - "$bank/games" "$bank/default-windows.csv" > "$bank/default-incomes.csv" <<'PY'
import csv, sys
from pathlib import Path
out = csv.writer(sys.stdout, lineterminator="\n")
res = ["food","wood","stone","gold","iron"]
out.writerow("seed seat count arm at seconds".split()+res+["military","enemy_military","exchange","deaths","income"])
with open(sys.argv[2]) as f:
    for row in csv.DictReader(f):
        if row["seconds"] not in ("300", "1800"):
            continue
        seed, seat, n, arm = (row[k] for k in ("seed", "seat", "count", "policy"))
        at = int(row["order_ms"])
        policy = arm if n == "0" else f"{arm}At{at}R{n}"
        path = Path(sys.argv[1]+seat, "rng"+policy+"00", seed, "economy.csv")
        owner = ("local","opponent")[int(seat)-1]
        with path.open() as timeline:
            start, stop = (v for v in csv.DictReader(timeline) if v["seat"]==owner
                           and v["ms"] in (row["before_ms"], row["after_ms"]))
        amounts = [int(stop[r])-int(start[r]) for r in res]
        assert sum(amounts)==int(row["income"]), (seed, n, amounts, row["income"])
        out.writerow([seed, seat, n, arm, at, row["seconds"], *amounts, row["military"],
                      row["enemy_military"], row["exchange"], row["workers_lost"], row["income"]])
PY
cmp "$bank/default-incomes.csv" "$tables/classic_mine_routes_income.csv"
```

To exercise the [Lua checks](../../tools/classic_ai/gather_orders_tests.lua)
with the pilot files from the last block, set `lua` to your Lua
interpreter and use the same `base`.

```bash
set -euo pipefail
f=tools/classic_ai/gather_orders_tests.lua
"$lua" "$f"
"$lua" "$f" "$base/new/arms/rngmineRoad00"
"$lua" "$f" "$base/new/arms/rngmineRoad00" "$base/new/arms/rngflowJobs00/econ.lua"
```
