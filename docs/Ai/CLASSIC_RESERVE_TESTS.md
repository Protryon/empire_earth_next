# Checking late food and defensive purchases

Continue in Bash from the [workforce comparisons](CLASSIC_SUPPLY_TESTS.md#comparing-one-changed-module-from-prehistoric)
with the same `runner`, `moves`, `recipes`, `labor`, `danger`,
`score_sites` and `simLiving`. Use the complete list in
[overlays.txt](../../tools/classic_ai/pilots/recovery/overlays.txt).
Unchanged script directories are important because the runner
checks the source bytes of each seat. Use a fresh output directory.

## Comparing the simulators

Build `ee-sim` in release mode at `3a9c66c890` and set
`simFast` to its absolute path. The actual build used the
integration commit `e077d446c0` with the same crates and
lockfile. `simLiving` is the earlier `09f9436039` release
build with debug information disabled. The new release
profile also includes ThinLTO and a single codegen unit per
crate (`7ee0276784`). This compares runnable builds and
does not isolate any one optimization. Use the same data
directory and scripts for both. The new games
also supply controls for the Granary test.

```bash
export EE_AI_EXP=deposits,spending
fresh="$labor/defense"
mkdir "$fresh" || exit 1
start_game() {
    local tag=$1 n=$2 base="$labor/whole-jobplan" overlay=$1 options=()
    local exe="$simFast"
    case $tag in
        timing) exe="$simLiving" ;;
        selfsplit) overlay=splitwood ;;
        joincut) base="$danger/whole-livecash"; overlay=jobplan ;;
        spareplots) base="$danger/whole-livecash" ;;
        staymetal|stayonly) base="$danger/whole-livecash" ;;
        staycut) base="$danger/whole-livecash"; overlay=staymetal ;;
        townstart) base="$danger/whole-livecash"; overlay=homeguard ;;
        innerlive) base="$danger/whole-livecash"; overlay=inneraway ;;
        innerkeep) base="$danger/whole-livecash" ;;
        aloneplots) base="$danger/whole-livecash"; overlay=baseplots ;;
        selfplots) overlay=spareplots ;;
    esac
    if [[ $tag != selfplan && $tag != timing ]]; then
        options+=(--candidate "$labor/$overlay-seat" --candidate-seat "$((1 + n % 2))")
    fi
    if [[ -n ${3:-} ]]; then options+=(--verify-save-at-ms "$3"); fi
    python3 -I "$runner/local_duel.py" "$fresh/$tag/$n" --exe "$exe" --seed "$n" \
        --seconds 9000 --random-civ --incumbent "$base" "${options[@]}"
}
for seed in 520 525
do
    start_game timing "$seed" || exit 1
    start_game selfplan "$seed" || exit 1
done
python3 -I - "$fresh" <<'PY' || exit 1
from pathlib import Path
import json,sys
base=Path(sys.argv[1]);totals=[0.,0.]
for n in (520, 525):
    x, y = (base / rev / str(n) for rev in ("timing", "selfplan"))
    for name in ("game.log", "ticks", "economy.csv", "scripts/sources.json"):
        assert (x / name).read_bytes() == (y / name).read_bytes(), (n, name)
    a, b = (json.loads((p / "report.json").read_text()) for p in (x, y))
    for i, report in enumerate((a, b)):
        for s in report["samples"]:
            del s["wall"]
        for k in ("wall_seconds", "wall_phases"):
            del report[k]
        elapsed = report.pop("wall_seconds_game")
        totals[i] += elapsed
        print(n, i, elapsed)
    assert a == b
old, new = totals
print(old, new, old / new, 100 - 100 * new / old)
PY
```

With both versions running concurrently and other games
on the machine, in-game wall time fell from 734.76 to
428.44 seconds on 520 and from 797.32 to 454.35 on 525.
That is 42.4% less time across the two matched games, or
1.74 times the throughput. This small timing check excludes
setup. The initial post-run script failed after the results
had been written. The independent comparison above removes
per-sample and overall timing only. Both sets of 10,544 tick
records, both game logs (70,449 and 56,497 lines), script
sources and economic reports were byte-identical.

## Extra fields

Use the [blocked-field screen](CLASSIC_SUPPLY_TESTS.md#extra-fields-when-the-last-ring-is-unsafe)
with `jobplan` on 504–519, and `selfplan` and `selfsplit` on
520–535. Take the three, four and three longest spells,
respectively. The `baseplots` overlay starts from job-based
Classic. `spareplots` adds the same change to `splitwood`.
Check that the controls reproduce the previous games.

```bash
cp -R "$labor/jobplan-seat" "$labor/baseplots-seat" || exit 1
cp "$moves/baseplots/classic_lua/"*.lua "$labor/baseplots-seat/" || exit 1
for seed in 531 534
do
    start_game selfplan "$seed" || exit 1
done
for seed in 520 525 531 534
do
    cmp "$labor/selfplan/$seed/ticks" "$fresh/selfplan/$seed/ticks" || exit 1
    start_game baseplots "$seed" || exit 1
done
for seed in 525 527 531
do
    start_game selfsplit "$seed" || exit 1
    cmp "$labor/selfsplit/$seed/ticks" "$fresh/selfsplit/$seed/ticks" || exit 1
    start_game selfplots "$seed" || exit 1
done
for seed in 511 514 518
do
    at=""
    if [[ $seed == 514 ]]; then at=5400000; fi
    start_game joincut "$seed" "$at" || exit 1
    cmp "$labor/jobplan/$seed/ticks" "$fresh/joincut/$seed/ticks" || exit 1
    start_game aloneplots "$seed" || exit 1
done
```

For 514, `--audit-blocked` requires matching ticks and
checks for the specific new request, skip and cooldown
messages on the changed seat. It rejects other differences
on identical tick streams. The ten-minute window begins
on the half-minute boundary at or before the request.

```bash
score_granaries() {
    local tag=$1 reference=$2 suffix seed
    local out="$fresh/$tag" pairs=() games=() audit=()
    if [[ $tag == aloneplots ]]; then audit+=(--audit-blocked); fi
    shift 2
    for seed in "$@"
    do
        pairs+=(--pair "$fresh/$reference/$seed" "$fresh/$tag/$seed")
        games+=(--game "$tag" "$fresh/$tag/$seed")
    done
    python3 -I "$recipes/granary_pairs.py" --balances --label "$tag" --module build.lua --module econ.lua \
        "${audit[@]}" "${pairs[@]}" --positions "$out.csv" --sites "$out-sites.csv" || return 1
    python3 -I "$recipes/labor.py" --check-jobs "${games[@]}" > "${out}_labor.csv" || return 1
    for suffix in "" -sites _labor
    do
        cmp "docs/Ai/results/classic_workforce_$tag$suffix.csv" "$out$suffix.csv" || return 1
    done
}
score_granaries baseplots selfplan 520 525 531 534 || exit 1
score_granaries selfplots selfsplit 525 527 531 || exit 1
score_granaries aloneplots joincut 511 514 518 || exit 1
python3 -I - "$fresh" > "$fresh/fields.csv" <<'PY' || exit 1
from pathlib import Path
import csv, sys
sys.path.insert(0, "tools/classic_ai/pilots/recovery")
import economy_windows, arrival_paths, game_log
root = Path(sys.argv[1])
writer = None
for tag, reference in (("baseplots", "selfplan"), ("selfplots", "selfsplit"), ("aloneplots", "joincut")):
    with (root / (tag + ".csv")).open() as scores:
        for row in csv.DictReader(scores):
            seat, seed = int(row["seat"]), row["seed"]
            name = reference if row["policy"] == "control" else tag
            log = root / name / seed / "game.log"
            with (root / tag / seed / "game.log").open() as f:
                requests = [int(line.split()[1]) for line in f
                            if f" p{seat} next next.print classic_lua granary.blocked " in line]
            if not requests:
                assert not row["first_changed_tick_ms"]
                continue
            start = requests[0] // 30000 * 30
            window, = economy_windows.windows(log, seat, [(start, start + 600)])
            assert window["end_ms"] <= int(row["last_sample_ms"])
            counts = arrival_paths.before_delivery(game_log.path_lines(log), row)
            record = dict(seed=seed, seat=seat, policy=name, requests=len(requests),
                          first_request_ms=requests[0], full_lost_before_delivery=counts["without_delivery"], **window)
            if writer is None:
                writer = csv.DictWriter(sys.stdout, fieldnames=record, lineterminator="\n")
                writer.writeheader()
            writer.writerow(record)
PY
cmp docs/Ai/results/classic_workforce_freshplots_food.csv "$fresh/fields.csv" || exit 1
```

## Testing four defenders

Keep the faster simulator for new starts and for their
resumes. Use the existing `simLiving` save on 511. A
checkpoint and its continuation must use the same executable.
The older opponent on 514 and 511 uses `livecash`. The
position on 517 includes both the backup Granary and the
tree change. Leave all of these choices intact and change
only `units.lua` when loading the save.

```bash
for tag in lineguard syncguard
do
    lua "$recipes/emergency_tests.lua" "$moves/$tag/classic_lua/units.lua" "$tag" || exit 1
done
python3 -I "$recipes/emergency_orders_tests.py" || exit 1
start_game selfplan 530 7560000 || exit 1
start_game spareplots 517 7560000 || exit 1
cmp "$fresh/selfplan/530/ticks" "$labor/selfplan/530/ticks" || exit 1
cmp "$fresh/spareplots/517/ticks" "$labor/spareplots/517/ticks" || exit 1
guards="$fresh/guards"
guard_trial() {
    local tag=$1 n=$2 at=7560000 exe="$simFast" src
    local inc="$danger/whole-livecash" base=(--control "$labor/jobplan-seat")
    case $n in
        511) at=6600000; src="$labor/jobplan/511"; exe="$simLiving" ;;
        514) at=5400000; src="$fresh/joincut/514" ;;
        517) src="$fresh/spareplots/517"; base=(--control "$labor/spareplots-seat") ;;
        530) src="$fresh/selfplan/530"; base=(); inc="$labor/whole-jobplan" ;;
        *) return 1 ;;
    esac
    python3 -I "$runner/local_trial.py" "$guards/$tag/$n" --exe "$exe" --incumbent "$inc" \
        "${base[@]}" --source "$src" --candidate-seat "$((1 + n % 2))" --at-ms "$at" \
        --candidate "$moves/$tag/classic_lua" || return 1
    if [[ $tag == guardwatch ]]; then
        cmp "$src/resume-$at/ticks" "$guards/$tag/$n/ticks" || return 1
    fi
}
for seed in 511 514 517 530
do
    for tag in guardwatch lineguard syncguard
    do
        guard_trial "$tag" "$seed" || exit 1
    done
done
```

Compare purchases with the train commands accepted by
the simulator. Count empty army reports and unique decision
times with blocked requests, including the case where several
troop types could have trained at the same time. Restore all
earlier successful deposits for each worker when checking
whether a loss came before a first delivery. Compare the
resumed totals to the original scores without counting
earlier income again.

```bash
guards="$fresh/guards"
trials=() with_watch=()
for seed in 511 514 517 530
do
    with_watch+=(--trial guardwatch "$guards/guardwatch/$seed")
    for tag in lineguard syncguard
    do
        trials+=(--trial "$tag" "$guards/$tag/$seed")
        with_watch+=(--trial "$tag" "$guards/$tag/$seed")
    done
done
score_sites emergency "${trials[@]}" || exit 1
python3 -I "$recipes/emergency_orders.py" "${with_watch[@]}" > "$labor/emergency_orders.csv" || exit 1
cmp docs/Ai/results/classic_workforce_emergency_orders.csv "$labor/emergency_orders.csv" || exit 1
replay_losses() {
    local table=$1 directory=$2 control=$3
    python3 -I - "$directory" "$labor/$table.csv" "$control" > "$labor/${table}_deaths.csv" <<'PY' || return 1
import csv, json, sys
from pathlib import Path
sys.path.insert(0, "tools/classic_ai/pilots/recovery")
import arrival_paths, game_log, territory_rows
root = Path(sys.argv[1])
writer = None
with Path(sys.argv[2]).open() as positions:
    for row in csv.DictReader(positions):
        seed, policy, seat = row["seed"], row["policy"], int(row["seat"])
        trial = root / (sys.argv[3] if policy == "control" else policy) / seed
        cfg = json.loads((trial / "config.json").read_text())
        assert cfg["candidate_seat"] == seat
        start = cfg["checkpoint"]["at_ms"]
        before = game_log.path_lines(Path(cfg["source"]) / "game.log")
        prior = arrival_paths.delivered_by(before, seat, start)
        directory = territory_rows.control_folder(cfg) if policy == "control" else trial
        counts = arrival_paths.before_delivery(game_log.path_lines(directory / "game.log"), row, prior=prior)
        record = dict(seed=seed, seat=seat, policy=policy, from_ms=start, through_ms=row["last_sample_ms"], **counts)
        if writer is None:
            writer = csv.DictWriter(sys.stdout, fieldnames=record, lineterminator="\n")
            writer.writeheader()
        writer.writerow(record)
PY
    cmp "docs/Ai/results/classic_workforce_${table}_deaths.csv" "$labor/${table}_deaths.csv"
}
replay_losses emergency "$guards" guardwatch || exit 1
```

## Full games with defenders

Test the first two rules and the narrower `homeguard`.
Choose 527, 531 and 535 from the existing 520–535 games
with both players on `jobplan`. In the control game each
of these seats faced a stronger local enemy with fewer
than four soldiers and at least twelve workers after
reaching Bronze in at least twelve periodic reports.
Repeat 511 and 514 against the earlier opponent with
the narrower rule. The full history can differ from a
change made only at a save.

```bash
for tag in lineguard syncguard homeguard staymetal stayonly
do
    cp -R "$labor/jobplan-seat" "$labor/$tag-seat" || exit 1
    cp "$moves/$tag/classic_lua/"*.lua "$labor/$tag-seat/" || exit 1
done
lua "$recipes/emergency_tests.lua" "$moves/homeguard/classic_lua/units.lua" homeguard || exit 1
for seed in 511 514 517 530
do
    guard_trial homeguard "$seed" || exit 1
done
for seed in 527 531 535
do
    if [[ $seed != 531 ]]; then start_game selfplan "$seed" || exit 1; fi
    cmp "$labor/selfplan/$seed/ticks" "$fresh/selfplan/$seed/ticks" || exit 1
    for tag in lineguard syncguard homeguard
    do
        start_game "$tag" "$seed" || exit 1
    done
done
start_game townstart 511 6600000 || exit 1
start_game townstart 514 5400000 || exit 1
```

Score the main reports with the same first-change and
source checks as the Granary comparisons. Keep a separate
pair label for the full games. Require the first accepted
extra purchase to coincide with the first changed tick
to within one second.

```bash
trials=()
for seed in 511 514 517 530
do
    trials+=(--trial homeguard "$guards/homeguard/$seed")
    if [[ $seed != 511 ]]; then
        cmp "$guards/lineguard/$seed/ticks" "$guards/homeguard/$seed/ticks" || exit 1
    fi
done
score_sites homeguard "${trials[@]}" || exit 1
python3 -I "$recipes/emergency_orders.py" "${trials[@]}" > "$labor/homeguard_orders.csv" || exit 1
cmp docs/Ai/results/classic_workforce_homeguard_orders.csv "$labor/homeguard_orders.csv" || exit 1
replay_losses homeguard "$guards" homeguard || exit 1
score_module() {
    local tag=$1 ref=$2 table=$3 module=$4 seed suffix
    local out="$fresh/$tag" pairs=() games=()
    shift 4
    for seed in "$@"
    do
        pairs+=(--pair "$fresh/$ref/$seed" "$fresh/$tag/$seed")
        games+=(--game "$tag" "$fresh/$tag/$seed")
    done
    python3 -I "$recipes/granary_pairs.py" --balances --label "$tag" --module "$module" "${pairs[@]}" \
        --positions "$out.csv" --sites "$out-sites.csv" || return 1
    python3 -I "$recipes/labor.py" --check-jobs "${games[@]}" > "${out}_labor.csv" || return 1
    for suffix in "" _labor
    do
        cmp "docs/Ai/results/classic_workforce_$table$suffix.csv" "$out$suffix.csv" || return 1
    done
}
score_module lineguard selfplan lineguard units.lua 527 531 535 || exit 1
score_module syncguard selfplan syncguard units.lua 527 531 535 || exit 1
score_module homeguard selfplan homepre units.lua 527 531 535 || exit 1
games=()
for tag in lineguard syncguard homeguard
do
    games+=(--games "$fresh/$tag.csv" "$fresh/selfplan" "$fresh/$tag")
done
python3 -I "$recipes/emergency_orders.py" "${games[@]}" > "$fresh/buys.csv" || exit 1
cmp docs/Ai/results/classic_workforce_guard_purchases.csv "$fresh/buys.csv" || exit 1
score_module townstart joincut townstart units.lua 511 514 || exit 1
python3 -I "$recipes/emergency_orders.py" --start-empty \
    --games "$fresh/townstart.csv" "$fresh/joincut" "$fresh/townstart" > "$fresh/townstart_orders.csv" || exit 1
cmp docs/Ai/results/classic_workforce_townstart_orders.csv "$fresh/townstart_orders.csv" || exit 1
cmp "$fresh/townstart/511/resume-6600000/ticks" "$guards/homeguard/511/ticks" || exit 1
cmp "$fresh/townstart/514/resume-5400000/ticks" "$guards/homeguard/514/ticks" || exit 1
```

## Active miners and unsafe wood orders

Use the `work_site` function from the
[training-site trials](CLASSIC_SUPPLY_TESTS.md#training-centers-and-woodcutters-under-attack).
On 511 it selects `jobplan` directly. On 518 the additional
`staycut` game captures the changed state at minute 126.

```bash
for tag in firewatch crossfire staymetal stayonly
do
    lua "$recipes/metal_transfer_tests.lua" "$moves/$tag/classic_lua/econ.lua" "$tag" || exit 1
done
d="$labor/woodchecks"
for seed in 506 511 517 518
do
    work_site firewatch "$seed" || exit 1
    work_site crossfire "$seed" || exit 1
done
for seed in 511 514 518
do
    start_game staymetal "$seed" || exit 1
    start_game stayonly "$seed" || exit 1
done
start_game staycut 518 7560000 || exit 1
```

Require a previous accepted order to work the same mine
in each game and a matching receipt for the change to wood
in the control. Follow the same IDs in each game for five
minutes after the first decision. The control determines
who enters the sample. The town-level scores retain all
workers and all measured income.

```bash
d="$labor/woodchecks"
trials=()
for seed in 506 511 517 518
do
    src="$labor/jobcut/$seed"
    if [[ $seed == 511 ]]; then src="$labor/jobplan/$seed"; fi
    cmp "$src/resume-6600000/ticks" "$d/firewatch/$seed/ticks" || exit 1
    trials+=(--trial crossfire "$d/crossfire/$seed")
done
score_sites crossfire "${trials[@]}" || exit 1
replay_losses crossfire "$d" firewatch || exit 1
for tag in staymetal stayonly
do
    score_module "$tag" joincut "$tag" econ.lua 511 514 518 || exit 1
done
python3 -I "$recipes/metal_crews_tests.py" || exit 1
python3 -I "$recipes/metal_crews.py" "$fresh" "$fresh"/{staymetal,stayonly}.csv > "$fresh/mines.csv" || exit 1
cmp docs/Ai/results/classic_workforce_mine_transfers.csv "$fresh/mines.csv" || exit 1
cmp "$fresh/staycut/518/ticks" "$fresh/staymetal/518/ticks" || exit 1
```

## Smaller withdrawals inside town

Test the two changes separately in the same four verified
positions. On 518 also use the changed mining policy, loading
at minute 126. The site rules in these games change only
`militia.lua`. Keep the standard worker, construction and
training decisions of the saved game.

```bash
lua tools/classic_ai/militia_tests.lua --breach "$moves" || exit 1
d="$labor/woodchecks"
for tag in innerpull inneraway
do
    for seed in 506 511 514 518
    do
        work_site "$tag" "$seed" || exit 1
    done
    python3 -I "$runner/local_trial.py" "$fresh/pit/$tag/518" --exe "$simFast" \
        --source "$fresh/staycut/518" --at-ms 7560000 --candidate-seat 1 \
        --incumbent "$danger/whole-livecash" --control "$labor/staymetal-seat" \
        --candidate "$moves/$tag/classic_lua" || exit 1
done
```

On 514 each comparison has its own cutoff. Retain both
control rows. When scoring losses, the original control
log comes from the verified continuation of that seed.

```bash
d="$labor/woodchecks"
trials=() pit=()
for seed in 506 511 514 518
do
    for tag in innerpull inneraway
    do
        trials+=(--trial "$tag" "$d/$tag/$seed")
        if [[ $seed == 518 ]]; then pit+=(--trial "$tag" "$fresh/pit/$tag/518"); fi
    done
done
score_sites breach "${trials[@]}" || exit 1
replay_losses breach "$d" innerpull || exit 1
score_sites pit "${pit[@]}" || exit 1
replay_losses pit "$fresh/pit" innerpull || exit 1
```

## Updated simulator and save test

Set `simLatest` to a separate release build at `183c9ea6aa`
(the integration used `f0eec9a3b3` with the same crates
and lockfile). Keep both earlier executables. Save 530
again at minute 126 and verify the full-game and loaded
reports independently. The test candidate uses the same
job-based files except for `units.lua`.

```bash
latest="$labor/latest"
new_start() {
    local tag=$1 n=$2 at=()
    if [[ -n ${3:-} ]]; then at+=(--verify-save-at-ms "$3"); fi
    if [[ $tag != selfplan ]]; then at+=(--candidate "$labor/$tag-seat" --candidate-seat "$((1 + n % 2))"); fi
    python3 -I "$runner/local_duel.py" "$latest/$tag/$n" --exe "$simLatest" --seed "$n" \
        --seconds 9000 --random-civ --incumbent "$labor/whole-jobplan" "${at[@]}"
}
new_start selfplan 520 || exit 1
new_start selfplan 530 7560000 || exit 1
new_start homeguard 530 || exit 1
```

The second build reduced the in-game wall times from
428.44 to 334.90 seconds on 520 and from 384.08 to 318.58
on 530. The continuation on 530 took 78.00 seconds,
down from 91.64. These games ran under shared load at
different times. Use the comparison to check the speed
of these particular builds. The independent checks below
include the two complete logs and the 1,685 records in
the resumed tick file on 530. When comparing a continuation
to a full game, `copper.compare` aligns by simulation tick
and accounts for the session input counter.

```bash
latest="$labor/latest"
python3 -I - "$fresh" "$latest" <<'PY' || exit 1
import json, sys
from pathlib import Path
old, new = map(Path, sys.argv[1:])
def strip_timing(report):
    for key in ("wall_seconds", "wall_seconds_game", "wall_phases"):
        del report[key]
    for sample in report["samples"]:
        del sample["wall"]
    return report
for game in ("520", "530", "530/resume-7560000"):
    x, y = old / "selfplan" / game, new / "selfplan" / game
    for name in ("ticks", "game.log", "economy.csv"):
        if not (x / name).exists() and "/" in game and name == "economy.csv":
            continue
        assert (x / name).read_bytes() == (y / name).read_bytes(), (game, name)
    if "/" not in game:
        assert (x / "scripts/sources.json").read_bytes() == (y / "scripts/sources.json").read_bytes()
    a, b = (json.loads((p / "report.json").read_text()) for p in (x, y))
    print(game, len((y / "ticks").read_text().splitlines()), a["wall_seconds_game"], b["wall_seconds_game"])
    assert strip_timing(a) == strip_timing(b), game
PY
python3 -I - "$latest" "$guards" <<'PY' || exit 1
from pathlib import Path
import sys
sys.path.insert(0, "tools/classic_ai")
import copper
latest, guards = map(Path, sys.argv[1:])
assert copper.compare(latest / "homeguard/530", guards / "homeguard/530") == 1684
PY
```

## Sixteen new games and three seats under attack

Use the same initial Low resources, random civilizations
and 150-minute limit as above. Keep seat one on even
seeds and seat two on odd seeds as the test seat. Against
the same control, separately retest the other side on 542,
545 and 546. Those other seats each had at least 28 reports
from Bronze onward with 12 or more citizens, no land
soldiers and a stronger enemy inside the claim.

```bash
for seed in {536..551}
do
    new_start selfplan "$seed" || exit 1
    new_start homeguard "$seed" || exit 1
done
for seed in 542 545 546
do
    python3 -I "$runner/local_duel.py" "$latest/opposite/$seed" --exe "$simLatest" --seed "$seed" \
        --seconds 9000 --random-civ --incumbent "$labor/whole-jobplan" \
        --candidate "$labor/homeguard-seat" --candidate-seat "$((2 - seed % 2))" || exit 1
done
```

Check the source, order and first changed tick in each pair.
Use the common cutoff for losses and the matching series of
spending reports for purchases. The opposite seats were
selected after observing the control games. Score them
separately.

```bash
score_guards() {
    local tag=$1 table=$2 seed suffix pairs=()
    local out="$labor/$table"
    shift 2
    for seed in "$@"
    do
        pairs+=(--pair "$latest/selfplan/$seed" "$latest/$tag/$seed")
    done
    python3 -I "$recipes/granary_pairs.py" --balances --label "$tag" --module units.lua "${pairs[@]}" \
        --positions "$out.csv" --sites "$out-sites.csv" || return 1
    python3 -I "$recipes/emergency_orders.py" --start-empty --games "$out.csv" \
        "$latest/selfplan" "$latest/$tag" > "${out}_orders.csv" || return 1
    python3 -I "$recipes/matched_spending.py" --label "$tag" --module units.lua "${pairs[@]}" \
        > "${out}_spend.csv" || return 1
    for suffix in "" _orders _spend
    do
        cmp "docs/Ai/results/classic_workforce_$table$suffix.csv" "$out$suffix.csv" || return 1
    done
}
score_guards homeguard finalguard {536..551} || exit 1
score_guards opposite reverseguard 542 545 546 || exit 1
```

## Following the first redirected crew

Recreate the smaller group test with the simulator used to
produce each control. Seeds 527, 534 and 535 had frequent
reports of 5–19 workers evacuating with at most one soldier
and more raiders than workers. Those counts alone cannot
establish where the group would go. Repeat 514 and 518
against the earlier opponent. On 518 also run the change
with the miners kept at their jobs. Require a change only
to `militia.lua` within each pair.

```bash
cp -R "$labor/jobplan-seat" "$labor/inneraway-seat" || exit 1
cp -R "$labor/staymetal-seat" "$labor/innerkeep-seat" || exit 1
for tag in inneraway innerkeep
do
    cp "$moves/inneraway/classic_lua/militia.lua" "$labor/$tag-seat/" || exit 1
done
for seed in 527 534 535
do
    start_game inneraway "$seed" || exit 1
done
for seed in 514 518
do
    start_game innerlive "$seed" || exit 1
done
start_game innerkeep 518 || exit 1
```

Check the original and new group against the full move
receipts, including every ID in order, both destinations
and the first changed tick. For five minutes or until the
last common sample, whichever comes first, count deposits
and losses by that first group. For the entire town use
the full history through the same economic cutoff as the
paired positions.

```bash
python3 -I "$recipes/redirected_crews_tests.py" || exit 1
score_module inneraway selfplan inneraway militia.lua 527 534 535 || exit 1
score_module innerlive joincut innerlive militia.lua 514 518 || exit 1
score_module innerkeep staymetal innerkeep militia.lua 518 || exit 1
python3 -I "$recipes/redirected_crews.py" \
    --games "$fresh/inneraway.csv" "$fresh/selfplan" "$fresh/inneraway" \
    --games "$fresh/innerlive.csv" "$fresh/joincut" "$fresh/innerlive" \
    --games "$fresh/innerkeep.csv" "$fresh/staymetal" "$fresh/innerkeep" \
    > "$fresh/redirects.csv" || exit 1
cmp docs/Ai/results/classic_workforce_redirects.csv "$fresh/redirects.csv" || exit 1
```

## Repeating the direction test under pressure

On the new maps three seats had at least 50 evacuation
reports of the above size and imbalance from Copper on.
Use seat one on 545 and seat two on 546. Seed 549 uses
the original test seat. These are selected stress tests.

```bash
for seed in 545 546
do
    python3 -I "$runner/local_duel.py" "$latest/reverseaway/$seed" --exe "$simLatest" --seed "$seed" \
        --seconds 9000 --random-civ --incumbent "$labor/whole-jobplan" \
        --candidate "$labor/inneraway-seat" --candidate-seat "$((2 - seed % 2))" || exit 1
done
new_start inneraway 549 || exit 1
```

The label `inneraway` also appears in the earlier group of
three games. Preserve it when scoring 549. Keep the two
simulator outputs in different directories.

```bash
(
    fresh="$latest"
    score_module reverseaway selfplan reverseaway militia.lua 545 546 || exit 1
    score_module inneraway selfplan lateaway militia.lua 549 || exit 1
    python3 -I "$recipes/redirected_crews.py" \
        --games "$fresh/reverseaway.csv" "$fresh/selfplan" "$fresh/reverseaway" \
        --games "$fresh/inneraway.csv" "$fresh/selfplan" "$fresh/inneraway" \
        > "$labor/pressure_crews.csv" || exit 1
    cmp docs/Ai/results/classic_workforce_pressure_crews.csv "$labor/pressure_crews.csv" || exit 1
) || exit 1
```

## The siege and the first delivery

For the 16 latest controls count on-map deaths with no
previous positive delivery in each seat. The three largest
counts were 113 on 549, 50 on 546 and 45 on 543. Start
before the late losses on 543 and 549. Use an earlier
position on 546 because the first heavy losses were already
occurring at minute 75. Check the unmodified games against
the earlier full games before changing a policy.

The `frontwatch` observer records each shelter immediately
after the retreat order and before the new danger marker.
It includes the [road observer](CLASSIC_SUPPLY_TESTS.md#from-creation-to-first-delivery).
The `guardwalk` combination adds the same observations to
`homeguard` and the `batchwatch` trial adds the creation
observer to `safebatch`. On the original starts use the
older simulator that produced the saves.

```bash
lua "$recipes/training_tests.lua" "$moves/safebatch/classic_lua/units.lua" safebatch || exit 1
front="$labor/front"
front_trial() {
    local tag=$1 seed=$2 at=6600000 seat=2
    if [[ $seed == 543 ]]; then seat=1; fi
    if [[ $seed == 546 ]]; then at=4200000; fi
    python3 -I "$runner/local_trial.py" "$front/$tag/$seed" --exe "$simLatest" \
        --source "$latest/checkpoint/$seed" --incumbent "$labor/whole-jobplan" \
        --at-ms "$at" --candidate-seat "$seat" --candidate "$moves/$tag/classic_lua"
}
for seed in 543 546 549
do
    at=6600000
    if [[ $seed == 546 ]]; then at=4200000; fi
    python3 -I "$runner/local_duel.py" "$latest/checkpoint/$seed" --exe "$simLatest" \
        --seed "$seed" --seconds 9000 --random-civ --incumbent "$labor/whole-jobplan" \
        --verify-save-at-ms "$at" || exit 1
    for tag in frontwatch exitcore batchwatch
    do
        front_trial "$tag" "$seed" || exit 1
    done
    if [[ $seed != 543 ]]; then front_trial guardwalk "$seed" || exit 1; fi
done
front_trial inneraway 549 || exit 1
d="$labor/woodchecks"
for seed in 506 514 518
do
    work_site frontwatch "$seed" && work_site batchwatch "$seed" || exit 1
done
```

The test seat on 546 is the opposite seat. The two
checks with emergency purchases must reproduce the
uninterrupted game from the first affected purchase
through the end. For 549, also check that switching
the destination rule starting at minute 110 missed
the earlier redirect.

```bash
front="$labor/front"
d="$labor/woodchecks"
for seed in 543 546 549
do
    at=6600000
    if [[ $seed == 546 ]]; then at=4200000; fi
    for name in scripts/sources.json ticks economy.csv
    do
        cmp "$latest/selfplan/$seed/$name" "$latest/checkpoint/$seed/$name" || exit 1
    done
    cmp "$latest/checkpoint/$seed/resume-$at/ticks" "$front/frontwatch/$seed/ticks" || exit 1
    if [[ $seed != 549 ]]; then cmp "$front/frontwatch/$seed/ticks" "$front/exitcore/$seed/ticks" || exit 1; fi
done
cmp "$front/frontwatch/549/ticks" "$front/inneraway/549/ticks" || exit 1
for seed in 506 514 518
do
    cmp "$labor/jobcut/$seed/resume-6600000/ticks" "$d/frontwatch/$seed/ticks" || exit 1
done
python3 -I - "$latest" "$front" <<'PY' || exit 1
from pathlib import Path
import sys
sys.path.insert(0, "tools/classic_ai")
import copper
root, trials = map(Path, sys.argv[1:])
assert copper.compare(root / "opposite/546", trials / "guardwalk/546") == 5614
assert copper.compare(root / "homeguard/549", trials / "guardwalk/549") == 2807
PY
trial_scores() {
    local table=$1 base=$2 watch=$3 control=$4 tag seed
    local trials=() paths=()
    shift 4
    while (( $# ))
    do
        seed=$1
        tag=$2
        shift 2
        trials+=(--trial "$tag" "$base/$tag/$seed")
        paths+=(--pair "$tag" "$base/$watch/$seed" "$base/$tag/$seed")
    done
    score_sites "$table" "${trials[@]}" || return 1
    replay_losses "$table" "$base" "$control" || return 1
    python3 -I "$recipes/arrival_paths.py" "${paths[@]}" > "$labor/${table}_paths.csv" || return 1
    cmp "docs/Ai/results/classic_workforce_${table}_paths.csv" "$labor/${table}_paths.csv"
}
trial_scores front "$front" frontwatch exitcore \
    543 exitcore 546 exitcore 546 guardwalk 549 exitcore 549 guardwalk || exit 1
trial_scores batchdefense "$front" frontwatch batchwatch \
    543 batchwatch 546 batchwatch 549 batchwatch || exit 1
trial_scores batcholder "$d" handwatch batchwatch \
    506 batchwatch 514 batchwatch 518 batchwatch || exit 1
python3 -I "$recipes/shelter_losses_tests.py" || exit 1
python3 -I "$recipes/shelter_losses.py" "$labor/front.csv" \
    --game control "$front/frontwatch/543" --game control "$front/frontwatch/546" \
    --game control "$front/frontwatch/549" --game guardwalk "$front/guardwalk/546" \
    --game guardwalk "$front/guardwalk/549" > "$labor/front_shelters.csv" || exit 1
python3 -I "$recipes/arrival_routes.py" "$front"/frontwatch/{543,546,549} > "$labor/front_routes.csv" || exit 1
cmp docs/Ai/results/classic_workforce_front_shelters.csv "$labor/front_shelters.csv" || exit 1
cmp docs/Ai/results/classic_workforce_front_routes.csv "$labor/front_routes.csv" || exit 1
```

## Enemy positions at the withdrawal

Use the same games to record each worker in an accepted
group order, the observed attackers and their ranges.
The observer must preserve both the original control and
the changed purchase rule.

```bash
for seed in 543 546 549
do
    front_trial stepwatch "$seed" || exit 1
done
front_trial stepguard 549 || exit 1
work_site stepwatch 518 || exit 1
```

Check every tick before joining the accepted orders with
the observed positions. The first contact metric uses the
attack associated with a casualty. The separate routes
table uses the first recorded hit since creation.

```bash
for seed in 543 546 549
do
    cmp "$front/stepwatch/$seed/ticks" "$front/frontwatch/$seed/ticks" || exit 1
done
cmp "$front/stepguard/549/ticks" "$front/guardwalk/549/ticks" || exit 1
cmp "$d/stepwatch/518/ticks" "$d/frontwatch/518/ticks" || exit 1
python3 -I "$recipes/shelter_losses.py" "$labor/batcholder.csv" --steps \
    --game control "$d/stepwatch/518" > "$labor/steps.csv" || exit 1
python3 -I "$recipes/shelter_losses.py" "$labor/front.csv" --steps \
    --game control "$front/stepwatch/543" --game control "$front/stepwatch/546" \
    --game control "$front/stepwatch/549" --game guardwalk "$front/stepguard/549" \
    > "$labor/more_steps.csv" || exit 1
tail -n+2 "$labor/more_steps.csv" >> "$labor/steps.csv" || exit 1
cmp docs/Ai/results/classic_workforce_front_steps.csv "$labor/steps.csv" || exit 1
```

## Crossing a recent fight on a wood order

`sidelog` adds the recruit observer to `sidewood`.
`sidemark` performs the same search and records the
alternative but issues the ordinary order. An observer
run that differs from the verified continuation is invalid.

```bash
lua "$recipes/cutter_tests.lua" "$moves/sidewood/classic_lua/econ.lua" sidewood || exit 1
for tag in sidemark sidelog
do
    for seed in 543 546 549
    do
        front_trial "$tag" "$seed" || exit 1
    done
    for seed in 506 514 518
    do
        work_site "$tag" "$seed" || exit 1
    done
done
```

Each pair uses the earlier sample. The first batch can be
compared by citizen ID. The longer series records eligibility
separately after the first difference. All calculations
check actual gather receipts.

```bash
python3 -I "$recipes/tree_choices_tests.py" || exit 1
trial_scores sidefresh "$front" frontwatch sidelog \
    543 sidelog 546 sidelog 549 sidelog || exit 1
trial_scores sideolder "$d" handwatch sidelog \
    506 sidelog 514 sidelog 518 sidelog || exit 1
pairs=()
for seed in 506 514 518 543 546 549
do
    base="$d"
    if (( seed >= 543 )); then base="$front"; fi
    cmp "$base/sidemark/$seed/ticks" "$base/frontwatch/$seed/ticks" || exit 1
    pairs+=(--pair "$base/sidemark/$seed" "$base/sidelog/$seed")
done
python3 -I "$recipes/tree_choices.py" --local "${pairs[@]}" > "$labor/sidetrips.csv" || exit 1
cmp docs/Ai/results/classic_workforce_sidetrips.csv "$labor/sidetrips.csv" || exit 1
```

## Starting the wood rules in Prehistoric

Use six of the latest controls. The three seats under pressure
keep the assignments used for the replay. The three others
use the usual alternating test seat. `firstwood` also
returns the already known citizens from the resource manager.
`zonewood` uses the militia's actual radius for each alert.
Neither needs new state across steps.

```bash
lua "$recipes/cutter_tests.lua" "$moves/firstwood/classic_lua/econ.lua" firstwood \
    "$moves/firstwood/classic_lua/resource.lua" || exit 1
lua "$recipes/cutter_tests.lua" "$moves/zonewood/classic_lua/econ.lua" zonewood || exit 1
for tag in sidewood firstwood zonewood
do
    cp -R "$labor/jobplan-seat" "$labor/$tag-seat" || exit 1
    cp "$moves/$tag/classic_lua/"*.lua "$labor/$tag-seat/" || exit 1
    for seed in 542 545 549 550
    do
        new_start "$tag" "$seed" || exit 1
    done
    for seed in 543 546
    do
        python3 -I "$runner/local_duel.py" "$latest/$tag/$seed" --exe "$simLatest" --seed "$seed" \
            --seconds 9000 --random-civ --incumbent "$labor/whole-jobplan" \
            --candidate "$labor/$tag-seat" --candidate-seat "$((2 - seed % 2))" || exit 1
    done
done
```

The first command difference in either seat must be the
expected worker and tree on the same clock in both games.
A unit hash can remain identical for several samples after
a change of destination. In the six `sidewood` pairs the
first changed tick followed that order by 795 to 2,850 ms
in the five changed games. Checking that the first differing
orders match avoids assuming a fixed delay.
When fewer than five minutes remain after the first order,
the five-minute wood fields are empty. This applies on 550
with `zonewood`. The `group_` and `town_` columns cover the
available time, reported as `follow_ms`. They include later
jobs. The first-minute count needs at least one full minute.

```bash
score_wood() {
    local tag=$1 table=$2 mode=$3 seed suffix
    local out="$labor/$table" pairs=() games=() modules=(--module econ.lua)
    if [[ $tag == firstwood ]]; then modules+=(--module resource.lua); fi
    shift 3
    for seed in "$@"
    do
        pairs+=(--pair "$latest/selfplan/$seed" "$latest/$tag/$seed")
        games+=(--game "$tag" "$latest/$tag/$seed")
    done
    python3 -I "$recipes/granary_pairs.py" --balances --label "$tag" "${modules[@]}" "${pairs[@]}" \
        --positions "$out.csv" --sites "$out-sites.csv" || return 1
    python3 -I "$recipes/labor.py" --check-jobs "${games[@]}" > "${out}_labor.csv" || return 1
    python3 -I "$recipes/matched_spending.py" --label "$tag" "${modules[@]}" "${pairs[@]}" \
        > "${out}_spend.csv" || return 1
    python3 -I "$recipes/tree_choices.py" "$mode" "${pairs[@]}" > "${out}_trips.csv" || return 1
    for suffix in "" _labor _trips _spend
    do
        cmp "docs/Ai/results/classic_workforce_$table$suffix.csv" "$out$suffix.csv" || return 1
    done
}
score_wood sidewood sidepre --nearby 542 543 545 546 549 550 || exit 1
score_wood firstwood firstpre --initial 542 543 545 546 549 550 || exit 1
score_wood zonewood zonepre --zone 542 543 545 546 549 550 || exit 1
python3 -I - "$latest" <<'PY' || exit 1
from pathlib import Path
import sys
sys.path[:0] = ["tools/classic_ai", "tools"]
import game_log, worker_orders
root = Path(sys.argv[1])
def follow(rule, seed, worker, start):
    log = root / rule / str(seed) / "game.log"
    deliveries = []
    for line in game_log.path_lines(log):
        event = worker_orders.EVENT.match(line)
        if not event or event[4] != "deposit" or int(event[1]) <= start:
            continue
        d = game_log.kv(event[5])
        if int(d["unit"]) == worker and int(d["amount"]) > 0:
            deliveries.append((int(event[1]), int(d["res"]), int(d["amount"])))
    data = worker_orders.order_summary(game_log.path_lines(log), 1 + seed % 2, history_for=[worker])
    history = data["histories"][worker]
    return [o for o in history["orders"] if o["ms"] >= start], history["hits"], deliveries
old, hits, paid = follow("selfplan", 549, 33556922, 7608761)
assert (old[0]["a"], old[1]["ms"], hits[0], paid[0]) == (457, 7637489, 7649345, (8140343, 3, 15))
new, hits, paid = follow("firstwood", 549, 33556922, 7608761)
assert new[0]["a"] == 589 and paid[:2] == [(7732622, 3, 15), (8018705, 6, 22)]
assert not hits or hits[0] > paid[0][0]
for tag in ("selfplan", "firstwood"):
    assert follow(tag, 542, 16782321, 6551468)[2][0][1] == 2
old, _, paid = follow("selfplan", 550, 16777362, 3047599)
assert any(o["action"] == "repair" for o in old[:6]) and paid[0] == (3286119, 6, 15)
PY
for seed in 546 549
do
    cmp "$latest/sidewood/$seed/ticks" "$latest/zonewood/$seed/ticks" || exit 1
done
python3 -I - "$latest" "$front" <<'PY' || exit 1
from pathlib import Path
import sys
sys.path.insert(0, "tools/classic_ai")
import copper
root, trials = map(Path, sys.argv[1:])
assert copper.compare(root / "zonewood/543", trials / "sidelog/543") == 1835
assert copper.compare(root / "zonewood/546", trials / "sidelog/546") == 5614
PY
```

## Fresh maps and the High rematch

Keep the scripts and simulator from the six games for
the next 16 Low starts. Set up the High game as in the
[earlier rematch](CLASSIC_SUPPLY_TESTS.md#comparing-one-changed-module-from-prehistoric)
so both versions face the same previous Classic.

```bash
for seed in {552..567}
do
    new_start selfplan "$seed" || exit 1
    new_start zonewood "$seed" || exit 1
done
cp -R "$labor/whole-jobplan" "$labor/whole-zonewood" || exit 1
cp "$moves/zonewood/classic_lua/econ.lua" "$labor/whole-zonewood/" || exit 1
python3 -I "$runner/local_duel.py" "$labor/rematch/zonewood" --exe "$simLiving" --seed 1323416794 \
    --seconds 7200 --incumbent "$danger/old" --candidate "$labor/whole-zonewood" --candidate-seat 2 \
    --resources high --opponent-civ "Byzantine Rome" --local-player-limits || exit 1
```

The paired scores stop at the earlier sample even if the
changed game lasts longer. The job audit uses each complete
trial.

```bash
score_wood zonewood zoneheld --zone {552..567} || exit 1
high="$labor/rematch/zonewood"
pairs=(--pair "$labor/rematch/jobplan" "$high")
out="$labor/zonehigh"
python3 -I "$recipes/granary_pairs.py" --balances --label zonewood --module econ.lua "${pairs[@]}" \
    --positions "$out.csv" --sites "$out-sites.csv" || exit 1
python3 -I "$recipes/labor.py" --check-jobs --game zonewood "$high" > "${out}_labor.csv" || exit 1
python3 -I "$recipes/matched_spending.py" --label zonewood --module econ.lua "${pairs[@]}" \
    > "${out}_spend.csv" || exit 1
python3 -I "$recipes/tree_choices.py" --zone "${pairs[@]}" > "${out}_trips.csv" || exit 1
for suffix in "" _labor _trips _spend
do
    cmp "docs/Ai/results/classic_workforce_zonehigh$suffix.csv" "$out$suffix.csv" || exit 1
done
```

## Twenty minutes around the first order

Use a release build of `ee-sim` at `792216986e` as
`simLua`. It includes the updated Lua code after the
previous speed comparison. Keep the older executable
for the two saves made on that build. Every trial uses
the identical executable and data as its save.

The five new saves are from the ordinary rule. Repeat
549 and 560 with the diversion active from Prehistoric
as a separate check of both full games and continuations.
These two saves do not supply the short trials.

```bash
repeat_timber() {
    local exe=$1 root=$2 tag=$3 seed=$4 at=$5 extra=()
    if [[ $tag != selfplan ]]; then
        extra+=(--candidate "$labor/$tag-seat" --candidate-seat "$((1 + seed % 2))")
    fi
    python3 -I "$runner/local_duel.py" "$root/$tag/$seed" --exe "$exe" --seed "$seed" \
        --seconds 9000 --random-civ --incumbent "$labor/whole-jobplan" \
        --verify-save-at-ms "$at" "${extra[@]}"
}
repeats="$labor/repeats"
early="$labor/timber"
repeat_timber "$simLua" "$repeats" zonewood 549 4440000 || exit 1
repeat_timber "$simLua" "$repeats" zonewood 560 2820000 || exit 1
for tag in zonemark homewood
do
    lua "$recipes/cutter_tests.lua" "$moves/$tag/classic_lua/econ.lua" "$tag" || exit 1
done
for seed in 543 546 549 555 560 563 567
do
    seat=$((1 + seed % 2))
    case "$seed" in
        543) at=6600000; seat=1 ;;
        546) at=4200000; seat=2 ;;
        549|567) at=4440000 ;;
        555) at=4260000 ;;
        560) at=2820000 ;;
        563) at=4140000 ;;
    esac
    if (( seed <= 546 )); then
        exe="$simLatest"
        src="$latest/checkpoint/$seed"
    else
        exe="$simLua"
        repeat_timber "$exe" "$repeats" selfplan "$seed" "$at" || exit 1
        src="$repeats/selfplan/$seed"
    fi
    cmp "$latest/selfplan/$seed/ticks" "$src/ticks" || exit 1
    for tag in zonemark zonewood homewood
    do
        python3 -I "$runner/local_trial.py" "$early/$tag/$seed" --exe "$exe" \
            --incumbent "$labor/whole-jobplan" --source "$src" --candidate-seat "$seat" \
            --at-ms "$at" --until-seconds "$((at / 1000 + 1200))" \
            --candidate "$moves/$tag/classic_lua" || exit 1
    done
done
```

Check the repeated full games against the originals,
excluding elapsed machine time and save notifications.
The original games did not write a checkpoint. Then
verify the short observer and the short `zonewood`
against the full games, including the last tick of
each interval. Orient the positions to the selected
seat. `zonemark` only reports alternative sites.

```bash
verify_timber() {
    python3 -I - "$latest" "$@" <<'PY'
from pathlib import Path
from itertools import zip_longest
import sys,json
sys.path.insert(0,'tools/classic_ai')
import copper
old,new=map(Path,sys.argv[1:3])
for spec in sys.argv[3:]:
    before,after=old/spec,new/spec
    for f in ("scripts/sources.json","ticks","economy.csv"):
        assert (before/f).read_bytes()==(after/f).read_bytes(),(spec,f)
    def game(folder):
        report=json.loads((folder/'report.json').read_text())
        for row in report["samples"]:
            del row["wall"]
        return {k:v for k,v in report.items() if not k.startswith("wall_")}
    assert game(before)==game(after),spec
    def events(folder):
        with (folder/"game.log").open() as lines:
            yield from (l for l in lines if " next.save " not in l)
    count=0
    for a,b in zip_longest(events(before),events(after)):
        assert a==b,(spec,count,str(a)[:120],str(b)[:120])
        count+=1
    length=len((before/'ticks').read_text().splitlines())
    for resume in sorted(after.glob('resume-*')):
        record=json.loads((resume/'verified.json').read_text())
        match=copper.compare(before,resume)
        assert match==record['ticks']
        print(spec,length,count,record['at_ms'],match)
PY
}
repeats="$labor/repeats"
early="$labor/timber"
verify_timber "$repeats" zonewood/{549,560} selfplan/{549,555,560,563,567} || exit 1
seeds=(543 546 549 555 560 563 567)
trials=()
for seed in "${seeds[@]}"
do
    for tag in zonewood homewood
    do
        trials+=(--trial "$tag" "$early/$tag/$seed")
    done
done
python3 -I "$recipes/timber_windows.py" "$early" "$latest" "${seeds[@]}" > "$labor/woodwindows.csv" || exit 1
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --metal --fishing --supply \
    "${trials[@]}" > "$labor/woodtowns.csv" || exit 1
cmp docs/Ai/results/classic_workforce_woodwindows.csv "$labor/woodwindows.csv" || exit 1
cmp docs/Ai/results/classic_workforce_woodtowns.csv "$labor/woodtowns.csv" || exit 1
```

## Completing the 32 wood comparisons

Use the ordinary `selfplan` runs from 536 through 551.
Of the six earlier pilots, four used the scheduled seat. Repeat
543 and 546 in the opposite seats to the pilots. Keep those
two pilots out of the 32. Set `simHandles` to a separate
release build at `2e1867c3c2`. The three saves below check
that build against the original full games.

```bash
(
    original="$latest"
    latest="$labor/second"
    mkdir -p "$latest/zonewood" || exit 1
    ln -s "$original/selfplan" "$latest/selfplan" || exit 1
    for seed in 542 545 549 550
    do
        ln -s "$original/zonewood/$seed" "$latest/zonewood/$seed" || exit 1
    done
    for seed in 536 537 538 539 540 541 543 544 546 547 548 551
    do
        new_start zonewood "$seed" || exit 1
    done
) || exit 1
handles="$labor/handles"
repeat_timber "$simHandles" "$handles" zonewood 549 4440000 || exit 1
repeat_timber "$simHandles" "$handles" zonewood 555 4260000 || exit 1
repeat_timber "$simHandles" "$handles" zonewood 560 2820000 || exit 1
```

Use `score_wood` and `verify_timber` from above. Check the
combined counts at the common cutoff for each pair.

```bash
( latest="$labor/second"; score_wood zonewood zoneother --zone {536..551} ) || exit 1
verify_timber "$labor/handles" zonewood/{549,555,560} || exit 1
python3 -I - "$labor" <<'PY' || exit 1
import csv, sys
from pathlib import Path
def sheets(suffix):
    groups = {"control": [], "zonewood": []}
    for tag in ("zoneother", "zoneheld"):
        with (Path(sys.argv[1]) / f"{tag}{suffix}.csv").open() as f:
            for r in csv.DictReader(f):
                assert int(r["seat"]) == 1 + int(r["seed"]) % 2
                groups[r["policy"]].append(r)
    for rows in groups.values():
        assert [int(r["seed"]) for r in rows] == list(range(536, 568))
    return list(groups.values())
def sums(groups, field):
    return [sum(int(row[field] or 0) for row in rows) for rows in groups]
positions, trips = sheets(""), sheets("_trips")
assert sums(trips, "first_batch") == [30, 30]
assert sums(trips, "returned") == [7, 15]
assert sums(trips, "outside") == [0, 0]
assert sums(trips, "town_combat") == [53, 101]
assert sums(positions, "lost_land") == [3498, 3532]
for rows in positions:
    print({key: sum(int(r[key]) for r in rows)
           for key in ("deposited", "deposited_wood", "lost_boats", "army", "military_exchange")})
PY
```
