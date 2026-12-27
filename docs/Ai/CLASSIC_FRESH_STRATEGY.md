# Classic on 48 starts since shared dispatch

At four hours Classic won two more games and lost three fewer. The gains
came from Low openings and the original maps. High starts and the 16
fresh maps each had one fewer win. The [full results](#four-hours-on-all-48)
show what changed when we extended the games that were still in progress.

The comparison covers the [original 32](results/classic_town_since_dispatch.csv)
and [16 more starts](results/classic_town_fresh.csv). In the baseline,
Classic from `a45d2e32fc` played both seats. The trial changed one seat
to `7a4ffa8308`, including the [gate and settlement fixes](CLASSIC_TOWN_TRAFFIC.md).
This measures all of the policy changes since the architecture work began.
It cannot assign a gain to the reorganization alone. The policies were
frozen before playing 2984–2999.

After [excluding added wood stock](CLASSIC_STOCKPILES.md) on both
sides, the four-hour net gain is +17,672 on average and +11,481 at
the median. With all wood deposits excluded it is +16,320 / +6,896.

## Three hours

The record gives wins, losses and games still in progress in that order.
The resource columns show the change in the tested player's lead over
its opponent, in game resources. The cutoff for economic and military
comparisons is the last shared half-minute sample. Actual outcomes
include everything that happened after that sample.

| Maps | Before | Current | Mean change in net lead | Median | Higher |
|---|---:|---:|---:|---:|---:|
| Original 32 | 6 / 4 / 22 | 7 / 2 / 23 | +10,513 | +1,679 | 16 |
| Fresh 16 | 6 / 1 / 9 | 7 / 3 / 6 | +11,144 | +11,346 | 9 |
| All 48 | 12 / 5 / 31 | 14 / 5 / 29 | +10,724 | +9,027 | 25 |
| Low 24 | 4 / 3 / 17 | 7 / 1 / 16 | +21,781 | +34,622 | 14 |
| High 24 | 8 / 2 / 14 | 7 / 4 / 13 | −334 | −14,627 | 11 |

Removing the largest gain, on 2995, leaves +7,622 across the other 47
and +1,454 across the other 15 fresh maps. The Low and High groups have
different maps. In the [follow-up with both resource settings](CLASSIC_STARTING_RESOURCES.md),
13 of 16 maps showed a larger opening improvement on Low at minute 60.

Each cell below gives the mean and median of changes, in that order.
[Net resources](CLASSIC_EXCHANGE.md) start with deposits and subtract
unit losses, including workers and support units. Building losses stay
separate. Raw military exchange values an engagement at list prices.
The adjusted figure accounts for the two economies' ability to replace
their respective losses.

| Measure | Fresh 16 | All 48 |
|---|---:|---:|
| Our deposits | +1,150 / +8,661 | +3,578 / +4,224 |
| Enemy deposits | −6,914 / −4,232 | −1,436 / −582 |
| Raw military exchange | +1,302 / −1,503 | +3,002 / +1,948 |
| Income-adjusted exchange | +3,586 / −350 | +3,781 / +588 |
| Land citizens killed in combat | −15.9 / −4.5 | −33.4 / −6 |
| Enemy land citizens killed | +13.9 / +14 | +12.3 / +3 |
| Workers alive | −6.9 / +16 | +3.2 / −5 |
| Soldiers alive | +15.8 / +10 | +16.7 / +14.5 |
| Buildings lost | −2.3 / −0.5 | −13.8 / −6.5 |
| Enemy buildings lost | −5.8 / −14 | +11.4 / +4.5 |
| Raids sent | +3.1 / +2 | +1.25 / +1 |

On High starts the median town traded armies better by 1,375 at list
price and 588 after adjustment. Its worker count was down 10 and
deposits were down 5,221 at the median. On Low starts the corresponding
changes were +2,555, +2,375, +8.5 and +13,998. A better exchange can
still leave too few defenders between the next raid and the workers.

## Four hours on all 48

Extending every unfinished game added 11 wins for each version.
Five more old games became losses, compared with two for the new player.
The [older 32](results/classic_town_older_extended.csv) and
[fresh 16](results/classic_town_fresh_extended.csv) include one record for
each seat tested under each policy. The 60 extensions matched all 759,000
earlier simulation checks. This comparison ends before the
[scouting pause](CLASSIC_SCOUT_LOSSES.md) and subsequent Stone experiments.

| Maps | Before | Current | Mean change in net lead | Median | Higher |
|---|---:|---:|---:|---:|---:|
| Original 32 | 12 / 8 / 12 | 15 / 4 / 13 | +16,632 | +13,170 | 17 |
| Fresh 16 | 11 / 2 / 3 | 10 / 3 / 3 | +19,214 | +11,346 | 9 |
| All 48 | 23 / 10 / 15 | 25 / 7 / 16 | +17,493 | +11,481 | 26 |
| Low 24 | 10 / 5 / 9 | 13 / 3 / 8 | +32,351 | +34,622 | 14 |
| High 24 | 13 / 5 / 6 | 12 / 4 / 8 | +2,635 | −7,279 | 12 |

Of the 48 pairs, both players won in their respective games on 18 maps,
lost on five, and reached the limit on ten. Two losses turned into wins
and two wins turned into losses. Comparing wins with unfinished games
accounts for the other eight changes involving a win. Three old losses
were still in progress with the new policy. Count those games as
unfinished. On the 18 maps where both policies won, the new player
finished earlier on ten, by 14.4 minutes on average across all 18 and
9.5 minutes at the median.

| Change at the last common sample | Mean | Median |
|---|---:|---:|
| Deposits | +6,603 | +5,846 |
| Enemy deposits | −3,043 | −1,749 |
| Raw military exchange | +3,041 | +1,375 |
| Exchange adjusted for relative income | +4,989 | +518 |
| Land citizens killed in combat | −49.6 | −10 |
| Enemy land citizens killed in combat | +30.5 | +17.5 |
| Workers left | +11.2 | +5 |
| Soldiers left | +21.2 | +12.5 |
| Buildings lost | −25.2 | −3.5 |
| Raids sent | +0.8 | +1.5 |

A later sample was available on 22 maps. Both three-hour games had
to be unfinished for the economic cutoff to move. The results include
a gain of 237,693 on 2995 and a drop of 245,850 on 2958. Removing the
largest gain leaves a positive mean of 12,808 overall. On High alone
that same exclusion takes the mean to −7,585. High starts also deposited
2,136 less on average. On Low, the net improvement still averages 23,741
after removing its best result. This supports working on the
[early battles on High](CLASSIC_STARTING_RESOURCES.md) while monitoring
both resource settings.

## Four hours on the fresh 16

The [extended games](results/classic_town_fresh_extended.csv) changed
the order of the two players by wins. Of the nine unfinished old games,
five became wins and one became a loss. Of the six unfinished current
games, three became wins. All 15 replays matched every preceding
simulation check, 12,650 per replay and 189,750 in total.

| Time limit | Before | Current | Mean change in net lead | Median |
|---|---:|---:|---:|---:|
| Three hours | 6 / 1 / 9 | 7 / 3 / 6 | +11,144 | +11,346 |
| Four hours | 11 / 2 / 3 | 10 / 3 / 3 | +19,214 | +11,346 |

The two additional losses, 2987 and 2996, both became wins for the old
player. On 2986 the current player won at minute 213 while the old
one reached the limit. On 2995 the old player lost at minute 206 and
the current player reached the limit. The net improvement on that map
alone was 237,693. Excluding it leaves +4,648 across the other 15.
The military exchange changed by +365 mean and −2,680 median at list
price and +4,735 mean and −350 median after income adjustment. A net
advantage alone would overstate the case for this opening.

Economic and military cutoffs moved only for 2986, 2993, 2995 and
2999, where both games had reached the three-hour limit. The four-hour
record uses the actual result of every extended game. It is still a
small sample with three unresolved games per policy.

## The fresh openings

The [samples](results/classic_town_fresh_opening.csv) use the game's
gathered counter. Each number compares the same seed, seat and instant.
On 2991 the new player won at minute 70.3, leaving 15 pairs at minute 80.

| Minute | Gathered | Workers | Soldiers | Enemy soldiers |
|---|---:|---:|---:|---:|
| 30 | +9 / +134 | −0.2 / −2 | +0.4 / 0 | −1.3 / −1 |
| 45 | −33 / +160 | +0.2 / −1.5 | −1.1 / −2.5 | −2.9 / −3.5 |
| 60 | +253 / −91 | −1.6 / 0 | −6.4 / −7 | +1.4 / −0.5 |
| 80 | +317 / +2,142 | −4.4 / +2 | −0.3 / −11 | +8.6 / +5 |

By minute 60 all 16 old towns and 15 current towns had reached Copper.
By minute 80 both groups had 12 Bronze towns among the remaining 15.
The two additional losses show how the army shortage can compound.

* On 2987 the army fell from 10 at minute 30 to zero at 40, 45 and
  50. At 50 the opponent had 43 soldiers. At 80 the town had 91
  workers, no soldiers and an opponent with 74 soldiers. It lost
  at minute 127.
* On 2996 there were no soldiers at the same three observations.
  Of 52 land citizens killed in combat by minute 60, 34 died within
  16 tiles of home and 43 died to spearmen. At minute 80 it had two
  soldiers against 76. It lost at minute 117.

The [building orders](results/classic_town_fresh_traffic.csv) show
20 wall orders before and seven now, four short walls before and none
now, and 641 → 279 garrison orders. The new player completed no gate
orders in these windows. Zero failed gates here gives little evidence
about whether a wall will get its gate. In the
[order audit](results/classic_town_fresh_exploration.csv), seven of
873 current citizen deaths followed an exploration order before
contact. The extreme scouting losses on 2953 were unusual.

## How much can a draw change?

Four adverse openings from the first eight fresh starts were replayed
with one, five and ten extra calls to `ai.random(0, 65535)` by the
tested AI. Both sides of each comparison applied the same count at
their first micro step at or after 25 seconds. This advances that
player's Lua random stream. Later decisions can affect the simulation
and its random stream too. The [checkpoints](results/classic_town_fresh_checks.csv)
cover 348 checks before the injection across the 12 pairs and 1,014
matching checks between the two strategies before they first diverged.

| Net lead change at minute 60 | Original | One draw | Five draws | Ten draws |
|---|---:|---:|---:|---:|
| 2987 | −16,081 | +9,224 | −5,700 | −9,994 |
| 2989 | −6,461 | +5,245 | +3,134 | +1,442 |
| 2988 | −38 | −495 | −2,418 | −4,456 |
| 2990 | −6,432 | −3,150 | +1,646 | −3,334 |

On 2987 the worker difference ranged from −63 to +45. On 2988 the
army difference ranged from −29 to +18. In the 12 extra comparisons
the net lead changed by −738 mean and −1,457 median. The
[scored rows](results/classic_town_fresh_draws.csv) use the same
60-minute sample for every pair. Ignore the outcome columns here.
The unmodified runs continued for up to 180 minutes. These are four
selected maps, so counting the extra draws as independent maps would
give the most volatile starts disproportionate weight.

## Replay

Use the same frozen PGO simulator built from `07865b919c` and the
[opening settings](CLASSIC_COPPER_TIMING.md) with deposit and spending
traces. The simulator SHA-256 is
`e647c90ac3dc1ba66e3e6d20964baeaa7bf3c1c4be5570599cc657271a7ea53e`.
Play Prehistoric Classic against Classic for 10,800 game seconds.
Set the tested seat to one for even seeds and two for odd seeds.

The 24 High starts are 2932–2935, 2940, 2942, 2944, 2946, 2948,
2951, 2952, 2955, 2956, 2959, 2960, 2963, 2984, 2987, 2988,
2991, 2992, 2995, 2996 and 2999. Use Low for all other seeds in
2932–2963 and 2984–2999. Keep the baseline scripts in both seats in
`control` and change only the tested seat for `gateactual`. Use the
[scoring and audit instructions](CLASSIC_TOWN_TRAFFIC.md#reproducing-the-comparison)
for both panels.

For the opening draws, apply
[preold1.patch](../../tools/classic_ai/pilots/campaign/preold1.patch)
to the baseline seat and
[pregate1.patch](../../tools/classic_ai/pilots/campaign/pregate1.patch)
to the new seat in separate games. Change both the loop bound and
logged count for the larger offsets. Use 3,600 seconds in both games
and score at the same point in the longer original games.

For the longer follow-up, rerun each time limit to 14,400 seconds as
`past240` or `town240`, keeping every other setting. The
[follow-up scorer](../../tools/classic_ai/pilots/recovery/dispatch_followup.py)
checks the original outcomes, the repeated setup and the full checksum
prefix before moving any score. Supply the runs directory, the
three-hour CSV and a new output path, followed by
`--labels control gateactual --longer past240 town240`.
