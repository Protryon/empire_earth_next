# Replaying Classic raids on metal

Run these commands in Bash at the repository root. Use the
[previous software setup](CLASSIC_TARGETED_RETREATS.md#reproducing-the-comparisons)
to define `trial`, `scripts`, `work`, `original`, `base`, `target`,
`members` and `buildings`. Only the setup block is needed. Keep
`EE_AI_EXP=deposits,spending` in the environment. Use the frozen
tools to stage games and the current checkout to read logs. The
game data and binary must match the saved game.
For disk efficiency, set `TMPDIR` before creating `trial` to a
directory on the same filesystem as `build/data-root`. This lets
the runner link assets into each temporary game.

## Pilot scripts

The [overlay list](../../tools/classic_ai/pilots/metal/overlays.txt) gives
the name, parent and patch to apply. `base` in this file means an
empty overlay, unrelated to the shell variable `base`. The
[reconstructor](../../tools/classic_ai/pilots/metal/prepare.py) adds only
the needed files, including a seat-private copy of `lib/groups.lua`
in the targeting test. The miner and raid tests were run in 15-module
games. The separate release module appears only in the final games.

```bash
metal="$work/metal"
pilots="$PWD/tools/classic_ai/pilots/metal"
mkdir -p "$metal/target"
python3 -I "$pilots/prepare.py" "$metal/variants"
cp "$original"/*.lua "$metal/target/"
cp "$target/militia.lua" "$metal/target/"
```

## Saved games

The [schedule](../../tools/classic_ai/pilots/metal/windows.txt) has one
line per position. Fields are label, seed, changed seat, save time in
seconds, absolute stop in seconds and the pilots to run. Start every
source in Prehistoric. On seeds 376 through 391 both seats start with
the targeted retreats of `6e9db75f5b`. On 347, 359 and the High
scenario the scored seat starts with `cb46d6fe47` against
`80fcb09bd5`. We used the older building trace executable on 347
and 359. Do not infer individual deaths from a group order with no
membership record.

```bash
reports=()
while read -r key seed seat start stop names
do
    src="$metal/source/$key"
    common="$metal/target"
    exe="$members"
    cap="$stop"
    settings=(--random-civ)
    initial=()
    previous=()
    case "$key" in
        347|359) exe="$buildings"; cap=9000 ;;
        bridge) settings=(--local-player-limits --resources high --opponent-civ "Byzantine Rome") ;;
    esac
    case "$key" in
        347|359|bridge)
            common="$base"
            initial=(--candidate "$original" --candidate-seat "$seat")
            previous=(--control "$original")
            ;;
    esac
    python3 -I "$scripts/local_duel.py" "$src" --exe "$exe" --incumbent "$common" \
        --seconds "$cap" --seed "$seed" "${settings[@]}" "${initial[@]}" --verify-save-at-ms "$start"000
    for name in $names
    do
        out="$metal/run/$name/$key"
        python3 -I "$scripts/local_trial.py" "$out" --source "$src" --exe "$exe" \
            --at-ms "$start"000 --until-seconds "$stop" --incumbent "$common" "${previous[@]}" \
            --candidate-seat "$seat" --candidate "$metal/variants/$name/classic_lua"
        reports+=(--trial "$name" "$out")
    done
done < "$pilots/windows.txt"
python3 -I tools/classic_ai/territory_rows.py --metal "${reports[@]}" > "$metal/trials.csv"
cmp docs/Ai/results/classic_metal_trials.csv "$metal/trials.csv"
```

Compare a row with the control at the same seed and `last_sample_ms`.
The earlier win on 347 gives two cutoffs for that map, hence 18
control rows for 17 starting positions. `end_ms` and `result` describe
the underlying runs. The CSV orients each position to the changed
seat. All 161 trials used their recorded scripts, executable and
verified save. The 27 Survey, Recon, Supply and Contacts diagnostics
matched 325,219 non-diagnostic events in their reference runs and
the same tick prefixes. Contacts used Outpost as its reference.

## How many open mines were there?

Use the 370 and `late` source captures in
[the withdrawal checks](CLASSIC_DESTINATION_TESTS.md#new-saves-under-pressure)
or repeat those two calls. The diagnostic patch changes only
`econ.lua`. Both runs use the newer executable. The reader checks
the complete tick files and all non-diagnostic events.

```bash
python3 -I "$scripts/local_trial.py" "$metal/mines/370" --exe "$members" \
    --source "$work/capture/370" --at-ms 8190000 --until-seconds 9000 \
    --incumbent "$original" --control "$target" --candidate-seat 2 \
    --candidate "$metal/variants/mines/classic_lua"
python3 -I "$scripts/local_trial.py" "$metal/mines/late" --exe "$members" \
    --source "$work/capture/late" --at-ms 7140000 --until-seconds 7830 \
    --incumbent "$base" --control "$metal/target" --candidate-seat 2 \
    --candidate "$metal/variants/mines/classic_lua"
python3 -I "$pilots/access.py" --trial 370 "$metal/mines/370" --trial late "$metal/mines/late" \
    > "$metal/access.csv"
cmp docs/Ai/results/classic_metal_access.csv "$metal/access.csv"
```

## Packaged candidate

The [Lua fixture](../../tools/classic_ai/pilots/metal/tests.lua) runs from
the repository root with Lua 5.5. It drives the real raid manager,
group transfers, tower orders, guard, and single worker assignment.
It supplies the observations and checks orders and receipts.
Use a checkout of `cad371b29f` to test the original candidate
directly, or copy its modules into an overlay as below. The frozen
pairing tool only accepts modules present in its template, so add
the inert file to both seats. The control retains the previous
`army.lua` and `econ.lua`.

```bash
normal="$metal/control"
candidate="$metal/candidate/classic_lua"
mkdir -p "$normal" "$candidate"
git archive 95d8d3d15d data/ai/classic_lua | tar -x -C "$normal" --strip-components=3
for name in army econ metal
do
    git show "cad371b29f:data/ai/classic_lua/$name.lua" > "$candidate/$name.lua"
done
cp "$candidate/metal.lua" "$normal/"
mkdir -p "$metal/template"
git archive 48145a4dbe data/ai data/db data/lang tools | tar -x -C "$metal/template"
pairtools="$metal/template/tools/classic_ai"
cp "$candidate/metal.lua" "$metal/template/data/ai/classic_lua/"
git show cad371b29f:tools/classic_ai/metal_tests.lua > "$metal/tests.lua"
lua "$metal/tests.lua" "$metal/candidate"
```

To check save continuity in active orders, start fresh with seat
two changed. Reload during the fight on 377 and during both guard
duty and a supported tower attack on 386.

```bash
mine_checkpoint() {
    local seed=$1 cap=$2
    shift 2
    python3 -I "$pairtools/local_duel.py" "$metal/checkpoints/$seed" --exe "$members" \
        --seed "$seed" --random-civ --seconds "$cap" --incumbent "$normal" \
        --candidate "$candidate" --candidate-seat 2 --verify-save-at-ms "$@"
}
mine_checkpoint 377 3510 3420000
mine_checkpoint 386 4200 3100000 4140000
```

All three reloads matched the uninterrupted run. The save made at
3,420.390 seconds on 377 matched 106 remaining ticks. On 386 the
two saves at 3,100.320 and 4,140.547 seconds matched 1,292 and
70 ticks. The latter included the order to break off the attack
when another defense came into range.

The independent comparison uses one control and changes each seat
in turn. No pilot window uses these seeds. The 150-minute cap is
in game time. The reader takes the last common sample per map
across the three full games. Use the original 500 population
setting in this frozen data, including after a change to the
default in the main tree.

```bash
for seed in {392..407}
do
    common=(--exe "$members" --incumbent "$normal" --seconds 9000 --seed "$seed" --random-civ)
    python3 -I "$pairtools/local_duel.py" "$metal/bank/$seed/control" "${common[@]}"
    python3 -I "$pairtools/local_duel.py" "$metal/bank/$seed/candidate" "${common[@]}" \
        --candidate "$candidate" --candidate-seat 1
    python3 -I "$pairtools/local_duel.py" "$metal/reverse/$seed" "${common[@]}" \
        --candidate "$candidate" --candidate-seat 2
done
python3 -I tools/classic_ai/territory_rows.py --withdrawals --metal \
    --bank seize "$metal/bank" --swap seize "$metal/reverse" --seeds {392..407} > "$metal/full.csv"
cmp docs/Ai/results/classic_metal_validation.csv "$metal/full.csv"
```

## Requiring enough raiders for a guard

Keep `normal` and `pairtools` above. Use the revised overlay in
both orientations on fresh seeds. Only the treatment seat loads
the updated module. For more throughput, distribute the seed
numbers between processes using distinct output directories
and the same executable, settings and data.

```bash
tight="$metal/tight/classic_lua"
mkdir -p "$tight"
for name in army econ metal
do
    git show "e6510ba68f:data/ai/classic_lua/$name.lua" > "$tight/$name.lua"
done
git show e6510ba68f:tools/classic_ai/metal_tests.lua > "$metal/tight/tests.lua"
lua "$metal/tight/tests.lua" "$metal/tight"
for seed in {408..423}
do
    common=(--exe "$members" --incumbent "$normal" --seconds 9000 --seed "$seed" --random-civ)
    python3 -I "$pairtools/local_duel.py" "$metal/holdout/$seed/control" "${common[@]}"
    python3 -I "$pairtools/local_duel.py" "$metal/holdout/$seed/candidate" "${common[@]}" \
        --candidate "$tight" --candidate-seat 1
    python3 -I "$pairtools/local_duel.py" "$metal/second/$seed" "${common[@]}" \
        --candidate "$tight" --candidate-seat 2
done
python3 -I tools/classic_ai/territory_rows.py --withdrawals --metal \
    --bank tight "$metal/holdout" --swap tight "$metal/second" --seeds {408..423} > "$metal/tight.csv"
cmp "$metal/tight.csv" docs/Ai/results/classic_metal_holdout.csv
```
