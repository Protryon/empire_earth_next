# What happens to a raided mine

The [mining crew preference](CLASSIC_MINER_RAIDS.md)
killed 17 more current or recent metal workers. Both rules
killed **38 citizens doing metal work within three tiles of
their mine**. Across all linked deaths, the extra victims
were away from the mine. Choosing a new target after a fight
has started may miss the larger opportunity of reaching the
mine in the first place.

## Where the workers were

The [victims](results/classic_roll_mine_victims.csv) come from
the same 64 pairs on maps 1545–1560. All deaths occurred after
the raider reached Copper. Match final hits to a member of
the recorded party, then inspect the other player's log.

| Victims | Ordinary | Crew preference |
|---|---:|---:|
| Working metal or last delivered metal within five minutes | 219 | 236 |
| Linked to a patch | 216 | 233 |
| Within three tiles, any activity | 49 | 47 |
| Within three tiles, working metal | 38 | 38 |
| More than three tiles away | 167 | 186 |
| Of those farther away, moving | 89 | 99 |

For a miner at work use the last accepted gathering order
with a named worker and the right metal. For anyone else,
use the patch linked to their latest delivery. Six workers
lack sufficient evidence. Leave them unassigned. A patch
can be identified from either player's reports in any run
of the same map. Check the map descriptions, resource types,
IDs and coordinates first. Only static patch data cross
games. The AI never sees these reports.

The [payment check](results/classic_roll_mine_payments.csv)
reconciles each side's enemy gold and iron totals against
the [game table](results/classic_roll_crews_games.csv). Of
1,422,372 and 1,422,106 units respectively, 971 and 950
could not be linked to a patch. The order is evidence of
the intended source. A later order to a different patch of
the same metal before drop-off could move credit to that
patch.

## The gap between an order and a delivery

Start an [incident](results/classic_roll_mine_patches.csv)
at the first linked death on a patch. Keep the next five
minutes of deaths there together. There were 114 and 123
incidents. Of these, 101 and 107 had five full minutes left
on the comparison clock. Require a positive amount from
that site in the preceding five minutes for the following
[recovery counts](results/classic_roll_mine_recovery.csv).

| In the first five minutes | Ordinary | Crew preference |
|---|---:|---:|
| Producing sites hit | 82 | 87 |
| At least one new worker ordered there | 65 | 67 |
| A new worker delivered | 30 | 33 |
| A new worker delivered twice on one assignment | 4 | 3 |
| Reported staffing reached its limit | 40 | 48 |
| Deliveries matched or exceeded the prior five minutes | 26 | 28 |

A new worker had no delivery from this mine in the preceding
five minutes and received an accepted gathering order here
after the hit. This can include a reassigned citizen. Count
actual positive payments only. `new_workers` requires two
deliveries on one order. `new_twice` allows a repeated order
to the same worker. Both measures gave the same number of
incidents in the first five minutes.

## The next five minutes

Remove exact duplicate incident rows across policies at
the same seed, seat, draw and cutoff. Require ten minutes
of observation. The remaining 100 incidents cover 14 maps.
A close incident had at least one linked death within three
tiles. Compare each five-minute block with its own preceding
baseline.

| Measure | Close | All deaths farther away |
|---|---:|---:|
| Incidents | 26 | 74 |
| Ordered at least one new worker in ten minutes | 23 | 67 |
| A new worker delivered | 10 | 52 |
| A new worker delivered twice | 4 | 37 |
| Metal before | 3,230 | 8,197 |
| Metal in first five minutes | 435 | 6,087 |
| Metal in second five minutes | 730 | 7,338 |
| Sites matching prior rate in second five minutes | 3 | 37 |
| Same metal across all sites before | 11,647 | 25,847 |
| Same metal across all sites in second five minutes | 8,792 | 24,484 |

Among the 62 incidents with a new delivery the first paying
worker received an order after a median 81 seconds and took
a median 172 more seconds from that worker's first order to
payment. Those are separate medians. The median time to
the first new delivery was 280 seconds from the loss.
This includes travel, gathering and drop-off. Workers who
never delivered do not enter these timing estimates.

These are related observations. Multiple sites can lose
workers in the same raid. Later follow-up can overlap
another incident. The all-site columns can count the same
delivery more than once. Do not sum them as the cost of a
raid. A town already falling can lose workers at the mine
and struggle to replace them for the same reason. Map 1559
alone accounts for ten close incidents. Removing that map
leaves 3 of 16 close cases and 28 of 58 farther cases at or
above the prior rate in the second interval.

This is enough evidence to [test a destination change](CLASSIC_ROLL_DEVELOPMENT.md#choose-a-staffed-mine-before-leaving-for-the-next-target).
It does not establish a causal return on each raid.

## Reproduction

Use the [crew test](CLASSIC_MINER_RAIDS.md#reproduction)
through the game and choice tables. Keep all 128 original
logs. Extended games do not enter this analysis.

```bash
python3 -I "$p/copper_miner_return.py" "$work/early_fresh" "$work/ctWide"
cmp "$work/ctWide/payments.csv" docs/Ai/results/classic_roll_mine_payments.csv
cmp "$work/ctWide/victims.csv" docs/Ai/results/classic_roll_mine_victims.csv
cmp "$work/ctWide/patches.csv" docs/Ai/results/classic_roll_mine_patches.csv
cmp "$work/ctWide/recovery.csv" docs/Ai/results/classic_roll_mine_recovery.csv
```
