# Reproduce the Classic recovery and attack tests

These commands cover the [recovery comparisons](CLASSIC_RECOVERY.md)
and the [attack timing comparisons](CLASSIC_ATTACK_TIMING.md).

## Prepare the scripts

Use the simulator from [the local duel setup](CLASSIC_LOCAL_DUEL.md)
with the armed contact fix from `b3dcf8d45e`. The [pilot patches](../../tools/classic_ai/pilots/second_playtest)
are applied to a fresh copy of the baseline. No game loads them by
default. Run the commands from the repository root in one Bash shell.
Use a temporary directory outside the checkout. Inside the checkout
`git apply` can skip files relative to the repository root.

```bash
export EE_AI_EXP=deposits,spending
out=$(mktemp -d)
patches="$PWD/tools/classic_ai/pilots/second_playtest"
for version in 09e9c10871 12ce4966ac 2a8b35ede9 745f0526b8 ec47e65b65 5645fad958 6dc263659a; do
    mkdir "$out/$version"
    git archive "$version" data/ai/classic_lua | tar -x -C "$out/$version"
done
old="$out/09e9c10871/data/ai/classic_lua"
siege="$out/12ce4966ac/data/ai/classic_lua"
base="$out/2a8b35ede9/data/ai/classic_lua"
prepare_classic_trial() {
    local trial=$1 name
    shift
    mkdir "$out/$trial"
    cp -R "$base" "$out/$trial/classic_lua"
    for name in "$@"; do
        (cd "$out/$trial" && git apply "$patches/$name.patch")
    done
}
mkdir "$out/field_priority"
cp -R "$out/745f0526b8/data/ai/classic_lua" "$out/field_priority/"
for trial in vacant_ring worker_food rear_drop clear_drop \
             temple_batch guard_now guard_ready; do
    prepare_classic_trial "$trial" "$trial"
done
cp -R "$out/field_priority" "$out/field_around"
(cd "$out/field_around" && git apply "$patches/field_around.patch")
prepare_classic_trial temple_budget temple_gold
prepare_classic_trial stronghold rear_drop temple_gold vacant_ring
prepare_classic_trial guard_gold guard_now temple_gold
prepare_classic_trial ready_gold guard_ready temple_gold
prepare_classic_trial guard_bronze guard_ready guard_bronze
prepare_classic_trial guard_active guard_ready guard_active
cp -R "$out/field_priority" "$out/guard_wave"
(cd "$out/guard_wave" && git apply "$patches/guard_wave.patch")
cp -R "$out/guard_wave" "$out/copper_wave"
(cd "$out/copper_wave" && git apply "$patches/copper_wave.patch")
cp -R "$out/copper_wave" "$out/copper_cover"
(cd "$out/copper_cover" && git apply "$patches/copper_cover.patch")
mkdir "$out/order_roster" "$out/roster_raids"
cp -R "$out/ec47e65b65/data/ai/classic_lua" "$out/order_roster/"
cp -R "$out/5645fad958/data/ai/classic_lua" "$out/roster_raids/"
git diff --relative=data/ai ec47e65b65 5645fad958 -- data/ai/classic_lua > "$out/delay.patch"
prepare_classic_trial raid_only
(cd "$out/raid_only" && git apply "$out/delay.patch")
prepare_classic_trial local_only local_fight
cp -R "$out/field_priority" "$out/local_fight"
(cd "$out/local_fight" && git apply "$patches/local_fight.patch")
cp -R "$out/field_priority" "$out/finish_fight"
(cd "$out/finish_fight" && git apply "$patches/finish_fight.patch")
cp -R "$out/field_priority" "$out/raid_rest"
(cd "$out/raid_rest" && git apply "$out/delay.patch")
cp -R "$out/raid_rest" "$out/march_rest"
(cd "$out/march_rest" && git apply "$patches/march_rest.patch")
cp -R "$out/field_priority" "$out/demand_field"
cp -R "$out/roster_raids" "$out/demand_raid"
cp -R "$out/roster_raids" "$out/seen_fields"
(cd "$out/seen_fields" && git apply "$patches/seen_fields.patch")
prepare_classic_trial seen_only seen_fields
for trial in demand_field demand_raid; do
    (cd "$out/$trial" && git apply "$patches/demand_orders.patch")
done
cp -R "$out/field_priority" "$out/budget_field"
git diff --relative=data/ai 5645fad958 6dc263659a -- data/ai/classic_lua > "$out/budget.patch"
(cd "$out/budget_field" && git apply "$out/budget.patch")
mkdir "$out/budget_raid"
cp -R "$out/6dc263659a/data/ai/classic_lua" "$out/budget_raid/"
```

## Use the playtest map

For seat two use High resources and the playtest's civilizations.
Pass `--reference` with the original log to check the opening if available.
The [playtest table](results/classic_playtest_recovery.positions.csv) uses
the name after `map-` as its policy, with underscores replaced by
hyphens. For each game read the defender from `enemy_*` at samples
187, 190 and 220 using the method in the [150-minute comparison](#test-the-two-delays).

```bash
classic_recovery_map() {
    python3 -I tools/classic_ai/local_duel.py "$@" --seed 1627443 \
        --opponent-civ "Byzantine Rome" --local-player-limits --resources high \
        --incumbent "$base" --seconds 6600
}
classic_recovery_map "$out/map-control"
for trial in rear_drop temple_budget stronghold temple_batch guard_now guard_gold guard_ready ready_gold; do
    classic_recovery_map "$out/map-$trial" --candidate-seat 2 --candidate "$out/$trial/classic_lua"
done
for trial in guard_active copper_wave copper_cover; do
    classic_recovery_map "$out/map-$trial" --candidate-seat 2 \
        --candidate "$out/$trial/classic_lua" --verify-save-at-ms 3888000
done
classic_recovery_map "$out/map-raid_rest" --candidate-seat 2 \
    --candidate "$out/raid_rest/classic_lua" --verify-save-at-ms 3925000
classic_recovery_map "$out/map-march_rest" --candidate-seat 2 \
    --candidate "$out/march_rest/classic_lua" --verify-save-at-ms 4260000
```

## Test pressure on seat one

For the seat one tests use Low resources and the same opponent in both
games of a pair. The second command reads the completed games to produce
the earlier cutoff. Outcomes and advance timestamps always refer to the
whole game. The epoch number describes the shared cutoff.

```bash
classic_recovery_pairs() {
    local trial=$1 opponent=$2
    local folder="$out/pairs-$trial-$3"
    shift 2
    python3 -I tools/classic_ai/local_bank.py "$folder" --incumbent "$opponent" \
        --control "$base" --candidate "$out/$trial/classic_lua" --random-civ \
        --seconds 9000 --jobs 2 --seeds "$@"
    python3 -I tools/classic_ai/local_bank.py "$folder" --seeds "$@" --report-only --at-seconds 5400
}
for trial in vacant_ring worker_food field_priority; do
    classic_recovery_pairs "$trial" "$old" 239 277
done
classic_recovery_pairs field_around "$old" 239
classic_recovery_pairs rear_drop "$old" 266 267 274
classic_recovery_pairs temple_budget "$old" 266 267 274 277
classic_recovery_pairs temple_batch "$old" 266 267 274
classic_recovery_pairs stronghold "$old" 239 266 267 274 277
for trial in clear_drop guard_now guard_ready ready_gold; do
    classic_recovery_pairs "$trial" "$old" 239 267 277
done
classic_recovery_pairs guard_bronze "$old" 239 277
classic_recovery_pairs guard_bronze "$siege" 286 293
classic_recovery_pairs guard_active "$old" 239 267
classic_recovery_pairs guard_wave "$old" 239 277
classic_recovery_pairs guard_wave "$siege" 286 293
classic_recovery_pairs copper_wave "$old" 239 267
classic_recovery_pairs copper_cover "$old" 266 267 274
classic_recovery_pairs raid_rest "$old" 241 274
classic_recovery_pairs raid_rest "$siege" 283
classic_recovery_pairs march_rest "$old" 277
classic_recovery_pairs march_rest "$siege" 286
classic_recovery_pairs finish_fight "$old" 235 267
classic_recovery_pairs finish_fight "$siege" 280 284
classic_recovery_pairs local_fight "$siege" 280
```

## Check the Granary delay and siege defense

For the Granary comparison on 16 new maps, keep the control in seat
two. To check a save during the pause on 277 run the last command
with stock tracing disabled.

```bash
python3 -I tools/classic_ai/local_bank.py "$out/verification" --incumbent "$base" \
    --candidate "$out/field_priority/classic_lua" --random-civ --seconds 9000 \
    --jobs 4 --seeds {296..311}
python3 -I tools/classic_ai/local_bank.py "$out/verification" --seeds {296..311} \
    --report-only --at-seconds 5400
env -u EE_AI_EXP python3 -I tools/classic_ai/local_duel.py "$out/pause" --seed 277 \
    --random-civ --incumbent "$old" --candidate "$out/field_priority/classic_lua" \
    --seconds 9000 --verify-save-at-ms 8020000
```

To check siege defense and a save during emergency production, use
the same scripted waves in both versions. The attackers start in
Bronze and appear 20 seconds after the warm-up.

```bash
for trial in field_priority guard_wave; do
    for delay in 0 180; do
        for seed in 1627443 192 194 {196..201}; do
            python3 -I tools/classic_ai/siege_probe.py "$out/$trial-$delay-$seed" \
                --defender "$out/$trial/classic_lua" --seed "$seed" --baseline \
                --warmup-seconds "$delay"
        done
    done
done
env -u EE_AI_EXP python3 -I tools/classic_ai/local_duel.py "$out/production" --seed 277 \
    --random-civ --incumbent "$old" --candidate "$out/guard_wave/classic_lua" \
    --seconds 9000 --verify-save-at-ms 6270000
```

## Test the two delays

To compare the three defenders through 150 minutes, keep seat one
fixed. Each run starts fresh. For the tables use the `enemy_*`
columns and reverse the signs of the two exchange columns. The last
common sample on this build was 287, or 143:30.

```bash
for trial in field_priority raid_rest march_rest; do
    python3 -I tools/classic_ai/local_duel.py "$out/end-$trial" --seed 1627443 \
        --opponent-civ "Byzantine Rome" --local-player-limits --resources high \
        --incumbent "$base" --candidate-seat 2 --candidate "$out/$trial/classic_lua" --seconds 9000
done
python3 -I - "$out" <<'PY'
from pathlib import Path
import csv, sys
sys.path.insert(0, "tools/classic_ai")
import local_bank as bank
out = Path(sys.argv[1])
prices = bank.exchange.prices()
rows = [bank.row(out / f"end-{trial}", 1627443, trial.replace("_", "-"), at, prices)
        for at in (187, 190, 220, 287) for trial in ("field_priority", "raid_rest", "march_rest")]
with (out / "endgame.csv").open("w") as stream:
    writer = csv.DictWriter(stream, fieldnames=list(rows[0]), lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
PY
```

For the raid delay, keep `2a8b35ede9` in seat two and use
`745f0526b8` as the control in seat one. The attack group table
uses the original Granary verification logs in both seats, once per
seed. `full_window` is one when the time from the plan to the player's
last sample is at least 600,000 ms. Blank cells denote missing events
or samples.

```bash
python3 -I tools/classic_ai/local_bank.py "$out/raid-check" --incumbent "$base" \
    --control "$out/field_priority/classic_lua" --candidate "$out/raid_rest/classic_lua" \
    --random-civ --seconds 9000 --jobs 4 --seeds {296..311}
python3 -I tools/classic_ai/local_bank.py "$out/raid-check" --seeds {296..311} \
    --report-only --at-seconds 5400
python3 -I tools/game_log.py "$out"/verification/{296..311}/candidate/game.log \
    --attacks --json "$out/attacks.json" > "$out/attacks.txt"
```

## Check the other seat

The [timing tests](CLASSIC_ATTACK_TIMING.md) use the same opening
settings as the [Granary comparison](CLASSIC_RECOVERY.md#sixteen-other-maps).
To change only seat two on those maps, use the candidate game under
`verification` as the control. Seat one runs `745f0526b8` throughout.
Seat two starts with `2a8b35ede9`. Apply only the changes listed
below to that seat.

```bash
classic_second_seat() {
    local trial=$1 seed=$2
    python3 -I tools/classic_ai/local_duel.py "$out/$trial-$seed" \
        --seed "$seed" --random-civ --seconds 9000 \
        --incumbent "$out/field_priority/classic_lua" \
        --candidate-seat 2 --candidate "$out/$trial/classic_lua"
}
for seed in 298 305 307 311; do classic_second_seat raid_only "$seed"; done
for seed in 297 302; do classic_second_seat local_only "$seed"; done
```

For seat one on 298 and 303 use the same control as the raid
verification above. The opponent stays on `2a8b35ede9`.

```bash
python3 -I tools/classic_ai/local_bank.py "$out/close-check" --incumbent "$base" \
    --control "$out/field_priority/classic_lua" --candidate "$out/local_fight/classic_lua" \
    --random-civ --seconds 9000 --jobs 2 --seeds 298 303
```

## Replay with the first-order roster

For the logging comparison, run each selected seat twice with the
same policy. The earlier runs in `verification` and `raid-check`
supply the versions without rosters. Simulate the versions with
rosters below. The first save precedes a one-soldier attack. The
second falls after an evacuation but before the next raid decision.

```bash
classic_roster_check() {
    local name=$1 control=$2 seed=$3
    shift 3
    local dir="$out/$name-$seed"
    python3 -I tools/classic_ai/local_duel.py "$dir" --seed "$seed" \
        --seconds 9000 --random-civ --incumbent "$base" \
        --candidate "$out/$name/classic_lua" "$@"
    cmp "$out/$control/$seed/candidate/ticks" "$dir/ticks"
}
classic_roster_check order_roster verification 298 --verify-save-at-ms 5100000
for seed in 303 310 311; do classic_roster_check order_roster verification "$seed"; done
for seed in {296..311}; do
    if [[ $seed == 304 ]]; then
        classic_roster_check roster_raids raid-check "$seed" --verify-save-at-ms 5564000
    else
        classic_roster_check roster_raids raid-check "$seed"
    fi
done
python3 -I tools/game_log.py "$out"/roster_raids-{296..311}/game.log \
    --attacks --json "$out/orders.json" > "$out/orders.txt"
```

The first-order member list is in `on_order`. To check the short
engagement on 298 alongside all the longer ones, count each seat
one land plan with a first task. A missing sample is distinct from
a sampled attack that did no damage.

```bash
python3 -I - "$out/orders.json" <<'PY'
import json, sys
from pathlib import Path
games = json.loads(Path(sys.argv[1]).read_text())
orders = [g for game in games for g in game["attacks"].get("1", {}).get("groups", {}).values()
          if g["domain"] == "land" and g.get("plan", {}).get("source") == "attack"
          and "first_task" in g]
assert len(games) == 16 and orders
for g in orders:
    ids = g["on_order"]["members"]
    assert len(ids) == len(set(ids)) == g["first_task"]["units"]
print("orders", len(orders), "without attack samples", sum("attack_samples" not in g for g in orders))
print("members", sum(len(g["on_order"]["members"]) for g in orders))
for name in ("damage", "objective_damage"):
    print(name, sum(g["on_order"][name] for g in orders))
PY
```

For the combined test on 307 use the same fixed opponent as the
other seat tests. Compare the result to `raid_only-307` as well
as `verification/307/candidate`. Here the save falls just after
the decision on a three-plot site.

```bash
python3 -I tools/classic_ai/local_duel.py "$out/combined-307" --seed 307 \
    --seconds 9000 --random-civ --incumbent "$out/field_priority/classic_lua" \
    --candidate-seat 2 --candidate "$out/roster_raids/classic_lua" --verify-save-at-ms 7620000
python3 -I tools/game_log.py "$out"/{raid_only,combined}-307/game.log --fields --attacks
```

For each checkpoint `local_duel.py` verifies the resumed game and
writes `verified.json` under `resume-<requested milliseconds>`.
Use the actual time in `at_ms` when matching events on either side
of a save.

## Explain the decision on a cramped site

Run each policy on the same starts. The `demand` trial removes the
minimum food reserve for 15 citizens and prints the amounts it
compares. The `budget` run uses the existing reserve with the new
logging in `6dc263659a`. On 239 and 277 we use `745f0526b8` in
seat one and `09e9c10871` in seat two. On 307 we change seat two
using `5645fad958` as the baseline. The opponent in seat one uses
`745f0526b8`.

```bash
for trial in demand_field budget_field; do
    for seed in 239 277; do
        python3 -I tools/classic_ai/local_duel.py "$out/$trial-$seed" --seed "$seed" \
            --seconds 9000 --random-civ --incumbent "$old" --candidate "$out/$trial/classic_lua"
    done
done
for trial in demand_raid budget_raid; do classic_second_seat "$trial" 307; done
for seed in 239 277; do
    cmp "$out/pairs-field_priority-239/$seed/candidate/ticks" "$out/budget_field-$seed/ticks"
done
cmp "$out/combined-307/ticks" "$out/budget_raid-307/ticks"
python3 -I tools/game_log.py "$out"/budget_field-{239,277}/game.log \
    "$out/budget_raid-307/game.log" --fields --json "$out/budget.json" > "$out/budget.txt"
```

To compare food, military and deaths use the same `bank.row` call
as in [the long games](#test-the-two-delays). For each of the
three seeds use the last shared sample. Retain the results from
the baseline games above as `control` and use the `demand` games
as `candidate`. The extra logging by itself should leave every
simulation checksum unchanged.


The first 307 run [differed on one early hit](CLASSIC_RECOVERY.md#reading-the-granary-decision).
If the comparison fails, keep both games and repeat the run in a fresh
directory. Compare the first differing `combat hit` and the first
differing line in `ticks` before comparing the late decisions.

For the 74-minute check, use the same scripts on 307 with
`--seconds 4440 --verify-save-at-ms 4365000` on both sides of the
comparison. We made four pairs of runs. For these runs we added
`--rng-trace 4378500=FILE` and a `--dump-tick MS=FILE` for each
of the following times to the simulator arguments inside the duel
runner. Use distinct files for each time, run and load.

```text
4350000 4364200 4379000 4379711 4380100
4380167 4380224 4380281 4380566 4381421
```

Check the dumps across fresh games excluding the indented `raw`
lines. For the two saves in the first pair we also ran four extra
loads each. Compare the resumed checksums using the same input
counter adjustment as `local_duel.py`. Compare the `combat hit`
records in `trace` after the actual save at 4,365,176 ms. In these
runs `trace` included a hit at 4,365,233 ms before `game.log`
began on reload.

## Check how soon enemies hit new fields

On seeds 296–311 use the 16 `roster_raids` games above. The
[reported cases](results/classic_recovery_first_hits.csv) include both
seats. For these versions the standard farms lie on eight positions
two tiles from the Granary along either axis. Farm losses are
receipts by class. We pair a hit with a loss within one second,
never reuse a receipt, and check for duplicate victim IDs. Matching
position and time is an estimate because the receipt omits the ID.

```bash
python3 -I - "$out" <<'PY'
from pathlib import Path
import csv, re, sys
sys.path.insert(0, "tools/classic_ai")
import local_bank as bank
out = Path(sys.argv[1])
farms = {i for i, key in bank.building_classes().items() if key == "lost_farms"}
rows = []
sites = plots = 0
for seed in range(296, 312):
    text = (out / f"roster_raids-{seed}/game.log").read_text()
    planting = {}
    for m in re.findall(r"EE-GAME (\d+) p(\d+) granary x=(\d+) y=(\d+) planted=(\d+)", text):
        ms, p, x, y, n = map(int, m)
        planting.setdefault((p, x, y), (ms, n))
    lost = {1: [], 2: []}
    for m in re.findall(r"EE-AI (\d+) p(\d+) \S+ next.event kind=unit_lost cls=(\d+) n=(\d+)", text):
        ms, p, cls, n = map(int, m)
        if cls in farms:
            lost[p].extend([ms] * n)
    hits = re.findall(r"EE-AI (\d+) p(\d+) combat hit source=\d+ victim=(\d+) owner=(\d+) x=(\d+) y=(\d+) hp=1 ", text)
    last = max(map(int, re.findall(r"EE-GAME (\d+) p\d+ sample ", text)))
    for (p, x, y), (start, n) in planting.items():
        if start + 30_000 > last:
            continue
        sites += 1
        plots += n
        for hit in hits:
            ms, attacker, victim, owner, tx, ty = map(int, hit)
            if owner != p or attacker == p or not 0 <= ms - start <= 30_000:
                continue
            if (tx, ty) == (x, y) or abs(tx-x) not in (0, 2) or abs(ty-y) not in (0, 2):
                continue
            receipt = next((t for t in lost[p] if 0 <= t - ms <= 1_000), None)
            if receipt is not None:
                lost[p].remove(receipt)
                rows.append((seed, p, start, x, y, n, ms, tx, ty, victim, receipt))
assert len({(r[0], r[9]) for r in rows}) == len(rows)
print("sites", sites, "plots", plots, "sites hit", len({r[:5] for r in rows}), "victims", len(rows))
with (out / "first_hits.csv").open("w") as stream:
    writer = csv.writer(stream, lineterminator="\n")
    writer.writerow("seed player planted_ms x y plots hit_ms hit_x hit_y victim loss_ms".split())
    writer.writerows(rows)
PY
```

On three of those starts, screen the site for armed enemies within
six tiles. Both seats have full map vision. Compare the first 95 minutes with the
corresponding `roster_raids` game. Use sample 190 and ignore the
outcome and later timestamps from the longer game.

```bash
for seed in 297 298 305; do
    python3 -I tools/classic_ai/local_duel.py "$out/seen_fields-$seed" --seed "$seed" \
        --random-civ --seconds 5700 --incumbent "$base" --candidate "$out/seen_fields/classic_lua"
done
```


To check whether the result lasted on 298, extend that game to
150 minutes. Test three more cases from the loss records. On 310
apply the same change to seat one. On 306 and 309 apply only
`seen_fields.patch` to `2a8b35ede9` in seat two and leave the
opponent on `5645fad958`.

```bash
for pair in "298 9000" "310 7500"; do
    read -r seed seconds <<< "$pair"
    python3 -I tools/classic_ai/local_duel.py "$out/long-seen-$seed" --seed "$seed" \
        --random-civ --seconds "$seconds" --incumbent "$base" --candidate "$out/seen_fields/classic_lua"
done
for pair in "306 7200" "309 4500"; do
    read -r seed seconds <<< "$pair"
    python3 -I tools/classic_ai/local_duel.py "$out/long-seen-$seed" --seed "$seed" \
        --random-civ --seconds "$seconds" --incumbent "$out/roster_raids/classic_lua" \
        --candidate-seat 2 --candidate "$out/seen_only/classic_lua"
done
```

Use the earlier last sample of each pair, capped at the listed
duration, for `bank.row`. For seat two select the `enemy_*` columns
and reverse both exchange signs. Count a site only once per player
and location. For the first 30 seconds of damage, include only
sites with that much time left before the cutoff. Each
`granary.exposed` line counts as a rejected search result. Multiple
searches can return the same site in a single decision.
