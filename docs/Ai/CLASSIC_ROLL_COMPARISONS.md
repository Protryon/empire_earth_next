# How much does the choice of roll matter across maps?

On **13 of 16 maps** the sign of the hospital policy's advantage
after losses reversed when we changed the number of random draws.
Yet the same policy started fewer hospitals in 62 of 64 pairs,
tied in two and never built more. The policy did what we wanted
even though its effect on winning remains uncertain.

We played [128 Classic games](results/classic_roll_maps.csv)
from Prehistoric through 150 minutes on Low Continental. The
incumbent was `a0f71d8ec4`. The test seat used the incumbent
(`base`) or the [single home hospital](CLASSIC_TOWN_DEFENDERS.md)
(`ward`, `ccd7dcb191`). We used P1 on seeds with remainder 0
or 1 modulo four and P2 otherwise. For each map we kept the
random civilizations and opening fixed, then discarded 0, 1, 5
or 10 draws at that seat's first Copper update. Each pair used
the same offset. These were fresh maps after the
[1194 experiment](CLASSIC_RANDOM_DRAWS.md).

## Results

Counts and money are averages per game at the last shared sample
across the eight games on a map. On 1204, 1211, 1212 and 1213
that was at 121½, 135½, 97½ and 144 minutes respectively.
The other twelve maps reached 150 in every game. In a reversal,
a policy did better on at least one offset and worse on another.
Ties alone do not cause a reversal.

| Metric | Base | Ward | Change | Maps with reversals |
| --- | ---: | ---: | ---: | ---: |
| Hospital starts | 6.27 | 1.05 | −5.22 | 0 |
| Visits ending at 90% health or more | 1.16 | 4.73 | +3.58 | 3 |
| Own deposits | 100,328 | 100,626 | +297 | 14 |
| Enemy deposits | 102,387 | 100,633 | −1,753 | 11 |
| Own iron deliveries | 11,593 | 11,941 | +348 | 11 |
| Land workers | 130.2 | 131.8 | +1.5 | 12 |
| Soldiers left | 43.0 | 46.9 | +4.0 | 12 |
| Citizen combat deaths | 53.9 | 48.7 | −5.2 | 11 |
| Military losses | 185.1 | 187.1 | +2.0 | 13 |
| Military exchange | +404 | +397 | −8 | 14 |
| Deposit advantage after losses | −1,378 | +901 | +2,279 | 13 |

Each side's balance is its worker deliveries minus the list prices
of its dead workers, soldiers and support units. The advantage
subtracts the opposing balance. The calculation omits structures
and income lost in the future. Military exchange counts only the
difference in military losses at list prices. The changes above
use unrounded amounts.

Ward recorded 303 healthy returns against 74, with 67 hospital
starts against 401. There were 60 Bronze arrivals against 59
through the shared cutoffs. The [complete statistics](results/classic_roll_stability.csv)
include the army's strength and the opponents' numbers.

## How much confidence to put in a lead

The mean advantage after losses improved on **seven maps** and
declined on nine. There were 39 positive pairs, one tie and
24 negative pairs. The paired change averaged +2,279. The median
of the 16 map averages was −245. The average of each policy's
worst score per map improved by 985. Removing one map at a time
put the mean gain between 743 and 3,137, but the change in the
worst score ranged from −1,954 to +2,721.

These estimates describe different sources of variation.

* **Different maps.** Resampling whole maps 10,000 times gave
  a 95% interval of −1,691 to +6,814 for the average change.
  The corresponding range for hospital starts was −6.33 to
  −4.19 and for healthy returns +2.39 to +4.73. Sixteen
  independent maps leave a wide range of plausible game effects.
* **Different rolls on the same maps.** Averaging only offset zero
  gave +2,209. Taking only offsets 1, 5 or 10 across all maps
  gave +2,582, +4,536 and −210 respectively. Choosing one paired
  offset independently on each map 10,000 times put the central
  95% of the averages between −5,463 and +9,365. The exact
  standard deviation over the observed offsets was 3,841.
  Choosing the two policies' offsets independently would have
  increased it to 6,457. Matching saved **41% of the standard
  deviation** for this comparison. It cannot force two armies
  to keep consuming the same draws after their orders diverge.

## What to buy with 32 games

For the same 16 pairs we can trade more maps for more rolls.
The [calculator](../../tools/classic_ai/pilots/recovery/copper_stability.py)
draws from the empirical distribution of map averages with
replacement and takes distinct paired offsets on each selected
map. The table gives the resulting standard deviations of the
mean. It describes this panel of maps and policies. Future maps
could be more varied.

| Maps × offsets | Advantage after losses | Citizen combat deaths | Hospital starts | Healthy returns |
| --- | ---: | ---: | ---: | ---: |
| 16 × 1 | 4,409 | 8.45 | 0.66 | 1.48 |
| 8 × 2 | 4,383 | 8.34 | 0.82 | 1.39 |
| 4 × 4 | 4,330 | 8.12 | 1.07 | 1.21 |

With `m` maps, `k` offsets out of four, variance across map
means `B` and mean population variance across offsets within
a map `W`, this variance is `(B + W × (4 − k) / (3k)) / m`.
The empirical spread of average game scores barely changes here.
More maps cover more terrain, while repeat rolls expose fragile
decisions. The [campaign protocol](CLASSIC_ROLL_PROTOCOL.md)
uses both and holds back maps for a frozen strategy.

## What actually finished

At 150 minutes the incumbent had five wins, two defeats and
57 time limits. Ward had five wins, four defeats and 55 time
limits. On 1204 three incumbent timeouts faced ward losses.
On 1211 offset ten the incumbent lost and ward timed out.

When we [extended all four unfinished games](results/classic_roll_finishes.csv)
with a different result in the pair, every one ended in a loss.
On 1204 the losses came at minutes 153.7, 170.7 and 165.5. On
1211 the loss came at 159.8. The only such mismatch in the
[Horseman screen](CLASSIC_ROLL_STRATEGIES.md#what-did-the-towns-actually-buy)
was another 1204 loss at 156.4. Across these five replays we
verified the first 52,720 recorded ticks and 326,535 gameplay
events. That resolves these specific differences. The other
unfinished games are still unresolved.

We also [extended all 22 original games on 1194](results/classic_roll_long.csv)
to 300 minutes. The two largest leads at minute 150, ward on
offsets ten and eight, turned into wins at minutes 223.0 and
253.2. The incumbent lost on five at 272.6. The other 19 games
reached the new limit, including ward zero with zero land workers,
no soldiers and 22 buildings at the final sample. Those replays
matched 231,968 earlier ticks and 1,415,455 gameplay events.
A high score can precede a win. A timeout can hide a collapse.
Keep the game outcome, economic score and surviving forces separate.

## Reproduction

Start with the [original setup and 1194 games](CLASSIC_RANDOM_DRAWS.md#reproduction).
Keep the same Bash shell, helpers, script folders and simulator.
Use the current analysis tools. The frozen runner, source revisions
and overlays are part of the comparison. The path of the data
and script profiles matters when repeating a pair.

```bash
dest=docs/Ai/results
for n in {1201..1216}; do
    seat=$((1 + n % 4 / 2))
    mapbank=$work/first
    if ((n > 1208)); then mapbank=$work/second; fi
    for roll in 00 01 05 10; do
        for label in base ward; do
            run_game "$mapbank" "rng$label$roll" "$n" "$seat" 9000
        done
    done
done
map_scores() {
    scores "$@" --arm base --arm ward:build,civ --offsets 0 1 5 10
}
map_scores "$work/first" {1201..1208} >"$work/first.csv"
map_scores "$work/second" {1209..1216} >"$work/second.csv"
{ cat "$work/first.csv"; tail -n +2 "$work/second.csv"; } >"$work/maps.csv"
cmp "$work/maps.csv" "$dest/classic_roll_maps.csv"
python3 -I "$p/copper_stability.py" base ward "$work/maps.csv" >"$work/stability.csv"
cmp "$work/stability.csv" "$dest/classic_roll_stability.csv"
```

The longer trials also check [the army preference experiment](CLASSIC_ROLL_STRATEGIES.md#reproduction).
Run that section now, then follow the games whose outcomes differed.
The reader rejects a change in the earlier tick sequence or game events.
The full budget never changes the shared sample.

```bash
for label in rngbase00 rngbase05 rngbase10 rnghorse10; do
    run_game "$work/follow" "$label" 1204 1 18000
done
run_game "$work/follow" rngward10 1211 2 18000
python3 -I "$p/copper_outcomes.py" "$work/follow" \
    --pair "$work/first" "$work/first.csv" base ward \
    --pair "$work/second" "$work/second.csv" base ward \
    --pair "$work/first" "$work/riders.csv" ward horse >"$work/follow.csv"
cmp "$work/follow.csv" "$dest/classic_roll_finishes.csv"
for roll in {00..10}; do
    for label in base ward; do
        run_game "$work/long" "rng$label$roll" 1194 2 18000
    done
done
scores "$work/regular" 1194 --arm base --arm ward:build,civ --repeat \
    --original "$work/orig/selfplan" "$work/orig/wardsolo" \
    --longer "$work/long" >"$work/long.csv"
cmp "$work/long.csv" "$dest/classic_roll_long.csv"
```

Some first attempts reached the temporary filesystem's per-user
quota. We excluded the entire overlapping group, repeated all 24
games with the same settings and checked the reruns. There are
no partial games in the tables.
