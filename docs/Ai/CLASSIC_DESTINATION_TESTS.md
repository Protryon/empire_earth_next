# Reproduce the withdrawal destination tests

Start from the repository root in Bash. Use the
[previous setup](CLASSIC_TARGETED_RETREATS.md#reproducing-the-comparisons)
through the short tests, then the [High games](CLASSIC_TARGETED_RETREATS.md#full-high-games).
This supplies the source saves, the four pairs of full games, the
old scripts and pilots. Keep `EE_AI_EXP=deposits,spending` set.
The two binaries and the paths `trial`, `scripts`, `original`,
`base`, `target`, `work` and `patches` are the same as there.
Use the frozen scripts to run the games and the checkout to read
them. The [results](CLASSIC_RETREAT_DESTINATIONS.md) explain which
policy each control used.

## Prepare the changed scripts

`core` and `target` each contain just the changed militia module.
The High scenario needs the full current set in the changed seat
because the other seat uses the older opponent. The `muster`
diagnostic adds logging without replacing the militia.

```bash
core="$work/core/classic_lua"
mkdir -p "$core" "$work/all-core/classic_lua"
git show 4124b22f80:data/ai/classic_lua/militia.lua > "$core/militia.lua"
cp "$original"/*.lua "$work/all-core/classic_lua/"
cp "$core/militia.lua" "$work/all-core/classic_lua/"
prepare_retreat bearing "$target" bearing
prepare_retreat away "$target" away
prepare_retreat land "$target" land
prepare_retreat outward "$target" outward
prepare_retreat outward_home "$target" outward outward_home
for name in muster levy
do
    mkdir -p "$work/$name/classic_lua"
    cp "$original/units.lua" "$work/$name/classic_lua/"
    (cd "$work/$name" && git apply --no-index --whitespace=error "$patches/withdrawals/$name.patch")
done
cp "$target/militia.lua" "$work/levy/classic_lua/"
```

## Original positions

Use the same verified saves as the original trials. The `target`,
`navy` and `ring` results for the Low maps already exist. Include
the two additional High comparisons for Ring and Navy here.

```bash
reports=()
route_window() {
    local seed=$1 seat=$2 exe=$3 at=$4 stop=$5 key="$1-$4" name out
    shift 5
    reports+=(--trial target "$work/run/target/$key")
    for name in away core "$@"
    do
        out="$work/run/$name/$key"
        python3 -I "$scripts/local_trial.py" "$out" --source "$work/source/$seed" \
            --at-ms "$at"000 --until-seconds "$stop" --exe "$exe" --incumbent "$base" \
            --control "$original" --candidate-seat "$seat" --candidate "$work/$name/classic_lua"
        if [[ $name != bearing ]]
        then reports+=(--trial "$name" "$out")
        fi
    done
}
route_window 344 1 "$members" 3540 4440 outward outward_home bearing
route_window 345 1 "$members" 5550 6150
route_window 349 2 "$buildings" 8400 9000
route_window 350 2 "$buildings" 7170 7890 bearing
route_window 351 2 "$members" 4110 4710 land bearing
route_window 352 2 "$buildings" 7800 8400
route_window 353 2 "$members" 3810 4410 bearing
route_window 355 1 "$buildings" 7170 7890
route_window 1627443 2 "$members" 5280 6180 ring navy bearing
route_window 1627443 2 "$members" 6900 7800 ring navy outward_home bearing
python3 -I tools/classic_ai/territory_rows.py --withdrawals "${reports[@]}" > "$work/sites.csv"
cmp docs/Ai/results/classic_withdrawal_destinations.csv "$work/sites.csv"
```

## New saves under pressure

On the Low maps the control seat has the original scripts plus
`target` and plays against the original AI. On High, `bridge`
starts from the original AI, `early` and `late` from Target.
All three face the same opponent as the previous High tests.
Each source must reproduce its uninterrupted game through the
specified stop after loading. The two controls for 362 in the
CSV come from one game sampled at different times.

```bash
pressure_window() {
    local key=$1 seed=$2 seat=$3 at=$4 stop=$5 opponent="$original" control="$target" name out
    local src="$work/capture/$key" settings=(--random-civ)
    shift 5
    if [[ $seed == 1627443 ]]
    then
        settings=(--resources high --opponent-civ "Byzantine Rome" --local-player-limits)
        opponent="$base"
        control="$work/all/classic_lua"
        if [[ $key == bridge ]]
        then control="$original"
        fi
    fi
    python3 -I "$scripts/local_duel.py" "$src" --exe "$members" --seed "$seed" \
        --seconds "$stop" --incumbent "$opponent" --candidate "$control" --candidate-seat "$seat" \
        "${settings[@]}" --verify-save-at-ms "$at"000
    for name in "$@"
    do
        out="$work/run/$name/$key"
        python3 -I "$scripts/local_trial.py" "$out" --source "$src" --at-ms "$at"000 \
            --exe "$members" --until-seconds "$stop" --incumbent "$opponent" --control "$control" \
            --candidate-seat "$seat" --candidate "$work/$name/classic_lua"
        case "$name" in
            muster|bearing) ;;
            *) reports+=(--trial "$name" "$out") ;;
        esac
    done
}
reports=()
pressure_window bridge 1627443 2 3090 5100 target core
python3 -I tools/classic_ai/territory_rows.py --withdrawals "${reports[@]}" > "$work/bridge.csv"
cmp docs/Ai/results/classic_withdrawal_opening.csv "$work/bridge.csv"
reports=()
pressure_window early 1627443 2 4230 5100 core spare levy muster
pressure_window late 1627443 2 7140 7830 core spare levy muster
pressure_window 362 362 2 6150 7470 core spare levy
pressure_window 368 368 1 6450 7410 core spare levy
pressure_window 369 369 1 5250 6300 core spare levy bearing
pressure_window 370 370 2 8190 9000 core spare levy muster
python3 -I tools/classic_ai/territory_rows.py --withdrawals "${reports[@]}" > "$work/pressure.csv"
cmp docs/Ai/results/classic_withdrawal_recovery.csv "$work/pressure.csv"
```

## Check the diagnostics

The `bearing` patch records the worker and raider position sums,
the chosen goal and the other completed drop sites in range. Each
entry of `other` contains x, y, current danger and land connectivity
from the hit. Group size weights the counts. The dot product uses
integer sums, so no rounding of the two mean positions is needed.
The `muster` patch records requested units, idle producers and the
resource holding up each class about every ten seconds.

Check each trace against the policy it observes. For `bearing` the
original windows use the Target trial, and 369 uses the continuation
of Target. The training traces also use continuations of Target.
Remove only the extra records and profiling from the comparison.

```bash
python3 -I - "$work" <<'PY'
import json, sys
from collections import Counter
from pathlib import Path
sys.path.insert(0, "tools/classic_ai")
import extension_rows, game_log, territory_rows

run = Path(sys.argv[1]) / "run"
for tag, marker in (("bearing", "flight.bearing "), ("muster", "defend.")):
    for folder in sorted((run / tag).iterdir()):
        cfg = json.loads((folder / "config.json").read_text())
        other = territory_rows.control_folder(cfg)
        if tag == "bearing" and folder.name != "369":
            other = run / "target" / folder.name
        assert (folder / "ticks").read_bytes() == (other / "ticks").read_bytes()
        before = list(extension_rows.events(other))
        after = [line for line in extension_rows.events(folder)
                 if "classic_lua " + marker not in line]
        assert before == after
        counts = Counter()
        if tag == "bearing":
            for line in extension_rows.events(folder):
                if marker not in line or f" p{cfg['candidate_seat']} " not in line:
                    continue
                f = game_log.kv(line)
                if not f.get("other"):
                    continue
                x, y = map(int, f["goal"].split(","))
                a, b, n = map(int, f["sum_workers"].split(","))
                c, d, m = map(int, f["sum_raiders"].split(","))
                toward = (x*n - a)*(a*m - c*n) + (y*n - b)*(b*m - d*n) <= 0
                options = [tuple(map(int, entry.split(":"))) for entry in f["other"].split(",")]
                apart = not next(ok for u, v, risk, ok in options if (u, v) == (x, y))
                counts.update(groups=1, workers=n, toward=toward*n, apart=apart*n,
                              either=(toward or apart)*n)
        print(tag, folder.name, len(before), counts)
PY
```

For the training traces, the comparisons above cover 1,018, 807
and 947 ticks and 11,060, 13,577 and 7,018 ordinary events for
`early`, `late` and `370` respectively. On 351 the direction
trace matched 702 ticks and 6,357 ordinary events. Use
`worker_orders.py --player 2 --per-death` on the Target log for
351 to count the `before_contact` withdrawals.

## Four full High games

Use the same `high_game` function as in the [previous trial](CLASSIC_TARGETED_RETREATS.md#full-high-games).
The label `control` represents Target in this comparison.

```bash
for seed in {1627443..1627446}
do
    high_game "$seed" "$work/high-core" "$work/all-core/classic_lua"
done
python3 -I - "$work" > "$work/sites-high.csv" <<'PY'
import csv, json, sys
from pathlib import Path
sys.path.insert(0, "tools/classic_ai")
import local_bank, territory_rows

work = Path(sys.argv[1])
prices = local_bank.exchange.prices()
rows = []
for seed in range(1627443, 1627447):
    first = "source" if seed == 1627443 else "original-high"
    source, target, core = folders = [work / name / str(seed) for name in (first, "high", "high-core")]
    stop = min(json.loads((f / "economy.json").read_text())["last_seconds"] for f in folders)
    old, start = local_bank.paired_folders(source, target, seed, prices, stop, candidate_seat=2)
    _, change = local_bank.paired_folders(target, core, seed, prices, stop, candidate_seat=2)
    for f, row, name in zip(folders, (old, start, change), ("original", "control", "core"), strict=True):
        rows.append(territory_rows.describe(row, f / "game.log", 2, name, withdrawals=True))
writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
writer.writeheader()
writer.writerows(rows)
PY
cmp docs/Ai/results/classic_withdrawal_high.csv "$work/sites-high.csv"
```

## Standard games from Prehistoric

Use one control per seed and change one seat at a time. Both
versions start from Target in `all`. For the test seat `core`
supplies just the new militia file. Keep a single common sample
for all three games on a map.

```bash
python3 -I "$scripts/local_bank.py" "$work/core-bank" --exe "$members" \
    --incumbent "$work/all/classic_lua" --candidate "$core" --seeds {376..391} \
    --seconds 9000 --random-civ --jobs 2
for n in {376..391}
do
    python3 -I "$scripts/local_duel.py" "$work/core-reverse/$n" --exe "$members" \
        --incumbent "$work/all/classic_lua" --candidate "$core" --candidate-seat 2 \
        --seconds 9000 --seed "$n" --random-civ
done
python3 -I tools/classic_ai/territory_rows.py --withdrawals \
    --bank core "$work/core-bank" --swap core "$work/core-reverse" \
    --seeds {376..391} > "$work/core-full.csv"
cmp docs/Ai/results/classic_core_validation.csv "$work/core-full.csv"
```

## Narrower withdrawals with troop cover

Both patches apply on top of Core. Use the earlier High save
with Target, and the two original saves with the original AI.

```bash
reports=()
for name in screened victim
do
    prepare_retreat "$name" "$core" "$name"
done
covered_window() {
    local key=$1 src=$2 ai=$3 at=$4 stop=$5 name out
    reports+=(--trial core "$work/run/core/$key")
    for name in screened victim
    do
        out="$work/run/$name/$key"
        python3 -I "$scripts/local_trial.py" "$out" --source "$src" \
            --at-ms "$at"000 --until-seconds "$stop" --exe "$members" \
            --incumbent "$base" --control "$ai" --candidate-seat 2 \
            --candidate "$work/$name/classic_lua"
        reports+=(--trial "$name" "$out")
    done
}
covered_window 351-4110 "$work/source/351" "$original" 4110 4710
covered_window early "$work/capture/early" "$work/all/classic_lua" 4230 5100
covered_window 1627443-5280 "$work/source/1627443" "$original" 5280 6180
python3 -I tools/classic_ai/territory_rows.py --withdrawals "${reports[@]}" > "$work/cover.csv"
cmp docs/Ai/results/classic_withdrawal_cover.csv "$work/cover.csv"
```
