# Replaying the third playtest experiments

These are accelerated Classic duels started in Prehistoric. The
[91 short comparisons](results/classic_supply_trials.csv) start from
24 verified saves on 20 map seeds. The save for each scored
window passed a reload check against the uninterrupted game.
Only the indicated seat changes after the save. The benchmark
uses simulated orders for both seats throughout. The private
human game log is unnecessary.

The [fishing, transfer and withdrawal trials](CLASSIC_SUPPLY_PILOTS.md)
add 73 runs from 17 saves, totaling 85,754 loaded simulation
ticks. Use the same commands with `suite=coast` in a fresh
directory. Different seats or cutoffs can share a save.

Use `suite=fields` for the [farm and mine job tests](CLASSIC_FARM_JOBS.md).
The [field schedule](../../tools/classic_ai/pilots/recovery/fields.txt)
also contains short diagnostic runs that end before the scored
experiments on the same save.

Use `suite=placement` for [these 37 trials](results/classic_placement_trials.csv)
of the wood list and Granary locations. The [schedule](../../tools/classic_ai/pilots/recovery/placement.txt)
starts with the regular `homejobs` economy in the tested seat.
The audit checked 43,496 simulation ticks from nine verified saves.

Use `suite=followup` in a new directory for the [longer
comparisons](results/classic_placement_followup.csv). The four saves
passed 12,718 reload checks in total. The seven trials ran for
22,765 ticks after loading. Every shorter run matched the
start of its longer counterpart, covering 4,681 control ticks
and 8,130 experimental ticks. Count each position once when
drawing conclusions about a policy.

Use `suite=pursuit` for the [citizen militia trials](results/classic_pursuit_trials.csv).
The five saves passed 12,789 reload checks. The 13 trials ran for
36,129 ticks after loading. On 456 use `settledplot` as the
reference for variants that also move the Granary. On the other
maps and for `citizenback` on 456, use `control`. The [militia
report](CLASSIC_MILITIA.md) lists the variants and how to follow
the original workers after each order.

Use `suite=roads` for the [outpost crew tests](results/classic_outpost_crews.csv).
Compare each trial to the control for the same clock interval.
The short tree census on 467 ends before the four longer trials.
The three saves reproduced all 9,300 checks after loading.
Nine trials covered 10,527 simulation ticks. The four observation
runs (`treeprofile`, `watchroad` and `watchjobs` twice) matched
all 4,562 checks against the corresponding control.

Use `suite=reserve` for the [emergency recruitment tests](results/classic_reserve_income.csv).
They use the same save on 467 as `roads`, through 10,800 seconds.
`watchpay` only logs opportunities. It matched all 3,158 checks.

## Compare the right rows

* Join on `seed`, `seat`, `first_sample_ms` and `last_sample_ms`.
  On 406 either seat can change. On 1627443 two different saves
  run to 5,100 seconds. On 362 one policy lost before the others.
  A pair with a different end time has its own control row.
* Compare the farm and mining experiments against `control` at the
  same cutoff. The six `recover` replays include both changes and
  the trace. The separate attack experiment is absent.
* For the small evacuations, compare `rally` and `ashore` to
  **`core`**. It contains the most recent destination check.
  The older controls for those saves predate that check. The
  `small` loss on 362 ends at 7,320 seconds. Do not subtract the
  later `core` counts from it.
* In `fields`, compare `farmcargo` against `severe` for the job
  correction alone and `safecargo` against `farmcargo` for the
  extra check on builders. Compare the metal job tests against
  `homecargo`. For runs of different lengths, compare only the
  shared tick prefix when checking that extra logging is neutral.
* `net_advantage` and `military_exchange` are already differences
  between the two sides of a game. Subtract the control value to
  measure a change. Compare collection, survivors, pressure, timing
  and outcomes separately. `end_ms` is the end of the underlying
  game, which can be later than the cutoff used for the score.

## Setup

Run the [targeted retreat setup](CLASSIC_TARGETED_RETREATS.md#reproducing-the-comparisons)
in Bash at the repository root. This defines `work`, `base`,
`original`, `target`, `scripts`, `members` and `buildings`. Keep
the same data and environment for a save and every trial against
it. Give the frozen scripts a temporary directory on the same
filesystem as the game assets so staging can use hard links.

The [overlay recipes](../../tools/classic_ai/pilots/recovery/overlays.txt)
give the variant, its parent or `-`, and the steps in order.
`module@revision` reads the committed file. `+` applies the
patch for this variant and `+name` reuses another variant's patch.
All 263 reconstructions matched the original script
bytes. The tested seat inherits unchanged files from its control.
The `game` saves use the 16-module template. The added module in
the incumbent is inert, with no calls in its army or economy code.

```bash
export EE_AI_EXP=deposits,spending
suite=${suite:-windows}
replay="$work/recovery-$suite"
recipes="$PWD/tools/classic_ai/pilots/recovery"
case "$suite" in
    windows) flags=(); expected=docs/Ai/results/classic_supply_trials.csv ;;
    coast) flags=(--supply --fishing); expected=docs/Ai/results/classic_coast_trials.csv ;;
    fields) flags=(--supply --fishing); expected=docs/Ai/results/classic_field_trials.csv ;;
    placement) flags=(--supply --fishing); expected=docs/Ai/results/classic_placement_trials.csv ;;
    followup) flags=(--supply --fishing); expected=docs/Ai/results/classic_placement_followup.csv ;;
    pursuit) flags=(--supply --fishing); expected=docs/Ai/results/classic_pursuit_trials.csv ;;
    roads) flags=(--supply --fishing); expected=docs/Ai/results/classic_outpost_crews.csv ;;
    reserve) flags=(--supply --fishing); expected=docs/Ai/results/classic_reserve_income.csv ;;
    *) exit 1 ;;
esac
mkdir -p "$replay"/{template,all,normal}
python3 -I "$recipes/prepare.py" "$replay/variants"
cp "$original"/*.lua "$replay/all/"
cp "$target/militia.lua" "$replay/all/"
git archive 48145a4dbe data/ai data/db data/lang tools | tar -x -C "$replay/template"
git archive 95d8d3d15d data/ai/classic_lua | tar -x -C "$replay/normal" --strip-components=3
git show cad371b29f:data/ai/classic_lua/metal.lua > "$replay/normal/metal.lua"
cp "$replay/normal/metal.lua" "$replay/template/data/ai/classic_lua/"
```

## Saved positions and replays

Each [initial](../../tools/classic_ai/pilots/recovery/windows.txt),
[coastal](../../tools/classic_ai/pilots/recovery/coast.txt),
[field](../../tools/classic_ai/pilots/recovery/fields.txt),
[placement](../../tools/classic_ai/pilots/recovery/placement.txt),
[follow-up](../../tools/classic_ai/pilots/recovery/followup.txt),
[pursuit](../../tools/classic_ai/pilots/recovery/pursuit.txt),
[outpost](../../tools/classic_ai/pilots/recovery/roads.txt)
or [reserve](../../tools/classic_ai/pilots/recovery/reserve.txt) row
specifies the name, script setup, seed, changed seat, save second,
score limit, capture limit and variants. `original` and `building`
are the earlier opponents against the opening from `cb46d6fe47`.
`early` uses the targeted evacuation in the second seat on High.
`opening` tests a first or second seat with that evacuation on Low.
`target` has it on both sides. `game` uses the later destination
check on both sides. `jobs` starts the tested seat with the
farm and mine changes against the older Classic opponent.
`cargo` uses that economy with the earlier tracing from the
16-map validation instead of the extra job diagnostics.

```bash
reports=()
while read -r key setup seed seat start stop limit names
do
    runner="$scripts"
    common="$base"
    control="$original"
    exe="$members"
    settings=(--random-civ)
    saves=("$start"000)
    if [[ $seed == 1627443 ]]
    then settings=(--local-player-limits --resources high --opponent-civ "Byzantine Rome")
    fi
    case "$setup" in
        building) exe="$buildings" ;;
        early) control="$replay/all" ;;
        opening) common="$original"; control="$target" ;;
        target) common="$replay/all"; control= ;;
        game) runner="$replay/template/tools/classic_ai"; common="$replay/normal"; control= ;;
        jobs) runner="$replay/template/tools/classic_ai"; common="$replay/normal"
              control="$replay/variants/homejobs/classic_lua" ;;
        cargo) runner="$replay/template/tools/classic_ai"; common="$replay/normal"
               control="$replay/variants/homecargo/classic_lua" ;;
        original) ;;
        *) exit 1 ;;
    esac
    source_game="$replay/source/$setup-$seed-$start"
    if [[ $key == town || $key == town0 ]]
    then
        source_game="$replay/source/town"
        saves=(5280000 6900000)
    fi
    initial=()
    previous=()
    if [[ -n $control ]]
    then
        initial=(--candidate "$control" --candidate-seat "$seat")
        previous=(--control "$control")
    fi
    if [[ ! -d $source_game ]]
    then
        python3 -I "$runner/local_duel.py" "$source_game" --exe "$exe" --incumbent "$common" \
            --seconds "$limit" --seed "$seed" "${settings[@]}" "${initial[@]}" --verify-save-at-ms "${saves[@]}"
    fi
    for name in $names
    do
        out="$replay/run/$name/$key"
        python3 -I "$runner/local_trial.py" "$out" --exe "$exe" --source "$source_game" \
            --at-ms "$start"000 --until-seconds "$stop" --incumbent "$common" "${previous[@]}" \
            --candidate-seat "$seat" --candidate "$replay/variants/$name/classic_lua"
        reports+=(--trial "$name" "$out")
    done
done < "$recipes/$suite.txt"
python3 -I tools/classic_ai/territory_rows.py --withdrawals --metal "${flags[@]}" "${reports[@]}" > "$replay/trials.csv"
cmp "$expected" "$replay/trials.csv"
```

The audit checked the save and configuration fingerprints, tested
modules, unchanged opposing seat, executable, logging switches,
resource limit logs and script errors. The initial trials contain 112,843
simulation ticks after loading. The start records are excluded.
Use [the supply reader](CLASSIC_SUPPLY.md) on a replay's `game.log`
to compare requested workers, actual staffing, site checks and
job durations.

## Full games

Use the setup above once. Each field has 16 new seeds, a
Classic control per seed and two separate challenges against
the same opponent. The scripts run from Prehistoric with a
150-minute game clock limit. The 16-module template preserves
the original 500 population setting. The scorer takes the last
common 30-second sample of all three games on a map. The
outcome column separately records defeat, victory or time limit.

```bash
supply_field() {
    local policy=$1 label=$2
    shift 2
    local dir="$replay/full/$policy"
    local runner="$replay/template/tools/classic_ai"
    local variant="$replay/variants/$policy/classic_lua"
    local seed
    local -a args
    for seed in "$@"
    do
        args=(--exe "$members" --incumbent "$replay/normal" --seconds 9000 --seed "$seed" --random-civ)
        python3 -I "$runner/local_duel.py" "$dir/bank/$seed/control" "${args[@]}"
        python3 -I "$runner/local_duel.py" "$dir/bank/$seed/candidate" "${args[@]}" \
            --candidate "$variant" --candidate-seat 1
        python3 -I "$runner/local_duel.py" "$dir/reverse/$seed" "${args[@]}" \
            --candidate "$variant" --candidate-seat 2
    done
    python3 -I tools/classic_ai/territory_rows.py --withdrawals --metal --supply --fishing \
        --bank "$policy" "$dir/bank" --swap "$policy" "$dir/reverse" --seeds "$@" > "$dir/results.csv"
    cmp "$dir/results.csv" "docs/Ai/results/classic_supply_$label.csv"
}
supply_field recover validation {424..439}
supply_field severe holdout {440..455}
supply_field homecargo final {456..471}
dir="$replay/full/homecargo"
python3 -I "$recipes/assignments.py" "$dir" > "$dir/assignments.csv"
python3 -I "$recipes/assignments.py" "$dir" --decisions homecargo > "$dir/decisions.csv"
cmp docs/Ai/results/classic_supply_assignments.csv "$dir/assignments.csv"
cmp docs/Ai/results/classic_supply_decisions.csv "$dir/decisions.csv"
python3 -I tools/classic_ai/land_forces.py "$dir/results.csv" --bank "$dir/bank" \
    --swap "$dir/reverse" > "$dir/land.csv"
cmp docs/Ai/results/classic_supply_land.csv "$dir/land.csv"
python3 -I "$recipes/outposts.py" "$dir/results.csv" --bank "$dir/bank" \
    --swap "$dir/reverse" --policy homecargo > "$dir/outposts.csv"
cmp docs/Ai/results/classic_supply_outposts.csv "$dir/outposts.csv"
```

Two development rechecks used the four-to-one rule at the two
extremes of the earlier test. Compare the indicated seat to
the same seed's control above through 8,610 seconds on 428 and
9,000 seconds on 434. The rechecks are excluded from the fresh
comparison. They used the same complete opening as the control.

```bash
for seat in 1 2
do
    if [[ $seat == 1 ]]
    then seed=434
    else seed=428
    fi
    python3 -I "$replay/template/tools/classic_ai/local_duel.py" "$replay/recheck/$seed" \
        --exe "$members" --incumbent "$replay/normal" --seconds 9000 --seed "$seed" --random-civ \
        --candidate "$replay/variants/severe/classic_lua" --candidate-seat "$seat"
done
```

The scripts check for the same game data and opponent. The
separate audit checked logs for script, budget, storage and
memory failures. It verified script fingerprints for both seats,
complete tick streams and identical Stone and Copper times for
each tested pair. It compared every tick before the tested
seat's Copper advance, or all ticks if that seat never advanced.

## Three pressure rechecks

Keep the control games on 440, 452 and 455 from the `severe`
comparison. These particular seats were chosen for the
[farm and mine follow-up](CLASSIC_FARM_JOBS.md#three-full-games-under-pressure).
Run each change against that same opponent.

```bash
for ticket in 440.2 452.1 455.2
do
    seed=${ticket%.*}
    seat=${ticket#*.}
    for policy in homejobs markedguard
    do
        python3 -I "$replay/template/tools/classic_ai/local_duel.py" "$replay/recheck/$policy/$seed" \
            --exe "$members" --incumbent "$replay/normal" --seconds 9000 --seed "$seed" --random-civ \
            --candidate "$replay/variants/$policy/classic_lua" --candidate-seat "$seat"
    done
done
python3 -I - "$replay" > "$replay/recheck/jobs.csv" <<'PY'
import csv, json, sys
from pathlib import Path
sys.path.insert(0, "tools/classic_ai")
import territory_rows as tr
root = Path(sys.argv[1])
prices = tr.local_bank.exchange.prices()
rows = []
labels = ["control", "homejobs", "markedguard"]
for seed, seat in [(440, 2), (452, 1), (455, 2)]:
    games = [root / "full/severe/bank" / str(seed) / "control"]
    games.extend(root / "recheck" / tag / str(seed) for tag in labels[1:])
    end = min(json.loads((p / "economy.json").read_text())["last_seconds"] for p in games)
    a, b = tr.local_bank.paired_folders(*games[:2], seed, prices, end, candidate_seat=seat)
    same, c = tr.local_bank.paired_folders(games[0], games[2], seed, prices, end, candidate_seat=seat)
    assert a == same
    for row, game, tag in zip((a, b, c), games, labels):
        rows.append(tr.describe(row, game / "game.log", seat, tag, withdrawals=True,
                                metal=True, supply=True, fishing=True))
writer = csv.DictWriter(sys.stdout, fieldnames=rows[0].keys(), lineterminator="\n")
writer.writeheader()
writer.writerows(rows)
PY
cmp docs/Ai/results/classic_job_rechecks.csv "$replay/recheck/jobs.csv"
```

## Four fresh maps

Use a release `ee-sim` at `e94c1bfb57` with the `41f896ce67`
checkout's scripts, tables and Python runner. This is a separate
experiment from the saves above. The executable here had SHA-256
`15800332139db91a3fbfbf489dea18fc8a59a7ade2c6ba22d5e0e03de990ffd0`.
Keep the runner on the same filesystem as the installed assets.
The ordinary 15-module Classic is both the control and the
unchanged opponent. Only the indicated seat changes.

Run after Setup. Use `current_sim` for the full path to the
release executable. Build it with `cargo build --release --locked
--bin ee-sim` at that revision. Each seed has a single control
and two games per policy. The twelve [placement runs](results/classic_placement_screen.csv)
through 6,600 seconds contain 92,844 simulation ticks in all,
including 30,009 matched tick comparisons before Copper.

```bash
screen=$(mktemp -d "$PWD/build/sim/placement.XXXXXX")
git archive 41f896ce67 data/ai data/db data/lang tools | tar -x -C "$screen"
current_runner="$screen/tools/classic_ai"
field_test() {
    local policy=$1 label=$2 seed seat path
    local test="$screen/$policy"
    local -a args
    for seed in {472..475}
    do
        args=(--exe "$current_sim" --incumbent "$screen/data/ai/classic_lua"
              --seconds 6600 --random-civ --seed "$seed")
        if [[ ! -f "$screen/control/$seed/economy.json" ]]
        then
            python3 -I "$current_runner/local_duel.py" "$screen/control/$seed" "${args[@]}"
        fi
        mkdir -p "$test/bank/$seed"
        ln -s "$screen/control/$seed" "$test/bank/$seed/control"
        for seat in 1 2
        do
            path="$test/bank/$seed/candidate"
            if [[ $seat == 2 ]]
            then path="$test/reverse/$seed"
            fi
            python3 -I "$current_runner/local_duel.py" "$path" "${args[@]}" --candidate-seat "$seat" \
                --candidate "$replay/variants/$policy/classic_lua"
        done
    done
    python3 -I tools/classic_ai/territory_rows.py --withdrawals --metal --supply --fishing \
        --bank "$policy" "$test/bank" --swap "$policy" "$test/reverse" --seeds {472..475} > "$test/results.csv"
    cmp "$test/results.csv" "docs/Ai/results/classic_${label}_screen.csv"
}
field_test sheltered placement
field_test localdefense pursuit
```

The [pursuit screen](results/classic_pursuit_screen.csv) reuses the four
controls. All 61,896 tick comparisons matched after enabling the
10-tile limit without the placement experiment. For the selection
cost check alone, use the same settings with `batchcheck` in seat
one and compare the four `ticks` files to the controls.

## Saving during a fight

Run after Setup with `suite=pursuit`. The placement experiment
began at the loaded time of 3,480.829 seconds. Starting that site
search in Prehistoric already moves a different Granary before
the save. The two time checks below reproduce the switch before
making a second save **during** the attack.

```bash
runner="$replay/template/tools/classic_ai"
check="$replay/fight"
for name in defendplots guardplots
do
    ai="$check/$name"
    out="$check/run-$name"
    mkdir -p "$ai"
    cp "$replay/variants/homejobs/classic_lua/"*.lua "$ai/"
    cp "$replay/variants/$name/classic_lua/"*.lua "$ai/"
    sed -i 's/if view.epoch >= 2 and view.epoch <= 13/if view.time >= 3480829 and view.epoch >= 2 and view.epoch <= 13/' "$ai/build.lua"
    sed -i 's/if #mobilized > 0 and targeted_retreat(memory)/if time >= 3480829 and #mobilized > 0 and targeted_retreat(memory)/' "$ai/militia.lua"
    python3 -I "$runner/local_duel.py" "$out" --exe "$members" --incumbent "$replay/normal" \
        --seed 456 --random-civ --seconds 4960 --candidate-seat 2 --candidate "$ai" --verify-save-at-ms 4610000
    rg 'militia.pursuit' "$out/game.log" "$out/resume-4610000/game.log"
done
```

In each version the attack occurred at 4,602.638 seconds. The
save at 4,610.561 held the active order. Both versions matched
their uninterrupted games over 409 checks, including the stop
for 19 workers at 4,625.153 or 4,638.491 seconds respectively.

### Reproducing the crowded raid

Use the same Setup. Keep a clean copy of the earlier script and
an optimized version with the original logging. In both cases
the late raid is on the first seat. The standard runner rejects
script failures. Here we expect that rejection only for the two
original versions and check the precise failure times.

```bash
runner="$replay/template/tools/classic_ai"
raid="$replay/raid"
mkdir -p "$raid/live"
git show 41f896ce67:data/ai/classic_lua/militia.lua > "$raid/live/militia.lua"
ref="$replay/variants/rangecheck/classic_lua"
python3 -I "$runner/local_duel.py" "$raid/source" --exe "$members" --incumbent "$replay/normal" \
    --seed 467 --random-civ --seconds 10800 --candidate-seat 1 --candidate "$ref" --verify-save-at-ms 10590000
for name in core live batchcheck localguard
do
    change="$replay/variants/$name/classic_lua"
    if [[ $name == live ]]
    then change="$raid/live"
    fi
    trial="$raid/$name-run"
    if python3 -I "$runner/local_trial.py" "$trial" --exe "$members" --incumbent "$replay/normal" \
        --source "$raid/source" --at-ms 10590000 --control "$ref" --candidate-seat 1 --candidate "$change"
    then
        [[ $name == batchcheck || $name == localguard ]] || exit 1
        cmp "$trial/ticks" "$raid/source/resume-10590000/ticks" || exit 1
    else
        [[ $name == core || $name == live ]] || exit 1
        for t in 10664873 10669376 10674620
        do
            grep -q "SIM next.error p1 t=$t in=micro status=budget_exceeded" "$trial/log" || exit 1
        done
    fi
done
```

For the instruction estimates, copy `core` and `rangecheck` to
separate directories. In each `militia.lua` print `ai.used()` at
the start of `if targeted then` and immediately before `if fallback
and #` in the same block. Use those copies in the same trials.
The uninstrumented replays establish whether the failure occurs.
The meter readings only locate the cost.

## Following the second seat on 467

Use the [setup](#setup) with `suite=roads`. The control here stops
at 177 minutes, before the first budget error. See [the separate
reproduction](#reproducing-the-crowded-raid) for the error and fix.
Both trials matched the complete 150-minute prefixes of their
respective games. Only seat two is in [the timeline](results/classic_supply_467.csv).

```bash
runner="$replay/template/tools/classic_ai"
extended="$replay/extended467"
args=(--exe "$members" --incumbent "$replay/normal" --seed 467 --random-civ)
python3 -I "$runner/local_duel.py" "$extended/control" "${args[@]}" \
    --seconds 10620 --verify-save-at-ms 10590000
args+=(--seconds 10800 --candidate "$replay/variants/homecargo/classic_lua")
python3 -I "$runner/local_duel.py" "$extended/first" "${args[@]}" --candidate-seat 1
python3 -I "$runner/local_duel.py" "$extended/homecargo" "${args[@]}" \
    --candidate-seat 2 --verify-save-at-ms 8100000
python3 -I - "$extended" > "$extended/timeline.csv" <<'PY'
import csv, sys
from pathlib import Path
rows = []
for policy in ("control", "homecargo"):
    with (Path(sys.argv[1]) / policy / "economy.csv").open(newline="") as source:
        for row in csv.DictReader(source):
            if row["seat"] == "opponent" and int(row["seconds"]) in (
                    8100, 8280, 8400, 8550, 9000, 9300, 9420, 9540, 9660, 9900, 10200, 10620):
                rows.append(dict(seed=467, policy=policy, **row))
writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
writer.writeheader()
writer.writerows(sorted(rows, key=lambda r: int(r["seconds"])))
PY
cmp docs/Ai/results/classic_supply_467.csv "$extended/timeline.csv"
```

## Full validation of the militia

Use [Setup](#setup) and the `current_sim` executable from
[Four fresh maps](#four-fresh-maps). Keep the normal 15-module
scripts. Both sides get the budget correction. Only the tested
seat gets the 15-tile pursuit limit. Run the three games for a
seed in separate directories, even if they finish identically.

```bash
check=$(mktemp -d "$PWD/build/sim/militia.XXXXXX")
git archive 41f896ce67 data/ai data/db data/lang tools | tar -x -C "$check"
mkdir "$check/fixed"
git archive 113380b130 data/ai/classic_lua | tar -x -C "$check/fixed" --strip-components=3
runner="$check/tools/classic_ai"
for seed in {476..491}
do
    args=(--exe "$current_sim" --incumbent "$check/fixed" --seed "$seed" --seconds 9000 --random-civ)
    python3 -I "$runner/local_duel.py" "$check/bank/$seed/control" "${args[@]}"
    args+=(--candidate "$replay/variants/localguard/classic_lua")
    python3 -I "$runner/local_duel.py" "$check/bank/$seed/candidate" "${args[@]}" --candidate-seat 1
    python3 -I "$runner/local_duel.py" "$check/reverse/$seed" "${args[@]}" --candidate-seat 2
done
python3 -I tools/classic_ai/territory_rows.py --withdrawals --metal --supply --fishing \
    --bank guarded "$check/bank" --swap guarded "$check/reverse" --seeds {476..491} > "$check/results.csv"
cmp docs/Ai/results/classic_militia_final.csv "$check/results.csv"
python3 -I tools/classic_ai/land_forces.py "$check/results.csv" --bank "$check/bank" \
    --swap "$check/reverse" > "$check/land.csv"
cmp docs/Ai/results/classic_militia_land.csv "$check/land.csv"
```

## Updating one seat at a time in game three

Use `current_sim` from [Four fresh maps](#four-fresh-maps).
All four games use the same engine and tables. Seat one uses
the local player's limits and the default Expansionism and spear
preset. The second seat has Byzantine Rome. Compare each
challenger with the old pair before examining the game with
both players updated. See the [results](CLASSIC_GAME_3.md#replaying-with-the-farm-and-militia-changes).

```bash
export EE_AI_EXP=deposits,spending
test3=$(mktemp -d "$PWD/build/sim/playtest3.XXXXXX")
git archive 41f896ce67 data/ai data/db data/lang tools | tar -x -C "$test3"
mkdir "$test3/old" "$test3/current"
git archive 6f249e5364 data/ai/classic_lua | tar -x -C "$test3/old" --strip-components=3
git archive 6d348ef447 data/ai/classic_lua | tar -x -C "$test3/current" --strip-components=3
runner3="$test3/tools/classic_ai"
seed=1323416794
common3=(--exe "$current_sim" --seed "$seed" --resources high --local-player-limits
         --opponent-civ "Byzantine Rome")
old3=("${common3[@]}" --incumbent "$test3/old" --seconds 5460)
mix3=("${old3[@]}" --candidate "$test3/current")
python3 -I "$runner3/local_duel.py" "$test3/bank/$seed/control" "${old3[@]}"
python3 -I "$runner3/local_duel.py" "$test3/bank/$seed/candidate" "${mix3[@]}" --candidate-seat 1
python3 -I "$runner3/local_duel.py" "$test3/reverse/$seed" "${mix3[@]}" --candidate-seat 2
python3 -I "$runner3/local_duel.py" "$test3/duel" "${common3[@]}" --incumbent "$test3/current" --seconds 5460
python3 -I tools/classic_ai/territory_rows.py --withdrawals --metal --supply --fishing \
    --bank current "$test3/bank" --swap current "$test3/reverse" --seeds "$seed" > "$test3/changes.csv"
cmp docs/Ai/results/classic_game3_updated.csv "$test3/changes.csv"
python3 -I - "$test3" > "$test3/samples.csv" <<'PY'
import csv, sys
from pathlib import Path
sys.path.insert(0, "tools/classic_ai")
import supply

root = Path(sys.argv[1])
bank = root / "bank/1323416794"
folders = [bank / "control", bank / "candidate", root / "reverse/1323416794", root / "duel"]
rows = []
for test, folder in zip(("old", "first", "second", "both"), folders):
    for seat, label in enumerate(("local", "opponent"), 1):
        events = supply.records(supply.game_log.path_lines(folder / "game.log"), seat)
        sites = {ms: d for ms, event, d in events if event == "fields"}
        with (folder / "economy.csv").open(newline="") as stream:
            for r in csv.DictReader(stream):
                if r["seat"] == label and int(r["seconds"]) in (3930, 4320, 4800, 5460):
                    rows.append(dict(test=test, **r, **sites[int(r["ms"])]))
assert len(rows) == 32
writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
writer.writeheader()
writer.writerows(rows)
PY
cmp docs/Ai/results/classic_game3_samples.csv "$test3/samples.csv"
```

For the spending comparison, sum the five entries of `soldiers`
on the `p1 cp spend` lines with timestamps 2976094 through 3926089
inclusive. For the two job changes search the game logs for the
worker IDs 16777405, 33555302 and 33555294 and follow the accepted
orders to their `deposit` records.

## Rebuild near a recently attacked Granary

First [verify the five positions](CLASSIC_DANGER_SAVES.md#reproducing-the-five-positions)
using game save 0.292. Continue in the same Bash shell. Four Low
starts use the same script on both sides. The High start changes
the second seat of the game three replay. The [list](../../tools/classic_ai/pilots/recovery/retry.txt)
gives the key, opponent setup, seed, seat, requested save, stop,
source limit in seconds and pilot names. Use the scorer from
`a1e5b3f441` in the temporary runner for [accurate loss times](CLASSIC_WORKER_TESTS.md#tower-placement-and-construction-losses).

```bash
recipes=tools/classic_ai/pilots/recovery
git show a1e5b3f441:tools/classic_ai/local_bank.py > "$runner/local_bank.py"
python3 -I "$recipes/prepare.py" "$danger/policies"
args=()
while read -r key role seed seat at end cap tags
do
    common=(--incumbent "$danger/fixed")
    if [[ "$role" == pair ]]; then
        common=(--incumbent "$danger/old" --control "$danger/current")
    fi
    for tag in $tags
    do
        out="$danger/trial/$tag/$key"
        python3 -I "$runner/local_trial.py" "$out" --source "$danger/current-saves/$seed" \
            --exe "$sim292" "${common[@]}" --candidate-seat "$seat" \
            --candidate "$danger/policies/$tag/classic_lua" \
            --at-ms "${at}000" --until-seconds "$end" || exit 1
        if [[ "$tag" == witnessfield ]]; then
            cmp "$out/ticks" "$danger/current-saves/$seed/resume-${at}000/ticks" || exit 1
        fi
        args+=(--trial "$tag" "$out")
    done
done < "$recipes/retry.txt"
python3 -I tools/classic_ai/territory_rows.py --withdrawals --metal --supply --fishing \
    "${args[@]}" > "$danger/retry.csv"
cmp docs/Ai/results/classic_granary_retry.csv "$danger/retry.csv"
```

For a single comparison, check each proposal against the build
receipt. Look up the foundation ID and the worker in the unit
logs. Count direct food deliveries using the store ID.

```bash
for tag in witnessfield compactfield
do
    log="$danger/trial/$tag/1323416794.2.5100/game.log"
    rg ' p2 .* (granary\.(raid|site)|next[.]cmd build .*b=33558448|next[.]cmd gather .*first=(33555275|33558428))' "$log"
    python3 -I tools/classic_ai/supply.py "$log" --player 2 --stores
done
```

## Repeating and reversing a retreat

Follow the [save setup](CLASSIC_DANGER_SAVES.md#reproducing-the-five-positions)
through the five verified positions. Use Bash and the same executable,
assets and switches. Use a new directory for `policies` if you have
already run the Granary comparison. The [schedule](../../tools/classic_ai/pilots/recovery/moves.txt)
gives the source group, seed, changed seat, requested save, time
limit in seconds and policies. `grid` reuses three of the earlier
saves. Two Low saves in that group predate the pursuit limit. Their
`early` scripts preserve this difference. High always pairs the
playtest opponent with the current second seat.

```bash
recipes=tools/classic_ai/pilots/recovery
git show a1e5b3f441:tools/classic_ai/local_bank.py > "$runner/local_bank.py"
python3 -I "$recipes/prepare.py" "$danger/move-policies"
args=()
while read -r src seed seat at end tags
do
    root="$danger/$src"
    if [[ "$src" == grid ]]; then
        root="$danger/current-saves"
    elif [[ "$seed" == 1323416794 ]]; then
        run_danger_save "$sim292" "$root" "$seed" "$at" "$end" || exit 1
    else
        python3 -I "$runner/local_duel.py" "$root/$seed" --exe "$sim292" \
            --incumbent "$danger/current" --random-civ --seed "$seed" \
            --seconds "$end" --verify-save-at-ms "${at}000" || exit 1
    fi
    prefix=
    common=(--incumbent "$danger/current")
    if [[ "$seed" == 1323416794 ]]; then
        common=(--incumbent "$danger/old" --control "$danger/current")
    elif [[ "$src" == grid ]]; then
        prefix=early
        common=(--incumbent "$danger/fixed")
    fi
    for tag in $tags
    do
        out="$danger/moves/$tag/$seed.$seat.$at"
        python3 -I "$runner/local_trial.py" "$out" --source "$root/$seed" \
            --exe "$sim292" "${common[@]}" --candidate-seat "$seat" \
            --candidate "$danger/move-policies/$prefix$tag/classic_lua" \
            --at-ms "${at}000" --until-seconds "$end" || exit 1
        if [[ "$tag" == watchmove ]]; then
            cmp "$out/ticks" "$root/$seed/resume-${at}000/ticks" || exit 1
        fi
        args+=(--trial "$tag" "$out")
    done
done < "$recipes/moves.txt"
python3 -I tools/classic_ai/territory_rows.py --withdrawals --metal --supply --fishing \
    "${args[@]}" > "$danger/moves.csv"
python3 -I "$recipes/retreats.py" "${args[@]}" > "$danger/cohorts.csv"
cmp docs/Ai/results/classic_retreat_moves.csv "$danger/moves.csv"
cmp docs/Ai/results/classic_retreat_cohorts.csv "$danger/cohorts.csv"
```

To extend the early 491 comparison through the later raid,
repeat the loop with this single line as input. Give the new trials
their own output directory. Compare the tick prefixes including
`LOADED` with the original 6,000-second save and its two trials.

```text
extended 491 1 6000 7980 nearmove issuedmove
```

## Starting the retreat tests from Prehistoric

Use the same shell and reconstructed policies as the
[short replays](#repeating-and-reversing-a-retreat). The two
banks share one control per seed. Keep the argument order to
compare the [positions](results/classic_retreat_openings.csv) and the
[first affected workers](results/classic_retreat_groups.csv) byte for byte.

```bash
root="$danger/openings"
policies=(nearmove holdcourse)
for n in {492..495}
do
    common=(--exe "$sim292" --incumbent "$danger/current" --random-civ --seed "$n" --seconds 6600)
    python3 -I "$runner/local_duel.py" "$root/base/$n" "${common[@]}" || exit 1
    for tag in "${policies[@]}"
    do
        bank="$root/bank-$tag/$n"
        mkdir -p "$bank"
        ln -s "$root/base/$n" "$bank/control"
        candidate=(--candidate "$danger/move-policies/$tag/classic_lua")
        python3 -I "$runner/local_duel.py" "$bank/candidate" "${common[@]}" \
            "${candidate[@]}" --candidate-seat 1 || exit 1
        python3 -I "$runner/local_duel.py" "$root/swap-$tag/$n" "${common[@]}" \
            "${candidate[@]}" --candidate-seat 2 || exit 1
    done
done
args=()
for tag in "${policies[@]}"
do
    args+=(--bank "$tag" "$root/bank-$tag" --swap "$tag" "$root/swap-$tag")
done
python3 -I tools/classic_ai/territory_rows.py --withdrawals --metal --supply --fishing \
    "${args[@]}" --seeds {492..495} > "$root/positions.csv"
python3 -I "$recipes/retreats.py" "${args[@]}" --seeds {492..495} > "$root/groups.csv"
cmp docs/Ai/results/classic_retreat_openings.csv "$root/positions.csv"
cmp docs/Ai/results/classic_retreat_groups.csv "$root/groups.csv"
```

## Checking the worker's position at assignment

Reuse the verified sources and `move-policies` from the
[retreat replays](#repeating-and-reversing-a-retreat), prepared
with the current overlay list. The [schedule](../../tools/classic_ai/pilots/recovery/recalls.txt)
uses the same source group, seed, changed seat, requested
save, time limit and policy columns. All Low positions here use
the pursuit limit. The position probes run in `watchzone` alone.

```bash
recall_trials() {
    local schedule=$1 output=$2
    shift 2
    local src seed seat at end tags tag out sim
    local -a args=() common
    while read -r src seed seat at end tags
    do
        sim=$sim292
        case "$src" in
            farmcheck|reservestarts|splitreserve|nearbank) sim=$sim293 ;;
        esac
        common=(--incumbent "$danger/current")
        if [[ "$seed" == 1323416794 ]]; then
            common=(--incumbent "$danger/old" --control "$danger/current")
        elif [[ "$src" == splitreserve ]]; then
            common+=(--control "$danger/move-policies/latefour/classic_lua")
        fi
        for tag in $tags
        do
            out="$output/$tag/$seed.$seat.$at"
            python3 -I "$runner/local_trial.py" "$out" --source "$danger/$src/$seed" \
                --exe "$sim" "${common[@]}" --candidate-seat "$seat" \
                --candidate "$danger/move-policies/$tag/classic_lua" \
                --at-ms "${at}000" --until-seconds "$end" || return 1
            case "$tag" in
                watchzone|watchguard|watchfire|watchrefuge|watchcash|watchready|watchbarracks)
                    cmp "$out/ticks" "$danger/$src/$seed/resume-${at}000/ticks" || return 1 ;;
            esac
            args+=(--trial "$tag" "$out")
        done
    done < "$schedule"
    python3 -I tools/classic_ai/territory_rows.py --withdrawals --metal --supply --fishing \
        "${args[@]}" "$@" > "$output/positions.csv"
}
recall_trials "$recipes/recalls.txt" "$danger/recalls" || exit 1
python3 -I "$recipes/recalls.py" "$danger/recalls" > "$danger/recalls/orders.csv"
cmp docs/Ai/results/classic_recall_sites.csv "$danger/recalls/positions.csv"
cmp docs/Ai/results/classic_recall_orders.csv "$danger/recalls/orders.csv"
```

The first receipt on a loaded timeline can concern a worker who
was assigned a job or withdrew before the save. The reader uses
only the orders in the loaded log. A zone carried across the save
can still cause a recall. Its origin is unknown if the corresponding
`militia.zone` line is missing.

To check recall frequency across the 16 [militia control
maps](#full-validation-of-the-militia), start with `check` from
that comparison. The following uses the first Copper or later
sample per seat and the same final times as the published rows.

```bash
python3 -I - "$check/bank" <<'PY'
from collections import Counter
import csv, sys
from pathlib import Path
sys.path.insert(0, "tools/classic_ai")
from worker_orders import game_log, order_summary
counts = Counter()
with open("docs/Ai/results/classic_militia_final.csv") as f:
    controls = [row for row in csv.DictReader(f) if row["policy"] == "control"]
for row in controls:
    seat = int(row["seat"])
    log = Path(sys.argv[1]) / row["seed"] / "control/game.log"
    samples = game_log.read(log)[2][seat]
    end = int(row["last_sample_ms"])
    start = next((t for t, s in samples if int(s["epoch"]) >= 2), end + 1)
    data = order_summary(game_log.path_lines(log), seat, include_interruptions=True)
    quick = [q for q in data["quick_recalls"] if q["ms"] <= end]
    assert len(quick) == int(row["quick_recall"])
    after = [q for q in quick if q["ms"] >= start]
    danger = [q for q in after if q["reason"] == "danger_zone"]
    counts.update(all_epochs=len(quick), copper=len(after), danger=len(danger),
                  hit=sum(q["recent_hit"] for q in danger))
print(counts)
PY
```

## Fresh assignments after Copper

Keep the [four opening controls](#starting-the-retreat-tests-from-prehistoric).
Only the two changed seats need to play again for each policy.
The same function also works for a single alternative policy.

```bash
opening_jobs() {
    local output=$1 n tag bank
    local -a args=() common
    local first=${first_opening:-492} last=${last_opening:-495} engine=${opening_sim:-$sim292}
    shift
    for tag in "$@"
    do
        for n in $(seq "$first" "$last")
        do
            bank="$root/bank-$tag/$n"
            mkdir -p "$bank"
            ln -s "$root/base/$n" "$bank/control"
            common=(--exe "$engine" --incumbent "$danger/current" --random-civ --seed "$n"
                    --seconds 6600 --candidate "$danger/move-policies/$tag/classic_lua")
            python3 -I "$runner/local_duel.py" "$bank/candidate" "${common[@]}" \
                --candidate-seat 1 || return 1
            python3 -I "$runner/local_duel.py" "$root/swap-$tag/$n" "${common[@]}" \
                --candidate-seat 2 || return 1
        done
        args+=(--bank "$tag" "$root/bank-$tag" --swap "$tag" "$root/swap-$tag")
    done
    python3 -I tools/classic_ai/territory_rows.py --withdrawals --metal --supply --fishing \
        "${args[@]}" --seeds $(seq "$first" "$last") > "$output"
}
root="$danger/openings"
opening_jobs "$root/jobs.csv" sparecrew sparebatch || exit 1
cmp docs/Ai/results/classic_recall_openings.csv "$root/jobs.csv"
```

## Shortages during a siege and departures during an advance

Use `recall_trials` from the [position checks](#checking-the-workers-position-at-assignment)
and `opening_jobs` from the [fresh games](#fresh-assignments-after-copper).
Keep the original seven saves. The [worker schedule](../../tools/classic_ai/pilots/recovery/relief.txt)
adds three Low positions. One is the 7,350-second save on 479.
Use the [0.293 executable and verified start](CLASSIC_FARM_HEIGHTS.md#repeat-the-check)
for this position. The two later saves on the same timeline are
for the engine test only. The [ship trials](../../tools/classic_ai/pilots/recovery/ships.txt)
reuse six of the ten positions. Keep the same simulated opponent
and use the building counts in log order for these comparisons.

The [early departures](../../tools/classic_ai/pilots/recovery/guards.txt)
use four Low games and the High rematch. The [deadline tests](../../tools/classic_ai/pilots/recovery/deadlines.txt)
add four more Low games. These and the two remaining worker
positions use 0.292 with the [same setup](CLASSIC_DANGER_SAVES.md#reproducing-the-five-positions).

```bash
git show 08ccd89c9a:tools/classic_ai/local_bank.py > "$runner/local_bank.py"
for schedule in relief guards deadlines ships
do
    while read -r src seed seat at end tags
    do
        [[ "$src" == zstorm || "$src" == gclose || "$src" == guardwin ]] || continue
        root="$danger/$src"
        if [[ -s "$root/$seed/resume-${at}000/verified.json" ]]; then continue; fi
        if [[ "$seed" == 1323416794 ]]; then
            run_danger_save "$sim292" "$root" "$seed" "$at" "$end" || exit 1
        else
            python3 -I "$runner/local_duel.py" "$root/$seed" --exe "$sim292" \
                --incumbent "$danger/current" --random-civ --seed "$seed" \
                --seconds "$end" --verify-save-at-ms "${at}000" || exit 1
        fi
    done < "$recipes/$schedule.txt"
    recall_trials "$recipes/$schedule.txt" "$danger/$schedule" || exit 1
done
cmp docs/Ai/results/classic_recall_relief.csv "$danger/relief/positions.csv"
cmp docs/Ai/results/classic_guard_departures.csv "$danger/guards/positions.csv"
cmp docs/Ai/results/classic_guard_deadlines.csv "$danger/deadlines/positions.csv"
cmp docs/Ai/results/classic_ship_reach.csv "$danger/ships/positions.csv"
python3 -I "$recipes/recalls.py" "$danger/ships" --fire > "$danger/ships/orders.csv"
cmp docs/Ai/results/classic_ship_orders.csv "$danger/ships/orders.csv"
root="$danger/openings"
opening_jobs "$root/relief.csv" twojobs || exit 1
cmp docs/Ai/results/classic_recall_siege.csv "$root/relief.csv"
opening_jobs "$root/ships.csv" shipreach shipjob || exit 1
cmp docs/Ai/results/classic_ship_openings.csv "$root/ships.csv"
opening_jobs "$root/late.csv" latefour || exit 1
cmp docs/Ai/results/classic_guard_openings.csv "$root/late.csv"
```

The [four forest checks](CLASSIC_RECALLS.md#choosing-a-different-tree-during-a-raid)
reuse two saves each from the original and additional positions.
Read the job probes from the observer for each and count all
accepted wood orders while a warning was active. The most common
target is identified by object ID.

```bash
recall_trials "$recipes/trees.txt" "$danger/trees" || exit 1
cmp docs/Ai/results/classic_recall_trees.csv "$danger/trees/positions.csv"
python3 -I - "$danger" "$recipes/trees.txt" <<'PY'
from collections import Counter
from pathlib import Path
import re, sys
root = Path(sys.argv[1])
for line in Path(sys.argv[2]).read_text().splitlines():
    src, seed, seat, at, *_ = line.split()
    group = "relief" if src == "zstorm" else "recalls"
    log = root / group / "watchzone" / f"{seed}.{seat}.{at}" / "game.log"
    jobs = [dict(re.findall(r"(\w+)=([^ ]+)", line))
            for line in log.read_text().splitlines()
            if f"p{seat} next next.print classic_lua recall.job " in line and " job=wood " in line]
    target, orders = Counter(j["target"] for j in jobs).most_common(1)[0]
    crew = {j["worker"] for j in jobs if j["target"] == target}
    print(seed, seat, len(jobs), sum(int(j["dest"]) for j in jobs), target, len(crew), orders)
PY
```

Test the [small home watch](CLASSIC_GUARD.md#four-more-maps)
on the next four seeds. These use 0.293 for every game. The Lua
checks cover group ownership, expiry and conditions that prevent
a split. Use Lua 5.4 or the same Lua runtime as the other AI tests.

```bash
lua "$recipes/guard_tests.lua" "$danger/move-policies/latefour/classic_lua/army.lua"
root="$danger/holdout"
for n in {496..499}
do
    python3 -I "$runner/local_duel.py" "$root/base/$n" --exe "$sim293" \
        --incumbent "$danger/current" --random-civ --seed "$n" --seconds 6600 || exit 1
done
first_opening=496 last_opening=499 opening_sim="$sim293" \
    opening_jobs "$root/late.csv" latefour || exit 1
cmp docs/Ai/results/classic_guard_holdout.csv "$root/late.csv"
```

## Following the retreat to its destination

Use the ten verified [siege positions](#shortages-during-a-siege-and-departures-during-an-advance).
Match [refuge probes](CLASSIC_REFUGES.md) with accepted moves and
combat deaths. The second schedule changes orders at six of the
same saves.

```bash
recall_trials "$recipes/refuges.txt" "$danger/refuges" || exit 1
python3 -I "$recipes/refuges.py" "$danger/refuges" > "$danger/refuges/orders.csv"
cmp docs/Ai/results/classic_refuge_positions.csv "$danger/refuges/positions.csv"
cmp docs/Ai/results/classic_refuge_orders.csv "$danger/refuges/orders.csv"
recall_trials "$recipes/escapes.txt" "$danger/escapes" || exit 1
cmp docs/Ai/results/classic_short_exits.csv "$danger/escapes/positions.csv"
```

```bash
args=()
while read -r src seed seat at end tag
do
    args+=(--trial "$tag" "$danger/escapes/$tag/$seed.$seat.$at")
done < "$recipes/escapes.txt"
python3 -I "$recipes/retreats.py" --exits "${args[@]}" > "$danger/escapes/workers.csv"
cmp docs/Ai/results/classic_exit_cohorts.csv "$danger/escapes/workers.csv"
```

Return to the first four [fresh starts](#starting-the-retreat-tests-from-prehistoric)
to check whether the rule changes orders.

```bash
root="$danger/openings"
opening_jobs "$root/exit.csv" shortexit || exit 1
cmp docs/Ai/results/classic_exit_openings.csv "$root/exit.csv"
```

Use the four [later starts](CLASSIC_GUARD.md#four-more-maps)
for the second check.

```bash
root="$danger/holdout"
first_opening=496 last_opening=499 opening_sim="$sim293" \
    opening_jobs "$root/exit.csv" shortexit || exit 1
cmp docs/Ai/results/classic_exit_holdout.csv "$root/exit.csv"
python3 -I "$recipes/retreats.py" --exits --bank shortexit "$root/bank-shortexit" \
    --swap shortexit "$root/swap-shortexit" --seeds {496..499} > "$root/exit-groups.csv"
cmp docs/Ai/results/classic_exit_groups.csv "$root/exit-groups.csv"
```

## Tracking the cost of losing a mine crew

Use the same [source and scoring setup](#shortages-during-a-siege-and-departures-during-an-advance)
and 0.293 for each new game. In the [first schedule](../../tools/classic_ai/pilots/recovery/reserves.txt)
only 496 uses the [home watch](CLASSIC_GUARD.md) in seat two of
the original game. Pass that same overlay as `--control` on
reload. The other seven sources use the current scripts for both
sides. Use the updated `recall_trials` above to select the right
engine, set the control and compare observer ticks.

```bash
savings_sources() {
    local src seed seat at end tags
    local -a extra
    while read -r src seed seat at end tags
    do
        extra=()
        if [[ "$src" == splitreserve ]]; then
            extra=(--candidate "$danger/move-policies/latefour/classic_lua" --candidate-seat "$seat")
        fi
        python3 -I "$runner/local_duel.py" "$danger/$src/$seed" --exe "$sim293" \
            --incumbent "$danger/current" --random-civ --seed "$seed" \
            --seconds "$end" --verify-save-at-ms "${at}000" "${extra[@]}" || return 1
    done < "$1"
}
savings_sources "$recipes/reserves.txt" || exit 1
cmp "$danger/splitreserve/496/ticks" "$danger/holdout/swap-latefour/496/ticks"
recall_trials "$recipes/reserves.txt" "$danger/reserves" || exit 1
cmp docs/Ai/results/classic_reserves.csv "$danger/reserves/positions.csv"
python3 -I "$recipes/savings.py" "$danger/reserves" > "$danger/reserves/orders.csv"
cmp docs/Ai/results/classic_savings_orders.csv "$danger/reserves/orders.csv"
```

The [single delivery check](CLASSIC_RESERVES.md) starts from
the same eight saves. Compare the full 494 replay to the longer
delay and each other replay to the unchanged game.

```bash
lua "$recipes/savings_tests.lua" "$danger/move-policies/oneload/classic_lua"
recall_trials "$recipes/oneload.txt" "$danger/delivery" || exit 1
cmp docs/Ai/results/classic_oneload.csv "$danger/delivery/positions.csv"
while read -r src seed seat at end tag
do
    key="$seed.$seat.$at"
    base="$danger/$src/$seed/resume-${at}000"
    if [[ "$seed" == 494 ]]; then base="$danger/reserves/cashminute/$key"; fi
    cmp "$base/ticks" "$danger/delivery/$tag/$key/ticks" || exit 1
done < "$recipes/oneload.txt"
```

The [additional positions](../../tools/classic_ai/pilots/recovery/nearbank.txt)
start from six new saves. The 478 source is later than its first
test. Keep the earlier results in a separate directory.

```bash
savings_sources "$recipes/nearbank.txt" || exit 1
recall_trials "$recipes/nearbank.txt" "$danger/near" || exit 1
cmp docs/Ai/results/classic_nearbank.csv "$danger/near/positions.csv"
python3 -I "$recipes/savings.py" "$danger/near" --schedule "$recipes/nearbank.txt" \
    > "$danger/near/orders.csv"
cmp docs/Ai/results/classic_near_orders.csv "$danger/near/orders.csv"
```

## Following the two longer games

Use the [original openings](#starting-the-retreat-tests-from-prehistoric),
the [later starts](CLASSIC_GUARD.md#four-more-maps) and the
[Bronze reserve tests](#tracking-the-cost-of-losing-a-mine-crew).
Rerun both sides from Prehistoric on 0.293 with at most 150
minutes on the clock. Check the original 494 unchanged opening,
the replay with the minute delay, and both 110-minute openings
on 496. The [reader](../../tools/classic_ai/pilots/recovery/longer.py)
uses one cutoff for each pair, keeps each actual ending separately
and counts withdrawals including repeats in the specified attack
windows. The columns for the opponent use the same cutoff.

```bash
root="$danger/coverlong"
for pair in '494 cashminute' '496 shortexit'
do
    read -r seed tag <<< "$pair"
    common=(--exe "$sim293" --incumbent "$danger/current" --random-civ --seconds 9000 --seed "$seed")
    python3 -I "$runner/local_duel.py" "$root/base-0/$seed" "${common[@]}" || exit 1
    python3 -I "$runner/local_duel.py" "$root/$tag-2/$seed" "${common[@]}" \
        --candidate "$danger/move-policies/$tag/classic_lua" --candidate-seat 2 || exit 1
done
python3 -I "$recipes/longer.py" "$root" "$danger/openings/base/494" "$danger/holdout" \
    "$danger/reserves/cashminute/494.2.4320" > "$root/late.csv"
cmp docs/Ai/results/classic_late_games.csv "$root/late.csv"
```

## Checking the playtest reserve trace

Freeze the [15 saves](CLASSIC_RESERVES.md#reading-a-human-playtest)
from `savings_sources` for `reserves.txt` and `nearbank.txt` and
the [High game](CLASSIC_FARM_HEIGHTS.md#repeat-the-check) in
`farmcheck`. Keep the 0.293 engine. In each seat use just the
two updated modules as an overlay. The original guard
experiment on 496 therefore keeps its modified army.

```bash
lua tools/classic_ai/reserve_tests.lua
python3 -I tools/classic_ai/retreats_tests.py
live="$danger/move-policies/livecash/classic_lua"
mkdir -p "$live"
for name in militia units
do
    git show "d34fc015af:data/ai/classic_lua/$name.lua" > "$live/$name.lua" || exit 1
done
awk '{print $1,$2,$3,$4,$5,"livecash"}' "$recipes/reserves.txt" "$recipes/nearbank.txt" > "$danger/live.txt"
echo 'farmcheck 1323416794 2 4320 5430 livecash' >> "$danger/live.txt"
recall_trials "$danger/live.txt" "$danger/trace" || exit 1
python3 -I - "$danger" > "$danger/trace/live.csv" <<'PY'
import csv
from pathlib import Path
import sys
sys.path.insert(0, "tools/classic_ai")
import extension_rows
from pilots.recovery import savings
root = Path(sys.argv[1])
total = events = 0
records = []
for line in (root / "live.txt").read_text().splitlines():
    src, seed, player, at, _, tag = line.split()
    key = f"{seed}.{player}.{at}"
    first = root / src / seed / f"resume-{at}000"
    second = root / "trace" / tag / key
    ticks = (second / "ticks").read_bytes()
    assert ticks == (first / "ticks").read_bytes()
    total += sum(s.startswith(b"CT ") for s in ticks.splitlines())
    old = list(extension_rows.events(first))
    assert old == [s for s in extension_rows.events(second) if "classic_lua reserve." not in s]
    events += len(old)
    for r in savings.observe(extension_rows.game_log.path_lines(second / "game.log"), int(player), details=True):
        records.append(dict(key=key, **r))
assert (total, events, len(records)) == (17310, 184465, 13)
writer = csv.DictWriter(sys.stdout, fieldnames=records[0], lineterminator="\n")
writer.writeheader()
writer.writerows(records)
PY
cmp docs/Ai/results/classic_reserve_trace.csv "$danger/trace/live.csv"
```

For the two extended controls, reuse `coverlong/base-0` from
[the longer games](#following-the-two-longer-games). Then run
494 to 75 minutes without the deposit and spending switches.
Compare all ticks and the recorded events apart from profiling
and the two new trace messages.

```bash
compare_reserve_log() {
    cmp "$1/ticks" "$2/ticks" || return 1
    diff -u <(grep -E '^(EE-AI|EE-GAME) ' "$1/game.log" | grep -v ' profile ') \
        <(grep -E '^(EE-AI|EE-GAME) ' "$2/game.log" | grep -vE ' profile |classic_lua reserve\.(empty|release) ')
}
for n in 494 496
do
    out="$danger/extended/$n"
    python3 -I "$runner/local_duel.py" "$out" --exe "$sim293" --incumbent "$danger/current" \
        --candidate-seat 2 --candidate "$live" --random-civ --seed "$n" --seconds 9000 || exit 1
    compare_reserve_log "$danger/coverlong/base-0/$n" "$out" || exit 1
done
(
    unset EE_AI_EXP
    root="$danger/ordinary"
    common=(--exe "$sim293" --incumbent "$danger/current" --random-civ --seed 494 --seconds 4500)
    python3 -I "$runner/local_duel.py" "$root/base" "${common[@]}" || exit 1
    python3 -I "$runner/local_duel.py" "$root/new" "${common[@]}" --candidate-seat 2 --candidate "$live" || exit 1
    compare_reserve_log "$root/base" "$root/new" || exit 1
    python3 -I "$recipes/savings.py" "$root/new/game.log" --player 2
) || exit 1
```

## Temple requests ahead of a soldier

Reuse the [reserve positions](#tracking-the-cost-of-losing-a-mine-crew)
and [High checkpoint](CLASSIC_FARM_HEIGHTS.md#repeat-the-check).
The [probe](../../tools/classic_ai/pilots/recovery/watchready.patch)
and [trial](../../tools/classic_ai/pilots/recovery/soldierfirst.patch)
differ by the decision to skip a Temple request during this pass.
All 12,994 ticks in the observer matched the loaded controls.
The 22 trials including the observer covered 25,976 ticks.
The [reader](../../tools/classic_ai/pilots/recovery/priority.py)
requires the same first opportunity in both logs, including
stock, request, producer and room. It counts subsequent training
receipts for the same player in that millisecond.

```bash
recall_trials "$recipes/priority.txt" "$danger/priority" || exit 1
cmp docs/Ai/results/classic_priority.csv "$danger/priority/positions.csv"
python3 -I "$recipes/priority.py" "$danger/priority" > "$danger/priority/orders.csv"
cmp docs/Ai/results/classic_priority_orders.csv "$danger/priority/orders.csv"
```

## Checking producer queues

Start from the [playtest reserve trace](#checking-the-playtest-reserve-trace)
including `live.txt`, its `trace` folder and the 0.293 engine.
Use the same `recall_trials` function and rebuild the
[overlay recipes](../../tools/classic_ai/pilots/recovery/overlays.txt)
if the [producer probes](CLASSIC_PRODUCTION.md#counting-the-missed-queues)
are missing. These scripts use Bash from the repository root.

```bash
lua tools/classic_ai/queue_tests.lua
lua tools/classic_ai/home_tests.lua
lua tools/classic_ai/defense_tests.lua
python3 -I "$recipes/queue_orders_tests.py"
recall_trials "$recipes/barracks.txt" "$danger/barracks" --deposits || exit 1
cmp docs/Ai/results/classic_barracks.csv "$danger/barracks/positions.csv"
python3 -I "$recipes/barracks.py" "$danger/barracks" > "$danger/barracks/orders.csv"
cmp docs/Ai/results/classic_barracks_orders.csv "$danger/barracks/orders.csv"

qfix="$danger/move-policies/queuefix/classic_lua"
mkdir -p "$qfix"
for name in units civ militia explore
do
    git show "e895f9c1fa:data/ai/classic_lua/$name.lua" > "$qfix/$name.lua" || exit 1
done
awk '$1!="splitreserve" {print $1,$2,$3,$4,$5,"queuefix"}' "$danger/live.txt" > "$danger/queuefix.txt"
recall_trials "$danger/queuefix.txt" "$danger/queues" --deposits || exit 1
cmp docs/Ai/results/classic_queuefix.csv "$danger/queues/positions.csv"
while read -r source seed player at rest
do
    key="$seed.$player.$at"
    cmp "$danger/barracks/freshbarracks/$key/ticks" "$danger/queues/queuefix/$key/ticks" || exit 1
done < "$recipes/barracks.txt"
```

The [High rematch](CLASSIC_PRODUCTION.md#two-free-barracks-two-orders-one-busy-building)
tracks the first new Spearman and Maceman in the second seat.
The extra probe reads the two queues during a short window.
Run it on a copy of each overlay. Compare the existing game
events in order after excluding these new lines.

```bash
cd "$danger/move-policies" || exit 1
cp -R livecash observeold
cp -R queuefix observenew
for tag in observeold observenew
do
    sed -i "/^function M.update(view, memory)/r $recipes/recruit.lua" "$tag/classic_lua/units.lua"
done
cd - >/dev/null || exit 1
echo 'farmcheck 1323416794 2 4320 5430 observeold observenew' > "$danger/recruits.txt"
recall_trials "$danger/recruits.txt" "$danger/recruits" || exit 1
python3 -I - "$danger" <<'PY'
from pathlib import Path
import sys
sys.path.insert(0, "tools/classic_ai")
import extension_rows as ext
root, key = Path(sys.argv[1]), "1323416794.2.4320"
for base, probe, count in [("trace/livecash", "observeold", 16456), ("queues/queuefix", "observenew", 13986)]:
    a, b = root / base / key, root / "recruits" / probe / key
    assert (a / "ticks").read_bytes() == (b / "ticks").read_bytes()
    original = list(ext.events(a))
    assert len(original) == count
    assert original == [s for s in ext.events(b) if " queue.recruits " not in s]
    seen = set()
    for line in ext.events(b):
        if " p2 next next.print classic_lua queue.recruits " not in line:
            continue
        t = int(line.split()[1])
        fields = ext.game_log.kv(line)
        for unit in filter(None, fields["units"].split("/")):
            identifier = unit.split(":")[0]
            if identifier not in seen and t >= 4629257:
                print(probe, t, fields["id"], unit)
            seen.add(identifier)
PY
```

## Starting the queue tests from Prehistoric

Use the same `runner`, `sim293`, `danger` and `qfix` as above.
The Low games use the complete set of modules at `d34fc015af`
on both sides, then apply the four replacements to one seat at
a time. The High game keeps the original playtest opponent in
seat one and replaces the whole set for seat two.

```bash
for tag in livecash queuefix
do
    rev=d34fc015af
    if [[ "$tag" == queuefix ]]; then rev=e895f9c1fa; fi
    mkdir -p "$danger/whole-$tag"
    git archive "$rev" data/ai/classic_lua | tar -x -C "$danger/whole-$tag" --strip-components=3
    python3 -I "$runner/local_duel.py" "$danger/highqueue/$tag/1323416794" \
        --exe "$sim293" --incumbent "$danger/old" --candidate "$danger/whole-$tag" \
        --candidate-seat 2 --resources high --opponent-civ "Byzantine Rome" \
        --local-player-limits --seed 1323416794 --seconds 5430 || exit 1
done
cmp "$danger/farmcheck/1323416794/ticks" "$danger/highqueue/livecash/1323416794/ticks"
python3 -I - "$danger" > "$danger/highqueue/positions.csv" <<'PY'
import csv
from pathlib import Path
import sys
sys.path.insert(0, "tools/classic_ai")
import territory_rows as tr, local_bank as lb
root = Path(sys.argv[1])
seed = 1323416794
a, b = [root / "highqueue" / tag / str(seed) for tag in ("livecash", "queuefix")]
for full, path in [(a, "trace/livecash"), (b, "queues/queuefix")]:
    assert lb.duel.copper.compare(full, root / path / "1323416794.2.4320") == 1298
pair = lb.paired_folders(a, b, seed, lb.exchange.prices(), candidate_seat=2)
rows = [tr.describe(row, folder / "game.log", 2, label, withdrawals=True, metal=True, supply=True,
                    fishing=True, deposits=True)
        for label, row, folder in zip(("control", "queuefix"), pair, (a, b), strict=True)]
writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
writer.writeheader()
writer.writerows(rows)
PY
cmp docs/Ai/results/classic_queue_high.csv "$danger/highqueue/positions.csv"
queue_bank() {
    local dest=$1 end=$2 seed
    local -a args
    shift 2
    for seed in "$@"
    do
        args=(--exe "$sim293" --incumbent "$danger/whole-livecash" --seed "$seed" --seconds "$end" --random-civ)
        python3 -I "$runner/local_duel.py" "$dest/bank/$seed/control" "${args[@]}" || return 1
        args+=(--candidate "$qfix")
        python3 -I "$runner/local_duel.py" "$dest/bank/$seed/candidate" "${args[@]}" --candidate-seat 1 || return 1
        python3 -I "$runner/local_duel.py" "$dest/swap/$seed" "${args[@]}" --candidate-seat 2 || return 1
    done
    python3 -I tools/classic_ai/territory_rows.py --withdrawals --metal --supply --fishing --deposits \
        --bank queuefix "$dest/bank" --swap queuefix "$dest/swap" --seeds "$@" > "$dest/positions.csv"
}
queue_bank "$danger/qopen" 6600 {500..503} || exit 1
cmp docs/Ai/results/classic_queue_pilot.csv "$danger/qopen/positions.csv"
python3 -I "$recipes/queue_orders.py" --bank "$danger/qopen/bank" --swap "$danger/qopen/swap" \
    --seeds {500..503} > "$danger/qopen/orders.csv"
cmp docs/Ai/results/classic_queue_pilot_orders.csv "$danger/qopen/orders.csv"
```

## Following the late win on 502

Keep the [110-minute pilot](#starting-the-queue-tests-from-prehistoric)
and extend its second seat twice. These runs start from Prehistoric.
Only the game time limit changes.

```bash
for end in 9000 10800
do
    python3 -I "$runner/local_duel.py" "$danger/long-$end/502" \
        --exe "$sim293" --incumbent "$danger/whole-livecash" --candidate "$qfix" \
        --candidate-seat 2 --seed 502 --seconds "$end" --random-civ || exit 1
done
python3 -I - "$danger" <<'PY'
from pathlib import Path
import sys
sys.path.insert(0, "tools/classic_ai")
import extension_rows as er
root = Path(sys.argv[1])
a, b, c = [root / folder / "502" for folder in ("qopen/swap", "long-9000", "long-10800")]
assert er.check_prefix(a, b)[1:] == (7737, 42661)
result, ticks, events = er.check_prefix(b, c)
assert (ticks, events) == (10544, 65772)
assert result["winners"] == [2] and result["game_ms"] == 10027841
PY
```

## Checking a stuck drop site

Use the same scripts and replay tools as in the [four-map pilot](#starting-the-queue-tests-from-prehistoric).
Create a verified save on 503 with the queue fix already active.
The four modules in `qfix` stay in every variant. The recipes
add a build observer, the possible actions and a version of
the cancellation rule with the observer removed.

```bash
lua tools/classic_ai/build_crew_tests.lua
common=(--exe "$sim293" --incumbent "$danger/whole-livecash" --candidate-seat 2)
source503="$danger/qbuild/503"
python3 -I "$runner/local_duel.py" "$source503" "${common[@]}" \
    --candidate "$qfix" --seed 503 --random-civ --seconds 6600 --verify-save-at-ms 5100000 || exit 1
cmp "$danger/qopen/swap/503/ticks" "$source503/ticks" || exit 1
crew="$danger/crew"
trials=()
for tag in watchbuild clearcrew offsite nearcrew centercrew clearstore
do
    dest="$crew/$tag/503.2.5100"
    python3 -I "$runner/local_trial.py" "$dest" --source "$source503" "${common[@]}" \
        --control "$qfix" --candidate "$danger/move-policies/$tag/classic_lua" \
        --at-ms 5100000 --until-seconds 6600 || exit 1
    if [[ "$tag" != clearstore ]]; then trials+=(--trial "$tag" "$dest"); fi
done
cmp "$source503/resume-5100000/ticks" "$crew/watchbuild/503.2.5100/ticks" || exit 1
cmp "$crew/clearcrew/503.2.5100/ticks" "$crew/clearstore/503.2.5100/ticks" || exit 1
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --metal --fishing --supply \
    "${trials[@]}" > "$crew/positions.csv"
cmp docs/Ai/results/classic_build_crew.csv "$crew/positions.csv"
```

## Validating the queue and drop site changes

Continue from the [pilot](#starting-the-queue-tests-from-prehistoric)
using the same 0.293 simulator from `473a68916c`. All 16 new
maps use Low resources. Each control is shared between the two
seats. Keep the three runs per map to compare the first
different order with the first different simulation tick.

```bash
final="$danger/qfinal"
queue_bank "$final" 9000 {504..519} || exit 1
cmp docs/Ai/results/classic_queue_final.csv "$final/positions.csv" || exit 1
python3 -I "$recipes/queue_orders.py" --bank "$final/bank" --swap "$final/swap" \
    --seeds {504..519} > "$final/orders.csv"
cmp docs/Ai/results/classic_queue_final_orders.csv "$final/orders.csv" || exit 1
python3 -I tools/classic_ai/land_forces.py "$final/positions.csv" \
    --bank "$final/bank" --swap "$final/swap" > "$final/land.csv"
cmp docs/Ai/results/classic_queue_land.csv "$final/land.csv" || exit 1
```

For the drop site rule reuse these controls and rerun each
changed seat with the same four modules plus `build.lua`.
The [503 replay](#checking-a-stuck-drop-site) exercises the
cancellation. These longer games check for side effects elsewhere.

```bash
for seed in {504..519}
do
    for seat in 1 2
    do
        dest="$final/clearstore-$seat/$seed"
        python3 -I "$runner/local_duel.py" "$dest" --exe "$sim293" \
            --incumbent "$danger/whole-livecash" --candidate-seat "$seat" \
            --candidate "$danger/move-policies/clearstore/classic_lua" \
            --seed "$seed" --random-civ --seconds 9000 || exit 1
    done
done
```

Temporary storage filled during the first attempt at the last
six maps. We discarded the interrupted attempts, reclaimed the
compiler cache and reran affected games from Prehistoric. Only
complete games with clean logs and uninterrupted checksums
count toward the totals.

To check the cancellation independently, compare the two
updated seats on each map. The version of each seat without
the storage rule is in `bank` or `swap`. Print the two sides of
the only changed pair.

```bash
python3 -I - "$final" > "$final/blocked.csv" <<'PY'
import csv, itertools, sys
from pathlib import Path
sys.path.insert(0, "tools/classic_ai")
import extension_rows as checks, local_bank as bank, territory_rows as territory
root = Path(sys.argv[1])
rows = []
for seed in range(504, 520):
    for seat in (1, 2):
        a = root / "bank" / str(seed) / "candidate" if seat == 1 else root / "swap" / str(seed)
        b = root / f"clearstore-{seat}" / str(seed)
        if (a / "ticks").read_bytes() == (b / "ticks").read_bytes():
            assert all(x == y for x, y in itertools.zip_longest(checks.events(a), checks.events(b)))
            continue
        assert (seed, seat) == (509, 2)
        _, event = next((x, y) for x, y in zip(checks.events(a), checks.events(b)) if x != y)
        assert event.startswith("EE-AI 8256167 p2 cp building.lost unit=b_settlement id=33563675 ")
        pair = bank.paired_folders(a, b, seed, bank.exchange.prices(), candidate_seat=seat)
        for player in (1, 2):
            for label, score, game in zip(("control", "clearstore"), pair, (a, b), strict=True):
                rows.append(territory.describe(score, game / "game.log", player, label,
                            withdrawals=True, metal=True, fishing=True, supply=True, deposits=True))
writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
writer.writeheader()
writer.writerows(rows)
PY
cmp docs/Ai/results/classic_blocked_open.csv "$final/blocked.csv" || exit 1
```

## Checking the threat scan

Follow the [queue and drop site comparison](#validating-the-queue-and-drop-site-changes).
Keep the same 0.293 binary for the sources and use `simLiving`
for a release build at `09f9436039`. Use separate Cargo target
directories for different checkouts. The original short trials
used the same condition in `243997cd6b` before its unit test
moved into the testable module. No save format changes are
needed for this experiment.

The [replay tool](../../tools/classic_ai/pilots/recovery/engine_replay.py)
checks the old executable, save, settings, control, module fingerprints
and AI state before starting the changed executable. It uses the exact
scripts that made the save. For that reason keep a copy of the current
analysis tools with the frozen data next to the runner. Run these
commands from the repository root. The [High save](CLASSIC_FARM_HEIGHTS.md#repeat-the-check)
already exists under `farmcheck`.

```bash
cargo test --locked -p ee_sim --lib nearby_carcasses
cargo test --locked -p ee_sim --features test-rng --test standalone_ai installed_enemy_near

living="$danger/living"
mkdir -p "$living/tools"
cp -R "$(dirname "$(dirname "$runner")")/data" "$living/data"
cp -R tools/. "$living/tools/"
replayEngine="$living/tools/classic_ai/pilots/recovery/engine_replay.py"
source507="$danger/qbuild/507"
common=(--exe "$sim293" --incumbent "$danger/whole-livecash" --candidate-seat 2)
python3 -I "$runner/local_duel.py" "$source507" "${common[@]}" --candidate "$qfix" \
    --seed 507 --random-civ --seconds 4500 --verify-save-at-ms 2820000 || exit 1
head -n 5281 "$final/swap/507/ticks" | cmp - "$source507/ticks" || exit 1
python3 -I "$runner/local_trial.py" "$living/observer" --source "$source507" "${common[@]}" \
    --control "$qfix" --candidate "$danger/move-policies/watchbuildgold/classic_lua" \
    --at-ms 2820000 --until-seconds 4500 || exit 1
cmp "$source507/resume-2820000/ticks" "$living/observer/ticks" || exit 1
grep 'gold.site ' "$living/observer/game.log" | head -6

replay_engine() {
    python3 -I "$replayEngine" "$living/$1" --source "$2" --at-ms "$3" \
        --control-exe "$sim293" --exe "$simLiving" --candidate-seat 2 --incumbent "$4" --control "$5"
}
replay_engine 507 "$source507" 2820000 "$danger/whole-livecash" "$qfix" || exit 1
replay_engine 503 "$source503" 5100000 "$danger/whole-livecash" "$qfix" || exit 1
replay_engine 1323416794 "$danger/farmcheck/1323416794" 4320000 "$danger/old" "$danger/current" || exit 1
cat "$living/507/positions.csv" > "$living/positions.csv"
for n in 503 1323416794
do
    tail -n +2 "$living/$n/positions.csv" >> "$living/positions.csv"
done
cmp docs/Ai/results/classic_living_replays.csv "$living/positions.csv"
```

To identify the counted units independently, inspect the original
507 save with `--dump-at 2854025=...` and `--dump-at 3600000=...`.
The stored class IDs are in [dbobjects.csv](../../data/db/dbobjects.csv).
For the diagnostic build, print the ID, offset from the query,
owner, attack and search timer in `enemy_near_all` after the
influence test for player two at (39,46) and (34,50). Use the
original comparison on attack and timer before printing.
Compare IDs against the `U` rows and HP in each dump. Check
the diagnostic ticks and non-profile events against the verified
resume. These diagnostics never change the information returned
to the script.

## Starting with the corrected threat check

From Prehistoric run three pairs using the same scripts on each
side of the engine change. The High game includes a new verified
save in the changed arm. The Low games reuse the production
trial civilization setup. Use the executable built with the HP
check for `simLiving` and the original engine for `sim293`.

```bash
scoreEngine="$recipes/engine_games.py"
storage="$danger/move-policies/clearstore/classic_lua"
mkdir -p "$danger/whole-clearstore"
git archive e4f918fa0f data/ai/classic_lua | tar -x -C "$danger/whole-clearstore" --strip-components=3
run_living() {
    python3 -I "$runner/local_duel.py" "$1/$2" --seed "$2" --candidate-seat "$3" \
        --seconds "$4" --exe "$5" --incumbent "$danger/whole-livecash" --candidate "$storage" --random-civ
}
run_living "$living/open" 507 2 9000 "$simLiving" || exit 1
for arm in control open
do
    exe="$sim293"
    verify=()
    if [[ "$arm" == open ]]; then
        exe="$simLiving"
        verify+=(--verify-save-at-ms 4320000)
    fi
    run_living "$living/$arm" 503 2 6600 "$exe" || exit 1
    python3 -I "$runner/local_duel.py" "$living/$arm/1323416794" \
        --exe "$exe" --incumbent "$danger/old" --candidate "$danger/whole-clearstore" \
        --candidate-seat 2 --resources high --opponent-civ "Byzantine Rome" \
        --local-player-limits --seed 1323416794 --seconds 5430 "${verify[@]}" || exit 1
done
python3 -I "$scoreEngine" --control-exe "$sim293" --exe "$simLiving" \
    --pair "$final/clearstore-2/507" "$living/open/507" \
    --pair "$living/control/503" "$living/open/503" \
    --pair "$living/control/1323416794" "$living/open/1323416794" > "$living/open.csv"
cmp docs/Ai/results/classic_living_open.csv "$living/open.csv" || exit 1
```

The scorer checks both sets of scripts, towns, settings, map,
upgrades, executable hashes, any requested checkpoint and tick
coverage. Scores include both players through their last common
sample. Compare the full game outcomes separately.

Use one comparison per map for seeds 504–519. The choice of
which seat has the extra Lua changes alternates. Keep the same
choice on both sides of the simulator comparison. Reuse 507
from the pilot above when running everything with the final build.
We also reran it after moving the HP helper for unit testing and
checked every tick against that pilot.

```bash
pairs=()
for seed in {504..519}
do
    seat=$((1 + seed % 2))
    if [[ "$seed" != 507 ]]; then
        run_living "$living/open" "$seed" "$seat" 9000 "$simLiving" || exit 1
    fi
    pairs+=(--pair "$final/clearstore-$seat/$seed" "$living/open/$seed")
done
python3 -I "$scoreEngine" --control-exe "$sim293" --exe "$simLiving" \
    "${pairs[@]}" > "$living/final.csv"
cmp docs/Ai/results/classic_living_final.csv "$living/final.csv"
```

## Replaying Granary requests

Use the [corrected threat scan](#starting-with-the-corrected-threat-check),
the High save at minute 72 and the overlay recipes. The trial
runner must use the same version of the shared AI data as the
duel runner. Use `simLiving` for both capture and replay. Our
original 72-minute save used `243997cd6b` and the longer games
used `09f9436039`. The original game matched every tick through
the first 90:30 of the longer control. The two save messages
were the only extra non-profile AI or game events.

```bash
plots="$danger/granaries"
moves="$danger/move-policies"
lua tools/classic_ai/fields_tests.lua
lua tools/classic_ai/granary_queue_tests.lua
python3 -I "$recipes/granary_pairs_tests.py"
replay_plots() {
    local output=$1 source=$2 policy=$3 checkpoint=$4
    shift 4
    local tag run
    local trials=()
    for tag in "$@"
    do
        run="$output/$tag/1323416794.2.$((checkpoint / 1000))"
        python3 -I "$runner/local_trial.py" "$run" --exe "$simLiving" \
            --source "$source" --candidate-seat 2 --incumbent "$danger/old" \
            --control "$policy" --candidate "$moves/$tag/classic_lua" \
            --at-ms "$checkpoint" --until-seconds 5430 || return 1
        trials+=(--trial "$tag" "$run")
    done
    python3 -I tools/classic_ai/territory_rows.py --withdrawals --supply \
        --metal --fishing --deposits "${trials[@]}" > "$output/positions.csv"
}
replay_plots "$plots" "$living/open/1323416794" "$danger/whole-clearstore" \
    4320000 watchgranary nextgranary compactgranary firstgranary turngranary || exit 1
cmp docs/Ai/results/classic_granary_replays.csv "$plots/positions.csv" || exit 1
key=1323416794.2.4320
cmp "$living/open/1323416794/resume-4320000/ticks" "$plots/watchgranary/$key/ticks" || exit 1
for tag in nextgranary compactgranary firstgranary
do
    cmp "$plots/$tag/$key/ticks" "$plots/turngranary/$key/ticks" || exit 1
done
```

Count skipped searches on the last order. A true `budget` means
this call could not run. It stays true for the rest of the step.

```bash
python3 -I - "$plots/watchgranary/$key/game.log" <<'PY'
from collections import Counter, defaultdict
from pathlib import Path
import sys
calls = defaultdict(list)
for line in Path(sys.argv[1]).open():
    if " p2 next next.print classic_lua granary.search " not in line:
        continue
    at = int(line.split()[1])
    if at > 4986305:
        calls[at].append(int(line.split(" budget=")[1].split()[0]))
assert Counter(map(tuple, calls.values())) == {(1, 1, 1): 102, (0, 0, 1): 42}
PY
```

## Testing the retry over a whole match

Use `180185c136` for the retry, the same executable for both
arms, and the same Low and High opponents as the
[threat comparison](#starting-with-the-corrected-threat-check).
Capture a High save between the interrupted search and the
retry. The High trial used a 120-minute cap. The Low runs use
the existing 150-minute controls with the corrected threat scan.
Seeds 506, 514 and 515 were selected first for their long waits
in the controls and are included only once among the 16.

```bash
mkdir -p "$danger/whole-turngranary"
git archive 180185c136 data/ai/classic_lua | tar -x -C "$danger/whole-turngranary" --strip-components=3
for tag in clearstore turngranary
do
    verify=()
    if [[ "$tag" == turngranary ]]; then verify+=(--verify-save-at-ms 4988000); fi
    python3 -I "$runner/local_duel.py" "$plots/$tag/1323416794" \
        --exe "$simLiving" --incumbent "$danger/old" --candidate "$danger/whole-$tag" \
        --candidate-seat 2 --resources high --opponent-civ "Byzantine Rome" \
        --local-player-limits --seed 1323416794 --seconds 7200 "${verify[@]}" || exit 1
done
cp -R "$storage" "$plots/turn-seat"
cp "$moves/turngranary/classic_lua/build.lua" "$plots/turn-seat/"
pairs=()
for seed in {504..519}
do
    seat=$((1 + seed % 2))
    trial="$plots/final/$seed"
    python3 -I "$runner/local_duel.py" "$trial" --seed "$seed" --random-civ \
        --seconds 9000 --exe "$simLiving" --candidate-seat "$seat" \
        --incumbent "$danger/whole-livecash" --candidate "$plots/turn-seat" || exit 1
    pairs+=(--pair "$living/open/$seed" "$trial")
done
pairs+=(--pair "$plots/clearstore/1323416794" "$plots/turngranary/1323416794")
python3 -I "$recipes/granary_pairs.py" "${pairs[@]}" --positions "$plots/final.csv" --sites "$plots/sites.csv"
cmp docs/Ai/results/classic_granary_final.csv "$plots/final.csv" || exit 1
cmp docs/Ai/results/classic_granary_sites.csv "$plots/sites.csv" || exit 1
```

The [scorer](../../tools/classic_ai/pilots/recovery/granary_pairs.py)
checks the staged scripts and common cutoff for each pair.
`observed_wait_ms` stops at the cutoff when a request never left
the queue. A queue removal is distinct from a verified foundation.
Only a site with a matching command and planting gets a store ID.
Food is credited to the building where it was delivered. A blank
five-minute total means the interval or trace was incomplete.

## Extra helpers at distant buildings

Use the two High saves from the [Granary tests](#testing-the-retry-over-a-whole-match).
In the early replay compare `firsthelp` and `nearhelp` with `crewlog`
to hold the rest of the build queue fixed. In the later replay
the control already contains the Granary change.

```bash
helpers=(crewlog nearhelp firsthelp)
replay_plots "$plots/helpers" "$living/open/1323416794" "$danger/whole-clearstore" \
    4320000 "${helpers[@]}" || exit 1
cmp "$plots/helpers/crewlog/$key/ticks" "$plots/turngranary/$key/ticks" || exit 1
cmp docs/Ai/results/classic_remote_help.csv "$plots/helpers/positions.csv" || exit 1
late="$plots/turngranary/1323416794"
replay_plots "$plots/late" "$late" "$danger/whole-turngranary" \
    4988000 "${helpers[@]}" || exit 1
cmp docs/Ai/results/classic_remote_late.csv "$plots/late/positions.csv" || exit 1
long=()
for tag in "${helpers[@]}"
do
    dest="$plots/long/$tag/1323416794.2.4988"
    python3 -I "$runner/local_trial.py" "$dest" --exe "$simLiving" \
        --source "$late" --candidate-seat 2 --incumbent "$danger/old" \
        --control "$danger/whole-turngranary" --candidate "$moves/$tag/classic_lua" \
        --at-ms 4988000 --until-seconds 7200 || exit 1
    head -n 518 "$dest/ticks" | cmp - "$plots/late/$tag/1323416794.2.4988/ticks" || exit 1
    long+=(--trial "$tag" "$dest")
done
cmp "$late/resume-4988000/ticks" "$plots/long/crewlog/1323416794.2.4988/ticks" || exit 1
python3 -I tools/classic_ai/territory_rows.py --withdrawals --supply \
    --metal --fishing --deposits "${long[@]}" > "$plots/long/positions.csv"
cmp docs/Ai/results/classic_remote_full.csv "$plots/long/positions.csv" || exit 1
```

Check the workers' assignments in the 72-minute retry.

```bash
python3 -I tools/classic_ai/worker_orders.py "$plots/turngranary/$key/game.log" \
    --per-death --player 2 > "$plots/jobs.json"
python3 -I - "$plots/jobs.json" <<'PY'
import collections, json, sys
with open(sys.argv[1]) as stream:
    rows = json.load(stream)["casualties"]
jobs = collections.Counter()
for row in rows:
    if row["ms"] < 4986305 or row["d"] < 25:
        continue
    order = row["before_recall"] or row["before_contact"]
    assert row["own"] == 0 and order["action"] == "repair"
    jobs[order["ms"], order["a"]] += 1
assert sum(jobs.values()) == 9
print(sorted(jobs.items()))
PY
```

To inspect HP, add `--dump-at MS=PATH` to the simulator arguments
for the replay. Use separate files for 4900000, 4986305, 5042700,
5042792, 5150000, 5162000, 5265300, 5265434, 5335000 and 5385000.
Match the IDs from the orders to `U` rows, and read `type`, `tile`
and the hexadecimal `hp`. The instrumented replay matched every
tick. The [unit table](../../data/db/dbobjects.csv) supplies the
class names.

## Distant repairs and reserve spending

Continue [the whole-match retry test](#testing-the-retry-over-a-whole-match)
in the same Bash shell. The [repair experiments](CLASSIC_REMOTE_HELPERS.md)
use the same executable and data. First measure the 16 Low games
at their natural ends. The `--game` reader takes the candidate
seat from each game's configuration.

```bash
python3 -I tools/classic_ai/worker_orders_tests.py
python3 -I "$recipes/crew_losses_tests.py"
python3 -I "$recipes/granary_pairs_tests.py"
helpdir="$plots/distant"
mkdir -p "$helpdir"
games=()
for seed in {504..519}
do
    games+=(--game current "$plots/final/$seed")
done
python3 -I "$recipes/crew_losses.py" "${games[@]}" > "$helpdir/losses.csv"
cmp docs/Ai/results/classic_crew_losses.csv "$helpdir/losses.csv" || exit 1
```

The [High rematch](CLASSIC_REMOTE_HELPERS.md#starting-from-prehistoric)
changes only `civ.lua`. Verify the short form of `firsthelp`
from the late save separately.

```bash
late="$plots/turngranary/1323416794"
localrun="$helpdir/late-local"
python3 -I "$runner/local_trial.py" "$localrun" --exe "$simLiving" \
    --source "$late" --candidate-seat 2 --incumbent "$danger/old" \
    --control "$danger/whole-turngranary" --candidate "$moves/localhelp/classic_lua" \
    --at-ms 4988000 --until-seconds 7200 || exit 1
cmp "$localrun/ticks" "$plots/long/firsthelp/1323416794.2.4988/ticks" || exit 1
cp -R "$danger/whole-turngranary" "$helpdir/local-seat"
cp "$moves/localhelp/classic_lua/civ.lua" "$helpdir/local-seat/"
early="$helpdir/localhelp/1323416794"
python3 -I "$runner/local_duel.py" "$early" --exe "$simLiving" \
    --incumbent "$danger/old" --candidate "$helpdir/local-seat" \
    --candidate-seat 2 --resources high --opponent-civ "Byzantine Rome" \
    --local-player-limits --seed 1323416794 --seconds 7200 --verify-save-at-ms 4320000 || exit 1
python3 -I "$recipes/granary_pairs.py" --label localhelp --module civ.lua \
    --pair "$late" "$early" --positions "$helpdir/high.csv" --sites "$helpdir/sites.csv"
cmp docs/Ai/results/classic_crew_high.csv "$helpdir/high.csv" || exit 1
cmp docs/Ai/results/classic_crew_high_sites.csv "$helpdir/sites.csv" || exit 1
python3 -I "$recipes/crew_losses.py" --game control "$late" --game localhelp "$early"
rg '^EE-AI 4740065 p2 .*reserve[.]|^EE-AI 4740065 p2 next next.cmd train .*result=ok' "$early/game.log"
```

Run the three changes to the training queues from that
72-minute save. Both durations use the same checkpoint.
`territory_rows.py` puts the tested seat first in the results,
even when the AI being evaluated is player two.

```bash
score_jobs() {
    local table=$1
    shift
    python3 -I tools/classic_ai/territory_rows.py --withdrawals --supply \
        --metal --fishing --deposits "$@" > "$helpdir/$table.csv" || return 1
    cmp "docs/Ai/results/classic_crew_$table.csv" "$helpdir/$table.csv"
}
for seconds in 5430 7200
do
    positions=()
    table=reserve
    if [[ $seconds == 7200 ]]; then table=reserve_full; fi
    for tag in freehead nexthead closehead
    do
        run="$helpdir/queue-$seconds/$tag"
        python3 -I "$runner/local_trial.py" "$run" --exe "$simLiving" \
            --source "$early" --candidate-seat 2 --incumbent "$danger/old" \
            --control "$helpdir/local-seat" --candidate "$moves/$tag/classic_lua" \
            --at-ms 4320000 --until-seconds "$seconds" || exit 1
        if [[ $seconds == 7200 ]]; then
            short="$helpdir/queue-5430/$tag/ticks"
            head -n "$(wc -l < "$short")" "$run/ticks" | cmp - "$short" || exit 1
        fi
        positions+=(--trial "$tag" "$run")
    done
    score_jobs "$table" "${positions[@]}" || exit 1
done
```

### Four positions with distant worker deaths

Recreate the 110-minute saves. The comparison also checks
the entire original uninterrupted run for each seed. All trials
inherit the changed seat's existing modules before applying
the overlay. Only the two worst wall cases need the extra
logging run and the test for untouched distant foundations.

```bash
for seed in 505 506 511 518
do
    seat=$((1 + seed % 2))
    source_game="$helpdir/saves/$seed"
    python3 -I "$runner/local_duel.py" "$source_game" --exe "$simLiving" \
        --incumbent "$danger/whole-livecash" --candidate "$plots/turn-seat" \
        --candidate-seat "$seat" --seed "$seed" --seconds 9000 --random-civ \
        --verify-save-at-ms 6600000 || exit 1
    cmp "$source_game/ticks" "$plots/final/$seed/ticks" || exit 1
done
positions=()
for tag in wallwatch localhelp riskwall riskarea riskguard hithelp
do
    seeds=(505 506 511 518)
    if [[ $tag == wallwatch || $tag == localhelp ]]; then seeds=(506 518); fi
    for seed in "${seeds[@]}"
    do
        seat=$((1 + seed % 2))
        source_game="$helpdir/saves/$seed"
        run="$helpdir/replays/$tag/$seed"
        python3 -I "$runner/local_trial.py" "$run" --exe "$simLiving" \
            --incumbent "$danger/whole-livecash" --source "$source_game" \
            --control "$plots/turn-seat" --candidate "$moves/$tag/classic_lua" \
            --candidate-seat "$seat" --at-ms 6600000 --until-seconds 9000 || exit 1
        if [[ $tag == wallwatch ]]; then
            cmp "$run/ticks" "$source_game/resume-6600000/ticks" || exit 1
        fi
        positions+=(--trial "$tag" "$run")
    done
done
score_jobs replays "${positions[@]}" || exit 1
python3 -I "$recipes/crew_losses.py" "${positions[@]}" > "$helpdir/replays-jobs.csv"
cmp docs/Ai/results/classic_crew_replays-jobs.csv "$helpdir/replays-jobs.csv" || exit 1
```

The first row for each control in the job file is the resumed
interval only. Orders before the save are unavailable to both
arms. The check for a recently hit building matches the victim ID
in the opponent's `combat hit` records to the repair target.
The job file stops at the last shared sample. Building counts
come from `cp building.lost` and include unfinished sites.

### Two gold withdrawals on 517

These are independent reloads within the same game on 517.
Use the 150-minute run to check each shorter prefix.
The three variants inherit the active seat's full set of
simulator fixes. Only the training rule changes.

```bash
for args in '3450 4320 metal_early' '5040 6300 metal'
do
    read -r at until_s table <<< "$args"
    source_game="$helpdir/$table/517"
    python3 -I "$runner/local_duel.py" "$source_game" --exe "$simLiving" \
        --incumbent "$danger/whole-livecash" --candidate "$plots/turn-seat" \
        --candidate-seat 2 --seed 517 --seconds "$until_s" --random-civ \
        --verify-save-at-ms "${at}000" || exit 1
    head -n "$(wc -l < "$source_game/ticks")" "$plots/final/517/ticks" | \
        cmp - "$source_game/ticks" || exit 1
    positions=()
    for tag in freehead nexthead closehead
    do
        run="$helpdir/$table/$tag/517.2.$at"
        python3 -I "$runner/local_trial.py" "$run" --exe "$simLiving" \
            --source "$source_game" --candidate-seat 2 --incumbent "$danger/whole-livecash" \
            --control "$plots/turn-seat" --candidate "$moves/$tag/classic_lua" \
            --at-ms "${at}000" --until-seconds "$until_s" || exit 1
        positions+=(--trial "$tag" "$run")
    done
    score_jobs "$table" "${positions[@]}" || exit 1
done
```

Use the accepted `next.cmd train` receipts for player two at
`3609935` and `5178167` ms to count the two batches. Check
the balance after the last accepted command of each batch.
The reserve log gives the class of the first check. More
than one class can be trained in that step.

## Testing a backup Granary near home

Use the same [High and Low starts](#testing-the-retry-over-a-whole-match),
including the 72:00 `clearstore` and 83:08 `turngranary` saves.
The [results](CLASSIC_BACKUP_GRANARY.md) compare `turngranary`
with `backupgrain`. The first save has the older control.
Use the same executable, `EE_AI_EXP` and `moves` as above.

```bash
backup="$plots/backup"
lua tools/classic_ai/granary_backup_tests.lua
python3 -I "$recipes/granary_pairs_tests.py"
replay_plots "$backup/early" "$living/open/1323416794" "$danger/whole-clearstore" \
    4320000 turngranary waitgrainturn sparegrainturn stuckgrainturn closegrain insidegrain neargrain || exit 1
cmp docs/Ai/results/classic_backup_early.csv "$backup/early/positions.csv" || exit 1
key=1323416794.2.4320
cmp "$backup/early/turngranary/$key/ticks" "$backup/early/waitgrainturn/$key/ticks" || exit 1
replay_plots "$backup/check" "$living/open/1323416794" "$danger/whole-clearstore" \
    4320000 backupgrain || exit 1
cmp "$backup/check/backupgrain/$key/ticks" "$backup/early/neargrain/$key/ticks" || exit 1

high_replay() {
    local tag=$1 output=$2
    python3 -I "$runner/local_trial.py" "$output" --exe "$simLiving" \
        --source "$late" --candidate-seat 2 --incumbent "$danger/old" \
        --control "$danger/whole-turngranary" --candidate "$moves/$tag/classic_lua" \
        --at-ms 4988000 --until-seconds 7200
}
trials=()
for tag in waitgrain sparegrain closegrain insidegrain neargrain backupgrain
do
    run="$backup/late/$tag"
    high_replay "$tag" "$run" || exit 1
    if [[ $tag != backupgrain ]]; then trials+=(--trial "$tag" "$run"); fi
done
cmp "$late/resume-4988000/ticks" "$backup/late/waitgrain/ticks" || exit 1
cmp "$backup/late/neargrain/ticks" "$backup/late/backupgrain/ticks" || exit 1
python3 -I tools/classic_ai/territory_rows.py --withdrawals --supply --metal --fishing \
    --deposits "${trials[@]}" > "$backup/late.csv"
cmp docs/Ai/results/classic_backup_late.csv "$backup/late.csv" || exit 1
```

Run the two versions from Prehistoric on High. For the prototype
verify the reload at 83:08, and for the default at minute 81
between the first order and the first delivery. `LOADED` is a
separate load marker. Count only `CT` records when checking the
number of ticks.

```bash
for tag in neargrain backupgrain
do
    cp -R "$danger/whole-turngranary" "$backup/whole-$tag"
    cp "$moves/$tag/classic_lua/"*.lua "$backup/whole-$tag/"
    at=4988000
    if [[ $tag == backupgrain ]]; then at=4860000; fi
    python3 -I "$runner/local_duel.py" "$backup/$tag" --exe "$simLiving" \
        --incumbent "$danger/old" --candidate "$backup/whole-$tag" \
        --candidate-seat 2 --resources high --opponent-civ "Byzantine Rome" \
        --local-player-limits --seed 1323416794 --seconds 7200 \
        --verify-save-at-ms "$at" || exit 1
done
cmp "$backup/neargrain/ticks" "$backup/backupgrain/ticks" || exit 1
python3 -I "$recipes/granary_pairs.py" --label backupgrain --module build.lua --module econ.lua \
    --pair "$late" "$backup/backupgrain" --positions "$backup/high.csv" --sites "$backup/high-sites.csv"
python3 -I "$recipes/crew_losses.py" --game control "$late" \
    --game backupgrain "$backup/backupgrain" > "$backup/high-jobs.csv"
for table in high high-sites high-jobs
do
    cmp "docs/Ai/results/classic_backup_$table.csv" "$backup/$table.csv" || exit 1
done
```

For the Low games, inherit the same staged modules as the
previous default. Use the helper again below for the other
one-sided trials. The optional fourth argument selects a save
for later tests.

```bash
low_start() {
    local tag=$1 seed=$2 root=$3 seat=$((1 + $2 % 2))
    local options=()
    if [[ -n $4 ]]; then options+=(--verify-save-at-ms "$4"); fi
    if [[ ! -d "$root/$tag-seat" ]]; then
        mkdir -p "$root"
        cp -R "$plots/turn-seat" "$root/$tag-seat"
        cp "$moves/$tag/classic_lua/"*.lua "$root/$tag-seat/"
    fi
    python3 -I "$runner/local_duel.py" "$root/$tag/$seed" --exe "$simLiving" \
        --seed "$seed" --seconds 9000 --random-civ --candidate-seat "$seat" \
        --incumbent "$danger/whole-livecash" --candidate "$root/$tag-seat" "${options[@]}"
}
pairs=()
for seed in {504..519}
do
    low_start backupgrain "$seed" "$backup/low" "" || exit 1
    pairs+=(--pair "$plots/final/$seed" "$backup/low/backupgrain/$seed")
done
python3 -I "$recipes/granary_pairs.py" --label backupgrain --module build.lua --module econ.lua \
    --audit-skips "${pairs[@]}" --positions "$backup/low.csv" --sites "$backup/low-sites.csv"
cmp docs/Ai/results/classic_backup_low.csv "$backup/low.csv" || exit 1
cmp docs/Ai/results/classic_backup_low-sites.csv "$backup/low-sites.csv" || exit 1
```

`--audit-skips` checks games with identical ticks for the same
ordered events as usual, allowing only complete additional
Granary requests with a matching `no_home_site` skip in the
changed seat. The count is in `extra_skips_same_ticks`. The
scorer also counts `build.stalled` as a new request at the
front of the queue, matching `cancel_stalled` in the builder.

## Full games with a different repair or recruitment rule

Use `low_start` above and the [earlier 110-minute saves](#four-positions-with-distant-worker-deaths).
The tests change only the challenger. `wallcrew` and `covercrew`
each change the army and civilization managers. `nexthead` changes
only training. See the [selected maps](CLASSIC_REMOTE_HELPERS.md#fresh-games-with-fewer-distant-helpers).

```bash
lua "$recipes/wall_repair_tests.lua" "$moves/wallcrew/classic_lua"
fresh="$helpdir/full"
for tag in wallcrew covercrew nexthead
do
    modules=(--module army.lua --module civ.lua)
    case $tag in
        wallcrew) seeds=(506 518 515 517); table=wall_open ;;
        covercrew) seeds=(505 506 511 518); table=cover_open ;;
        nexthead) seeds=(517); table=nexthead_open; modules=(--module units.lua) ;;
    esac
    pairs=()
    jobs=()
    for seed in "${seeds[@]}"
    do
        at=""
        if [[ $tag == wallcrew && ( $seed == 506 || $seed == 518 ) ]]; then at=6600000; fi
        low_start "$tag" "$seed" "$fresh" "$at" || exit 1
        source_game="$plots/final/$seed"
        new_game="$fresh/$tag/$seed"
        pairs+=(--pair "$source_game" "$new_game")
        jobs+=(--game control "$source_game" --game "$tag" "$new_game")
    done
    python3 -I "$recipes/granary_pairs.py" --label "$tag" "${modules[@]}" "${pairs[@]}" \
        --positions "$fresh/$table.csv" --sites "$fresh/$table-sites.csv" || exit 1
    cmp "docs/Ai/results/classic_$table.csv" "$fresh/$table.csv" || exit 1
    if [[ $tag != nexthead ]]; then
        python3 -I "$recipes/crew_losses.py" "${jobs[@]}" > "$fresh/$table-jobs.csv"
        cmp "docs/Ai/results/classic_$table-jobs.csv" "$fresh/$table-jobs.csv" || exit 1
    fi
done
```

The 506 experiment on defenders starts with the wall rule
already in place. Keep its control separate from the regular
506 save. The observer checks immediate eligibility for a single
purchase in the branch where the entire request fits under the
population cap but fails the cost check. A busy producer or a
request larger than the remaining population space can leave
other unfilled orders outside this count.

```bash
replay_110() {
    local tag=$1 seed=$2 source=$3 policy=$4 output=$5
    python3 -I "$runner/local_trial.py" "$output" --exe "$simLiving" \
        --incumbent "$danger/whole-livecash" --source "$source" --candidate-seat "$((1 + seed % 2))" \
        --control "$policy" --candidate "$moves/$tag/classic_lua" \
        --at-ms 6600000 --until-seconds 9000
}
source_game="$fresh/wallcrew/506"
trials=()
for tag in bankwatch heldguard
do
    run="$fresh/guards/$tag/506"
    replay_110 "$tag" 506 "$source_game" "$fresh/wallcrew-seat" "$run" || exit 1
    trials+=(--trial "$tag" "$run")
done
cmp "$fresh/guards/bankwatch/506/ticks" "$source_game/resume-6600000/ticks" || exit 1
python3 -I tools/classic_ai/territory_rows.py --withdrawals --supply --metal --fishing \
    --deposits "${trials[@]}" > "$fresh/guard_506.csv"
cmp docs/Ai/results/classic_guard_506.csv "$fresh/guard_506.csv" || exit 1
```

## Timing income against the next advance

The [income study](CLASSIC_INCOME.md) uses the same controls
as the [Granary retry](CLASSIC_GRANARY_RETRY.md). The reader
scores all requests from Copper onwards in the controls,
including requests still unpaid at cutoff. In the first five
replays keep the entire existing seat except the new
`units.lua`. Use the same sources and shell variables as above.

```bash
income="$helpdir/income"
mkdir -p "$income"
python3 -I "$recipes/income_windows_tests.py" || exit 1
python3 -I "$recipes/budget_orders_tests.py" || exit 1
games=()
for seed in {504..519}; do games+=("$plots/final/$seed"); done
python3 -I "$recipes/income_windows.py" "${games[@]}" "$late" > "$income/forecasts.csv" || exit 1
cmp docs/Ai/results/classic_income_forecasts.csv "$income/forecasts.csv" || exit 1

score_income() {
    local table=$1
    shift
    python3 -I tools/classic_ai/territory_rows.py --withdrawals --supply --metal --fishing \
        --deposits "$@" > "$income/$table.csv" || return 1
    cmp "docs/Ai/results/classic_income_$table.csv" "$income/$table.csv"
}

for args in '3450 4320 metal_early early' '5040 6300 metal late'
do
    read -r at until_s source_dir table <<< "$args"
    source_game="$helpdir/$source_dir/517"
    trials=()
    tags=(byminute onefromrate quietmetal minuterest sync syncmean keepmetal syncmetal syncanchor pace paceguard)
    for tag in "${tags[@]}"
    do
        run="$income/$table/$tag/517.2.$at"
        python3 -I "$runner/local_trial.py" "$run" --exe "$simLiving" \
            --source "$source_game" --candidate-seat 2 --incumbent "$danger/whole-livecash" \
            --control "$plots/turn-seat" --candidate "$moves/$tag/classic_lua" \
            --at-ms "${at}000" --until-seconds "$until_s" || exit 1
        trials+=(--trial "$tag" "$run")
    done
    score_income "$table" "${trials[@]}" || exit 1
done

trials=()
for seed in 506 511
do
    for tag in bankwatch byminute onefromrate duedate sync syncmean syncanchor pace
    do
        run="$income/guards/$tag/$seed"
        replay_110 "$tag" "$seed" "$helpdir/saves/$seed" "$plots/turn-seat" "$run" || exit 1
        trials+=(--trial "$tag" "$run")
    done
    cmp "$income/guards/bankwatch/$seed/ticks" "$helpdir/saves/$seed/resume-6600000/ticks" || exit 1
done
score_income guards "${trials[@]}" || exit 1

trials=()
for tag in byminute onefromrate sync syncmean syncanchor pace
do
    run="$income/high/$tag"
    high_replay "$tag" "$run" || exit 1
    trials+=(--trial "$tag" "$run")
done
score_income high "${trials[@]}" || exit 1
```

Replay from Prehistoric on the two maps chosen for heavy
worker losses. Check the seat, opponent, changed module and
first tick where the simulations differ. To audit a forecast,
look for the next command in the same step, with the same
unit class, and read the balances before and after it.

```bash
for tag in onefromrate syncmean
do
    table=open
    if [[ $tag == syncmean ]]; then table=mean_open; fi
    pairs=()
    for seed in 506 517
    do
        low_start "$tag" "$seed" "$income" "" || exit 1
        pairs+=(--pair "$plots/final/$seed" "$income/$tag/$seed")
    done
    python3 -I "$recipes/granary_pairs.py" --label "$tag" --module units.lua "${pairs[@]}" \
        --positions "$income/$table.csv" --sites "$income/$table-sites.csv" || exit 1
    cmp "docs/Ai/results/classic_income_$table.csv" "$income/$table.csv" || exit 1
done
python3 -I "$recipes/budget_orders.py" "$income/onefromrate/506" "$income/onefromrate/517" \
    > "$income/fixed_orders.csv" || exit 1
cmp docs/Ai/results/classic_income_fixed_orders.csv "$income/fixed_orders.csv" || exit 1
```

### Spending during training

Use the [backup Granary](#testing-a-backup-granary-near-home) as the baseline
for the following games. Keep both players' scripts fixed
except for `units.lua` on the challenger. The helpers check
the new seat against the corresponding Low or High baseline.

```bash
for tag in syncpay standrate firstdate grossrate
do
    lua "$recipes/income_tests.lua" "$moves/$tag" || exit 1
done

income_high() {
    local tag=$1 table=$2 at=$3
    local options=()
    if [[ -n $at ]]; then options+=(--verify-save-at-ms "$at"); fi
    cp -R "$backup/whole-backupgrain" "$income/whole-$tag" || return 1
    cp "$moves/$tag/classic_lua/units.lua" "$income/whole-$tag/" || return 1
    python3 -I "$runner/local_duel.py" "$income/rematch/$tag" --exe "$simLiving" \
        --incumbent "$danger/old" --candidate "$income/whole-$tag" \
        --candidate-seat 2 --resources high --opponent-civ "Byzantine Rome" \
        --local-player-limits --seed 1323416794 --seconds 7200 "${options[@]}" || return 1
    python3 -I "$recipes/granary_pairs.py" --label "$tag" --module units.lua \
        --pair "$backup/backupgrain" "$income/rematch/$tag" \
        --positions "$income/$table.csv" --sites "$income/$table-sites.csv" || return 1
    cmp "docs/Ai/results/classic_income_$table.csv" "$income/$table.csv"
}

income_low() {
    local tag=$1 table=$2 seed
    shift 2
    local pairs=() runs=()
    cp -R "$backup/low/backupgrain-seat" "$income/$tag-seat" || return 1
    cp "$moves/$tag/classic_lua/units.lua" "$income/$tag-seat/" || return 1
    for seed in "$@"
    do
        low_start "$tag" "$seed" "$income" "" || return 1
        runs+=("$income/$tag/$seed")
        pairs+=(--pair "$backup/low/backupgrain/$seed" "$income/$tag/$seed")
    done
    python3 -I "$recipes/granary_pairs.py" --label "$tag" --module units.lua "${pairs[@]}" \
        --positions "$income/$table.csv" --sites "$income/$table-sites.csv" || return 1
    cmp "docs/Ai/results/classic_income_$table.csv" "$income/$table.csv" || return 1
    python3 -I "$recipes/budget_orders.py" "${runs[@]}" > "$income/${table}_orders.csv" || return 1
    cmp "docs/Ai/results/classic_income_${table}_orders.csv" "$income/${table}_orders.csv"
}

income_high syncpay game3 3960000 || exit 1
python3 -I "$recipes/budget_orders.py" "$income/syncmean/506" "$income/syncmean/517" \
    "$income/rematch/syncpay" > "$income/mean_orders.csv" || exit 1
cmp docs/Ai/results/classic_income_mean_orders.csv "$income/mean_orders.csv" || exit 1
```

### Testing the deadline and the standing force

Use the exact same starts as the rolling forecast above.
These are new output directories. For the complete Low batch,
`income_low` reads candidate receipts through the end of each
simulation. Position totals still stop at the common sample.

```bash
for args in '3450 4320 metal_early early' '5040 6300 metal late'
do
    read -r at until_s source_dir table <<< "$args"
    trials=()
    for tag in firstdate grossrate standrate syncmean
    do
        run="$income/limits_$table/$tag/517.2.$at"
        python3 -I "$runner/local_trial.py" "$run" --exe "$simLiving" \
            --source "$helpdir/$source_dir/517" --candidate-seat 2 \
            --incumbent "$danger/whole-livecash" --control "$plots/turn-seat" \
            --candidate "$moves/$tag/classic_lua" --at-ms "${at}000" --until-seconds "$until_s" || exit 1
        trials+=(--trial "$tag" "$run")
    done
    score_income "limits_$table" "${trials[@]}" || exit 1
done
trials=()
for seed in 506 511
do
    for tag in firstdate grossrate standrate syncmean
    do
        run="$income/limits_guards/$tag/$seed"
        replay_110 "$tag" "$seed" "$helpdir/saves/$seed" "$plots/turn-seat" "$run" || exit 1
        trials+=(--trial "$tag" "$run")
    done
done
score_income limits_guards "${trials[@]}" || exit 1
trials=()
for tag in firstdate grossrate standrate syncmean
do
    run="$income/limits_high/$tag"
    high_replay "$tag" "$run" || exit 1
    trials+=(--trial "$tag" "$run")
done
score_income limits_high "${trials[@]}" || exit 1

for row in 'standrate stand' 'firstdate date' 'grossrate gross' 'afterbronze after'
do
    read -r tag table <<< "$row"
    income_high "$tag" "$table" "" || exit 1
    python3 -I "$recipes/budget_orders.py" "$income/rematch/$tag" > "$income/${table}_orders.csv" || exit 1
    cmp "docs/Ai/results/classic_income_${table}_orders.csv" "$income/${table}_orders.csv" || exit 1
done
for tag in firstdate standrate grossrate
do
    income_low "$tag" "${tag}_low" 506 511 517 || exit 1
done
income_low syncpay final {504..519} || exit 1
python3 -I "$recipes/defense_window_tests.py" || exit 1
python3 -I "$recipes/defense_window.py" --game control "$backup/backupgrain" \
    --game syncpay "$income/rematch/syncpay" --game standrate "$income/rematch/standrate" \
    --game firstdate "$income/rematch/firstdate" > "$income/mid.csv" || exit 1
python3 -I "$recipes/defense_window.py" --since-ms 8400000 --game control "$backup/low/backupgrain/511" \
    --game syncpay "$income/syncpay/511" > "$income/last511.csv" || exit 1
for table in mid last511
do
    cmp "docs/Ai/results/classic_income_$table.csv" "$income/$table.csv" || exit 1
done
```

## Comparing the shipped scripts with game three

For the [results since the playtest](CLASSIC_SINCE_GAME3.md)
use the old High [AI rematch](CLASSIC_GAME_3.md) in
`$work/play3/duel`. Keep its earlier simulator for that one
game. The remaining games use the same `simLiving` and the
same [backup Granary runs](#testing-a-backup-granary-near-home)
as before. Keep `EE_AI_EXP=deposits,spending` throughout.

```bash
since="$backup/since"
mkdir -p "$since/old"
git archive 6f249e5364 data/ai/classic_lua | tar -x -C "$since/old" --strip-components=3
python3 -I "$runner/local_duel.py" "$since/mirror" --exe "$simLiving" \
    --incumbent "$since/old" --seed 1323416794 --seconds 7200 \
    --resources high --opponent-civ "Byzantine Rome" --local-player-limits || exit 1
python3 -I "$recipes/economy_windows_tests.py" || exit 1
histories=(--game mirror "$since/mirror/game.log" --game default "$backup/backupgrain/game.log")
python3 -I "$recipes/economy_windows.py" --seat 2 \
    --game previous "$work/play3/duel/game.log" "${histories[@]}" \
    --window 0 4320 --window 0 4800 --window 0 5460 --window 4320 5460 --window 4800 5460 \
    > "$since/windows.csv" || exit 1
python3 -I "$recipes/economy_windows.py" --seat 2 "${histories[@]}" \
    --window 0 7200 --window 5460 7200 > "$since/finish.csv" || exit 1

since_score() {
    local table=$1 module
    shift
    local modules=()
    for module in build civ econ explore main militia resource units
    do
        modules+=(--module "$module.lua")
    done
    python3 -I "$recipes/granary_pairs.py" --label backupgrain --balances "${modules[@]}" \
        "$@" --positions "$since/$table.csv" --sites "$since/$table-sites.csv"
}
since_score high --pair "$since/mirror" "$backup/backupgrain" || exit 1
pairs=()
for seed in {504..519}
do
    seat=$((1 + seed % 2))
    python3 -I "$runner/local_duel.py" "$since/low/$seed" --exe "$simLiving" \
        --seed "$seed" --seconds 9000 --random-civ --candidate-seat "$seat" \
        --incumbent "$danger/whole-livecash" --candidate "$since/old" || exit 1
    pairs+=(--pair "$since/low/$seed" "$backup/low/backupgrain/$seed")
done
since_score low "${pairs[@]}" || exit 1
for table in high high-sites low low-sites windows finish
do
    cmp "docs/Ai/results/classic_since3_$table.csv" "$since/$table.csv" || exit 1
done
```

## Auditing worker orders and blocked fields

The [original orders](CLASSIC_WORKFORCE.md) use complete Low
games and one interval of High. The blocked-field trial starts
at the verified minute-81 checkpoint.

```bash
labor="$backup/workforce"
mkdir -p "$labor"
python3 -I "$recipes/labor_tests.py" || exit 1
games=()
for seed in {504..519}
do
    games+=(--game backupgrain "$backup/low/backupgrain/$seed")
done
python3 -I "$recipes/labor.py" "${games[@]}" > "$labor/old.csv" || exit 1
python3 -I "$recipes/labor.py" --game backupgrain "$backup/backupgrain" \
    --since-ms 4860000 --until-ms 6540000 > "$labor/cost.csv" || exit 1
for table in old cost
do
    cmp "docs/Ai/results/classic_workforce_$table.csv" "$labor/$table.csv" || exit 1
done

labor_high() {
    local tag=$1
    python3 -I "$runner/local_trial.py" "$labor/high/$tag" --exe "$simLiving" \
        --source "$backup/backupgrain" --candidate-seat 2 --incumbent "$danger/old" \
        --control "$backup/whole-backupgrain" --candidate "$moves/$tag/classic_lua" \
        --at-ms 4860000 --until-seconds 7200
}
labor_high clearplots || exit 1
cmp "$labor/high/clearplots/ticks" "$backup/backupgrain/resume-4860000/ticks" || exit 1
score_income clear_saved --trial clearplots "$labor/high/clearplots" || exit 1
```

## A late retreat on 511

Capture `syncpay` again from the beginning to create a verified
save just before the attacks. The [turn counts](CLASSIC_INCOME.md#does-holding-a-retreat-order-solve-the-loss-on-511)
use the last ten minutes, while the economic report begins at
the first shared sample after the save.

```bash
flight="$income/flight"
mkdir -p "$flight"
cp -R "$income/syncpay-seat" "$flight/syncpay-seat"
low_start syncpay 511 "$flight" 8290000 || exit 1
source_game="$flight/syncpay/511"
cmp "$income/syncpay/511/ticks" "$source_game/ticks" || exit 1
trials=()
for tag in routelog rushout keepheading holdclear
do
    run="$flight/$tag/511.2.8290"
    python3 -I "$runner/local_trial.py" "$run" --exe "$simLiving" \
        --source "$source_game" --candidate-seat 2 --incumbent "$danger/whole-livecash" \
        --control "$income/syncpay-seat" --candidate "$moves/$tag/classic_lua" \
        --at-ms 8290000 --until-seconds 9000 || exit 1
    trials+=(--trial "$tag" "$run")
done
cmp "$source_game/resume-8290000/ticks" "$flight/routelog/511.2.8290/ticks" || exit 1
score_income flight "${trials[@]}" || exit 1
python3 -I "$recipes/defense_window.py" --since-ms 8400000 "${trials[@]}" > "$income/flight_deaths.csv" || exit 1
cmp docs/Ai/results/classic_income_flight_deaths.csv "$income/flight_deaths.csv" || exit 1
```

## Measuring job-based hiring

Use the same Low and High controls as in [the order audit](#auditing-worker-orders-and-blocked-fields).
Each pilot changes just the candidate seat. For job counts
use the modules in the named recipe. On the Low checkpoint
tests, use the earlier builder controls. The full runs always
start from the backup Granary scripts.

```bash
python3 -I "$recipes/workload_tests.py" || exit 1
games=()
for seed in {504..519}
do
    games+=(--game low "$backup/low/backupgrain/$seed")
done
python3 -I "$recipes/workload.py" "${games[@]}" --game high "$backup/backupgrain" > "$labor/load.csv" || exit 1
cmp docs/Ai/results/classic_workforce_load.csv "$labor/load.csv" || exit 1
python3 -I "$recipes/labor.py" --game backupgrain "$backup/backupgrain" > "$labor/original_high_labor.csv" || exit 1
cmp docs/Ai/results/classic_workforce_original_high_labor.csv "$labor/original_high_labor.csv" || exit 1

workforce_trials() {
    local table=$1
    shift
    python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --metal --fishing --supply \
        "$@" > "$labor/$table.csv" || return 1
    python3 -I "$recipes/labor.py" "$@" > "$labor/${table}_labor.csv" || return 1
    cmp "docs/Ai/results/classic_workforce_$table.csv" "$labor/$table.csv" || return 1
    cmp "docs/Ai/results/classic_workforce_${table}_labor.csv" "$labor/${table}_labor.csv"
}
trials=()
for tag in woodpause mealcrew bankcrew jobhalf jobcrew jobtrim jobtrim24 jobsteady
do
    labor_high "$tag" || exit 1
    trials+=(--trial "$tag" "$labor/high/$tag")
done
workforce_trials high "${trials[@]}" || exit 1
trials=()
for seed in 506 511
do
    for tag in jobcrew jobtrim jobtrim24 jobsteady
    do
        run="$labor/guards/$tag/$seed"
        replay_110 "$tag" "$seed" "$helpdir/saves/$seed" "$plots/turn-seat" "$run" || exit 1
        trials+=(--trial "$tag" "$run")
    done
done
workforce_trials guards "${trials[@]}" || exit 1
run="$labor/guards/jobwood/506"
replay_110 jobwood 506 "$helpdir/saves/506" "$plots/turn-seat" "$run" || exit 1
workforce_trials wood506 --trial jobwood "$run" || exit 1
```

The scorer checks the exact changed modules and pairs games
through their last common sample. The accompanying `_labor`
files count the changed seat's orders over its whole game.

```bash
workforce_full() {
    local tag=$1 series=$2 seed at run base seat_dir
    local table="${tag}_$series"
    local pairs=() games=() options=() modules=() checks=()
    if [[ $tag == jobplan || $tag == jobspend ]]; then checks+=(--check-jobs); fi
    shift 2
    if [[ $series == high ]]; then
        base="$backup/whole-backupgrain"
        seat_dir="$labor/whole-$tag"
    else
        base="$backup/low/backupgrain-seat"
        seat_dir="$labor/$tag-seat"
    fi
    cp -R "$base" "$seat_dir" || return 1
    for file in "$moves/$tag/classic_lua/"*.lua
    do
        cp "$file" "$seat_dir/" || return 1
        modules+=(--module "${file##*/}")
    done
    if [[ $series == high ]]; then
        run="$labor/rematch/$tag"
        if [[ $tag == jobtrim || $tag == jobplan ]]; then options+=(--verify-save-at-ms 4860000); fi
        python3 -I "$runner/local_duel.py" "$run" --exe "$simLiving" --seed 1323416794 --seconds 7200 \
            --incumbent "$danger/old" --candidate "$seat_dir" --candidate-seat 2 --resources high \
            --opponent-civ "Byzantine Rome" --local-player-limits "${options[@]}" || return 1
        pairs+=(--pair "$backup/backupgrain" "$run")
        games+=(--game "$tag" "$run")
    else
        for seed in "$@"
        do
            at=""
            if [[ $tag == jobtrim && $seed == 508 ]]; then at=6600000; fi
            if [[ $tag == jobplan && $seed == 511 ]]; then at=6600000; fi
            low_start "$tag" "$seed" "$labor" "$at" || return 1
            pairs+=(--pair "$backup/low/backupgrain/$seed" "$labor/$tag/$seed")
            games+=(--game "$tag" "$labor/$tag/$seed")
        done
    fi
    python3 -I "$recipes/granary_pairs.py" --balances --label "$tag" "${modules[@]}" "${pairs[@]}" \
        --positions "$labor/$table.csv" --sites "$labor/$table-sites.csv" || return 1
    python3 -I "$recipes/labor.py" "${checks[@]}" "${games[@]}" > "$labor/${table}_labor.csv" || return 1
    cmp "docs/Ai/results/classic_workforce_$table.csv" "$labor/$table.csv" || return 1
    cmp "docs/Ai/results/classic_workforce_${table}_labor.csv" "$labor/${table}_labor.csv"
}
for tag in jobtrim jobtrim24 jobwood jobfresh freshsteady
do
    workforce_full "$tag" high || exit 1
done
for tag in jobtrim jobfresh freshsteady
do
    workforce_full "$tag" low 506 508 511 517 || exit 1
done
workforce_full armyspace low 508 || exit 1
```

## Hiring against current jobs

Continue with the same `labor` directory. The first group
starts at minute 81 to separate planning food from paying for
citizens. The two comparisons of tick streams are specific to
this rematch. The next group starts in Pre. The `jobplan`
cohort includes the four Low pilot maps. Check the seat's
logs against the job formula and verify the saved games on
the High rematch and on 511.

```bash
trials=()
for tag in jobmeal jobfixed fixedmeal jobrate ratecrew
do
    labor_high "$tag" || exit 1
    trials+=(--trial "$tag" "$labor/high/$tag")
done
workforce_trials budget "${trials[@]}" || exit 1
cmp "$labor/high/jobfixed/ticks" "$labor/high/jobrate/ticks" || exit 1
cmp "$labor/high/fixedmeal/ticks" "$labor/high/ratecrew/ticks" || exit 1
for tag in jobrate jobmeal freshmeal jobspend
do
    workforce_full "$tag" high || exit 1
    workforce_full "$tag" low 506 508 511 517 || exit 1
done
workforce_full jobplan high || exit 1
workforce_full jobplan low {504..519} || exit 1
```

Use the last common sample of each pair for the order
comparison. The full `jobplan_low_labor` report also checks
the remaining decisions when one game runs longer. Run the
workload calculation separately to see how the number of
builders and cutters changed.

```bash
paired_orders() {
    local positions=$1 control=$2 changed=$3 target=$4 seed cutoff count=0
    while IFS=, read -r seed cutoff
    do
        python3 -I "$recipes/labor.py" --game control "$control/$seed" --game jobplan "$changed/$seed" \
            --until-ms "$cutoff" > "$target.$seed" || return 1
        if [[ $count == 0 ]]; then head -1 "$target.$seed" > "$target" || return 1; fi
        tail -n +2 "$target.$seed" >> "$target" || return 1
        count=$((count+1))
    done < <(awk -F, '$2=="jobplan" {print $1 "," $5}' "$positions")
    [[ $count == 16 ]]
}
paired_orders "$labor/jobplan_low.csv" "$backup/low/backupgrain" "$labor/jobplan" "$labor/paired_orders.csv" || exit 1
cmp docs/Ai/results/classic_workforce_paired_orders.csv "$labor/paired_orders.csv" || exit 1
games=()
for seed in {504..519}
do
    games+=(--game low "$labor/jobplan/$seed")
done
python3 -I "$recipes/workload.py" "${games[@]}" --game high "$labor/rematch/jobplan" > "$labor/jobplan_load.csv" || exit 1
cmp docs/Ai/results/classic_workforce_jobplan_load.csv "$labor/jobplan_load.csv" || exit 1

python3 -I "$recipes/economy_windows.py" --seat 1 \
    --game backupgrain "$backup/low/backupgrain/506/game.log" --game jobplan "$labor/jobplan/506/game.log" \
    --window 4800 6000 --window 6000 7200 --window 7200 7800 --window 7800 8400 \
    --window 8400 8700 --window 8700 9000 > "$labor/506_windows.csv" || exit 1
cmp docs/Ai/results/classic_workforce_506_windows.csv "$labor/506_windows.csv" || exit 1
```

The defense report and the counts of requests under attack
use each full game from minute 110. The final count on
506 uses only accepted single-worker orders to the tree
identified in `crew.demand` and `crew.fallback`.

```bash
games=()
for seed in 506 514 518
do
    games+=(--game backupgrain "$backup/low/backupgrain/$seed" --game jobplan "$labor/jobplan/$seed")
done
python3 -I "$recipes/defense_window.py" --since-ms 6600000 "${games[@]}" > "$labor/exposed.csv" || exit 1
python3 -I "$recipes/labor.py" --since-ms 6600000 "${games[@]}" > "$labor/exposed_labor.csv" || exit 1
for table in exposed exposed_labor
do
    cmp "docs/Ai/results/classic_workforce_$table.csv" "$labor/$table.csv" || exit 1
done
awk '$1 == "EE-AI" && $2 > 8700000 && $3 == "p1" && $5 == "next.cmd" &&
     $6 == "gather" && $7 == "n=1" && $8 == "a=317" && $12 == "result=ok" {
         orders++
         if (!seen[$11]++) workers++
     }
     END {print orders, workers; exit (orders != 201 || workers != 70)}' "$labor/jobplan/506/game.log" || exit 1
```

Five original games had worker deletions. Reuse the `armyspace`
game on 508. Compare changing the army rule alone and then
changing the hiring and food rules with the army rule fixed.

```bash
pairs=()
games=()
jobs=()
for seed in 507 508 510 516 519
do
    if [[ $seed != 508 ]]; then low_start armyspace "$seed" "$labor" "" || exit 1; fi
    pairs+=(--pair "$backup/low/backupgrain/$seed" "$labor/armyspace/$seed")
    games+=(--game armyspace "$labor/armyspace/$seed")
    jobs+=(--pair "$labor/armyspace/$seed" "$labor/jobplan/$seed")
done
python3 -I "$recipes/granary_pairs.py" --balances --label armyspace --module army.lua "${pairs[@]}" \
    --positions "$labor/armyspace_five.csv" --sites "$labor/armyspace_five-sites.csv" || exit 1
python3 -I "$recipes/labor.py" "${games[@]}" > "$labor/armyspace_five_labor.csv" || exit 1
python3 -I "$recipes/granary_pairs.py" --balances --label jobplan \
    --module resource.lua --module units.lua --module econ.lua "${jobs[@]}" \
    --positions "$labor/jobplan_five.csv" --sites "$labor/jobplan_five-sites.csv" || exit 1
for table in armyspace_five armyspace_five_labor jobplan_five
do
    cmp "docs/Ai/results/classic_workforce_$table.csv" "$labor/$table.csv" || exit 1
done
```

## Answering field weapons

Use the spending controls from [the income tests](#spending-during-training).
Only `militia.lua` changes in the tested seat. The first
High comparison starts at a verified save. The others start
in Prehistoric.

```bash
guns="$income/guns"
mkdir -p "$guns"
python3 -I "$runner/local_trial.py" "$guns/replay" --exe "$simLiving" \
    --source "$income/rematch/syncpay" --incumbent "$danger/old" --candidate-seat 2 \
    --control "$income/whole-syncpay" --candidate "$moves/fieldgun/classic_lua" \
    --at-ms 3960000 --until-seconds 7200 || exit 1
score_income field_saved --trial fieldgun "$guns/replay" || exit 1
python3 -I "$recipes/defense_window.py" --trial fieldgun "$guns/replay" \
    > "$guns/field_saved_deaths.csv" || exit 1
cmp docs/Ai/results/classic_income_field_saved_deaths.csv "$guns/field_saved_deaths.csv" || exit 1
rg ' (5815313|5824262|5854130) .*16780680| 5854130 p1 cp unit.death unit=gun_spear04_stone_thrower' "$guns/replay/game.log"

field_pairs() {
    local tag=$1
    shift
    python3 -I "$recipes/granary_pairs.py" --label "$tag" --module militia.lua "$@" \
        --positions "$guns/$tag.csv" --sites "$guns/$tag-sites.csv" || return 1
    cmp "docs/Ai/results/classic_income_$tag.csv" "$guns/$tag.csv"
}
contacts=()
for row in 'standrate fieldstand' 'firstdate fielddate'
do
    read -r gun_base tag <<< "$row"
    cp -R "$income/whole-$gun_base" "$guns/whole-$tag" || exit 1
    cp "$moves/fieldgun/classic_lua/militia.lua" "$guns/whole-$tag/" || exit 1
    python3 -I "$runner/local_duel.py" "$guns/$tag" --exe "$simLiving" \
        --incumbent "$danger/old" --candidate "$guns/whole-$tag" --seed 1323416794 --seconds 7200 \
        --candidate-seat 2 --resources high --opponent-civ "Byzantine Rome" --local-player-limits || exit 1
    field_pairs "$tag" --pair "$income/rematch/$gun_base" "$guns/$tag" || exit 1
    contacts+=(--game "$gun_base" "$income/rematch/$gun_base" --game "$tag" "$guns/$tag")
done
for tag in regularfield fieldsync
do
    if [[ $tag == regularfield ]]; then
        gun_root="$backup/low"; gun_base=backupgrain; seeds=(508 510 517); table=field_contacts
    else
        gun_root="$income"; gun_base=syncpay; seeds=(506 517 519); table=field_contacts_low
        contacts=()
    fi
    cp -R "$gun_root/$gun_base-seat" "$guns/$tag-seat" || exit 1
    cp "$moves/fieldgun/classic_lua/militia.lua" "$guns/$tag-seat/" || exit 1
    pairs=()
    for seed in "${seeds[@]}"
    do
        low_start "$tag" "$seed" "$guns" "" || exit 1
        pairs+=(--pair "$gun_root/$gun_base/$seed" "$guns/$tag/$seed")
        contacts+=(--game "$gun_base" "$gun_root/$gun_base/$seed" --game "$tag" "$guns/$tag/$seed")
    done
    field_pairs "$tag" "${pairs[@]}" || exit 1
    python3 -I "$recipes/defense_window.py" "${contacts[@]}" > "$guns/$table.csv" || exit 1
    cmp "docs/Ai/results/classic_income_$table.csv" "$guns/$table.csv" || exit 1
done
```

## Reopening jobs during a training batch

Use the `jobplan` controls from [the hiring tests](#hiring-against-current-jobs).
Both variants change only `units.lua`. They differ in whether
they can restore a request when the only remaining citizens
in the batch have already been paid for. Start from Pre to
include short alarms during the opening. The extra three games
also check a save at minute 110. Only `jobrefill` continues
to the ten remaining Low maps.

For that policy, `--audit-refills` checks games with identical
ticks for matching commands by both seats. It allows changes
in the tested seat's unpaid queue records and up to ten
citizens' food in the needs ledger. The first manager to ask
for the job count can change, so those reports are compared
separately with timestamps intact. Recheck the formula in
both cases. The [queue fixture](../../tools/classic_ai/pilots/recovery/reopen_tests.lua)
takes the pilot `units.lua` path and policy name, one of
`jobplan`, `jobreopen` and `jobrefill`.

```bash
lua tools/classic_ai/workforce_tests.lua || exit 1
for tag in jobplan jobreopen jobrefill
do
    lua "$recipes/reopen_tests.lua" "$moves/$tag/classic_lua/units.lua" "$tag" || exit 1
done
python3 -I "$recipes/granary_pairs_tests.py" || exit 1
open_jobs() {
    local tag=$1 series=$2 seed dir run at=""
    local out="$labor/${tag}_$series"
    local pairs=() games=() checks=()
    shift 2
    if [[ $tag == jobrefill ]]; then checks+=(--audit-refills); fi
    if [[ $series == high ]]; then
        dir="$labor/whole-$tag"
        cp -R "$labor/whole-jobplan" "$dir" || return 1
        cp "$moves/$tag/classic_lua/units.lua" "$dir/" || return 1
        run="$labor/rematch/$tag"
        python3 -I "$runner/local_duel.py" "$run" --exe "$simLiving" --seed 1323416794 --seconds 7200 \
            --incumbent "$danger/old" --candidate "$dir" --candidate-seat 2 --resources high \
            --opponent-civ "Byzantine Rome" --local-player-limits || return 1
        pairs+=(--pair "$labor/rematch/jobplan" "$run")
        games+=(--game "$tag" "$run")
    else
        dir="$labor/$tag-seat"
        if [[ $series == low ]]; then
            cp -R "$labor/jobplan-seat" "$dir" || return 1
            cp "$moves/$tag/classic_lua/units.lua" "$dir/" || return 1
        elif [[ $series == extra ]]; then
            at=6600000
        fi
        for seed in "$@"
        do
            low_start "$tag" "$seed" "$labor" "$at" || return 1
            pairs+=(--pair "$labor/jobplan/$seed" "$labor/$tag/$seed")
            games+=(--game "$tag" "$labor/$tag/$seed")
        done
    fi
    python3 -I "$recipes/granary_pairs.py" --balances "${checks[@]}" --label "$tag" --module units.lua "${pairs[@]}" \
        --positions "$out.csv" --sites "$out-sites.csv" || return 1
    python3 -I "$recipes/labor.py" --check-jobs "${games[@]}" > "${out}_labor.csv" || return 1
    cmp "docs/Ai/results/classic_workforce_${tag}_$series.csv" "$out.csv" || return 1
    cmp "docs/Ai/results/classic_workforce_${tag}_${series}_labor.csv" "${out}_labor.csv"
}
for tag in jobreopen jobrefill
do
    open_jobs "$tag" high || exit 1
    open_jobs "$tag" low 506 514 517 || exit 1
done
open_jobs jobreopen extra 508 511 518 || exit 1
open_jobs jobrefill extra 508 511 518 || exit 1
open_jobs jobrefill held 504 505 507 509 510 512 513 515 516 519 || exit 1
cmp "$labor/jobreopen/508/ticks" "$labor/jobrefill/508/ticks" || exit 1
cmp "$labor/jobreopen/511/ticks" "$labor/jobplan/511/ticks" || exit 1
cmp "$labor/jobrefill/511/ticks" "$labor/jobplan/511/ticks" || exit 1
cmp "$labor/jobrefill/518/ticks" "$labor/jobplan/518/ticks" || exit 1
for seed in 504 507 516
do
    cmp "$labor/jobrefill/$seed/ticks" "$labor/jobplan/$seed/ticks" || exit 1
done
```

Match the final sample in each pair for the citizen counts.
The full-game `_labor` tables above include every order
through the actual ending in the changed seat.

```bash
out="$labor/refill_orders.csv"
count=0
while IFS=, read -r seed cutoff
do
    python3 -I "$recipes/labor.py" --check-jobs --game control "$labor/jobplan/$seed" \
        --game jobrefill "$labor/jobrefill/$seed" --until-ms "$cutoff" > "$out.$seed" || exit 1
    if [[ $count == 0 ]]; then head -1 "$out.$seed" > "$out" || exit 1; fi
    tail -n +2 "$out.$seed" >> "$out" || exit 1
    count=$((count+1))
done < <(awk -F, '$2=="jobrefill" {print $1 "," $5}' "$labor"/jobrefill_{low,extra,held}.csv | sort -n)
[[ $count == 16 ]] || exit 1
cmp docs/Ai/results/classic_workforce_refill_orders.csv "$out" || exit 1
```

## Training centers and woodcutters under attack

Use the same `jobplan` games. Four new saves need an
additional run of the control. Require an exact match to the
original tick stream before using the verified continuation.
The High and 511 games already have the required saves.

```bash
cp -R "$labor/jobplan-seat" "$labor/jobcut-seat" || exit 1
for seed in 504 506 514 518
do
    low_start jobcut "$seed" "$labor" 6600000 || exit 1
    cmp "$labor/jobcut/$seed/ticks" "$labor/jobplan/$seed/ticks" || exit 1
done
d="$labor/woodchecks"
work_site() {
    local tag=$1 n=$2 src="$labor/jobcut/$2" at=6600000 seat=$((1 + $2 % 2))
    local opponent="$danger/whole-livecash" base="$labor/jobplan-seat"
    if [[ $n == 511 ]]; then src="$labor/jobplan/511"; fi
    if [[ $n == 1323416794 ]]; then
        src="$labor/rematch/jobplan"
        at=4860000
        seat=2
        opponent="$danger/old"
        base="$labor/whole-jobplan"
    fi
    python3 -I "$runner/local_trial.py" "$d/$tag/$n" --exe "$simLiving" --source "$src" \
        --incumbent "$opponent" --control "$base" --candidate-seat "$seat" --at-ms "$at" \
        --candidate "$moves/$tag/classic_lua" || return 1
    if [[ $tag == woodsurvey || $tag == exitwatch ]]; then
        cmp "$src/resume-$at/ticks" "$d/$tag/$n/ticks" || return 1
    fi
}
for seed in 504 506 511 514 518 1323416794
do
    work_site exitwatch "$seed" || exit 1
    if [[ $seed == 504 || $seed == 506 ]]; then
        work_site timbercrew "$seed" || exit 1
        work_site timberjobs "$seed" || exit 1
    fi
    if [[ $seed != 514 && $seed != 518 ]]; then
        work_site woodsurvey "$seed" || exit 1
        work_site timberpost "$seed" || exit 1
    fi
    if [[ $seed != 511 && $seed != 1323416794 ]]; then
        work_site exitpost "$seed" || exit 1
        work_site exitpair "$seed" || exit 1
    fi
done
rg 'forest.options first=317 .* k=6 ' "$d/woodsurvey/506/game.log" | tail -2
```

Measure all worker orders, including restored orders after
research, in `labor.py`. In `arrivals.py` separate those
restorations, check the building and time of every ordinary
purchase, and follow the new sightings to the last common
sample. The sighting count can differ from the order count
when a queue is already paid at the save or still running at
the end.

```bash
score_sites() {
    local table=$1 suffix
    shift
    python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --metal --fishing --supply \
        "$@" > "$labor/$table.csv" || return 1
    python3 -I "$recipes/labor.py" --check-jobs "$@" > "$labor/${table}_labor.csv" || return 1
    python3 -I "$recipes/defense_window.py" "$@" > "$labor/${table}_defense.csv" || return 1
    for suffix in "" _labor _defense
    do
        cmp "docs/Ai/results/classic_workforce_${table}$suffix.csv" "$labor/${table}$suffix.csv" || return 1
    done
}
trials=()
for seed in 504 506
do
    for tag in timbercrew timberjobs timberpost exitpost
    do
        trials+=(--trial "$tag" "$d/$tag/$seed")
    done
done
score_sites worksites "${trials[@]}" --trial timberpost "$d/timberpost/511" \
    --trial exitpost "$d/exitpost/514" --trial exitpost "$d/exitpost/518" \
    --trial timberpost "$d/timberpost/1323416794" || exit 1
pairs=(--watch "$d/exitwatch/511" --watch "$d/exitwatch/1323416794")
for seed in 504 506 514 518
do
    pairs+=(--pair "$d/exitwatch/$seed" "$d/exitpost/$seed")
done
python3 -I "$recipes/arrivals.py" "${pairs[@]}" > "$labor/arrivals.csv" || exit 1
cmp docs/Ai/results/classic_workforce_arrivals.csv "$labor/arrivals.csv" || exit 1
for seed in 504 506 518
do
    cmp "$d/exitpost/$seed/ticks" "$d/exitpair/$seed/ticks" || exit 1
done
score_sites exitpair --trial exitpair "$d/exitpair/514" || exit 1
python3 -I "$recipes/arrivals.py" --label exitpair --pair "$d/exitwatch/514" "$d/exitpair/514" \
    > "$labor/pair_arrivals.csv" || exit 1
cmp docs/Ai/results/classic_workforce_pair_arrivals.csv "$labor/pair_arrivals.csv" || exit 1
python3 -I "$recipes/arrivals_tests.py" || exit 1
```

## From creation to first delivery

Continue with `work_site`, `score_sites`, `recipes` and `d` as
[defined above](#training-centers-and-woodcutters-under-attack).
Keep the raw log and trace in the original game and replay
directories. The controller must supply the saved AI memory
records for both seats. Regenerating a save can change its file
hash even when the control's tick stream and game log match.
Use one freshly verified save per comparison.

`handwatch` logs the creation event separately from script
ownership. `roadwatch` also samples worker positions and
the training queues. Compare both observers against the
unmodified continuation before using the
[route counts](CLASSIC_FIRST_DELIVERY.md#following-the-walk).

```bash
for test in tools/classic_ai/worker_orders_tests.py "$recipes"/{arrivals,arrival_paths,economy_windows}_tests.py
do
    python3 -I "$test" || exit 1
done
unchanged() {
    local n=$1 src="$labor/jobcut/$1" at=6600000
    if [[ $n == 511 ]]; then src="$labor/jobplan/511"; fi
    if [[ $n == 1323416794 ]]; then src="$labor/rematch/jobplan"; at=4860000; fi
    cmp "$src/resume-$at/ticks" "$d/$2/$1/ticks"
}
all=() origins=() roads=()
for seed in 504 506 511 514 518 1323416794
do
    work_site handwatch "$seed" && unchanged "$seed" handwatch || exit 1
    all+=(--watch "$d/handwatch/$seed")
done
for seed in 506 514 518
do
    work_site roadwatch "$seed" && unchanged "$seed" roadwatch || exit 1
    origins+=(--watch "$d/handwatch/$seed")
    roads+=("$d/roadwatch/$seed")
done
python3 -I "$recipes/arrival_paths.py" "${all[@]}" > "$labor/control_paths.csv" || exit 1
python3 -I "$recipes/arrival_paths.py" --by at "${origins[@]}" > "$labor/origins_paths.csv" || exit 1
python3 -I "$recipes/arrival_routes.py" "${roads[@]}" > "$labor/routes.csv" || exit 1
for table in control_paths origins_paths routes
do
    cmp "$labor/$table.csv" "docs/Ai/results/classic_workforce_$table.csv" || exit 1
done
```

Each pair uses its last common sample. The same control can
appear more than once at different cutoffs. Use the seed,
seat and cutoff as the key in the three `score_sites` tables.
In the paths table the `trial` column names the changed
policy for both rows, including the control.

```bash
first_jobs() {
    local table=$1 seed tag
    local trials=() paths=()
    shift
    while (( $# )); do
        seed=$1
        tag=$2
        shift 2
        work_site "$tag" "$seed" || return 1
        trials+=(--trial "$tag" "$d/$tag/$seed")
        paths+=(--pair "$tag" "$d/handwatch/$seed" "$d/$tag/$seed")
    done
    score_sites "$table" "${trials[@]}" || return 1
    python3 -I "$recipes/arrival_paths.py" "${paths[@]}" > "$labor/${table}_paths.csv" || return 1
    cmp "docs/Ai/results/classic_workforce_${table}_paths.csv" "$labor/${table}_paths.csv"
}
cases=()
for seed in 506 514 518
do
    for tag in handlane slotclear exitloss homeward
    do
        cases+=("$seed" "$tag")
    done
done
first_jobs entry "${cases[@]}" || exit 1
unchanged 514 homeward || exit 1
first_jobs split 504 splitlog 506 splitlog 514 splitlog 518 splitlog || exit 1
```

The [woodcutting comparison](CLASSIC_FIRST_DELIVERY.md#sharing-a-stand-of-trees)
uses five-minute windows and one combined row per policy.
On 514 the final window ends at the last shared sample.
Measure activity between consecutive samples. Exclude a deposit
exactly at the left boundary to keep it in just one interval.

```bash
for seed in 504 506 514 518
do
    spans=(--window 6600 9000)
    for ((start=6600; start<9000; start+=300)); do
        spans+=(--window "$start" "$((start+300))")
    done
    if [[ $seed == 514 ]]; then
        spans=(--window 6600 7950 --window 6600 6900 --window 6900 7200 --window 7200 7500 --window 7500 7950)
    fi
    python3 -I "$recipes/economy_windows.py" --resumed --seat 1 \
        --game "control$seed" "$labor/jobcut/$seed/resume-6600000/game.log" \
        --game "splitlog$seed" "$d/splitlog/$seed/game.log" "${spans[@]}" > "$labor/forest.$seed" || exit 1
done
awk 'FNR==1 && NR!=1 {next} {print}' "$labor"/forest.{504,506,514,518} > "$labor/forest.csv"
cmp docs/Ai/results/classic_workforce_forest.csv "$labor/forest.csv" || exit 1
```

## Where the replacements train

The [home evacuation check](CLASSIC_FIRST_DELIVERY.md#hiring-during-a-home-evacuation)
uses `evaclook` and `evacchain` with the creation observer.
The equivalent modules for full games are `evacbirth` and
`shelterjobs`. Each changes only `units.lua`. Repeat the
[work-site setup](#training-centers-and-woodcutters-under-attack) through
`first_jobs` before running the commands below.

```bash
for tag in evacbirth shelterjobs hireodds corehire exitsolo
do
    lua "$recipes/training_tests.lua" "$moves/$tag/classic_lua/units.lua" "$tag" || exit 1
done
first_jobs alarm 506 evaclook 514 evaclook 518 evaclook 518 evacchain || exit 1
unchanged 506 evaclook && unchanged 514 evaclook || exit 1
cmp "$d/exitpost/518/ticks" "$d/evacchain/518/ticks" || exit 1
low_start jobcut 517 "$labor" 6600000 || exit 1
cmp "$labor/jobcut/517/ticks" "$labor/jobplan/517/ticks" || exit 1
work_site handwatch 517 && unchanged 517 handwatch || exit 1
first_jobs alarm517 517 evaclook 517 evacchain || exit 1
work_site roadwatch 517 && unchanged 517 roadwatch || exit 1
python3 -I "$recipes/arrival_routes.py" "$d/roadwatch/517" > "$labor/517_routes.csv" || exit 1
cmp docs/Ai/results/classic_workforce_517_routes.csv "$labor/517_routes.csv" || exit 1
first_jobs local_alarm 514 exitodds 517 exitodds 518 exitodds || exit 1
cmp "$d/evacchain/517/ticks" "$d/exitodds/517/ticks" || exit 1
unchanged 514 exitodds || exit 1
first_jobs core_alarm 506 exitcore 514 exitcore 517 exitcore 518 exitcore || exit 1
first_jobs solo_alarm 506 exitsolo 514 exitsolo 518 exitsolo || exit 1
```

On 517 look at the original purchase and one citizen first
seen just north of the producer. Keep the other players'
receipts out of the group lookup. The same worker ID can
mean someone else after histories diverge.

```bash
rg '^EE-AI 7186049 p2 next next.print classic_lua arrival.queue ' "$d/roadwatch/517/game.log"
rg '^EE-AI .* p2 .*\b33557010\b' "$d/roadwatch/517/game.log"
rg '^EE-AI 7216829 p2 next next.cmd garrison ' "$d/roadwatch/517/game.log"
```

## Comparing one changed module from Prehistoric

These starts use the same full-game setup as the
[job-based workforce](CLASSIC_WORKFORCE.md#sixteen-low-starts).
The standard Low opponent remains fixed at `livecash`.
Seed 1323416794 uses the High rematch setup. The four fresh
maps in the first check and the next twelve use the same
job-based control for both seats.
The tests in `granary_pairs.py` check the staged script bytes
for each seat and compare through the last common sample.

```bash
lua "$recipes/cutter_tests.lua" "$moves/splitwood/classic_lua/econ.lua" || exit 1
python3 -I "$recipes/tree_choices_tests.py" || exit 1
python3 -I "$recipes/matched_spending_tests.py" || exit 1
compare_hires() {
    local table=$1 tag=$2 module=$3 dir seed control run at
    local out="$labor/$table" pairs=() games=()
    shift 3
    for seed in "$@"
    do
        if [[ $seed == 1323416794 ]]; then
            dir="$labor/whole-$tag"
            cp -R "$labor/whole-jobplan" "$dir" || return 1
            cp "$moves/$tag/classic_lua/$module" "$dir/" || return 1
            run="$labor/rematch/$tag"
            control="$labor/rematch/jobplan"
            python3 -I "$runner/local_duel.py" "$run" --exe "$simLiving" --seed "$seed" --seconds 7200 \
                --incumbent "$danger/old" --candidate "$dir" --candidate-seat 2 --resources high \
                --opponent-civ "Byzantine Rome" --local-player-limits || return 1
        else
            dir="$labor/$tag-seat"
            if [[ ! -d $dir ]]; then
                cp -R "$labor/jobplan-seat" "$dir" || return 1
                cp "$moves/$tag/classic_lua/$module" "$dir/" || return 1
            fi
            control="$labor/jobplan/$seed"
            run="$labor/$tag/$seed"
            at=""
            if [[ $tag == evacbirth || ( $seed == 517 && $tag != corehire ) ]]; then at=6600000; fi
            if [[ $tag == shelterjobs && $seed == 518 ]]; then at=7620000; fi
            low_start "$tag" "$seed" "$labor" "$at" || return 1
        fi
        pairs+=(--pair "$control" "$run")
        games+=(--game "$tag" "$run")
    done
    score_hires
}
score_hires() {
    local suffix
    python3 -I "$recipes/granary_pairs.py" --balances --label "$tag" --module "$module" "${pairs[@]}" \
        --positions "$out.csv" --sites "$out-sites.csv" || return 1
    python3 -I "$recipes/labor.py" --check-jobs "${games[@]}" > "${out}_labor.csv" || return 1
    for suffix in "" _labor
    do
        cmp "docs/Ai/results/classic_workforce_$table$suffix.csv" "$out$suffix.csv" || return 1
    done
    if [[ $tag == splitwood ]]; then
        python3 -I "$recipes/tree_choices.py" "${pairs[@]}" > "${out}_trees.csv" || return 1
        cmp "docs/Ai/results/classic_workforce_${table}_trees.csv" "${out}_trees.csv" || return 1
        python3 -I "$recipes/matched_spending.py" --label "$tag" --module "$module" "${pairs[@]}" \
            > "${out}_paid.csv" || return 1
        cmp "docs/Ai/results/classic_workforce_${table}_paid.csv" "${out}_paid.csv" || return 1
    fi
}
compare_hires early_alarm evacbirth units.lua 511 514 517 518 || exit 1
compare_hires long_alarm shelterjobs units.lua 506 511 514 517 518 1323416794 || exit 1
compare_hires core_pre corehire units.lua 517 518 || exit 1
compare_hires forest_low splitwood econ.lua {504..519} || exit 1
compare_hires split_high splitwood econ.lua 1323416794 || exit 1
```

For seeds 520–535, leave the control's candidate
unset. Both control seats use identical scripts. Keep the
same map and civilization draw and score the seat that
changed, including seat two on the odd seeds.

```bash
current_forests() {
    local seed table=current_forest tag=splitwood module=econ.lua
    local out="$labor/current_forest" pairs=() games=() flags
    for seed in {520..535}
    do
        flags=(--exe "$simLiving" --incumbent "$labor/whole-jobplan" --seed "$seed" --seconds 9000 --random-civ)
        python3 -I "$runner/local_duel.py" "$labor/selfplan/$seed" "${flags[@]}" || return 1
        python3 -I "$runner/local_duel.py" "$labor/selfsplit/$seed" "${flags[@]}" \
            --candidate "$labor/splitwood-seat" --candidate-seat "$((1 + seed % 2))" || return 1
        pairs+=(--pair "$labor/selfplan/$seed" "$labor/selfsplit/$seed")
        games+=(--game "$tag" "$labor/selfsplit/$seed")
    done
    score_hires
}
current_forests || exit 1
```

Check the original and observed scripts against each other.
The save on 518 in the longer trial occurs during the
emergency at minute 127. Align the remainder of the minute
110 trial by simulation time. The 517 continuation of
`splitwood` tests the training rule with the new cutters.

```bash
cmp "$d/evaclook/517/ticks" "$labor/evacbirth/517/resume-6600000/ticks" || exit 1
cmp "$d/evacchain/517/ticks" "$labor/shelterjobs/517/resume-6600000/ticks" || exit 1
cmp "$d/evaclook/518/ticks" "$labor/evacbirth/518/resume-6600000/ticks" || exit 1
python3 -I - "$labor/shelterjobs/518" "$d/evacchain/518" <<'PY' || exit 1
from pathlib import Path
import sys
sys.path.insert(0, "tools/classic_ai")
import copper
assert copper.compare(*map(Path, sys.argv[1:])) == 2807
PY
```

For the first five minutes of cutting, take the last
half-minute boundary at or before the first accepted
redirection. Use that boundary on both sides. The comparison
includes all wood delivered by the seat, even when the
cutters have moved or returned to the original tree.
A game without a redirection contributes no such interval.

```bash
python3 -I - \
    "$labor/forest_low_trees.csv" "$labor/jobplan" "$labor/splitwood" \
    "$labor/split_high_trees.csv" "$labor/rematch/jobplan" "$labor/rematch/splitwood" \
    "$labor/current_forest_trees.csv" "$labor/selfplan" "$labor/selfsplit" \
    > "$labor/tree_starts.csv" <<'PY' || exit 1
from pathlib import Path
import csv, sys
sys.path.insert(0, "tools/classic_ai/pilots/recovery")
import economy_windows
writer = None
for table, root_a, root_b in zip(*[iter(sys.argv[1:])] * 3, strict=True):
    with open(table) as f:
        for row in csv.DictReader(f):
            if not row["first_redirect_ms"]:
                continue
            seed, seat = row["seed"], int(row["seat"])
            policy = row["policy"]
            root = Path(root_a if policy == "control" else root_b)
            folder = root if seed == "1323416794" else root / seed
            start = int(row["first_redirect_ms"]) // 30000 * 30
            window, = economy_windows.windows(folder / "game.log", seat, [(start, start + 300)])
            if window["end_ms"] > int(row["cutoff_ms"]):
                raise ValueError(seed)
            record = dict(seed=seed, seat=seat, policy=policy, **window)
            if writer is None:
                writer = csv.DictWriter(sys.stdout, fieldnames=record, lineterminator="\n")
                writer.writeheader()
            writer.writerow(record)
PY
cmp "$labor/tree_starts.csv" docs/Ai/results/classic_workforce_tree_starts.csv || exit 1
spans=()
for ((t=1800; t<9000; t+=900)); do spans+=(--window "$t" "$((t+900))"); done
python3 -I "$recipes/economy_windows.py" --seat 2 --game control "$labor/jobplan/517/game.log" \
    --game splitwood "$labor/splitwood/517/game.log" "${spans[@]}" > "$labor/tree_food.csv" || exit 1
cmp "$labor/tree_food.csv" docs/Ai/results/classic_workforce_tree_food.csv || exit 1
```

### Retesting the town alarm

`exitcore` includes the creation observer and `corehire`
leaves it out. First compare the combined policy with
`splitwood` from Pre. These four maps plus the continuation
of 517 had purchases close to a home evacuation. Change
only `units.lua`. The label `corehire` in the combined
comparison denotes the extra rule, with the wood change
active in both versions.

```bash
combined_alarm() {
    local table=combined_alarm tag=corehire module=units.lua seed run control
    local out="$labor/combined_alarm" pairs=() games=()
    cp -R "$labor/splitwood-seat" "$labor/coretrees-seat" || return 1
    cp "$moves/$tag/classic_lua/units.lua" "$labor/coretrees-seat/" || return 1
    for seed in 506 518
    do
        low_start coretrees "$seed" "$labor" "" || return 1
        pairs+=(--pair "$labor/splitwood/$seed" "$labor/coretrees/$seed")
        games+=(--game "$tag" "$labor/coretrees/$seed")
    done
    cp -R "$labor/whole-splitwood" "$labor/whole-coretrees" || return 1
    cp "$moves/$tag/classic_lua/units.lua" "$labor/whole-coretrees/" || return 1
    run="$labor/rematch/coretrees"
    python3 -I "$runner/local_duel.py" "$run" --exe "$simLiving" --seed 1323416794 --seconds 7200 \
        --incumbent "$danger/old" --candidate "$labor/whole-coretrees" --candidate-seat 2 --resources high \
        --opponent-civ "Byzantine Rome" --local-player-limits || return 1
    pairs+=(--pair "$labor/rematch/splitwood" "$run")
    games+=(--game "$tag" "$run")
    run="$labor/selfcore/520"
    python3 -I "$runner/local_duel.py" "$run" --exe "$simLiving" --seed 520 --seconds 9000 --random-civ \
        --incumbent "$labor/whole-jobplan" --candidate "$labor/coretrees-seat" --candidate-seat 1 || return 1
    pairs+=(--pair "$labor/selfsplit/520" "$run")
    games+=(--game "$tag" "$run")
    score_hires
}
combined_alarm || exit 1
```

Then change the starting position. Use the [restored
requests](CLASSIC_WORKFORCE.md#when-a-job-reopens) version
on 518. The position, previous purchases and battle differ
from the original 518 trial. `openexit` preserves that
training policy. Both comparisons use the control's
verified save, with no change to the other player.

```bash
check_alarm() {
    local table=$1 base=$2 seed=$3 change=$4 seat=$((1 + $3 % 2)) tag
    local root="$labor/$1" src="$labor/$2/$3"
    for tag in handwatch "$change"
    do
        python3 -I "$runner/local_trial.py" "$root/$tag" --exe "$simLiving" --source "$src" \
            --incumbent "$danger/whole-livecash" --control "$labor/$base-seat" --candidate-seat "$seat" \
            --at-ms 6600000 --candidate "$moves/$tag/classic_lua" || return 1
    done
    cmp "$root/handwatch/ticks" "$src/resume-6600000/ticks" || return 1
    score_sites "$table" --trial "$change" "$root/$change" || return 1
    python3 -I "$recipes/arrival_paths.py" --pair "$change" "$root/handwatch" "$root/$change" \
        > "$labor/${table}_paths.csv" || return 1
    cmp "docs/Ai/results/classic_workforce_${table}_paths.csv" "$labor/${table}_paths.csv"
}
check_alarm tree_alarm splitwood 517 exitcore || exit 1
check_alarm other_alarm jobreopen 518 openexit || exit 1
```

### Extra fields when the last ring is unsafe

Start with `splitwood` on 504–519. Select the three
longest runs of supply reports where wood is at least
1,000, four or more plots are unfinished, none are open
and the last demand report within 31 seconds cites the
unfinished plots. Break a run after 40 seconds without a
qualifying observation. This screen chooses the maps.
The AI uses its own live queries.

```bash
python3 -I - "$labor/splitwood" <<'PY' || exit 1
from pathlib import Path
import sys
largest = []
for seed in range(504, 520):
    spans, demand = [], None
    with (Path(sys.argv[1]) / str(seed) / "game.log").open() as log:
        for line in log:
            if f" p{1 + seed % 2} next next.print classic_lua " not in line:
                continue
            if "granary=" not in line and " supply.fields " not in line:
                continue
            ms = int(line.split()[1])
            data = dict(arg.split("=", 1) for arg in line.split() if "=" in arg)
            if "granary" in data:
                demand = ms if data["granary"] == "unfinished" else None
            elif (demand and ms - demand <= 31000 and int(data["unfinished"]) >= 4
                  and data["open"] == "0" and int(data["w"]) >= 1000):
                if not spans or ms - spans[-1][1] > 40000:
                    spans.append([ms, ms])
                spans[-1][1] = ms
    if spans:
        largest.append((max(b - a for a, b in spans), seed))
print(sorted(largest, reverse=True))
assert [seed for length, seed in sorted(largest, reverse=True)[:3]] == [512, 518, 517]
PY
lua "$recipes/spareplots_tests.lua" "$moves/spareplots/classic_lua" || exit 1
cp -R "$labor/splitwood-seat" "$labor/spareplots-seat" || exit 1
cp "$moves/spareplots/classic_lua/"*.lua "$labor/spareplots-seat/" || exit 1
pairs=() games=()
for seed in 512 517 518
do
    low_start spareplots "$seed" "$labor" "" || exit 1
    pairs+=(--pair "$labor/splitwood/$seed" "$labor/spareplots/$seed")
    games+=(--game spareplots "$labor/spareplots/$seed")
done
python3 -I "$recipes/granary_pairs.py" --balances --label spareplots --module build.lua --module econ.lua \
    "${pairs[@]}" --positions "$labor/spareplots.csv" --sites "$labor/spareplots-sites.csv" || exit 1
python3 -I "$recipes/labor.py" --check-jobs "${games[@]}" > "$labor/spareplots_labor.csv" || exit 1
for suffix in "" -sites _labor
do
    cmp "docs/Ai/results/classic_workforce_spareplots$suffix.csv" "$labor/spareplots$suffix.csv" || exit 1
done
```

Use the last sample at or before the first backup request
as the start of a fifteen-minute window. Also check the
original low-food interval on 517. This second view overlaps
the first and should be kept separate. Subtract `boat_deaths`
from `lost_citizens` to count land workers in these windows.

```bash
python3 -I - "$labor" > "$labor/spareplots_food.csv" <<'PY' || exit 1
from pathlib import Path
import csv, sys
sys.path.insert(0, "tools/classic_ai/pilots/recovery")
import economy_windows
root = Path(sys.argv[1])
writer = None
for seed in (512, 517, 518):
    seat = 1 + seed % 2
    log = root / "spareplots" / str(seed) / "game.log"
    with log.open() as f:
        orders = [int(line.split()[1]) for line in f
                  if f" p{seat} next next.print classic_lua granary.blocked " in line]
    start = orders[0] // 30000 * 30
    spans = [(start, start + 900)]
    if seed == 517:
        spans.append((4500, 5400))
    for tag in ("splitwood", "spareplots"):
        for row in economy_windows.windows(root / tag / str(seed) / "game.log", seat, spans):
            record = dict(seed=seed, seat=seat, policy=tag, request_ms=orders[0], **row)
            if writer is None:
                writer = csv.DictWriter(sys.stdout, fieldnames=record, lineterminator="\n")
                writer.writeheader()
            writer.writerow(record)
PY
cmp "$labor/spareplots_food.csv" docs/Ai/results/classic_workforce_spareplots_food.csv || exit 1
```

### Counting deaths before the first deposit over a whole game

Use full logs from Prehistoric for every panel. This includes
the initial workers and workers who only built or repaired.
Require the total of all deposits and the counts of land,
combat and off-map deaths to match the paired scores. For
`spareplots` the control already has the wood change.

```bash
python3 -I - "$labor" > "$labor/before_delivery.csv" <<'PY' || exit 1
import csv, sys
from pathlib import Path
sys.path.insert(0, "tools/classic_ai/pilots/recovery")
import arrival_paths, game_log
root = Path(sys.argv[1])
writer = None
for table, base, change in (
    ("forest_low", "jobplan", "splitwood"),
    ("split_high", "rematch/jobplan", "rematch/splitwood"),
    ("current_forest", "selfplan", "selfsplit"),
    ("spareplots", "splitwood", "spareplots"),
):
    with (root / (table + ".csv")).open() as scores:
        for row in csv.DictReader(scores):
            seat, seed = row["seat"], row["seed"]
            folder = root / (base if row["policy"] == "control" else change)
            if table != "split_high":
                folder /= seed
            counts = arrival_paths.before_delivery(game_log.path_lines(folder / "game.log"), row)
            record = dict(panel=table, seed=seed, seat=seat, policy=row["policy"],
                          until_ms=row["last_sample_ms"], **counts)
            if writer is None:
                writer = csv.DictWriter(sys.stdout, fieldnames=record, lineterminator="\n")
                writer.writeheader()
            writer.writerow(record)
PY
cmp "$labor/before_delivery.csv" docs/Ai/results/classic_workforce_before_delivery.csv || exit 1
```
