# When a Granary stays at one hit point

The [build queue fix](CLASSIC_GRANARY_RETRY.md) let Classic finish
its site search. An older problem can stop the search from even
entering the queue. When food is short and there is no open safe
plot, one unfinished Granary anywhere in town can hold up all
extra Granaries for the rest of the raid.

In the High rematch on map 1323416794, the second AI started a
five-plot site at **(43,45)** at 74:08.681. It received 14 repair
orders. When it was lost at 92:17.438 its health was one, and no
one had dropped food there. This lasted 18:08.757. At 101:04.631
Classic started a second site on those tiles. The trace counted
63 demand reports with `granary=building` in the game. These
reports are observations and can include healthy construction.
The [original human game](CLASSIC_GAME_3.md) predates this
diagnostic. The rematch establishes a way this can happen,
without identifying the player's exact cause.

## What changed

In [ab0824fb50](../../data/ai/classic_lua/econ.lua) the regular
expansion test still requires Copper or later, food below demand,
no safe farm vacancy, all current food capacity spoken for, at
least ten spare gatherers, and no queued Granary. Fishing
economies and Deathmatch cannot use the backup rule.

* If the only unfinished Granary is at one hit point, remember
  the ID and time. A different foundation starts its own wait.
  Observing construction progress clears the timer.
* At least three minutes later, check for a recent attack in
  the area or a nearby known enemy. Require enough wood for two
  Granaries. Request the backup only once while this foundation
  is stalled. Leave the original in place. If it starts making
  progress before the backup reaches the builder, cancel the request.
* The [builder](../../data/ai/classic_lua/build.lua) tries tiles
  4–8 from town, then 9–13 if necessary. It checks exact field
  footprints, requires at least three plots, and excludes danger,
  known enemies and repeatedly stalled sites. A completed search
  with no safe match ends the request without expanding the claim.
  An interrupted search retains the ordinary budget retry.
* Normal Granaries still aim for seven or eight plots. The smaller
  ring is an emergency option when both the big site and its food
  are unavailable. Existing builders, costs and ordinary repairs
  still apply.

## Site choice under the same raid

In the [72:00–90:30 comparison](results/classic_backup_early.csv) use
`turngranary` as the baseline. The row named `control` uses
the older script that wrote the save. All candidates reached
Bronze at 81:16.010. Adding only the waiting log matched
`turngranary` on every tick.

| Search | First backup | Planted | Food received there | All food | All deliveries | Land workers lost | Military lost |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Prior default | None | — | — | 3,077 | 10,127 | 19 | 36 |
| Normal search | (39,48) | 7 | 0 | 3,187 | 11,782 | 22 | 45 |
| Home rings | (55,20) | 3 | 195 | 3,097 | 10,912 | 8 | 24 |

The seven-plot site was close to the threatened foundation. It
was destroyed before receiving a load. Dropping the danger
requirement or preferring four plots before widening the search
left that outcome unchanged. The three-plot site received 13
loads from three workers. The town gained only 20 food over this
window. Workers can change destinations or leave other jobs to
build. A receipt proves where a load landed. It cannot tell us the field where
it grew or how much extra food the policy caused.

In the [83:08–120:00 replay](results/classic_backup_late.csv) the older
foundation was already standing. The new timer began on reload.
The best site in a combined search near town was unsafe. Looking
at the inner ring separately found (55,20). It received 615 food.
Two later backups received another 615 and 135. The town delivered
9,205 food against 5,461 and 34,181 total against 21,676.
Land worker losses fell from 55 to 24. Military losses rose
from 71 to 84, but 39 military units remained against two and
the cost exchange rose from +1,285 to +5,850. The final version
matched `neargrain` on every tick of both replays.

## A complete rematch from Prehistoric

In the [two-hour game](results/classic_backup_high.csv) only player two's
build and economy modules changed. Keep this separate from the
two overlapping saves. The first different tick was 78:51.971.
Both sides of the comparison reached Bronze at 81:16.010 and
played to the cap.

| Player two | Prior default | Backup |
| --- | ---: | ---: |
| Food deposited | 19,547 | 21,131 |
| Total deposited | 51,857 | 58,730 |
| Opponent deposited | 107,536 | 109,220 |
| Workers gathering | 82 | 136 |
| Land workers lost | 102 | 88 |
| Boats lost | 14 | 15 |
| Buildings lost | 65 | 40 |
| Military lost / left | 155 / 2 | 142 / 5 |
| Military exchange | +805 | +3,135 |

The [site ledger](results/classic_backup_high-sites.csv) shows **765**
food at (55,20) and **660** at (49,19), both three-plot backups.
Those 1,425 receipts and the 1,584 gain across the economy measure
different things. In the [worker histories](results/classic_backup_high-jobs.csv)
distant combat deaths following repair orders fell from 20 to
10 while those following gather orders rose from 18 to 20.
The opponent still delivered almost twice as much as Classic.
The stronger economy alone did not solve base defense.

The cleaned version matched all 8,439 ticks of the prototype
from Prehistoric. A save at 81:00 produced the same 2,737
remaining checks as the uninterrupted run. The save includes
the earlier request, before the first delivery at the backup.

## Testing ordinary expansion

Across the [16 Low starts](results/classic_backup_low.csv), all ticks
matched the previous default in every game. On 15 maps all
non-profile decisions also matched apart from save messages.
In game 517 at 149:02.561, one extra request came through. It
found no safe home site and made no purchase. The [209 queue
entries](results/classic_backup_low-sites.csv) include that skipped
request, compared with 208 for the previous default. Land
losses, deposits, Bronze timing, one win, one loss and 14 games
at the cap all held steady.

The 16 Low games check for unintended changes to ordinary play.
They give no estimate of the benefit of completing a backup.
The successful placements were all on one High map. For another
playtest, look for `granary.second` followed by `granary.site`
with `relief=1` or `granary.skip`. Then check the build receipt,
the planting event, the first delivery to that ID, and who
controlled the surrounding area.

[Commands and checks](CLASSIC_SUPPLY_TESTS.md#testing-a-backup-granary-near-home).
