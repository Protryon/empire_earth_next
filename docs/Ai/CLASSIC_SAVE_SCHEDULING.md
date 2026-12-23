# Why a Classic army could change orders after loading

**Seed 359 used to diverge on the third communication tick after
loading.** Starting with `4d3fd68cf4`, the same save point replayed
all 105 checks through 131 minutes. The fix keeps the class records
the player has already looked up in the existing Lua memory. It
requires no change to the simulator's save format.

## Two ways to change which group moves next

The [fishing comparison](CLASSIC_TERRITORY_RELEASE.md#isolating-the-fishing-change)
identified three games in which army commands differed before
Imperial. These were fresh games, with different scripts. Separately,
one of the three failed a reload **with identical scripts**. We
tested the two effects independently.

Classic processes up to eight military groups per strategy update,
starting where the previous update stopped. It always processes the
first group. Before each additional group it compares work already
charged, less the cost of refreshing the technology tree, with 55%
of its 2,000,000 instruction allowance. If it passes 1,100,000,
the remaining groups wait until the next update. An earlier stop can
change the order in which groups act for many updates after that.

### Changing the script

We logged the next group index and the reason for each early stop
with the [group trace](../../tools/classic_ai/pilots/territory/group_cursor.patch).
Here are the first different scheduling decisions between `fa6260092d`
and `087a0d716f` in the first seat. Neither side deducted technology
setup work in these three updates.

| Map | Game ms | Available groups | Processed before | Processed after | Unchanged trace length per version |
| --- | ---: | ---: | ---: | ---: | ---: |
| 347 | 6,941,348 | 8 | 7 | 8 | 8,404 |
| 355 | 7,187,588 | 6 | 4 | 5 | 8,790 |
| 359 | 7,772,408 | 11 | 4 | 6 | 9,211 |

The last column compares each instrumented run to **its own**
unmodified version up to the chosen cutoff. All communication ticks
and game and AI events matched, excluding profiling and the added
trace. On 347, the earlier version stopped at 1,101,457. Both
versions processed all eight groups on the next update, starting at
different indices. The first different attack came at 7,102,430 ms,
over two minutes after they first disagreed about the next group.
This explains why a late checkpoint replay can reproduce identical
orders yet miss an earlier scheduling change.

### Loading the same script

We requested a save at 7,770,000 ms on 359. The engine saved at
7,770,641. Both original script versions matched the first two
communication ticks after loading, then differed in random state,
world checksum and units at 7,773,206. Neither failed replay was
used as a control.

The Lua VM had cached class records for the life of the game and
lost them on reload. A call to [`ai.class`](../../crates/ee_sim/src/ai/units_more.rs)
costs [300 units of work](../../crates/ee_sim/src/ai/units_bind.rs)
before the Lua code around it. A diagnostic load saw 18 class misses
at 7,771,382 ms and 37 more at 7,772,408. The second batch alone
cost at least 11,100. The separate technology refresh allowance
was zero on that update.

| At 7,772,408 ms | Groups processed uninterrupted | After a cold load | With the 37 records already looked up |
| --- | ---: | ---: | ---: |
| Before fishing change | 4 | 2 | 4 |
| After fishing change | 6 | 4 | 6 |

As a diagnostic, we looked up those same 37 names one update earlier
on the loaded position. Both traces then matched their respective
uninterrupted games for all 105 ticks, including the original
stop at 1,114,839 or 1,108,559 work units. The shipped code needs
no list of names and makes no speculative queries.

## What the fix saves

[`resource.lua`](../../data/ai/classic_lua/resource.lua) keeps the
class table in each player's existing memory. [`main.lua`](../../data/ai/classic_lua/main.lua)
binds it for strategy updates and for the finer combat updates,
which can run first after a load. Live unit records, site searches
and other per-step values still expire. Previously unseen classes
still cost the ordinary amount. An older save with no table starts
empty, so the change cannot reconstruct which classes had already
been read in that game.

Changing only the class handling on 359 produced these results.
The first row applies the same fix to the version before the
fishing change. Counts of matching events omit profile and save
messages. Each run used the same unchanged opponent.

| Script | Fresh ticks matched | Fresh events matched | Reload ticks matched | Save before, bytes | Save after, bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Before fishing change | 9,211 | 53,326 | 105 of 105 | 697,510 | 704,776 |
| After fishing change | 9,211 | 53,280 | 105 of 105 | 697,439 | 704,778 |

The first player's serialized Lua memory grew from 54,960 to
157,724 bytes. In the latter game the compressed file grew by
7,339 bytes, about 1.05%. The [Lua regression](../../tools/classic_ai/strategy/budget_tests.lua)
puts the first group exactly on the cutoff so that one extra
class lookup changes the next group. It also checks unseen names,
independent player tables and expiry of live unit records.

## Longer replays

We chose late saves on the four maps with changed fishing or army
behavior, both maps with costly repairs, and another map with
repeated repairs after a gate took damage. Each test changed one
seat against Classic in `80fcb09bd5`. The checks cover the entire
remaining game through defeat or minute 150.

| Map | Changed seat | Requested ms | Saved ms | End ms | Matching ticks | Matching commands |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 345 | 2 | 8,310,000 | 8,310,146 | 9,000,131 | 807 | 2,193 |
| 347 | 1 | 6,900,000 | 6,900,251 | 7,980,116 | 1,263 | 2,692 |
| 349 | 2 | 8,400,000 | 8,400,776 | 9,000,131 | 701 | 3,182 |
| 350 | 2 | 7,170,000 | 7,170,431 | 9,000,131 | 2,140 | 4,943 |
| 352 | 2 | 7,800,000 | 7,800,566 | 9,000,131 | 1,403 | 4,145 |
| 355 | 1 | 7,170,000 | 7,170,431 | 9,000,131 | 2,140 | 13,802 |
| 359 | 1 | 7,770,000 | 7,770,641 | 9,000,131 | 1,438 | 7,386 |

All **9,892 communication ticks** matched. We checked the actual
save time, both players' script names and serialized memory hashes,
the final outcome and the tick sequence. The input counter restarts
at load, and the world checksum includes it. We subtracted the
counter at save time from both fields in the uninterrupted trace,
then compared each field from the next tick onward. In addition,
all **38,343 command receipts** matched line by line. These are
the `next.cmd` lines for both players strictly after the actual
save time. They include accepted and rejected commands.

These tests address the specific scheduling failure. They cannot
rule out other causes of differences on untested positions.

### Both players on the fixed scripts

Two additional 60-minute games used the worker trace executable
and the updated AI on both sides. We verified each reload from
minute 45 to minute 60. On 352 the 1,057 ticks and 1,848 commands
matched. On the second playtest setup, 1627443, the 1,057 ticks
and 1,572 commands matched. In these nine checks together, all
12,006 ticks and 41,763 command receipts matched. We exclude the
shorter 359 diagnostics from this total because their timelines
overlap the long runs.

### Uninterrupted games

Finally, we ran all 16 [release maps](CLASSIC_TERRITORY_RELEASE.md)
from Prehistoric with `4d3fd68cf4` in one starting position and
then the other. The opponent and game data stayed fixed. Against
`087a0d716f` the 32 games matched all 305,976 communication ticks
and 2,065,504 game and AI events after excluding profiling and save
messages. The regenerated [64 rows](results/classic_territory_release.csv)
matched byte for byte. This is a check for unintended changes in
play. The two sets of results describe the same games and should
not be pooled as separate evidence of strength.

## Reproducing the check

Use the [frozen duel tools and script setup](CLASSIC_FISHING_UPGRADES.md#reproducing-the-reports)
with the `33962617ba` Linux executable, the usual Classic manifest,
Low resources and `EE_AI_EXP=deposits,spending`. The example assumes
`trial`, `base`, `tower`, `fleet`, `scripts` and `exe` from that setup.
Make a clean directory for the fixed scripts.

```bash
mkdir "$trial/cache"
git archive 4d3fd68cf4 data/ai/classic_lua | tar -x -C "$trial/cache" --strip-components=2
fixed="$trial/cache/classic_lua"
lua tools/classic_ai/strategy/budget_tests.lua
args=(--seed 359 --candidate-seat 1 --seconds 7860 --random-civ --exe "$exe"
      --incumbent "$base" --verify-save-at-ms 7770000)
python3 -I "$scripts/local_duel.py" "$trial/fixed-359" "${args[@]}" --candidate "$fixed"
```

To reproduce the failure, run the same command with `"$fleet"` in
place of `"$fixed"` and a fresh output path. Expect the reload check
to fail with `(9106, 2, ['rng', 'oos', 'units'])`. The second number
is the zero-based index in the resumed game. The earlier version
uses `"$tower"`. To test just the class change there, copy that
directory and apply the changes to the two Lua files in `4d3fd68cf4`.

To log each scheduling decision on fresh starts, give only the
candidate a private copy of the group module. The two resulting
traces per seed contain `audit.cursor` and `audit.break` for seat one.

```bash
patches="$PWD/tools/classic_ai/pilots/territory"
for label in before after
do
    overlay="$trial/trace-$label"
    source_ai="$tower"
    if [ "$label" = after ]; then source_ai="$fleet"; fi
    mkdir -p "$overlay/lib"
    cp "$source_ai"/*.lua "$overlay/"
    cp "$trial/tools-root/data/ai/lib/groups.lua" "$overlay/lib/"
    (cd "$overlay" && git apply --no-index "$patches/group_cursor.patch")
    for row in 347/7170 355/7500 359/7860
    do
        seed=${row%/*}
        python3 -I "$scripts/local_duel.py" "$trial/$label-$seed" \
            --candidate-seat 1 --exe "$exe" --seed "$seed" --seconds "${row#*/}" \
            --random-civ --incumbent "$base" --candidate "$overlay"
    done
done
```

For the longer tests, replace `--seconds 7860` with `--seconds 9000`
and use the corresponding seed, changed seat and requested time
in the table. Keep the control on `base`. Run the other 25 games
without a checkpoint. To regenerate the table in the
[release report](CLASSIC_TERRITORY_RELEASE.md#reproduction), substitute
`fixed` for `fleet` in both simulator calls and keep the policy
label `fleet` when writing the CSV.

To check both updated players at once, switch `exe` to the
`584845b47a` build with the extra worker trace. The second game
uses the [second playtest's setup](CLASSIC_WORKER_TESTS.md#the-second-playtest-setup-with-the-selected-scripts).
Both seats are computer-controlled.

```bash
args=(--incumbent "$fixed" --seconds 3600 --verify-save-at-ms 2700000 --exe "$exe")
python3 -I "$scripts/local_duel.py" "$trial/both-352" "${args[@]}" --seed 352 --random-civ
python3 -I "$scripts/local_duel.py" "$trial/both-1627443" "${args[@]}" \
    --seed 1627443 --opponent-civ "Byzantine Rome" --resources high --local-player-limits
```
