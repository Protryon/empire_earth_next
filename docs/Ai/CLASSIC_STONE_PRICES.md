# What early gold and Slingers buy in Stone

The December 19 player [mined gold earlier and trained Slingers](CLASSIC_GENERATIONS.md).
Two decisions could explain the results. Move two woodcutting jobs to
gold while still in Prehistoric, or spend some wood and gold on Slingers
alongside the first Spearmen. We tried them separately and together.

See the [longer games and default decision](CLASSIC_OPENING_STOCK.md)
for the follow-up.

## First check against the December 19 player

The [four historical replays](results/classic_stone_prices_historical.csv)
include both seats that were far behind on resources at four hours
and two earlier wins as a comparison. We deliberately picked two
weak positions. Use these to diagnose the opening.

* Early mining brought the first gold delivery forward from minute
  28.5 to 15.2 on average. On 3046 in seat one a deficit of 76,169
  at the matched sample became a lead of 68,547 and a win in minute
  169. On 3042 in seat two the lead changed from −89,726 to +30,859.
  Neither side won that game within three hours. Both earlier wins held.
* Adding Slingers to the same change lost 3046 at about minute 123.
  A single map can swing by more than the typical gain across a panel.

## Classic against the opponent from the strategy change

The [screening scores](results/classic_stone_prices.csv) compare
each candidate to `e4e70abf2b`, playing against `a45d2e32fc`.
We used 16 maps. The first eight ran on both High and Low with the
same map, player positions, civilizations and starting RNG. The next
eight were fresh, four per resource level. That makes 24 paired starts,
including eight correlated pairs of starts. The common cutoff is
minute 80 or the last sample both games reached.

Net lead compares deposits after charging both sides for lost units.
Here it [excludes wood added to stock](CLASSIC_STOCKPILES.md).
Military exchange measures the enemy's military losses minus ours.
The relative version uses income after the same wood deduction.
Each cell shows the mean and median change per game.

| Change | Net lead | Raw military exchange | Relative exchange | Citizen combat deaths | Enemy citizen combat deaths | Army alive |
|---|---:|---:|---:|---:|---:|---:|
| Early gold, High | +4,989 / +6,918 | +368 / +298 | +726 / +435 | −9.4 / −12 | +19 / +3 | +25.3 / +13.5 |
| Early gold, Low | −495 / −1,490 | −105 / −93 | −165 / +102 | −6.8 / 0 | −1.4 / −5 | +8.6 / +4.5 |
| Slingers, High | +2,106 / +483 | −498 / −470 | −247 / 0 | −5.4 / −4 | +10.8 / +2 | +10.8 / +15.5 |
| Slingers, Low | +1,233 / +2,214 | +161 / +700 | +203 / +371 | −5.4 / −4 | +5.8 / +9.5 | +17.5 / +8 |
| Both, High | +5,990 / +9,565 | −322 / −250 | +498 / +132 | −12.7 / −8 | +13.4 / +4 | +31.2 / +20.5 |
| Both, Low | −1,638 / −2,095 | +33 / +153 | −433 / −354 | −4.3 / −1 | +0.8 / −1.5 | +22.4 / +17 |

### Spending on Slingers

* Count Spearmen already out, paid at buildings or requested. With at
  least four, use new standing orders to work toward one Slinger per
  two Spearmen. Count all three sources of Slingers too. No extra
  slots. The purchase pass still charges the actual cost and protects
  the advance. A group asking for a specific fighter keeps its request.
* In Stone the tested player trained 13.1 Slingers instead of 2.2
  and averaged 39.8 Spearmen either way. Stone raids rose from 3.1 to
  3.7, with all raids by the matched sample up from 4.7 to 5.7.
  Workers alive rose from 123.5 to 134.2. The army rose from 32.9 to
  47.0 while the opposing army fell from 39.0 to 35.1.
* Additional wood spent averaged 588. Wood delivered grew by 458
  while the final stock fell by 107. Gold paid rose by 345. The
  adjusted lead improved on 14 of 24, averaging +1,670 with median
  +1,487. Removing the best game left +1,316 on average. Excluding
  **all** wood deliveries gave +1,353 / +1,395. Removing stock
  growth in all five resources gave +2,567 / +2,021.
* Both reached Copper on 23 starts. The mean time using 80 minutes
  for any unreached age was 53.2 versus 53.3. Bronze appearances rose
  from 17 to 20. There was a loss before the cutoff on 3022 Low.
  The combined trial won 3025 Low before the cutoff. No other games
  in this table finished early.
* A separate check on the eight new maps alone gave +3,146 / +3,471
  for Slingers, +1,346 / −1,490 for early gold and −989 / −5,138
  for both. The larger army in the combined trial did not always
  protect the economy. Early gold alone on 3050 left 60 soldiers
  at minute 80, up from ten, but only one soldier at minutes 30, 35
  and 40. At minute 40 the town held 892 food and 910 iron. The
  purchase reports showed repeated deferrals for the Copper reserve.

### Mining and emergency orders

The [other trials](results/classic_stone_prices_alternatives.csv)
share these maps and are exploratory.

* The early mining trial starts with 18 gatherers, 400 wood and
  less than 400 gold. On 3023 Low the first half-minute snapshot
  with an iron delivery slipped from minute 22 to 34. Requiring
  two assigned iron miners or 150 iron in stock restored minute 22.
  This version gained on seven of the eight High starts, tying one.
  On Low three improved, one tied and four declined.
* We tried a single gold miner once iron was staffed, with the second
  at 90 iron. Across 24 starts, the adjusted lead improved on 14,
  tied on four and fell on six. The mean rose 1,869 and the median
  410. The four fresh High starts averaged −6,286 and the four fresh
  Low starts +2,856. The staffing change still needs a reliable
  explanation for the effect on early fighting.
* During a home alert in Stone we let a town with fewer than eight
  soldiers spend on one affordable replacement when it could recover
  the money ahead of the slowest resource. The earlier
  [tests of emergency Spearmen](CLASSIC_STONE_DEFENDERS.md)
  showed that a continuous exception can hold the town in Stone.
  The income check still allowed 19 relief payments on 3050. Copper
  had arrived at minute 51. With the exception the town remained
  in Stone at minute 80. Citizen combat deaths rose from 51 to 125.
  On 3021 the change saved 37 citizens. Keep the income check
  experimental in Stone.

## Replay

Use the [frozen PGO simulator, opponent and lobby](CLASSIC_FRESH_STRATEGY.md#replay)
for 4,800 seconds. Start with the Lua modules from `e4e70abf2b` as
`camptoday` in the tested seat, even seeds in seat one and odd seeds
in seat two. Use the [campaign patches](../../tools/classic_ai/pilots/campaign)
only there. Apply `campearly`, `justsling`, `camiron` or `campone`
separately. For `campsling` apply both `campearly` and `justsling`.
For `goldguard` add `goldguard` to `campearly`.

* Seeds 3020–3027 alternate High and Low starting with High.
  Repeat the other resource level for each seed. The second set
  uses the same scripts in order as `xectrl`, `xegold`, `xesling`,
  `xeiron`, `xeone` and `xeboth`. The
  [opening check](../../tools/classic_ai/pilots/recovery/starting_resources.py)
  compared configurations, unit states, terrain regions and starting RNG.
* Seeds 3050, 3051, 3053, 3052, 3054, 3055, 3057 and 3056 alternate
  High and Low in that order. Omit `camiron` here. Test emergency
  orders on 3050, 3021, 3054 and 3027 in that order against early
  gold alone.
* For the historical cases use the [December 19 opponent](CLASSIC_GENERATIONS.md#replay)
  for 10,800 seconds with the same resources as that study. Run
  3042 in seat two, 3046 in seat one, 3040 in seat one and 3041
  in seat two.

Run the [paired scorer](../../tools/classic_ai/dispatch_panel.py)
for each pair of policies and use explicit seat order for historical
replays. The [profile](../../tools/classic_ai/pilots/recovery/stone_profile.py)
uses accepted training counts between the exact Stone and Copper
events. `first_gold` and `first_iron` are first credited deposits.
Times are simulation milliseconds. `below_eight` and `below_two`
count half-minute Stone observations. `weak_with_stock` counts the
first group with 130 food and 30 iron or more, enough at list price
for a Spearman and two citizens. This does not prove that the
barracks was free. `reserve_reports` counts purchase reports under
a home alert that mention any reserve. Each report can cover many
orders. The profile checks the deposit and citizen totals through the
scored sample. Only the result and end time describe the full run.

```sh
p=tools/classic_ai/pilots/recovery
python3 -IB "$p/stone_profile.py" "$runs" "$scores" profile.csv --also "$reversed" "$fresh"
```
