# Do standalone Classic games plant the same farms?

Yes for the eight maps checked here. Both simulators
produced **identical gameplay events and tick records**.
All 14 players who built granaries also staffed farms.
The remaining two, 1559 P1 and 1424 P2, had no reported
granary or field.

## What the replay checks

[The host fix](../../crates/ee_sim/src/netmsg/named.rs)
in `2319d5a53e` accepts the host's request to plant a
completed granary for a computer player. A computer
player has no machine of its own to send the request.
This matters in network play. We wanted to know whether
the standalone AI experiments were affected too.

Compare `5fd61002db` with `7284b8dc55`. Use the same
player scripts from `7284b8dc55` on both versions,
including the [guard](CLASSIC_GUARD_POSTS.md) and
[dock](CLASSIC_DOCK_OPPOSITE.md) fixes. Use six maps
from the current defense and economic tests and two
from the coastal study. Each starts in Prehistoric at
the ordinary draw count and can run for 150 minutes.
This checks replay equivalence on those maps. It cannot
test a hosted match or isolate one commit among all the
changes between builds.

* [Eight full comparisons](results/classic_roll_replant_games.csv)
  matched across 75,805 tick records and 490,974 events
  in each version. The [checker](../../tools/classic_ai/pilots/recovery/copper_fields.py)
  verifies settings, scripts, towns, civilizations, upgrades
  and the duration before comparing gameplay.
* The newer run of 1545 also saved at minutes 30 and 70.
  Both AI states loaded at each checkpoint. The remaining
  5,566 and 2,748 tick records matched their uninterrupted
  run. The two suffixes overlap. Exclude only the four
  corresponding save receipts from the gameplay comparison.
* [Field reports](results/classic_roll_replant_fields.csv)
  showed a peak of 6 to 87 staffed plots among the 14
  farming players. None of the 2,317 reports showed a
  granary with neither completed nor unfinished plots.
  These are periodic player totals. They can miss a brief
  stall or an individual empty granary in a larger town.

Keep using the earlier games for their registered comparisons.
The benchmark still needs separate checks for farm placement,
staffing and safety under attack.

## Reproduction

Run from the repository root. Use a temporary filesystem
with room for two release builds. The results contain one
row per map and one per player after checking both engines.

```bash
set -euo pipefail
work=$(mktemp -d)
p=$PWD/tools/classic_ai/pilots/recovery
live=$work/player
mkdir "$live"
git archive 7284b8dc55 data/ai data/db data/lang tools | tar -xf - -C "$live"
cp -R "$live/data/ai/classic_lua" "$live/classic"
mkdir "$live/classic/lib"
cp "$live/data/ai/lib/groups.lua" "$live/classic/lib/"
python3 -I "$p/copper_roll.py" "$live/classic/main.lua" "$live/arm/main.lua" 0 --focus all
export EE_AI_EXP=deposits,spending
maps=(1545 1548 1551 1557 1558 1559 1424 1473)
for rev in 5fd61002db 7284b8dc55; do
    src=$work/src-$rev
    mkdir "$src" "$work/$rev"
    git archive "$rev" .cargo Cargo.toml Cargo.lock crates rust-toolchain.toml | tar -xf - -C "$src"
    for d in data docs src toolchain tools; do ln -s "$PWD/$d" "$src/$d"; done
    (cd "$src" && CARGO_PROFILE_RELEASE_DEBUG=0 CARGO_TARGET_DIR="$work/target-$rev" \
        cargo build --release --locked -p ee_game --bin ee-sim)
    for n in "${maps[@]}"; do
        extra=()
        if [[ $rev == 7284b8dc55 && $n == 1545 ]]; then
            extra=(--verify-save-at-ms 1800000 4200000)
        fi
        python3 -I "$live/tools/classic_ai/local_duel.py" "$work/$rev/$n" \
            --exe "$work/target-$rev/release/ee-sim" --seed "$n" --seconds 9000 --random-civ \
            --incumbent "$live/classic" --candidate "$live/arm" --candidate-seat "$((1+n%4/2))" "${extra[@]}"
    done
done
python3 -I "$p/copper_fields.py" "$work/replant" "${maps[@]}" \
    --roots "$work"/{5fd61002db,7284b8dc55} --exes "$work"/target-{5fd61002db,7284b8dc55}/release/ee-sim
cmp "$work/replant/comparisons.csv" docs/Ai/results/classic_roll_replant_games.csv
cmp "$work/replant/fields.csv" docs/Ai/results/classic_roll_replant_fields.csv
```
