# Replaying the third playtest experiments

These are accelerated Classic duels started in Prehistoric. The
[91 short comparisons](classic_supply_trials.csv) start from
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
The [field schedule](../tools/classic_ai/pilots/recovery/fields.txt)
also contains short diagnostic runs that end before the scored
experiments on the same save.

Use `suite=placement` for [these 37 trials](classic_placement_trials.csv)
of the wood list and Granary locations. The [schedule](../tools/classic_ai/pilots/recovery/placement.txt)
starts with the regular `homejobs` economy in the tested seat.
The audit checked 43,496 simulation ticks from nine verified saves.

Use `suite=followup` in a new directory for the [longer
comparisons](classic_placement_followup.csv). The four saves
passed 12,718 reload checks in total. The seven trials ran for
22,765 ticks after loading. Every shorter run matched the
start of its longer counterpart, covering 4,681 control ticks
and 8,130 experimental ticks. Count each position once when
drawing conclusions about a policy.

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

The [overlay recipes](../tools/classic_ai/pilots/recovery/overlays.txt)
give the variant, its parent or `-`, and the steps in order.
`module@revision` reads the committed file. `+` applies the
named patch. All 68 reconstructions matched the original script
bytes. The tested seat inherits unchanged files from its control.
The `game` saves use the 16-module template. The added module in
the incumbent is inert, with no calls in its army or economy code.

```bash
export EE_AI_EXP=deposits,spending
suite=${suite:-windows}
replay="$work/recovery-$suite"
recipes="$PWD/tools/classic_ai/pilots/recovery"
case "$suite" in
    windows) flags=(); expected=docs/classic_supply_trials.csv ;;
    coast) flags=(--supply --fishing); expected=docs/classic_coast_trials.csv ;;
    fields) flags=(--supply --fishing); expected=docs/classic_field_trials.csv ;;
    placement) flags=(--supply --fishing); expected=docs/classic_placement_trials.csv ;;
    followup) flags=(--supply --fishing); expected=docs/classic_placement_followup.csv ;;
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

Each [initial](../tools/classic_ai/pilots/recovery/windows.txt),
[coastal](../tools/classic_ai/pilots/recovery/coast.txt),
[field](../tools/classic_ai/pilots/recovery/fields.txt),
[placement](../tools/classic_ai/pilots/recovery/placement.txt)
or [follow-up](../tools/classic_ai/pilots/recovery/followup.txt) row
specifies the name, script setup, seed, changed seat, save second,
score limit, capture limit and variants. `original` and `building`
are the earlier opponents against the opening from `cb46d6fe47`.
`early` uses the targeted evacuation in the second seat on High.
`opening` tests a first or second seat with that evacuation on Low.
`target` has it on both sides. `game` uses the later destination
check on both sides. `jobs` starts the tested seat with the
farm and mine changes against the older Classic opponent.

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
    cmp "$dir/results.csv" "docs/classic_supply_$label.csv"
}
supply_field recover validation {424..439}
supply_field severe holdout {440..455}
supply_field homecargo final {456..471}
dir="$replay/full/homecargo"
python3 -I "$recipes/assignments.py" "$dir" > "$dir/assignments.csv"
python3 -I "$recipes/assignments.py" "$dir" --decisions homecargo > "$dir/decisions.csv"
cmp docs/classic_supply_assignments.csv "$dir/assignments.csv"
cmp docs/classic_supply_decisions.csv "$dir/decisions.csv"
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
cmp docs/classic_job_rechecks.csv "$replay/recheck/jobs.csv"
```
