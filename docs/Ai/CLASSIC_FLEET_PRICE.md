# Paying for early iron and keeping the first fishing fleet

A shorter walk to iron can bring an earlier settlement and advance.
In this test it also exposed a separate weakness after the advance.
The fishing fleet grew at least as fast on average. The town then
lost it to warships. These results leave the iron rule open for a
repeat with better naval defense.

## An earlier drop site

`a4c49ff577` let a Prehistoric town pay for its first iron settlement
when the wood left over would cover a dock and three Stone fishing
boats at the player's actual prices. The control protected 400 wood.
Both paid full price. We kept the [opening food rule](CLASSIC_OPENING_CREW.md)
in both versions.

We ran each seat against `2d2eedfb2d` on seeds 66201–66216 and used
a two-control game on the same seed for comparison. Each start used
the same civilizations and resource setting in all three games.
There were 48 games and 32 comparisons. The change affected 17 starts
on 12 maps. The first iron settlement order came earlier in all 17.
The other 15 did not change.

| Time in seconds relative to the same seat | Matched starts | Mean | Median | Earlier | Later |
| --- | ---: | ---: | ---: | ---: | ---: |
| First iron settlement order | 32 | −202 | −47 | 17 | 0 |
| Stone completed | 32 | −3 | 0 | 6 | 4 |
| First sample with a live boat | 32 | −5 | 0 | 5 | 2 |
| Copper completed | 32 | −26 | 0 | 9 | 8 |
| Bronze completed | 30 | +18 | 0 | 7 | 8 |

The order for Stone never moved. The settlement time measures the
order, without assuming the foundation finished. Age times use the
completion event. Include only pairs that reached the event before
the earlier finish or minute 90. Seed 66210 ended a game before
minute 90. Keep both seats through minute 75.

## Where the food went

Count a newly produced boat once and follow its replacement ID after
an upgrade. Subtract enemy kills, then check against the reported live
population. That reconciled all 700 observations. Attribute deposits
to the worker that delivered them. All other food is in the land column.
Totals here use the measured side of all 32 comparisons.

| Minute | Opening | Launched | Lost | Alive | Fish delivered | Food from land |
| ---: | --- | ---: | ---: | ---: | ---: | ---: |
| 42 | Previous | 503 | 14 | 489 | 52,473 | 176,188 |
| 42 | Earlier settlement | 506 | 21 | 485 | 52,039 | 177,660 |
| 60 | Previous | 577 | 65 | 512 | 113,429 | 290,931 |
| 60 | Earlier settlement | 591 | 122 | 469 | 109,160 | 289,977 |
| 75 | Previous | 600 | 122 | 478 | 160,700 | 459,540 |
| 75 | Earlier settlement | 616 | 167 | 449 | 151,395 | 465,935 |

At minute 60, 4,269 of the 5,223 missing food came from fishing.
Copper frigates had killed 84 boats against 43. Stone war rafts
accounted for 34 against 18 and Bronze frigates for four on each
side. This establishes what sank the boats. It cannot establish
that moving a settlement earlier made the opponent buy a frigate.
The two strategies can diverge well before the sea fight.

Over both seats, average the change in our lead on each map.
At minute 60 the mean and median change were −279 and −29 for food,
−20 and zero for metal, and −544 and −14 for deposits less stock.
At the earlier finish the army lead changed by −7.0 at the mean and
zero at the median. The metal lead changed by −523 and zero. Raw
military exchange changed by −1,350 and −453. The income adjustment
after stock growth put it at −2,469 and −439. At five hours the score
was 14 wins, 15 losses and three at the limit. Two maps improved,
two declined and 12 tied.

* [Games](results/classic_pace_fleet_price_games.csv),
  [first changes](results/classic_pace_fleet_price_orders.csv),
  [score](results/classic_pace_fleet_price_score.csv),
  [matched positions](results/classic_pace_fleet_price_cases.csv) and
  [map summaries](results/classic_pace_fleet_price_measures.csv)
* [Event times](results/classic_pace_fleet_price_early.csv),
  [economies at the same minute](results/classic_pace_fleet_price_balance.csv),
  [boat histories](results/classic_pace_fleet_price_boats.csv) and
  [population and deposits](results/classic_pace_fleet_price_fisheries.csv)

## A ship to defend a working fishery

We replayed eight starts selected for fishing losses. The opponent
still ran the old policy. Our side kept the earlier settlement rule.
Giving the town permission to order an affordable ship immediately
changed no commands. Four towns changed orders when allowed to
protect wood for a ship. Two made the special purchase. The change
lasts one decision at a time and needs fresh evidence of a threat.

The test required four boats, no existing warship or paid naval
replacement, a usable dock, and a visible enemy ship in the same
water within 12 tiles of a boat it can hurt. Use the class the dock
can actually train. A Copper town can still be making rafts. Protect
wood only with enough iron on hand and enough wood income to afford
the ship within four minutes. Check workers and immediate home defense
first. See [the war raft accounting check](CLASSIC_GAME_8_FLEETS.md#count-a-raft-even-when-nobody-requested-a-scout)
for the distinction between a purchase and an existing order.

| Changed seat at minute 75 | Boats lost before | After | Change in fish | Change in all food | Change in soldiers |
| --- | ---: | ---: | ---: | ---: | ---: |
| 66204 / 1 | 20 | 5 | +1,140 | +731 | +4 |
| 66207 / 2 | 8 | 5 | +40 | +317 | +4 |
| 66211 / 1 | 12 | 20 | −420 | −814 | −11 |
| 66213 / 1 | 11 | 9 | +219 | +324 | −5 |

The first changed commands were work on farm plots. Three resumed
within 52 seconds. The fourth plot was reported as occupied by the
enemy. At minute 75 the eight seats had seven extra boats, 979 extra
food from fish and 558 extra food overall. Fifteen fewer boats died
in 66204 alone. Exclude that one start and the totals show three
more losses and 161 less food from fishing. Twenty minutes after
the first difference the four affected towns had 75 soldiers
against 95 and lost 37 citizens against 34. Their raw military
exchange improved from +490 to +2,945. Keep the costs visible.

The second replay used the regular payment path, the four-minute
limit, the dock queue check and the corrected ledger. All 160
population observations and all 50 matched windows reproduced the
pilot values. The next check compares the ship rule by itself
against `716ee7084c` on 66701–66716.

* [Replay checks](results/classic_pace_fleet_price_checks.csv),
  [first commands](results/classic_pace_fleet_price_first.csv),
  [fish and food](results/classic_pace_fleet_price_catch.csv)
  and [matched follow-up](results/classic_pace_fleet_price_follow.csv)

## Did the replacement reach the boats in time?

We ran the final check of the Copper and Bronze rule (`bbdbbfe460`)
against `716ee7084c` alone on Continental starts 66701–66716. As in
the first panel we played both seats against an unchanged opponent
and ran a control mirror. We kept the first iron settlement unchanged.

The new policy finished 12–14 with six games open after five hours.
There were two better maps, ten tied and four worse. Commands changed
in 12 of 32 seats. Ten of those first differences involved a repair
and two involved building. All twelve had logged a reason to protect
wood for a warship. Only four logged a special purchase. All four
filled existing requests for Copper frigates.

| Changed seats at minute 90 | Control | Trial | Median paired change |
| --- | ---: | ---: | ---: |
| Fishing boats lost | 140 | 93 | −3.5 |
| Boats working or available | 148 | 165 | +1.5 |
| Fish delivered | 68,500 | 71,052 | +170 |
| All food delivered | 329,476 | 337,111 | +327 |
| Land workers | 1,973 | 2,050 | +4.5 |
| Army | 604 | 604 | −5 |

Use the first saved-wood log as the shared warning time in each
pair. Count newly completed warships from that point. The same five
towns launched a ship within five minutes in both versions. In the
four special purchases the next ship arrived 2.1 seconds later, at
the same time twice and 40.7 seconds later. Across all 12 changes
the mean wait fell by 107 seconds and the median paired wait by
6.2 seconds. One town accounts for nearly 13 minutes of the saving.

The boat losses are worth following up. Eight of the twelve changed
seats lost fewer boats, three lost more and one tied. The payment
rule failed its immediate test of bringing help sooner. In a future
test, track whether existing ships protect nearby boats and how long
they spend away. Keep this extra wood reservation out of the default
for now. The existing Stone order stays in place. This study did
not test island policies.

See the [first launches](results/classic_pace_fleet_price_alarms.csv),
[boat snapshots](results/classic_pace_fleet_price_fish.csv),
[command differences](results/classic_pace_fleet_price_changes.csv),
[seats](results/classic_pace_fleet_price_alarm_cases.csv) and
[map comparison](results/classic_pace_fleet_price_comparison.csv).
