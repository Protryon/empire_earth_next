# Release checks for guard posts and fishing boats

The release includes two changes to ordinary Classic play. Both
address bad orders we could reproduce across games. Neither uses a
new source of randomness.

* [Choose a real tile](CLASSIC_GUARD_POSTS.md) when the two usual
  draws give a guard a missing tile. Prefer the centre of the same
  town's bounds, then its representative building.
* [Clear a blocked dock](CLASSIC_DOCK_OPPOSITE.md) once in Stone
  during the Prehistoric land opening. The first fishing boat has
  to be gathering within six tiles of the same dock for three
  minutes of continued fishing boat production, with spare
  population room. Give it one explore order. If accepted, hold
  off idle reassignment until 195 seconds from the start of the
  wait. A refused order allows immediate reassignment. The same
  opening gets no second attempt.

## Ordinary draws for the town guard

We looked beyond the seven selected comparisons by keeping all
16 [ordinary openings](results/classic_roll_station_plain_games.csv)
on 1545–1560, including the loss before Copper on 1556. These maps
were already in use for other defense work. The tested seat alternates
in pairs. Fourteen pairs matched exactly. Both versions won four games
in the tested seat, lost one and timed out in eleven. Fifteen reached
Bronze on each side.

There were two new [invalid assignments](results/classic_roll_station_plain_posts.csv).

* On 1559 the four guards arrived at (58, 42) in 12.3 seconds. The
  original post (95, 35) had no tile. Both games ended in victory in
  minute 95. One fewer enemy citizen died.
* On 1551 a 17-member aid group got (79, 50) instead of (97, 35)
  at 90.05 minutes. At the next sample 27.7 seconds later both
  groups were already in combat with other destinations. Neither
  logged an arrival at this post. The group disappeared at 93.38
  minutes with the repair and 95.30 originally. By minute 150 the
  town had lost 136 citizens against 89, had 74 workers against 116,
  held five troops against 22 and had deposited 7,784 less. The
  enemy also finished with a smaller army (37 against 83).

One game accounts for the entire difference in own citizen deaths
across the panel. The repaired target was valid and the games then
diverged. This comparison cannot identify the cause of every later
death. Keep this town as a defense test.

## Repeat on the newer simulator

Build `5fd61002db` and use its Classic scripts. The guard overlay is
the army from `e82d279aa6`. For the dock checks, give that guard
repair to **both** seats before testing the fishing change.

* The 14 games in the [selected guard comparison](CLASSIC_GUARD_POSTS.md#what-changed-in-the-seven-comparisons)
  matched every published position and arrival field. This run
  omitted the observer that counts refused moves.
* We checked both seats on the eight affected maps from the
  [first screen](CLASSIC_DOCK_CLEARANCE.md) and the
  [opposite seats](CLASSIC_DOCK_OPPOSITE.md). All 32 opening
  records matched the earlier rows. The eight blocked docks
  cleared again. Their eight opponents remained unchanged when
  given the rule instead. These are checks for regressions on
  known cases. They add no independent maps.

## Saving around the orders

| Action | Games | Saves per game | Original ticks | Gameplay events | Replayed ticks |
| --- | ---: | ---: | ---: | ---: | ---: |
| Guard post | 3 | 2 | 23,014 | 115,978 | 2,262 |
| Boat departure | 3 | 3 | 7,602 | 13,866 | 5,778 |

Every shortened game reproduced the corresponding full game up to
its cutoff, excluding only the save receipts from the gameplay
comparison. Save once before and once after the new order. For the
fishing boats the second save was inside the reassignment delay
and a third followed it. All 15 restores reproduced the remaining
simulation ticks and outcome. The check covers both seats' loads.

## Reproduction

Use the [screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlay functions. Keep `EE_AI_EXP=deposits,spending`.
The first loop uses the historical simulator and scripts for the
ordinary-draw comparisons. The rest builds the second simulator
and generates isolated overlays from that revision. Run from the
repository root. The result files for the earlier studies serve
as the expected rows for the release checks.

```bash
campaign_arm station army all roll-station
for n in {1545..1560}; do
    for tag in rnghome00 rngstation00; do
        run_game "$work/tracking" "$tag" "$n" "$((1+n%4/2))" 9000
    done
done
python3 -I "$p/copper_stations.py" "$work/tracking" "$work/stationPlain" \
    {1545..1560}:0 --without-observers
cmp "$work/stationPlain/games.csv" docs/Ai/results/classic_roll_station_plain_games.csv
cmp "$work/stationPlain/guards.csv" docs/Ai/results/classic_roll_station_plain_posts.csv

rev=5fd61002db
live="$work/release"
mkdir -p "$live/src" "$live/original/lib" "$live/post/lib" "$live/trials"
git archive "$rev" data/ai data/db data/lang tools | tar -xf - -C "$live"
cp -R "$live/data/ai/classic_lua/." "$live/original/"
cp "$live/data/ai/lib/groups.lua" "$live/original/lib/"
cp -R "$live/original/." "$live/post/"
git show e82d279aa6:data/ai/classic_lua/army.lua > "$live/post/army.lua"
git show e82d279aa6:data/ai/classic_lua/ORIGIN > "$live/post/ORIGIN"
for off in 00 01 05 10; do
    for arm in home station; do
        d="$live/trials/rng$arm$off"
        mkdir "$d"
        python3 -I "$p/copper_roll.py" "$live/original/main.lua" "$d/main.lua" "$off" --focus all
        if [[ $arm == station ]]; then cp "$live/post/army.lua" "$d/"; fi
    done
done
mkdir "$live/classic_lua"
cp "$live/original/"{spears,econ}.lua "$live/classic_lua/"
for patch in passage leaving late; do
    (cd "$live" && git apply --no-index --whitespace=error "$p/roll-$patch.patch")
done
cp "$live/trials/rnghome00/main.lua" "$live/classic_lua/"
mv "$live/classic_lua" "$live/trials/rnglate00"
git archive "$rev" .cargo Cargo.toml Cargo.lock crates rust-toolchain.toml | tar -xf - -C "$live/src"
for top in data docs src toolchain tools; do ln -s "$PWD/$top" "$live/src/$top"; done
(cd "$live/src" && CARGO_PROFILE_RELEASE_DEBUG=0 CARGO_TARGET_DIR="$live/target" \
    cargo build --release --locked -p ee_game --bin ee-sim)
live_game() {
    local folder=$1 tag=$2 n=$3 seat=$4 secs=$5
    shift 5
    local incumbent=$live/original
    case "$folder" in station_dock|station_quiet|station_berth) incumbent=$live/post ;; esac
    mkdir -p "$work/$folder/$tag"
    python3 -I "$live/tools/classic_ai/local_duel.py" "$work/$folder/$tag/$n" \
        --exe "$live/target/release/ee-sim" --seconds "$secs" --seed "$n" --random-civ \
        --incumbent "$incumbent" --candidate "$live/trials/$tag" --candidate-seat "$seat" "$@"
}
cases=(1551:5 1559:1 1550:5 1559:10 1553:10 1558:1 1548:0)
for pair in "${cases[@]}"; do
    n=${pair%:*}
    printf -v off '%02d' "${pair#*:}"
    for arm in home station; do
        live_game station_live "rng$arm$off" "$n" "$((1+n%4/2))" 9000
    done
done
python3 -I "$p/copper_stations.py" "$work/station_live" "$work/stationLive" \
    "${cases[@]}" --without-observers
python3 -I - "$work" <<'PY'
import csv, sys
from pathlib import Path
skip = {"move_errors", "refused", "first_refused_ms", "last_refused_ms"}
for file, suffix in [("games", "games"), ("guards", "posts")]:
    expected = Path(f"docs/Ai/results/classic_roll_station_{suffix}.csv")
    with expected.open() as f, (Path(sys.argv[1])/"stationLive"/(file+".csv")).open() as g:
        a, b = list(csv.DictReader(f)), list(csv.DictReader(g))
    assert len(a) == len(b)
    for old, new in zip(a, b):
        assert set(old) == set(new)
        assert all(v == new[k] for k, v in old.items() if k not in skip)
        assert not any(new[k] for k in skip & new.keys())
    print("Matched", len(b), file)
PY

first=(1424 1461 1469)
second=(1432 1459 1473 1478 1505)
for pair in 1424:1 1461:1 1469:1 1432:2 1459:1 1473:2 1478:1 1505:2; do
    n=${pair%:*}
    seat=${pair#*:}
    for arm in rnghome00 rnglate00; do
        live_game station_dock "$arm" "$n" "$seat" 4500
        live_game station_quiet "$arm" "$n" "$((3-seat))" 4500
    done
done
coasts() { python3 -I "$p/copper_coasts.py" "$@"; }
for key in dock quiet; do
    out=$work/$key
    for side in first second; do
        name=${side}[@]
        coasts screen --policy late "$work/station_$key" "${!name}" > "$out-$side.csv"
        flag=()
        if [[ $key-$side == dock-second || $key-$side == quiet-first ]]; then flag=(--opposite); fi
        coasts join --policy late "${flag[@]}" "$out-$side-check.csv" "$out-$side.csv"
    done
done
python3 -I - "$work" <<'PY'
from pathlib import Path
import csv, sys
for key, side, table, count in [("dock", "first", "coast", 6), ("dock", "second", "opposite", 10),
                                ("quiet", "first", "opposite", 6), ("quiet", "second", "coast", 10)]:
    with open(f"docs/Ai/results/classic_roll_{table}_180_screen.csv") as f:
        original = list(csv.DictReader(f))
    with (Path(sys.argv[1])/f"{key}-{side}-check.csv").open() as f:
        rows = list(csv.DictReader(f))
    # A wholly inactive batch has no berth columns. The combined
    # screen retains them with empty values for inactive rows.
    if key == "quiet":
        for row in rows:
            for field in ("berth_ms", "dock_id", "boat_id", "range2", "queue", "target", "since"):
                row.setdefault(field, "")
    assert len(rows) == count and all(row in original for row in rows)
PY

live_game station_save rngstation05 1551 2 7350 --verify-save-at-ms 7038000 7079000
live_game station_save rngstation10 1559 2 4180 --verify-save-at-ms 3832000 3865000
live_game station_save rngstation05 1550 2 8100 --verify-save-at-ms 7740000 7775000
live_game station_berth rnglate00 1424 1 2160 --verify-save-at-ms 1521329 1527429 1549329
live_game station_berth rnglate00 1473 2 2160 --verify-save-at-ms 1580194 1586294 1608194
live_game station_berth rnglate00 1505 2 2160 --verify-save-at-ms 1702038 1708138 1730038
python3 -I - "$p" "$work" <<'PY'
import json, sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
import engine_games as eg
work = Path(sys.argv[2])
exe = None
for short, full, name, count in [("station_save", "station_live", "army.station", 2),
                                  ("station_berth", "station_dock", "dock.berth", 3)]:
    total = prefix = events = 0
    games = sorted((work/short).glob("rng*/*/config.json"))
    assert len(games) == 3
    for cfg in games:
        a = cfg.parent
        b = work/full/a.parent.name/a.name
        settings = json.loads(cfg.read_text())
        exe = exe or settings["exe"]
        (left, _, ticks), (right, _, _) = [eg.inputs(path, exe) for path in (a, b)]
        assert left[0].pop("seconds") < right[0].pop("seconds") and left == right
        assert (b/"ticks").read_bytes().startswith((a/"ticks").read_bytes())
        prefix += ticks
        original = eg.checks.events(b)
        for line in eg.checks.events(a):
            if " next next.save bytes=" in line:
                continue
            assert next(original) == line
            events += 1
        orders = [line for line in (a/"game.log").read_text().splitlines()
                  if f"p{settings.get('candidate_seat', 1)} next next.print classic_lua {name} " in line]
        at = int(orders[0].split()[1])
        times = []
        for ms in settings["verify_at_ms"]:
            record = json.loads((a/f"resume-{ms}"/"verified.json").read_text())
            total += record["ticks"]
            times.append(record["at_ms"])
        assert len(times) == count and times[0] < at < times[1]
        if count == 3:
            resume = int(orders[0].split("since=")[1].split()[0]) + 195000
            assert times[1] < resume < times[2]
    print(name, prefix, "original ticks,", events, "events,", total, "replayed ticks")
PY
```
