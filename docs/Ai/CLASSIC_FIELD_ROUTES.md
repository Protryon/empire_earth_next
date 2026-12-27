# When the road to a farm crosses enemy territory

Classic pauses **distant replacement builders for 15 game minutes**
when someone dies on a long detour to an untouched field. This applies
from Copper onward outside Deathmatch. Nearby workers can still build
when their route and the site are safe.

## Repeated losses on an approach

The current [builder checks](../../tools/classic_ai/builder_safety_tests.lua)
also cover wall and gate work, settlements and town centers. Classic tracks
the assigned citizen for up to two minutes on a field trip and three on a
wall or drop-site trip. A second death on the same approach or on work
in the same cluster pauses distant replacements. The warning covers
the neighboring foundations even if an upgrade changes the building IDs.
An enemy still near the last recorded crossing keeps the pause in effect.

A nearby worker can still help from within eight tiles. Other jobs avoid
the same crossing for two minutes after repeated deaths there, then check
for enemies before resuming. The construction pass checks crews already
on the way and recalls workers whose routes have become dangerous.
The comparisons below measured the earlier field-only rule.

## Why this happened

On 2851, seat two, Classic sent citizen 33555435 at 5,255,117 ms from
(42,59) to a Granary at (43,46). The game estimated 13 tiles. The
worker went through (53,73), (65,74), (75,73), (74,64) and (67,61).
A single hit killed the citizen at (70,66) at 5,348,654 ms. The
destination was far from the fight. Checking enemies around the fields
couldn't catch an ambush on the other side of the ridge.

At 5,372,081 ms the food planner would have sent 33555513 from
(39,74) to Farm 33555451 at (45,48). That was the first order the
new rule prevented. The [earlier dispatch investigation](CLASSIC_FIELD_DISPATCH.md)
found that several parts of Classic can send replacements.

* [Resource management](../../data/ai/classic_lua/resource.lua) remembers
  a single accepted repair order to an unstarted Granary, Farm or
  Robotic Farm at one hit point, more than eight tiles away. The
  [building pass](../../data/ai/classic_lua/build.lua) samples the
  worker on the approach for up to two minutes.
* On [death](../../data/ai/classic_lua/militia.lua), the worker must
  have a killer and the last walking sample must be more than six
  tiles farther from the site than at dispatch. A return toward the
  job can clear the warning before death. Losing ownership, a new job
  or progress on the site can also invalidate the record.
* Classic skips a new helper more than eight tiles away if the untouched
  foundation is within four tiles of the original site. Construction,
  [civil repairs](../../data/ai/classic_lua/civ.lua) and
  [food assignment](../../data/ai/classic_lua/econ.lua) use the same
  check. The first blocked order logs `builder.wait` with both positions,
  the lost citizen and the expiry. The clock runs from the death.
  In this experiment a crew already in motion kept its orders.

## What changed

A preliminary six-minute pause affected orders on two of 16 selected
maps. Thirteen matched in both the tick file and game log. On 2858 the
tick file and commands agreed but some group swap reports came one
update later. The strict comparison rejected that pair. The following
[full games](results/classic_field_routes.csv) use fresh controls at
f4a5626991 on the two affected maps and two checks with no order change
(2867 and 2869). Both players are Classic, starting in Prehistoric with
random civilizations. The only modified player is the one listed.

For each changed order the [repeat comparisons](results/classic_field_routes_windows.csv)
use zero, one, five and ten extra draws on that exact update. Each
repeat preserves the history up to the decision. The scorer checks
the replaced order and matched draws. The two durations share
their controls. The repeats test sensitivity within
a map. They give no estimate of how often this happens on new maps.

### Map 2851, seat two

The table sums four repeats from the first changed order. Deliveries use
the closest shared economy samples. Military exchange is the enemy's
military replacement cost minus ours. Worker deaths count combat on land.

| Window | Measure | Original | 6 min | 15 min |
| --- | --- | ---: | ---: | ---: |
| 5 min | Worker deaths | 28 | 4 | 4 |
| 5 min | Deliveries | 19,208 | 20,228 | 20,228 |
| 15 min | Worker deaths | 79 | 11 | 9 |
| 15 min | Deliveries | 58,012 | 65,610 | 65,685 |
| 30 min | Orders to six foundations | 259 | 6 | 1 |
| 30 min | Builder deaths linked to those sites | 161 | 10 | 5 |
| 30 min | All worker deaths | 194 | 81 | 54 |
| 30 min | Deliveries | 110,409 | 130,036 | 131,846 |
| 30 min | Military exchange | −2,540 | −16,515 | −16,370 |
| End | Worker deaths | 776 | 453 | 325 |
| End | Enemy worker deaths | 115 | 134 | 158 |
| End | Deliveries | 579,910 | 617,120 | 643,234 |
| End | Military exchange | −13,750 | −20,840 | −17,830 |

A linked death means the citizen was building and the last order before
recall or contact was a repair of 33555450 through 33555455 within
three minutes of contact. Orders can predate the window. The 15-minute
pause saved a mean of 35 workers at 30 minutes (median 36.5) and gained
5,359 resources (median 5,263). All four improved on both measures.

There was a real tradeoff. At 30 minutes the 15-minute rule lost
38,225 in military cost against 32,065 for the control, and inflicted
21,855 against 29,525. Friendly ships accounted for 2,520 of those
kills by cost against 10,250 before. Archers did more damage to the
army. The town had 502 living workers against 413 but only 150 troops
against 186 across the four games. The rule changes who goes to the
fields. These matches cannot isolate why the later sea and land
battles diverged.

All eight games in the 15-minute comparison reached the 200-minute
limit. The army finished larger in three of four pairs. The average
gain in deliveries was 15,831 (median 13,751.5), and the average
reduction in worker deaths was 112.75 (median 117.5). The income
gap narrowed in every repeat. Two military exchanges improved and
two got worse. These results support protecting the builders. They
do not establish a higher win rate.

### Map 2865, seat two

The second failure occurred at 7,055,747 ms. Classic tried to send a
worker from (64,33) to a Farm at (68,43). Here the order came from
construction. The town fell in every repeat within nine minutes, so
only two- and five-minute windows are available. Over five minutes
worker deaths fell from 100 to 72 and deliveries rose from 2,716 to
3,156. In the original draw the town fell 27 seconds earlier. The
extra workers did not rescue that defense.

## Reproduce

Use the report commit for the modified files, a new absolute directory
as `bank` and the [PGO simulator](CLASSIC_WEAPON_FACTORS.md) as `exe`.
The [Lua tests](../../tools/classic_ai/field_route_tests.lua) also
cover a single lethal hit, a reversed detour, a job change, a helper
within eight tiles, a site already under construction, unaffected
military buildings, the exact expiry, Stone and Deathmatch.

```bash
set -euo pipefail
p=tools/classic_ai/pilots/recovery
tables=docs/Ai/results
modules=(build.lua resource.lua civ.lua militia.lua econ.lua)
mkdir -p "$bank/live/build" "$bank/arms/rnghome00"
git archive f4a5626991 data/ai data/db data/lang tools | tar -xf - -C "$bank/live"
ln -s "$PWD/build/data-root" "$bank/live/build/"
python3 -IB "$p/copper_roll.py" "$bank/live/data/ai/classic_lua/main.lua" "$bank/arms/rnghome00/main.lua" 0
for name in fieldRoute longRoute; do
    dir="$bank/arms/rng${name}00"
    mkdir -p "$dir"
    cp "$bank/arms/rnghome00/main.lua" "$dir/"
    for mod in "${modules[@]}"; do cp "data/ai/classic_lua/$mod" "$dir/"; done
done
sed -i 's/120000, 900000$/120000, 360000/' "$bank/arms/rngfieldRoute00/resource.lua"
export EE_AI_EXP=deposits,spending
duel() {
    local seed=$1 seat=$2 policy=$3 out
    out="$bank/games$seat/rng${policy}00/$seed"
    mkdir -p "$(dirname "$out")"
    (cd "$bank/live" && python3 -IB tools/classic_ai/local_duel.py "$out" --exe "$exe" \
        --seed "$seed" --seconds 12000 --random-civ --candidate "$bank/arms/rng${policy}00" --candidate-seat "$seat")
}
for seed in 2851 2865 2867 2869; do
    seat=2
    if [[ $seed == 2869 ]]; then seat=1; fi
    for name in home fieldRoute longRoute; do duel "$seed" "$seat" "$name"; done
done
printf 'seed,seat,offset\n2851,2,0\n2867,2,0\n2869,1,0\n' > "$bank/allocation.csv"
printf 'seed,seat,offset\n2865,2,0\n' > "$bank/build.csv"
for name in fieldRoute longRoute; do
    for phase in allocation build; do
        file="$bank/$name-$phase"
        python3 -IB "$p/copper_counterfire.py" "$bank/games"{1,2} "$bank/$phase.csv" "$file.csv" \
            --seconds 12000 --baseline home --trial "$name" --modules "${modules[@]}"
        args=("$bank/games" "$file.csv" --policies home "$name" --decision "$phase" --counts 0 1 5 10)
        python3 -IB "$p/tower_orders.py" "${args[@]}" --prepare "$bank/arms"
        seed=2851 at=5372081
        if [[ $phase == build ]]; then seed=2865 at=7055747; fi
        for n in 1 5 10; do
            if [[ $name == fieldRoute ]]; then duel "$seed" 2 "homeAt${at}R$n"; fi
            duel "$seed" 2 "${name}At${at}R$n"
        done
        python3 -IB "$p/tower_orders.py" "${args[@]}" > "$file-windows.csv"
    done
done
for suffix in '' '-windows'; do
    awk 'FNR==1 && NR>1 {next} {print}' "$bank"/{fieldRoute,longRoute}-{allocation,build}"$suffix.csv" > "$bank/all$suffix.csv"
    cmp "$bank/all$suffix.csv" "$tables/classic_field_routes${suffix//-/_}.csv"
done
```

This extra check prints accepted orders to the six foundations, deaths
linked to them and the enemy military cost attributable to friendly
ships during the 30-minute window.

```bash
python3 -IB - "$p" "$bank/games2" <<'PY'
import sys
from collections import Counter
from pathlib import Path
sys.path.insert(0, sys.argv[1])
import crew_losses as c
import copper_battle_losses as costs
start = 5372081
stop = start + 1800000
sites = set(range(33555450,33555456))
prices = costs.exchange.prices()
for name in ("home", "fieldRoute", "longRoute"):
    data = Counter()
    for n in (0,1,5,10):
        suffix = f"At{start}R{n}" if n else ""
        log = Path(sys.argv[2])/f"rng{name}{suffix}00"/"2851/game.log"
        lines = list(c.game_log.path_lines(log))
        deaths = c.worker_orders.order_summary(lines, 2, per_death=True)["casualties"]
        for d in deaths:
            cmd = d["before_recall"] or d["before_contact"]
            if start <= d["ms"] <= stop and cmd and d["doing"] == "build" and cmd["action"] == "repair":
                if d["contact_ms"] - cmd["ms"] <= 180000 and int(cmd["a"]) in sites:
                    data["builders"] += 1
        for line in lines:
            event = costs.panel.audit.bank.TRACE.match(line)
            if not event or not start <= int(event[1]) <= stop:
                continue
            body = event[3]
            fields = c.game_log.kv(body)
            if event[2] == "2" and body.startswith("next next.cmd repair ") and fields["result"] == "ok":
                data["orders"] += int(int(fields["a"]) in sites)
            if event[2] == "1" and (unit := costs.exchange.DEATH.match(body)):
                killer = fields["killer"].split(":")
                if killer[0] == "2" and killer[2] == "n" and unit[1] not in ("citizen","boat","pathpoint"):
                    costs.exchange.charge(data, unit[1], prices)
    print(name, data["orders"], data["builders"], data["military"])
PY
```
