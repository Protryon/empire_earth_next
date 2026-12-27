# How long can a Copper garrison hold?

Classic already buys replacements from Bronze on. In Copper, the
reserve for Bronze can outlast the army. Test buying Spearmen and
Slingers when fewer than eight troops are left, counting trainees
toward the eight. Keep enough food for two citizens, spare population
space and the existing [income budget](CLASSIC_PURCHASING.md).

This is a stress test. We deliberately chose four difficult openings
against the earlier Classic and two games where a
[worker experiment](CLASSIC_REASSIGNMENTS.md) came under pressure.
Each comparison changes one player's purchase logic and keeps its
own control. The controls on the last two maps include the wood
experiment. Use these to measure a rescue, not general win rates.

## The first danger

The [80-minute samples](results/classic_copper_watch_80.csv)
count how often the army was small during Copper. For each seat
we used the same 30-second clock through the earlier cutoff.
A hire is a successful one-unit training receipt tied to a standing
order, including an existing request paid by that order. A weak
sample with stock has fewer than eight soldiers and at least 130 food
and 30 iron. The resources alone cannot tell us whether a producer
was free.

| Rule | Copper samples | Under eight | Under two | Weak with stock | Hires | Of which already requested |
|---|---:|---:|---:|---:|---:|---:|
| Unchanged | 303 | 118 | 29 | 101 | 0 | 0 |
| Replace up to eight in the field | 314 | 51 | 1 | 41 | 89 | 25 |
| Check repayment before Bronze | 309 | 77 | 10 | 65 | 58 | 25 |
| At most eight purchases under home alert | 313 | 69 | 1 | 59 | 35 | 18 |

The last rule cut the number of near-empty samples to one. By
minute 80 it saved 3.8 land citizens on average and two at the median.
Raw military exchange fell by 483 on average and 143 at the median.
The net lead excluding new wood stock changed by −109 / +152.
The same soldiers can be lost and replaced more than once.

## What happened next

At [three hours](results/classic_copper_watch.csv) we still compare
each pair at the earlier game's last shared sample. The clock can
therefore differ between trials. Every variant turned one loss into
an unfinished game, on different maps. None won any of the six
stress cases. These numbers are mean and median changes from each
variant's own control.

| Rule | Adjusted net lead | Raw military exchange | Relative exchange | Own land citizen combat deaths |
|---|---:|---:|---:|---:|
| Replace up to eight in the field | +3,938 / +3,743 | −684 / −4,510 | +469 / −3,721 | +34.7 / +0.5 |
| Check repayment | +7,379 / +3,852 | −2,761 / 0 | −58 / 0 | +25.3 / 0 |
| Eight purchases per age | −3,049 / −2,488 | −5,465 / −4,613 | −4,840 / −1,806 | +36 / +26.5 |

* On 3005 the field limit still let Classic train 63 replacements.
  Bronze moved from minute 78.7 to 98.8 and the game ended earlier.
  Asking whether recent income could cover the purchase a minute
  before the bottleneck shifted 34 of 40 orders to Slingers.
  Bronze came at 83.7, but the loss came sooner still. Limiting it to
  eight during home alerts reached Bronze at 83.6. At minute 80
  this saved 18 citizens. Classic survived the time limit, yet had
  lost 67 more citizens by the common late sample.
* On 3021 the repayment check prevented every extra purchase.
  The other rules both missed Bronze by the common cutoff. The
  unrestricted version bought 58 troops by that cutoff and 81 by
  the end of its own game. Classic stayed alive about 18 minutes
  longer. The version capped at eight bought six more minutes.
* On 3050 the repayment check bought 11 Spearmen, all filling
  existing requests. It saved 59 citizens by the common sample and
  changed a loss to a cap. On 3053 it improved the economic lead
  despite losing 152 additional citizens. Relief has a cost both in
  replacements and in the threat that survives to fight again.

Keep the interventions experimental. The extra purchases often
prevented a gap in the line but repeatedly paid to replace troops
in a losing fight. Check the strength of an actual relief group
before increasing the long-run spending limit.

## Replay and caveats

Use the [PGO setup](CLASSIC_FRESH_STRATEGY.md#replay), including the
fixed opponent, standard lobby, deposits and spending, for 10,800
seconds. Use even seeds in seat one and odd seeds in seat two.
Alternate High and Low within each list starting with High.

1. For 3050, 3021, 3053 and 3027, use `e4e70abf2b` as `cfirstlong`.
   Generate `ceightlong`, `repaycopper` and `bridgecopper` separately
   with [the patches](../../tools/classic_ai/pilots/campaign)
   `eightcopper`, `repaycopper` and `bridgecopper`.
   The eight original short and extended runs of the first comparison
   matched for 45,056 simulation ticks.
2. Use [the wood trial](CLASSIC_REASSIGNMENTS.md#replay) as `woodflow`
   on 3000, 3001, 3012, 3005. Apply the same first patch as
   `woodcopper`. For 3012 and 3005 also apply the other patches
   individually as `repaywood` and `bridgewood`. Only those two
   offered a purchase in the first trial. Scores for 3000 and 3001
   are retained but omitted from the six-game tables.
3. Use [dispatch_panel.py](../../tools/classic_ai/dispatch_panel.py)
   for each pair at full length and again with `--at-seconds 4800`.
   Pass the score tables for one cutoff to the
   [profile](../../tools/classic_ai/pilots/recovery/stone_profile.py)
   with `--copper`. The receipt check matches class, technology,
   count, success and the exact simulation tick. The sample includes
   the final tick it names. Result and end time always refer to the
   whole game.

The first pilot reused the Bronze review timer. It bought no Copper
troops on 3001 or 3027 but could change the first review after the
advance. The altered outcome on 3001 cannot be credited to a Copper
purchase. The other pilots keep a separate timer. With no purchases,
the repayment trial matched the controls tick for tick on 3012,
3021 and 3027.

```sh
p=tools/classic_ai/pilots/recovery
python3 -IB "$p/stone_profile.py" "$runs" "$first" profile.csv --copper --also "$second" "$third"
```
