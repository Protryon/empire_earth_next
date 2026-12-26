# A second settlement at an empty berry patch

In [game five](CLASSIC_GAME_5.md), the player saw an empty food
patch with a settlement nearby. The playtest log did not identify
the building used for each delivery. We repeated the opening with
Classic in both seats and tracked berry orders through construction
and delivery. The replay uncovered a case where Classic built
**two** settlements for one empty patch. The human game and these
AI games have different orders.

## Why Classic paid twice

The placement check looked for food storage within three tiles of
the bush. A builder could find a site up to five tiles away. After
construction, the placement check could miss the very building
that the gatherers would use. Both checks add half the size of the
building to their search radius.

Classic now uses the gatherers' delivery distance for an unstaffed
berry patch at least twice that distance from town. With the
tested settings those distances are six and twelve tiles. If
there is no drop site in reach, the first settlement can still go
up. Once a gatherer is assigned, Classic can pay for a closer site.
The rule only applies to the land economy that hires for available
work. It leaves mining, nearby food, island maps, space planets and
Deathmatch alone. The [Lua test](../../tools/classic_ai/home_tests.lua)
covers the distance boundaries and the first worker.

On the [original benchmark](results/classic_forage_orders.csv),
Classic ordered a settlement for berries at (67, 67) and paid at
3m02s for the site at (62, 68). At 6m06s it paid again for a site
at (67, 65). Both orders recorded zero gatherers. The next accepted
gather command to the bush was at 31m23s. The first building
received nothing. The second received 30 food. Both were destroyed.

On [the newer simulator](results/classic_forage_updated_orders.csv)
the second foundation went to (65, 65) at 5m59s. The first gather
order came at 31m03s. Neither building received anything before
its loss. The two benchmarks also differ in AI code. Compare
each treatment with its own control.

## Why keep the first building

We followed 30 requests across the game five opening and six Low
starts. A request counts as paid only if its tag can be matched to
an accepted settlement build with a building ID. Each delivery
credits the actual store. Food could have come from another source.
The ten-minute window starts at payment and includes stores that
received nothing. The logged worker count is at request time.

| Distance from town | Requests | Paid | Paid with workers | Received food in 10 min | Median food in 10 min | Received any goods by end |
|---|---:|---:|---:|---:|---:|---:|
| Under 12 tiles | 14 | 14 | 5 | 13 | 317 | 14 |
| At least 12 tiles | 16 | 14 | 0 | 8 | 15 | 11 |

One distant settlement on 1988 received 2,490 food and 2,835 other
resources. Requiring workers before *any* distant settlement
(`plotCrew`) cost 10,477 resources in deliveries on average across six
Low games (median loss 9,463). Three unfinished games became losses.
Military exchange improved by 4,213 on average (median 2,950). On
the High opening the first run gained 15,328 in deposits. [Three
matched draw variations](results/classic_forage_crew.csv) each lost
production and two converted unfinished games to losses.

Two smaller [trials](results/classic_forage_trials.csv) also kept
the duplicate check unchanged. Rejecting the first site outside
the three-tile radius (`plotEdge`) delayed Bronze by 20m32s in the
High game. Preferring distant berries with a drop site before hunting
(`plotFirst`) brought Bronze forward by 15m41s but lost the game.
Neither change is enabled.

## Repeat the duplicate decision

Seat two ran Kingdom of Israel against the Expansionism and
spearmen setup in seat one on Continental, seed 336257649,
High resources. Both seats used Classic. We repeated the first
changed order with zero through ten extra random draws immediately
before the build update. Each pair must have the same history up
to that update, the same draw values and the same first order
difference. These are variations of **one** opening.

| Result across eleven pairs | [Earlier benchmark](results/classic_forage_duplicates.csv) | [Updated benchmark](results/classic_forage_updated.csv) |
|---|---:|---:|
| Second foundation ordered at | 365,659 ms | 359,524 ms |
| Extra stock credits in five minutes, every pair | 15 | 15 |
| Extra workers at five minutes, every pair | 1 | 0 |
| Games reaching Bronze | 5 to 10 | 8 to 9 |
| Earlier Copper | 10 | 7 |
| Deposits, mean change | +54,386 | +6,172 |
| Deposits, median change | +56,012 | +17,299 |
| Military exchange, mean change | −3,536 | +355 |
| Military exchange, median change | −3,735 | +1,330 |
| Land citizen combat deaths, mean change | −185.4 | +2.4 |
| Land citizen combat deaths, median change | −210 | +7 |
| Wins / unfinished / losses, original | 0 / 4 / 7 | 0 / 7 / 4 |
| Wins / unfinished / losses, trial | 3 / 7 / 1 | 0 / 6 / 5 |

The 100 wood saved is separate from the five-minute income
figure. The short windows use positive credits from 30-second
samples beginning at the last sample before the order. End
comparisons use actual deliveries and the last common sample,
up to 9,000 seconds. Military exchange values the opposing army's
losses minus ours at replacement cost. A time limit is unfinished.

In the earlier benchmark, the first freed builder received a wood
order. On the newer one, three variations had one fewer soldier
at five minutes. No workers died in the first fifteen minutes
after the change on either benchmark. The updated game without
extra draws reached Copper 385 seconds earlier and reached Bronze
at 79m24s. Its opponent won the control at 108m26s. The trial
survived to the limit. Four other draw counts turned unfinished
games into losses. The consistent saving is reason to avoid the
duplicate. The later results cannot establish a general win rate.

Seven further 150-minute comparisons on the earlier benchmark
and four on the newer one reproduced every tick and game log
byte.

## How common is this?

We checked 64 fresh Continental openings on the newer build.
Seeds 2601–2664 alternate Low and High resources. Within each
preset we alternated the seat running the trial. The other seat
played ordinary Classic. Of the 64 pairs, 63 had identical tick
checksums and game logs through 30 minutes.

On High seed 2636, seat two skipped a 100-wood settlement at
7m16s. At 30 minutes its deliveries rose from 5,289 to 5,435,
land citizen deaths fell from three to zero and military exchange
fell from −60 to −170. It had 53 workers and four soldiers
against 52 and one in the control.

The [build and delivery history](results/classic_forage_fresh_orders.csv)
shows that two different berry patches could use the same drop
site. The settlement at (51, 52) eventually received 300 food and
30 other resources. In the control, Classic added a site at (54, 56)
before anyone was gathering there. It was destroyed and rebuilt.
Neither building at that location received a single delivery.

With no extra draws the control lost at 124m13s. The trial reached
Bronze at 69m33s and survived to the 150-minute limit. At the
last common sample the seat had delivered 78,130 resources versus
38,069. Across [four repeats](results/classic_forage_fresh.csv)
with 0, 1, 5 and 10 extra draws, all four gained 45 in income
during the first five minutes. Worker and army counts matched at
that point. End comparisons gained a mean of 36,780 in deliveries
(median 35,755) and lost 81.75 fewer land citizens to combat
(median 75 fewer). Military exchange was worse in three games,
down 3,941 on average (median 2,938). Two losses became unfinished
games and one unfinished game became a win. This is the second
opening where we confirmed wasted wood. Only the first part of
the savings can be traced directly to the decision.

## Reproduce a comparison

Use a separate checkout for each baseline in the
[trial table](results/classic_forage_trials.csv). Run from that
checkout with `report` pointing to this report's checkout, `sim`
to a matching PGO simulator and `out` to a fresh absolute path.
Keep the same executable within each comparison. The recorded
SHA-256 prefixes are `c43b19697b56` for the tests on `3559de1051`
and `d96d0453ffab` on `dcf594d996`.

The following example compares the current rule with the original
on the newer High start. The private seat includes a zero-draw
Copper marker on both sides. To repeat the earlier draw table
use `plotOnce` with the earlier baseline. It is the original inline
version of `plotSpare`. On the eight earlier openings the two versions
matched for every tick and every byte of the log. For the broad
worker requirement use `plotCrew` and counts 0, 1, 5, 10. Use
those four counts with `plotSpare` for seed 2636 on the newer build.

```bash
set -euo pipefail
export EE_AI_EXP=deposits,spending
p="$report/tools/classic_ai/pilots/recovery"
a="$out/arms"
banks=("$out/seat1" "$out/seat2")
trial=plotSpare
counts=({0..10})
seed=336257649
seat=2
seconds=9000
flags=(--resources high --opponent-civ "Kingdom of Israel" --local-player-limits)
mkdir -p "${banks[@]}" "$a"/rng{home,plotTrace}00 "$a/rng${trial}00"
python3 -IB "$p/copper_roll.py" data/ai/classic_lua/main.lua "$a/rnghome00/main.lua" 0
for name in "$trial" plotTrace; do
    cp "$a/rnghome00/main.lua" "$a/rng${name}00/"
done
patch -s -F0 -o "$a/rng${trial}00/econ.lua" data/ai/classic_lua/econ.lua \
    < "$p/escort_trials/$trial.patch"
patch -s -F0 -o "$a/rngplotTrace00/econ.lua" data/ai/classic_lua/econ.lua \
    < "$p/escort_trials/plotToken.patch"
patch -s -F0 -o "$a/rngplotTrace00/build.lua" data/ai/classic_lua/build.lua \
    < "$p/escort_trials/plotPaid.patch"
run_duel() {
    python3 -IB tools/classic_ai/local_duel.py "$out/seat$seat/$1/$seed" \
        --exe "$sim" --seed "$seed" --seconds "$seconds" "${flags[@]}" \
        --candidate-seat "$seat" --candidate "$a/$1"
}
for name in home plotTrace "$trial"; do run_duel "rng${name}00"; done
printf 'seed,seat,offset\n%s,%s,0\n' "$seed" "$seat" > "$out/in.csv"
python3 -IB "$p/forage_orders.py" "${banks[@]}" "$out/in.csv" > "$out/orders.csv"
python3 -IB "$p/copper_counterfire.py" "${banks[@]}" "$out/in.csv" "$out/pair.csv" \
    --baseline home --trial "$trial" --modules econ.lua --seconds "$seconds" --from-start
roll=("$out/pair.csv" "${banks[@]}" --counts "${counts[@]}")
python3 -IB "$p/decision_rolls.py" "${roll[@]}" --prepare "$a"
for folder in "$a"/rng*At*R*00; do run_duel "${folder##*/}"; done
python3 -IB "$p/decision_rolls.py" "${roll[@]}" --score "$out/draws.csv"
```

For another row, use its seed, seat, seconds and trial. For Low
use `flags=(--random-civ)`. Use just the two policies through
`copper_counterfire.py` for the opening screens. The extra
`plotTrace` game is only needed to trace deliveries. The observer
must match every tick and the entire control log after removing
the two kinds of forage messages for the measured player.
