# Follow a tower across upgrades

A tower that fires for the first time in a later age can look unused
if we follow only its foundation number. The AI receives a replacement
event even when the crew is still building the tower. The
[Classic event handler](../../data/ai/classic_lua/militia.lua)
records the link as `tower.swap` and a completion as `tower.built`.

Use the [reader](../../tools/classic_ai/tower_history.py) on a new
playtest. To inspect Yellow in the first hundred minutes of a match
where Yellow occupies seat three, run

```sh
python3 -IB tools/classic_ai/tower_history.py game.log --player 3 --through-ms 6000000
```

Each row starts at a Classic order. The placement, mine and builder
fields reflect what the order actually logged. A hit requires a combat
record from that player and a matching tower ID. Resolve the entire
chain before counting hits, since the callback can follow the first
shot. The output includes the number of hits under later IDs. A loss
includes the completion flag from the building record. A blank field
means the matching event was absent through the selected time.

A second foundation on the same tile is a new tower. The reader never
joins towers by tile. Older records without the replacement events
still give a lower bound. A game predating the placement trace, such
as the original game seven, has no rows. Do not reinterpret an absent
row as a tower that failed to fire. The older
[worked mine](CLASSIC_OUTPOST_TOWERS.md) and
[second tower](CLASSIC_SECOND_TOWERS.md) figures remain lower bounds.

## Three traced replays

The [order checks](results/classic_pace_guard_log_checks.csv) compare
all recorded command receipts and player samples in the two runs of
each map. Every line matched, as did each end time and outcome. The
logs contained 82,634 command receipts and 2,740 samples. Seat two
on 55502 used `262641cdb4` with extra site diagnostics in the tracing
run. Seats two on 55506 and 55508 used the empty-mine pilot
`3703f1c821`. These checks concern the change to logging in
`f9a9fc2764`. They do not estimate win rates.

| Map | Orders | Completion reports | Replacement links | Hits under original ID | All linked hits |
| --- | ---: | ---: | ---: | ---: | ---: |
| 55502 | 21 | 21 | 41 | 231 | 799 |
| 55506 | 32 | 31 | 65 | 552 | 1,899 |
| 55508 | 20 | 19 | 52 | 47 | 63 |

Of [73 towers](results/classic_pace_guard_log_towers.csv), 24 hit
at least once under their first ID and 55 hit at least once when
including upgrades. The extra 1,931 hits were already happening in
the game. Both sites without a completion report were destroyed
unfinished. At (17,58) on 55508, an upgrade replaced the foundation at
99.6. It fell at 108.7. A second order on the same tile at 118.9
completed at 122.3.

For the independent site diagnostic on 55502, the gold patch at
(53,40) ranked first 968 times. None of the eight nearby tower sites
passed on any of those attempts. Eleven such attempts came before
the first six miners fell around minute 81. A placement test should
check whether another tower position covers the approach, leaves the
mine and drop usable and buys the army time to respond.
