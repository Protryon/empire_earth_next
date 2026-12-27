# Classic before and after shared strategy

The comparison ends at 938dd2cb70. Later changes to
[recalled raids and guard targeting](CLASSIC_RAID_RESPONSE.md)
have their own paired results. The [Copper timing study](CLASSIC_COPPER_TIMING.md)
runs both follow-up strategies on both openings and follows the effects
of committing to the age before paying for it. See the
[latest 32-map comparison](CLASSIC_TOWN_TRAFFIC.md#from-before-dispatch-to-the-latest-town-changes)
for all subsequent changes through the gate and settlement fixes.

## What changed

* [Dispatch](CLASSIC_DISPATCH.md) shares one assessment of home danger
  across workers and soldiers. It can release a wall crew, call back an
  attack or retire an objective that no longer makes progress.
* [Strategy](CLASSIC_OPERATIONS.md) coordinates attacks and staffing
  across the player. Tactics move the people who are assigned.
  [Purchasing](CLASSIC_PURCHASING.md) owns all spending, including
  baseline training, reinforcements, siege and emergency orders.
* [Changes after centralization](CLASSIC_CAMPAIGN_BUDGET.md) price
  a departing army against current income and working producers, let
  a threatened town buy a defender during a long epoch saving period,
  count upgraded troops correctly and permit a second force to attack
  while a healthy guard stays home.

## How to read the comparisons

The first question includes the whole change since a45d2e32fc
(`control`), before shared dispatch. The second starts at 770d1320b5
(`field`), when orders and spending were already centralized. Both end
at 938dd2cb70 (`reliefwave`, the defaults in 480bb21b77). Neither
comparison isolates the effect of the code organization alone.

The first sixteen maps helped choose rules. The next sixteen were fresh
when all three policies were frozen. Each group of sixteen used eight
High and eight Low Prehistoric starts. The candidate always faced the
same older Classic opponent. The baseline game put the reference
policy in the candidate's seat. The two comparisons share candidate
games, so there are 96 games on 32 maps. Seats alternate by seed.

Each change below is the candidate minus the reference at that pair's
last common sample, with equal weight for each map. Outcomes and finish
times use the actual end of each game, up to 180 game minutes. A timeout
leaves the outcome open. The [exchange definitions](CLASSIC_EXCHANGE.md)
keep tactical losses at list price and compare strategic losses against
both sides' income. Net resources are the lead in deposits after military,
worker and support losses. They exclude buildings. Citizen deaths count
land civilians killed in combat. Lower is better for our losses.

## Match results

| Map set | Before dispatch, W/L/limit | Centralized, W/L/limit | Current, W/L/limit |
|---|---:|---:|---:|
| Original | 4/2/10 | 4/2/10 | 5/2/9 |
| Fresh | 2/2/12 | 2/4/10 | 2/4/10 |
| All | 6/4/22 | 6/6/20 | 7/6/19 |

Against the earliest baseline, three timeouts became wins (2937,
2942 and 2956) and two wins timed out (2943 and 2960). Three timeouts
became losses (2950, 2951 and 2955). One loss became a timeout (2952).
The four shared wins took an extra 39.5, 25.7, 11.9 and 6.7 minutes.
There is no reliable improvement in finishing games over this baseline.

The later comparison changes only one outcome, a win on 2942 with
about 30 seconds left. Of six shared wins, three came 22.1, 12.7 and
5.1 minutes sooner, two finished at the same time and one took 0.2
minutes longer. The later rules improved some positions without
reversing the losses on fresh maps.

## What held up on fresh maps

All columns below show the mean and median paired change. These
[tuning maps](results/classic_architecture_original.csv) and
[fresh maps](results/classic_architecture_repeat.csv) compare the
current defaults directly with the policy before dispatch.

| Change since the old policy | Original | Fresh | All 32 |
|---|---:|---:|---:|
| Military exchange | +4,432 / +4,305 | −5,438 / −2,428 | −503 / +748 |
| Income-adjusted exchange | +3,888 / +623 | −10,506 / −2,106 | −3,309 / −1,010 |
| Net resources | +3,208 / +1,427 | −25,295 / −17,790 | −11,044 / −7,181 |
| Our deposits | +1,120 / +4,650 | −3,349 / +1,043 | −1,114 / +4,650 |
| Enemy deposits | +2,900 / +3,708 | +16,992 / +14,797 | +9,946 / +8,257 |
| Our citizen deaths | −3.69 / −4.5 | +3.69 / −23.5 | 0 / −15 |
| Enemy citizen deaths | +10.25 / +32.5 | −0.38 / −20.5 | +4.94 / −3.5 |
| Our workers | −5.62 / −20.5 | −27.31 / −24 | −16.47 / −20.5 |
| Enemy workers | −3.25 / +0.5 | +27.12 / +15 | +11.94 / +11 |
| Our soldiers | +9 / +10 | −35 / −10 | −13 / +3 |
| Our buildings lost | −11.06 / −5.5 | +15.69 / −1.5 | +2.31 / −2.5 |
| Enemy buildings lost | +22.81 / +18 | −7.69 / +2.5 | +7.56 / +3 |

The original resource gain reverses to −2,008 if its best map is
omitted. Across all 32 maps raw trade improved on 17, relative trade
on 14, and net resources on 14. We lost fewer citizens on 18 maps,
but exactly as many in total. Severe collapses matter. On 2955 we lost
131 more citizens and 123 more buildings, finishing with no workers.
The shift preceded many decisions that consume random numbers, so a
particular changed outcome needs a closer replay before attributing
the result to one rule.

Dispatch eliminated a measurable fault on both panels. Rapid A–B–A
returns within 2.5 seconds fell from 492 and 86 to zero. Across both
panels the new policy recorded 611 home alerts, released 148 offensive
groups for home defense and 73 for lack of progress, and retired nine
wall orders. No new offensive launches were logged under an active
alert. The old policy had no shared alert signal. Its zero alert count
cannot establish how often it defended its base.

## When the gap opens

Both sides of every pair reached 80 minutes. The full panel is
therefore available at each early checkpoint. The end column uses
each pair's own final common time.

| Mean change since the old policy | 30 min | 60 min | 80 min | End |
|---|---:|---:|---:|---:|
| Net resources | +70 | +180 | +1,426 | −11,044 |
| Income-adjusted exchange | −79 | +348 | +398 | −3,309 |
| Our deposits | +81 | +348 | +2,113 | −1,114 |
| Enemy deposits | −74 | +377 | +1,321 | +9,946 |
| Our workers | +0.88 | +4.16 | +4.44 | −16.47 |
| Enemy workers | +0.09 | +6.34 | +13.91 | +11.94 |
| Our citizen deaths | +0.09 | −4.31 | −9.16 | 0 |
| Enemy citizen deaths | −0.62 | −9.41 | −10.06 | +4.94 |

The army and economy remain competitive through minute 80 on average.
Opponents also have more workers then. By the shared cutoff we reached
Bronze on 30 maps versus 28, 0.7 minutes earlier on average in the 28
shared cases. The main weakness is sustaining pressure and retaining
workers later.

| Records | 30 minutes | 60 minutes | 80 minutes |
|---|---|---|---|
| Original | [30](results/classic_architecture_original_30.csv) | [60](results/classic_architecture_original_60.csv) | [80](results/classic_architecture_original_80.csv) |
| Fresh | [30](results/classic_architecture_repeat_30.csv) | [60](results/classic_architecture_repeat_60.csv) | [80](results/classic_architecture_repeat_80.csv) |

## Changes after centralization

Compare [the original maps](results/classic_reinforce_since_centralization.csv)
and [the fresh maps](results/classic_architecture_repeat_field.csv)
against the first centralized strategy. This isolates the later policy
changes as a set. The earlier comparisons use their own simultaneous
samples, so subtracting the summaries would give the wrong answer.

| Across 32 maps | Mean change | Median change | Higher / same / lower |
|---|---:|---:|---:|
| Military exchange | −94 | 0 | 11 / 15 / 6 |
| Income-adjusted exchange | −328 | 0 | 11 / 15 / 6 |
| Net resources | +1,085 | 0 | 11 / 15 / 6 |
| Our citizen deaths | −4.56 | 0 | 5 / 18 / 9 |
| Enemy citizen deaths | +8.12 | 0 | 12 / 15 / 5 |
| Our workers | +3.69 | 0 | 10 / 15 / 7 |
| Our soldiers | +5.88 | 0 | 12 / 15 / 5 |
| Enemy buildings lost | +10.25 | 0 | 11 / 16 / 5 |

The net gain falls to +264 without its best map. In the fresh half,
2962 alone lost 78,611 net resources. Removing that map changes the
fresh mean from −3,744 to +1,247. All 16 fresh outcomes were already
the same with the first centralized strategy.

### Where the results changed

An additional 16 games on the fresh maps used 9fcd65dd19, with shared
dispatch and the earlier purchasing rules. They brought the total to
112 games. Each row is a direct comparison. The resource and exchange
columns are mean and median changes. The last two columns are averages.

| Transition on fresh maps | W/L/limit | Net resources | Relative exchange | Our citizen deaths | Our buildings lost |
|---|---:|---:|---:|---:|---:|
| [Old to dispatch](results/classic_architecture_repeat_dispatch.csv) | 2/2/12 → 2/2/12 | −6,247 / −9,349 | −2,911 / −1,670 | −37.00 | −9.69 |
| [Dispatch to field](results/classic_architecture_repeat_centralization.csv) | 2/2/12 → 2/4/10 | −18,525 / −13,165 | −7,574 / −1,141 | +22.25 | +25.44 |
| [Dispatch to current](results/classic_architecture_repeat_since_dispatch.csv) | 2/2/12 → 2/4/10 | −21,193 / −31,691 | −9,970 / −3,399 | +21.75 | +26.69 |
| [Field to current](results/classic_architecture_repeat_field.csv) | 2/4/10 → 2/4/10 | −3,744 / 0 | −2,452 / 0 | −2.44 | +2.12 |

The second transition includes the purchaser, adjustments to request
priority, the operations scheduler and a return deadline for attacks.
In those pairs the first difference in the order stream appeared
within 32 seconds on every map. The first different simulation
checksum appeared between 16 and 175 seconds. Timing and random
draws can magnify a small change. Use these games to locate specific
decisions to replay. The scores alone cannot distinguish them.

### Separating the opening from later decisions

Another 16 games used 7066b0eb6e (`purchases`), the first centralized
purchaser. That brings the Prehistoric comparisons to 128 games
before any replay runs. The [first purchase comparison](results/classic_architecture_dispatch_purchases.csv)
went from 2 wins, 2 losses and 12 limits to 1/3/12. Net resources
changed by −12,665 on average and −13,624 at the median. The
[remaining changes up to field](results/classic_architecture_purchases_field.csv)
went from 1/3/12 to 2/4/10 with −6,522 average net resources and a
median of zero. Five of those last 16 games had identical command
and tick records.

The first few commands can trade places within a step. Group commands
by millisecond, remove the stock suffix after ` |`, preserve duplicate
commands, and compare the multisets to find a change in what the AI
asked the game to do. On every fresh map the [first real difference](results/classic_architecture_first_build.csv)
between dispatch and purchases was an accepted building order. The new
policy started the same building 6.136 or 6.137 seconds earlier. It was
a settlement on 14 maps and a guard tower on two. For example, on
2960 the worker sent to build at 46.079 seconds missed a gathering
order at 51.192. The older policy started the settlement at 52.215.

At [30 minutes](results/classic_architecture_dispatch_purchases_30.csv)
the first purchaser was ahead by 115 net resources on average. By
[80 minutes](results/classic_architecture_dispatch_purchases_80.csv)
it was behind by 1,217, with 5.31 more soldiers while the opponent
had 6.31 more workers. Changing the timing back solely to recover
a particular random sequence would have little support here.

### Replay from the same Copper position

Each of the 16 fresh dispatch runs was repeated from Prehistoric,
saving when the changing seat reached Copper. The [verification records](results/classic_architecture_copper_verification.csv)
include the requested and actual save times. The largest difference
was 795 ms. All 186,386 continuous tick records matched the earlier
games. The 128,003 checked ticks after reloading also matched. From
each save, change just the candidate's scripts and run purchases and
reliefwave separately. These replays inherit the opening, orders,
opponent, AI memory and random state. Subsequent draws can diverge.
These are 16 positions seen several times.

The table gives mean / median changes over the common **post-load**
period of each pair. Worker and army counts use the position at the
shared cutoff. Losses and deposits start from zero at load.

| Change on 16 saves | [Dispatch to purchases](results/classic_architecture_copper_purchases.csv) | [Dispatch to reliefwave](results/classic_architecture_copper_current.csv) | [Purchases to reliefwave](results/classic_architecture_copper_later.csv) |
|---|---:|---:|---:|
| W/L/limit | 2/2/12 → 4/3/9 | 2/2/12 → 4/3/9 | 4/3/9 → 4/3/9 |
| Net resources | −4,788 / −1,544 | −3,380 / −4,124 | +782 / 0 |
| Military exchange | −4,122 / −2,350 | −2,042 / +1,100 | +1,640 / 0 |
| Income-adjusted exchange | −5,092 / −3,336 | −2,771 / +599 | +1,872 / 0 |
| Our citizen deaths | −1.62 / 0 | +7.75 / +9.5 | +11.19 / 0 |
| Enemy citizen deaths | −6.88 / +1 | +5.44 / −0.5 | +12.62 / 0 |
| Workers | −6.62 / 0 | −7.75 / −4.5 | −1.62 / 0 |
| Soldiers | +11 / +11 | +4.06 / +1 | −5.44 / 0 |

The change from dispatch looks different with a shared opening.
Both centralized versions won 2949 and 2961 and lost 2954 from
positions that originally timed out. Reliefwave finished the wins on
2956 and 2960 faster by 7.3 and 1.8 minutes. The later rules kept
the same outcomes on all 16 maps. Excluding their best map changes
the +782 mean to −1,625. The result depends on where we start the
comparison and which games we include.

The economy still matters. On 2954 reliefwave traded up by 4,625 in
military value but the opponent gathered more than three times as much
and won at minute 135. On 2962 the opponent finished the shared window
with 111 more workers than against dispatch. This one map reduced the
paired resource lead by 73,008. Across all 16, removing that map would
turn the −3,380 average into a gain. Nine maps still lost net resources.
The largest losses deserve their own tactical and economic diagnosis.

## What the soldiers did

These are totals for the candidate seat across all 32 paired cutoffs.
A deployment counts an assigned soldier again if that soldier leaves on
a later mission. A striker is a member who landed a hit. The first two
rows measure the party until it disbands or the comparison ends.
Scheduled armies use the first 180 seconds or the remaining time, if
shorter. Avoid adding the rows together because their clocks differ.

| Order | Departures, old → current | Soldiers sent | Strikers | Enemy citizens killed | Buildings destroyed | Raw exchange |
|---|---:|---:|---:|---:|---:|---:|
| Recorded raids from Copper | 473 → 453 | 11,690 → 10,885 | 7,059 → 4,873 | 1,308 → 1,242 | 238 → 229 | +68,550 → +29,920 |
| Large town attacks | 57 → 44 | 2,446 → 1,781 | 1,810 → 1,323 | 447 → 503 | 224 → 308 | +7,585 → +9,615 |
| Scheduled land armies | 190 → 142 | 3,185 → 3,027 | 2,112 → 1,602 | 195 → 187 | 92 → 79 | −7,170 → +490 |

The town attacks did more damage with fewer departures. For ordinary
raids, the fraction of members landing a hit fell from 60% to 45%.
Raids with no recorded strike rose from 67 to 113. Ordinary raid
losses fell from 1,714 to 1,202 military units, but the number of
enemy troops killed fell from 2,509 to 1,467. Less fighting helped
some groups survive and also left enemy troops in the field.

### The first minute after a recall

Dispatch recalled 100 tracked raids for home defense and 32 for lack
of progress. Of the 100 recalled for defense, 74 never landed a hit as
a raid. The other 39 raids with no hit include eight stalled ones.
The [recall audit](../../tools/classic_ai/pilots/recovery/raid_returns.py)
tracks each recorded roster for 60 seconds after the recall, including
hits after the group disbands. All 100 had a full minute of observation.

* Enemies landed hits within 12 tiles of the initial alarm on 94
  occasions. Other friendly units landed hits there on 77.
* Members of the returning raid hit an enemy anywhere on 43 occasions,
  and near the alarm on 33. That first nearby hit came 24 seconds
  after recall at the median among those 33.
* Of the 26 alerts cleared within 30 seconds, returning units hit near
  the alert four times. The alert marker is the initial position. The
  fight can move and the commander can update the destination.

A quiet return can be useful. Units may guard an approach, deter an
attack or screen a retreat. Treat the counts as a way to find replays
worth examining. The reader follows explicit upgrade IDs only. Different
windows may include the same combat. Stone parties lack the detailed
roster and are excluded. The starting opponent receives no trial code.

| Records | Raids | Town attacks | Scheduled land armies |
|---|---|---|---|
| Original | [Raids](results/classic_architecture_original_raids.csv) | [Town attacks](results/classic_architecture_original_assaults.csv) | [Armies](results/classic_architecture_original_marches.csv) |
| Fresh | [Raids](results/classic_architecture_repeat_raids.csv) | [Town attacks](results/classic_architecture_repeat_assaults.csv) | [Armies](results/classic_architecture_repeat_marches.csv) |

After centralization the [fresh town attacks](results/classic_architecture_repeat_field_assaults.csv)
show why a local victory is insufficient. On 2962 the older 26-person
push killed six soldiers, nine civilians and one building for six
losses. The current strategy waited 5.6 minutes for 32 troops with
two guns. It killed 32 soldiers and lost five, but destroyed no building
and killed no workers. The town then spent the rest of the game in
Bronze. It requested Dark at minute 77 and never paid for the advance.
This resembles the [standing army funding problem](CLASSIC_DARK_FUNDING.md).

## Repeat the comparison

Use the [Game 6 setup](CLASSIC_GAME_6.md#reproduction) with the PGO
simulator from 07865b919c and the same game data throughout. Export each
policy's `data/ai/classic_lua` plus `data/ai/lib/groups.lua` under
`lib/groups.lua` inside its overlay. The opponent always uses a45d2e32fc.
The early records from a different build are excluded. The comparison
reran the old policy on the same simulator as the current policy.

Use [dispatch_panel.py](../../tools/classic_ai/dispatch_panel.py) with
`EE_AI_EXP=deposits,spending`, `--common` set to the opponent overlay,
`--candidate` set to the new overlay and `--labels control reliefwave`.
For the later baseline use a separate recording directory and add
`--control` with the `field` overlay, changing the first label to
`field`. Keep civilian bonuses unspecified. A standalone
`local_duel.py` run needs `--random-civ` to reproduce this choice.

Run each resource list separately with `--seconds 10800`. Use seat one
for even seeds and seat two for odd as the panel does automatically.

| Maps | High | Low |
|---|---|---|
| Original | 2932 2933 2934 2935 2940 2942 2944 2946 | 2936 2937 2938 2939 2941 2943 2945 2947 |
| Fresh | 2948 2951 2952 2955 2956 2959 2960 2963 | 2949 2950 2953 2954 2957 2958 2961 2962 |

Use `--report-only` with both lists together for each set of sixteen.
Add `--at-seconds 1800`, `3600` or `4800` for a fixed time. Subtract
rows within each seed before computing the mean or median. For the
sensitivity check, drop the largest paired gain separately for each
metric. A time limit and a win can have the same military exchange.
Report the outcomes alongside the resource figures.

For the fixed openings run `local_duel.py` on the dispatch seat with
`--random-civ`, the original resource level and
`--verify-save-at-ms` set to the requested time in the verification
records. Use `local_trial.py` from the resulting folder twice, with
dispatch as `--control`, the original `--candidate-seat` and the
respective overlay as `--candidate`. Keep a45d2e32fc as `--incumbent`.
Supply the requested time as `--at-ms`. Leave the 180-minute cap
unchanged. Save trial folders in separate lists for each new policy.

[checkpoint_exchange.py](../../tools/classic_ai/pilots/recovery/checkpoint_exchange.py)
accepts an output CSV, the list of trial directories, then
`--labels dispatch purchases` or `--labels dispatch reliefwave`.
It takes the matching verified resume as the first policy and checks
the opponent, trial interval and seat. For the third column compare
the two changed directories directly with `window_pairs.check` and
`local_trial.score`. Pass each score to `dispatch_panel.exchange_row`
with `start_ms` set to the loaded time. The changed modules are
`army.lua`, `econ.lua`, `main.lua`, `militia.lua`, `purchasing.lua`,
`sea.lua`, `strategy.lua` and `units.lua`. A recent comparison remains
blank unless the replay contains the entire last ten minutes.

Read the same paired panel with
[raid_returns.py](../../tools/classic_ai/pilots/recovery/raid_returns.py),
[assault_panel.py](../../tools/classic_ai/pilots/recovery/assault_panel.py)
and [march_panel.py](../../tools/classic_ai/pilots/recovery/march_panel.py).
For example, in a directory with new output paths, set `runs` to the
recordings, `panel` to the comparison CSV and `p` to the recovery
tools directory.

```sh
python3 -IB "$p/raid_returns.py" "$runs" "$panel" raids.csv
python3 -IB "$p/assault_panel.py" "$runs" "$panel" assaults.csv
python3 -IB "$p/march_panel.py" "$runs" "$panel" marches.csv
```
