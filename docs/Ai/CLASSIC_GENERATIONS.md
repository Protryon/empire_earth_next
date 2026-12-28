# Classic against the first campaign version

The Classic Lua scripts at the [first campaign plan](https://github.com/Protryon/empire_earth_next/commit/7901a983cd)
on December 19 played against `e4e70abf2b` from December 27. On eight
new maps with both seat orders **current Classic won nine games, lost
none and had seven unfinished at 150 minutes**. The first win took
67 minutes. Five of the nine wins came before minute 100.

One longer game ran into the old militia's instruction limit, so we
stopped the common comparison at 150 minutes. Of the 15 games which
could be followed to four hours or a decision, 12 ended in a current
Classic victory and three reached the limit. Two of the timeouts
favored the old policy by a wide margin.

## Same start, both seats

A seat holds its starting position, civilization, bonuses and resources
when the policies trade places. The old and new scripts run on the same
Rust simulator and database. This measures the difference in Lua policy.
It says nothing about the speed or behavior of an older executable.
We used standard Classic privileges for both players, with Medium difficulty,
44 physics steps per second, balanced personalities, no cheat sets, `sees_all=1` and `fills_garrison=1`. The map is
Small Continental starting in Prehistoric. Even seeds used High
resources, odd seeds Low. No policy received a handpicked civilization.

| Cutoff | Games | Current wins | Old wins | Unfinished | Net excluding added wood, mean / median |
|---|---:|---:|---:|---:|---:|
| [60 minutes](results/classic_generations_60.csv) | 16 | 0 | 0 | 16 | +5,888 / +6,457 |
| [150 minutes](results/classic_generations_150.csv) | 16 | 9 | 0 | 7 | +29,409 / +40,471 |
| [180 minutes, seven complete maps](results/classic_generations_180.csv) | 14 | 10 | 0 | 4 | +32,379 / +40,941 |
| [240 minutes, same seven maps](results/classic_generations_240.csv) | 14 | 11 | 0 | 3 | +39,612 / +46,172 |

The last two rows omit both seats of 3044. Including the clean win
from seat one on that map gives the 15-game result above. Each row
uses the latest regular sample by the cutoff or game end. Read
`result_at_cutoff` for decisions by that time. `result` includes later
wins through the actual limit of that run. A timeout counts as unfinished
even when one side has lost every building.

At 150 minutes the [net lead after excluding added wood](CLASSIC_STOCKPILES.md)
was positive on 13 of 16 seats. Averaging both seats per map gives six
positive maps of eight, with a median lead of 36,210. Excluding **every**
wood deposit on both sides still gives +29,456 on average and +31,825
at the median. Excluding growth in all five stocks gives +25,053 /
+35,093. These are eight independent starts. A second seat is a check on
the matchup and does not double the number of maps.

## How the opening changed

All 16 games were still running at one hour. The comparison at that
time is less affected by mopping up a defeated town. The raid tally
uses the same `army.raid sent=` messages in both versions. It excludes
other attacks, and a launch does not establish that the raiders arrived.

| Per game at 60 minutes | December 19 | December 27 |
|---|---:|---:|
| Reached Copper | 7 of 16 | 13 of 16 |
| Land workers | 81.8 | 106.4 |
| Military units | 23.5 | 36.7 |
| Raid launches | 0.4 | 5.9 |
| Land citizens killed in combat | 28.1 | 8.0 |
| Military units lost | 22.0 | 35.2 |
| Deposits | 18,124 | 22,947 |
| Food delivered | 7,326 | 10,732 |
| Gold delivered | 2,448 | 2,103 |
| Iron delivered | 1,909 | 3,001 |
| Wood delivered | 5,431 | 5,856 |
| Wood paid out | 4,774 | 5,825 |
| Wood left in stock | 1,436 | 713 |

Current Classic lost 813 more in military replacement cost per game
through minute 60. By minute 150 the average raw deficit was 80.
[Relative exchange](CLASSIC_EXCHANGE.md) using deposits less added
wood stock moved from −406 to +2,336. By then current Classic had
lost 28 land citizens in combat per game compared with 143. Early
pressure and protecting workers both matter to the comparison.

The old AI began gathering gold sooner. In the half-minute samples,
the mean first positive `gather_gold` was at minute 6.5 against 23.0.
Its average gold stock at minute 60 was 1,084 against 765, while gold
spent was nearly level at 1,404 against 1,387. A closer look at 3046
showed an important difference in what those resources bought. During
Stone, the old seat bought 74 Slingers and six Spearmen. The current
seat bought 54 Spearmen and no Slingers. Count accepted training orders
between each seat's first Stone and Copper samples. The Slinger line
cost the old player 2,220 gold in the Stone spending reports. On 3042
the old army bought 11 Slingers and 32 Spearmen. Neither result by
itself establishes that a specific mixture is best.

## Four games that went longer

We verified 12,650 checks in the original prefix of each replay.
The signs in the final column are from the current policy's perspective.

| Map | Current seat | Four-hour outcome | Current / old army | Net excluding added wood |
|---|---:|---|---:|---:|
| 3042 | 2 | Unfinished | 92 / 94 | −80,216 |
| 3043 | 2 | Victory at 220 minutes | 351 / 0 | +133,774 |
| 3046 | 1 | Unfinished | 10 / 51 | −94,358 |
| 3047 | 1 | Unfinished | 84 / 9 | +79,801 |

On 3042 and 3046 the old player pulled two epochs ahead. Its lead
survives excluding every wood delivery, at 68,653 and 71,438. Both
games warrant replaying the opening. On 3047 the old player had no
buildings and no land workers. Its last economic unit was a fishing
boat. The log still showed combat at the cutoff.

### What kept 3047 alive

The [method review](CLASSIC_METHOD_REVIEW.md) raised the possibility
that Classic could not finish a player with a single fishing boat. We
replayed 3047 through the decision on December 28. The four-hour table
above stays as measured. The nine enemy soldiers in its army column
were **four galleons and five frigates**. The last two buildings fell
during the final 30 seconds before the cutoff. The last galleon sank
at (27,76) at 14,582,084 ms to a Good Hope frigate. Classic won at
14,582,426 ms, **243 minutes 2 seconds**, with the fishing boat still
alive. Naval citizens are excluded from the
[recovery test](../../crates/ee_sim/src/units/players/game_over.rs).
This case gives no reason to hunt down fishing boats or force a player
to resign.

The extended game reproduced all 16,860 original simulation checks and
the complete game log through the old cutoff, including 167,065 AI
events and 71,060 commands. Reloading at the four-hour mark reproduced
the remaining 213 checks and the orders through victory.

On 3044 seat two the old AI logged four `budget_exceeded` errors in
`militia.lua`, the first at 9,943,367 ms in its micro callback. We
replayed both seats to 9,000 seconds with the original budget. The
clean runs matched all 10,310 and 10,544 recorded checks respectively
against the corresponding longer prefixes. Current Classic won in
seat one at 146.7 minutes. In the reverse seat it was behind 21,130
after the stock adjustment at minute 150. No result after the error
counts.

## Replay

Use the [same PGO simulator and data](CLASSIC_FRESH_STRATEGY.md#replay)
as the strategy panel. Use a disk directory for the experiment and
set `runs`, `exe` and `data` to absolute paths. The matched modules
for each version include its own `lib/groups.lua`. The old policy's
other shared dependencies (`navy`, `tactics` and `units`) have the
same executable contents. Only the Classic namespace changes when
loading the other seat.

```sh
export EE_AI_EXP=deposits,spending
classic_modules() {
    mkdir -p "$2/lib"
    git archive "$1" data/ai/classic_lua | tar -x -C "$2" --strip-components=3
    git show "$1:data/ai/lib/groups.lua" > "$2/lib/groups.lua"
}
classic_modules 7901a983cd "$runs/then"
classic_modules e4e70abf2b "$runs/now"
classic_game() {
    preset=low
    if [ $(( $1 % 2 )) -eq 0 ]; then preset=high; fi
    python3 -IB tools/classic_ai/local_duel.py "$runs/$1/$2-$3" \
        --exe "$exe" --data "$data" --seed "$1" --seconds "$4" \
        --resources "$preset" --random-civ --candidate-seat "$2" \
        --incumbent "$runs/then" --candidate "$runs/now"
}
for seed in 3040 3041 3042 3043 3045 3046 3047; do
    for seat in 1 2; do classic_game "$seed" "$seat" camptoday 10800; done
done
for seat in 1 2; do classic_game 3044 "$seat" camp150 9000; done
classic_game 3042 2 camplong 14400
classic_game 3043 2 camplong 14400
classic_game 3046 1 camplong 14400
classic_game 3047 1 camplong 14400
```

For the follow-up, keep the original PGO binary and data, including
the shared libraries used on December 27. For an exact reconstruction
use the original runner and script staging from that comparison.

```sh
python3 -IB tools/classic_ai/local_duel.py "$runs/3047/1-close" \
    --exe "$exe" --data "$data" --seed 3047 --seconds 18000 \
    --resources low --random-civ --candidate-seat 1 \
    --incumbent "$runs/then" --candidate "$runs/now" \
    --verify-save-at-ms 14400000
```

The [scorer](../../tools/classic_ai/pilots/recovery/classic_generations.py)
verifies the swap, opening state, civilizations and configuration.
Pass the original label and, for the longer set, `--longer camplong`.
For the 60- and 150-minute tables use `--at-seconds 3600` or
`--at-seconds 9000` in separate calls for the two labels and concatenate
with one header.

```sh
python3 -IB tools/classic_ai/pilots/recovery/classic_generations.py \
    "$runs" "$runs/four-hours.csv" --label camptoday --longer camplong \
    --seeds 3040 3041 3042 3043 3045 3046 3047
```
