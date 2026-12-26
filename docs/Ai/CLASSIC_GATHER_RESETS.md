# The cost of stopping a gatherer

**A stop can turn a productive job into a series of unfinished trips.**
In 58 matched ten-minute tests, issuing a fresh stop before
repeating the same job cut production from 2,580 to 795 resources.
Issuing only the gather order yielded 2,565. These are deliberately
repeated orders to one worker. They measure the mechanism. A full
economy changes jobs much less often.

## Is Classic doing this?

[Rebalancing](../../data/ai/classic_lua/econ.lua) can take a worker
off a resource with more than enough staff if any other resource is
short. When no better job is available, the idle pass can send that
worker straight back to the same tree or mine.

We checked both seats on [24 starts](results/classic_gather_resets.csv).
47 players reached a Copper or later sample. Player 2 on 2866 was
defeated in Stone. All 47 had at least one repeat and the median
was 91. The first 16 maps use the visible tower range control from
[the sight study](CLASSIC_TOWER_SIGHT.md), and the eight newer maps
use the defaults at 80dd8bc83f. Each starts in Prehistoric and runs
up to 200 game minutes.

* Of 83,929 accepted individual gather orders, 27,932 followed a
  stop on the same update. For 9,177 the last known gathering job
  was on the same target within 12 seconds. That allows for the
  ten-second economy timer and update scheduling.
* In 8,993 repeats the worker made no recorded deposit between the
  two assignments. The usual haul takes much longer than 12 seconds,
  so this alone says little about the cost. One worker on 2857
  repeated the job 60 times in succession and still brought back wood.
* A private observer on 2851 P2 recorded 747 fallback orders to a
  recently assigned tree. At the selection point 703 workers reported
  gathering and 44 moving. Removing just those prints reproduced
  the entire game log and all tick hashes. The observer reads
  remembered tree assignments. It can see a tree assigned just
  before Copper and does not require a matching stop receipt.

[The ledger](../../tools/classic_ai/pilots/recovery/gather_resets.py)
uses accepted single-worker commands. It requires the same player,
worker and resource ID, discards intervening individual jobs and
counts a streak from the second order. Group orders do not identify
all members. An engine-selected new resource can also differ from
the most recent command. The last recorded resource is the worker's
last delivery at the longest streak, not proof of the current target's
type. Without deposit tracing the corresponding fields are blank.

| Playtest | Seat | Stop then gather | Same recent target | Longest streak |
| --- | ---: | ---: | ---: | ---: |
| 2 | 2 | 169 | 42 | 5 |
| 3 | 2 | 163 | 19 | 3 |
| 4 | 2 | 736 | 325 | 24 |
| 4 | 3 | 703 | 127 | 11 |
| 5 | 2 | 317 | 46 | 3 |

The playtest logs lack worker deposits. These orders can occur
without any enemy or evacuation. The counts cannot tell us how
much food or metal the AI lost in a particular playtest.

## Hold the worker and job constant

[The Lua test](../../tools/classic_ai/battles/work_cycles.lua)
uses the same citizen and target in three fresh Bronze starts on
the same terrain. One worker per side gathers for ten minutes.
For timber, start after 15 seconds. For minerals the other four
citizens explore first. At five minutes, stop them and use the
nearest known patch within 60 tiles. Six seats found no stone
in time. They are absent in all three arms.

Every ten seconds, check that the worker is still gathering the
original target and isn't waiting for space. Leave it alone
(`keep`), stop and reissue (`both`), or issue the gather order
alone (`gather`). The [scorer](../../tools/classic_ai/battles/work_cycles.py)
checks the lobby, deployment, resource, timer, accepted commands and
worker deposits against the change in stock. The mean and median
gains in this table are for leaving the worker alone compared with
stopping and restarting it.

| [Matched workers](results/classic_work_cycles.csv) | Left alone | Stop and gather | Gather only | Mean gain | Median gain |
| --- | ---: | ---: | ---: | ---: | ---: |
| Wood, 16 | 1,260 | 720 | 1,260 | 33.8 | 30 |
| Gold, 16 | 540 | 15 | 525 | 32.8 | 30 |
| Iron, 16 | 480 | 30 | 480 | 28.1 | 30 |
| Stone, 10 | 300 | 30 | 300 | 27.0 | 30 |

Every woodcutter benefited. The median first delivery took 110.3
seconds uninterrupted and 174.1 seconds with stops. In the 49 cases
where the worker survived all three arms, 48 improved and one
tied. Total deposits for those survivors were 2,490 uninterrupted,
780 with stops and 2,490 with gather alone. Removing deaths here
is a sensitivity check. All 58 cases count in the main result.

## Reproduce

Use an absolute path to the [PGO simulator](CLASSIC_WEAPON_FACTORS.md)
as `exe`. Set `out` to a new absolute directory. The eight seeds
are 2848–2855. Reuse `--score` to audit existing results. A player
with no eligible Copper sample is omitted from the command survey.

```bash
set -euo pipefail
b=tools/classic_ai/battles
p=tools/classic_ai/pilots/recovery
mkdir -p "$out"
python3 -IB "$b/work_cycles.py" "$out/runs" "$out/cycles.csv" --exe "$exe"
cmp "$out/cycles.csv" docs/Ai/results/classic_work_cycles.csv
python3 -IB "$p/gather_resets.py" /path/to/game-*.log
```

To regenerate the survey, use the `sightNow` games from
[the sight study](CLASSIC_TOWER_SIGHT.md) for 2848–2863. Set
`metal` to that study's `games` path prefix. The eight later
controls use the same alternating seat and zero-draw setup.

```bash
mkdir -p "$out/live/build" "$out/base"
git archive 80dd8bc83f data/ai data/db data/lang tools | tar -xf - -C "$out/live"
ln -s "$PWD/build/data-root" "$out/live/build/"
python3 -IB "$p/copper_roll.py" "$out/live/data/ai/classic_lua/main.lua" "$out/base/main.lua" 0
logs=()
export EE_AI_EXP=deposits,spending
for n in {2848..2871}; do
    seat=$((1+n%2))
    if ((n<2864)); then
        logs+=("${metal}${seat}/rngsightNow00/$n/game.log")
    else
        (cd "$out/live" && python3 -IB tools/classic_ai/local_duel.py "$out/$n" --exe "$exe" \
            --seed "$n" --seconds 12000 --random-civ --candidate "$out/base" --candidate-seat "$seat")
        logs+=("$out/$n/game.log")
    fi
done
python3 -IB "$p/gather_resets.py" "${logs[@]}" > "$out/resets.csv"
cmp "$out/resets.csv" docs/Ai/results/classic_gather_resets.csv
```
