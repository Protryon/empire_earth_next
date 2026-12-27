# Protecting workers in the Stone Age

When the militia decided it could not win a fight, it could still send
four soldiers to attack the nearest raider. On 13 difficult openings,
requiring an immediate target cut the number of soldiers sent into
outnumbered fights from 74 to four. The AI kept more soldiers at minute 80.
The effect on survival and military exchange varied across games.
These trials leave the default unchanged.

## Which alarms changed

Keep the militia strength decision and the civilian orders. Change only the
covering attack when there are workers to protect, the militia is too weak
to fight, and the AI estimates more than two raiders and more raiders than
available soldiers. Outside Deathmatch in Stone, each soldier can then
engage an immediate contact in weapon range, with a two-tile minimum for
melee. The ordinary army can still respond to that location.

The [80-minute scores](results/classic_stone_screen.csv) include complete
games from Prehistoric on the same seed, seat and starting resources for
each policy. The [militia records](results/classic_stone_militia.csv)
start when that seat reaches Stone and end on entering Copper or at the
game limit. All 13 original games went to the limit. With the change,
2972 was lost just before minute 80.

| Measure across the 13 starts | Default | Immediate contact |
|---|---:|---:|
| Soldiers sent to cover outnumbered alarms | 74 | 4 |
| Citizen selections for militia attacks, including repeats | 2,088 | 1,571 |
| Combat deaths within 60 seconds of a Stone call | 178 | 132 |
| Within 15 seconds | 167 | 122 |
| Citizen combat deaths during Stone, regardless of order | 353 | 331 |

A [call](../../tools/classic_ai/pilots/recovery/stone_militia.py)
links a logged militia decision to accepted attack orders that step.
The linkage uses the last selection with the same ID before a citizen
death. A call made in Stone can be followed for up to a minute into Copper
unless a later call replaces it. The last game minute has less follow-up.
Group orders can include soldiers and the engine can reuse IDs, so use
the link as a timing measure. It cannot prove that the order caused a
death. The number of calls, length of Stone and enemy actions all change
after the first different order.

| Per-game change by minute 80 | Mean | Median |
|---|---:|---:|
| Net resource advantage | +563 | +890 |
| Raw military exchange | −83 | −470 |
| Exchange adjusted for deposits | +1 | +69 |
| Our / enemy land citizen combat deaths | −7.8 / −4.6 | +1 / −3 |
| Workers / soldiers remaining | +1.6 / +9.2 | +6 / +5 |

Seven maps gained resources and five lost ground. Removing the biggest
gain leaves a mean of −289. On 2996 and 2987, [six paired repeats](results/classic_stone_screen_draws.csv)
with extra random draws gained 3,020 on average and 3,167 at the median.
[Soldiers sent](results/classic_stone_militia_draws.csv) into the
outnumbered fights fell from 44 to three. Adjusted exchange worsened
in five pairs. [All 13,293 checks](results/classic_stone_screen_checks.csv)
before the first eligible order matched between arms and with the
respective original games. These repeats still describe two maps.

## Three hours

Repeat eight difficult starts with the
[scout correction](CLASSIC_SCOUT_LOSSES.md) active on both sides of the
comparison. In the [long games](results/classic_stone_screen_long.csv)
five losses and three time limits became four losses and four time
limits. Neither policy won. The median net advantage rose by 12,092,
but the mean fell by 1,890. On 2961 alone the drop was 105,167.
Mean adjusted exchange fell by 4,651. The player kept 18.9 more workers
and lost 21.3 more citizens to combat on average. A longer defence
creates more opportunities to replace and lose citizens.

## Other responses

* [Earlier replacement](results/classic_stone_refill.csv) allowed a
  queued non-raid defender below six soldiers when there was no training
  under way. Keep food for two workers and require the forecast for
  each resource spent to fit within 15 seconds of the current epoch
  wait, which must already be at least 90 seconds. Across 13 games
  the mean net gain was 198 and the median was zero. In
  [six repeats](results/classic_stone_refill_draws.csv) the mean and
  median were +635 and +1,194. Adjusted exchange fell in all six and
  the ending army was smaller in four. The
  [16,134 checks](results/classic_stone_refill_checks.csv) preceding the
  first funding opportunity all matched.
* [Treat distant alarms as outposts](results/classic_stone_outposts.csv)
  extended the Copper rule beyond 24 tiles to Stone. The mean net change
  was −1,083 and the median was zero on eight starts.
* [Train an alternative from surplus](results/classic_stone_spare.csv)
  added a fallback defender to immediate contact while saving for Copper.
  Keep the full epoch reserve and worker food floor. Only three of eight
  games changed. The mean gain of 1,087 came mostly from 2972, where
  the AI survived with 72 workers but only one soldier against 74.
  Without that map the mean was −136. The median was zero.

## Does the opening depend on starting resources?

Eight [fresh starts](results/classic_stone_screen_fresh.csv) brought the
three-hour total to 16. On the fresh maps immediate contact won 3000
and lost 3006, both previously undecided. Six were unchanged. Together
the two sets went from 3 wins, 5 losses and 8 unfinished to 4, 5 and 7.

The [militia records](results/classic_stone_militia_long.csv) show 53
soldiers sent to outnumbered alarms falling to seven and 2,192 citizen
attack selections falling to 1,697. Deaths within a minute of a call
fell from 181 to 137, while **all** citizen combat deaths during Stone
went from 328 to 335. Fewer deaths linked to an order can just mean
fewer orders. The audit retires any dead soldier's ID before matching
later citizen deaths. That correction left the original tables unchanged.

| At three hours, across 16 maps | Mean change | Median change |
|---|---:|---:|
| Net resource advantage | −1,403 | 0 |
| Raw / adjusted military exchange | −1,770 / −2,591 | 0 / 0 |
| Our land citizen combat deaths | +23.2 | +6 |
| Workers / soldiers remaining | +7.9 / +6.4 | 0 / 0 |

In that split High gained 13,823 on average and Low lost 16,629. Each
setting had different maps. To test the distinction, run both policies
on **each** map at both settings. The [four games per map](results/classic_stone_paired_starts.csv)
share the same seat, opponent, valuation, sampling and spending clocks.
The shorter reversed runs stop at minute 80. Compare all four by minute
75 while both sides are still playing.

| Mean change in net advantage | High | Low | High minus Low, median within map |
|---|---:|---:|---:|
| [60 min](results/classic_stone_common60.csv), [reversed](results/classic_stone_swapped60.csv) | +807 | +393 | +90.5 |
| [75 min](results/classic_stone_common75.csv), [reversed](results/classic_stone_swapped75.csv) | +1,715 | −230 | −454 |

At minute 75 High gained more on seven maps, Low gained more on eight
and one tied. The eight difficult maps gained 3,672 on High and 265 on
Low. The eight fresh ones lost 243 and 724 respectively. The early
evidence does not justify a special guard rule for High. The reversed
games cannot settle the three-hour question.

## Keeping defenders in town

A separate trial kept land army and reserve groups defending an
in-town post from choosing targets beyond the town's claim radius
during Stone. On [2996](results/classic_stone_radius_case.csv) at minute 28, groups of one and nine chased a
target from (53,40) toward (63,52) and lost three soldiers. With
the rule all ten turned back. Through minute 80 citizen combat deaths
fell from 127 to 61, enemy deaths rose from zero to 23 and raids sent
rose from zero to two. Net advantage gained 13,184.

At that first decision, [six paired draw repeats](results/classic_stone_radius_draws.csv)
on 2996 and 2986 gained 1,377 on average and 6,908 at the median.
[All 12,918 earlier checks](results/classic_stone_radius_checks.csv)
matched. All three repeats improved on 2996. On 2986 the changes
were −9,699, −16,335 and +11,031.

| Test | Mean net change | Median |
|---|---:|---:|
| [Eight difficult starts at 80 min](results/classic_stone_radius_alarm.csv) | −1,861 | −1,860 |
| [Same eight plus immediate contact](results/classic_stone_radius_both.csv) | −3,689 | −4,821 |
| [16 reversed starts at 80 min](results/classic_stone_radius_starts.csv) | −1,317 | 0 |
| [16 games at three hours](results/classic_stone_radius_long.csv) | −3,522 | 0 |

At three hours two losses became unfinished games, two unfinished games
became losses and one win became unfinished. Raw exchange fell by 1,928
on average and 513 at the median. Adjusted exchange fell by 2,380 on
average but improved by 475 at the median. A fixed radius can also stop
useful pursuits. Keep the distinction between a local intercept and
committing the whole reserve as the next question.

## Replay

Use the [same simulator and original Classic opponent](CLASSIC_FRESH_STRATEGY.md#replay).
For 4,800 seconds, use `7a4ffa8308` as `gate80`. High starts were
2996, 2987, 2946, 2933, 2988, 2972 and 2980. Low starts were 2954, 2973,
2977, 2961, 2989 and 2990. The outpost experiment used the first four
maps of each list. The surplus and 10,800-second sets used the same
eight except that 2972 replaced 2933. For the longer comparison use
`aa064895e9` as `scoutcrew` with the immediate contact patch as `guardreach`.

Apply one [campaign patch](../../tools/classic_ai/pilots/campaign)
by name on the tested seat only. Use `stonestep` for immediate contact,
`stoneremote` for the outpost test and `stonecover` for early replacement.
Apply `stonespare` over `stonestep`. For the draw pairs on 2996 and 2987,
apply `farline1` or `nearline1` over `stonestep`, or `holdcoin1` or
`fundcoin1` over `stonecover`. Repeat with the loop bound and log count
both changed from 1 to 5 and to 10. The first patch of each pair keeps
the original decision and the second makes the change. Check the event
time and every earlier tick before scoring.

Use [dispatch_panel.py](../../tools/classic_ai/dispatch_panel.py)
for the paired scores. For the militia counts, set `runs` to the run
directory and `scores` to the matching CSV. Choose a new output file.

```sh
python3 -IB tools/classic_ai/pilots/recovery/stone_militia.py \
    "$runs" "$scores" militia.csv
```

For the three-hour sets add High 3000, 3003, 3004 and 3007, and Low
3001, 3002, 3005 and 3006. For the shorter four-way comparison reverse
each setting with the same policies as `changeguard` and `changestep`.
Run the [starting resources check](CLASSIC_STARTING_RESOURCES.md#reproduction)
with `--labels scoutcrew guardreach changeguard changestep`,
`--minutes 60 75` and these 16 seeds. Use `--at-seconds 3600` and
`--at-seconds 4500` for the corresponding dispatch scores.

Apply `stoneradius` to the long baseline for `keepguard` or the short
one for `staynear`. The short eight use the outpost maps.
`stonering` combines it with `stonestep`. On the reversed 2984–2999
starts use `swapnow` from the starting resources check, and the same
radius patch as `stoneradius` or `townradius`. For 2996 and 2986
use High at 4,800 seconds and apply `chasedraw1` or `limitdraw1`
over `stoneradius`. Vary both draw counts as above.
