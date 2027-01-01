# Food searches, tower sites and paid bowmen

## Release comparison set on 1 January 2027

Freeze `22944dd305` as a unit. Compare it with the
[previous release](CLASSIC_RELEASE_GUARD.md) at `82d0246caf`
and with the fixed paid Classic policy at `a42fb5d22b`.
Use 64001–64032, Prehistoric starts, pairs of Low and High in
rotation, random civilizations, and the same PGO simulation and
unit data as the previous release. Play the previous policy in
both seats. Then change each seat in turn against that policy,
and play both ways against the fixed policy. That gives 160
games. Keep the complete set, including unchanged games. Verify
the civilization and initial upgrade list for each seat. Check
errors, time limits and trace consistency before scoring.

Score a win as +1, a loss as −1 and an unfinished game or draw
as zero. The primary result is the mean across 32 maps of the
two seat scores at the 300-minute limit against the previous
release. Report both opponents separately through minutes 150,
210 and 300. Include map signs, average and median, the result
by starting stock and the sensitivity to removing one map.

For each seat against the previous release, compare with its
own mirror through the last shared observation. Average the
seat changes on each map. Report age, workers, worker losses,
army, military losses, deposits, metal and net use after stock
growth. Include raw military exchange and the adjustment for
relative production with and without stock growth.

## What to check

* On the same new maps, does [finding food](CLASSIC_FOOD_SEARCH.md)
  sooner bring more towns to Copper and Bronze? Include towns
  that never reach the age and check boat losses by minute 90.
* Compare [tower searches](CLASSIC_TOWER_SEARCH.md) with money
  available, actual towers completed and loss of the builders.
* Count accepted [bow upgrades](CLASSIC_ARCHER_DEFENSE.md) during
  alarms separately from standing bow orders. Check the fielded
  roster and the share of deaths with no outgoing hit, including
  the civilization with Flaming Arrows.
* Count [responses to clustered guns](CLASSIC_GUN_PAIRS.md)
  separately from ordinary cavalry orders.

Individual comparisons can address the effects of a single rule.
These games measure the combined policy, including interactions.
Do not pool their wins with the trials that selected each rule.

## Results on the frozen maps

All 160 games passed the panel checks, including the paired openings,
civilizations and upgrades. The release finished close to even with
its predecessor. The advantage over the fixed paid baseline was
clearer and appeared with either starting stock.

| Opponent | Minute | Wins | Losses | Still playing | Maps ahead / level / behind |
| --- | ---: | ---: | ---: | ---: | ---: |
| Previous | 150 | 8 | 8 | 48 | 5 / 22 / 5 |
| Previous | 210 | 21 | 21 | 22 | 6 / 19 / 7 |
| Previous | 300 | 25 | 27 | 12 | 6 / 19 / 7 |
| Fixed paid | 150 | 23 | 3 | 38 | 19 / 13 / 0 |
| Fixed paid | 210 | 35 | 7 | 22 | 23 / 9 / 0 |
| Fixed paid | 300 | 43 | 11 | 10 | 21 / 11 / 0 |

At minute 300 the mean map score against the predecessor was −0.031
and the median was zero. Omitting any one map gave means between
−0.065 and zero. Low starts went 12–15 with five open and High
starts 13–12 with seven open. Against fixed paid the mean and median
were both +0.50. The leave-one-out range was +0.484 to +0.516.
Low went 22–6 with four open and High 21–5 with six open.

### The shorter of the two games

Compare each seat with its own previous-policy mirror at their last
common sample. Take the two seat changes together on each map before
computing the mean and median. A negative loss count favors the new
policy. Exchange is the resource cost lost by the opponent less our
own losses. The last adjustment discounts stock growth on both sides.

| Change | Mean | Median |
| --- | ---: | ---: |
| Epoch | +0.17 | +0.25 |
| Land workers alive | −1.3 | +13 |
| Land workers killed by the opponent | −18.2 | −17.25 |
| Army alive | −4.7 | −2.25 |
| Own military losses at cost | +407 | −279 |
| Enemy military losses at cost | −218 | +961 |
| Raw military exchange | −625 | −931 |
| Exchange adjusted for deposits | +39 | +871 |
| Exchange adjusted for use | −633 | +374 |
| Deposits | −134 | +4,900 |
| Iron and gold | +723 | +855 |
| Stockpiled wood | +623 | +1,269 |
| Deposits less stock growth | +1,191 | +1,758 |

Fewer worker deaths and the median gain in employment are useful.
The mean workforce still shrank slightly, the army was smaller and
the raw exchange worsened. A few costly losses matter even with
more metal. The combined policy has no demonstrated overall gain
against the previous one.

### Food and age progression

At the earlier ending or 150 minutes, 64 → 63 of 64 seats reached
Copper and 63 → 62 reached Bronze. Give a missed age the cutoff time
for that pair. Stone came 29 seconds sooner on average and 23 sooner
on the median map. Copper came 25 seconds later on average and nine
seconds sooner on the median map. Bronze came 31 seconds sooner on
average and six seconds later on the median map. There is no consistent
gain at Copper or Bronze. Count every town, including a defeat before
minute 90.

Through minute 90, accepted fishing boat orders rose from 1,379
to 1,444 while enemy kills of fishing boats rose from 492 to 616.
Warships accounted for 488 and 613 of the kills. The increase was
1.94 per seat on the mean map and 1.25 on the median map. Two maps
(64022 and 64026) explain 74 of the 124 additional losses. Even
without them, there were 50 more losses. The largest increases by
the victim's age came in Bronze (+60) and Dark (+39). Of the 616
lost boats, 541 were fishing. The [event list](results/classic_pace_arch_release_fishing.csv)
covers the whole common interval. Filter to `time <= 5400000` for this
check. These games predate the [patrol and dock changes](CLASSIC_GAME_8_FLEETS.md).
Check the affected coasts again under those rules before adding more
replacement orders.

### Towers and builders

There were 221 → 180 spells of at least four minutes with a queued
guard tower, enough stone and no new start. A gap in the half-minute
reports ends the spell. There were 1,262 → 1,227 actual starts,
including 131 after continuing the site search in the new policy.
We could confirm 1,182 → 1,149 working towers through completion,
armed status, an upgrade or a recorded outgoing hit. Both rates
were about 94%. Fewer long waits did not add up to more towers.

For projects with a full 90 seconds of follow-up, enemy actions killed
19 of 1,158 → 16 of 1,127 distinct first builders and 20 of 1,356 →
19 of 1,261 workers on any observed crew. Count each worker once per
seat and game, even after several construction jobs.

### Actual bow payments and fire

| Observation | Previous | Current |
| --- | ---: | ---: |
| Ordinary bow upgrades while on alert / all paid | 16 / 71 | 20 / 71 |
| Of these, allowed to use reserved gold | 0 | 9 |
| Flaming upgrades while on alert / all paid | 0 / 8 | 2 / 11 |
| Ordinary bow training orders accepted | 1,342 | 1,164 |
| Flaming bow training orders accepted | 37 | 28 |
| Distinct bow IDs in march or replacement logs | 498 | 648 |
| Ordinary bow deaths before a hit / all enemy kills | 93 / 1,672 | 35 / 1,443 |
| Flaming bow deaths before a hit / all enemy kills | 1 / 58 | 2 / 48 |

Match each upgrade to accepted research on that step. An alert runs
from the defense dispatch to its end. Flaming upgrades never used the
exception for reserved gold. Only Ancient Greece bought Flaming units
in this sample. The ordinary bow signal is encouraging. The flaming
sample is small. Count hits against the opponent under the same unit
ID before its death. Changes of equipment can give a soldier another
ID. A field ID, a recruit order and an individual soldier are different
counts.

### Responses to siege

Of 143 reports of clustered guns, 73 had a response to the same
target on that step and those responses sent 140 units. Across all
siege calls the response count went from 853 to 922 and the mounted
participants from 809 to 1,216. The specific paired reinforcement
order occurred only three → four times, for six → eight riders.
Total cavalry orders rose from 2,694 to 3,122. Most of that increase
cannot be attributed directly to buying pairs.

### Recheck the result

Use the [archived PGO build](CLASSIC_WOODLINE.md#reproduce) and
runner `1c8ddce466`. Each of the 32 seeds has a mirror, two games
against the predecessor and two against the fixed paid opponent.

```sh
p=docs/Ai/results/classic_pace_arch_release
python3 tools/classic_ai/release_panel.py --read "${p}_games.csv" --effects "${p}_effects.csv"
```

The [games](results/classic_pace_arch_release_games.csv) and
[seat comparisons](results/classic_pace_arch_release_effects.csv)
give [outcomes by stock and time](results/classic_pace_arch_release_outcomes.csv),
[map scores](results/classic_pace_arch_release_margins.csv) and
[paired measures](results/classic_pace_arch_release_summary.csv).
See also [age cutoffs](results/classic_pace_arch_release_ages.csv),
[operations by seat](results/classic_pace_arch_release_operations.csv)
and [accepted upgrade payments](results/classic_pace_arch_release_receipts.csv).
