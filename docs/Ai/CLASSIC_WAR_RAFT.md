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

## Who should command the first ship?

Leave the scout free for now. Compare the six priority starts
on `4ce392df14` and four of the later starts on `9748b5fe62` through
minute 90. Use the same purchase rule in every arm. Compare with
the same control for each map. The four later starts are 61007,
61008, 61020 and 61023. These ten tests revisit selected fisheries.
They do not enter the new-map results.

| Orders for the first ship | Seats changed | Fishing orders | Own boats lost | Enemy boats lost | Food fished | Own fish less enemy fish |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Existing scout | — | 224 | 96 | 73 | 61,979 | +3,764 |
| Guard the fishing boats | 9 | 199 | 52 | 52 | 60,205 | +2,245 |
| Answer a boat in danger | 1 | 226 | 99 | 73 | 61,879 | +3,684 |
| Scout first, then guard | 9 | 194 | 79 | 25 | 62,646 | +1,686 |

* Guard (`2124533187`, `542ff9e22d`) used the fleet orders on the
  mainland in Stone and Copper with at least four boats. Take an
  existing ship, leave hunting off and make no additional fleet
  request. Keeping boats alive mattered, but the town had also
  ordered fewer. By minute 35 both sides of the comparison had
  lost three boats. The guards already had 12 fewer fishing orders
  and 520 less food from fish. Four fisheries account for the
  early order gap. The scout may be revealing fishing grounds.
* Answer (`29ba1cf63b`, `9e01c828cc`) checked the scout list when
  a boat sought cover. A responding warship needed half health,
  a safe target it could hit, the same sea and at most 32 tiles
  to go. Of 573 logged checks, 541 found no armed scout and 31
  found none eligible. One order went through, on 59824 at 84:40.
  Several checks can refer to the same fight.
* Recall (`bcaf867985`, `91580c6b16`) let the ship explore until
  it took damage, passed 26 tiles from town or had 14 boats to
  protect. It preserved early fishing orders, 137 versus 138 by
  minute 35. It saved 17 boats by minute 90 but the opponent
  saved 48. The median change in the food lead was −220.5.

The first guard also had 132 fewer citizen combat deaths and 83
more troops at the end across nine changed towns. Net income
after stock growth fell by 364 in total and raw military exchange
by 4,545. These are secondary observations after a change in
orders and exploration. They leave room for an experiment that
keeps scouting while covering a specific known threat.

[First changes](results/classic_pace_war_watch_checks.csv) ·
[Both coasts](results/classic_pace_war_watch_boats.csv) ·
[Calls for help](results/classic_pace_war_watch_calls.csv) ·
[Towns after the first change](results/classic_pace_war_watch_towns.csv) ·
[Totals and medians](results/classic_pace_war_watch_total.csv)

Sea rows use elapsed game minutes. Army rows measure windows
after the first different command and exclude unchanged games.
A 300 label selects the common end, minute 90 in this sample.
Boat and ship totals count paid orders. Losses count kills
by the opposing player. All timestamps inside games are in ms.

## Does saving part of the price help?

On the first 14 complete maps of the new comparison, the
priority changed 22 seats. Fifteen got a priority payment and
seven did not. Replay those seven misses and the first seven
payments in seed and seat order, against the same opponents.
Compare the current rule to paying only when the full price is
on hand (`82100c5b85`). Keep all the ordinary ship requests.

The table gives the change when removing the partial reserve.
Ship timing uses **any armed ship order**, including ordinary
orders. All 28 games had one by minute 90. Timing uses the median.
Fish and losses are sums through minute 90.

| Outcome under the existing rule | Paid through priority with full price only | First ship | Fish | Own boats lost | Enemy boats lost |
| --- | ---: | ---: | ---: | ---: | ---: |
| Seven paid | 3 | 17.43 min later | −5,764 | +8 | −11 |
| Seven missed | 4 | 11.90 min earlier | +1,831 | −18 | +25 |

In all seven successes the partial reserve got a warship ordered
earlier. In six of the misses it delayed the first ship and the
other was unchanged. An order can change what gets explored,
where troops are sent, and whether a dock survives. This split
uses the outcome of the control and cannot be used as a decision
rule in a new game.

With the full price requirement, 35-minute fishing receipts rose
by 460 and warship orders fell from eight to one. By minute 90
the town had 3,933 less fish, median −254.5. Its lead over the
opposing fishery rose by 1,913, median +288. Copper was 14 seconds
later at the median. Ten fewer fishing boats died but 156 fewer
land workers were alive across the 14 towns. Keep the partial
reserve while diagnosing the missed payments. Treat these
replays as development data in any further experiment.

[Initial agreement](results/classic_pace_war_cash_checks.csv) ·
[Changed orders and times](results/classic_pace_war_cash_pairs.csv) ·
[Both fisheries](results/classic_pace_war_cash_boats.csv) ·
[Army and town windows](results/classic_pace_war_cash_effects.csv)

In the pairs file `priority` and `immediate` are timestamps of the
special payment under each rule. Other timing differences use
milliseconds, with any missing age replaced by the common endpoint.
`advantage` is the difference in the two players' fishing receipts
under the new rule less that same difference under the control.
