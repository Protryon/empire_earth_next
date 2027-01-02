# What happens to the rest of a crew after a shell hits a mine?

Once a ranged siege unit kills a citizen working near a known mine,
Classic can pull back the workers gathering from that deposit. It
needs at least two survivors with a clear route to the same completed
guard tower. The armed tower must be four to sixteen tiles from the
deposit and more than one tile beyond the weapon's range. Try the
nearest such tower first, breaking ties by ID. The ordinary assignment
pass can then send the survivors to new jobs.

The rule uses the existing enemy report and movement permissions.
It applies from Copper, outside Deathmatch. It excludes builders,
workers on other deposits and anyone who is garrisoned or outside
Lua control. A rejected or partial move leaves the assignment records
intact. A successful group move clears the orders only for those sent.

## Test on new maps

Freeze `70bff049b3` against `185dcd5ebe` on 62101–62124.
Use the [same three-game design](CLASSIC_HOME_QUARRY.md) from
Prehistoric with a mirror and both substitutions through minute
300. Alternate low and high starting resources. Log and verify the
first `mine.pull` order against the movement receipt in each changed
seat. The control must agree up to that order. Follow the very same
worker IDs in both games, including workers who change resources.

The primary measure is the change in enemy kills of those workers
within five minutes of the order. Exclude the initial casualty.
Use the shorter common interval if a game ends early and report it.
Score an unchanged seat as zero. Average both seats within each map
before calculating the mean, median and win, tie and loss counts.
Report the same result among complete withdrawals separately.

Track non-wood deliveries by those IDs, deliveries of the original
mineral, deaths across town, army size and military exchange at five
and ten minutes. Keep the longer economic and combat outcomes and
the full-game results separate. Saving a crew can leave a production
gap or draw the enemy toward other workers.

## Two tests using known attacks

On 61717 P1 a quarry lost its five remaining workers within 35
seconds of the first casualty. In a replay with the withdrawal they
all survived the next five minutes and started making deliveries
again. They delivered 165 food and no stone during that interval.
That example suggested a test that would count the cost of leaving
the mine as well as the lives saved.

Screen the first 24 maps of the 617 series and the 31 valid maps
of the [610 series](CLASSIC_RELEASE_COLUMNS.md). Use the first
enemy kill in either substituted seat by minute 120 where a citizen
was gathering gold, iron or stone from Copper on and the killer's
class contained `siege` or `artillery`. In 18 and 17 maps respectively
there was a qualifying loss. On 12 and eight maps, at least one other
worker on that resource died within four tiles and a minute. Those
first incidents included 39 and 25 additional deaths.

Replay the **first 12 qualifying maps in seed order** from each
series. Select before looking at later deaths. Keep the other
player unchanged. Use the original Prehistoric opening and stop at
minute 141 or the end of either game, whichever comes first. The
first trial added the rule to `a2c3e6b0c6` against `3098eb7f38`,
with an extra report before the cover check. The second added the
release rule to `3098eb7f38` against `2b8e411853`. The deployed rule
checks the unit's siege or artillery classification and actual
range. The screening filter only selected the maps.

| At five minutes after the first withdrawal | First trial | Second trial | Combined |
| --- | ---: | ---: | ---: |
| Games with a withdrawal | 11 / 12 | 9 / 12 | 20 / 24 |
| Original workers followed | 49 | 37 | 86 |
| Deaths among those workers | 28 → 5 | 20 → 6 | 48 → 11 |
| Deaths across town | 91 → 88 | 139 → 101 | 230 → 189 |
| Original workers with a delivery | 32 → 23 | 19 → 22 | 51 → 45 |
| Their deliveries excluding wood | 1,101 → 425 | 452 → 30 | 1,553 → 455 |
| Their deliveries of the original mineral | 1,026 → 350 | 437 → 0 | 1,463 → 350 |

We followed the first accepted group in each changed game. The
other four games reproduced the original commands and samples. The
first change matched the time of the first accepted withdrawal in
all 20 games. At one minute 37 of the 86 miners had died in the
original games against two in the replays. At five minutes the
median crew lost two fewer people. Eleven crews lost fewer, two
lost more and seven tied.

### Who kept working?

At five minutes 27 of the 45 workers who delivered anything had
delivered wood first. For 23 workers, accepted gathering orders
changed targets before their first delivery, death or ten minutes.
The first new job could also be a garrison order (16 people), a
repair (11) or a build (two). On 61714 P2 two workers received 28
and 24 commands. Many were stops immediately followed by a gather
order to the same tree, roughly every ten seconds.

All 20 towns delivered 1,127 less metal in total over the first
five minutes. Across the 19 full ten-minute pairs the towns delivered
50,892 metal against 50,819 and lost 374 workers against 461.
The original crews in those 19 games still delivered only 1,159
of their original mineral against 2,489. Other workers and other
deposits matter. The short-run cost of abandoning a site is real.

### What changed elsewhere?

| Whole-town effect, new minus previous | Five minutes, 20 pairs | Ten minutes, 19 pairs |
| --- | ---: | ---: |
| Mean / median troops | −0.6 / 0 | −0.6 / +2 |
| Mean / median total deliveries | −23.9 / −25.5 | +185.2 / +80 |
| Mean / median deliveries less stock growth | +295.2 / +95 | −363.9 / −135 |
| Mean / median raw military exchange | −30.8 / +65 | +127.4 / +150 |

At the last common sample, deliveries less stock growth averaged
350 lower with a median increase of 39.5. Military exchange averaged
79 lower with a median increase of 180. These are selected attacks
with variable follow-up. The default prioritizes surviving the
initial strike. A release strength claim needs the fresh comparison.

## How to check the tables

* [First incidents](results/classic_pace_shelter_strikes.csv) and
  [replay checks](results/classic_pace_shelter_checks.csv) give the
  selected seat and common prefix. An attack can precede the first
  qualifying tower by several minutes.
* The [42 moves](results/classic_pace_shelter_moves.csv) include
  repeat withdrawals. The pilot printed the victim ID only in the
  first series. Check the destination and ordered IDs against the
  [command receipts](../../tools/classic_ai/pilots/recovery/mine_returns.py).
* The [paired workers](results/classic_pace_shelter_workers.csv)
  include first individual jobs. The
  [post-withdrawal orders](results/classic_pace_shelter_orders.csv)
  also include group commands. Read entries as elapsed milliseconds,
  verb and the two command arguments. First payments and deaths can
  occur later than the ten-minute order window. Resource IDs 2–6
  are food, wood, stone, gold and iron.
* The [crew](results/classic_pace_shelter_crew.csv) uses event times.
  The [town](results/classic_pace_shelter_town.csv) measures changes
  from the last shared sample before withdrawal through the last
  shared sample in each interval. `18000` seconds or `300` minutes
  denotes the end of common observation. Compare equal windows
  before pooling. A blank first payment means none was observed.

## Results on the new maps

See [Save the miners and get them earning again](CLASSIC_CONTINENTAL_TESTS.md#save-the-miners-and-get-them-earning-again)
for the 24-map results, decision and supporting tables.
