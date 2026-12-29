# Where the early workforce waits

[The pace review](CLASSIC_PACE_IDEAS.md) asked how much usable
training time Classic loses before Bronze. The main constraint in these
games was the food reserved for the next age. In most of the idle
intervals the purchase queue already contained a citizen.

## Town Center observation

Run the first 75 minutes of eight Standard Prehistoric games with the
Classic scripts from `1088815175` in both seats. Apply the
[producer trace](../../tools/classic_ai/pilots/recovery/idle_producers.patch)
to the indicated seat only. Use the same PGO simulation, Medium Balanced
players, random civilizations, Continental map and Low or High settings
as the [worker recovery comparison](CLASSIC_LABOR_RECOVERY.md). The eight
[observed seats](results/classic_pace_idle.csv) cover both spawns and
both resource levels. Each tick file matched the corresponding prefix
of the uninstrumented mirror, including all 42,248 recorded checks.
The observer ships as a replay patch only.

| Per town over 75 minutes | Mean minutes |
| --- | ---: |
| Food on hand covers one citizen | 43.24 |
| Below the target after counting paid training | 67.54 |
| Below target, population space and enough food | 35.92 |
| Same conditions with at least one idle producer | 25.37 |
| Idle and blocked by the food reserve | 22.08 |
| Blocked with at least four minutes left to save | 15.23 |
| Idle and the purchase was allowed | 3.29 |

Four towns had their second production site by minute six. One
added it around minute 20 and the remaining three around minute 30.
Five had a third site by the cutoff. Counting another site as an
economic gain requires it to train workers or improve deliveries.

The table uses elapsed seconds between consecutive purchasing passes.
Count a producer as idle when it is complete, has no active training
or research and has nothing queued. Count a second only once even when
two sites are idle. The seat's target includes boats and up to twelve
spare citizens. An unfilled target can therefore include a spare place
with no immediate job. The totals measure an opportunity, not the
number of hires a town could afford without consequences.

The CSV has one row per age observed and one total per seat.
`miss` is the 25.37-minute condition. `held` and `allowed` divide
that time by the normal one-citizen spending decision. `distant` uses
the longest shortfall at the recent income rates, capped at ten minutes.
It includes shortages with no income. `unpaid` counts time with a
waiting order (21.38 minutes per seat), `disabled` counts time when the
worker manager was off (1.23 minutes), and `rich` counts time with food
for at least four citizens (22.21 minutes). These overlap. `second_ms`
and `third_ms` are first sightings, with a blank for an unseen site.

A useful test is to release one hire for a vacant job when the food can
be restored before the limiting metal arrives. Leave the Prehistoric
reserve alone. The remaining forage has to carry the town to fishing in
Stone, then to crops in Copper.

## Replaying a predecessor comparison

Keep the frozen `prior` and `current` script directories and the three
`local_duel.py` outputs per map under `games/SEED/`. The outputs are
`1-mirror`, `1-prior` and `2-prior`. The tools also accept a separate
`.tar.zst` archive containing each named directory. Keep
`EE_AI_EXP=deposits,spending` when playing the games. Set `root`
to the archive directory and `scores` to a new directory. For the
first opening comparison run these commands from the repository.

```sh
python3 -IB tools/classic_ai/release_panel.py "$root" "$scores" --prior-only --seeds $(seq 51701 51716)
python3 -IB tools/classic_ai/opening_budget.py "$root" "$scores/games.csv" "$scores/iron.csv"
```

The standard five-game release panel still includes the historical
opponent. The smaller comparison retains both changed seats, a mirror
and the usual validation of the staged scripts, setup and openings.
The iron report checks the recorded tick hashes against the scores.
It pairs each changed seat with that same player in the mirror at 45,
60, 75 and 90 minutes, where both games reached the census.

Use `delivered` for credited loads, including drop-off bonuses. Use
`spent` for the sum of the eight reported purchasing categories.
`growth` subtracts starting iron from the stock at the census.
`residual` is deliveries less spending and stock growth. Keep this
difference visible. Receipts are periodic, transactions can cross a
sample boundary, and the balance alone cannot identify a purchase.
The two-map replay of 51702 and 51716 reproduced all six game rows and
eight effects rows in the original scores. The 248 iron records for the
full 16 maps agreed with the independent totals for deliveries, spending
and stock.
