# Reproduce the Classic army replacement tests

See the [findings](CLASSIC_REPLACEMENT.md) and the
[positions](results/classic_army_trials.csv). The first round and the independent
validation used different controls. Keep the original, opponent and
candidate directories separate. One slot can have many changes since
the opponent was frozen.

## Software and starting positions

The first runs used the Linux release `ee-sim` built from `b3dcf8d45e`,
SHA-256 `cdd302ecafd42642b504ec3266c8d641877a6a4e64adc687efb6556fe6907278`.
The crate sources were unchanged through `779cfcfbb0`. Use the
[local duel instructions](CLASSIC_LOCAL_DUEL.md) to prepare the game
assets, simulator and local AI. The tools and shared AI, database and
language overlays are from `48145a4dbe`. On this checkout the input
fingerprint was `ai=ccac2557e6863bf3 db=fcd1663309f30654 lang=9957b2f88984beaf`.

The historical build has a race while placing upgraded towers after a
reload. Use the fix in `9f5b64d4df` for new games. Always run both sides
of a new comparison with the same executable. Keep each run in a fresh
directory and never branch from a failed verification.

In Bash from the repository root, make a frozen copy of the runners.
`trial` must be outside the checkout so each patch applies to the
extracted files.

```bash
set -euo pipefail
export EE_AI_EXP=deposits,spending
exe="$PWD/build/rust/release/ee-sim"
trial=$(mktemp -d)
mkdir "$trial"/{tools-root,opponent,original,shore,candidate}
git archive 48145a4dbe data/ai data/db data/lang tools | tar -x -C "$trial/tools-root"
scripts="$trial/tools-root/tools/classic_ai"
for item in 2a8b35ede9/opponent 6dc263659a/original 80fcb09bd5/shore 98b696100d/candidate
do
    git archive "${item%/*}" data/ai/classic_lua | tar -x -C "$trial/${item#*/}" --strip-components=2
done
opponent="$trial/opponent/classic_lua"
original="$trial/original/classic_lua"
```

### Pilot cutoffs

The six Low games use a random premade civilization in the first
seat. The High game recreates the second playtest's setup. Seat one
uses the Expansionism and Spearman civilization with restricted vision
and garrison rules. Seat two uses Byzantine Rome. In that game the
candidate plays seat two. Classic controls both seats on every map.
All games start in Prehistoric. The checkpoint time is requested in
milliseconds. The actual save time in `load_ms` can be slightly later.

| Seed | Changed seat | Cutoff in game seconds | Requested save in ms |
| ---: | ---: | ---: | ---: |
| 297 | 1 | 5640 | 2800000 |
| 303 | 1 | 5700 | 2940000 |
| 304 | 1 | 6000 | 3540000 |
| 305 | 1 | 6240 | 3400000 |
| 309 | 1 | 5700 | 3050000 |
| 311 | 1 | 5520 | 3050000 |
| 1627443 | 2 | 6000 | 3150000 |

Run once per seed with the corresponding cutoff and checkpoint. A
successful control verifies both players' saved Lua states and the
entire remaining checksum trace against uninterrupted play.

```bash
seed=305
end=6240
at=3400000
seat=1
options=(--random-civ)
if [[ "$seed" == 1627443 ]]
then
    seat=2
    options=(--opponent-civ "Byzantine Rome" --resources high --local-player-limits)
fi
src="$trial/control-$seed"
python3 -I "$scripts/local_duel.py" "$src" --exe "$exe" --seed "$seed" \
    --incumbent "$opponent" --candidate "$original" --candidate-seat "$seat" \
    --seconds "$end" "${options[@]}" --verify-save-at-ms "$at"

policy=candidate
python3 -I "$scripts/local_trial.py" "$trial/$policy-$seed" --exe "$exe" \
    --source "$src" --at-ms "$at" --incumbent "$opponent" --control "$original" \
    --candidate-seat "$seat" --candidate "$trial/$policy/classic_lua"
```

`local_trial.py` records the common interval in `positions.csv`.
Its rows are always from seat one's perspective. On seed 1627443 the
published pilot table swaps friendly and enemy columns and changes
the signs of military exchange and net advantage. Count actual
orders in the changed seat through the last shared sample. `guards`
counts successful orders logged as `relief.guard` in early pilots or
`army.guard` in the candidate. `ticks_matched` counts the common
prefix with the verified control. `first_change_ms` is blank if
the complete traces match. `naval_kills` counts logged land citizen
deaths with a naval killer. Epoch timestamps are in game milliseconds.

### Rebuild a pilot

Each row in the table below gives patches in application order, starting
from the original. Run the following example in the same shell, then
repeat the `local_trial.py` command with `policy` set to the new
directory's name. Only some ideas advanced past one or two maps.
Compare identical seed sets.

```bash
policy=guard4
mkdir "$trial/$policy"
cp -R "$original" "$trial/$policy/classic_lua"
for patch in limit8 guard4
do
    file="$PWD/tools/classic_ai/pilots/replacement/$patch.patch"
    (cd "$trial/$policy" && git apply --whitespace=error "$file")
done
```

| Policy | Patches from [the experiment directory](../../tools/classic_ai/pilots/replacement) |
| --- | --- |
| `limit8` | `limit8` |
| `limit3` | `limit8` `limit3` |
| `limit5` | `limit8` `limit5` |
| `limit7` | `limit8` `limit7` |
| `limit10` | `limit8` `limit10` |
| `smooth8` | `limit8` `smooth8` |
| `smooth5` | `limit8` `smooth8` `smooth5` |
| `total5` | `limit8` `total5` |
| `total3` | `limit8` `total5` `total3` |
| `guard4` | `limit8` `guard4` |
| `guard2` | `limit8` `guard4` `guard2` |
| `alert4` | `limit8` `guard4` `alert4` |
| `forecast8` | `limit8` `guard4` `forecast8` |
| `idle8` | `limit8` `idle8` |
| `emergency8` | `limit8` `idle8` `emergency8` |
| `emergency5` | `limit8` `idle8` `emergency8` `emergency5` |
| `cover` | `cover` |
| `wait` | `cover` `wait` |
| `cadence` | `cadence` |
| `requests5` | `limit8` `requests5` |
| `requests8` | `limit8` `requests5` `requests8` |
| `plans5` | `limit8` `requests5` `plans5` |
| `choke8` | `limit8` `choke8` |
| `tower8` | `limit8` `tower8` |
| `raid8` | `limit8` `raid8` |
| `both8` | `limit8` `raid8` `both8` |
| `detach8` | `limit8` `raid8` `both8` `detach8` |

For `shore` use the extracted `80fcb09bd5` directory. For `shore8`,
`shore2` and `shore4`, build `limit8`, `guard2` and `guard4` respectively
and copy `"$trial/shore/classic_lua/militia.lua"` over that pilot's
`militia.lua`. The tested `candidate` comes directly from `98b696100d`.

The focused queue tests run from the repository root with Lua 5.5
and the extracted candidate. Use
`lua tools/classic_ai/pilots/replacement/tests.lua "$trial/candidate/classic_lua/units.lua"`.

## Independent games

The sixteen Small Continental maps use the same frozen rival in seat
two, Low resources and a random premade civilization in seat one. Play
`shore` against the rival and separately play `candidate` against the
rival from Prehistoric. Record the first player's Copper timestamp
from the first game's `epoch_ms` entry. Request a checkpoint one second
earlier in the second game. If the first player misses Copper use the
earlier of minute 45 and one minute before that game ends.

```bash
bank="$trial/validation"
for seed in {312..327}
do
    dst="$bank/$seed"
    mkdir -p "$dst"
    common=(--exe "$exe" --seed "$seed" --seconds 9000 --random-civ --incumbent "$opponent")
    python3 -I "$scripts/local_duel.py" "$dst/control" "${common[@]}" \
        --candidate "$trial/shore/classic_lua"
    at=$(python3 -I - "$dst/control/report.json" <<'PY'
import json, sys
with open(sys.argv[1]) as f:
    report = json.load(f)
epochs = report["epoch_ms"]["1"]
print(epochs[2] - 1000 if len(epochs) > 2 else min(2700000, report["game_ms"] - 60000))
PY
)
    python3 -I "$scripts/local_duel.py" "$dst/candidate" "${common[@]}" \
        --candidate "$trial/candidate/classic_lua" --verify-save-at-ms "$at"
done
python3 -I "$scripts/local_bank.py" "$bank" --report-only --seeds {312..327}
python3 -I "$scripts/local_bank.py" "$bank" --report-only --seeds {312..327} --at-seconds 5400
```

Compare `positions.csv` at the last full 30-second sample reached
by both games and `positions-5400.csv` through minute 90. The end,
outcome and age timestamps still describe the complete game.
Use `epoch` to count advances achieved inside each comparison window.
The two uninterrupted traces should first diverge after the original
checkpoint. Check the original epoch timestamps through Copper as well.

## A reload during the Copper transition

In the original sixteen games, fifteen unchanged replays matched all
85,281 remaining communication ticks. On seed 316 we requested a save at
3,115,494 ms. It loaded at 3,115,642 ms, one communication tick before
the first player reached Copper at 3,116,494 ms. The first 1,416 resumed
ticks matched. The checks for random state, units and the simulation
checksum first differed at 4,322,426 ms.

The failing replay finished at 7,226,006 ms, while the uninterrupted
game ran to 7,920,266 ms. Both declared the same winner. Reloading
saves taken at 3,800,000, 4,200,000 or 4,319,000 ms reproduced the shot
and all 3,892 random draws recorded around it.

### Why a shot changed twenty minutes later

The five upgraded guard towers of the first player had no placed
collision models immediately after the early reload and age change.
At 4,321,685 ms a citizen hunting an animal fired a projectile. The
shot hit one of the towers at 4,322,312 ms in the uninterrupted game. It
had the same path in the failing replay up to that point. Without
the collision it kept flying. Subsequent draws went to different units.

The preload thread had already reserved the graphic for the new class.
It finishes loading the batch after releasing the simulation writer.
In that interval a second use of the class could proceed immediately.
The unit read an empty animation slot and kept it for the rest of
that placement. Adding stack traces at the load site was enough to
change the result.

In `9f5b64d4df` the reader waits for the pending row before locking
its model data. A reader inside its own preload batch completes just
that row. Neither path adds a media reference. The original save,
save version, and serialized unit data are unchanged.

### Focused checks

Run the following test to force a read between reservation and
publication. It also tries a read by the owner of the pending batch.

```bash
cargo test --locked -p ee_game --lib placement_waits_for_a_reserved_model
```

To replay the original situation, run the independent-games example
for seed 316 with `--verify-save-at-ms 3115494`. On a diagnostic run
add `--dump-tick 3116800=towers.txt` and inspect the model and
collision fields of all five type 461 units belonging to player one.
Use `--dump-tick 4322255=before.txt --dump-tick 4322312=after.txt`
and `--rng-trace 4319571=draws.txt` to see projectile 16778126 disappear
at tower 16777416 on tile (90,52). These flags are for the simulator.
The raw model handles are process-local. Compare whether geometry
exists, and which objects collide.

Without stack tracing, three of four diagnostic reloads on the
original code had missing models. Four out of four fixed reloads had
models on all five towers. The fixed release also reproduced all 9,281
uninterrupted checks on the map. Replaying the original save matched
all 5,625 subsequent checks including both AI states and the original
finish time.

### Replaying the sixteen archived saves

We reloaded every original candidate save using the corrected simulator
and each map's original pair of scripts. **All 16 matched**, covering
90,906 communication ticks after the saves. The uninterrupted runs
contained 150,873 ticks including the openings. We checked the saved
time, both AI loads, the remaining tick records, winners, outcome, finish
time and age transitions. The resumed report dates ages already reached
to its first post-load observation. Later ages must still match exactly.

The [per-map replay ledger](results/classic_army_replay.csv) gives the actual
save time (`at_ms`) and the common prefix of the two uninterrupted
policies from the start of the game (`shared_start_ticks` and
`shared_start_ms`). The rest of the columns concern the candidate.
`old_matched` records whether the original executable completed a
matching replay. `replay_ticks` counts the verified checks after the
save with the fix. `end_ms` is the original finish time.

The archived saves were read with a release build of `9f5b64d4df`
with commit metadata set to `unknown`, SHA-256
`ab6ba949fe0f0a9320f29b4a8020d346204b1ea74bd2308c15998ce8c221b7ae`.
A second release with the revision embedded, SHA-256
`f50952469cdcb8d83ab8aa9d3b5fe9589ba578fe606d7d485fefca17d577949a`,
ran seed 316 again from Prehistoric and from its new save. Both tick
files were byte-identical to the corresponding uninterrupted and
corrected replay files. The comparison across builds is specific to
testing compatibility with existing saves. Use a single build for a
new strategy comparison.

## A spearman lost its blocker on map 336

The [territory comparison](CLASSIC_TERRITORY.md) exposed a separate
load discrepancy after the tower fix. Run the same Low Classic
duel with `80fcb09bd5` in seat one, `2a8b35ede9` in seat two,
`--random-civ --seed 336 --seconds 9000 --verify-save-at-ms 2580000 3183594`.
The first save catches a fight, the second is just before Copper.

At 2,580,206 ms (physics tick 45,405), spearman 16777282 was
blocked by citizen 33554669. Version 0.290 omitted that link. The
initial unit and random checks still matched. On physics tick 45,408
the uninterrupted spearman picked a new target and path. The loaded
one took an extra random draw. The next communication tick at
2,581,057 ms already differed in units, random state and the
simulation checksum.

To inspect it, add the following options to the simulator command
from `local_duel.simulate` in a diagnostic copy of the runner. Use a
different output directory for each run. Only set `--dump-load` when
loading a save.

```text
--dump-tick 2580206=at-save --dump-tick 2580263=first
--dump-tick 2580320=second --dump-tick 2580376=third
--rng-trace 2578206=draws
```

Compare the uninterrupted `at-save` with the output of
`--dump-load loaded`.
Check the `blocked` field in the line starting with `U 16777282`.
Align the random traces at the first physics tick after loading.
1,037 draws agreed before the original mismatch. The next draw
went to 16777280 in the uninterrupted game and 16777282 after
reloading. Ignore the local input counter when comparing checksums,
as in `sim_oracle.load_difference`.

Commit `105baf42b0` adds a saved unit ID after the push-immunity
deadline in each complex unit record, starting with version 0.291.
The loader resolves the ID after the players' unit lists are available
and takes one reference if the blocker is still there. Earlier files
remain readable. Missing information in an old file cannot be
recovered from it. Generate new checkpoints to repeat the test.

The corrected release reproduced the uninterrupted run's 7,436
communication records byte for byte. The short diagnostic matched
all 3,186 random draws through 2,583,611 ms. The full replay from
the fight matched all 4,409 remaining communication checks. Player
one won at 6,342,791 ms in both games. The older save from 316
also reproduced all 5,625 checks and ended at 7,920,266 ms.

A second checkpoint requested at 3,183,594 ms on 336, just before
the first player reached Copper, also matched all 3,700 checks
through the end of the game. The two replays overlap. The release
executable used for the fresh saves had SHA-256
`fd272df183eee8b4730b554db1f98ddbcf47f68b166ea7b47bd3c0e4877804c1`.
