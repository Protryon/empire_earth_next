# How much does one extra random draw matter?

On seed 1194, one extra Classic draw turned a lead of 10,984
resources into a deficit of 7,091 with the same policy, map,
civilizations and opening. One extra world draw kept a small lead
but left two soldiers at minute 150 instead of 42. Repeating the
unchanged game matched all 10,544 recorded ticks.

Follow the [16-map comparison and longer games](CLASSIC_ROLL_COMPARISONS.md)
for the effect on confidence in an improvement. The
[army and scout experiments](CLASSIC_ROLL_STRATEGIES.md)
test which decisions from successful rolls the other games can repeat.

This affects the interpretation of small AI trials. In particular,
a single roll can reverse which policy looks stronger. A repeat
with an identical seed and identical scripts checks determinism.
Testing sensitivity requires an actual variation.

## What changed

We started two Classic seats in Prehistoric on a Low Continental
map. P1 used `a0f71d8ec4` throughout. P2 used that same revision
(`base`) or [one nearby hospital](CLASSIC_TOWN_DEFENDERS.md)
(`ward`, `ccd7dcb191`). P2 reached Copper at 2,945,733 ms.
At its first epoch transition callback, 2,945,960 ms, we advanced
one stream by 0 through 10 draws. There were 11 offsets per series,
plus an independent repeat of zero in each. The two original games
without the Lua probe also matched their zero-draw runs.

* [Classic draws](results/classic_roll_1194.csv) use `ai.random(0, 65535)`.
  A power of two makes each call consume exactly one number. The
  script logs every discarded value. Each longer list starts with
  the shorter list. The [Lua host](../../crates/ee_sim/src/ai/lua_host.rs)
  uses a [stream per player](../../crates/ee_sim/src/ai/lua_value.rs)
  seeded by the game seed and seat. Memory saves include its state.
* [World draws](results/classic_roll_world.csv) use the old policy for P2
  and zero extra Lua draws. A separate [diagnostic build](../../tools/classic_ai/pilots/recovery/world-draws.patch)
  advanced the [shared gameplay stream](../../crates/ee_sim/src/world/random.rs)
  immediately before the first ordinary world draw at or after the
  callback time. The logged clock was exactly 2,945,960 and the
  starting state was 869,948,897 in every case. The reader checks
  each final state against the generator. Its zero game matched
  the normal simulator, including the decisions.

The probes are confined to experiment copies. There is no change
to normal randomness, multiplayer checksums or the save format.

## Spread with the same policies

The three series show the minimum, median and maximum of the 11 offsets.
The second zero run is excluded. Every game was still running at
minute 150. The ordinary result for P2 appears in the last column.

| P2 at minute 150 | Extra P2 draws, base | Extra world draws, base | Extra P2 draws, ward | Base, zero |
| --- | ---: | ---: | ---: | ---: |
| Workers | 87 / 112 / 161 | 101 / 119 / 148 | 87 / 110 / 159 | 114 |
| Army | 7 / 32 / 70 | 2 / 33 / 153 | 11 / 25 / 118 | 42 |
| Citizens killed in combat | 11 / 27 / 77 | 8 / 21 / 59 | 6 / 24 / 77 | 27 |
| Soldiers lost | 164 / 185 / 255 | 167 / 196 / 242 | 112 / 173 / 224 | 167 |
| Deposits | 106,274 / 117,170 / 143,988 | 101,231 / 121,592 / 147,569 | 101,841 / 116,515 / 144,094 | 113,064 |
| Military exchange | −3,735 / 3,040 / 8,760 | −3,035 / −105 / 4,890 | −3,560 / 3,120 / 6,685 | +3,040 |
| Deposit advantage after losses | −15,129 / −7,091 / 53,312 | −39,829 / 3,809 / 40,754 | −24,242 / −7,055 / 70,907 | +10,984 |

Deposit advantage is each side's worker deliveries minus list-price
losses of soldiers, workers and support units, then P2 minus P1.
`net_advantage` uses all credited income.
Military exchange is the enemy's soldier losses at list prices
minus our own. None of these counts destroyed buildings or the
future output of a dead worker. Read them alongside remaining
workers, military strength, buildings, age and actual results.

The ten perturbed base games first differed in P2 command receipts
10.2 to 58.2 seconds after the injection. Three sent a gatherer to
a different site, four queued simple bowmen earlier, two changed a
group move and one changed a training order. All ten showed the
world generator diverging after a different order. With extra
world draws only, its state changed at the next recorded tick.
With one such draw, units differed at 2,962,417 ms and the first
different order from either player came at 3,006,739 ms.
The two mechanisms can amplify each other.

## How a good change can look bad

On offset zero the hospital policy lost 26,778 in relative deposit
advantage. Across the 11 pairs the policy gained in six and lost
in five. The mean was +5,971 and the median paired gain was just
36. On the same map the new policy always started one hospital,
compared with 7 to 17 for base. Visits ending at 90% health rose
in eight pairs, tied in one and fell in two. This agrees with the
[direct mechanism on 32 maps](CLASSIC_HOME_HOSPITALS.md).
It supports the change for construction cost and healing. It
does not establish a higher win rate.

## Holding the next roll fixed

At the Copper transition Classic draws a preferred land unit
before it chooses sea and space favorites. One draw selects a
kind and another selects a class, even if there is only one
choice within that kind. The choice affects the standing army,
group composition and [demand for resources](../../data/ai/classic_lua/econ.lua).

In [11 more games](results/classic_roll_favorite.csv) we used the hospital
policy and discarded `n` numbers before those two draws, then
`10 − n` just after them. That puts everyone at draw 13 for
the next decision. The observed padding values line up with the
initial lists at their expected positions. Games that picked the
same unit had identical ticks and events, excluding probe receipts.
Offset 10 also matched the ordinary hospital game with 10 extra
draws. The 11 rows contain three distinct games.

| Copper favorite | Offsets | Workers | Troops | Citizen combat deaths | Military exchange | Deposit advantage |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Horseman | 0, 1, 2, 5 | 143 | 98 | 31 | −3,845 | +38,108 |
| Maceman | 3, 6, 9 | 78 | 12 | 63 | +3,735 | −11,256 |
| Simple Bowman | 4, 7, 8, 10 | 159 | 118 | 15 | −3,560 | +70,907 |

This isolates the initial preference while allowing its consequences
to play out. After a different order, later calls and combat can
diverge again. The ordering here belongs to one map and one
continuation. We need to vary the continuation before prescribing
a unit preference.

## Comparing changes

1. Rerun zero and compare the entire tick and event sequence.
   Reject mismatched settings, openings, seats or scripts.
2. Measure the immediate behavior first, such as paid orders,
   actual healing, time with no defense or metal staffing.
3. When replacing a choice, keep the original draw cost during the
   experiment. Compare the same offsets in both policies. Report
   the weak outcomes and the median as well as the average.
4. Test on fresh maps, alternating seats. Count independent maps,
   keep rolls together within each map and verify close finishes.
   Offsets on a single map share an opening and overlap in the
   numbers they consume. They are a sensitivity test.

For future AI work, a separate stream for a manager such as
recruitment can keep an unrelated chat or scouting decision from
advancing recruitment's stream. A keyed choice per decision and
entity can also isolate unrelated calls inside that manager. Keys
would need stable identities across saves, replays and clients.
Both approaches require measuring the gameplay change. Neither
prevents a new order from changing the shared world. The controlled
choice experiment is usable today without such a migration.

## Reproduction

Run in Bash at the repository root. The frozen runner provides
the data and the duel harness. The two release executables use the
same revision. Only the diagnostic build takes the world-draw
patch, which is tied to this seed's Copper clock. Use one new
process per game. The build assumes the normal toolchain, assets
and Cargo dependencies are installed.

```bash
set -euo pipefail
work=$(mktemp -d)
p=$PWD/tools/classic_ai/pilots/recovery
runner=$work/runner
base=$work/base
scripts=$work/scripts
mkdir -p "$runner" "$base/lib" "$work/src" "$scripts"
git archive e362e762cc data/ai data/db data/lang tools | tar -xf - -C "$runner"
git archive a0f71d8ec4:data/ai/classic_lua | tar -xf - -C "$base"
git show a0f71d8ec4:data/ai/lib/groups.lua >"$base/lib/groups.lua"
git archive 21cd0102dd -- Cargo.toml Cargo.lock crates rust-toolchain.toml .cargo |
    tar -xf - -C "$work/src"
for sub in data src tools docs toolchain; do ln -s "$PWD/$sub" "$work/src/$sub"; done
build_study() {
    (cd "$work/src"
     CARGO_TARGET_DIR="$work/target" cargo build --release --locked -p ee_game --bin ee-sim)
    cp "$work/target/release/ee-sim" "$work/$1"
}
build_study normal
(cd "$work/src" && git apply --no-index --whitespace=error "$p/world-draws.patch")
build_study world

export EE_AI_EXP=deposits,spending
hospital() {
    for module in build civ; do
        git show "ccd7dcb191:data/ai/classic_lua/$module.lua" >"$1/$module.lua"
    done
}
overlay() {
    local tag=$1 count=$2 focus=${3:-all} dir="$scripts/$1"
    mkdir "$dir"
    python3 -I "$p/copper_roll.py" "$base/main.lua" "$dir/main.lua" "$count" --focus "$focus"
    case "$tag" in rngbase*|rngworld*) ;; *) hospital "$dir";; esac
}
run_game() {
    local root=$1 tag=$2 seed=$3 seat=$4 secs=$5 exe=${6:-normal}
    local -a args=()
    if [[ $tag != selfplan ]]; then
        args+=(--candidate "$scripts/$tag" --candidate-seat "$seat")
    fi
    mkdir -p "$root/$tag"
    python3 -I "$runner/tools/classic_ai/local_duel.py" "$root/$tag/$seed" \
        --exe "$work/$exe" --incumbent "$base" --random-civ --seed "$seed" \
        --seconds "$secs" "${args[@]}"
}

mkdir "$scripts/wardsolo"
hospital "$scripts/wardsolo"
for tag in selfplan wardsolo; do run_game "$work/orig" "$tag" 1194 2 9000; done
for label in {00..10} again; do
    n=${label/again/0}
    for arm in base ward; do
        overlay "rng$arm$label" "$n"
        run_game "$work/regular" "rng$arm$label" 1194 2 9000
    done
    overlay "rngworld$label" 0
    EE_STUDY_WORLD_DRAWS=$n run_game "$work/physics" "rngworld$label" 1194 2 9000 world
    if [[ $label != again ]]; then
        overlay "rngland$label" "$n" land
        run_game "$work/regular" "rngland$label" 1194 2 9000
    fi
done
scores() { python3 -I "$p/copper_scores.py" "$@"; }
scores "$work/regular" 1194 --arm base --arm ward:build,civ --repeat \
    --original "$work/orig/selfplan" "$work/orig/wardsolo" >"$work/classic_roll_1194.csv"
scores "$work/physics" 1194 --arm world --world --repeat \
    --original "$work/regular/rngbase00" >"$work/classic_roll_world.csv"
scores "$work/regular" 1194 --arm land:build,civ:land >"$work/classic_roll_favorite.csv"
cmp "$work/regular/rngland10/1194/ticks" "$work/regular/rngward10/1194/ticks"
for file in "$work"/classic_roll_*.csv; do cmp "$file" "docs/Ai/results/${file##*/}"; done
```
