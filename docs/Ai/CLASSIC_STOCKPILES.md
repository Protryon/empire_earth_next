# When Classic brings home more than it can use

The extra deposits in the latest worker tests mostly stayed in the
storehouse. The larger gains since shared strategy survive the same test.
Check both players before crediting a better economy.

## Results

Each cell gives the mean and median change per game in that order.
Each pair compares one changed seat against a fixed opponent on the same
start at the same simulation time. The first four rows have overlapping
maps. The last row has a different control and includes four-hour replays.

| Change | Net after losses | Exclude added wood stock | Exclude all wood deposits | Exclude added stock of all resources |
|---|---:|---:|---:|---:|
| [Placement, 8 busy maps](results/classic_stock_placement.csv) | +9,212 / 0 | +6,399 / 0 | +6,318 / 0 | +1,816 / 0 |
| [Crew orders alone, 16](results/classic_stock_crews.csv) | −970 / −1,680 | −2,642 / +4,702 | −2,066 / +1,492 | −3,000 / −37 |
| [Placement and crews, 24](results/classic_stock_combined.csv) | −2,391 / −4,847 | −5,048 / −924 | −4,122 / −3,478 | −6,810 / −8,171 |
| [Crew orders alone, 8 extended](results/classic_stock_crews_longer.csv) | −7,754 / −1,728 | −4,427 / −8,263 | −6,475 / −8,846 | −9,142 / −17,006 |
| [All changes since shared strategy, 48](results/classic_stock_architecture.csv) | +17,493 / +11,481 | +17,672 / +11,481 | +16,320 / +6,896 | +10,605 / +8,821 |

The [combined comparison](CLASSIC_CREW_ORDERS.md) includes eight maps
selected for heavy traffic, eight where placement alone made no change,
and [eight new maps](results/classic_crew_fresh.csv). On those last
eight the mean and median excluding added wood stock were −16,260 and
−28,667. All [38 conflicting selections](results/classic_crew_fresh_sites.csv)
disappeared. A win became a timeout. On the first 16 alone, net after
discounting wood was +558 / +5,906. On all 24 the adjusted net improved
on 12 and fell on 12. Ending wood rose on 20.

| Mean change on our side | Deposited | Wood delivered | Wood paid out | Wood added to stock | Gold delivered | Iron delivered |
|---|---:|---:|---:|---:|---:|---:|
| Placement, 8 busy maps | +3,097 | +3,242 | +903 | +2,280 | +368 | −44 |
| Crew orders, 16 | +4,262 | +1,959 | −910 | +2,770 | −42 | −200 |
| Both, 24 | +2,674 | +2,982 | −685 | +3,593 | −195 | −445 |
| Since shared strategy, 48 | +6,603 | +597 | — | −212 | +2,444 | +1,217 |

The [48-map comparison](CLASSIC_FRESH_STRATEGY.md#four-hours-on-all-48)
ends at `7a4ffa8308`, before these placement and crew changes. It checks
the accumulation of several policy changes since `a45d2e32fc`. These
data do not isolate the effect of any one rule. We used saved balances
for the 48 and left purchase totals blank.

## Accounting

* A deposit is the actual credit including a drop-site bonus. The
  [net lead](CLASSIC_EXCHANGE.md) subtracts military, worker and support
  losses at replacement cost and compares the result with the opponent.
  It leaves surviving strength, citizen deaths and wins as separate measures.
* For each player, count positive growth in each stock from its opening
  balance, up to the deposits of that resource. This conservatively treats
  new reserves as unused. Depleting a starting grant earns no bonus.
  Refunds and other income can add to stock, so we cannot identify which
  specific loads got spent.
* `net_less_stored_wood` deducts our added wood stock and adds back
  the enemy's. `net_without_wood` strips all wood deposits from both sides,
  even those that paid for useful buildings. `net_less_stored` applies
  the stock rule to all five resources. These are checks on the conclusion.
  Future reserves can still be valuable.
* `relative_exchange_less_stored_wood` uses each side's deposits less
  its own added wood stock in the [relative exchange](CLASSIC_EXCHANGE.md)
  calculation. Raw military loss costs are unchanged. Leave the relative
  measure blank if either economy has no production after adjustment.
* `paid_wood` sums the engine's periodic purchase records. Check the
  actual spending clock for each player in both games. The last
  report can precede the stock sample by up to 32 seconds. Spending can
  include a later cancellation. The [class breakdown](results/classic_crew_combined_payments.csv)
  shows what the money bought on the first 16 combined maps.

## Reproduce

[Full game panels](../../tools/classic_ai/dispatch_panel.py) print these
measures by default. A checkpoint that skips the opening still uses its
own interval accounting. To recheck a saved panel, keep its original CSV
and both `economy.csv` files. With `--payments` also keep both logs.

```sh
python3 -B tools/classic_ai/stockpiles.py "$runs" "$panel" "$out" --payments
```

For the [extended crew set](results/classic_crew_longer.csv), add
`--longer openland openhold --longer bothland bothhold`. For the
[48-map set](CLASSIC_FRESH_STRATEGY.md#replay) use
`--longer control past240 --longer gateactual town240` and omit
`--payments`. Only records with a verified replay prefix use a longer run.
The exact paired timestamp still comes from the original panel.
