# A paid war raft for a working fishery

On 59804 the other player had a war raft in the queue at minute
20. The first fishing loss came at minute 28. The town with the
fishery already wanted a war raft. The order sat unpaid.

## Fresh comparison

On 31 December 2026, freeze `7f9721b1e7` against `c0f2ec216e`
on seeds 61601–61624. Use the same paid PGO build, costs, map
settings, alternating pairs of Low and High resources and
seat substitutions as the [mine test](CLASSIC_GUARDED_METAL.md).
Each map gets a previous-policy mirror and one substitution per
seat. Stop at defeat or minute 300. Keep interrupted maps separate.

Before seeing the outcomes, choose fish delivered and fishing
boats sunk by enemies through minute 90 as the primary local
measures. Count only the common time for each pair. Include towns
that never fish and towns that never activate the purchase. Also
report exposure to enemy warships, the first order, launch where
recorded, Copper arrival, metal, workers, army, raw exchange,
exchange relative to production, victories and open games.
Average both seats before taking the mean, median and map signs.
Report the change in quiet openings as well as under attack.

## What to pay for

The scout already had an unpaid order in the list. Asking for
another raft only when the list was empty (`020db34c96`) replayed
all six selected openings exactly. The next trial
(`9bd1490544`) gave an existing request priority with six fishing
boats, six soldiers and 150 seconds of income. It brought in more
fish, but every changed town had a smaller army at the common end.
The median shortfall was 18 units. Leave that version off.

The new purchase (`7f9721b1e7`) comes after workers and immediate
defense in the central budget. In Stone require four fishing boats,
eight land troops, a dock with at most two orders, no warship or
war raft in production, room for another unit and no current
danger. The standard opening must be active. Pay for one raft at
the ordinary price. Consume the existing request on success. A
rejected order leaves the request intact.

If only wood or iron is short, let later jobs spend the excess
while up to four minutes of current production covers the gap.
Recompute on every turn. A pending age rules out this partial
reserve. A purchase still has to pass the age and irrigation
checks. A reservation does not guarantee the purchase. The
scout and the later fleet can still order other ships.

## Two selected samples

The first six towns had lost at least 14 boats by the common end
under the [fishing change](CLASSIC_FISHING_TRIPS.md). Test the new
priority there with `4ce392df14`. Then take a different release
(`3098eb7f38`) and apply just this policy (`9748b5fe62`). Require
at least four fishing orders by minute 40. Select the six highest
ship losses by minute 75 on distinct available maps and four more
maps with none. Both comparisons change the indicated seat only.

| Through the earlier end or minute 90 | Previous | Priority | Mean change | Median change | Higher / lower |
| --- | ---: | ---: | ---: | ---: | ---: |
| First six, fishing food | 30,590 | 37,219 | +1,105 | +1,255 | 6 / 0 |
| Boats sunk | 132 | 67 | −10.8 | −11.5 | 2 / 4 |
| Boats sunk before delivering | 29 | 6 | −3.8 | −4 | 0 / 6 |
| Other ten, fishing food | 53,630 | 59,335 | +571 | +635 | 7 / 2 |
| Boats sunk | 78 | 47 | −3.1 | 0 | 3 / 4 |
| Boats sunk before delivering | 7 | 10 | +0.3 | 0 | 4 / 2 |

Copper came a median 27 seconds later in the first six and 33
seconds later in the other ten. The four quiet starts together
gained only 265 food, lost five extra boats, and reached Copper
about 38 seconds later on average. Some starts paid for a raft
that had no one to fight. On the other six, the fish gain was
5,440 and 36 fewer boats died. Selecting the worst previous
losses favors improvement on a replay. Use the new maps above
for the decision about how broadly to apply this.

From the first divergence to the common end, the six original
starts gained a median 833 metal and 3.5 troops. On the nine
changed starts in the other group, median metal fell by 201,
troops rose by 19 and raw exchange improved by 560. Income-adjusted
exchange improved in seven of nine. These are opening samples.
No outcome claim follows from them.

[Comparison checks](results/classic_pace_raft_checks.csv) ·
[Orders, deaths and events](results/classic_pace_raft_events.csv) ·
[Both towns by cutoff](results/classic_pace_raft_ships.csv) ·
[Changed games](results/classic_pace_raft_impact.csv) ·
[Paired measures](results/classic_pace_raft_measures.csv)

In these tables `request`, `later`, `priority` and `other` denote the
four trials in order. The seat is the substitution and `observed`
is the player in the event. The 300 label means the common end,
which can be earlier than minute 90. In the measures table,
positive minutes count from the start and negative ones refer
to intervals after the first changed command. Ship and boat
counts there are accepted orders. First times in the measures
table are in minutes and include only pairs where both reached
the event. Individual logs give milliseconds.

## Did the dock deliver?

Replay the first six towns and two of the ten with ship events
enabled. The same 50,672 simulation checks and 57,477 records
matched. Count a creation as a launch only when its new unit ID
has no replacement event. The game reports both on a ship upgrade.

Seven priority payments put seven rafts into play. Six launched
within 75 seconds of priority payment and the last took 87. On
61008 an earlier ordinary order at minute 23.6 sat behind fishing
boats. The dock was removed at minute 28.1. The replacement order
at minute 49.3 produced the first raft at minute 50.5. On 59804
the extra budget changed other orders but never paid for a raft.
The first warship appeared at minute 58.6, long after the first
boat died at 29.2. The reduction from 41 losses to 12 on that map
cannot be credited to an early launch.

[Replay checks](results/classic_pace_raft_verification.csv) ·
[Payment and launch times](results/classic_pace_raft_arrivals.csv) ·
[Creation and replacement IDs](results/classic_pace_raft_vessels.csv)
