# Where Classic hires replacement citizens

When raiders camp at the capital, a new citizen can be attacked on
the way out. In the [mine defense study](CLASSIC_MINE_RESERVES.md)
one town kept paying for replacements, and none of its last 82
arrivals delivered a load. The [earlier exit tests](CLASSIC_WORKER_ARRIVALS.md)
showed the cost of waiting for a safer building. A town can lose
its workforce while its only usable center sits idle.

Classic now checks for a spare **idle** center from Bronze onward.
If three idle centers can train two citizens, for example, Classic
will switch an exposed order to the third center if it has no visible
armed enemy within eight tiles of its center. It considers the last
chosen building first, then the others in reverse order. Alternatives
are tried in the usual building ID order. The same request, budget and
training count apply. Complete rounds, larger orders, busy queues and
a town with no clear alternative keep the usual order. This applies to
ordinary land games using job-based hiring. The rule leaves military
production, work assignments and existing workers alone.

## Can the AI predict whether an exit will still be dangerous?

I replayed the original decisions on twenty Low openings with both
players running the scripts at `5fcd0c5805`. I recorded all the
idle centers when there were more of them than hires. The AI made
the original purchases. A second observation checked the same sites
after 26 seconds, near the time a new worker could step out, and
again after 60 seconds. All twenty replays reproduced every simulation
tick and every original log line. No outcome information enters the AI.

There were [2,573 candidate centers](results/classic_hiring_forecasts.csv)
across 456 batches and 765 hires. The following [possible swaps](results/classic_hiring_switches.csv)
pair each exposed selection with one unused alternative. The signals
can select different cases and have overlapping observations. Count
a location as risky if an armed enemy is visible nearby or the center
is gone. Each row excludes revisits beyond the end of the game.

| Signal at the time of payment | Revisit | Pairs | Original risky | Alternative risky | Better | Same | Worse |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Visible armed enemy within eight tiles | 26 s | 50 | 43 | 3 | 40 | 10 | 0 |
| Hit within ten tiles in the preceding 30 seconds | 26 s | 74 | 24 | 18 | 18 | 44 | 12 |
| Either | 26 s | 79 | 35 | 5 | 32 | 45 | 2 |
| Visible enemy | 60 s | 46 | 35 | 7 | 28 | 18 | 0 |
| Recent hit | 60 s | 70 | 22 | 22 | 14 | 42 | 14 |
| Either | 60 s | 74 | 28 | 10 | 22 | 48 | 4 |

The median first revisit was 26.676 seconds. Of the 43 risky originals
in the first row, 42 still had a visible threat and one was gone.
Counting a recent hit alone gave as many switches in the wrong direction
as in the right direction at one minute. The visible signal worked
well enough to test on its own. These comparisons measure exposure on
one unchanged timeline. They do not tell us whether a citizen would
have survived or where the enemy would have gone after a different choice.

## What happened to the new workers?

The main comparison, `steadyFree`, runs both seats on seeds 1956, 1961
and 1971 through 1978 from Prehistoric. The tested seat already has
the [single defender rule](CLASSIC_MINE_RESERVES.md#what-changed-with-the-later-ai)
from `1b44254261`. The opponent stays at `5fcd0c5805`. Both AIs use
the same map and civilization draws within a pair. The resource
setting is Low and the time limit is 150 game minutes.

Nine pairs changed an order. The [first changed steps](results/classic_hiring_orders.csv)
show 41 accepted hires in each arm, each with zero units ahead in
line. The number ordered at an exposed center fell from nine to zero.
Five of the new choices still had a recent warning.

For each changed pair, a passive replay recorded new citizen IDs,
their locations, and every positive delivery through the last common
sample. These [worker histories](results/classic_hiring_workers.csv)
include citizens from orders already in progress. A worker can be alive
without having delivered at cutoff. The [summary](results/classic_hiring_arrivals.csv)
includes whole-game totals and columns beginning with `new_` for
arrivals observed from the first changed decision.

| Across the nine affected pairs | Usual order | Prefer a clear idle center |
| --- | ---: | ---: |
| Newly observed workers | 503 | 437 |
| Armed enemy nearby on arrival | 127 | 43 |
| Died on the map before delivering | 164 | 86 |
| Delivered at least once | 272 | 328 |
| Delivered resources | 30,003 | 36,036 |
| Observed for a full minute | 463 | 435 |
| Died on the map in that minute | 61 | 21 |

First-minute mortality fell from 13.2% to 4.8%. One siege on 1976
accounted for 24 of the 40 fewer early deaths. The median affected
pair had one fewer early death and five more workers who delivered.
Among workers who delivered, the median delay went from 166.7 to
171.9 seconds. The gain came from more workers eventually making a
delivery. It is possible to avoid a poor exit and still get a long walk.

## Both economies and the cost of combat

In [the nine affected pairs](results/classic_hiring_work.csv), one
game ended within five minutes of the decision. One more had less
than fifteen minutes left. Over eight full five-minute
[combat windows](results/classic_hiring_combat.csv), Classic lost
51 fewer citizens to enemy action. Over seven full fifteen-minute
windows, it lost 115 fewer. No pair with a full window had a higher
citizen toll at either horizon. At one minute, across all nine,
three more died.

The [economy windows](results/classic_hiring_windows.csv) use
30-second samples starting immediately before the decision and
include refunds. Over the seven complete fifteen-minute windows,
the change added 7,585 credits and 98 land workers. Six pairs
earned more. The median gain was 916 credits. The army was smaller
by 18 units and the military exchange was 5,060 worse.

These are [totals across all 20 pairs](results/classic_hiring_games.csv)
at each pair's last shared sample. Losses use listed replacement
prices. Military exchange subtracts our military losses from the
opponent's. The net lead starts with actual deliveries, subtracts
the cost of lost military units, workers and support units on each
side and compares the balances.

| Metric | Usual order | Prefer a clear idle center | Change |
| --- | ---: | ---: | ---: |
| Land citizens killed in combat | 2,124 | 2,038 | −86 |
| Enemy land citizens killed in combat | 2,164 | 2,229 | +65 |
| Land workers | 2,367 | 2,389 | +22 |
| Troops | 1,275 | 1,158 | −117 |
| Deliveries | 2,177,972 | 2,189,943 | +11,971 |
| Opposing deliveries | 2,166,842 | 2,159,339 | −7,503 |
| Military exchange | −365 | −3,520 | −3,155 |
| Net lead | 13,565 | 35,434 | +21,869 |

The average pair gained 599 deliveries and 1,093 in net lead.
The median change on both measures was zero. Eleven openings never
changed orders. Dropping one map at a time, both seats together,
left 2,988 to 20,304 more deliveries and 14 to 180 fewer land
citizens killed. It also left 59 to 122 fewer troops. The
[map effects](results/classic_hiring_effects.csv) include the
average change per pair after those exclusions. A positive resource
lead does not settle whether the army was strong enough.

* On 1975 the first seat lost 88 extra workers. In the second seat
  the army fell behind by 59 units. A separate test found a long
  queue of culverins in a single siege factory.
* On 1973 the first seat finished with 41 fewer troops. A 48-unit
  attack had left before hiring changed at 142m01s. Cavalry archers
  killed 20 pikemen in the last five minutes in the changed game.
  Both armies called off that attack.
* On 1976 the first seat survived to the limit with 36 workers and
  no troops. In the control it lost. Three wins, three losses and
  fourteen unfinished games became three wins, two losses and
  fifteen unfinished games.

The choice of center is useful when it reduces exposure without
holding back a purchase. There is no evidence here of a higher win
rate. The shortage of troops and the loss of the first seat on
1977 still need separate attention.

## Other rules

A warning about a recent hit also led to earlier changes. `steadyClear`
used recent hits or visible enemies on tied queues. Over ten complete
15-minute windows it gained just 395 credits and lost eight additional
land citizens. `steadyVisible` used visible enemies alone, even when
the whole group would be used before distributing any extra hires.
It changed the same nine openings as `steadyFree`. Keeping complete
rounds intact changed the later course of three games, on 1971, 1976
and 1977. All other tick histories matched between these two choices.

`gateFour` and `guardFour` could also delay purchases at an overrun
center. Only two of those four selected games changed under each
rule. The net economic lead rose by 2,191 and 561 respectively,
but citizen deaths rose by 29 and 13. Neither gate is enabled.

In the first [decision repeats](results/classic_hiring_draws.csv),
the warning or visibility rule on the earlier AI gained an average
of 1,306 deliveries across 16 comparisons but lost 884 at the median.
The four draws on 1956 alone gave it 36,349 extra deliveries. The
other three maps together lost 15,461. Draws on one opening share
the same prior game. The forecast, worker and battle checks above
help distinguish the immediate effect from the course of the match.

## Reproduce the checks

Use the [reserve replay setup](CLASSIC_MINE_RESERVES.md#replay)
at `5fcd0c5805` with the same PGO executable, whose SHA-256 starts
with `c43b19697b56`. Run the setup through the definition of
`run_reserve_game` in a new directory. Stop before its first game.
Keep the same shell variables. The following adds the hiring policies
and runs the main comparison and the passive observers. Only the
tested seat gets the replacement modules.

```bash
make_variant source clearHire
make_variant source gateHire
make_variant source visibleHire
make_variant oreSlot guardHire
make_variant oreSlot clearIdle
make_variant oreSingle clearSingle
make_variant oreSingle visibleSingle
make_variant oreSingle visibleFree
for tag in oreSingle clearHire gateHire visibleHire guardHire clearIdle \
    clearSingle visibleSingle visibleFree; do
    stage_units "$tag"
done
banks=("$out/seat1" "$out/seat2")
python3 -IB "$p/center_exits.py" "$arc" --prepare "$arms"
python3 -IB "$p/center_forecast.py" "$arc" --prepare "$arms"

printf 'seed,seat,offset\n' > "$out/starts.csv"
for seed in 1956 1961 {1971..1978}; do
    for seat in 1 2; do
        printf '%s,%s,0\n' "$seed" "$seat" >> "$out/starts.csv"
        for arm in home homeOutlook clearHire oreSingle visibleFree; do
            run_reserve_game "rng${arm}00" "$seat" "$seed"
        done
    done
done
python3 -IB "$p/copper_counterfire.py" "${banks[@]}" \
    "$out/starts.csv" "$out/steadyFree.csv" --baseline oreSingle --trial visibleFree \
    --modules units.lua --replace-units --effects "$out/effects.csv"
python3 -IB "$p/playtest_economy.py" matched "${banks[@]}" \
    "$out/steadyFree.csv" "$out/work.csv"
python3 -IB "$p/counter_pressure.py" "${banks[@]}" \
    "$out/steadyFree.csv" "$out/combat.csv"
python3 -IB "$p/copper_counterfire.py" "${banks[@]}" \
    "$out/starts.csv" "$out/clearLatest.csv" --baseline home --trial clearHire --modules units.lua
python3 -IB "$p/center_forecast.py" "$arc" --games "$out/clearLatest.csv" \
    --banks "${banks[@]}" --score "$out/forecast.csv"

python3 -IB - "$out/steadyFree.csv" > "$out/changed" <<'PY'
import csv, sys
with open(sys.argv[1]) as f:
    for row in csv.DictReader(f):
        if row["order_ms"]:
            print(row["seed"], row["seat"], row["order_ms"])
PY
while read -r seed seat ms; do
    for arm in oreSingle visibleFree; do
        run_reserve_game "rng${arm}Exit00" "$seat" "$seed"
    done
done < "$out/changed"
python3 -IB "$p/center_exits.py" "$arc" --games "$out/steadyFree.csv" \
    --banks "${banks[@]}" --score "$out/arrivals.csv"
```

The `panel` column identifies the comparison. The `Four` panels,
`combinedIdle`, `combinedSingle`, `singleClear` and `singleVisible`
use the first seat on 1956, 1977, 1971 and 1961. The `Latest` and
`steady` panels include both seats on the ten maps above. These
comparisons reuse games. Do not count repeated rows across panels as
additional evidence. Use both policies named in the panel and the
same `--modules units.lua` comparison, adding `--replace-units` when
both policies replace that module. The `fiveGame` panels use the
[High playtest setup](CLASSIC_BRONZE_MATERIALS.md) on 336257649 in
both seats. These six comparisons made no change to game orders.
Keep the original private log outside the repository.

For the earlier `clearDraws` repeats, use the four first-seat
pairs from `clearFour`. Run `decision_rolls.py` with the games
file, both banks and `--prepare "$arms"`. Run the resulting
`rng<POLICY>At<MS>R<N>00` arms on their own seed and seat, with
`N` equal to 1, 5 and 10 extra AI draws just before the changed
decision. Use the same command with `--score "$out/draws.csv"` in
place of `--prepare`. The scorer includes the original zero-draw
pair and checks the history through the intervention and the first
changed order. The worker observers independently require identical
ticks and log lines after removing only their own records.
