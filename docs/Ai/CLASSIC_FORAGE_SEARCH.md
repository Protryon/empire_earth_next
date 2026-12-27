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
