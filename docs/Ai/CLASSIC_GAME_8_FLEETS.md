# A fishery with two warships in 135 minutes

In the [all-updated Game 8 rematch](CLASSIC_GAME_8_COLUMNS.md#if-the-opponents-also-get-the-escort),
Blue launched a Stone war raft at 28:44 and a Bronze frigate at 78:22.
Those were the only two new warships. At the end Blue had 19,260 wood,
1,169 iron and five gold in stock. Why did the docks remain quiet?

## Count the launches

Match each ship creation against class upgrades by the new ID. A ship
that changes class can appear in both lists. In this run Yellow had 62
battleship creation reports. Of those, 41 were upgrades, leaving **21
new battleships**. Adding the two frigates and two cruisers gives 25
new warships. Blue had requests for ships, sometimes for many more
than the two sought by the maintenance rule.

Log each reviewed ship request during the regular spending report.
Log the hulls in service and the remaining requests separately.
Record Blue alone (`desk`), then all three players (`bills`). Both
reproduced all 9,492 checks and 21,060 commands and samples in the
unmodified rematch. Keep the reports separate from the actual
training receipts. A persistent request can recur in many reports.

* Between minutes 40 and 70, 93 of 99 Blue reviews lacked wood.
* From minute 95 through 135, **76 of 83** were blocked by the iron
  reserve for the next age. The other seven lacked iron outright.
  There were no wood refusals in this interval.
* The available response was plausible. The Bronze Galley costs
  125 wood and 125 iron. In the [game data](../../data/db/dbobjects.csv)
  the galley is the first counter to a Renaissance Galleon. The
  [family table](../../data/db/dbfamily.csv) gives it 380% damage
  against the Galleon and the Galleon 25% against the galley.
  The Galleon still has greater range and substantially more health.

[Control checks](results/classic_pace_escort8_sea_proof.csv) ·
[Requests](results/classic_pace_escort8_sea_requests.csv) ·
[Group and fleet counts](results/classic_pace_escort8_sea_groups.csv) ·
[Ships and upgrades](results/classic_pace_escort8_sea_ships.csv)

## Try a limited release of iron

Start from Prehistoric with the same settings. Keep both opponents
on `281239517c`. Change only Blue. Test one already requested
non-transport combat ship on an idle production line when the
**only reported refusal is reserved iron**. Use the regular payment
and population checks. Require Bronze through Industrial, eight
fishing boats, at least 12 units by the army count and a full
age reserve with at least three minutes still to earn at the
current rates. Include hulls already training against the limit.

* **Single** allows the first ship if the town produces its iron
  price in two minutes.
* **Minute** allows up to three at a time if one minute of iron
  production covers the ship.
* **Refill** (`slack`) allows up to three if every resource used by
  the ship can still reach the next age's cost by the forecast
  deadline. Estimate this from current income, capped at ten minutes.

| Blue | Extra payments | New warships | Dark | Middle | Workers lost | Buildings lost | Land workers | Army | Metal delivered |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Normal | 0 | 2 | 97:24 | — | 94 | 70 | 66 | 1 | 18,474 |
| Single | 1 | 4 | 98:03 | 121:24 | 52 | 22 | 116 | 37 | 21,909 |
| Minute | 8 | 10 | 99:40 | 133:49 | 35 | 11 | 135 | 15 | 20,413 |
| Refill | 8 | 10 | 104:18 | 131:10 | 22 | 14 | 133 | 36 | 22,123 |

All four reached Bronze at 72:19. Count all losses from **75 to
135** here, including fishing boats among workers and losses from all
causes. Land workers, army and cumulative metal are at 135. The army
count includes ships. The ship counts cover the full game.

Blue lost 12 boats and 18 citizens to ships in that interval under
the normal rule, three boats and six citizens under Refill. Under
Minute it lost **19 boats** despite launching the same number of
warships as Refill. Both bought three Copper galleys, four Bronze
galleys and a Bronze frigate using reserved iron. The first special
payment came 15 seconds earlier under Minute. Changing a purchase also
changes the opposing fleet, the land war and subsequent draws.

The forecast protected the next age at the time of each purchase.
Actual Dark arrival still slipped 6:54 under Refill. Yellow remained
ahead in every case. Check other maps and distinguish a safe launch
from an improvement in the whole game before changing the budget.

[Special payments](results/classic_pace_escort8_sea_paid.csv) ·
[Age arrivals](results/classic_pace_escort8_sea_ages.csv) ·
[Towns at minute 135](results/classic_pace_escort8_sea_town.csv)

In the towns file `reserve_iron` and `wood` count sampled refusals
from minute 95, and require instrumentation on that seat. The
`boat` and `citizen` fields count Blue losses to ships. The
`building` field counts Blue buildings for which a ship ID was
observed as the last attacker. Those three fields apply to Blue only.
