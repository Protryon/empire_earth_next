# Food when the first two berry patches are full

Two starts had 12 workers on berries and no further safe food jobs.
The opening had enough wood, so the purchasing rules banked food for
Stone. More miners alone could not solve this shortage.

On 3072, with [earlier gold](CLASSIC_STONE_PRICES.md), the town
knew of two occupied patches, six workers on each. The AI could see
elephants near home but avoided them. A short scouting move to
50,26 during minute nine brought ostriches into reach. The first
extra gather order came about 20 seconds after the move.

## Keep short searches separate from ordinary exploration

The [first trials](results/classic_opening_search_30.csv) let an
idle worker check up to two unexplored spots within 16 tiles of
home between minutes eight and fifteen. Use the existing checks
for a clear route, home alarms and dangerous sites. Only try it
with exactly twelve assigned to food, no safe herd close to a
drop site and fewer than three active berry patches.

* The first rule required 400 wood. With early gold on 3072 it
  brought Stone forward 2.4 minutes. By minute 30 food delivered
  rose from 2,075 to 3,152 and land workers rose from 26 to 46.
  Boats fell from nine to three. The [long games](results/classic_opening_search_long.csv)
  show a recovery from a loss around minute 108 to an unfinished
  game. Classic remained far behind at three hours.
* On the original player the same scout rule gained 843 food on
  3072 but lost 94 on 3081 at minute 30. Waiting for food staffing
  to stay at twelve or below for a full minute before acting,
  with no wood requirement, gained 713 and 1,104 food respectively.
  These two maps motivated the rule.

The [next High tests](results/classic_opening_search_high.csv)
screened 64 fresh maps for the original 400-wood trigger. Only three
triggered. On two of them, 3126 and 3192, ordinary expansion would
already have opened more jobs. On 3126 the extra search cost 566
food at minute 30, and on 3192 it cost 716. On 3152 the change
added 255. A minute of patience still left two weaker openings.
Each comparison includes the same [Stone orders](CLASSIC_OPENING_STOCK.md)
on both sides.

## Low resources

For [the Low comparison](results/classic_opening_search_low.csv),
test 16 unselected starts and 12 additional starts chosen because
the immediate rule issued a scouting move. These use no wood floor.
The table includes only the starts where each respective rule
issued a move. The control is unchanged on each map. The two rows
therefore cover different sets of games. Gains are per game at
minute 30, shown as mean and median.

| Rule | Starts | Trips | Workers scouting | Food | Land workers | Boats | Soldiers |
|---|---:|---:|---:|---:|---:|---:|---:|
| Immediate | 18 | 29 | 27 | −35.9 / +19.5 | −0.6 / 0 | +0.9 / +0.5 | +0.7 / 0 |
| Wait a minute | 12 | 21 | 17 | +75.6 / +62.5 | +1.9 / +0.5 | +0.8 / +1 | +1 / 0 |

Every worker who scouted made a later deposit by minute 30. Four
in the immediate trial and one in the delayed trial also died in
combat by that point. A later death can occur during another job.
On all 16 unselected starts the immediate rule averaged −29 food
and the delayed rule +16. Both medians were zero. Keep testing
through Copper before treating this as general advice.

## Default after the longer trials

On Prehistoric land openings using the Spearman plan, Classic now
gives ordinary expansion **three minutes** to find food before it
uses another worker to explore. Start counting at minute eight.
Each assignment review must see at most twelve workers on food and
at least 400 wood. Reset the clock if either condition breaks. These
are the conditions under which [purchasing](CLASSIC_PURCHASING.md)
already slows hiring. No hiring limit or purchase priority changed.

Send a scout only with a full twelve assigned, an idle worker,
fewer than three active berry patches and no nearby herd returned
by the hunt search. Use the existing home alarm, route and
destination checks. Stay on the worker's continent within sixteen
tiles of town. Allow at most two accepted moves, at least 45 seconds
apart, and stop at minute fifteen. A refused move leaves the worker
available. Earlier scouting for food and iron is unchanged.

### Why require wood throughout the wait

[At 80 minutes](results/classic_scout_patience_80.csv) the one-minute
rule increased early staffing on Low starts but left Classic behind
on 14 of the 19 affected maps. The table only counts games where the
given rule sent a scout. Each cell shows mean and median changes.
Food counts deliveries at minute 30. The lead deducts combat losses
and [wood left in stock](CLASSIC_STOCKPILES.md) on both sides.

| Wait without a wood floor | Starts | Food | Workers at 30 | Lead at 80 or earlier finish |
|---|---:|---:|---:|---:|
| One minute, Low | 19 | +38 / 0 | +1.4 / 0 | −3,568 / −2,311 |
| Three minutes, Low | 12 | +26 / −5 | +1.2 / 0 | −2,016 / −1,029 |
| Three minutes, High | 9 | +168 / +213 | +2.2 / +2 | +6,678 / +6,734 |

The Low results have a counterpoint. Two early losses survived to
the time limit under the one-minute rule, one under the three-minute
rule. A last-second check for 400 wood still sent scouts on eight of
the nineteen Low maps. Checking over the entire wait left all
nineteen unchanged for the first 1,057 ticks and skipped one of
the nine High games. This is a stock check in play. It does not
read the lobby setting.

### Three hours on the eight affected High starts

The [long comparisons](results/classic_scout_patience_180.csv)
isolate the scout on the [Stone mix](CLASSIC_OPENING_STOCK.md)
before changes to construction. Only two of the eight maps were
the original motivating cases. All ten scouts deposited again
by minute 30. One was killed by that point. Together they made
eleven trips and delivered 576 food after scouting. Other
workers and subsequent decisions also contribute to the changes.

| Measure | Mean difference | Median difference | Games higher |
|---|---:|---:|---:|
| Food at 30 | +155 | +154 | 5 |
| Workers at 30 | +2.2 | +1.5 | 5 |
| Minutes to Bronze, censored at shared end | +4.7 | +2.0 | 4 |
| Military exchange | +14,102 | +14,908 | 7 |
| Exchange at relative income after stored wood | +26,616 | +28,141 | 6 |
| Own worker losses at replacement cost | −562 | −1,750 | 2 |
| Workers still alive | +28.8 | +25 | 4 |
| Soldiers still alive | +82.9 | +88.5 | 5 |
| Lead after stored wood | +69,752 | +69,039 | 5 |
| Lead excluding all wood | +67,803 | +65,128 | 5 |
| Lead after all stock growth | +42,474 | +36,611 | 6 |

3081 became a win at minute 161. Five games ran to time. Both
losses stayed losses, with 3359 ending 55 minutes earlier despite
better military trade. Three maps lost ground. Leaving out the
largest gain still gives +49,134 mean lead after stored wood.
The sample is conditional on a rare opening and includes maps used
to devise the rule. These numbers cannot project an overall win rate.

### Interaction with construction

We [ran all eight again](results/classic_scout_construction_180.csv)
with the [construction fixes](CLASSIC_FACTORY_QUEUE.md) in both
players under test. The fixed opponent stayed the same. The lead
after stored wood changed by +64,330 mean and +69,039 median.
Excluding wood entirely gave +62,700 and +65,128. Excluding all
stock growth gave +38,184 and +36,611. Leaving out the best
game still gave +42,937 mean after stored wood. Military exchange
improved by 11,809 raw and 23,848 at relative income on average.

The win on 3081 and the two losses repeated. Construction changed
the trajectories on just 3126. The scout's lead difference there
worsened from −16,487 to −59,866. The changes began after minute
82 in the scout game and 100 in the control, long after the food
search ended. For these comparisons use `072b251fca` as
`fullcorner` and `5fe4077630` as `latefood`. These are repeated
tests of the same starts, so they contribute no new maps to the
sample.

### Reproduce the longer checks

Use the [same paired setup](#replay) as above. The control is
`51bb236cef` as `decklive` or `mealbase`. For 3072 and 3081
reuse the [Stone comparisons](CLASSIC_OPENING_STOCK.md#replay)
as `slingready` and `decksling`, respectively. Use `foodlook`
for the immediate trial `deckfood` and `holdmeal` for the
one-minute trials `deckwait` and `waitfresh`. Apply `slowmeal`
on top of `holdmeal` for the three-minute trial `waitthree`.
Then try either `bankhunt` at departure or `stuckfood` for
the entire wait. The latter is `mealtrial` in the long table.

* Screen the previous cases plus 3268–3299 Low. Try three minutes
  on the nineteen Low cases and the seven High cases including
  3228 and 3263. Also screen 3300–3555 High for 900 seconds.
  Six of those 256 fresh starts sent a scout with the three-minute
  trial. Check the wood variants on the cases in the table.
* Run the 80-minute pairs for 4,800 seconds. Repeat the eight
  active High pairs with continuous wood for 10,800 seconds,
  plus the earlier variants on 3072 and 3081. Check the 5,632
  tick prefix of the active three-minute comparisons. Use
  [opening_search.py](../../tools/classic_ai/pilots/recovery/opening_search.py)
  on the paired reports. The [Lua checks](../../tools/classic_ai/food_scout_tests.lua)
  cover clock resets, route danger, alarms, refused moves and the trip cap.

## Replay

Use the [same simulator and opponent](CLASSIC_FRESH_STRATEGY.md#replay)
as the Stone tests. The tested seat is one on even seeds and two on
odd seeds. The [patches](../../tools/classic_ai/pilots/campaign)
apply only to that seat.

* For 3072 and 3081 High, compare the `e4e70abf2b` control with
  `foodlook` and `holdmeal`. Also compare the `deckmine` gold trial
  with `foodlook` applied on top as `foodgold`. For 1,800 seconds
  instrument the two controls using `foodread` as `foodread` and
  `foodore`. All four observations matched plain runs for 2,112
  ticks each. Compare the full 10,800-second versions of the first
  and third pairs as `camptoday` against `pantry` and `deckmine`
  against `pantrygold`.
* For High, run `foodlook` for 900 seconds on 3122–3153 and
  3186–3217. Use the starts with a successful `home.scout`
  at or after 480,000 ms. Compare the release `dfc3766512`
  (`decklive`) with the `foodlook` and `holdmeal` patches as
  `deckfood` and `deckwait` for 4,800 seconds. The three extended
  `foodlook` games matched the original runs for 1,057 ticks each.
* The first Low set uses 3091, 3092, 3095, 3096, 3099, 3100, 3103,
  3104, 3107, 3108, 3111, 3112, 3115, 3116, 3119 and 3120.
  Use `e4e70abf2b` as `foodplain`, plus `findmeal` or `holdmeal`
  separately, for 1,800 seconds. Compare the original `foodlook`
  to the same control on 3092 and 3103. For the second set run
  `findmeal` for 900 seconds on 3154–3185 and select every start
  with a successful trip. Repeat those comparisons for 1,800
  seconds, naming the longer immediate trial `findmeal30`. Each of
  the twelve extensions matched the first 1,057 ticks.

Run the [paired scorer](../../tools/classic_ai/dispatch_panel.py)
at the common cutoff. The [opening check](../../tools/classic_ai/pilots/recovery/opening_search.py)
matches every extra marker to a distinct successful single-worker
move on the same tick and to the same tile. It counts later credits
by that worker through the first half-hour. A worker sent twice
counts once per game. Food and staffing at each named minute are
from the corresponding half-minute observation. The age times are
in milliseconds.

```sh
p=tools/classic_ai/pilots/recovery
python3 -IB "$p/opening_search.py" "$runs" profile.csv "$first" "$second"
```
