# Keep separate retreats under tower fire

When two guard towers hit two escorts, Classic now keeps both
withdrawals. In the old controller each tower overwrote the entire
group's record. On 2412 seat 2, for instance, soldier 33556628 got
a forced move at 6,112,853 ms. Another tower hit a teammate. At
6,114,905 ms the first soldier got a new attack order, just 2.052
seconds into an eight-second withdrawal. He died in both games.
The fix kept the order in force.

## What changed

Each tower has a rally point behind the supporting gun and an
eight-second timer. A hit can move that soldier to a different
rally point. A hit from the same tower refreshes its post. Expire
a post before processing fresh hits, even at the exact deadline.
A different goal, job or gun ends the withdrawal. An old saved
assignment becomes a single post when it resumes.

A guard already heading back can finish moving without a second
command. A refused order leaves that group of guards available to
fight. Other posts still work. This applies when a close fight has
interrupted the normal barrage. It leaves the gun's target choice
unchanged. See the [siege tests](../../tools/classic_ai/siege_tests.lua)
for simultaneous hits, a second hit on the same soldier, partial
failure, a moving gun and expiry.

## Where it mattered

The [starts](results/classic_crossfire_escorts_in.csv) use Classic in both
seats from Prehistoric. The first 12 were chosen for tower encounters.
The remaining 32 cover both seats on consecutive seeds 2410–2425.
The first four of those maps were part of development. The last
twelve were held out. Each pair compares the same map, civilizations
and candidate seat, with no extra random draws.

The [control log](results/classic_crossfire_escorts_exposures.csv) shows
64 occasions when a move from a second tower followed a withdrawal
from the first within eight seconds, on the same gun and with the
first escort still alive. These involve 48 distinct first escorts
within games. Of those, 13 died within 30 seconds of their first
switch. A withdrawal message identifies the hit soldier, but only
the first member of a move is named on the command receipt. The
`named` flag checks both first members. Do not add casualties from
repeated windows.

In [14 of 44 comparisons](results/classic_crossfire_escorts.csv) a command
changed. The other 30 are still in the input list. Eight changes
had two successive withdrawal messages, three had simultaneous
messages, and three had only one. The last group can include someone
already returning. It needs an accepted changed order from the
affected group and is excluded from the switch count. All fourteen
matched the first soldier to a move.

Follow the original column from the first different order. Include
upgraded units under their new IDs. All windows here ran to the
stated horizon. The first damage column counts hits **from the
original tower on the original escort**. Other casualties include
the entire column. Exchange is the replacement cost of opposing
soldiers killed less that of the column's own military losses.

| Across the 14 affected games | Earlier | Separate posts |
| --- | ---: | ---: |
| First minute, first escort damage | 1,225 | 531 |
| First minute, first escort deaths | 9 | 5 |
| First minute, column deaths | 65 | 55 |
| Five minutes, column deaths | 167 | 143 |
| Five minutes, deaths to towers | 103 | 81 |
| Five minutes, supporting gun deaths | 9 | 9 |
| Five minutes, towers destroyed | 13 | 15 |
| Five minutes, buildings destroyed including towers | 27 | 41 |
| Five minutes, enemy citizens killed | 80 | 97 |
| Five minutes, military exchange | −4,100 | +185 |

The held-out set changed four orders in 24 pairs. Five-minute
losses fell from 29 to 22 and buildings destroyed rose from 12 to
15. Across all fourteen, average column deaths fell by 1.71 and
the median change was zero. One column accounted for 17 of the
24 lives saved. Five-minute exchange improved in eight games,
worsened in five and tied once. Mean gain was 306, median 10.
The [staged battles](CLASSIC_CROSSFIRE.md) separately test this
order under matched pressure with and without repairs.

The later results are mixed. At the common end sample, the
candidate averaged 0.57 extra citizen deaths (median zero), 95
more deliveries by value (median 12), and 3.14 more soldiers
(median 3.5). The resource advantage including military exchange
rose by 389 on average (median 250). Military exchange alone
fell by 803 on average (median −122.5). One map, 2412, accounted
for −11,530 of the combined −11,240. One unfinished game became
a win. No other result changed within the 9,000 second limit.
Keep the order correction and recheck the trade with matched
random draws at the first decision. These results do not give
a win rate.

## Replay

Use the game data and tools from `3559de1051` as the benchmark.
Set `report` to the checkout with this report, `sim` to the
simulation executable and `out` to a fresh absolute directory.
The original runs used the same PGO simulator for both players.
Run the following in the benchmark directory.

```bash
set -euo pipefail
export EE_AI_EXP=deposits,spending
p="$report/tools/classic_ai/pilots/recovery"
inputs="$report/docs/Ai/results/classic_crossfire_escorts_in.csv"
arms="$out/arms"
banks=("$out/seat1" "$out/seat2")
mkdir -p "$arms"/rng{home,splitPosts}00 "${banks[@]}"
python3 -IB "$p/copper_roll.py" data/ai/classic_lua/main.lua "$arms/rnghome00/main.lua" 0
cp "$arms/rnghome00/main.lua" "$arms/rngsplitPosts00/"
patch -s -F0 -o "$arms/rngsplitPosts00/siege.lua" data/ai/classic_lua/siege.lua \
    < "$p/escort_trials/splitPosts.patch"
while IFS=, read -r seed seat offset; do
    for tag in rnghome00 rngsplitPosts00; do
        python3 -IB tools/classic_ai/local_duel.py "$out/seat$seat/$tag/$seed" \
            --exe "$sim" --seed "$seed" --random-civ --candidate-seat "$seat" \
            --seconds 9000 --candidate "$arms/$tag"
    done
done < <(tail -n +2 "$inputs")
python3 -IB "$p/copper_counterfire.py" "${banks[@]}" "$inputs" "$out/games.csv" \
    --baseline home --trial splitPosts --modules siege.lua
python3 -IB "$p/overlapping_fire.py" "$out/games.csv" "${banks[@]}" \
    --exposures > "$out/switches.csv"
python3 -IB "$p/overlapping_fire.py" "$out/games.csv" "${banks[@]}" > "$out/fights.csv"
python3 -IB "$p/column_effects.py" "$out/results.csv" --withdrawals \
    --pair "$out/games.csv" "$out/fights.csv"
```

The exposure table lists every qualifying pair of orders in the
reference. The decision table gives trial minus reference, with
the original values also present for the first escort, supporting
gun and first tower. It uses half-open intervals of 30, 60 and
300 seconds after the first changed order.
