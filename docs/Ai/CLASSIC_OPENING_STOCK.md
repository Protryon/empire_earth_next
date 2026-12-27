# When opening resources support a second kind of soldier

The first [Stone tests](CLASSIC_STONE_PRICES.md) suggested two ways
to use wood more effectively. Start a gold mine earlier, or use
wood and gold for Slingers alongside Spearmen. We tested each
change by itself and then looked at how they interacted.

See the [default and independent check](#default-decision) for what shipped.

## Three hours on fresh maps

We ran 16 more matched starts to 180 minutes. We compared both sides
at the earlier game's last shared sample. [At 80 minutes](results/classic_stone_field_80.csv)
the full outcome and end time are still from the longer run. A cap
means both sides survived the time limit. We also report the
[full paired scores](results/classic_stone_field_long.csv).

The table shows the mean and median change per match. The net lead
subtracts lost unit costs and [wood added to stock](CLASSIC_STOCKPILES.md)
on each side. Relative military exchange uses the same adjustment
to income. Positive exchange favors Classic. Deaths count land
citizens killed by the enemy.

| Rule and start | Adjusted net lead | Raw exchange | Relative exchange | Own deaths | Enemy deaths | Army alive |
|---|---:|---:|---:|---:|---:|---:|
| Slingers on High | +19,173 / +19,568 | +3,608 / +2,520 | +5,339 / +4,554 | −27.8 / −34.5 | +17.9 / +7 | +46.1 / +38.5 |
| Slingers on Low | −15,494 / −2,277 | −3,241 / +773 | −4,705 / −2,076 | −8.4 / +7 | −51 / −8.5 | −30.9 / −22 |
| Early gold and Slingers on High | +12,295 / +7,020 | +7,636 / +5,448 | +7,788 / +6,588 | +20.8 / −10.5 | +28.8 / +9.5 | +18.1 / +26 |

Slingers across both resource levels changed 3 wins and 4 losses
to 2 wins and 3 losses. The other 11 ran out of time. At minute 80
the adjusted lead was up 1,284 on average with a median gain of 551.
At full length the mean was +1,840 but the median was −418.

* **High** kept its win and both losses became unfinished games.
  Classic still faced a stronger opponent in both. In one, on 3062,
  Classic kept 121 workers and 24 troops at the shared sample
  while the enemy had 187 and 80. The original player had two
  workers and no soldiers. The win on 3071 took 17.7 minutes longer.
  Excluding the best map, the mean gain in the lead was 6,692.
  Removing *all* wood deposits instead of just unused wood gave
  +18,710 / +13,749 across eight. By minute 80 Classic had spent
  795 more wood on average while ending with 773 less in storage.
  Both reached Bronze seven times by then. The relative exchange
  at this earlier cutoff was down on seven maps, despite gaining
  15 workers and ten troops on average.
* **Low** lost a win on 3064 and took another loss on 3065.
  Even though Stone deaths fell from 29 to 15.5 on average, the
  army was smaller on six of eight by the longer cutoff. The extra
  ranged troops did not produce the same sustained pressure as on
  High. These groups use different maps. The earlier test swapped
  resources on the same maps.
* **Both changes on High** saved one of two losses at the cap,
  gaining raw and relative exchange on seven of eight. The win
  came 23.1 minutes later. An extra 284 citizens died on 3072,
  enough to reverse the sign of the average. This deserves its
  own look even with a favorable median.

## Holding wood for the range

In the [first eight games](results/classic_stone_range_80.csv) we
compared against the unchanged player again. We tried keeping at
least a range's price in wood or the wood for three Slingers,
whichever was greater, before asking for ranged support. All four
High starts had a better net lead at 80 minutes, averaging +8,974.
Three Low starts did worse, averaging −4,996 over the four.
The eight control runs matched all 45,056 ticks through minute 80
from the longer simulations.

## Four more High starts

On [3076–3079](results/classic_stone_extra_80.csv), early gold alone
won the economic comparison on all four. It moved the first
credited gold from 21.7 to 13.1 minutes on average. Copper came
3.4 minutes later on average, with a median delay of 1.1. The
sample ends at 80 minutes, including for games still short of Bronze.

| Change | Adjusted net lead | Excluding all wood | Own deaths | Soldiers alive |
|---|---:|---:|---:|---:|
| Slingers | +7,274 / +372 | +6,149 / +748 | −4 / −7 | +30 / +28.5 |
| Earlier gold | +10,889 / +11,027 | +7,367 / +6,371 | −8.3 / −8.5 | +20.3 / +22 |
| Both | +9,536 / +5,871 | +5,036 / +1,179 | −2.5 / +1 | +37.3 / +34 |

On the Slinger line 3079 accounts for more than the entire mean
gain. Dropping that map leaves −58. With earlier gold the other
three still average +8,322.

## Did the short leads last?

On [the first eight High maps at 80 minutes](results/classic_stone_compare_80.csv)
early gold moved the adjusted lead up by 1,740 / 3,119. Yet across
[the full games](results/classic_stone_compare_long.csv) it was
down by 4,649 / 21,654. Two losses on 3060 and 3062 became caps and
two caps on 3061 and 3072 became losses. The same pair of changes
can produce a much larger swing than the typical result. Losing
3072 alone does not explain the lower median.

Keeping a range's price in reserve had a similar problem on
the second four High maps. At minute 80 the lead was up by
1,969 / 1,118. By three hours it was down by 10,814 / 22,057.
Classic also lost 3068, which previously hit the time limit.

## Default decision

Use the additional Slingers on a Prehistoric land start when the
initial wood covers the existing 650-wood fishing budget. This is
a resource check, independent of civilization bonuses. At the time
of the request check the actual Slinger price, leave 60 wood and
count the existing queue. [Purchasing](CLASSIC_PURCHASING.md)
still owns the spending. A lower start, a later starting age or
a different favorite unit keeps its prior replenishment policy.

We chose the wood condition after the initial split. On **eight
additional High maps**, the [80-minute scores](results/classic_stone_check_80.csv)
show a mean gain of 4,733 and a median of 2,303 in the adjusted
lead. The [three-hour results](results/classic_stone_check_long.csv)
give +19,838 / +32,586. Five of the eight improved, and the mean
remains +10,328 without the best map. The win on 3083 came 49.5
minutes sooner. The game on 3082 changed from unfinished to a win.
All other games in this set were unfinished in both versions.

These are the **16 High comparisons together**. The first eight
informed the choice. Only the last eight were a fresh verification
of the starting wood condition. The 16 use the same opponent on
both sides of each comparison. Each row shows mean and median
change per game, and the count of positive, tied and negative full
results for that measurement. For our own deaths, lower is better.

| Measure | By minute 80 | Full common sample | Positive / tied / negative |
|---|---:|---:|---:|
| Net lead excluding stored wood | +4,001 / +2,231 | +19,506 / +28,624 | 10 / 0 / 6 |
| Net lead excluding all wood deposits | +2,532 / +1,070 | +18,594 / +24,584 | 10 / 0 / 6 |
| Raw military exchange | +209 / +18 | +3,455 / +2,520 | 10 / 0 / 6 |
| Relative exchange excluding stored wood | +418 / −240 | +4,435 / +2,836 | 10 / 0 / 6 |
| Own citizen combat deaths | −7.6 / −6 | −30.8 / −34.5 | 5 / 1 / 10 |
| Enemy citizen combat deaths | +13.2 / +9 | +78.2 / +11 | 13 / 0 / 3 |
| Land workers | +13.1 / +5.5 | +27.9 / +20.5 | 12 / 0 / 4 |
| Army | +14.8 / +27 | +50.6 / +26 | 11 / 0 / 5 |
| Raids sent | +2.2 / +1 | +4.4 / +2 | 11 / 1 / 4 |

* Two wins, two losses and twelve caps became three wins, no losses
  and thirteen caps. The data support a better position in more
  games than they establish decisive victories. Removing the single
  best change still gives +13,703 in adjusted net lead.
* Fourteen per side reached Bronze by minute 80 and all eventually
  reached it. Stone training averaged 13.0 Slingers and 34.5
  Spearmen against 1.7 and 37.1. Through minute 80 the new player
  paid 860 more wood and held 637 less on average.
* Earlier gold alone remains a pilot. Across the same 16 maps it
  improved raw military exchange by +1,997 / +1,053. The relative
  result was +777 / −3,392 and the adjusted net lead fell by
  1,313 / 17,424. The number of wins and losses stayed level.
  [The food investigation](CLASSIC_FORAGE_SEARCH.md) follows the
  economic collapse on 3072.

For a production check we replayed 3060, 3063, 3068 and 3075 on High
and 3064–3067 on Low. Every one of the 45,056 ticks matched the
Slinger pilot on High or the unmodified opening on Low through
minute 80. The new log recorded 41 support requests on the High
runs and none on Low. Count training receipts to see actual payments.

## Replay

Use the [frozen simulator and lobby](CLASSIC_FRESH_STRATEGY.md#replay)
for 10,800 seconds with the same Classic opponent `a45d2e32fc`.
Use the tested player in seat one on even seeds and seat two on
odd seeds. Keep the opening state, random draws, map and opponent
the same within each pair. Enable both spending and deposit records.

* The control is `e4e70abf2b` as `camptoday`. Apply the
  [trial patches](../../tools/classic_ai/pilots/campaign) only in
  that seat. For 3060–3063 High and 3064–3067 Low, use `justsling`
  for Slingers. On High use `justsling` plus `campearly` as `campsling`
  to test both changes together.
* On 3068, 3071, 3072 and 3075 High and 3069, 3070, 3073 and
  3074 Low use `slingready` for Slingers. It reads actual prices
  and returns unfilled slots to the original request. Use it with
  `deckmine` as `deckmix` for the combined trial on High.
  Test earlier gold alone as `deckmine` on all eight High starts.
* To retain the cost of a range, apply `slingwood` to `slingready`
  against `woodctrl80` (the control) on 3060–3067 for 4,800 seconds.
  On the second four High maps use `slingwood` over `decksling` as
  `deckrange` at full length.
* The release uses the initial fleet budget as a gate for the
  Slinger experiment. For `decksling` use `dfc3766512` without the
  `stone.support` diagnostic, or the same release with the diagnostic
  as `decklive`. Test `decksling`, `deckmine` and `decksling` with
  the `deckboth` patch on 3076–3079 High at 4,800 seconds. Use
  `decksling` and `deckmine` separately on 3080–3087 High at full
  length.
* Score with [dispatch_panel.py](../../tools/classic_ai/dispatch_panel.py),
  once at the common sample and again with `--at-seconds 4800`
  for longer games. Use the [Stone profile](CLASSIC_STONE_PRICES.md#replay)
  at each cutoff. The results files use `trial` and `control` to
  identify pairs that share a control run. Epoch and first delivery
  times are milliseconds. Empty times mean the event had not yet
  happened at that sample.
