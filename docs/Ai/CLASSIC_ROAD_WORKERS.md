# Keeping replacement crews off a road under attack

On 2887 the old [mine experiment](CLASSIC_MINE_ROUTES.md) sent a
replacement to a field instead of the iron mine. Both walks crossed
the same archers. A mine can look safe when the fighting is halfway
between the town and the mine.

Classic now checks the route of a particular worker. It still counts
jobs at the mine, and miners who are already working stay there. A
nearby worker can take a vacancy even when a replacement from the
capital would have to walk through the fighting.

## What triggers a warning

* From Copper onward in a standard game, remember where an enemy
  damaged a citizen on a trip to gold, stone or iron. Require a
  recorded mining order, a moving worker or a gather action aimed
  at that patch, and a hit more than 12 tiles from the patch.
* Count a death with a recorded killer within 15 seconds of the hit.
  Two consecutive such losses on trips to the same patch, within
  90 seconds and six tiles of each other, flag the second hit
  location for one minute. A later pair can renew the warning.
* For trips longer than four tiles, reject a proposed destination
  when the straight segment ahead of the worker passes within
  five tiles of the warning. This includes alternative jobs using
  the same safety check. A worker may walk away from the spot.

This tests a straight line. It can miss a bend around a wall or
overestimate danger when a route loops around the attackers. It
neither orders a general retreat nor changes the pathfinder.
Only decisions with a citizen's actual position use the warning.
A hypothetical journey from the capital and a wounded soldier's
hospital trip retain their ordinary checks.

The game log records `classic_lua road.wait` at most once per
update. It gives the worker, proposed destination, hit location and
expiry time. Several candidate jobs can be rejected before the
first order changes. Use the accepted commands for the final choice.

## Follow the redirected worker

On [three pressure maps](results/classic_road_starts.csv) the first
changed command sent the same worker to a different target. For
each map, repeat with 1, 5 and 10 extra random draws at that decision
in both games. All [12 replay pairs](results/classic_road_histories.csv)
have different histories. These are twelve continuations of three
positions. The maps are the independent observations.

The [worker records](results/classic_road_workers.csv) check the
accepted command against the game log in each replay. On 2887 at
6,100,541 ms, worker 33554454 originally received target 303. The
worker died on the way to iron after 15.1 seconds in all four
controls. With the route check the worker received target 398,
survived the first five minutes in all four trials and unloaded
resources. Each worker remained vulnerable later in the game.

| First reassigned worker | Control | Route check |
| --- | ---: | ---: |
| Hit by an enemy within a minute | 8 | 4 |
| Killed by an enemy within five minutes | 4 | 1 |
| Resources delivered in five minutes | 136 | 210 |
| Killed by an enemy within 30 minutes | 6 | 7 |
| Resources delivered in 30 minutes | 1,778 | 1,370 |

A later delivery is credited to that worker regardless of the
job. The worker may have changed assignments again. This is also
why we follow the whole town.

### When the alternative is exploration

For policies that can leave a gatherer without a job, use
`tower_orders.py --decision redirect` for both preparation and
scoring, then `route_workers.py --allow-explore` on its windows.
The ordinary `retarget` comparison requires a new gather target.
The extended comparison also accepts a successful exploration
order for the same single worker at that instant. It records
`explore` in the target column and follows the worker through
subsequent jobs. A missing order, a different worker or a failed
command still breaks the comparison.

Count casualties after reassignment even when the original job was
canceled. Otherwise a worker sent to explore and killed on the way
would look like a successful rescue.

## Follow the town

[Paired results](results/classic_road_windows.csv) use land citizens
lost to combat. Military exchange is the cost of enemy military
losses less the cost of our own. Income counts actual deposits.
The final lead compares both sides' deposits. Changes are trial
minus control and the mean and median are over paired differences.

| Period and measure | Control | Route check | Mean change | Median change | Improved |
| --- | ---: | ---: | ---: | ---: | ---: |
| 5 min citizen deaths | 110 | 85 | −2.1 | −1.5 | 12/12 |
| 5 min deposits | 62,554 | 63,159 | +50 | +34.5 | 6/12 |
| 5 min military exchange | −5,480 | −4,270 | +101 | +310 | 8/12 |
| 30 min citizen deaths | 714 | 662 | −4.3 | −1.5 | 7/12 |
| 30 min deposits | 375,633 | 369,957 | −473 | −831.5 | 4/12 |
| 30 min military exchange | −50,870 | −37,695 | +1,098 | +670 | 8/12 |
| Final citizen deaths | 3,214 | 2,569 | −53.8 | −36.5 | 9/12 |
| Final deposits | 1,540,332 | 1,530,528 | −817 | −546 | 6/12 |
| Final deposit lead | −785,726 | −692,395 | +7,778 | +5,710 | 8/12 |
| Final military exchange | −159,430 | −123,285 | +3,012 | +960 | 7/12 |

At 30 minutes the lower income included 5,896 less food, 1,182
less wood and 138 less stone. Gold rose by 355 and iron by 1,185.
At the final shared sample the trial retained 208 more citizens
and 107 more soldiers in total. On 2869 alone the trial saved
422 citizens across four replays. Two defeats ran to the time
limit. Four pairs ended in two defeats each, and six pairs ran to
the limit on both sides. There were no outright victories.

## Check new maps

Then we held the worker rule fixed and ran [16 fresh mirrors](results/classic_road_fresh.csv)
on 2900–2915. Only 2902 and 2904 changed orders. Both had fewer
citizen deaths, better military exchange and a smaller deficit in
deliveries. On 2902 a loss became a time limit. On 2904 both
games reached the limit, with 553 fewer resources delivered by
the trial and 21 additional soldiers left.

| Over 16 fresh starts | Control | Route check | Mean change | Median change |
| --- | ---: | ---: | ---: | ---: |
| Wins / losses / time limits | 2 / 8 / 6 | 2 / 7 / 7 | | |
| Citizen deaths | 3,788 | 3,695 | −5.8 | 0 |
| Enemy citizen deaths | 1,694 | 1,713 | +1.2 | 0 |
| Military exchange | −83,430 | −74,745 | +543 | 0 |
| Deposits | 1,856,329 | 1,859,152 | +176 | 0 |
| Deposit lead | −637,339 | −615,959 | +1,336 | 0 |
| Citizens left | 1,162 | 1,196 | +2.1 | 0 |
| Soldiers left | 623 | 644 | +1.3 | 0 |

There were two other maps with warnings. On 2909 the worker
skipped a candidate, then took the same job. Both games issued
19,300 commands. On 2911 six warnings left play unchanged.
The [pair checker](../../tools/classic_ai/pilots/recovery/copper_counterfire.py)
requires identical tick records and game logs in these cases,
apart from one well-formed warning per decision time in the
trial seat. A changed labor forecast fails the check.

Five affected maps give us evidence about a particular defensive
decision. The zero medians on fresh maps matter. Most matches
never gave this rule an opportunity to change an order.

## Repeat both fresh decisions

We repeated 2902 and 2904 at the first changed order with the same
draw counts. The eight [pairs](results/classic_road_followup_histories.csv)
have distinct histories. As before, count the original runs only
once when combining samples. Here are the [town results](results/classic_road_followup_windows.csv).

| Period and measure | Control | Route check | Mean change | Median change | Improved |
| --- | ---: | ---: | ---: | ---: | ---: |
| 5 min citizen deaths | 67 | 86 | +2.4 | −3.5 | 6/8 |
| 5 min deposits | 43,020 | 42,476 | −68 | −11 | 4/8 |
| 5 min military exchange | −2,345 | +1,705 | +506 | +210 | 4/8 |
| 30 min citizen deaths | 906 | 719 | −23.4 | −9 | 6/8 |
| 30 min deposits | 248,574 | 237,661 | −1,364 | −1,293.5 | 3/8 |
| 30 min military exchange | −23,755 | −10,115 | +1,705 | +1,840 | 5/8 |
| Final citizen deaths | 3,488 | 2,894 | −74.3 | −58.5 | 7/8 |
| Final deposits | 1,165,769 | 1,199,048 | +4,160 | +919.5 | 5/8 |
| Final deposit lead | −676,529 | −543,507 | +16,628 | +6,699 | 7/8 |
| Final military exchange | −108,870 | −64,850 | +5,503 | +5,450 | 6/8 |

The early mean and median point in opposite directions. On 2904,
at zero and five extra draws, the trial lost 23 and 20 additional
citizens in five minutes. The trial game logs show 24 and 21
victims with a farm assignment. The [first reassigned worker](results/classic_road_followup_workers.csv)
took longer to come under fire on this map, but died in three of
four trials and delivered nothing during those five minutes in
either arm. Protecting the road still leaves a farm defense problem.

At 30 minutes these two maps gained 1,445 iron and lost 19,331
food across the eight pairs. By the final shared sample both maps
had fewer citizen deaths and a better exchange in total. One defeat
became a time limit. No game turned into a win.

Keep the short warning for real worker trips. We have seen the early
savings repeat, a real risk to displaced workers, a dip in food
income, and better late survival across multiple starts. The next
test should track where the attackers go when they bypass the
miners, especially if they can reach a cluster of farms.

## Reproduce

At the revision that adds this report, use a fresh absolute directory
`base` and the [campaign PGO build](CLASSIC_MINE_ROUTES.md#reproduce)
as `exe`. All games start in Prehistoric, with random civilizations
and only one Classic seat changed in the trial. The control is
7bcb9e9a3b. The time limit is 12,000 game seconds. Use the
[route reader](../../tools/classic_ai/pilots/recovery/route_workers.py)
on the checked pairs to verify the command, hits and deliveries
for the same worker, and to split town income by resource.
The [Lua tests](../../tools/classic_ai/gather_orders_tests.lua)
also exercise the older experimental rule with a pilot path.

```bash
set -euo pipefail
: "${base:?Set base to a fresh directory}" "${exe:?Set exe to the simulator}"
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
    mkdir -p "$bank/live/build" "$bank/arms/rnghome00" "$bank/arms/rngroadCrew00"
    git archive "$2" data/ai data/db data/lang tools | tar -xf - -C "$bank/live"
    ln -s "$PWD/build/data-root" "$bank/live/build/"
    python3 -IB "$p/copper_roll.py" "$bank/live/data/ai/classic_lua/main.lua" "$bank/arms/rnghome00/main.lua" 0
    cp "$bank/arms/rnghome00/main.lua" "$bank/arms/rngroadCrew00/"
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

prepare new 7bcb9e9a3b
cp data/ai/classic_lua/{resource,militia}.lua "$bank/arms/rngroadCrew00/"
printf '%s\n' seed,seat,offset 2887,2,0 2869,1,0 2896,1,0 > "$bank/first.csv"
run first home roadCrew
panel first home roadCrew resource.lua militia.lua
cmp "$bank/roadCrew-first.csv" "$tables/classic_road_starts.csv"
cp "$bank/roadCrew-first.csv" "$bank/choices.csv"

replay() {
    args=("$bank/games" "$bank/choices.csv" --policies home roadCrew --decision retarget --counts 0 1 5 10)
    python3 -IB "$p/tower_orders.py" "${args[@]}" --prepare "$bank/arms"
    python3 -IB - "$bank/choices.csv" > "$bank/orders.txt" <<'PY'
import csv, sys
with open(sys.argv[1]) as f:
    for r in csv.DictReader(f):
        if r["policy"]=="roadCrew":
            print(r["seed"], r["seat"], int(r["order_ms"]))
PY
    while read -r seed seat at; do
        for n in 1 5 10; do
            for name in home roadCrew; do duel "$seed" "$seat" "${name}At${at}R$n"; done
        done
    done < "$bank/orders.txt"
    python3 -IB "$p/tower_orders.py" "${args[@]}" --histories "$bank/hist.csv" > "$bank/windows.csv"
    python3 -IB "$p/route_workers.py" "$bank/games" "$bank/windows.csv" > "$bank/response.csv"
}
replay
cmp "$bank/windows.csv" "$tables/classic_road_windows.csv"
cmp "$bank/hist.csv" "$tables/classic_road_histories.csv"
cmp "$bank/response.csv" "$tables/classic_road_workers.csv"

{
    echo seed,seat,offset
    for seed in {2900..2915}; do echo "$seed,$((seed%2+1)),0"; done
} > "$bank/fresh.csv"
run fresh home roadCrew
panel fresh home roadCrew resource.lua militia.lua
cmp "$bank/roadCrew-fresh.csv" "$tables/classic_road_fresh.csv"

awk -F, 'NR==1 || $1==2902 || $1==2904' "$bank/roadCrew-fresh.csv" > "$bank/choices.csv"
replay
cmp "$bank/windows.csv" "$tables/classic_road_followup_windows.csv"
cmp "$bank/hist.csv" "$tables/classic_road_followup_histories.csv"
cmp "$bank/response.csv" "$tables/classic_road_followup_workers.csv"
```
